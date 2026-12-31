//! Binders, and what a declaration is defined by when it is no plain
//! expression: a hole, a free choice, and the condition of a refinement.

use fair_base::{Decimal, Name};
use fair_lang_base::error_code;
use fair_names::codes::NamesCode;
use fair_names::scope::Named;
use fair_names::symbols::FieldId;
use fair_names::symbols::forms::FormLocal;
use fair_syntax::{
    Expr, ExtremeBy, Extremum, HoleBoundFold, InStore, InlineParts, Key, Needs, Node, NodeRef,
    Quant, QuantFold, Ranged, TheOne, ValueHole,
};
use fair_terms::{
    Arith, AskHow, Binding, Building, BuiltLocal, Cond, Domain, Fact, HoleLimit, Keyed, Logic, Op,
    TypeArg,
};
use fair_types::asks::RefineId;
use fair_types::codes::TypesCode;
use fair_types::fit::Fit;
use fair_types::kind::{Base, OpenTy, TyForm, TyId};
use fair_types::num::NumBase;
use fair_types::read::LocalKind;

use fair_terms::FormBound;

use crate::elab::{Elab, InferFact};
use crate::expr::DraftTerm;

struct RangeRead {
    domain: Domain<Building>,
    member: OpenTy,
    vars: Vec<BuiltLocal>,
    binds: Vec<(Name, BuiltLocal)>,
    names: Vec<(NodeRef, Named)>,
    filter: Option<DraftTerm>,
    facts: Vec<InferFact>,
    parts: Vec<DraftTerm>,
}

fn form_name(which: FormLocal) -> Option<Name> {
    <&str>::from(which).parse().ok()
}

pub(super) trait Sought<'a> {
    type Read;
    fn needs(&self, _elab: &mut Elab<'_, 'a>) -> Needs {
        Needs::NOTHING
    }
    fn read(self, elab: &mut Elab<'_, 'a>, hint: Option<OpenTy>) -> Self::Read;
    fn term(read: &Self::Read) -> Option<DraftTerm>;
}

impl Sought<'_> for () {
    type Read = ();
    fn read(self, _: &mut Elab<'_, '_>, _: Option<OpenTy>) {}
    fn term((): &()) -> Option<DraftTerm> {
        None
    }
}

impl<'a> Sought<'a> for Node<'a, Expr> {
    type Read = DraftTerm;
    fn needs(&self, elab: &mut Elab<'_, 'a>) -> Needs {
        elab.needs(*self)
    }
    fn read(self, elab: &mut Elab<'_, 'a>, hint: Option<OpenTy>) -> DraftTerm {
        elab.infer(self, hint)
    }
    fn term(read: &DraftTerm) -> Option<DraftTerm> {
        Some(*read)
    }
}

pub(super) type DomainRead = Result<(Domain<Building>, OpenTy, Vec<DraftTerm>), DraftTerm>;

