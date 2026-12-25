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
use fair_terms::{Constructed, LocalRef, Pat, PatRef, TermRef, Test, Viewed as ViewedTerms};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim};

use super::atom::{Atom, AtomOf};
use super::binders::Against;
use super::forms::undecided_limits;
use super::handles::{Given, GivenOf, Why};
use super::session::{
    BoundLocals, Interpreting, LocalBound, Meaning, Meant, Opens, OverMachine, Standing, Truthful,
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
        todo!()
    }
}

/// The body `opened` gives of the declaration `of`, or why a goal cannot
/// read it: it has none, or it holds an error.
pub(super) fn opened_body<'b, P: ?Sized>(
    opened: Result<Option<Opened<'b, P>>, &Reported>,
    of: Sym,
) -> Result<Opened<'b, P>, Why> {
    todo!()
}

/// The rule `rule` of `model`, opened.
pub(super) fn opened_rule(
    model: &Modelled,
    rule: fair_names::symbols::RuleId,
) -> Result<fair_sema::term::Contract<'_>, Why> {
    todo!()
}

impl<'m, 'b, W: World<'m>> Interpreting<'m, W, OverMachine<'m, 'b>> {
    /// That the step of `taker` is taken on its pair, with what its guard
    /// binds there.
    pub fn taken(&mut self, taker: Own<'b, Taker<'m>>, w: &mut W) -> PairTaken<'m, 'b, W> {
        todo!()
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
        todo!()
    }

    /// That the machine is in `state` before the step, where what the
    /// session interpreted so far read its state, and none where nothing
    /// did.
    pub fn in_state(&mut self, state: Own<'b, State<'m>>, w: &mut W) -> Option<W::Truth> {
        todo!()
    }

    /// That `state` is one of `set`: one of its states, and where a const
    /// chooses among them, the one it holds.
    pub fn in_set(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }
}

/// Turns a step guard error into the session's [`Why`].
pub(super) fn guard_why(err: GuardError<'_>) -> Why {
    todo!()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// That `step` is taken on `pair`: it leaves the state, and its guard
    /// holds with what its event carries, with what the guard binds.
    pub(super) fn pair_taken(
        &mut self,
        taker: Taker<'m>,
        w: &mut W,
    ) -> Result<(W::Truth, BoundLocals<'m, W>), Why> {
        todo!()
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
        todo!()
    }

    /// That the pattern `pat` of a rule's occasion takes `event`, which
    /// `step` takes, with what it binds.
    pub(super) fn event_fields(
        &mut self,
        step: StepRef<'m>,
        (pat, event): (PatRef<'m>, Event),
        w: &mut W,
    ) -> Result<(W::Truth, BoundLocals<'m, W>), Why> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The value an event binds to a local of its pattern: a variant's
    /// value as the event type `on`, an op's input as its type `ty`.
    fn event_value(
        &mut self,
        event: Event,
        (on, ty): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// What the event `variant` carries, as a value of the event type
    /// `on`: a variant that carries nothing is its value, and one that
    /// carries fields is one value of that variant for every transition
    /// that takes it.
    fn carried(&mut self, variant: VariantId, on: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// That `step` leaves `state`: one of the sets it leaves holds it.
    pub(super) fn leaves(
        &mut self,
        step: StepRef<'m>,
        state: State<'m>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That `state` is one of `set`, read at `at`.
    pub(super) fn in_states(
        &mut self,
        set: States<'m>,
        state: State<'m>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That the const `of`, which chooses among states, takes `state`.
    fn chosen_is(
        &mut self,
        of: ConstId,
        state: State<'m>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// The value of a state of the type `ty`.
    pub(super) fn fin(&self, state: VariantId, ty: TyId) -> Meaning<'m, W> {
        todo!()
    }

    /// The const `of` as its body says: where the body is a value left
    /// undecided, one value of its type for every goal that reads it,
    /// with what bounds it assumed, so a choice the design leaves open is
    /// every value at once; and otherwise its body, read over those.
    fn chosen(&mut self, of: ConstId, ty: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }
}
