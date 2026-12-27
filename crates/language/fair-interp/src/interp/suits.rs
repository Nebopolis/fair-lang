//! Whether what a function or a definition with no body promises can be met
//! at every input it takes: one of a few values always meets it, each made of
//! what its own contract names or the least of its type.

use fair_names::symbols::{Callable, FieldId, Group as _, RuleId, Sym};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, kind};
use fair_syntax::NodeRef;
use fair_terms::{Form, LocalRef, Logic, Operation, Ordered, ReadBy, TermRef};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim};

use super::atom::{Atom, AtomOf};
use super::calls::called_bounds;
use super::forms::{law_plan, undecided_limits};
use super::handles::{ArmOf, PartOf, Why};
use super::laws::{Defined, PromisedCall};
use super::machine::opened_rule;
use super::session::{Keeps, LocalBound, Meaning, Meant, Opens, Session, Truthful};
use super::sorts::Shape;
use super::theory::World;
use super::trial::input_atom;
use super::truths;

/// The most values of a call that are tried.
const TRIED: usize = 16;

/// How many of the least values of its type are among them.
const LEAST: usize = 2;

/// How deep in its type a value is made.
const DEPTH: usize = 3;

/// What one body states of what a call gives.
struct Stating<'m> {
    params: Box<[LocalRef<'m>]>,
    /// What it reads as what the call gives.
    gives: Option<Gives<'m>>,
    terms: Vec<TermRef<'m>>,
}

/// How a body reads what a call gives.
#[derive(Clone, Copy)]
enum Gives<'m> {
    /// As this local of a contract.
    Local(LocalRef<'m>),
    /// By a call of it at the body's own variables, as this term is.
    Call(TermRef<'m>),
}

impl<'m> Gives<'m> {
    /// Whether `term` reads it.
    fn is_read_by(self, term: TermRef<'m>) -> bool {
        match (self, term.form()) {
            (Gives::Local(own), Form::Local(local)) => local == own,
            (Gives::Call(own), Form::Call(callee, ..)) => {
                matches!(own.form(), Form::Call(of, ..) if of == callee)
                    && variables(own) == variables(term)
            }
            _ => false,
        }
    }
}

/// The variables the call `term` is made at, none where it is made at
/// anything else or at one twice.
fn variables(term: TermRef<'_>) -> Option<Box<[LocalRef<'_>]>> {
    let Form::Call(_, _, args) = term.form() else {
        return None;
    };
    let mut locals = Vec::with_capacity(args.len());
    for arg in &args {
        match arg.same_value().form() {
            Form::Local(local) if !locals.contains(&local) => locals.push(local),
            _ => return None,
        }
    }
    Some(locals.into())
}

/// What the design's rule `rule` states of a call of `of` at variables of its
/// own, none where it reads no such call.
fn stated_by(model: &Modelled, rule: RuleId, of: ReadBy) -> Option<Stating<'_>> {
    let plan = law_plan(model.handle::<kind::Rule>(rule).given_law()?);
    let terms: Vec<_> = plan.guards.into_iter().chain([plan.body]).collect();
    let calls = terms.iter().flat_map(|term| term.descendants());
    let (call, params) = calls
        .filter(|term| {
            matches!(term.form(), Form::Call(callee, ..)
                if callee.read_by(model.signed().sigs()) == Some(of))
        })
        .find_map(|term| Some((term, variables(term)?)))?;
    Some(Stating {
        params,
        gives: Some(Gives::Call(call)),
        terms,
    })
}

/// One value every call of a thing may give: a term of what is stated of it,
/// or the number that lies this far from it.
struct Beside<'m> {
    named: Named<'m>,
    by: i8,
}

