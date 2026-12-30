//! What a session over a machine answers: that a step is taken on a pair
//! with what its guard binds, that the machine is in a state, and that a
//! state is one a set of states names, through the const that chooses
//! among them.

use fair_lang_base::Reported;
use fair_syntax::NodeRef;

use crate::env::Binds;
use crate::moment::Moment;
use fair_names::symbols::{ConstId, Group as _, Sym, VariantId};
use fair_sema::form::{Served, StepOn, Valued};
use fair_sema::model::Modelled;
use fair_sema::model::handles::{
    GuardError, Own, State, States, StepGuard, StepRef, Taker, ViewedCase,
};
use fair_sema::model::machine::Event;
use fair_sema::term::Opened;
use fair_terms::{
    Constructed, Form, LocalRef, Operation, Pat, PatRef, TermRef, Test, Viewed as ViewedTerms,
};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim};

use super::atom::{Atom, AtomOf};
use super::binders::Against;
use super::forms::undecided_limits;
use super::handles::{Given, GivenOf, Why};
use super::session::{
    BoundLocals, Interpreting, LocalBound, Meaning, Meant, Opens, OverMachine, Session, Truthful,
};
use super::theory::{Theory, World};
use super::truths::{self, all_truthful, both};

/// That a step is taken on one pair of a state and an event: it leaves
/// the state, and its guard holds with what the event carries. It keeps
/// what the guard binds, which [`Interpreting::holds_taking`] reads and
/// [`super::ReadBack::guarded`] evaluates.
pub struct PairTaken<'m, 'b, W: Theory<'m>> {
    pub(super) holds: W::Truth,
    pub(super) taker: Own<'b, Taker<'m>>,
    pub(super) bound: BoundLocals<'m, W>,
}

impl<'m, W: Theory<'m>> PairTaken<'m, '_, W> {
    /// That the step is taken on the pair.
    #[must_use]
    pub const fn holds(&self) -> &W::Truth {
        &self.holds
    }
}

/// The body `opened` gives of the declaration `of`, or why a goal cannot
/// read it: it has none, or it holds an error.
pub(super) fn opened_body<'b, P: ?Sized>(
    opened: Result<Option<Opened<'b, P>>, &Reported>,
    of: Sym,
) -> Result<Opened<'b, P>, Why> {
    match opened {
        Ok(Some(opened)) => Ok(opened),
        Ok(None) => Err(Why::NoBody(of)),
        Err(why) => Err(Why::Error(why.clone())),
    }
}

/// The rule `rule` of `model`, opened.
pub(super) fn opened_rule(
    model: &Modelled,
    rule: fair_names::symbols::RuleId,
) -> Result<fair_sema::term::Contract<'_>, Why> {
    opened_body(model.bodies().open(rule), rule.symbol())
}

impl<'m, 'b, W: World<'m>> Interpreting<'m, W, OverMachine<'m, 'b>> {
    /// That the step of `taker` is taken on its pair, with what its guard
    /// binds there.
    pub fn taken(&mut self, taker: Own<'b, Taker<'m>>, w: &mut W) -> PairTaken<'m, 'b, W> {
        let (holds, bound) = match self.pair_taken(*taker, w) {
            Ok(held) => held,
            Err(why) => (self.truth_or_failed(Err(why), w), Vec::new()),
        };
        PairTaken {
            holds,
            taker,
            bound,
        }
    }

    /// That the step of `taker` is taken on its pair by an event that brings
    /// what the guard compares its fields with: `| at = row.at` by one that
    /// brings `row.at`, which is a value of the field. None where the guard
    /// compares no field so.
    pub fn taken_as_compared(&mut self, taker: Own<'b, Taker<'m>>, w: &mut W) -> Option<W::Truth> {
        let holds = self.pair_compared(*taker, w).transpose()?;
        Some(self.truth_or_failed(holds, w))
    }

    /// The truth of `term` before the step, with each local the guard of
    /// `taken` binds as it binds it: the condition of a rule over a run,
    /// at a pair a case takes.
    pub fn holds_taking(
        &mut self,
        taken: &PairTaken<'m, 'b, W>,
        term: TermRef<'m>,
        w: &mut W,
    ) -> W::Truth {
        let goal = self.head().over(Opens::Goal, (Moment::Before, None));
        let when = self.framed(goal, taken.bound.clone(), |session| {
            session.truth_term(term, w)
        });
        let when = self.truth_or_failed(when, w);
        both(taken.holds.clone(), &when, w)
    }

