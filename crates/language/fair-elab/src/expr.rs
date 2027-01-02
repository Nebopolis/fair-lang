//! The forms of an expression that are no operator: literals, names,
//! field reads, calls, lists and sets, and coercions.

use std::sync::Arc;

use fair_base::{Cited, CitedText, Decimal, Name, NodePath};
use fair_lang_base::{Reported, Span, error_code, is_whole_decimal};
use fair_names::codes::NamesCode;
use fair_names::layout::asked::MemberKey;
use fair_names::layout::states::StateName;
use fair_names::path_at::PathAt;
use fair_names::scope::missing::Miss;
use fair_names::scope::{Named, Resolution, Split, Wants};
use fair_names::symbols::forms::{FormLocal, StatePlace, StatedId, ValueForm};
use fair_names::symbols::{
    AliasId, AnswerId, EachId, EnumId, FieldId, FnId, Group as _, InterfaceId, MachineId, MethodId,
    OpId, ParamId, Provider, RecordId, SubsetId, Sym, TypeParamId, UnitId, ValueId, VarId,
    VariantId,
};
use fair_syntax::{
    Case, CollectionKind, Each, Expr, ExprFold, Extremum, InStore, InfixOp, InlineParts, Item, Key,
    Member, Needs, Node, NodeRef, Num, Pat, PrefixOp, Quant, Ranged, Slot, TextNode, TheOne,
    TypeFold, TypeInValue,
};
use fair_terms::{
    Arose, AskHow, Building, Built, BuiltLocal, Callee, Place, PlaceRoot, Provided, StepMade,
    TypeArg,
};
use fair_types::codes::TypesCode;
use fair_types::fit::{Fit, Mismatch};
use fair_types::kind::{
    Base, Holes, Infer, NameHolder, Naming, OpenTy, TextRead, Ty, TyForm, TyId,
};
use fair_types::member::no_field::NoField;
use fair_types::num::NumBase;
use fair_types::read::Ctx;
use fair_types::signs::Signs;
use fair_types::taken::Headed as _;
use fair_types::{FnSig, OpSig, provide};
use fair_value::MemberPath;

use crate::elab::Elab;
use crate::reach::Reached;

pub(super) type DraftTerm = Built;

struct OpOn {
    op: OpId,
    /// The provider's definition of the op, where it states one, with what
    /// each of the provider's type parameters stands for.
    answer: Option<(AnswerId, Box<[TypeArg<Building>]>)>,
    interface: OpenTy,
}

/// What an op's line reads as on a value of its interface.
struct OpTypes {
    /// What each type parameter of the interface that states it stands for.
    given: Vec<OpenTy>,
    inputs: Vec<OpenTy>,
    result: Option<OpenTy>,
}

enum NoOpOn {
    Ambiguous(CitedText<Cited>),
    RestsOn(Reported),
}

#[derive(Debug)]
pub(super) struct OpenCall {
    term: DraftTerm,
    path: NodePath,
    of: Vec<TypeParamId>,
    given: Vec<OpenTy>,
    result: OpenTy,
}

/// What keeps several types from being joined.
enum Unjoined {
    /// No one type holds the values of these two.
    Apart(OpenTy, OpenTy),
    /// One of them is of an error that is reported.
    Broken(Reported),
}

struct CallSig {
    callee: Callee,
    path: NodePath,
    of: Vec<TypeParamId>,
    given: Vec<OpenTy>,
    params: Vec<ParamId>,
    result: Option<OpenTy>,
    /// What `result` or `answer` of the call is, where a step makes it.
    step_gives: Option<OpenTy>,
}

/// Whether an expression that has a type's form is headed by the name of a
/// local, which is a value and names no type.
struct HeadedByLocal<'f, 'e, 'a> {
    elab: &'f Elab<'e, 'a>,
}

impl<'p> TypeFold<'p> for HeadedByLocal<'_, '_, '_> {
    type Out = bool;

    fn type_path(&mut self, whole: Node<'p, Expr>) -> bool {
        let head = whole.path().and_then(|mut steps| steps.next());
        head.is_some_and(|(_, head)| self.elab.local_named(head).is_some())
    }
    fn type_applied(&mut self, head: Node<'p, Expr>, _: Each<'p, Expr>) -> bool {
        head.as_type(self)
    }
    fn type_none(&mut self) -> bool {
        false
    }
    fn type_optional(&mut self, of: Node<'p, Expr>) -> bool {
        of.as_type(self)
    }
    fn type_tuple(&mut self, mut items: Each<'p, Expr>) -> bool {
        items.any(|item| item.as_type(self))
    }
    fn type_refined(&mut self, of: Node<'p, Expr>, _: Node<'p, Expr>) -> bool {
        of.as_type(self)
    }
    fn type_union(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> bool {
        left.as_type(self) || right.as_type(self)
    }
    fn type_meet(&mut self, left: Node<'p, Expr>, right: Node<'p, Expr>) -> bool {
        left.as_type(self) || right.as_type(self)
    }
    fn untyped(&mut self, _: Node<'p, Expr>) -> bool {
        false
    }
}