/// The values that the contract of `of`, and the rules `rules` of the design,
/// set beside what a call of it gives, then the other terms they read of what
/// it takes. None reads what no body gives.
fn beside(model: &Modelled, of: ReadBy, rules: impl Iterator<Item = RuleId>) -> Vec<Beside<'_>> {
    let own = of.callable().and_then(|of| stating(model, of));
    let by_rules = rules.filter_map(|by| stated_by(model, by, of));
    let stated = own.into_iter().flatten().chain(by_rules);
    let named = stated.flat_map(|one| one.named());
    let is_given = |one: &Named<'_>| {
        one.beside.as_ref().is_none_or(Vec::is_empty) && model.open_reads([one.term]).is_empty()
    };
    let (mut first, others): (Vec<_>, Vec<_>) = (named.filter(is_given))
        .flat_map(|named| {
            let by: &[i8] = if named.strict { &[1, -1] } else { &[0] };
            by.iter().map(move |by| Beside {
                named: named.clone(),
                by: *by,
            })
        })
        .partition(|one| one.named.beside.is_some());
    first.extend(others);
    first.truncate(TRIED - LEAST);
    first
}

/// How many values [`Session::tried_at`] knows for a call of `of`, of which
/// `rules` state something.
pub(super) fn tries(model: &Modelled, of: ReadBy, rules: impl Iterator<Item = RuleId>) -> usize {
    beside(model, of, rules).len() + LEAST
}

/// The place of the least value of its type among those [`Session::tried_at`] knows for
/// a call of `of`, of which `rules` state something.
pub(super) fn first_least(
    model: &Modelled,
    of: ReadBy,
    rules: impl Iterator<Item = RuleId>,
) -> usize {
    beside(model, of, rules).len()
}

/// A term of a contract that reads the call's inputs alone.
#[derive(Clone)]
struct Named<'m> {
    /// The locals the inputs are in its body.
    params: Box<[LocalRef<'m>]>,
    term: TermRef<'m>,
    /// The part of what the call gives that the contract sets beside it, by
    /// the fields that lead there.
    beside: Option<Vec<FieldId>>,
    /// Whether that part is to be strictly above it or below it.
    strict: bool,
}

/// Each body that states something of what a call of `of` gives, none where
/// one holds an error.
fn stating(model: &Modelled, of: Callable) -> Option<Vec<Stating<'_>>> {
    let mut all = Vec::new();
    if let Some(body) = model.bodies().open(of).ok()? {
        let limits = undecided_limits(body.root())?;
        let cond = limits.holds;
        all.push(Stating {
            params: body.params(),
            gives: cond.as_ref().map(|cond| Gives::Local(cond.it)),
            terms: cond.map(|cond| cond.holds).into_iter().collect(),
        });
    }
    for (rule, _) in model.promised(ReadBy::from(of)) {
        let contract = opened_rule(model, rule).ok()?;
        all.push(Stating {
            params: contract.params(),
            gives: contract.result().map(Gives::Local),
            terms: (contract.when().into_iter())
                .chain([contract.then()])
                .collect(),
        });
    }
    Some(all)
}

/// The symbols of the locals that hold what a call of `of` takes, in what is first
/// stated of it.
pub(super) fn params_of(model: &Modelled, of: Callable) -> Option<Vec<Sym>> {
    let stating = stating(model, of)?;
    let params = &stating.first()?.params;
    Some(params.iter().map(|param| param.symbol()).collect())
}

/// The fields that lead from `whole` to the part of it `term` is.
fn part_of<'m>(term: TermRef<'m>, whole: Gives<'m>) -> Option<Vec<FieldId>> {
    let term = term.same_value();
    if whole.is_read_by(term) {
        return Some(Vec::new());
    }
    let Form::Op(Operation::Field(field, of)) = term.form() else {
        return None;
    };
    let mut path = part_of(of, whole)?;
    path.push(field);
    Some(path)
}