impl<'a> Elab<'_, 'a> {
    pub(super) fn domain<S: Sought<'a>>(
        &mut self,
        of: Node<'a, Expr>,
        sought: S,
    ) -> (S::Read, DomainRead) {
        let at = of.at();
        if let Some((left, right)) = of.range_ends() {
            let sought = sought.read(self, None);
            let (low, high) = (self.infer(left, None), self.infer(right, None));
            let read = self.ends(at, low, high).map(|(low, high, kind)| {
                let range = Domain::range(low, high, kind);
                (range, self.types.open_mut().number(kind), vec![low, high])
            });
            return (sought, read);
        }
        if let Some(ty) = self.as_type(of) {
            let sought = sought.read(self, Some(ty));
            if let Some(why) = self.types.tables().1.ty(ty).rests_on().cloned() {
                return (sought, Err(self.broken(why, at, Vec::new())));
            }
            return (sought, Ok((Domain::Type(ty), ty, Vec::new())));
        }
        if sought.needs(self) > self.needs(of) {
            let held = self.infer(of, None);
            let held_ty = self.ty_of(held);
            let peeled = self.peel(held_ty);
            let member = self.types.tables().1.ty(peeled).element().map(|(_, m)| m);
            let sought = sought.read(self, member);
            let looked = S::term(&sought);
            return (sought, self.held(at, looked, held));
        }
        let sought = sought.read(self, None);
        let looked = S::term(&sought);
        let asked = looked.map(|elem| {
            let had = self.ty_of(elem);
            self.types.open_mut().set(had)
        });
        let held = self.infer(of, asked);
        (sought, self.held(at, looked, held))
    }

    fn held(&mut self, at: NodeRef, looked: Option<DraftTerm>, held: DraftTerm) -> DomainRead {
        let read: Vec<DraftTerm> = looked.into_iter().chain([held]).collect();
        if let Some(why) = self.cause(&read) {
            return Err(self.broken(why, at, vec![held]));
        }
        if let Some(&ty) = self.draft.type_terms.get(&self.bare(held)) {
            let read = self.draft.build.take_settles(held);
            self.draft.build.settle_loose(read);
            return Ok((Domain::Type(ty), ty, Vec::new()));
        }
        let ty = self.ty_of(held);
        let inner = self.types.peel_refined(ty);
        if let Some((_, member)) = self.types.tables().1.ty(inner).element() {
            return Ok((Domain::Collection(held), member, vec![held]));
        }
        let said = self.types.said(ty);
        let what = fair_base::CitedText::new()
            .text("`∈` ranges over a list, a set, a range or a type, and this is a ")
            .then(&said);
        Err(self.fail(error_code!(TypesCode::Mismatch), at, what, vec![held]))
    }

    fn ranged(&mut self, over: InStore<'a, Ranged>) -> RangeRead {
        self.members(over.vars(), (over.set(), over.filter()))
    }

    /// Each of `vars` bound to a member of `set` that `filter` holds of.
    fn members(
        &mut self,
        written: impl Iterator<Item = Node<'a, Name>>,
        (set, filter_written): (Node<'a, Expr>, Option<Node<'a, Expr>>),
    ) -> RangeRead {
        let (domain, member, mut parts) = match self.domain(set, ()).1 {
            Ok(read) => read,
            Err(failed) => {
                let why = self.cause(&[failed]);
                let member = match why {
                    Some(why) => self.types.open_mut().error(why),
                    None => self.types.fresh_one(),
                };
                (Domain::Type(member), member, vec![failed])
            }
        };
        let (mut vars, mut binds, mut names) = (Vec::new(), Vec::new(), Vec::new());
        for var in written {
            let node = var.at();
            let name = var.name().clone();
            let (local, declares) = self.local(&name, member, LocalKind::Binder, node);
            vars.push(local);
            binds.push((name, local));
            names.push((node, declares));
        }
        let truth = self.types.open_mut().base(Base::Bool);
        let among = |local: &BuiltLocal| Fact::Member(*local, domain);
        let mut facts: Vec<InferFact> = vars.iter().map(among).collect();
        let mut filter = None;
        if let Some(written) = filter_written {
            let (term, bound) = self.scoped(binds.clone(), facts.clone(), |elab| {
                elab.tested(|elab| elab.check(written, truth))
            });
            facts.extend(self.learn(term, true));
            binds.extend(bound);
            parts.push(term);
            filter = Some(term);
        }
        RangeRead {
            domain,
            member,
            vars,
            binds,
            names,
            filter,
            facts,
            parts,
        }
    }

    pub(super) fn binder(
        &mut self,
        at: NodeRef,
        quant: Quant,
        over: InStore<'a, Ranged>,
        body: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let over = self.ranged(over);
        let over_list = self.is_over_list(&over.domain);
        let hint_collection = hint.and_then(|want| {
            let ty = self.peel(want);
            self.types.tables().1.ty(ty).element()
        });
        let binding = quant.fold(&mut Says);
        let var = over.vars.first().copied();
        let asked_map = (binding == Binding::Each).then(|| self.asked_map(hint));
        let asked_map = asked_map.flatten();
        let gathers = if asked_map.is_some() {
            Gathers::Map
        } else if over_list && hint_collection.is_some_and(|(kind, _)| !kind.is_set()) {
            Gathers::List
        } else {
            Gathers::Set
        };
        let elem_hint = match asked_map {
            Some((key, held)) => {
                let types = self.types.open_mut();
                let held = types.optional(held);
                Some(types.tuple(vec![key, held]))
            }
            None => hint_collection.map(|(_, of)| of),
        };
        let elem_hint = elem_hint.filter(|of| {
            let types = self.types.tables().1;
            types.find_var(*of, &|_| true).is_none()
        });
        let truth = self.types.open_mut().base(Base::Bool);
        let body = self.scoped(over.binds, over.facts, |elab| {
            let body = quant.fold(&mut QuantBody {
                elab,
                body,
                truth,
                elem_hint,
            });
            match (gathers, elem_hint) {
                (Gathers::Map, Some(asked)) if elab.is_entry_at(body, var) => {
                    elab.coerce(body, asked)
                }
                _ => body,
            }
        });
        let mut parts = over.parts;
        parts.push(body);
        if let Some(why) = self.cause(&parts) {
            let term = self.broken(why, at, parts);
            self.named(term, over.names);
            return term;
        }
        let gives = quant.fold(&mut BinderGives {
            elab: self,
            body,
            truth,
            gathers,
            var,
        });
        let (body, ty) = match gives {
            Ok(gives) => gives,
            Err(failed) => {
                self.named(failed, over.names);
                return failed;
            }
        };
        if matches!(
            binding,
            Binding::Each | Binding::Least | Binding::Greatest | Binding::Sum
        ) && over.vars.len() != 1
        {
            let failed = self.fail(
                error_code!(TypesCode::Form),
                at,
                "this binder takes one variable",
                parts,
            );
            self.named(failed, over.names);
            return failed;
        }
        let term = self.lower_binder_value(
            &parts,
            binding,
            over.vars.into(),
            (over.domain, over.filter, body),
            (ty, at),
        );
        self.named(term, over.names);
        term
    }

    /// Whether `body` is a pair whose key is the name bound, `var`.
    fn is_entry_at(&self, body: DraftTerm, var: Option<BuiltLocal>) -> bool {
        var.is_some_and(|var| self.draft.build.term_ref(body).is_entry_at(var))
    }

    pub(super) fn keyed(
        &mut self,
        at: NodeRef,
        which: Extremum,
        over: InStore<'a, Ranged>,
        keys: InlineParts<'a, Key>,
    ) -> DraftTerm {
        let over = self.ranged(over);
        let keys = self.keys_of(&over, keys);
        let mut parts = over.parts;
        parts.extend(keys.iter().map(|(of, _)| *of));
        if over.vars.len() != 1 {
            let what = "the member first by its keys is one member: one name ranges over it";
            let term = self.fail(error_code!(TypesCode::Form), at, what, parts);
            self.named(term, over.names);
            return term;
        }
        let ty = self.types.open_mut().optional(over.member);
        let gives = if which.fold(&mut Says).is_greatest() {
            Keyed::Greatest
        } else {
            Keyed::Least
        };
        let term = self.lower_binder_keys(
            &parts,
            gives,
            over.vars.into(),
            (over.domain, over.filter),
            keys.into(),
            (ty, at),
        );
        self.named(term, over.names);
        term
    }

    /// Each of `keys`, read of a member of what `over` ranges over, and whether
    /// the greatest comes first.
    fn keys_of(&mut self, over: &RangeRead, keys: InlineParts<'a, Key>) -> Vec<(DraftTerm, bool)> {
        self.scoped(over.binds.clone(), over.facts.clone(), |elab| {
            keys.map(|key| {
                let of = elab.infer(key.of(), None);
                (elab.key_of(of), key.desc())
            })
            .collect()
        })
    }

    /// `each x ∈ S where P by k · E`: the members of the set S that P holds of,
    /// listed in the order of their keys, with E of each in its place.
    pub(super) fn ordered(
        &mut self,
        at: NodeRef,
        (over, keys): (InStore<'a, Ranged>, InlineParts<'a, Key>),
        body: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let over = self.ranged(over);
        let keys = self.keys_of(&over, keys);
        let hint = hint.and_then(|want| {
            let ty = self.peel(want);
            self.types.tables().1.ty(ty).element()
        });
        let hint = hint.map(|(_, of)| of).filter(|of| {
            let types = self.types.tables().1;
            types.find_var(*of, &|_| true).is_none()
        });
        let is_list = self.is_over_list(&over.domain);
        let body = self.scoped(over.binds, over.facts, |elab| elab.infer(body, hint));
        let mut parts = over.parts;
        parts.extend(keys.iter().map(|(of, _)| *of));
        let refused = if over.vars.len() != 1 {
            Some("the members listed by their keys are of one set: one name ranges over it")
        } else if is_list {
            Some(
                "keys order the members of a set, and this is a list: `sets.set_of` gives its members",
            )
        } else {
            None
        };
        if let Some(what) = refused {
            parts.push(body);
            let term = self.fail(error_code!(TypesCode::Form), at, what, parts);
            self.named(term, over.names);
            return term;
        }
        let ty = self.types.open_mut().list(over.member);
        let vars: Box<[BuiltLocal]> = over.vars.into();
        let ranges = (over.domain, over.filter);
        let listed = self.lower_binder_keys(
            &parts,
            Keyed::Each,
            vars.clone(),
            ranges,
            keys.into(),
            (ty, at),
        );
        let parts = [listed, body];
        if let Some(why) = self.cause(&parts) {
            let term = self.broken(why, at, parts.to_vec());
            self.named(term, over.names);
            return term;
        }
        let member = self.ty_of(body);
        let ty = self.types.open_mut().list(member);
        let ranges = (Domain::Collection(listed), None, body);
        let term = self.lower_binder_value(&parts, Binding::Each, vars, ranges, (ty, at));
        self.named(term, over.names);
        term
    }

    /// Whether `domain` is a list.
    fn is_over_list(&mut self, domain: &Domain<Building>) -> bool {
        match *domain {
            Domain::Collection(coll) => {
                let coll_ty = self.ty_of(coll);
                let ty = self.peel(coll_ty);
                let types = self.types.tables().1;
                (types.ty(ty).element()).is_some_and(|(kind, _)| !kind.is_set())
            }
            Domain::Type(_) | Domain::Range(_) => false,
        }
    }

    /// `the x ∈ S where P`: std's `the_one` of the members of S that P holds of.
    pub(super) fn the(
        &mut self,
        at: NodeRef,
        one: InStore<'a, TheOne>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let of = (one.set(), Some(one.filter()));
        let over = self.members(std::iter::once(one.var()), of);
        let mut parts = over.parts;
        let bound = over.vars.first().map(|var| self.read_local(at, *var));
        let Some(body) = bound else {
            let term = self.fail(error_code!(TypesCode::Form), at, "it binds no name", parts);
            self.named(term, over.names);
            return term;
        };
        parts.push(body);
        if let Some(why) = self.cause(&parts) {
            let term = self.broken(why, at, parts);
            self.named(term, over.names);
            return term;
        }
        let member = self.ty_of(body);
        let ty = self.types.open_mut().set(member);
        let ranges = (over.domain, over.filter, body);
        let vars = over.vars.into();
        let members = self.lower_binder_value(&parts, Binding::Each, vars, ranges, (ty, at));
        self.named(members, over.names);
        self.called_on(at, self.vocab.the_one(), members, hint)
    }

    pub(super) fn form_local(
        &mut self,
        which: FormLocal,
        ty: OpenTy,
        at: NodeRef,
    ) -> Option<(Name, BuiltLocal)> {
        let name = form_name(which)?;
        Some(self.named_form_local(which, name, ty, at))
    }

    pub(super) fn named_form_local(
        &mut self,
        which: FormLocal,
        name: Name,
        ty: OpenTy,
        at: NodeRef,
    ) -> (Name, BuiltLocal) {
        let (local, _) = self.local(&name, ty, LocalKind::Form(which), at);
        (name, local)
    }

    fn cond(
        &mut self,
        pred: Node<'a, Expr>,
        ty: OpenTy,
        which: FormLocal,
    ) -> (Option<Cond<Building>>, DraftTerm) {
        let truth = self.types.open_mut().base(Base::Bool);
        let bound = self.form_local(which, ty, pred.at());
        let names: Vec<_> = bound.iter().cloned().collect();
        let holds = self.scoped(names, Vec::new(), |elab| elab.check(pred, truth));
        let cond = bound.map(|(_, it)| Cond { it, holds });
        (cond, holds)
    }

    fn among(
        &mut self,
        at: NodeRef,
        member: OpenTy,
        want: OpenTy,
        parts: &[DraftTerm],
    ) -> Result<Option<AskHow>, DraftTerm> {
        match self.types.fit(member, want) {
            Fit::Fits(_) => Ok(None),
            Fit::Owed(how) => Ok(Some(AskHow::Read {
                have: member,
                how: how.asked(),
            })),
            Fit::No(_) | Fit::Open(_) => {
                let (had, asked) = (self.types.said(member), self.types.said(want));
                let what = fair_base::CitedText::new()
                    .text("a ")
                    .then(&asked)
                    .text(" is declared here, and what it is chosen among are ")
                    .then(&had);
                Err(self.fail(error_code!(TypesCode::Mismatch), at, what, parts.to_vec()))
            }
            Fit::Error(why) => Err(self.broken(why, at, parts.to_vec())),
        }
    }

    pub(super) fn hole(
        &mut self,
        at: NodeRef,
        hole: InStore<'a, ValueHole>,
        want: Option<OpenTy>,
    ) -> DraftTerm {
        let want = want.unwrap_or_else(|| self.types.fresh_one());
        let mut parts = Vec::new();
        let mut owed = None;
        let limit = hole.bound().map(|bound| {
            bound.fold(&mut Limiting {
                elab: self,
                want,
                parts: &mut parts,
                owed: &mut owed,
            })
        });
        let bound = match limit {
            Some(Ok(limit)) => limit,
            Some(Err(failed)) => return failed,
            None => None,
        };
        let interim = hole.interim().map(|interim| self.check(interim, want));
        parts.extend(interim);
        let want = self.types.settle(want);
        let term = self.lower_hole(&parts, bound, interim, want, at);
        if let Some(owed) = owed {
            self.owes(term, want, owed);
        }
        term
    }

    pub(super) fn free_among(
        &mut self,
        at: NodeRef,
        set: Node<'a, Expr>,
        refine: Option<Node<'a, Expr>>,
        want: Option<OpenTy>,
    ) -> DraftTerm {
        let want = want.unwrap_or_else(|| self.types.fresh_one());
        let (of, member, mut parts) = match self.domain(set, ()).1 {
            Ok(read) => read,
            Err(failed) => return failed,
        };
        let owed = match self.among(set.at(), member, want, &parts) {
            Ok(owed) => owed,
            Err(failed) => return failed,
        };
        let holds = refine.and_then(|pred| {
            let (cond, holds) = self.cond(pred, member, FormLocal::SelfValue);
            parts.push(holds);
            cond
        });
        let want = self.types.settle(want);
        let term = self.lower_undecided_among(&parts, of, holds, want, at);
        if let Some(owed) = owed {
            self.owes(term, want, owed);
        }
        term
    }

    pub(super) fn free_extreme(
        &mut self,
        at: NodeRef,
        keyed: InStore<'a, ExtremeBy>,
        want: Option<OpenTy>,
    ) -> DraftTerm {
        let want = want.unwrap_or_else(|| self.types.fresh_one());
        let first = self.keyed(at, keyed.which(), keyed.over(), keyed.keys());
        if let Some(why) = self.cause(&[first]) {
            return self.broken(why, at, vec![first]);
        }
        let ty = self.ty_of(first);
        let member = self.types.tables().1.ty(ty).without_none().id();
        let owed = match self.among(at, member, want, &[first]) {
            Ok(owed) => owed,
            Err(failed) => return failed,
        };
        let want = self.types.settle(want);
        let term = self.lower_undecided_extreme(&[first], first, want, at);
        if let Some(owed) = owed {
            self.owes(term, want, owed);
        }
        term
    }

    /// The condition of the refinement `id` of `of`: the one `pred` writes, or where no
    /// expression does, that no two members share the value of a field it names.
    pub(super) fn refinement(
        &mut self,
        id: RefineId,
        pred: Option<Node<'a, Expr>>,
        (of, at): (TyId, NodeRef),
    ) -> (FormBound<Building>, DraftTerm) {
        let ty = self.types.lift(of);
        let truth = self.types.open_mut().base(Base::Bool);
        let bound = self.form_local(FormLocal::SelfValue, ty, at);
        self.draft.itself = bound.as_ref().map(|(_, local)| *local);
        let itself = FormBound::of(bound.as_ref());
        let held = bound.as_ref().map(|(_, local)| *local);
        let names: Vec<_> = bound.into_iter().collect();
        let root = self.scoped(names, Vec::new(), |elab| match (pred, held) {
            (Some(pred), _) => elab.check(pred, truth),
            (None, Some(held)) => elab.apart(id, (held, ty), at),
            (None, None) => elab.unread_mark(at),
        });
        (itself, root)
    }

    /// That two of the collection `held`, of type `ty`, which share the value of a field that
    /// the refinement `id` names are one: two members of a set, and two places of a list, which
    /// may hold one value at both.
    fn apart(
        &mut self,
        id: RefineId,
        (held, ty): (BuiltLocal, OpenTy),
        at: NodeRef,
    ) -> DraftTerm {
        let truth = self.types.open_mut().base(Base::Bool);
        let whole = self.lower_local(held, ty, at);
        let (members, member, parts) = match self.held(at, None, whole) {
            Ok(read) => read,
            Err(failed) => return failed,
        };
        let by_place = self.is_over_list(&members);
        let among = if by_place {
            self.places_of(whole, member, at)
        } else {
            Ok((members, member, parts))
        };
        let (among, one_ty, mut parts) = match among {
            Ok(among) => among,
            Err(failed) => return failed,
        };
        let names = ["one", "other"].into_iter();
        let two: Vec<(Name, BuiltLocal)> = names
            .filter_map(|name| {
                let name: Name = name.parse().ok()?;
                let (local, _) = self.local(&name, one_ty, LocalKind::Binder, at);
                Some((name, local))
            })
            .collect();
        let vars: Box<[BuiltLocal]> = two.iter().map(|(_, local)| *local).collect();
        let &[one, other] = &*vars else {
            return self.unread_mark(at);
        };
        let facts = vec![Fact::Member(one, among), Fact::Member(other, among)];
        let body = self.scoped(two, facts, |elab| {
            let read = |elab: &mut Self, of: BuiltLocal| {
                let of = elab.lower_local(of, one_ty, at);
                if by_place {
                    let list = elab.lower_local(held, ty, at);
                    elab.at_place(list, of, member, at)
                } else {
                    of
                }
            };
            let mut shared: Option<DraftTerm> = None;
            for (field, field_ty) in elab.fields_apart(id, member) {
                let (of_one, of_other) = (read(elab, one), read(elab, other));
                let of_one = elab.lower_field(of_one, field, field_ty, at);
                let of_other = elab.lower_field(of_other, field, field_ty, at);
                let same = elab.compared(at, false, (of_one, of_other));
                shared = Some(match shared {
                    Some(before) => elab.lower_logic(Logic::Or, before, same, truth, at),
                    None => same,
                });
            }
            let is_one = (
                elab.lower_local(one, one_ty, at),
                elab.lower_local(other, one_ty, at),
            );
            let is_one = elab.compared(at, false, is_one);
            Some(elab.lower_logic(Logic::Implies, shared?, is_one, truth, at))
        });
        let Some(body) = body else {
            return self.unread_mark(at);
        };
        parts.push(body);
        let ranges = (among, None, body);
        self.lower_binder_value(&parts, Binding::Every, vars, ranges, (truth, at))
    }

    /// The places of `list`, whose elements are of `member`.
    fn places_of(&mut self, list: DraftTerm, member: OpenTy, at: NodeRef) -> DomainRead {
        let int = self.types.open_mut().base(Base::Num(NumBase::Int));
        let types = Box::new([TypeArg::Is(member)]);
        let length = self.lower_computed(Op::Length, types, &[list], int, at);
        let [first, step] =
            [0, 1].map(|number| self.lower_number(Decimal::whole(number), None, int, at));
        let last = self.reckoned(at, Arith::Sub, (length, step));
        let (first, last, kind) = self.ends(at, first, last)?;
        Ok((Domain::range(first, last, kind), int, vec![first, last]))
    }

    /// The element of `list` at `place`, one of its places.
    fn at_place(
        &mut self,
        list: DraftTerm,
        place: DraftTerm,
        member: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        let found = self.types.open_mut().optional(member);
        let types = Box::new([TypeArg::Is(member)]);
        let found = self.lower_computed(Op::Nth, types, &[list, place], found, at);
        self.lower_narrowed(found, member, at)
    }

    /// Each field that the refinement `id` names, with its type in a value of `member`.
    fn fields_apart(&mut self, id: RefineId, member: OpenTy) -> Vec<(FieldId, OpenTy)> {
        let peeled = self.peel(member);
        let (signed, open) = self.types.tables();
        let TyForm::Record(record) = open.kind(peeled) else {
            return Vec::new();
        };
        let named = signed.shapes().apart_by(id).to_vec();
        let (of, args) = (record.of, record.args.to_vec());
        let slots = self.slots(of, &args).into_iter().flatten();
        (slots.filter(|slot| named.contains(&slot.field)))
            .map(|slot| (slot.field, slot.ty))
            .collect()
    }

    /// The error of a field's attribute that says nothing of a collection.
    fn unread_mark(&mut self, at: NodeRef) -> DraftTerm {
        let what = "a field `via unique` tells the members of a collection of its record apart";
        self.fail(error_code!(NamesCode::Internal), at, what, Vec::new())
    }
}