impl<'a> Elab<'_, 'a> {
    pub(super) fn peel(&mut self, ty: OpenTy) -> OpenTy {
        let at = self.types.settle(ty);
        let under = self.types.tables().1.ty(at).peel().id();
        match (under != at).then_some(under) {
            Some(of) => self.peel(of),
            None => at,
        }
    }

    pub(super) fn check(&mut self, node: Node<'a, Expr>, want: OpenTy) -> DraftTerm {
        let term = self.infer(node, Some(want));
        self.coerce(term, want)
    }

    pub(super) fn coerce(&mut self, term: DraftTerm, want: OpenTy) -> DraftTerm {
        let at = self.node_of(term);
        if self.cause(&[term]).is_some() {
            return term;
        }
        let have = self.ty_of(term);
        match self.types.fit(have, want) {
            Fit::Fits(how) if how.is_same() => term,
            Fit::Fits(how) => {
                let want = self.types.settle(want);
                self.lower_coerce(how, term, want, at)
            }
            Fit::Owed(how) => {
                let owed = AskHow::Read {
                    have,
                    how: how.asked(),
                };
                let want = self.types.settle(want);
                let read = self.lower_coerce(how, term, want, at);
                self.owes(read, want, owed);
                read
            }
            Fit::No(mismatch) => {
                let what = self.mismatch(have, want, &mismatch);
                self.fail(error_code!(TypesCode::Mismatch), at, what, vec![term])
            }
            Fit::Open(_) => {
                let what = "cannot tell the type of this, write it";
                self.fail(error_code!(TypesCode::Form), at, what, vec![term])
            }
            Fit::Error(why) => self.broken(why, at, vec![term]),
        }
    }

    fn mismatch(
        &mut self,
        have: OpenTy,
        want: OpenTy,
        inner: &Mismatch<Infer>,
    ) -> CitedText<Cited> {
        self.types.mismatch_said(have, want, inner)
    }

    pub(super) fn infer(&mut self, node: Node<'a, Expr>, hint: Option<OpenTy>) -> DraftTerm {
        let at = node.at();
        if let Some(hint) = hint
            && self.asks_check(hint)
            && let Some(steps) = node.path()
        {
            return self.check_path(at, &PathAt::steps(steps), hint);
        }
        if let Some(hint) = hint
            && self.asks_type(hint)
            && let Some(ty) = self.as_type(node)
        {
            let is = self.types.open_mut().type_value(ty);
            return self.lower_type_value(ty, is, at);
        }
        let keeps = node.conjuncts().len() > 1 || !node.binds_past().is_empty();
        let mark = self.draft.pending.len();
        let term = self.form(node, at, hint);
        let term = self.failed_at(term, at);
        if !keeps {
            self.draft.pending.truncate(mark);
        }
        term
    }

    fn form(&mut self, node: Node<'a, Expr>, at: NodeRef, hint: Option<OpenTy>) -> DraftTerm {
        node.fold(&mut Forming {
            elab: self,
            whole: node,
            at,
            hint,
        })
    }

    fn type_as_value(&mut self, written: TypeInValue<'a>, at: NodeRef) -> DraftTerm {
        let what = match self.as_type(written.whole()) {
            Some(ty) => {
                let ty = self.types.said(ty);
                CitedText::new()
                    .text("the type ")
                    .then(&ty)
                    .text(" stands where a value is meant")
            }
            None => CitedText::from("this is written as a type is, where a value is meant"),
        };
        self.fail(error_code!(TypesCode::Form), at, what, Vec::new())
    }

    pub(super) fn local_named(&self, name: &Name) -> Option<BuiltLocal> {
        let nearest = self.draft.env.iter().rev().find(|(bound, _)| bound == name);
        nearest.map(|(_, local)| *local)
    }

    fn own_field(&mut self, name: &Name) -> Result<Option<FieldId>, Reported> {
        let Some(itself) = self.draft.itself else {
            return Ok(None);
        };
        let ty = self.types.peel_refined(self.draft.build.local_ty(itself));
        let ty = self.types.tables().1.ty(ty);
        if let Some(why) = ty.rests_on() {
            return Err(why.clone());
        }
        let Some(record) = ty.laid_out_by() else {
            return Ok(None);
        };
        self.types
            .tables()
            .0
            .names()
            .layouts()
            .field(record, name)
            .or_rests_on()
    }

    fn event_named(&mut self, name: &Name, hint: Option<OpenTy>) -> Option<Sym> {
        let stands = self.draft.events.named();
        let asked = self.peel(hint.filter(|_| stands)?);
        self.types
            .tables()
            .1
            .ty(asked)
            .state_named(name, self.types.tables().0.names().symbols())
    }

    fn whole(&mut self, at: NodeRef) -> Option<DraftTerm> {
        match self.draft.itself {
            Some(itself) => Some(self.read_local(at, itself)),
            None => self.draft.instance,
        }
    }

    pub(super) fn machine_instance(&mut self, at: NodeRef, machine: MachineId) -> DraftTerm {
        let sig = self.types.tables().0.sigs().of(machine).ok();
        let (instance, each) = (
            sig.and_then(|sig| sig.instance),
            sig.map(|sig| sig.each.is_some()),
        );
        let line = sig.map(|sig| sig.line.clone());
        let none = |elab: &mut Self| {
            let path = elab
                .types
                .tables()
                .0
                .names()
                .symbols()
                .path(machine.symbol());
            let what = CitedText::new().cite(path).text(
                " has no one instance to read: it runs an instance for each member, or over a var \
                 of its folder",
            );
            elab.fail(error_code!(TypesCode::Form), at, what, Vec::new())
        };
        let line = match (line, each) {
            (Some(Ok(line)), Some(false)) => line,
            (Some(Err(why)), _) => return self.broken(why, at, Vec::new()),
            _ => return none(self),
        };
        match line.runs_over() {
            Some((root, to)) => {
                let Some(var) = VarId::of(root.symbol()) else {
                    return none(self);
                };
                let symbols = self.types.tables().0.names().symbols();
                if symbols.component_of(var).is_none() {
                    return none(self);
                }
                self.var_instance(at, var, to)
            }
            None => match instance {
                Some(ty) => {
                    let ty = self.types.lift(ty);
                    self.lower_read(StatePlace::Instance(machine), ty, at)
                }
                None => none(self),
            },
        }
    }

    pub(super) fn var_instance(&mut self, at: NodeRef, var: VarId, to: &[FieldId]) -> DraftTerm {
        let mut term = self.of_symbol(at, var.symbol(), None);
        for field in to {
            term = self.field_named(term, field.symbol(), at);
        }
        term
    }

    fn own(&mut self, at: NodeRef, field: FieldId) -> DraftTerm {
        if let Some(base) = self.whole(at) {
            self.field_named(base, field.symbol(), at)
        } else {
            let what = "a field is read by its name alone in a `where`, and in the lines of a \
                        machine that runs over one instance";
            self.fail(error_code!(TypesCode::Form), at, what, Vec::new())
        }
    }

    pub(super) fn read_local(&mut self, at: NodeRef, local: BuiltLocal) -> DraftTerm {
        let ty = self.draft.build.local_ty(local);
        let term = self.lower_local(local, ty, at);
        self.narrowed(term)
    }

    fn asks_type(&mut self, hint: OpenTy) -> bool {
        let asked = self.peel(hint);
        self.types.tables().1.ty(asked).reads_as_type()
    }

    fn asks_check(&mut self, hint: OpenTy) -> bool {
        let asked = self.peel(hint);
        self.types.tables().1.ty(asked).asks_check()
    }

    /// A path asked as a check kind or code: its value, or the error that
    /// it names none, with each of its names settled either way.
    fn check_path(&mut self, at: NodeRef, path: &PathAt, hint: OpenTy) -> DraftTerm {
        let read = self.types.tables().0.names().check_code(path);
        let file = path.file();
        let settle = |is: Named| -> Vec<(NodeRef, Named)> {
            path.slots()
                .map(|slot| (NodeRef { file, slot }, is.clone()))
                .collect()
        };
        match read {
            Ok(code) => {
                let term = self.lower_check(code, hint, at);
                self.named(term, settle(Named::Check(code)));
                term
            }
            Err(why) => {
                let term = self.broken(why.clone(), at, Vec::new());
                self.named(term, settle(Named::Missed(why)));
                term
            }
        }
    }

    pub(super) fn as_type(&mut self, node: Node<'a, Expr>) -> Option<OpenTy> {
        let ctx = Ctx {
            file: self.draft.file,
            scope: self.draft.scope,
            owner: self.draft.owner,
        };
        if node.as_type(&mut HeadedByLocal { elab: self }) {
            return None;
        }
        self.types.as_type(node, ctx)
    }

    pub(super) fn number(
        &mut self,
        at: NodeRef,
        number: Num,
        unit: Option<Node<'a, Name>>,
    ) -> DraftTerm {
        match self.numeral(at, number, unit) {
            Ok((value, unit, ty)) => self.lower_number(value, unit, ty, at),
            Err(why) => self.broken(why, at, Vec::new()),
        }
    }

    pub(super) fn numeral(
        &mut self,
        at: NodeRef,
        number: Num,
        unit: Option<Node<'a, Name>>,
    ) -> Result<(Decimal, Option<UnitId>, OpenTy), Reported> {
        let value = number.value();
        let Some(written) = unit else {
            let base = if is_whole_decimal(value) {
                NumBase::Int
            } else {
                NumBase::Ratio
            };
            return Ok((value, None, self.types.open_mut().base(Base::Num(base))));
        };
        let names = self.types.tables().0;
        let no_unit = || {
            let span = names.names().files().span(at);
            let what = "the checker types a number of a unit it gave no state";
            Reported::new(error_code!(NamesCode::Internal), span, what.into())
        };
        let found = names.names().found_at(written.at()).symbol_or(no_unit)?;
        let unit = UnitId::of(found).ok_or_else(no_unit)?;
        let ty = self.types.measured(unit)?;
        Ok((value, Some(unit), ty))
    }

    pub(super) fn ambiguous_from_text(&mut self, arms: &[OpenTy]) -> CitedText<Cited> {
        let mut what = CitedText::from("a written text fits several types here: ");
        for (idx, arm) in arms.iter().enumerate() {
            if idx > 0 {
                what = what.text(", ");
            }
            let said = self.types.said(*arm);
            what = what.then(&said);
        }
        what
    }

    fn text(
        &mut self,
        at: NodeRef,
        text: InStore<'a, TextNode>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let asked = hint.map(|hint| self.peel(hint));
        let read = asked.map(|asked| {
            let (signed, open) = self.types.tables();
            match open.ty(asked).text_read(signed.shapes()) {
                TextRead::Template(holes) => (Some(holes.clone()), None, None),
                TextRead::FromText { ty, record, field } => (None, Some((ty, record, field)), None),
                TextRead::Ambiguous(arms) => (None, None, Some(arms)),
                TextRead::Text => (None, None, None),
            }
        });
        let (holes, from_text, ambiguous) = read.unwrap_or((None, None, None));
        if let (Some(asked), Some(holes)) = (asked, holes) {
            return self.template(at, text, asked, &holes);
        }
        let Some(text) = text.whole() else {
            let what = "a text has holes only where a template is asked: write a brace as `{{`";
            return self.fail(error_code!(TypesCode::Template), at, what, Vec::new());
        };
        if let Some(arms) = ambiguous {
            let what = self.ambiguous_from_text(&arms);
            return self.fail(error_code!(TypesCode::Mismatch), at, what, Vec::new());
        }
        if let Some((record_ty, record, field)) = from_text {
            return self.build_from_text(at, record_ty, record, field, text);
        }
        let ty = self.types.open_mut().base(Base::Text);
        self.lower_text(text, ty, at)
    }

    fn template(
        &mut self,
        at: NodeRef,
        text: InStore<'a, TextNode>,
        asked: OpenTy,
        holes: &Holes<Infer>,
    ) -> DraftTerm {
        if let Some(whole) = text.whole() {
            return self.lower_text(whole, asked, at);
        }
        let parts = Arc::new(text.named());
        let holes_at: Vec<(NodeRef, Name)> = text
            .holes()
            .map(|hole| (hole.at(), hole.name().clone()))
            .collect();
        let value = self.lower_template(parts, asked, at);
        self.draft.build.template(value, holes.clone(), holes_at);
        value
    }

    fn asked_member(&mut self, hint: Option<OpenTy>, form: CollectionKind) -> Option<OpenTy> {
        let asked = self.peel(hint?);
        let (_, member) = self.types.tables().1.ty(asked).collection_arm(form)?;
        Some(member)
    }

    pub(super) fn asked_map(&mut self, hint: Option<OpenTy>) -> Option<(OpenTy, OpenTy)> {
        let asked = self.peel(hint?);
        let (_, key, value) = self.types.tables().1.ty(asked).map_arm()?;
        Some((key, value))
    }

    fn join_terms(
        &mut self,
        terms: &[DraftTerm],
        asked: Option<OpenTy>,
        role: &str,
        at: NodeRef,
        all_parts: &[DraftTerm],
    ) -> Result<OpenTy, DraftTerm> {
        let each_asked = asked.filter(|asked| {
            terms.iter().all(|term| {
                let ty = self.ty_of(*term);
                self.types.within(ty, *asked)
            })
        });
        let mut common = match (each_asked, terms.first()) {
            (Some(asked), _) => asked,
            (None, Some(first)) => self.ty_of(*first),
            (None, None) => asked.unwrap_or_else(|| self.types.fresh_one()),
        };
        let rest = if each_asked.is_some() {
            &[][..]
        } else {
            terms.get(1..).unwrap_or_default()
        };
        for term in rest {
            let ty = self.ty_of(*term);
            match self.types.join(common, ty).found() {
                Ok(Some(joined)) => common = joined,
                Ok(None) => {
                    let (one, other) = (self.types.said(common), self.types.said(ty));
                    let state = if self.provides(common) && self.provides(ty) {
                        ": state the type of the map, as a result or a parameter does"
                    } else {
                        ""
                    };
                    let what = CitedText::new()
                        .text(role)
                        .text(" written here are of one type, and these are a ")
                        .then(&one)
                        .text(" and a ")
                        .then(&other)
                        .text(state);
                    let at = self.node_of(*term);
                    return Err(self.fail(
                        error_code!(TypesCode::Mismatch),
                        at,
                        what,
                        all_parts.to_vec(),
                    ));
                }
                Err(why) => return Err(self.broken(why, at, all_parts.to_vec())),
            }
        }
        if let Some(asked) = asked
            && self.types.within(common, asked)
        {
            common = asked;
        }
        Ok(common)
    }

    fn map_literal(
        &mut self,
        at: NodeRef,
        entries: &[(Node<'a, Expr>, Node<'a, Expr>)],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let (asked_key, asked_val) = match self.asked_map(hint) {
            Some((k, v)) => (Some(k), Some(v)),
            None => (None, None),
        };
        let (keys, vals): (Vec<_>, Vec<_>) = entries.iter().copied().unzip();
        let key_terms = self.alike(&keys, asked_key);
        let val_terms = self.alike(&vals, asked_val);
        let pairs = key_terms.iter().zip(&val_terms);
        let flat: Vec<DraftTerm> = pairs.flat_map(|(key, val)| [*key, *val]).collect();
        if let Some(why) = self.cause(&flat) {
            return self.broken(why, at, flat);
        }
        let key_ty = match self.join_terms(&key_terms, asked_key, "the keys", at, &flat) {
            Ok(ty) => ty,
            Err(failed) => return failed,
        };
        let val_ty = match self.join_terms(&val_terms, asked_val, "the values", at, &flat) {
            Ok(ty) => ty,
            Err(failed) => return failed,
        };
        let pairs: Vec<(DraftTerm, DraftTerm)> = key_terms
            .into_iter()
            .zip(val_terms)
            .map(|(k, v)| (self.coerce(k, key_ty), self.coerce(v, val_ty)))
            .collect();
        let key_ty = self.types.settle(key_ty);
        let val_ty = self.types.settle(val_ty);
        let ty = self.types.open_mut().map(key_ty, val_ty);
        self.lower_map(&pairs, ty, at)
    }

    fn tuple_literal(
        &mut self,
        at: NodeRef,
        items: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let elem_hints: Vec<Option<OpenTy>> = hint
            .map(|h| self.peel(h))
            .and_then(|asked| {
                self.types
                    .tables()
                    .1
                    .ty(asked)
                    .tuple_arm(items.len())
                    .map(|(_, elems)| elems.iter().copied().map(Some).collect())
            })
            .unwrap_or_else(|| vec![None; items.len()]);
        let mut terms = Vec::with_capacity(items.len());
        for (&item, &elem_hint) in items.iter().zip(&elem_hints) {
            terms.push(self.infer(item, elem_hint));
        }
        if let Some(why) = self.cause(&terms) {
            return self.broken(why, at, terms);
        }
        let elem_tys: Vec<OpenTy> = terms
            .iter()
            .map(|&term| {
                let ty = self.ty_of(term);
                self.types.settle(ty)
            })
            .collect();
        let ty = self.types.open_mut().tuple(elem_tys);
        self.lower_tuple(&terms, ty, at)
    }

    fn tuple_index(&mut self, at: NodeRef, of: Node<'a, Expr>, index: usize) -> DraftTerm {
        let base = self.infer(of, None);
        if let Some(why) = self.cause(&[base]) {
            return self.broken(why, at, vec![base]);
        }
        let base_ty = self.ty_of(base);
        let ty = self.types.settle(base_ty);
        let (is_optional, elems) = {
            let unrefined = self.types.tables().1.ty(ty).unrefined();
            (
                unrefined.holds_none(),
                unrefined.as_tuple().map(<[OpenTy]>::to_vec),
            )
        };
        if let Some(elems) = elems {
            if let Some(&elem_ty) = elems.get(index) {
                return self.lower_tuple_index(base, index, elem_ty, at);
            }
            let what = CitedText::new()
                .text(&format!(
                    "tuple index `.{index}` is out of bounds for a {}-element tuple ",
                    elems.len()
                ))
                .then(&self.types.said(ty));
            return self.fail(error_code!(TypesCode::Field), at, what, vec![base]);
        }
        let what = if is_optional {
            CitedText::new()
                .text(&format!(
                    "tuple index `.{index}` cannot be read directly on optional "
                ))
                .then(&self.types.said(ty))
                .text("; match it first")
        } else {
            CitedText::new()
                .text(&format!("tuple index `.{index}` requires a tuple, not "))
                .then(&self.types.said(ty))
        };
        self.fail(error_code!(TypesCode::Field), at, what, vec![base])
    }

    fn brackets(
        &mut self,
        at: NodeRef,
        items: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
        form: CollectionKind,
    ) -> DraftTerm {
        let asked = hint.map(|hint| self.peel(hint));
        if let Some(asked) = asked
            && items.is_empty()
            && form.is_set()
        {
            let ty = self.types.tables().1.ty(asked);
            if ty.reads_empty_map() {
                return self.lower_empty_map(asked, at);
            }
            if let Some((map_ty, _, _)) = ty.map_arm()
                && ty.collection_arm(CollectionKind::Set).is_none()
            {
                let map_ty_id = map_ty.unrefined().id();
                return self.lower_empty_map(map_ty_id, at);
            }
        }
        let asked = self.asked_member(hint, form);
        if asked.is_none() {
            let other = if form.is_set() {
                CollectionKind::List
            } else {
                CollectionKind::Set
            };
            // Names of members asked of the other kind read as those
            // members, and the kind is the one mismatch.
            if let Some(member) = self.asked_member(hint, other)
                && self.asks_member(member).is_some()
            {
                return self.other_brackets(at, items, member, form);
            }
        }
        let terms = self.alike(items, asked);
        if let Some(why) = self.cause(&terms) {
            return self.broken(why, at, terms);
        }
        let each_asked = asked.filter(|asked| {
            terms.iter().all(|term| {
                let ty = self.ty_of(*term);
                self.types.within(ty, *asked)
            })
        });
        let mut member = match (each_asked, terms.first()) {
            (Some(asked), _) => asked,
            (None, Some(first)) => self.ty_of(*first),
            (None, None) => asked.unwrap_or_else(|| self.types.fresh_one()),
        };
        let rest = if each_asked.is_some() {
            &[][..]
        } else {
            terms.get(1..).unwrap_or_default()
        };
        for term in rest {
            let ty = self.ty_of(*term);
            match self.types.join(member, ty).found() {
                Ok(Some(joined)) => member = joined,
                Ok(None) => {
                    let (one, other) = (self.types.said(member), self.types.said(ty));
                    let state = if self.provides(member) && self.provides(ty) {
                        ": state the type of the collection, as a result or a parameter does"
                    } else {
                        ""
                    };
                    let what = CitedText::new()
                        .text("the members written here are of one type, and these are a ")
                        .then(&one)
                        .text(" and a ")
                        .then(&other)
                        .text(state);
                    let at = self.node_of(*term);
                    return self.fail(error_code!(TypesCode::Mismatch), at, what, terms);
                }
                Err(why) => return self.broken(why, at, terms),
            }
        }
        if let Some(asked) = asked
            && self.types.within(member, asked)
        {
            member = asked;
        }
        let terms: Vec<DraftTerm> = terms
            .into_iter()
            .map(|term| self.coerce(term, member))
            .collect();
        let member = self.types.settle(member);
        if form.is_set() {
            let ty = self.types.open_mut().set(member);
            self.lower_set(&terms, ty, at)
        } else {
            let ty = self.types.open_mut().list(member);
            self.lower_list(&terms, ty, at)
        }
    }

    /// A set written where a list of members is asked, or a list where a
    /// set of them is: each item read as `member`, a member of the
    /// collection asked, and one mismatch that says how to write it.
    fn other_brackets(
        &mut self,
        at: NodeRef,
        items: &[Node<'a, Expr>],
        member: OpenTy,
        written: CollectionKind,
    ) -> DraftTerm {
        let terms: Vec<DraftTerm> = (items.iter())
            .map(|item| self.infer(*item, Some(member)))
            .collect();
        if let Some(why) = self.cause(&terms) {
            return self.broken(why, at, terms);
        }
        let what = if written.is_set() {
            "a list is asked here, and this is a set: write it `[a, b]`, its members in the order the list keeps"
        } else {
            "a set is asked here, and this is a list: write it `{ a, b }`"
        };
        self.fail(error_code!(TypesCode::Mismatch), at, what, terms)
    }

    fn holders(&mut self, hint: Option<OpenTy>) -> Vec<NameHolder> {
        let Some(hint) = hint else {
            return Vec::new();
        };
        let ty = self.peel(hint);
        self.types.tables().1.ty(ty).name_holders()
    }

    fn members_asked(&mut self, name: &Name, hint: Option<OpenTy>) -> Option<(Vec<Sym>, Sym)> {
        let holders = self.holders(hint);
        let symbols = self.types.tables().0.names().symbols();
        let first = holders.first()?.symbol();
        let member = |holder: &NameHolder| holder.member(name, symbols);
        let mut among: Vec<Sym> = holders.iter().filter_map(member).collect();
        among.dedup();
        Some((among, first))
    }

    fn two_ways(
        &mut self,
        name: &Name,
        scoped: Sym,
        node: NodeRef,
        hint: Option<OpenTy>,
    ) -> Option<Reported> {
        let (among, _) = self.members_asked(name, hint)?;
        let member = *among.first()?;
        let symbols = self.types.tables().0.names().symbols();
        let what = CitedText::new()
            .text("`")
            .text(name.as_str())
            .text("` is both the ")
            .text(scoped.kind().text())
            .text(" ")
            .cite(symbols.path(scoped))
            .text(" and the ")
            .text(member.kind().text())
            .text(" ")
            .cite(symbols.path(member))
            .text(" asked here: write the ")
            .text(member.kind().text())
            .text(" by its enum's path, or rename the other");
        let span = self.types.tables().0.names().files().span(node);
        Some(Reported::new(
            error_code!(NamesCode::Ambiguous),
            span,
            what.into(),
        ))
    }

    fn asked_variant(
        &mut self,
        name: &Name,
        found: Resolution,
        node: NodeRef,
        hint: Option<OpenTy>,
    ) -> Result<Resolution, (Sym, Reported)> {
        match &found {
            Resolution::Is(scoped) if StateName::of(*scoped).is_some() => {}
            Resolution::Is(scoped) => match self.two_ways(name, *scoped, node, hint) {
                Some(why) => return Err((*scoped, why)),
                None => return Ok(found),
            },
            Resolution::Missed(why) if why.asked_enum_may_name() => {}
            Resolution::Missed(_) | Resolution::Later => return Ok(found),
        }
        let Some((among, first)) = self.members_asked(name, hint) else {
            return Ok(found);
        };
        Ok(match among[..] {
            [] => Resolution::Missed(Miss::NoMember { of: first }),
            [one] => Resolution::Is(one),
            [..] => {
                let variants = among.iter().filter_map(|one| VariantId::of(*one));
                Resolution::Missed(Miss::Ambiguous {
                    among: variants.collect(),
                })
            }
        })
    }

    pub(super) fn path(&mut self, at: NodeRef, path: &PathAt, hint: Option<OpenTy>) -> DraftTerm {
        let member = hint.and_then(|hint| {
            let peeled = self.peel(hint);
            let field = self.types.tables().1.ty(peeled).member_field();
            field.map(|field| (field, hint))
        });
        if let Some(member) = member
            && let Some(read) = self.member_path(at, path, member)
        {
            return read;
        }
        let (names, reached) = self.resolve(at, path, hint);
        self.reached(at, path, names, &reached, hint)
    }

    pub(super) fn asks_member(&self, ty: OpenTy) -> Option<FieldId> {
        let ty = self.types.tables().1.ty(ty);
        ty.member_field().or_else(|| {
            let (_, of) = ty.peel().element()?;
            self.asks_member(of)
        })
    }

    fn member_path(
        &mut self,
        at: NodeRef,
        path: &PathAt,
        (field, hint): (FieldId, OpenTy),
    ) -> Option<DraftTerm> {
        let found = self.draft.members.iter().find(|(one, _)| *one == field);
        let mut holder = found.map(|(_, of)| *of)?;
        let steps: Vec<(Slot, &Name)> = path.each().collect();
        let mut names = Vec::with_capacity(steps.len());
        let mut fields = Vec::with_capacity(steps.len());
        for (slot, name) in &steps {
            let node = self.at(*slot);
            let Some(one) = self.field_of(holder, name) else {
                if names.is_empty() && path.alone().is_some() {
                    let (found, reached) = self.resolve(at, path, None);
                    if let Some(of) = reached.symbol()
                        && FnId::of(of).is_some()
                    {
                        let term = self.lower_member_path(MemberPath::new([of])?, hint, at);
                        self.named(term, found);
                        return Some(term);
                    }
                }
                let what = CitedText::new()
                    .text("`")
                    .text(name.as_str())
                    .text("` is no field of ")
                    .cite(self.types.tables().0.names().symbols().path(holder))
                    .text(" and no function");
                let why = Reported::new(
                    error_code!(TypesCode::Field),
                    self.types.tables().0.names().files().span(node),
                    what.into(),
                );
                names.push((node, Named::Missed(why.clone())));
                let term = self.broken(why, at, Vec::new());
                self.named(term, names);
                return Some(term);
            };
            names.push((node, Named::Names(one.symbol())));
            fields.push(one.symbol());
            let ty = self.types.tables().0.sigs().of(one).ok().copied();
            let next = ty.and_then(|ty| {
                let ty = self.types.lift(ty);
                self.holder_of(ty)
            });
            if let Some(next) = next {
                holder = next;
            }
        }
        let term = self.lower_member_path(MemberPath::new(fields)?, hint, at);
        self.named(term, names);
        Some(term)
    }

    fn field_of(&self, holder: Sym, name: &Name) -> Option<FieldId> {
        let symbols = self.types.tables().0.names().symbols();
        if let Some(record) = RecordId::of(holder) {
            let mut fields = self
                .types
                .tables()
                .0
                .names()
                .layouts()
                .fields_of(record)?
                .ok()?;
            return fields.find(|one| symbols.get(one.symbol()).name() == name);
        }
        let of = EnumId::of(holder)?;
        let layouts = self.types.tables().0.names().layouts();
        (symbols.variants(of).iter()).find_map(|variant| layouts.payload_field(*variant, name))
    }

    pub(super) fn holder_of(&mut self, ty: OpenTy) -> Option<Sym> {
        let ty = self.types.peel_refined(ty);
        self.types.tables().1.ty(ty).holder()
    }

    pub(super) fn reached(
        &mut self,
        at: NodeRef,
        path: &PathAt,
        names: Vec<(NodeRef, Named)>,
        reached: &Reached,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        ReachedTerm {
            elab: self,
            at,
            path,
            names,
            hint,
        }
        .of(reached)
    }

    /// What `path` reaches where `local` is the nearest local its first
    /// name names.
    fn local_reached(
        &mut self,
        local: BuiltLocal,
        path: &PathAt,
        hint: Option<OpenTy>,
    ) -> (Vec<(NodeRef, Named)>, Reached) {
        let (head_slot, head) = path.head();
        let head_node = self.at(head_slot);
        let symbol = self.draft.build.local_symbol(local);
        let names = vec![(head_node, Named::Names(symbol))];
        // A word names nothing else, so no variant asked here is meant by it.
        let may_name = path.alone().is_some() && FormLocal::reserved(head).is_none();
        if may_name && let Some(why) = self.two_ways(head, symbol, head_node, hint) {
            return (names, Reached::of_two_ways(why));
        }
        (names, Reached::of_local(local))
    }

    pub(super) fn resolve(
        &mut self,
        at: NodeRef,
        path: &PathAt,
        hint: Option<OpenTy>,
    ) -> (Vec<(NodeRef, Named)>, Reached) {
        let (head_slot, head) = path.head();
        let head_node = self.at(head_slot);
        let alone = path.alone().is_some();
        let not_left = |files: &fair_names::layer::Files| {
            let span = files.span(at);
            let what = "the checker reads a name that was not left for it";
            let why = Reported::new(error_code!(NamesCode::Internal), span, what.into());
            (Vec::new(), Reached::missed(why))
        };
        if !self.types.tables().0.names().is_left(head_node) {
            return not_left(self.types.tables().0.names().files());
        }
        if let Some(local) = self.local_named(head) {
            return self.local_reached(local, path, hint);
        }
        // A word alone names no event and no field.
        let word = FormLocal::reserved(head).is_some();
        if alone
            && !word
            && let Some(found) = self.event_named(head, hint)
        {
            return self.event(head, found, head_node, hint);
        }
        let own = match if word { Ok(None) } else { self.own_field(head) } {
            Ok(own) => own,
            Err(why) => {
                let named = Named::Missed(why.clone());
                return (vec![(head_node, named)], Reached::missed(why));
            }
        };
        if let Some(field) = own {
            let names = vec![(head_node, Named::Names(field.symbol()))];
            if alone && let Some(why) = self.two_ways(head, field.symbol(), head_node, hint) {
                return (names, Reached::of_two_ways(why));
            }
            return (names, Reached::of_own(field));
        }
        let asks_a_name = hint.is_some_and(|ty| {
            let ty = self.types.peel_refined(ty);
            self.types.tables().1.ty(ty).asks_a_name()
        });
        let steps = if asks_a_name && !self.draft.visible_names {
            self.types.tables().0.names().selected(path, Wants::Any)
        } else {
            self.types.tables().0.names().steps(path, Wants::Any)
        };
        let Some(steps) = steps else {
            return not_left(self.types.tables().0.names().files());
        };
        let split = steps.split;
        let mut names: Vec<(NodeRef, Named)> = (split.settled.iter())
            .map(|(slot, named)| (self.at(*slot), named.clone()))
            .collect();
        let here = self.at(split.last);
        let last = if alone && !word {
            match self.asked_variant(head, steps.last, here, hint) {
                Ok(found) => found,
                Err((scoped, why)) => {
                    names.push((here, Named::Names(scoped)));
                    return (names, Reached::of_two_ways(why));
                }
            }
        } else {
            steps.last
        };
        match last {
            Resolution::Is(found) => {
                names.push((here, Named::Names(found)));
                (names, Reached::of_symbol(found))
            }
            Resolution::Missed(miss) => {
                let written = split.written;
                let result: &str = FormLocal::Result.into();
                let why = if split.base.is_none() && written.as_str() == result && self.reads_this()
                {
                    let what = "a definition's value is `answer`, under the definition and in a \
                                    rule on its op: write `answer`";
                    let span = self.types.tables().0.names().files().span(here);
                    let why = Reported::new(error_code!(NamesCode::Unresolved), span, what.into());
                    let broken = Miss::Broken(why);
                    self.misses(&mut names, here, &split, &broken)
                } else {
                    self.misses(&mut names, here, &split, &miss)
                };
                let reached = if miss.is_ambiguous() {
                    Reached::of_two_ways(why)
                } else {
                    Reached::missed(why)
                };
                (names, reached)
            }
            Resolution::Later => match split.base {
                Some(base) => (names, Reached::of_value(base, split.members())),
                None => (names, Reached::Instance),
            },
        }
    }

    fn event(
        &mut self,
        head: &Name,
        found: Sym,
        node: NodeRef,
        hint: Option<OpenTy>,
    ) -> (Vec<(NodeRef, Named)>, Reached) {
        let when = self.draft.events.is_when();
        let scoped = when
            .then(|| self.types.tables().0.names().alone_at(node))
            .flatten();
        if let Some(other) = scoped
            && let Some(why) = self.two_ways(head, other, node, hint)
        {
            return (vec![(node, Named::Names(other))], Reached::of_two_ways(why));
        }
        let names = vec![(node, Named::Names(found))];
        (names, Reached::of_symbol(found))
    }

    fn misses(
        &self,
        names: &mut Vec<(NodeRef, Named)>,
        here: NodeRef,
        split: &Split<'_>,
        miss: &Miss,
    ) -> Reported {
        let why = self
            .types
            .tables()
            .0
            .names()
            .missed(here, split.written, miss.clone());
        names.push((here, Named::Missed(why.clone())));
        names.extend(
            split
                .resting(&why)
                .map(|(slot, named)| (self.at(slot), named)),
        );
        why
    }

    fn stated(&mut self, of: StatedId) -> Option<OpenTy> {
        let ty = stated_ty(self.types.tables().0, of)?;
        Some(self.types.lift(ty))
    }

    fn stated_of<V: Signs<Sig = TyId>>(&mut self, of: V) -> Option<OpenTy> {
        let ty = *self.types.tables().0.sigs().of(of).ok()?;
        Some(self.types.lift(ty))
    }

    fn asks_name(&mut self, hint: Option<OpenTy>) -> bool {
        let asked = hint.map(|hint| self.peel(hint));
        asked.is_some_and(|asked| self.types.tables().1.ty(asked).asks_a_name())
    }

    /// Whether `hint` asks a sum with a reference as an arm, and no arm takes the
    /// value `read` that a name written there stands for: the name itself is meant.
    fn means_an_arm(&mut self, hint: Option<OpenTy>, read: DraftTerm) -> bool {
        let Some(asked) = hint.map(|hint| self.peel(hint)) else {
            return false;
        };
        let arms = self.types.tables().1.ty(asked).arms_of();
        if arms.len() < 2 || !arms.into_iter().any(|arm| arm.peel().asks_a_name()) {
            return false;
        }
        if self.cause(&[read]).is_some() {
            return true;
        }
        let had = self.ty_of(read);
        self.trial(|elab| {
            let fit = elab.types.fit(had, asked);
            (matches!(fit, Fit::No(_)), fair_types::Trial::Discard)
        })
    }

    fn asks_kind(&mut self, hint: Option<OpenTy>) -> bool {
        let asked = hint.map(|hint| self.peel(hint));
        asked.is_some_and(|asked| self.types.tables().1.ty(asked).asks_kinds())
    }

    /// The record of which `symbol` names a value, or which it is an alias of.
    pub(super) fn named_record(&mut self, symbol: Sym) -> Option<RecordId> {
        let stated = match AliasId::of(symbol) {
            Some(alias) => {
                (self.types.tables().0.sigs().of(alias).ok().copied()).map(|ty| self.types.lift(ty))
            }
            None => match StatedId::of(symbol) {
                Some(of @ (StatedId::Const(_) | StatedId::Value(_))) => self.stated(of),
                Some(StatedId::Var(_)) | None => None,
            },
        };
        let record = stated.and_then(|ty| self.types.tables().1.ty(ty).named_record());
        record.or_else(|| self.line_record(ValueId::of(symbol)?))
    }

    fn node_name_ty(&mut self, symbol: Sym) -> OpenTy {
        let record = self.named_record(symbol);
        let kind = fair_names::symbols::Holder::Decl(symbol).kind();
        match (record, kind) {
            (Some(record), _) => self.types.names_of(vec![record]),
            (None, Some(kind)) => self.types.open_mut().of_kind(kind),
            (None, None) => self.types.open_mut().any_name(),
        }
    }

    fn node_name(&mut self, at: NodeRef, symbol: Sym) -> DraftTerm {
        let ty = self.node_name_ty(symbol);
        self.lower_node_name(symbol, ty, at)
    }

    fn fits_asked(&mut self, had: OpenTy, asked: OpenTy) -> bool {
        self.trial(|elab| {
            let fit = elab.types.fit(had, asked);
            (
                matches!(fit, Fit::Fits(_) | Fit::Owed(_)),
                fair_types::Trial::Discard,
            )
        })
    }

    fn no_node_named(&mut self, at: NodeRef, symbol: Sym, ty: OpenTy) -> DraftTerm {
        let (said, of) = (self.types.said(ty), self.types.tables().0.names().symbols());
        let what = CitedText::new()
            .cite(of.path(symbol))
            .text(" is a ")
            .then(&said)
            .text(
                ", which names no node, and a name is asked here: name the node, or a value of a \
                 node or member reference",
            );
        self.fail(error_code!(TypesCode::Mismatch), at, what, Vec::new())
    }

    fn instance_prefix(&self) -> Option<String> {
        if self.draft.itself.is_some() {
            return Some("self".to_owned());
        }
        let instance = self.draft.instance?;
        let place = self.place(instance)?;
        let symbols = self.types.tables().0.names().symbols();
        let mut parts = Vec::new();
        match place.root {
            PlaceRoot::Held(StatePlace::Var(var)) => {
                parts.push(symbols.get(var.symbol()).name().as_str().to_owned());
            }
            PlaceRoot::Held(StatePlace::Instance(machine)) => {
                parts.push(symbols.get(machine.symbol()).name().as_str().to_owned());
            }
            PlaceRoot::Local(local) => {
                let sym = self.draft.build.local_symbol(local);
                if EachId::of(sym).is_some() {
                    parts.push(symbols.get(sym).name().as_str().to_owned());
                } else {
                    let machine = MachineId::of(self.draft.owner).or_else(|| {
                        fair_names::symbols::Holder::Decl(self.draft.owner)
                            .parent(symbols)
                            .and_then(MachineId::of)
                    })?;
                    parts.push(symbols.get(machine.symbol()).name().as_str().to_owned());
                }
            }
            PlaceRoot::Held(StatePlace::Store(_)) => return None,
        }
        for field in place.fields {
            parts.push(symbols.get(field.symbol()).name().as_str().to_owned());
        }
        Some(parts.join("."))
    }

    fn place_and_node(&mut self, at: NodeRef, symbol: Sym, value_ty: OpenTy) -> DraftTerm {
        let said = self.types.said(value_ty);
        let symbols = self.types.tables().0.names().symbols();
        let name = symbols.get(symbol).name().as_str().to_owned();
        let path = symbols.path(symbol);
        let kind = symbol.kind().text();
        let mut what = CitedText::new()
            .text("`")
            .text(&name)
            .text("` fits here as both the ")
            .text(kind)
            .text(" ")
            .cite(path.clone())
            .text(" and its value of type ")
            .then(&said);
        if FieldId::of(symbol).is_some() {
            what = match self.instance_prefix() {
                Some(prefix) => what
                    .text(": write `")
                    .text(&prefix)
                    .text(".")
                    .text(&name)
                    .text("` for its value, or ")
                    .cite(path)
                    .text(" for the field"),
                None => what
                    .text(": bind its value with `match` for its value, or write ")
                    .cite(path)
                    .text(" for the field"),
            };
        } else {
            what = what
                .text(": bind its value with `match ")
                .text(&name)
                .text(" | @x → …` for its value, or narrow the reference type asked for the ")
                .text(kind);
        }
        self.fail(error_code!(NamesCode::Ambiguous), at, what, Vec::new())
    }

    /// Where `hint` asks a reference, chooses between reading `place` as its
    /// value and naming `symbol` as a node: where one fits what is asked, that
    /// one stands; where both fit, reports an ambiguity error that says how to
    /// write each.
    fn place_or_node(
        &mut self,
        at: NodeRef,
        symbol: Sym,
        hint: Option<OpenTy>,
        place: impl FnOnce(&mut Self) -> DraftTerm,
    ) -> DraftTerm {
        if !self.asks_name(hint) {
            return place(self);
        }
        let Some(asked) = hint else {
            return place(self);
        };
        let value = place(self);
        if self.cause(&[value]).is_some() {
            return value;
        }
        let value_ty = self.ty_of(value);
        let node_ty = self.node_name_ty(symbol);
        let value_fits = self.fits_asked(value_ty, asked);
        let node_fits = self.fits_asked(node_ty, asked);
        match (value_fits, node_fits) {
            (true, false) => value,
            (false, true) => self.lower_node_name(symbol, node_ty, at),
            (true, true) => self.place_and_node(at, symbol, value_ty),
            (false, false) => {
                let peeled = self.peel(value_ty);
                match self.types.tables().1.ty(peeled).naming() {
                    Naming::Node => value,
                    Naming::NoNode => self.no_node_named(at, symbol, value_ty),
                    Naming::Plain => self.lower_node_name(symbol, node_ty, at),
                }
            }
        }
    }

    fn line_record(&self, of: ValueId) -> Option<RecordId> {
        let names = self.types.tables().0;
        let at = names.names().symbols().at(of);
        let head = self
            .types
            .tables()
            .0
            .names()
            .files()
            .node(at)?
            .head()
            .ok()?;
        let found = names.names().symbol_at(head.record().last())?;
        RecordId::of(names.names().layouts().named(found).ok()?)
    }

    pub(super) fn alone(&mut self, at: NodeRef, callee: Callee, hint: Option<OpenTy>) -> DraftTerm {
        NamedAlone {
            elab: self,
            at,
            callee,
            hint,
        }
        .of(callee)
    }

    fn called_bare(
        &mut self,
        at: NodeRef,
        callee: Callee,
        sig: Option<FnSig>,
        hint: Option<OpenTy>,
    ) -> Option<DraftTerm> {
        let bare = sig.as_ref().is_some_and(|sig| sig.params.is_empty());
        bare.then(|| match self.called(at, callee, sig, (&[], &[])) {
            Ok(signed) => self.apply(at, signed, &[], hint),
            Err(failed) => failed,
        })
    }

    fn unargued(&mut self, at: NodeRef, callee: Callee) -> DraftTerm {
        let path = self.types.tables().0.names().symbols().path(callee);
        let what = CitedText::new()
            .cite(path)
            .text(" takes arguments, and it is not called here");
        self.fail(error_code!(TypesCode::Form), at, what, Vec::new())
    }

    pub(super) fn of_symbol(
        &mut self,
        at: NodeRef,
        symbol: Sym,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        self.of_symbol_named(at, symbol, hint, false)
    }

    fn of_symbol_named(
        &mut self,
        at: NodeRef,
        symbol: Sym,
        hint: Option<OpenTy>,
        bare: bool,
    ) -> DraftTerm {
        let symbols = self.types.tables().0.names().symbols();
        if let Some(why) = symbols.broken(symbol) {
            let why = why.clone();
            return self.broken(why, at, Vec::new());
        }
        let read = match ValueForm::of(symbol) {
            Some(form) => OfValue {
                elab: self,
                at,
                symbol,
                hint,
                bare,
            }
            .of(form),
            None => self.no_value(at, symbol, hint),
        };
        if self.means_an_arm(hint, read) {
            return self.node_name(at, symbol);
        }
        read
    }

    fn lost(&mut self, at: NodeRef, symbol: Sym) -> DraftTerm {
        let path = self.types.tables().0.names().symbols().path(symbol);
        let what = CitedText::new()
            .cite(path)
            .text(" states no type the checker reads");
        self.fail(error_code!(TypesCode::Form), at, what, Vec::new())
    }

    fn no_value(&mut self, at: NodeRef, symbol: Sym, hint: Option<OpenTy>) -> DraftTerm {
        if self.asks_name(hint) {
            return self.node_name(at, symbol);
        }
        let path = self.types.tables().0.names().symbols().path(symbol);
        if InterfaceId::of(symbol).is_some() {
            let what = CitedText::new().cite(path).text(
                " is an interface, which has no values of its own: build a value of a type that \
                 provides it",
            );
            return self.fail(error_code!(TypesCode::Interface), at, what, Vec::new());
        }
        let what = CitedText::new()
            .cite(path)
            .text(" is the ")
            .text(symbol.kind().text())
            .text(" of that name, where a value is meant");
        self.fail(error_code!(TypesCode::Form), at, what, Vec::new())
    }

    fn subset_set(
        &mut self,
        at: NodeRef,
        subset: SubsetId,
        hint: Option<OpenTy>,
    ) -> Option<DraftTerm> {
        let asked = self.peel(hint?);
        let (kind, member) = self.types.tables().1.ty(asked).element()?;
        let member = kind.is_set().then_some(member)?;
        let (_, held, ty) = self.subset_in(subset, member)?;
        let layouts = self.types.tables().0.names().layouts();
        if held.iter().any(|variant| layouts.carries(*variant)) {
            let is = self.types.open_mut().type_value(ty);
            return Some(self.lower_type_value(ty, is, at));
        }
        let each: Vec<DraftTerm> = held
            .iter()
            .map(|variant| {
                let term = self.build_variant(at, *variant, std::iter::empty(), None);
                self.coerce(term, ty)
            })
            .collect();
        let set = self.types.open_mut().set(ty);
        Some(self.lower_set(&each, set, at))
    }

    fn field(
        &mut self,
        whole: Node<'a, Expr>,
        of: Node<'a, Expr>,
        member: Node<'a, Member>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        if let Some(steps) = whole.path() {
            self.path(whole.at(), &PathAt::steps(steps), hint)
        } else {
            let base = self.infer(of, None);
            self.member(base, member.at(), member.name())
        }
    }

    pub(super) fn member(&mut self, base: DraftTerm, at: NodeRef, written: &Name) -> DraftTerm {
        if let Some(why) = self.cause(&[base]) {
            let is = Named::Missed(why.clone());
            let term = self.broken(why, at, vec![base]);
            self.named(term, vec![(at, is)]);
            return term;
        }
        let signed = self.types.tables().0.sigs();
        if let Some(gave) = self.draft.build.term_ref(base).gave_member(written, signed) {
            return match gave {
                Ok((result, named)) => {
                    let ty = self.gives(base, result);
                    let term = self.lower_gave(base, ty, at);
                    self.named(term, vec![(at, Named::Names(named))]);
                    term
                }
                Err(fair_terms::GaveMiss::None(sym)) => {
                    let path = self.types.tables().0.names().symbols().path(sym);
                    let what = CitedText::new()
                        .cite(path)
                        .text(" gives no ")
                        .text(written.as_str());
                    self.fail(error_code!(TypesCode::Field), at, what, vec![base])
                }
                Err(fair_terms::GaveMiss::Stream(sym)) => {
                    let path = self.types.tables().0.names().symbols().path(sym);
                    let what = CitedText::new()
                        .cite(path)
                        .text(" answers a stream, so `")
                        .text(written.as_str())
                        .text("` has no single value");
                    self.fail(error_code!(TypesCode::Form), at, what, vec![base])
                }
            };
        }
        match self.read_member(
            base,
            MemberKey::Name(written),
            written,
            at,
            NoField::miss_by_name,
        ) {
            Ok((term, found)) => {
                let is = Named::Names(found.symbol());
                self.named(term, vec![(at, is)]);
                self.narrowed(term)
            }
            Err(why) => {
                let term = self.broken(why.clone(), at, vec![base]);
                let missed = Named::Missed(why);
                self.named(term, vec![(at, missed)]);
                term
            }
        }
    }

    /// The type of what the step's call `made` gives, where its callee's line
    /// states `stated`.
    fn gives(&mut self, made: DraftTerm, stated: TyId) -> OpenTy {
        let gives = self.draft.step_gives.get(&made).copied();
        gives.unwrap_or_else(|| self.types.lift(stated))
    }

    pub(super) fn field_named(&mut self, base: DraftTerm, found: Sym, at: NodeRef) -> DraftTerm {
        let symbols = self.types.tables().0.names().symbols();
        let Some(field) = FieldId::of(found) else {
            let what = CitedText::new()
                .text("the field ")
                .cite(symbols.path(found))
                .text(" states no type");
            return self.fail(error_code!(TypesCode::Form), at, what, vec![base]);
        };
        let written = symbols.get(field.symbol()).name().clone();
        match self.read_member(
            base,
            MemberKey::Field(field),
            &written,
            at,
            NoField::miss_of_field,
        ) {
            Ok((term, _)) => self.narrowed(term),
            Err(why) => self.broken(why, at, vec![base]),
        }
    }

    pub(super) fn field_private(&self, field: FieldId, at: NodeRef) -> Option<Reported> {
        let names = self.types.tables().0.names();
        let symbols = names.symbols();
        let caller = symbols.module_of(self.draft.owner);
        if symbols.seen_from(field.symbol(), caller) {
            return None;
        }
        let fair_names::symbols::FieldOwner::Record(record) = symbols.owner(field) else {
            return None;
        };
        let is_opaque = names
            .files()
            .node(symbols.at(record))
            .and_then(|node| node.head().ok())
            .is_some_and(fair_syntax::InStore::is_opaque);
        if !is_opaque {
            return None;
        }
        let span = names.files().span(at);
        let what = CitedText::new()
            .text("field ")
            .cite(symbols.path(field.symbol()))
            .text(" is private to its folder");
        Some(Reported::new(
            error_code!(NamesCode::Private),
            span,
            what.into(),
        ))
    }

    fn read_member(
        &mut self,
        base: DraftTerm,
        key: MemberKey<'_>,
        written: &Name,
        at: NodeRef,
        wording: impl FnOnce(
            NoField<Infer>,
            OpenTy,
            &CitedText<Cited>,
            Span,
            &mut dyn FnMut(OpenTy) -> CitedText<Cited>,
        ) -> Miss,
    ) -> Result<(DraftTerm, FieldId), Reported> {
        let whole = self.ty_of(base);
        let ty = self.types.peel_refined(whole);
        let read = self.types.member(ty, key);
        match read.and_then(|read| read.joined(|a, b| self.joined(a, b))) {
            Ok(joined) => {
                for field in std::iter::once(joined.first).chain(joined.rest.iter().copied()) {
                    if let Some(why) = self.field_private(field, at) {
                        return Err(why);
                    }
                }
                let of = (joined.of).of(base, |base, record| self.coerce(base, record));
                let found = joined.first;
                let term = if joined.rest.is_empty() {
                    let term = self.lower_field(of, found, joined.ty, at);
                    self.after_step(of, term, found, joined.ty, at)
                } else {
                    let fields = std::iter::once(found).chain(joined.rest).collect();
                    self.lower_arm_field(of, fields, joined.ty, at)
                };
                Ok((term, found))
            }
            Err(unread) => {
                let span = self.types.tables().0.names().files().span(at);
                let said = key.said(self.types.tables().0.names().symbols());
                let miss = wording(unread, whole, &said, span, &mut |ty| self.types.said(ty));
                Err(self.types.tables().0.names().missed(at, written, miss))
            }
        }
    }

    fn prime(&mut self, at: NodeRef, of: Node<'a, Expr>, hint: Option<OpenTy>) -> DraftTerm {
        let said = std::mem::take(&mut self.draft.facts);
        let term = self.infer(of, hint);
        self.draft.facts = said;
        if let Some(why) = self.cause(&[term]) {
            return self.broken(why, at, vec![term]);
        }
        let stored = self
            .draft
            .build
            .term_ref(term)
            .refers()
            .and_then(ValueId::of)
            .map(|id| Place {
                root: PlaceRoot::Held(StatePlace::Store(id)),
                fields: Vec::new(),
            });
        match stored.or_else(|| self.place(term)) {
            Some(place) if self.stepped(place.root) => {
                let ty = self.ty_of(term);
                let after = self.lower_prime(place, ty, at);
                let read = self.draft.build.take_place_settles(term);
                self.named(after, read);
                self.narrowed(after)
            }
            Some(_) | None => {
                let what = "`'` reads what a var, an instance a machine runs over, what an \
                            effect is given, a declared value that holds state, or a field of \
                            one holds after the step, and this is none of them";
                self.fail(error_code!(TypesCode::Form), at, what, vec![term])
            }
        }
    }

    fn stepped(&self, root: PlaceRoot<Building>) -> bool {
        let symbols = self.types.tables().0.names().symbols();
        self.draft
            .build
            .place_stepped(root, symbols, self.draft.writes_this)
    }

    fn after_step(
        &mut self,
        base: DraftTerm,
        read: DraftTerm,
        field: FieldId,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        let Some(place) = self.draft.build.term_ref(base).after_field(field) else {
            return read;
        };
        let after = self.lower_prime(place, ty, at);
        let names = self.draft.build.take_place_settles(base);
        self.named(after, names);
        self.narrowed(after)
    }

    pub(super) fn unasked(&mut self, args: &[Node<'a, Expr>]) -> Vec<DraftTerm> {
        args.iter().map(|arg| self.infer(*arg, None)).collect()
    }

    pub(super) fn callee_of(&self, sym: Sym) -> Option<Callee> {
        if let Some(method) = MethodId::of(sym) {
            let framed = self
                .types
                .tables()
                .0
                .sigs()
                .of(method)
                .is_ok_and(|sig| sig.framed);
            return Some(if framed {
                Callee::Made(StepMade::Method(method))
            } else {
                Callee::Method(method)
            });
        }
        Callee::of(sym)
    }

    fn inherent_method_on(&self, ty: OpenTy, name: &Name) -> Option<(MethodId, Vec<OpenTy>)> {
        let (owner, args) = match self.types.tables().1.kind(ty) {
            TyForm::Record(rec) => (Provider::Record(rec.of), rec.args.to_vec()),
            TyForm::Enum(en) => (Provider::Enum(en.of), en.args.to_vec()),
            TyForm::Opaque(al) => (Provider::Alias(al.0), Vec::new()),
            _ => return None,
        };
        let method = self
            .types
            .tables()
            .0
            .names()
            .symbols()
            .named::<MethodId>(owner, name)?;
        Some((method, args))
    }

    fn call(
        &mut self,
        at: NodeRef,
        callee: Node<'a, Expr>,
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let (head, written) = callee.type_head();
        let written: Vec<Node<'a, Expr>> = written.collect();
        let field = head.member_read();
        let Some(steps) = head.path() else {
            if let Some((of, member)) = field {
                let value = self.infer(of, None);
                return self.call_on_value(
                    at,
                    value,
                    (member.at(), member.name()),
                    &written,
                    Some(args),
                    hint,
                );
            }
            let parts = self.unasked(args);
            let what = "what is called is a function or an effect, named by a path";
            return self.fail(error_code!(TypesCode::Form), at, what, parts);
        };
        let path = PathAt::steps(steps);
        let (names, reached) = self.resolve(head.at(), &path, None);
        let target = reached.symbol().and_then(|sym| self.callee_of(sym));
        let on_value = reached.reads_value();
        if target.is_none()
            && on_value
            && let Some((of, member)) = field
        {
            return self.call_on(at, of, member, &written, args, hint);
        }
        let Some(target) = target else {
            let read = self.reached(head.at(), &path, names, &reached, None);
            let mut parts = vec![read];
            parts.extend(self.unasked(args));
            return if let Some(why) = self.cause(&[read]) {
                self.broken(why, at, parts)
            } else {
                let what = "what is called is a function or an effect";
                self.fail(error_code!(TypesCode::Form), at, what, parts)
            };
        };
        let term = self.invoke(at, target, &written, args, hint);
        self.named(term, names);
        term
    }

    fn sends_optional(&mut self, callee: Callee, terms: &[DraftTerm]) -> Option<CitedText<Cited>> {
        if !self.vocab.is_send(callee) {
            return None;
        }
        let sent = self.ty_of(*terms.first()?);
        let read = self.types.tables().1.ty(sent);
        let one = read
            .element()
            .map_or(read, |(_, of)| self.types.tables().1.ty(of));
        one.holds_none().then(|| self.types.said(sent))
    }

    pub(super) fn invoke(
        &mut self,
        at: NodeRef,
        callee: Callee,
        written: &[Node<'a, Expr>],
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        Invoked {
            elab: self,
            at,
            callee,
            written,
            args,
            hint,
        }
        .of(callee)
    }

    fn signed_call(
        &mut self,
        at: NodeRef,
        callee: Callee,
        sig: Option<FnSig>,
        (written, args): (&[Node<'a, Expr>], &[Node<'a, Expr>]),
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        match self.called(at, callee, sig, (written, args)) {
            Ok(signed) => self.apply(at, signed, args, hint),
            Err(failed) => failed,
        }
    }

    fn not_on_value(&mut self, at: NodeRef, args: &[Node<'a, Expr>]) -> DraftTerm {
        let parts = self.unasked(args);
        let what = "an op is called on a value, `x.Op(v)`";
        self.fail(error_code!(TypesCode::Form), at, what, parts)
    }

    pub(super) fn unserved(&self, op: OpId) -> Option<CitedText<Cited>> {
        let made = self.types.tables().0.sigs().of(op).is_ok_and(OpSig::made);
        made.then(|| {
            fair_sema::flow::carried::made_clause(self.types.tables().0.names().symbols(), op)
                .text(", so no component serves it: call it on a value, `x.Op(v)`")
        })
    }

    fn call_op(&mut self, at: NodeRef, op: OpId, args: &[Node<'a, Expr>]) -> DraftTerm {
        if let Some(what) = self.unserved(op) {
            let parts = self.unasked(args);
            return self.fail(error_code!(TypesCode::Interface), at, what, parts);
        }
        let inputs: Vec<TyId> = self
            .types
            .tables()
            .0
            .sigs()
            .of(op)
            .ok()
            .map_or_default(|sig| sig.inputs.iter().map(|one| one.value.ty).collect());
        let terms = if args.is_empty() {
            Vec::new()
        } else if args.len() == inputs.len() {
            args.iter()
                .zip(inputs)
                .map(|(arg, input)| {
                    let input = self.types.lift(input);
                    self.asked_by(Arose::Input(op), |elab| elab.check(*arg, input))
                })
                .collect()
        } else {
            let parts = self.unasked(args);
            let path = self.types.tables().0.names().symbols().path(op.symbol());
            let expected = match inputs.len() {
                0 => "no value".to_string(),
                1 => "one value".to_string(),
                n => format!("{n} values"),
            };
            let what = CitedText::new()
                .text("the op ")
                .cite(path)
                .text(" takes ")
                .text(&expected)
                .text(", and ")
                .text(&args.len().to_string())
                .text(" are given");
            return self.fail(error_code!(TypesCode::Arity), at, what, parts);
        };
        let truth = self.types.open_mut().base(Base::Bool);
        self.lower_call(Callee::from(op), Box::default(), &terms, truth, at)
    }

    fn call_on(
        &mut self,
        at: NodeRef,
        receiver: Node<'a, Expr>,
        name: Node<'a, Member>,
        written: &[Node<'a, Expr>],
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let Some(steps) = receiver.path() else {
            let parts = self.unasked(args);
            let what = "an op is called on a value, `x.Op(v)`";
            return self.fail(error_code!(TypesCode::Form), at, what, parts);
        };
        let receiver = PathAt::steps(steps);
        let value = self.path(self.at(receiver.head().0), &receiver, None);
        self.call_on_value(
            at,
            value,
            (name.at(), name.name()),
            written,
            Some(args),
            hint,
        )
    }

    fn fail_member(
        &mut self,
        at: NodeRef,
        member: NodeRef,
        why: Reported,
        parts: Vec<DraftTerm>,
    ) -> DraftTerm {
        let failed = self.broken(why.clone(), at, parts);
        self.named(failed, vec![(member, Named::Missed(why))]);
        failed
    }

    fn op_arity_error(
        &mut self,
        (at, member): (NodeRef, NodeRef),
        op: OpId,
        expected: usize,
        given: usize,
        parts: Vec<DraftTerm>,
    ) -> DraftTerm {
        let path = self.types.tables().0.names().symbols().path(op.symbol());
        let takes = match expected {
            0 => "no value".to_string(),
            1 => "one value".to_string(),
            n => format!("{n} values"),
        };
        let what = CitedText::new()
            .text("the op ")
            .cite(path)
            .text(" takes ")
            .text(&takes)
            .text(", and ")
            .text(&given.to_string())
            .text(" are given");
        let failed = self.fail(error_code!(TypesCode::Arity), at, what, parts);
        self.named(failed, vec![(member, Named::Names(op.symbol()))]);
        failed
    }

    pub(super) fn call_on_value(
        &mut self,
        at: NodeRef,
        value: DraftTerm,
        (member, written): (NodeRef, &Name),
        type_args: &[Node<'a, Expr>],
        args: Option<&[Node<'a, Expr>]>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let given = args.unwrap_or_default();
        if let Some(why) = self.cause(&[value]) {
            let mut parts = vec![value];
            parts.extend(self.unasked(given));
            return self.fail_member(at, member, why, parts);
        }
        let had = self.ty_of(value);
        let ty = self.peel(had);
        if let Some((method, owner_args)) = self.inherent_method_on(ty, written) {
            return self.call_inherent_on_value(
                at,
                value,
                (member, method, owner_args),
                type_args,
                args,
                hint,
            );
        }
        if !type_args.is_empty() {
            let mut parts = vec![value];
            parts.extend(self.unasked(given));
            let what = "an interface op takes no type arguments on a call";
            return self.fail(error_code!(TypesCode::Form), at, what, parts);
        }
        self.call_interface_op_on_value(at, value, ty, (member, written), args)
    }

    fn call_interface_op_on_value(
        &mut self,
        at: NodeRef,
        value: DraftTerm,
        ty: OpenTy,
        (member, written): (NodeRef, &Name),
        args: Option<&[Node<'a, Expr>]>,
    ) -> DraftTerm {
        let given = args.unwrap_or_default();
        let settled: Vec<Option<DraftTerm>> = given
            .iter()
            .map(|arg| self.names_place(*arg).then(|| self.infer(*arg, None)))
            .collect();
        let unasked = |elab: &mut Self| -> Vec<DraftTerm> {
            given
                .iter()
                .zip(&settled)
                .map(|(arg, pre)| pre.unwrap_or_else(|| elab.infer(*arg, None)))
                .collect()
        };
        let found = match self.op_on(ty, written, args.map(|_| given.len()), &settled) {
            Ok(found) => found,
            Err(NoOpOn::Ambiguous(what)) => {
                let mut parts = vec![value];
                parts.extend(unasked(self));
                let span = self.files.span(at);
                let why = Reported::new(error_code!(NamesCode::Ambiguous), span, what.into());
                return self.fail_member(at, member, why, parts);
            }
            Err(NoOpOn::RestsOn(why)) => {
                let mut parts = vec![value];
                parts.extend(unasked(self));
                return self.fail_member(at, member, why, parts);
            }
        };
        let Some(OpOn {
            op,
            answer,
            interface,
        }) = found
        else {
            let mut parts = vec![value];
            parts.extend(unasked(self));
            let said = self.types.said(ty);
            let what = CitedText::new()
                .text("`")
                .text(written.as_str())
                .text("` is called on a ")
                .then(&said)
                .text(
                    ", which provides no op of that name: an op is called on a value of a type \
                     that provides its interface",
                );
            let why = Reported::new(
                error_code!(TypesCode::Form),
                self.files.span(at),
                what.into(),
            );
            return self.fail_member(at, member, why, parts);
        };
        let sig = match self.types.tables().0.sigs().of(op) {
            Ok(sig) => sig.clone(),
            Err(why) => {
                let why = why.clone();
                let mut parts = vec![value];
                parts.extend(unasked(self));
                let failed = self.broken(why, at, parts);
                self.named(failed, vec![(member, Named::Names(op.symbol()))]);
                return failed;
            }
        };
        let OpTypes {
            given: of_interface,
            inputs,
            result,
        } = self.op_types(op, interface);
        let (receiver, answer, types) = if let Some((answer, of_provider)) = answer {
            (value, Some(answer), of_provider)
        } else {
            let types = of_interface.into_iter().map(TypeArg::Is).collect();
            (self.coerce(value, interface), None, types)
        };
        let mut terms = vec![receiver];
        if args.is_none() && sig.made() {
            // Bare stepped op call in `do`: no arguments written.
        } else if given.len() == inputs.len() {
            for ((arg, pre), input) in given.iter().zip(&settled).zip(inputs) {
                let read = |elab: &mut Self| match *pre {
                    Some(term) => elab.coerce(term, input),
                    None => elab.check(*arg, input),
                };
                terms.push(self.asked_by(Arose::Input(op), read));
            }
        } else {
            let mut parts = terms;
            parts.extend(unasked(self));
            return self.op_arity_error((at, member), op, inputs.len(), given.len(), parts);
        }
        let callee = Provided::through(op, answer).callee(sig.made());
        let (ty, step_gives) = self.or_made(result, sig.made());
        let term = self.lower_call(callee, types, &terms, ty, at);
        self.draft
            .step_gives
            .extend(step_gives.map(|ty| (term, ty)));
        self.named(term, vec![(member, Named::Names(op.symbol()))]);
        term
    }

    fn declares(&mut self, op: OpId, interface: OpenTy) -> Option<OpenTy> {
        let owner = self.types.tables().0.names().symbols().owner(op);
        let (iface, given) = InterfaceId::headed(self.types.tables().1.ty(interface))
            .map(|(iface, given)| (iface, given.to_vec()))?;
        if iface == owner {
            return Some(interface);
        }
        self.types.included((iface, &given), owner)
    }

    fn op_types(&mut self, op: OpId, interface: OpenTy) -> OpTypes {
        let owner = self.types.tables().0.names().symbols().owner(op);
        let declares = self.declares(op, interface);
        let (iface, given) =
            match declares.and_then(|ty| InterfaceId::headed(self.types.tables().1.ty(ty))) {
                Some((iface, given)) => (iface, given.to_vec()),
                None => (owner, Vec::new()),
            };
        let params = (self
            .types
            .tables()
            .0
            .names()
            .symbols()
            .under::<TypeParamId>(iface))
        .to_vec();
        let sig = self.types.tables().0.sigs().of(op).ok().cloned();
        let mut read = |ty: TyId| {
            let ty = self.types.lift(ty);
            self.types.open_mut().subst(ty, &params, &given)
        };
        let inputs = sig.as_ref().map_or_default(|sig| {
            sig.inputs
                .iter()
                .map(|input| read(input.value.ty))
                .collect()
        });
        let result = (sig.as_ref()).and_then(|sig| sig.result.map(|result| read(result.ty)));
        OpTypes {
            given,
            inputs,
            result,
        }
    }

    fn names_place(&self, node: Node<'a, Expr>) -> bool {
        let Some((head_at, head)) = node.path().and_then(|mut steps| steps.next()) else {
            return false;
        };
        if self.local_named(head).is_some() {
            return true;
        }
        let alone = self.types.tables().0.names().alone_at(head_at);
        matches!(alone, Some(found) if ParamId::of(found).is_some())
    }

    pub(super) fn reads_this(&self) -> bool {
        let word: &str = FormLocal::This.into();
        let this = (self.draft.env.iter())
            .rev()
            .find(|(name, _)| name.as_str() == word);
        this.is_some_and(|(_, local)| self.draft.build.binds_this(*local))
    }

    fn provides(&mut self, ty: OpenTy) -> bool {
        let peeled = self.peel(ty);
        let relation = self.types.relation();
        !relation.provisions_of(peeled).is_empty()
    }

    fn picked<T>(
        &mut self,
        found: Vec<T>,
        arity: Option<usize>,
        settled: &[Option<DraftTerm>],
        on: impl Fn(&T) -> &OpOn,
    ) -> Vec<T> {
        if arity.is_none() && settled.is_empty() {
            return found;
        }
        let takes: Vec<bool> = found
            .iter()
            .map(|one| self.takes(on(one), arity, settled))
            .collect();
        if !takes.contains(&true) {
            return found;
        }
        let kept = found.into_iter().zip(takes);
        kept.filter_map(|(one, takes)| takes.then_some(one))
            .collect()
    }

    fn takes(&mut self, on: &OpOn, arity: Option<usize>, settled: &[Option<DraftTerm>]) -> bool {
        let OpTypes { inputs, .. } = self.op_types(on.op, on.interface);
        if let Some(arity) = arity
            && inputs.len() != arity
        {
            return false;
        }
        inputs
            .into_iter()
            .zip(settled)
            .all(|(input, arg)| match *arg {
                None => true,
                Some(arg) => {
                    let have = self.ty_of(arg);
                    self.types.trial(|mut types| {
                        (types.fit(have, input).fits(), fair_types::Trial::Discard)
                    })
                }
            })
    }

    fn op_on(
        &mut self,
        ty: OpenTy,
        name: &Name,
        arity: Option<usize>,
        settled: &[Option<DraftTerm>],
    ) -> Result<Option<OpOn>, NoOpOn> {
        let of_interface = |elab: &Self, interface: OpenTy| -> Result<Option<OpOn>, Reported> {
            let Some((iface, _)) = InterfaceId::headed(elab.types.tables().1.ty(interface)) else {
                return Ok(None);
            };
            let found = elab
                .types
                .tables()
                .0
                .names()
                .layouts()
                .op(iface, name)
                .or_rests_on()?;
            Ok(found.map(|op| OpOn {
                op,
                answer: None,
                interface,
            }))
        };
        let ty_of = self.types.tables().1.ty(ty);
        let arms: Vec<OpenTy> = ty_of.interfaces().into_iter().map(Ty::id).collect();
        if !arms.is_empty() {
            let mut found: Vec<OpOn> = Vec::new();
            for arm in &arms {
                found.extend(of_interface(self, *arm).map_err(NoOpOn::RestsOn)?);
            }
            let mut keyed: Vec<((OpId, Option<OpenTy>), OpOn)> = (found.into_iter())
                .map(|one| ((one.op, self.declares(one.op, one.interface)), one))
                .collect();
            keyed.sort_by_key(|(key, _)| *key);
            keyed.dedup_by_key(|(key, _)| *key);
            let found = keyed.into_iter().map(|(_, one)| one).collect();
            let found = self.picked(found, arity, settled, |one| one);
            return match provide::one(found) {
                Ok(found) => Ok(found),
                Err((first, second)) => {
                    let (one, other) = (
                        self.types.said(first.interface),
                        self.types.said(second.interface),
                    );
                    Err(NoOpOn::Ambiguous(
                        CitedText::new()
                            .text("two ops of the name would answer, `")
                            .text(name.as_str())
                            .text("` of ")
                            .then(&one)
                            .text(" and of ")
                            .then(&other)
                            .text(": call it on a value of the one interface"),
                    ))
                }
            };
        }
        let provisions = self.types.relation().provisions_of(ty);
        let mut found = Vec::new();
        for provided in provisions {
            let stated = provided.interface;
            let interface = self
                .types
                .open_mut()
                .subst(stated, &provided.params, &provided.args);
            let on = of_interface(self, interface).map_err(NoOpOn::RestsOn)?;
            let Some(OpOn { op, .. }) = on
                .filter(|one| self.types.tables().0.names().symbols().owner(one.op) == provided.of)
            else {
                continue;
            };
            let layer = self.types.tables().0;
            let answer = layer.sigs().answer(provided.by, op).map(|answer| {
                let of = layer.names().symbols().type_params_of(answer.into());
                let given = of.iter().map(|param| {
                    let bound = provided.params.iter().zip(&provided.args);
                    let mut found = bound.filter(|(one, _)| *one == param);
                    (found.next()).map_or(TypeArg::Unread, |(_, ty)| TypeArg::Is(*ty))
                });
                (answer, given.collect())
            });
            let on = OpOn {
                op,
                answer,
                interface,
            };
            found.push((provided.by, on));
        }
        let found = self.picked(found, arity, settled, |(_, on)| on);
        match provide::one(found) {
            Ok(found) => Ok(found.map(|(_, on)| on)),
            Err(((first, _), (second, _))) => {
                let layer = self.types.tables().0;
                let one = layer.types().provision_said(layer.sigs(), first);
                let other = layer.types().provision_said(layer.sigs(), second);
                Err(NoOpOn::Ambiguous(
                    CitedText::new()
                        .text("two provisions of the type would answer, provides ")
                        .then(&one)
                        .text(" and provides ")
                        .then(&other)
                        .text(": call it on a value of the one interface"),
                ))
            }
        }
    }

    fn called(
        &mut self,
        at: NodeRef,
        callee: Callee,
        sig: Option<FnSig>,
        (written, args): (&[Node<'a, Expr>], &[Node<'a, Expr>]),
    ) -> Result<CallSig, DraftTerm> {
        let found = callee.symbol();
        let path = self.types.tables().0.names().symbols().path(found);
        let Some(FnSig { params, result }) = sig else {
            let parts = self.unasked(args);
            let what = CitedText::new()
                .cite(path)
                .text(" states no parameters the checker reads");
            return Err(self.fail(error_code!(TypesCode::Form), at, what, parts));
        };
        let symbols = self.types.tables().0.names().symbols();
        let generic = callee.generic(symbols);
        let of = generic.map_or_else(Vec::new, |of| symbols.type_params_of(of));
        let given: Vec<OpenTy> = if written.is_empty() {
            generic.map_or_else(Vec::new, |generic| self.types.args_of(generic))
        } else {
            let ctx = Ctx {
                file: self.draft.file,
                scope: self.draft.scope,
                owner: self.draft.owner,
            };
            self.types.read_type_args(generic, written, ctx)
        };
        if given.len() != of.len() || args.len() != params.len() {
            let parts = self.unasked(args);
            let what = if given.len() == of.len() {
                CitedText::new()
                    .cite(path)
                    .text(" takes ")
                    .text(&params.len().to_string())
                    .text(" arguments, and ")
                    .text(&args.len().to_string())
                    .text(" are given")
            } else {
                CitedText::new()
                    .cite(path)
                    .text(" takes ")
                    .text(&of.len().to_string())
                    .text(" type arguments, and ")
                    .text(&written.len().to_string())
                    .text(" are given")
            };
            return Err(self.fail(error_code!(TypesCode::Arity), at, what, parts));
        }
        let result = result.map(|result| self.at_types(result, &of, &given));
        let (result, step_gives) = self.or_made(result, callee.makes_step());
        Ok(CallSig {
            callee,
            path,
            of,
            given,
            params,
            result: Some(result),
            step_gives,
        })
    }

    /// The type `stated` on a declaration's line, where its type parameters `of`
    /// are the types `given`.
    fn at_types(&mut self, stated: TyId, of: &[TypeParamId], given: &[OpenTy]) -> OpenTy {
        let stated = self.types.lift(stated);
        self.types.open_mut().subst(stated, of, given)
    }

    /// The type of a call whose line gives `result`, and what the call gives
    /// where a step makes it, since the call itself is then a truth.
    fn or_made(&mut self, result: Option<OpenTy>, made: bool) -> (OpenTy, Option<OpenTy>) {
        match result {
            Some(result) if !made => (result, None),
            gives => (self.types.open_mut().base(Base::Bool), gives),
        }
    }

    /// What `asked` asks once each of the type parameters `slots` is what `said`
    /// says of it. One that nothing is said of yet is an unknown of its own there,
    /// so what is read by the answer says nothing of the parameter by itself.
    fn asked_by_said(
        &mut self,
        asked: OpenTy,
        slots: &[OpenTy],
        said: &[(usize, OpenTy)],
    ) -> OpenTy {
        let said_of = |slot| said.iter().find(|(of, _)| *of == slot);
        let mut each = Vec::with_capacity(slots.len());
        for (slot, var) in slots.iter().enumerate() {
            let ty = said_of(slot).map_or_else(|| self.types.fresh_one(), |(_, ty)| *ty);
            each.push((*var, ty));
        }
        self.trial(|elab| {
            for (var, ty) in each {
                elab.types.bind_ty(var, ty);
            }
            (elab.types.settle(asked), fair_types::Trial::Discard)
        })
    }

    fn mentions(&mut self, have: OpenTy, asked: OpenTy, slots: &[OpenTy]) -> Vec<(usize, OpenTy)> {
        self.types.mentions((have, asked), slots)
    }

    fn joined_all(&mut self, said: &[(usize, OpenTy)]) -> Vec<(usize, OpenTy)> {
        let mut each: Vec<(usize, OpenTy)> = Vec::new();
        for (slot, ty) in said {
            match each.iter_mut().find(|(of, _)| of == slot) {
                Some((_, joined)) => {
                    if let Ok(Some(both)) = self.joined(*joined, *ty) {
                        *joined = both;
                    }
                }
                None => each.push((*slot, *ty)),
            }
        }
        each
    }

    /// Each of `args` read at the type `asked` of it, with what they alone show of the type
    /// parameters `slots`. The type asked of the call says `initial` of them.
    fn arguments(
        &mut self,
        args: &[Node<'a, Expr>],
        asked: &[OpenTy],
        by: &[Arose],
        slots: &[OpenTy],
        initial: Vec<(usize, OpenTy)>,
    ) -> (Vec<DraftTerm>, Vec<(usize, OpenTy)>) {
        let mut read: Vec<Option<DraftTerm>> = vec![None; args.len()];
        let not_shown = initial.len();
        let mut said: Vec<(usize, OpenTy)> = initial;
        for alike in self.in_order(args).chunk_by(|one, other| one.0 == other.0) {
            let so_far = self.joined_all(&said);
            for (_, place) in alike {
                let (Some(arg), Some(asked)) = (args.get(*place), asked.get(*place)) else {
                    continue;
                };
                let hint = Some(self.asked_by_said(*asked, slots, &so_far));
                let term = match by.get(*place) {
                    Some(by) => self.asked_by(*by, |elab| elab.infer(*arg, hint)),
                    None => self.infer(*arg, hint),
                };
                if self.cause(&[term]).is_none() {
                    let have = self.ty_of(term);
                    said.extend(self.mentions(have, *asked, slots));
                }
                if let Some(slot) = read.get_mut(*place) {
                    *slot = Some(term);
                }
            }
        }
        let shown = said.split_off(not_shown);
        (read.into_iter().flatten().collect(), shown)
    }

    /// The places of `written`, values side by side, in the order they are read.
    fn in_order(&mut self, written: &[Node<'a, Expr>]) -> Vec<(Needs, usize)> {
        let needs = written.iter().map(|one| self.needs(*one));
        let mut order: Vec<_> = needs.zip(0..).collect();
        order.sort_unstable();
        order
    }

    /// Each of `written`, values of one type, read as `asked` where that is known.
    /// Where it is not, one that needs to be told is read by those before it.
    fn alike(&mut self, written: &[Node<'a, Expr>], asked: Option<OpenTy>) -> Vec<DraftTerm> {
        let is_known = asked.is_some_and(|ty| {
            let ty = self.types.settle(ty);
            self.types.tables().1.find_var(ty, &|_| true).is_none()
        });
        let mut read: Vec<Option<DraftTerm>> = vec![None; written.len()];
        let mut so_far = None;
        for (needs, place) in self.in_order(written) {
            let Some(one) = written.get(place) else {
                continue;
            };
            let told = so_far.filter(|_| !is_known && needs.is_to_be_told());
            let term = self.infer(*one, told.or(asked));
            if self.cause(&[term]).is_none() {
                let ty = self.ty_of(term);
                let both = so_far.and_then(|so_far| self.joined(so_far, ty).ok().flatten());
                so_far = both.or(so_far).or(Some(ty));
            }
            if let Some(slot) = read.get_mut(place) {
                *slot = Some(term);
            }
        }
        read.into_iter().flatten().collect()
    }

    /// The type of each type parameter of a call of `path`, of which its arguments show `shown`
    /// and the type asked of the call says `by_hint`.
    fn solved(
        &mut self,
        at: NodeRef,
        path: &NodePath,
        slot_count: usize,
        shown: &[(usize, OpenTy)],
        by_hint: &[(usize, OpenTy)],
        read: &[DraftTerm],
    ) -> Result<Vec<(usize, OpenTy)>, DraftTerm> {
        let mut solved = Vec::new();
        for slot in 0..slot_count {
            let of_slot = |said: &[(usize, OpenTy)]| -> Vec<OpenTy> {
                (said.iter().filter(|(of, _)| *of == slot).map(|(_, ty)| *ty)).collect()
            };
            match self.solved_by(&of_slot(shown), &of_slot(by_hint)) {
                Ok(ty) => solved.extend(ty.map(|ty| (slot, ty))),
                Err(Unjoined::Apart(one, other)) => {
                    let what = CitedText::new()
                        .cite(path.clone())
                        .text(" takes values of one type here, and these are");
                    let what = self.not_joined(what, (one, other));
                    let code = error_code!(TypesCode::Mismatch);
                    return Err(self.fail(code, at, what, read.to_vec()));
                }
                Err(Unjoined::Broken(why)) => return Err(self.broken(why, at, read.to_vec())),
            }
        }
        Ok(solved)
    }

    /// The type of a type parameter: the join of the types `shown` of it. It is the one `asked`
    /// of it where none is shown, or where each shown fits that one and their join does not.
    fn solved_by(
        &mut self,
        shown: &[OpenTy],
        asked: &[OpenTy],
    ) -> Result<Option<OpenTy>, Unjoined> {
        let joined = match self.joined_each(shown) {
            Ok(None) => return self.joined_each(asked),
            Err(Unjoined::Broken(why)) => return Err(Unjoined::Broken(why)),
            joined => joined,
        };
        let Ok(Some(asked)) = self.joined_each(asked) else {
            return joined;
        };
        let is_within = matches!(joined, Ok(Some(ty)) if self.types.within(ty, asked));
        if !is_within && shown.iter().all(|ty| self.types.within(*ty, asked)) {
            return Ok(Some(asked));
        }
        joined
    }

    /// The type that values of `each` are all read as: none where there are none.
    fn joined_each(&mut self, each: &[OpenTy]) -> Result<Option<OpenTy>, Unjoined> {
        let mut joined = None;
        for ty in each {
            joined = Some(match joined {
                None => *ty,
                Some(one) => (self.joined(one, *ty).map_err(Unjoined::Broken)?)
                    .ok_or(Unjoined::Apart(one, *ty))?,
            });
        }
        Ok(joined)
    }

    /// Collects combined owner + own type arguments for a receiver call on `method`.
    fn method_type_args(
        &mut self,
        method: MethodId,
        mut given: Vec<OpenTy>,
        written: &[Node<'a, Expr>],
    ) -> (Vec<TypeParamId>, usize, Vec<OpenTy>) {
        let (of, own_count) = {
            let symbols = self.types.tables().0.names().symbols();
            let generic = fair_names::symbols::Generic::Method(method);
            (
                symbols.type_params_of(generic),
                symbols.under::<TypeParamId>(generic).len(),
            )
        };
        if written.is_empty() {
            for _ in 0..own_count {
                given.push(self.types.fresh_one());
            }
        } else {
            let ctx = Ctx {
                file: self.draft.file,
                scope: self.draft.scope,
                owner: self.draft.owner,
            };
            given.extend(self.types.read_type_args(
                Some(fair_names::symbols::Generic::Method(method)),
                written,
                ctx,
            ));
        }
        (of, own_count, given)
    }

    fn call_inherent_on_value(
        &mut self,
        at: NodeRef,
        value: DraftTerm,
        (member, method, owner_args): (NodeRef, MethodId, Vec<OpenTy>),
        written: &[Node<'a, Expr>],
        args: Option<&[Node<'a, Expr>]>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let given_args = args.unwrap_or_default();
        let (path, visible) = {
            let symbols = self.types.tables().0.names().symbols();
            let path = symbols.path(method.symbol());
            let visible = symbols.get(method.symbol()).exported()
                || symbols.module_of(method.symbol()) == symbols.module_of(self.draft.owner);
            (path, visible)
        };
        let fail_named = |elab: &mut Self, code, what: CitedText<Cited>| {
            let mut parts = vec![value];
            parts.extend(elab.unasked(given_args));
            let failed = elab.fail(code, at, what, parts);
            elab.named(failed, vec![(member, Named::Names(method.symbol()))]);
            failed
        };
        if !visible {
            let mut parts = vec![value];
            parts.extend(self.unasked(given_args));
            let what = CitedText::new()
                .cite(path)
                .text(" is not marked `pub`, so another folder cannot call it");
            let why = Reported::new(
                error_code!(NamesCode::Private),
                self.files.span(member),
                what.into(),
            );
            return self.fail_member(at, member, why, parts);
        }
        let sig = match self.types.tables().0.sigs().of(method) {
            Ok(sig) => sig.clone(),
            Err(why) => {
                let why = why.clone();
                let mut parts = vec![value];
                parts.extend(self.unasked(given_args));
                let failed = self.broken(why, at, parts);
                self.named(failed, vec![(member, Named::Names(method.symbol()))]);
                return failed;
            }
        };
        if !sig.has_receiver {
            let what = CitedText::new()
                .cite(path)
                .text(" takes no `self` receiver: call it on its type instead");
            return fail_named(self, error_code!(TypesCode::Form), what);
        }
        let target = if sig.framed {
            Callee::Made(StepMade::Method(method))
        } else {
            Callee::Method(method)
        };
        let (of, own_count, given) = self.method_type_args(method, owner_args, written);
        if given.len() != of.len() {
            let what = CitedText::new()
                .cite(path)
                .text(" takes ")
                .text(&own_count.to_string())
                .text(" type arguments, and ")
                .text(&written.len().to_string())
                .text(" are given");
            return fail_named(self, error_code!(TypesCode::Arity), what);
        }
        let result = (sig.result).map(|result| self.at_types(result, &of, &given));
        let (result, step_gives) = self.or_made(result, sig.framed);
        if args.is_none() && sig.framed {
            let types: Box<[TypeArg<Building>]> = given.iter().map(|ty| TypeArg::Is(*ty)).collect();
            let term = self.lower_call(target, types, &[value], result, at);
            self.draft
                .step_gives
                .extend(step_gives.map(|ty| (term, ty)));
            self.named(term, vec![(member, Named::Names(method.symbol()))]);
            return term;
        }
        let rest_params = sig.params.get(1..).unwrap_or_default();
        if given_args.len() != rest_params.len() {
            let what = CitedText::new()
                .cite(path)
                .text(" takes ")
                .text(&rest_params.len().to_string())
                .text(" arguments, and ")
                .text(&given_args.len().to_string())
                .text(" are given");
            return fail_named(self, error_code!(TypesCode::Arity), what);
        }
        let call_sig = CallSig {
            callee: target,
            path,
            of,
            given,
            params: sig.params,
            result: Some(result),
            step_gives,
        };
        let term = self.apply_inner(at, call_sig, Some(value), given_args, hint);
        self.named(term, vec![(member, Named::Names(method.symbol()))]);
        term
    }

    /// A call of the function `of`, which takes one value, on `value`.
    pub(super) fn called_on(
        &mut self,
        at: NodeRef,
        of: FnId,
        value: DraftTerm,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let callee = Callee::Fn(of);
        let FnSig { params, result } = match self.types.tables().0.sigs().of(of) {
            Ok(sig) => sig.clone(),
            Err(why) => {
                let why = why.clone();
                return self.broken(why, at, vec![value]);
            }
        };
        let symbols = self.types.tables().0.names().symbols();
        let path = symbols.path(of);
        let generic = callee.generic(symbols);
        let of = generic.map_or_else(Vec::new, |of| symbols.type_params_of(of));
        let given = generic.map_or_else(Vec::new, |generic| self.types.args_of(generic));
        let result = result.map(|result| self.at_types(result, &of, &given));
        let sig = CallSig {
            callee,
            path,
            of,
            given,
            params,
            result,
            step_gives: None,
        };
        self.apply_inner(at, sig, Some(value), &[], hint)
    }

    fn apply(
        &mut self,
        at: NodeRef,
        called: CallSig,
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        self.apply_inner(at, called, None, args, hint)
    }

    /// What the type `hint` asked of a call that gives `result` says of its type
    /// parameters `given`: nothing where it is not known yet.
    fn said_by_hint(
        &mut self,
        result: Option<OpenTy>,
        hint: Option<OpenTy>,
        given: &[OpenTy],
    ) -> Vec<(usize, OpenTy)> {
        let (Some(result), Some(hint)) = (result, hint) else {
            return Vec::new();
        };
        let hint = self.types.settle(hint);
        if self.types.tables().1.find_var(hint, &|_| true).is_some() {
            return Vec::new();
        }
        self.mentions(result, hint, given)
    }

    fn apply_inner(
        &mut self,
        at: NodeRef,
        called: CallSig,
        receiver: Option<DraftTerm>,
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        let CallSig {
            callee,
            path,
            of,
            given,
            params,
            result,
            step_gives,
        } = called;
        let mut asked = Vec::new();
        for param in &params {
            asked.push(match self.stated_of(*param) {
                Some(asked) => self.types.open_mut().subst(asked, &of, &given),
                None => self.types.fresh_one(),
            });
        }
        let by: Vec<Arose> = params
            .iter()
            .map(|param| Arose::Argument {
                callee,
                param: *param,
            })
            .collect();
        let initial = self.said_by_hint(result, hint, &given);
        let (arg_asked, arg_by) = if receiver.is_some() {
            (
                asked.get(1..).unwrap_or_default(),
                by.get(1..).unwrap_or_default(),
            )
        } else {
            (asked.as_slice(), by.as_slice())
        };
        let (read, shown) = self.arguments(args, arg_asked, arg_by, &given, initial);
        let by_hint = self.said_by_hint(result, hint, &given);
        let solved = match self.solved(at, &path, given.len(), &shown, &by_hint, &read) {
            Ok(solved) => solved,
            Err(failed) => return failed,
        };
        for (slot, ty) in solved {
            if let Some(var_ty) = given.get(slot) {
                self.types.bind_ty(*var_ty, ty);
            }
        }
        let mut terms = Vec::with_capacity(read.len() + usize::from(receiver.is_some()));
        if let Some(recv) = receiver {
            let recv_asked = asked.first().copied().unwrap_or_else(|| self.ty_of(recv));
            let recv_by = by.first().copied();
            let coerced = match recv_by {
                Some(by) => self.asked_by(by, |elab| elab.coerce(recv, recv_asked)),
                None => self.coerce(recv, recv_asked),
            };
            terms.push(coerced);
        }
        for ((term, asked), by) in read.into_iter().zip(arg_asked).zip(arg_by.iter().copied()) {
            terms.push(self.asked_by(by, |elab| elab.coerce(term, *asked)));
        }
        if let Some(why) = self.cause(&terms) {
            self.broken(why, at, terms)
        } else if let Some(sent) = self.sends_optional(callee, &terms) {
            let what = CitedText::new()
                .text("a send of a ")
                .then(&sent)
                .text(" sends nothing where it is `none`: match it, and say what each case sends");
            self.fail(error_code!(TypesCode::Mismatch), at, what, terms)
        } else if let Some(result) = result {
            let types: Box<[TypeArg<Building>]> = given.iter().map(|ty| TypeArg::Is(*ty)).collect();
            let computed = self.vocab.computed_op(callee);
            let term = match computed {
                Some(op) => self.lower_computed(op, types, &terms, result, at),
                None => self.lower_call(callee, types, &terms, result, at),
            };
            self.draft
                .step_gives
                .extend(step_gives.map(|ty| (term, ty)));
            if !of.is_empty() {
                (self.draft.calls).push(OpenCall {
                    term,
                    path,
                    of,
                    given,
                    result: step_gives.unwrap_or(result),
                });
            }
            term
        } else {
            let what = CitedText::new()
                .text("the effect ")
                .cite(path)
                .text(" gives no value");
            self.fail(error_code!(TypesCode::Form), at, what, terms)
        }
    }

    pub(super) fn close_call(&mut self, call: OpenCall) {
        let OpenCall {
            term,
            path,
            of,
            given,
            result,
        } = call;
        if self.draft.build.term_ref(term).error().is_some() {
            return;
        }
        let mut types = Vec::new();
        for (ty, param) in given.iter().zip(&of) {
            let unread = self.types.bind_unread(*ty, result, *param);
            types.push(if unread {
                TypeArg::Unread
            } else {
                TypeArg::Is(self.types.settle(*ty))
            });
        }
        let held = types.iter().find_map(|ty| {
            let ty = ty.ty()?;
            self.types.tables().1.find_error(ty).cloned()
        });
        if let Some(why) = held {
            self.fail_with(term, why);
            return;
        }
        let unsolved = types.iter().enumerate().find_map(|(place, ty)| {
            let arg_ty = ty.ty()?;
            self.types
                .tables()
                .1
                .find_var(arg_ty, &|_| true)
                .is_some()
                .then_some((place, arg_ty))
        });
        if let Some((place, arg_ty)) = unsolved {
            let symbols = self.types.tables().0.names().symbols();
            let mut what = CitedText::from("nothing says the type argument ");
            if let Some(param) = of.get(place) {
                what = what.cite(symbols.path(param.symbol()));
            }
            what = what
                .text(" of this call, write it: ")
                .cite(path)
                .text("[…](…)");
            let at = self.node_of(term);
            let why = Reported::new(
                error_code!(TypesCode::Form),
                self.types.tables().0.names().files().span(at),
                what.into(),
            );
            let error = self.types.open_mut().error(why.clone());
            self.types.bind_first_var(arg_ty, error);
            self.fail_with(term, why);
            return;
        }
        self.draft.build.set_type_args(term, types.into());
    }
}

struct OfValue<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    at: NodeRef,
    symbol: Sym,
    hint: Option<OpenTy>,
    bare: bool,
}

impl OfValue<'_, '_, '_> {
    fn of(&mut self, form: ValueForm) -> DraftTerm {
        match form {
            ValueForm::Param(id) => self.param(id),
            ValueForm::Stated(id) => self.stated(id),
            ValueForm::Called(id) => {
                let callee = self
                    .elab
                    .callee_of(id.symbol())
                    .unwrap_or_else(|| Callee::from(id));
                self.called(callee)
            }
            ValueForm::Variant(id) => self.variant(id),
            ValueForm::Field(id) => self.field(id),
            ValueForm::Each(id) => self.each(id),
            ValueForm::Bound(_) => self.bound(),
        }
    }

    fn param(&mut self, param: ParamId) -> DraftTerm {
        let params = self.elab.draft.params.iter();
        match params.copied().find(|(one, _)| *one == param) {
            Some((_, local)) => self.elab.read_local(self.at, local),
            None => self.elab.lost(self.at, self.symbol),
        }
    }

    fn stated(&mut self, read: StatedId) -> DraftTerm {
        let (elab, at) = (&mut *self.elab, self.at);
        if let StatedId::Var(id) = read {
            let (symbol, hint) = (self.symbol, self.hint);
            return elab.place_or_node(at, symbol, hint, |elab| {
                match elab.stated(StatedId::Var(id)) {
                    Some(ty) => {
                        let term = elab.lower_read(StatePlace::Var(id), ty, at);
                        elab.narrowed(term)
                    }
                    None => elab.lost(at, symbol),
                }
            });
        }
        let stated = elab.stated(read);
        let names = stated.map(|ty| {
            let ty = elab.peel(ty);
            elab.types.tables().1.ty(ty).naming()
        });
        if elab.asks_name(self.hint) {
            match (names, stated) {
                (None | Some(Naming::Plain), _) => return elab.node_name(at, self.symbol),
                (Some(Naming::NoNode), Some(ty)) => {
                    return elab.no_node_named(at, self.symbol, ty);
                }
                (Some(Naming::Node | Naming::NoNode), _) => {}
            }
        }
        match stated {
            Some(ty) => {
                let term = match read {
                    StatedId::Const(id) => elab.lower_const(id, ty, at),
                    StatedId::Var(id) => elab.lower_read(StatePlace::Var(id), ty, at),
                    StatedId::Value(id) => elab.lower_record_value(id, ty, at),
                };
                elab.narrowed(term)
            }
            None => elab.lost(at, self.symbol),
        }
    }

    fn called(&mut self, callee: Callee) -> DraftTerm {
        if self.elab.asks_name(self.hint) {
            return self.elab.no_value(self.at, self.symbol, self.hint);
        }
        self.elab.alone(self.at, callee, self.hint)
    }

    fn variant(&mut self, variant: VariantId) -> DraftTerm {
        if self.elab.asks_kind(self.hint) {
            return self.elab.node_name(self.at, self.symbol);
        }
        self.elab
            .build_variant(self.at, variant, std::iter::empty(), None)
    }

    fn field(&mut self, field: FieldId) -> DraftTerm {
        if self.bare && self.elab.whole(self.at).is_some() {
            let (at, symbol, hint) = (self.at, self.symbol, self.hint);
            return self
                .elab
                .place_or_node(at, symbol, hint, |elab| elab.own(at, field));
        }
        if self.elab.asks_name(self.hint) {
            return self.elab.node_name(self.at, self.symbol);
        }
        self.elab.own(self.at, field)
    }

    fn each(&mut self, each: EachId) -> DraftTerm {
        if let Some(local) = self.elab.draft.each.get(&each).copied() {
            return self.elab.read_local(self.at, local);
        }
        let what = "the member a machine runs an instance for is read in the machine's own lines";
        (self.elab).fail(error_code!(TypesCode::Form), self.at, what, Vec::new())
    }

    fn bound(&mut self) -> DraftTerm {
        let what = "a name bound in another expression";
        (self.elab).fail(error_code!(TypesCode::Form), self.at, what, Vec::new())
    }
}

fn stated_ty(signed: &fair_types::SignedFiles, id: StatedId) -> Option<TyId> {
    match id {
        StatedId::Const(id) => signed.sigs().of(id).ok().copied(),
        StatedId::Var(id) => signed.sigs().of(id).ok().copied(),
        StatedId::Value(id) => signed.sigs().value(id),
    }
}

struct Forming<'f, 'e, 'a, 'p> {
    elab: &'f mut Elab<'e, 'a>,
    whole: Node<'p, Expr>,
    at: NodeRef,
    hint: Option<OpenTy>,
}

impl<'p> ExprFold<'p> for Forming<'_, '_, 'p, 'p> {
    type Out = DraftTerm;

    fn name(&mut self, _: Node<'p, Name>) -> DraftTerm {
        if let Some(steps) = self.whole.path() {
            self.elab.path(self.at, &PathAt::steps(steps), self.hint)
        } else {
            let what = "a name is a path of one name";
            (self.elab).fail(error_code!(TypesCode::Form), self.at, what, Vec::new())
        }
    }

    fn none(&mut self) -> DraftTerm {
        let ty = self.elab.types.open_mut().none();
        self.elab.lower_none(ty, self.at)
    }

    fn truth(&mut self, value: bool) -> DraftTerm {
        let ty = self.elab.types.open_mut().base(Base::Bool);
        self.elab.lower_truth(value, ty, self.at)
    }

    fn number(&mut self, value: Num, unit: Option<Node<'p, Name>>) -> DraftTerm {
        self.elab.number(self.at, value, unit)
    }

    fn text(&mut self, text: InStore<'p, TextNode>) -> DraftTerm {
        self.elab.text(self.at, text, self.hint)
    }

    fn collection(&mut self, kind: CollectionKind, items: Each<'p, Expr>) -> DraftTerm {
        let items: Vec<Node<'p, Expr>> = items.collect();
        self.elab.brackets(self.at, &items, self.hint, kind)
    }

    fn map(&mut self, entries: InlineParts<'p, fair_syntax::MapEntry>) -> DraftTerm {
        let pairs: Vec<(Node<'p, Expr>, Node<'p, Expr>)> =
            entries.map(|entry| (entry.key(), entry.mapped())).collect();
        self.elab.map_literal(self.at, &pairs, self.hint)
    }

    fn tuple(&mut self, items: Each<'p, Expr>) -> DraftTerm {
        let items: Vec<Node<'p, Expr>> = items.collect();
        self.elab.tuple_literal(self.at, &items, self.hint)
    }

    fn field(
        &mut self,
        whole: Node<'p, Expr>,
        of: Node<'p, Expr>,
        member: Node<'p, Member>,
    ) -> DraftTerm {
        self.elab.field(whole, of, member, self.hint)
    }

    fn tuple_index(&mut self, of: Node<'p, Expr>, index: usize) -> DraftTerm {
        self.elab.tuple_index(self.at, of, index)
    }

    fn prime(&mut self, of: Node<'p, Expr>) -> DraftTerm {
        self.elab.prime(self.at, of, self.hint)
    }

    fn type_written(&mut self, written: TypeInValue<'p>) -> DraftTerm {
        self.elab.type_as_value(written, self.at)
    }

    fn call(&mut self, callee: Node<'p, Expr>, args: Each<'p, Expr>) -> DraftTerm {
        let args: Vec<Node<'p, Expr>> = args.collect();
        self.elab.call(self.at, callee, &args, self.hint)
    }

    fn build_asked(&mut self, items: InlineParts<'p, Item>) -> DraftTerm {
        self.elab.build(self.at, None, items, self.hint)
    }

    fn build_of(&mut self, head: Node<'p, Expr>, items: InlineParts<'p, Item>) -> DraftTerm {
        self.elab.build(self.at, Some(head), items, self.hint)
    }

    fn prefix(&mut self, op: PrefixOp, of: Node<'p, Expr>) -> DraftTerm {
        self.elab.prefix(self.at, op, of)
    }

    fn infix(&mut self, left: Node<'p, Expr>, op: InfixOp, right: Node<'p, Expr>) -> DraftTerm {
        self.elab.infix(self.at, left, op, right, self.hint)
    }

    fn within(&mut self, bound: Node<'p, Expr>, of: Node<'p, Expr>) -> DraftTerm {
        self.elab.within(self.at, bound, of)
    }

    fn is(&mut self, subject: Node<'p, Expr>, pat: Node<'p, Pat>) -> DraftTerm {
        self.elab.is(self.at, subject, pat)
    }

    fn binder(
        &mut self,
        quant: Quant,
        over: InStore<'p, Ranged>,
        body: Node<'p, Expr>,
    ) -> DraftTerm {
        self.elab.binder(self.at, quant, over, body, self.hint)
    }

    fn keyed(
        &mut self,
        which: Extremum,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
    ) -> DraftTerm {
        self.elab.keyed(self.at, which, over, keys)
    }

    fn ordered(
        &mut self,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
        body: Node<'p, Expr>,
    ) -> DraftTerm {
        self.elab.ordered(self.at, (over, keys), body, self.hint)
    }

    fn the(&mut self, one: InStore<'p, TheOne>) -> DraftTerm {
        self.elab.the(self.at, one, self.hint)
    }

    fn choice(&mut self, subject: Node<'p, Expr>, arms: InlineParts<'p, Case>) -> DraftTerm {
        self.elab.choice(self.at, subject, arms, self.hint)
    }
}

struct NamedAlone<'v, 'e, 'a> {
    elab: &'v mut Elab<'e, 'a>,
    at: NodeRef,
    callee: Callee,
    hint: Option<OpenTy>,
}

impl NamedAlone<'_, '_, '_> {
    fn of(&mut self, callee: Callee) -> DraftTerm {
        match callee {
            Callee::Fn(function) => {
                let NamedAlone { at, callee, .. } = *self;
                let sig = self.elab.types.tables().0.sigs().of(function).ok().cloned();
                (self.elab.called_bare(at, callee, sig, self.hint))
                    .unwrap_or_else(|| self.elab.unargued(at, callee))
            }
            Callee::Method(method) => {
                let NamedAlone { at, callee, .. } = *self;
                let sig = self
                    .elab
                    .types
                    .tables()
                    .0
                    .sigs()
                    .of(method)
                    .ok()
                    .map(|s| FnSig {
                        params: s.params.clone(),
                        result: s.result,
                    });
                (self.elab.called_bare(at, callee, sig, self.hint))
                    .unwrap_or_else(|| self.elab.unargued(at, callee))
            }
            Callee::Made(made) => self.made(made),
            Callee::Provided(_) => self.elab.unargued(self.at, self.callee),
        }
    }

    fn made(&mut self, made: StepMade) -> DraftTerm {
        match made {
            StepMade::Effect(effect) => {
                let NamedAlone { at, callee, .. } = *self;
                let sig = self.elab.types.tables().0.sigs().of(effect).ok().cloned();
                if let Some(bare) = self.elab.called_bare(at, callee, sig, self.hint) {
                    return bare;
                }
                let truth = self.elab.types.open_mut().base(Base::Bool);
                let of = self
                    .elab
                    .types
                    .tables()
                    .0
                    .names()
                    .symbols()
                    .under::<TypeParamId>(effect)
                    .len();
                self.elab
                    .lower_call(callee, vec![TypeArg::Unread; of].into(), &[], truth, at)
            }
            StepMade::Method(method) => {
                let NamedAlone { at, callee, .. } = *self;
                let sig = self
                    .elab
                    .types
                    .tables()
                    .0
                    .sigs()
                    .of(method)
                    .ok()
                    .map(|s| FnSig {
                        params: s.params.clone(),
                        result: s.result,
                    });
                if let Some(bare) = self.elab.called_bare(at, callee, sig, self.hint) {
                    return bare;
                }
                let truth = self.elab.types.open_mut().base(Base::Bool);
                let of = self
                    .elab
                    .types
                    .tables()
                    .0
                    .names()
                    .symbols()
                    .type_params_of(fair_names::symbols::Generic::Method(method))
                    .len();
                self.elab
                    .lower_call(callee, vec![TypeArg::Unread; of].into(), &[], truth, at)
            }
            StepMade::Op(op) => self.elab.call_op(self.at, op, &[]),
            StepMade::Provided(_) => self.elab.unargued(self.at, self.callee),
        }
    }
}

struct Invoked<'v, 'e, 'a, 'w> {
    elab: &'v mut Elab<'e, 'a>,
    at: NodeRef,
    callee: Callee,
    written: &'w [Node<'a, Expr>],
    args: &'w [Node<'a, Expr>],
    hint: Option<OpenTy>,
}

impl Invoked<'_, '_, '_, '_> {
    fn signed(&mut self, sig: Option<FnSig>) -> DraftTerm {
        let Invoked { at, callee, .. } = *self;
        (self.elab).signed_call(at, callee, sig, (self.written, self.args), self.hint)
    }

    fn of(&mut self, callee: Callee) -> DraftTerm {
        match callee {
            Callee::Fn(function) => {
                let sig = self.elab.types.tables().0.sigs().of(function).ok().cloned();
                self.signed(sig)
            }
            Callee::Method(method) => {
                let sig = self
                    .elab
                    .types
                    .tables()
                    .0
                    .sigs()
                    .of(method)
                    .ok()
                    .map(|s| FnSig {
                        params: s.params.clone(),
                        result: s.result,
                    });
                self.signed(sig)
            }
            Callee::Made(made) => self.made(made),
            Callee::Provided(_) => self.elab.not_on_value(self.at, self.args),
        }
    }

    fn made(&mut self, made: StepMade) -> DraftTerm {
        match made {
            StepMade::Effect(effect) => {
                let sig = self.elab.types.tables().0.sigs().of(effect).ok().cloned();
                self.signed(sig)
            }
            StepMade::Method(method) => {
                let sig = self
                    .elab
                    .types
                    .tables()
                    .0
                    .sigs()
                    .of(method)
                    .ok()
                    .map(|s| FnSig {
                        params: s.params.clone(),
                        result: s.result,
                    });
                self.signed(sig)
            }
            StepMade::Op(op) => self.elab.call_op(self.at, op, self.args),
            StepMade::Provided(_) => self.elab.not_on_value(self.at, self.args),
        }
    }
}

struct ReachedTerm<'w, 'e, 'r> {
    elab: &'w mut Elab<'e, 'r>,
    at: NodeRef,
    path: &'w PathAt,
    names: Vec<(NodeRef, Named)>,
    hint: Option<OpenTy>,
}

impl ReachedTerm<'_, '_, '_> {
    fn here(&self) -> NodeRef {
        self.names.last().map_or(self.at, |(node, _)| *node)
    }

    fn members(&mut self, term: DraftTerm, rest: &[(Slot, Name)]) -> DraftTerm {
        self.elab.named(term, std::mem::take(&mut self.names));
        let mut term = term;
        for (slot, name) in rest {
            term = self.elab.member(term, self.elab.at(*slot), name);
        }
        term
    }

    fn of(&mut self, reached: &Reached) -> DraftTerm {
        match reached {
            Reached::Symbol(found) => {
                let (elab, at, hint) = (&mut *self.elab, self.at, self.hint);
                let bare = self.path.alone().is_some();
                let subset = SubsetId::of(*found);
                let term = match subset.and_then(|subset| elab.subset_set(at, subset, hint)) {
                    Some(set) => set,
                    None => elab.of_symbol_named(at, *found, hint, bare),
                };
                elab.named(term, std::mem::take(&mut self.names));
                term
            }
            Reached::Value(value) => {
                let here = self.here();
                let term = match MachineId::of(value.base) {
                    Some(machine) => self.elab.machine_instance(here, machine),
                    None => self.elab.of_symbol(here, value.base, None),
                };
                self.members(term, &value.members)
            }
            Reached::Local(local) => {
                let here = self.here();
                let term = self.elab.read_local(here, *local);
                self.members(term, self.path.members())
            }
            Reached::Own(field) => {
                let here = self.here();
                let term = if self.path.alone().is_some() {
                    self.elab
                        .place_or_node(here, field.symbol(), self.hint, |elab| {
                            elab.own(here, *field)
                        })
                } else {
                    self.elab.own(here, *field)
                };
                self.members(term, self.path.members())
            }
            Reached::Instance => self.instance(),
            Reached::TwoWays(why) | Reached::Missed(why) => {
                let term = self.elab.broken(why.clone(), self.at, Vec::new());
                self.elab.named(term, std::mem::take(&mut self.names));
                term
            }
        }
    }

    fn instance(&mut self) -> DraftTerm {
        let (elab, at, path) = (&mut *self.elab, self.at, self.path);
        let whole = elab.whole(at).map(|whole| elab.ty_of(whole));
        let holder = whole.and_then(|ty| elab.holder_of(ty));
        let (head_slot, name) = path.head();
        let field = holder.and_then(|holder| elab.field_of(holder, name));
        let Some(field) = field else {
            let what = "a name of the instance a machine runs over names a field of its record";
            return elab.fail(error_code!(TypesCode::Field), at, what, Vec::new());
        };
        let here = elab.at(head_slot);
        let term = if path.alone().is_some() {
            elab.place_or_node(here, field.symbol(), self.hint, |elab| {
                elab.own(here, field)
            })
        } else {
            elab.own(here, field)
        };
        self.names = vec![(here, Named::Names(field.symbol()))];
        self.members(term, self.path.members())
    }
}