impl<'m> Stating<'m> {
    /// Each term that reads the inputs alone, what the contract sets beside a
    /// part of what the call gives first.
    fn named(&self) -> Vec<Named<'m>> {
        let mut beside = Vec::new();
        let mut others = Vec::new();
        let of_inputs = |term: TermRef<'m>| {
            let reads = term.reads_locals();
            reads.is_some_and(|reads| reads.iter().all(|local| self.params.contains(local)))
                && !term.reads_state()
                && !term.rests_on_facts()
        };
        let part = |term: TermRef<'m>| part_of(term, self.gives?);
        let mut note = |to: TermRef<'m>, term: TermRef<'m>, strict: bool| {
            let parts = match to.same_value().form() {
                Form::Op(Operation::Concat(both)) => both.to_vec(),
                _ => vec![to],
            };
            for path in parts.into_iter().filter_map(part) {
                if of_inputs(term) {
                    beside.push(Named {
                        params: self.params.clone(),
                        term,
                        beside: Some(path),
                        strict,
                    });
                }
            }
        };
        for term in self.terms.iter().flat_map(|term| term.descendants()) {
            let sides = match term.form() {
                Form::Op(
                    Operation::Equal(_, _, sides)
                    | Operation::Order(Ordered::AtMost | Ordered::AtLeast, _, sides)
                    | Operation::Logic(Logic::Iff, sides),
                ) => Some((sides, false)),
                Form::Op(Operation::Order(Ordered::Less | Ordered::Greater, _, sides)) => {
                    Some((sides, true))
                }
                _ => None,
            };
            if let Some(([left, right], strict)) = sides {
                note(left, right, strict);
                note(right, left, strict);
            }
            if of_inputs(term) {
                others.push(Named {
                    params: self.params.clone(),
                    term,
                    beside: None,
                    strict: false,
                });
            }
        }
        beside.extend(others);
        beside
    }
}