struct QuantBody<'f, 'e, 'a, 'p> {
    elab: &'f mut Elab<'e, 'a>,
    body: Node<'p, Expr>,
    truth: OpenTy,
    elem_hint: Option<OpenTy>,
}

impl<'a> QuantBody<'_, '_, 'a, 'a> {
    fn truth(&mut self) -> DraftTerm {
        self.elab.check(self.body, self.truth)
    }

    fn value(&mut self) -> DraftTerm {
        self.elab.infer(self.body, None)
    }
}

impl<'a> QuantFold for QuantBody<'_, '_, 'a, 'a> {
    type Out = DraftTerm;

    fn every(&mut self) -> DraftTerm {
        self.truth()
    }
    fn some(&mut self) -> DraftTerm {
        self.truth()
    }
    fn count(&mut self) -> DraftTerm {
        self.truth()
    }
    fn sum(&mut self) -> DraftTerm {
        self.value()
    }
    fn each(&mut self) -> DraftTerm {
        self.elab.infer(self.body, self.elem_hint)
    }
    fn least(&mut self) -> DraftTerm {
        self.value()
    }
    fn greatest(&mut self) -> DraftTerm {
        self.value()
    }
}

struct Says;

impl QuantFold for Says {
    type Out = Binding;

    fn every(&mut self) -> Binding {
        Binding::Every
    }
    fn some(&mut self) -> Binding {
        Binding::Some
    }
    fn count(&mut self) -> Binding {
        Binding::Count
    }
    fn sum(&mut self) -> Binding {
        Binding::Sum
    }
    fn each(&mut self) -> Binding {
        Binding::Each
    }
    fn least(&mut self) -> Binding {
        Binding::Least
    }
    fn greatest(&mut self) -> Binding {
        Binding::Greatest
    }
}