    /// That the machine is in `state` before the step, where what the
    /// session interpreted so far read its state, and none where nothing
    /// did.
    pub fn in_state(&mut self, state: Own<'b, State<'m>>, w: &mut W) -> Option<W::Truth> {
        let model = self.over.0.machine();
        let atom = Atom::held(model.state(), Moment::Before);
        let (value, ty) = self.found_atom(&atom)?;
        let holds = Meant::answer(value, ty, w).and_then(|value| {
            self.fin(state.id(), ty)
                .and_then(|is| self.equal(value, is, model.at(), w))
        });
        Some(self.truth_or_failed(holds, w))
    }

    /// That `state` is one of `set`: one of its states, and where a const
    /// chooses among them, the one it holds.
    pub fn in_set(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
        w: &mut W,
    ) -> W::Truth {
        let model = self.over.0.machine();
        let holds = self.in_states(*set, *state, model.at(), w);
        self.truth_or_failed(holds, w)
    }
}

/// The local that `condition` says is one value, which reads no local, and that
/// value: none where it says no such thing.
fn compared<'m>(condition: TermRef<'m>) -> Option<(LocalRef<'m>, TermRef<'m>)> {
    let Form::Op(Operation::Equal(_, _, [left, right])) = condition.form() else {
        return None;
    };
    let local = |term: TermRef<'m>| match term.same_value().form() {
        Form::Local(local) => Some(local),
        _ => None,
    };
    let reads_one = |term: TermRef<'m>| {
        (term.descendants().into_iter()).any(|part| matches!(part.form(), Form::Local(_)))
    };
    let (field, with) = match (local(left), local(right)) {
        (Some(field), None) => (field, right),
        (None, Some(field)) => (field, left),
        _ => return None,
    };
    (!reads_one(with)).then_some((field, with))
}