/// Each way to pick one of each of `counts`, those that pick early ones first,
/// at most `most`: none where one of them has none.
fn picks(counts: &[usize], most: usize) -> Vec<Vec<usize>> {
    if counts.contains(&0) {
        return Vec::new();
    }
    let latest: usize = counts.iter().map(|count| count.saturating_sub(1)).sum();
    let mut found = Vec::new();
    for total in 0..=latest {
        let mut open = vec![(Vec::new(), total)];
        while let Some((picked, left)) = open.pop() {
            let Some(count) = counts.get(picked.len()) else {
                if left == 0 {
                    found.push(picked);
                }
                continue;
            };
            for one in (0..*count).filter(|one| *one <= left) {
                let mut picked = picked.clone();
                picked.push(one);
                open.push((picked, left - one));
            }
        }
        if found.len() >= most {
            break;
        }
    }
    found.truncate(most);
    found
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The value `nth` of those tried for every call of `of`, for one at
    /// `args` that gives a value of `ty`. The same term or constant is read at
    /// each call, so what it gives is a function of what the call takes. None
    /// where it is of another type.
    pub(super) fn tried_at(
        &mut self,
        (of, nth): (ReadBy, usize),
        args: &[Meant<'m, W>],
        ty: TyId,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let (model, ty) = (self.model, self.resolved(ty));
        let named = [of.symbol()];
        let set = beside(model, of, self.within.laws().stating(&named));
        let Some(Beside { named, by }) = set.get(nth) else {
            let mut least = self.least(ty, DEPTH, w).into_iter();
            return Ok(least.nth(nth - set.len()));
        };
        let types = model.signed().types();
        let is_of = types.unrefined(self.resolved(named.term.ty())) == types.unrefined(ty);
        if !is_of || named.params.len() != args.len() {
            return Ok(None);
        }
        let bound = (named.params.iter().zip(args))
            .map(|(local, arg)| (*local, LocalBound::Value(arg.clone())))
            .collect();
        let head = self.head().under(Opens::Law);
        let value = self.within((head, bound), Keeps::Reads, named.term.at(), w, |s, w| {
            s.meant(named.term, w)
        })?;
        if *by == 0 {
            return Ok(Some(value));
        }
        let (sort, value) = (self.sort_of(ty, w)?, self.value(value, w)?);
        let one = w.number(1.into(), &sort);
        let next = match by {
            1 => w.add(value, one, &sort),
            _ => w.sub(value, one, &sort),
        };
        Meant::answer(next, ty, w).map(Some)
    }

    /// That each of a few values meets what `of` promises of a call of it, at
    /// any input it takes: a truth for each value that `asks` is given the
    /// place of, most likely first. None where its contract calls it.
    pub fn suits(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
        asks: &dyn Fn(usize) -> bool,
        w: &mut W,
    ) -> Option<Vec<(usize, W::Truth)>> {
        let (of, model) = (of.id(), self.model);
        let stating = stating(model, of)?;
        let own = |term: &TermRef<'m>| {
            term.calls().any(|call| {
                let by = call.callee.read_by(model.signed().sigs());
                by.and_then(ReadBy::callable) == Some(of)
            })
        };
        if stating.iter().flat_map(|one| &one.terms).any(own) {
            return None;
        }
        let call = self.promised_call(of)?;
        let at = model.signed().names().symbols().node(of.symbol())?;
        let (head, _) = self.law_frame(Defined::Promised(of), of, w);
        self.framed(head, Vec::new(), |s| {
            s.suited(&call, (&stating, asks), at, w).ok()
        })
    }

    /// That a call of `of` may give `gives`, or any value where that is none, at the
    /// values `takes`, or at any input where they are none: what `of` promises of it.
    /// None where a value is of another form than its type.
    pub fn may_give(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
        takes: Option<&[EvalValue]>,
        gives: Option<&EvalValue>,
        w: &mut W,
    ) -> Option<W::Truth> {
        let (of, model) = (of.id(), self.model);
        let call = self.promised_call(of)?;
        let params = params_of(model, of)?;
        let at = model.signed().names().symbols().node(of.symbol())?;
        let (head, _) = self.law_frame(Defined::Promised(of), of, w);
        self.framed(head, Vec::new(), |s| {
            let value = |s: &mut Self, sym: Sym, known: Option<&EvalValue>, ty: TyId, w: &mut W| {
                match known {
                    Some(value) => {
                        let value = s.write(value, ty, w)?;
                        Meant::answer(value, ty, w)
                    }
                    None => s.atom(&input_atom(sym), ty, at, w),
                }
            };
            let mut args = Vec::with_capacity(params.len());
            for (nth, (param, ty)) in params.iter().zip(&call.takes).enumerate() {
                let known = takes.and_then(|takes| takes.get(nth));
                args.push(value(s, *param, known, *ty, w).ok()?);
            }
            let gives = value(s, of.symbol(), gives, call.gives, w).ok()?;
            s.meets_all(&call, &args, &gives, at, w).ok()
        })
    }

    fn suited(
        &mut self,
        call: &PromisedCall,
        (stating, asks): (&[Stating<'m>], &dyn Fn(usize) -> bool),
        at: NodeRef,
        w: &mut W,
    ) -> Result<Vec<(usize, W::Truth)>, Why> {
        let mut args = Vec::with_capacity(call.takes.len());
        let locals = stating.first().map(|one| one.params.clone());
        let locals = locals.unwrap_or_default();
        if locals.len() != call.takes.len() {
            return Ok(Vec::new());
        }
        for (local, ty) in locals.iter().zip(&call.takes) {
            let atom = Atom::of(AtomOf::Local(local.symbol()));
            args.push(self.atom(&atom, *ty, at, w)?);
        }
        let named: Vec<_> = stating.iter().flat_map(Stating::named).collect();
        let tried = self.tried_as((&[], call.gives), &named, &args, DEPTH, w);
        let mut each = Vec::with_capacity(tried.len());
        for (nth, one) in tried.into_iter().enumerate().filter(|(nth, _)| asks(*nth)) {
            let meets = self.meets_all(call, &args, &one, at, w);
            each.extend(meets.ok().map(|meets| (nth, meets)));
        }
        Ok(each)
    }

    /// That `gives` is of the type `call` gives, and that each limit and each
    /// rule of the call holds of it: each read where those before it hold.
    pub(super) fn meets_all(
        &mut self,
        call: &PromisedCall,
        args: &[Meant<'m, W>],
        gives: &Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let typed = self.of_type(gives, call.gives, at, w)?.into_truth(w)?;
        let holds: Truthful<'m, W> = World::under(w, typed.clone(), |w| {
            let limits = self.limits_hold(call, args, gives, w)?;
            let limits = truths::all(limits, w);
            let promises: Vec<RuleId> = (self.model.promised(ReadBy::from(call.of)))
                .map(|(rule, _)| rule)
                .collect();
            let ruled: Truthful<'m, W> = World::under(w, limits.clone(), |w| {
                let mut all = Vec::with_capacity(promises.len());
                for rule in promises {
                    let contract = opened_rule(self.model, rule)?;
                    let bound = called_bounds(contract, args.iter().cloned(), gives);
                    all.push(self.callee(bound, |s| s.implied(contract, w))?);
                }
                Ok(truths::all(all, w))
            });
            Ok(truths::both(limits, &ruled?, w))
        });
        Ok(truths::both(typed, &holds?, w))
    }

    /// The values tried for the part of what a call gives at the end of
    /// `path`, of the type `ty`, most likely first.
    fn tried_as(
        &mut self,
        (path, ty): (&[FieldId], TyId),
        named: &[Named<'m>],
        args: &[Meant<'m, W>],
        depth: usize,
        w: &mut W,
    ) -> Vec<Meant<'m, W>> {
        let mut found: Vec<Meant<'m, W>> = Vec::new();
        for one in named
            .iter()
            .filter(|one| one.beside.as_deref() == Some(path))
        {
            let value = self.named_at(one, args, w);
            let values = value.map_or_else(Vec::new, |value| self.next_to(value, one, w));
            for value in values {
                self.note_tried(Some(value), ty, &mut found, w);
            }
        }
        for value in self.made_of_parts((path, ty), named, args, depth, w) {
            self.note_tried(Some(value), ty, &mut found, w);
        }
        let types = self.model.signed().types();
        let bare = types.unrefined(self.resolved(ty));
        for one in named {
            if found.len() >= TRIED {
                break;
            }
            let is_of = types.unrefined(self.resolved(one.term.ty())) == bare;
            if is_of && one.beside.as_deref() != Some(path) {
                let value = self.named_at(one, args, w);
                self.note_tried(value, ty, &mut found, w);
            }
        }
        found.truncate(TRIED);
        found
    }

    /// What `named` gives at `args`.
    fn named_at(
        &mut self,
        named: &Named<'m>,
        args: &[Meant<'m, W>],
        w: &mut W,
    ) -> Option<Meant<'m, W>> {
        let bound = (named.params.iter().zip(args))
            .map(|(local, arg)| (*local, LocalBound::Value(arg.clone())))
            .collect();
        self.callee(bound, |s| s.meant(named.term, w)).ok()
    }

    /// `value`, or the one after it and the one before it where the contract
    /// asks for one strictly above or below it.
    fn next_to(&mut self, value: Meant<'m, W>, named: &Named<'m>, w: &mut W) -> Vec<Meant<'m, W>> {
        if !named.strict {
            return vec![value];
        }
        let ty = value.ty;
        let (Ok(sort), Ok(value)) = (self.sort_of(ty, w), self.value(value, w)) else {
            return Vec::new();
        };
        let one = w.number(1.into(), &sort);
        let after = w.add(value.clone(), one.clone(), &sort);
        let before = w.sub(value, one, &sort);
        let both = [after, before].into_iter();
        both.filter_map(|one| Meant::answer(one, ty, w).ok())
            .collect()
    }

    /// Notes `value`, read as one of `ty`, among those `found`, once.
    fn note_tried(
        &mut self,
        value: Option<Meant<'m, W>>,
        ty: TyId,
        found: &mut Vec<Meant<'m, W>>,
        w: &mut W,
    ) {
        let Some(Ok(value)) = value.map(|value| self.as_answer(value, ty, w)) else {
            return;
        };
        let held = self.value(value.clone(), w).ok();
        let is_new =
            held.is_some() && !(found.iter()).any(|had| self.value(had.clone(), w).ok() == held);
        if is_new {
            found.push(value);
        }
    }

    /// `value` as one of `ty`: what an optional holds where `ty` is of what it
    /// holds, and held in one where `ty` is an optional of it. A contract may
    /// set an answer beside either.
    fn as_answer(&mut self, value: Meant<'m, W>, ty: TyId, w: &mut W) -> Meaning<'m, W> {
        let from = self.resolved(value.ty);
        if !self.one_sort(from, ty)? {
            if let Some(held) = self.shape(from)?.held()
                && self.one_sort(held, ty)?
            {
                let held = self.optional_part(value, from, w)?;
                return Ok(held.retyped(ty));
            }
            if let Some(held) = self.shape(ty)?.held()
                && self.one_sort(from, held)?
            {
                return self.optional_made(Some(value), ty, w);
            }
        }
        let value = self.fit_value(value, ty, w)?;
        Meant::answer(value, ty, w)
    }

    /// The values of `ty` made of its parts: a record of those tried for each
    /// field, each arm of a sum at the least of its parts, and else the least
    /// value.
    fn made_of_parts(
        &mut self,
        (path, ty): (&[FieldId], TyId),
        named: &[Named<'m>],
        args: &[Meant<'m, W>],
        depth: usize,
        w: &mut W,
    ) -> Vec<Meant<'m, W>> {
        let Ok(shape) = self.shape(ty) else {
            return Vec::new();
        };
        let fields = match shape.fields() {
            Some(fields) if depth > 0 => fields.to_vec(),
            _ => return self.least(ty, depth, w),
        };
        let mut each = Vec::with_capacity(fields.len());
        for (part, ty) in fields {
            let PartOf::Field(field) = part else {
                return Vec::new();
            };
            let mut path = path.to_vec();
            path.push(field);
            each.push((field, self.tried_as((&path, ty), named, args, depth - 1, w)));
        }
        let counts: Vec<usize> = each.iter().map(|(_, tried)| tried.len()).collect();
        let mut made = Vec::new();
        for picked in picks(&counts, TRIED) {
            let fields = (each.iter().zip(picked))
                .filter_map(|((field, tried), nth)| Some((*field, tried.get(nth)?.clone())))
                .collect();
            made.extend(self.record_made(ty, fields, w).ok());
        }
        made
    }

    /// The least value of `ty`, or one for each of its arms: first a few that
    /// meet what it asks of one whole, where it asks something.
    fn least(&mut self, ty: TyId, depth: usize, w: &mut W) -> Vec<Meant<'m, W>> {
        let mut found = Vec::new();
        if self.asks_whole(ty) && !self.generic(ty) {
            let samples = self.within.samples(self.resolved(ty));
            let known = |value: &EvalValue| Meant::known(Interim::from(value.clone()), ty);
            found.extend(samples.iter().map(known));
        }
        found.extend(self.least_formed(ty, depth, w));
        found
    }

    /// The least value of the form of `ty`, whatever it asks of one whole.
    fn least_formed(&mut self, ty: TyId, depth: usize, w: &mut W) -> Vec<Meant<'m, W>> {
        let Ok(shape) = self.shape(ty) else {
            return Vec::new();
        };
        let known = |value: EvalValue| vec![Meant::known(Interim::from(value), ty)];
        match &*shape {
            Shape::Truth => [false, true]
                .into_iter()
                .map(|holds| Meant::known(Interim::from(EvalValue::Truth(holds)), ty))
                .collect(),
            Shape::Int | Shape::Ratio => [0, 1]
                .into_iter()
                .map(|n| Meant::known(Interim::from(EvalValue::Num(n.into())), ty))
                .collect(),
            Shape::Text => known(EvalValue::Text(Box::default())),
            Shape::List(_) => known(EvalValue::List(Box::default())),
            Shape::Set(_) => known(EvalValue::Set(std::collections::BTreeSet::new())),
            Shape::Map(..) => known(EvalValue::Map(std::collections::BTreeMap::new())),
            Shape::Finite(_) => {
                let variants = self.variants_of(ty).unwrap_or_default();
                let made = variants.into_iter().take(TRIED).filter_map(|variant| {
                    self.made_at(ty, ArmOf::Variant(variant), Vec::new(), w)
                        .ok()
                });
                made.collect()
            }
            Shape::Data { arms, .. } => {
                let mut made = Vec::new();
                for (arm, parts) in arms.iter().take(TRIED) {
                    if depth == 0 && !parts.is_empty() {
                        continue;
                    }
                    let mut each = Vec::with_capacity(parts.len());
                    for (_, ty) in parts {
                        each.extend(
                            self.least(*ty, depth.saturating_sub(1), w)
                                .into_iter()
                                .next(),
                        );
                    }
                    if each.len() == parts.len() {
                        made.extend(self.made_at(ty, *arm, each, w).ok());
                    }
                }
                made
            }
            Shape::Opaque(_) => Vec::new(),
        }
    }
}