/// What an `each` gathers the values of its body in, as what is asked says.
#[derive(Clone, Copy)]
enum Gathers {
    Set,
    List,
    Map,
}

struct BinderGives<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    body: DraftTerm,
    truth: OpenTy,
    gathers: Gathers,
    /// The first name it binds.
    var: Option<BuiltLocal>,
}

impl BinderGives<'_, '_, '_> {
    fn number(&mut self) -> Result<(DraftTerm, OpenTy), DraftTerm> {
        let (body, kind) = self.elab.number_of(self.body)?;
        Ok((body, self.elab.types.open_mut().number(kind)))
    }
}

impl QuantFold for BinderGives<'_, '_, '_> {
    type Out = Result<(DraftTerm, OpenTy), DraftTerm>;

    fn every(&mut self) -> Self::Out {
        Ok((self.body, self.truth))
    }
    fn some(&mut self) -> Self::Out {
        Ok((self.body, self.truth))
    }
    fn count(&mut self) -> Self::Out {
        Ok((
            self.body,
            self.elab.types.open_mut().base(Base::Num(NumBase::Int)),
        ))
    }
    fn sum(&mut self) -> Self::Out {
        let (body, kind) = self.elab.number_of(self.body)?;
        if let Ok(total) = kind.sum(kind) {
            return Ok((body, self.elab.types.open_mut().number(total)));
        }
        let at = self.elab.node_of(body);
        let symbols = self.elab.types.tables().0.names().symbols();
        let said = kind.said(symbols);
        let what = fair_base::CitedText::new()
            .text("cannot sum a ")
            .then(&said);
        Err(self
            .elab
            .fail(error_code!(TypesCode::Unit), at, what, vec![body]))
    }
    fn each(&mut self) -> Self::Out {
        let member = self.elab.ty_of(self.body);
        let ty = match self.gathers {
            Gathers::Set => self.elab.types.open_mut().set(member),
            Gathers::List => self.elab.types.open_mut().list(member),
            Gathers::Map => {
                let pair = self.elab.peel(member);
                let parts = self.elab.types.tables().1.ty(pair).as_tuple();
                let is_entry = self.elab.is_entry_at(self.body, self.var);
                let Some(&[key, held]) = parts.filter(|_| is_entry) else {
                    let at = self.elab.node_of(self.body);
                    let what = "a map is asked here: give each key, which is the name bound, with its value, as `each k ∈ S · (k, V)` does";
                    let parts = vec![self.body];
                    return Err((self.elab).fail(
                        error_code!(TypesCode::Mismatch),
                        at,
                        what,
                        parts,
                    ));
                };
                let held = self.elab.types.present(held).unwrap_or(held);
                self.elab.types.open_mut().map(key, held)
            }
        };
        Ok((self.body, ty))
    }
    fn least(&mut self) -> Self::Out {
        self.number()
    }
    fn greatest(&mut self) -> Self::Out {
        self.number()
    }
}

struct Limiting<'f, 'e, 'a, 'p> {
    elab: &'f mut Elab<'e, 'a>,
    want: OpenTy,
    parts: &'p mut Vec<DraftTerm>,
    owed: &'p mut Option<AskHow>,
}

impl<'p> HoleBoundFold<'p> for Limiting<'_, '_, 'p, '_> {
    type Out = Result<Option<HoleLimit<Building>>, DraftTerm>;

    fn among(&mut self, set: Node<'p, Expr>) -> Self::Out {
        let elab = &mut *self.elab;
        let (domain, member, read) = elab.domain(set, ()).1?;
        self.parts.extend(read);
        *self.owed = elab.among(set.at(), member, self.want, self.parts)?;
        Ok(Some(HoleLimit::In(domain)))
    }

    fn where_(&mut self, pred: Node<'p, Expr>) -> Self::Out {
        let elab = &mut *self.elab;
        let named = if elab.reads_this() {
            FormLocal::Answer
        } else {
            FormLocal::Result
        };
        let (cond, holds) = elab.cond(pred, self.want, named);
        self.parts.push(holds);
        Ok(cond.map(HoleLimit::Where))
    }
}