/// Turns a step guard error into the session's [`Why`].
pub(super) fn guard_why(err: GuardError<'_>) -> Why {
    match err {
        GuardError::Error(why) => Why::Error(why.clone()),
        GuardError::NoBody(sym) => Why::NoBody(sym),
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// That `step` is taken on `pair`: it leaves the state, and its guard
    /// holds with what its event carries, with what the guard binds.
    pub(super) fn pair_taken(
        &mut self,
        taker: Taker<'m>,
        w: &mut W,
    ) -> Result<(W::Truth, BoundLocals<'m, W>), Why> {
        let (step, pair) = (taker.step(), taker.pair());
        let left = self.leaves(step, pair.state(), step.at(), w)?;
        let guard = step.step_guard().map_err(guard_why)?;
        match guard {
            StepGuard::Case(case) => self.case_holds(step, left, case, pair.event().id(), w),
            // A `TakerId` is never of a step no case takes.
            StepGuard::Untaken => Err(Why::Fault(fair_value::CheckerFault::MalformedTerm)),
            StepGuard::Always => Ok((left, Vec::new())),
        }
    }

    /// What [`Interpreting::taken_as_compared`] says of `taker`.
    fn pair_compared(&mut self, taker: Taker<'m>, w: &mut W) -> Result<Option<W::Truth>, Why> {
        let (step, pair) = (taker.step(), taker.pair());
        let StepGuard::Case(case) = step.step_guard().map_err(guard_why)? else {
            return Ok(None);
        };
        let StepOn::Event(pat) = case.on() else {
            return Ok(None);
        };
        let (carried, mut bound) = self.event_fields(step, (pat, pair.event().id()), w)?;
        let mut all = vec![self.leaves(step, pair.state(), step.at(), w)?, carried];
        let conditions = all.len();
        for (field, with) in case
            .holds()
            .flat_map(TermRef::conjuncts)
            .filter_map(compared)
        {
            let is_brought = bound.iter().any(|(local, _)| *local == field);
            if !is_brought || !self.one_sort(with.ty(), field.ty())? {
                continue;
            }
            let head = self.head().over(Opens::Goal, (Moment::Before, None));
            let value = self.framed(head, Vec::new(), |s| s.meant(with, w))?;
            let value = value.retyped(self.resolved(field.ty()));
            all.push(
                self.of_type(&value, field.ty(), with.at(), w)?
                    .into_truth(w)?,
            );
            for (_, held) in bound.iter_mut().filter(|(local, _)| *local == field) {
                *held = LocalBound::Value(value.clone());
            }
        }
        if all.len() == conditions {
            return Ok(None);
        }
        let head = self.head().over(Opens::Goal, (Moment::Before, None));
        self.framed(head, bound, |s| {
            for term in case.holds() {
                all.push(s.truth_term(term, w)?);
            }
            for term in case.fails() {
                let fails = s.truth_term(term, w)?;
                all.push(w.not(fails));
            }
            Ok(Some(truths::all(all, w)))
        })
    }

    /// That the case `case` of `step` is taken on `event` where the step
    /// leaves the state as `left` says, with what its guard binds.
    fn case_holds(
        &mut self,
        step: StepRef<'m>,
        left: W::Truth,
        case: ViewedCase<'m>,
        event: Event,
        w: &mut W,
    ) -> Result<(W::Truth, BoundLocals<'m, W>), Why> {
        // The transition's body is read as the goal's own: a local of it
        // nothing binds is a value of its own.
        let goal = self.head().over(Opens::Goal, (Moment::Before, None));
        let (guard, bound) = self.framed(goal, Vec::new(), |session| {
            let guard = session.guard(step, case, event, w);
            (guard, session.env.here().cloned().collect())
        });
        let guard = guard?;
        Ok((both(left, &guard, w), bound))
    }

    /// That the pattern `pat` of a rule's occasion takes `event`, which
    /// `step` takes, with what it binds.
    pub(super) fn event_fields(
        &mut self,
        step: StepRef<'m>,
        (pat, event): (PatRef<'m>, Event),
        w: &mut W,
    ) -> Result<(W::Truth, BoundLocals<'m, W>), Why> {
        let goal = self.head().over(Opens::Goal, (Moment::Before, None));
        let (carried, bound) = self.framed(goal, Vec::new(), |session| {
            let carried =
                session.tried(|session, binds| session.step_carries(step, (pat, event), binds, w));
            (carried, session.env.here().cloned().collect())
        });
        Ok((carried?, bound))
    }

    /// That the pattern `pat` of an event of `step` takes `event`, with
    /// what it binds put in `binds`, read over the machine's event type.
    fn step_carries(
        &mut self,
        step: StepRef<'m>,
        (pat, event): (PatRef<'m>, Event),
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let layer: &'m Modelled = self.model;
        let on = layer
            .signed()
            .sigs()
            .of(step.machine().declared().id())
            .ok()
            .and_then(|sig| sig.on);
        self.carries(pat, event, (on, step.at()), binds, w)
    }

    /// The guard of `step` in the frame on top: what its event's pattern
    /// takes, each term of `holds` and the negation of each of `fails`.
    pub(super) fn guard(
        &mut self,
        step: StepRef<'m>,
        case: ViewedCase<'m>,
        event: Event,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let carried = self.tried(|session, binds| match case.on() {
            StepOn::Event(pat) => session.step_carries(step, (pat, event), binds, w).map(Some),
            StepOn::Op(served) => session.served_carries(&served, event, step.at(), binds, w),
        })?;
        let holds = case.holds().map(|term| (term, true));
        let fails = case.fails().map(|term| (term, false));
        let mut all = carried.unwrap_or_else(|| w.truth_of(true));
        for (term, asked) in holds.chain(fails) {
            // A test is reached where each before it leaves the case open.
            let before = truths::Reach::Opening(all.clone());
            let holds = self.reached_by(before, w, |s, w| s.truth_term(term, w))?;
            let holds = if asked { holds } else { w.not(holds) };
            all = truths::both(all, &holds, w);
        }
        Ok(all)
    }

    /// That the op `served` of a step takes is taken on `event`: the
    /// op's input is what the event carries, and a pattern of its fields
    /// reads them. None where it tests nothing.
    fn served_carries(
        &mut self,
        served: &Served<ViewedTerms<'m>>,
        _event: Event,
        at: NodeRef,
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let sig = self.model.signed().sigs().of(served.op).ok();
        let mut first_value = None;
        let mut first_ty = None;
        for (index, bound) in served.inputs.iter().enumerate() {
            let Some(local) = bound.local() else {
                continue;
            };
            let ty = local.ty();
            let value = self.atom(&Atom::of(AtomOf::OpArg(served.op, index)), ty, at, w)?;
            if index == 0 {
                first_value = Some(value.clone());
                first_ty = Some(ty);
            }
            binds.bind(local, LocalBound::Value(value));
        }
        if first_value.is_none()
            && let Some(ty) = sig.and_then(|sig| sig.one_input()).map(|one| one.value.ty)
        {
            first_value = Some(self.atom(&Atom::of(AtomOf::OpArg(served.op, 0)), ty, at, w)?);
            first_ty = Some(ty);
        }
        let (Some(pat), Some(value), Some(ty)) = (served.fields, first_value, first_ty) else {
            return Ok(None);
        };
        let on = Against { ty, at };
        self.takes(on, value, pat, binds, w)
            .and_then(|m| m.into_truth(w))
            .map(Some)
    }

    /// That the event's pattern `pat` takes `event`, with what it binds
    /// put in `binds`: each field it reads is a field of what the event
    /// carries. `on` is the event type.
    fn carries(
        &mut self,
        pat: PatRef<'m>,
        event: Event,
        (on, at): (Option<TyId>, NodeRef),
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        match pat.form() {
            Pat::Wild => Ok(w.truth_of(true)),
            Pat::Bind(local) => {
                let ty = local.ty();
                let on = on.unwrap_or(ty);
                let value = self.event_value(event, (on, ty), at, w)?;
                binds.bind(local, LocalBound::Value(value));
                Ok(w.truth_of(true))
            }
            Pat::Any(each) => {
                let mut any = Vec::with_capacity(each.len());
                for one in &each {
                    any.push(self.carries(*one, event, (on, at), binds, w)?);
                }
                Ok(truths::any(any, w))
            }
            Pat::Error(why) => Err(Why::Error(why)),
            Pat::Test(test, _) => self.carries_test(&test, event, (on, at), binds, w),
        }
    }

    /// That the test `test` an event's pattern makes takes `event`.
    fn carries_test(
        &mut self,
        test: &Test<fair_terms::Viewed<'m>>,
        event: Event,
        (on, at): (Option<TyId>, NodeRef),
        binds: &mut Binds<LocalRef<'m>, LocalBound<'m, W>>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        match test {
            Test::Arm(constructed, fields) => match *constructed {
                Constructed::Variant(variant) => {
                    let (Some(taken), Some(on)) = (VariantId::of(event.symbol()), on) else {
                        return Ok(w.truth_of(false));
                    };
                    if variant != taken {
                        return Ok(w.truth_of(false));
                    }
                    let whole = self.carried(taken, on, at, w)?;
                    let mut all = Vec::with_capacity(fields.len());
                    for (field, sub) in fields {
                        let value =
                            self.read_variant_field(whole.clone(), on, (taken, *field), w)?;
                        let against = Against { ty: value.ty, at };
                        all.push(self.takes(against, value, *sub, binds, w)?.into_truth(w)?);
                    }
                    Ok(truths::all(all, w))
                }
                Constructed::Record(_) => Ok(w.truth_of(false)),
            },
            // An event is of the type where an arm of it holds the event, and
            // what it carries meets each refinement the type states.
            Test::InType(bound, ty) => {
                let types = self.model.signed().types();
                let symbols = self.model.signed().names().symbols();
                let read = types.ty(*ty);
                let taken = VariantId::of(event.symbol())
                    .filter(|taken| read.takes_variant(*taken, symbols));
                let Some(taken) = taken else {
                    return Ok(w.truth_of(false));
                };
                let Some(on) = on.filter(|_| bound.is_some() || read.refined_within()) else {
                    return Ok(w.truth_of(true));
                };
                let whole = self.carried(taken, on, at, w)?;
                let is = if read.refined_within() {
                    self.in_type(&whole, *ty, at, w)?.into_truth(w)?
                } else {
                    w.truth_of(true)
                };
                if let Some(local) = bound {
                    let narrowed = self.narrowed(whole, local.ty(), at, w)?;
                    binds.bind(*local, LocalBound::Value(narrowed));
                }
                Ok(is)
            }
            // An event is a variant named as a value where the value is it.
            Test::Value(term) => {
                let Some(taken) = VariantId::of(event.symbol()) else {
                    return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
                };
                let value = self.meant(*term, w)?;
                let is = self.is_variant(value, taken, term.ty(), w)?;
                is.into_truth(w)
            }
            // An event is a variant: no number, text, list or tuple.
            Test::Written(_) | Test::Number(..) | Test::List(..) | Test::Tuple(..) => {
                Ok(w.truth_of(false))
            }
        }
    }

    /// The value an event binds to a local of its pattern: a variant's
    /// value as the event type `on`, an op's input as its type `ty`.
    pub(super) fn event_value(
        &mut self,
        event: Event,
        (on, ty): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        match event {
            Event::Variant(variant) => self.carried(variant, on, at, w),
            Event::Op(op) => {
                let atom = Atom::of(AtomOf::OpArg(op, 0));
                self.atom(&atom, ty, at, w)
            }
        }
    }

    /// What the event `variant` carries, as a value of the event type
    /// `on`: a variant that carries nothing is its value, and one that
    /// carries fields is one value of that variant for every transition
    /// that takes it.
    fn carried(&mut self, variant: VariantId, on: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        if !self.model.signed().names().layouts().carries(variant) {
            let value = self.variant_made(variant, on, Vec::new(), w)?;
            return Ok(value.retyped(self.resolved(on)));
        }
        let atom = Atom::of(AtomOf::Event(Event::Variant(variant)));
        let made = self.has_atom(&atom);
        let value = self.atom(&atom, on, at, w)?;
        if !made {
            let is = self
                .is_variant(value.clone(), variant, on, w)
                .and_then(|is| is.into_truth(w));
            let given = Given::new(GivenOf::Step, None, self.model);
            self.assume(is, given, w);
        }
        Ok(value)
    }

    /// That `step` leaves `state`: one of the sets it leaves holds it.
    pub(super) fn leaves(
        &mut self,
        step: StepRef<'m>,
        state: State<'m>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let sets = step.sets_left().map_err(|why| Why::Error(why.clone()))?;
        let mut any = Vec::new();
        for set in sets {
            any.push(self.in_states(set, state, at, w)?);
        }
        Ok(truths::any(any, w))
    }

    /// That `state` is one of `set`, read at `at`.
    pub(super) fn in_states(
        &mut self,
        set: States<'m>,
        state: State<'m>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        if !set.contains(state) {
            return Ok(w.truth_of(false));
        }
        match set.choice() {
            Some(of) => self.chosen_is(of, state, at, w),
            None => Ok(w.truth_of(true)),
        }
    }

    /// That the const `of`, which chooses among states, takes `state`.
    fn chosen_is(
        &mut self,
        of: ConstId,
        state: State<'m>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let ty = self
            .model
            .signed()
            .sigs()
            .of(of)
            .map_err(|why| Why::Error(why.clone()))?;
        let ty = self.resolved(*ty);
        let value = self.chosen(of, ty, at, w)?;
        let state = self.fin(state.id(), ty)?;
        self.equal(value, state, at, w)
    }

    /// The value of a state of the type `ty`.
    pub(super) fn fin(&self, state: VariantId, ty: TyId) -> Meaning<'m, W> {
        let value = EvalValue::fieldless(state, self.model.signed().names().layouts())?;
        Ok(Meant::known(Interim::from(value), self.resolved(ty)))
    }

    /// The const `of` as its body says: where the body is a value left
    /// undecided, one value of its type for every goal that reads it,
    /// with what bounds it assumed, so a choice the design leaves open is
    /// every value at once; and otherwise its body, read over those.
    fn chosen(&mut self, of: ConstId, ty: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        let layer: &'m Modelled = self.model;
        let opened = opened_body(layer.bodies().open(Valued::Const(of)), of.symbol())?;
        let root = opened.root();
        let Some(limits) = undecided_limits(root) else {
            return self.callee(Vec::new(), |session| session.meant(root, w));
        };
        let atom = Atom::of(AtomOf::Const(of));
        let known = self.has_atom(&atom);
        let value = self.atom(&atom, ty, at, w)?;
        if known {
            return Ok(value);
        }
        let said = self.callee(Vec::new(), |session| {
            let said = session.bounded(
                root.at(),
                (value.clone(), ty),
                (limits.domain, limits.holds),
                w,
            );
            all_truthful(said, w)
        });
        let given = Given::new(GivenOf::Bound, Some(atom), self.model);
        self.assume(said, given, w);
        Ok(value)
    }
}
