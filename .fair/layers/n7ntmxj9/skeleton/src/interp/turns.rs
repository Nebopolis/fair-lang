//! The calls the rules of a body name, and those the `do` list of a call so
//! named makes. Each is made where its rule makes it, after the one before
//! it: where one of them writes what another reads or writes, the state each
//! leaves is a moment of its own.

use std::rc::Rc;

use fair_names::symbols::Doer;
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Place, Reach, ReachesAll};
use fair_sema::model::{EffectCalls, Modelled};
use fair_syntax::NodeRef;
use fair_terms::{Binder, CallRef, Callee, Passed, StepMade, TermRef, Viewed};

use crate::moment::Moment;

use super::atom::{Atom, Site};
use super::case::Case;
use super::handles::{GivenOf, Why};
use super::machine::opened_rule;
use super::precondition::names_calls;
use super::session::{
    Across, Framing, Interpreting, MadeAt, NamedCall, Standing, Truthful, TypesAre,
};
use super::step::{Argued, Parts, bind_result};
use super::theory::{Readout, Theory, World};
use super::truths::{self, then};

/// The stretch of a step that a call made in turn takes.
pub(super) struct Turn<T> {
    /// The moment it is made at.
    from: Moment,
    callee: Callee,
    writes: Reach,
    /// Where it is made.
    holds: T,
}

/// What a body and the calls it makes say.
pub(super) struct TurnsRead<'m, W: Theory<'m>> {
    /// What its rules say, each true where the body is not run.
    pub(super) rules: Vec<W::Truth>,
    /// Whether each of its rules was read, so that `calls` lists every call.
    pub(super) is_whole: bool,
    /// Each call it makes, after those before it.
    pub(super) calls: Vec<TurnRead<'m, W>>,
    /// Each place one writes, with where that one is made.
    pub(super) written: Vec<(Place, W::Truth)>,
    /// That each such place holds, once the body is done, what the last of
    /// the calls leaves there.
    pub(super) stays: Vec<W::Truth>,
}

/// One call a body makes.
pub(super) struct TurnRead<'m, W: Theory<'m>> {
    pub(super) call: NamedCall<'m, W>,
    pub(super) moments: (Moment, Moment),
    /// What its own body says.
    pub(super) body: Rc<TurnsRead<'m, W>>,
}

impl<'m, W: Theory<'m>> TurnsRead<'m, W> {
    pub(super) const fn new() -> Self {
        todo!()
    }

    /// What its calls say, and what the body holds once they are made.
    pub(super) fn left(&self) -> Vec<W::Truth> {
        todo!()
    }

    /// What is known where the `nth` of its calls is made, if its rules hold.
    pub(super) fn before(&self, nth: usize) -> Vec<W::Truth> {
        todo!()
    }

    fn said_by(&self, count: usize) -> Vec<W::Truth> {
        todo!()
    }
}

/// Which side of each `∨` and which member of each `∃` that names calls one
/// reading of a body takes: the calls it names there are made, and no other of
/// the `∨` or the `∃`.
#[derive(Default)]
pub(super) struct Choices {
    /// Each `∨`, and each `∃` at each member, as the reading met it, with
    /// whether its left side, or that member, is taken.
    each: Vec<(Site, bool)>,
}

impl Choices {
    /// Whether the left side of the `∨`, or the member of the `∃`, at `site` is
    /// taken.
    fn takes(&mut self, site: Site) -> bool {
        todo!()
    }

    /// The choices of the next reading: none after the last.
    pub(super) fn next(mut self) -> Option<Choices> {
        todo!()
    }
}

/// The member of an `∃` that a reading takes.
pub(super) enum Taken<F> {
    /// The body is read in this frame.
    Member(F),
    /// It takes none, so the `∃` does not hold.
    Nothing,
}

impl<F> Taken<F> {
    /// The frame of the member taken.
    pub(super) fn member(self) -> Option<F> {
        todo!()
    }
}

/// What a body does before the calls its rules name are made: the moment its
/// `do` list leaves, what that writes, and which of it they may write again.
struct Done {
    last: Moment,
    writes: Reach,
    again: Vec<Place>,
}

impl<'m, W: Theory<'m>> NamedCall<'m, W> {
    /// Whether the order in which it and `other` are made changes what either
    /// reads or leaves.
    fn meets(&self, other: &Self) -> bool {
        todo!()
    }
}

/// Whether `w` knows `truth` to be `known`.
fn is_known<'m, W: World<'m>>(truth: &W::Truth, known: bool, w: &W) -> bool {
    todo!()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The call made in turn that leaves `moment`.
    fn turn(&self, moment: Moment) -> Option<&Turn<W::Truth>> {
        todo!()
    }

    /// Whether this reading of its body takes the left side of the `∨` at `t`:
    /// none where it names no call, or no choice is read.
    pub(super) fn takes_left(&mut self, t: TermRef<'m>) -> Option<bool> {
        todo!()
    }

    /// The member that this reading takes of those the `∃` of `t` lists: none
    /// where it lists none or names no call, or no choice is read.
    pub(super) fn member_taken(
        &mut self,
        t: TermRef<'m>,
        binder: &Binder<Viewed<'m>>,
        w: &mut W,
    ) -> Result<Option<Taken<Framing<'m, W>>>, Why> {
        todo!()
    }

    /// The moment of the step before `moment`.
    pub(super) fn moment_before(&self, moment: Moment) -> Moment {
        todo!()
    }

    /// What the stretch of the step that ends at `moment` does to `place`.
    pub(super) fn does_to(&self, moment: Moment, place: &Place) -> Frame {
        todo!()
    }

    /// Whether that stretch writes only places strictly below `place`.
    pub(super) fn writes_below(&self, moment: Moment, place: &Place) -> bool {
        todo!()
    }

    /// What is called in that stretch, where a call takes it.
    pub(super) fn writer(&self, moment: Moment) -> Option<Callee> {
        todo!()
    }

    /// Where the call that takes that stretch is made: none for one the step
    /// always makes.
    pub(super) fn made_where(&self, moment: Moment) -> Option<W::Truth> {
        todo!()
    }

    /// Whether every stretch after `from`, up to the one that ends at `to`,
    /// keeps `place`. True where `to` is not after `from`.
    pub(super) fn kept_between(&self, from: Moment, to: Moment, place: &Place) -> bool {
        todo!()
    }

    /// `made`, a call the frame on top names, as it is made where `holds` in
    /// the body read from the first of `moments` to the second.
    pub(super) fn named_call(
        &self,
        made: MadeAt<'m, W>,
        (holds, types): (W::Truth, TypesAre<'m, W>),
        places: Vec<Option<Atom>>,
        moments: (Moment, Moment),
    ) -> NamedCall<'m, W> {
        todo!()
    }
}

impl<'m, W: World<'m>, H> Interpreting<'m, W, Across<'m, H>> {
    /// How many calls the rules read so far name.
    pub(super) fn named_len(&self) -> usize {
        todo!()
    }

    fn named_since(&self, from: usize) -> Vec<NamedCall<'m, W>> {
        todo!()
    }

    /// Gives what each call that a rule of a call the step makes names says
    /// where it is made, from the `from`th, and what it leaves.
    pub(super) fn named_calls(
        &mut self,
        from: usize,
        parts: &mut Parts<'m, W>,
        w: &mut W,
    ) -> TurnsRead<'m, W> {
        todo!()
    }

    /// Gives what each of `named` says, the calls the rules of one body name,
    /// which reads the first of `moments` and leaves the second: where the
    /// order they are made in shows, each is made from where the one before it
    /// leaves off, the first of them once the body has `done` its own.
    fn body_calls(
        &mut self,
        (moments, at): ((Moment, Moment), NodeRef),
        named: &[NamedCall<'m, W>],
        done: Done,
        (parts, read): (&mut Parts<'m, W>, &mut TurnsRead<'m, W>),
        w: &mut W,
    ) {
        todo!()
    }

    /// The moment that a call of `callee`, which writes `writes` where `holds`,
    /// leaves when it is made at `last`.
    fn turn_after(
        &mut self,
        last: Moment,
        (callee, writes, holds): (Callee, &Reach, &W::Truth),
    ) -> Moment {
        todo!()
    }

    /// That where a call that writes `place` is made, as `holds` says, the
    /// body leaves at `to` what the last of its calls left there at `last`.
    fn stays(
        &mut self,
        place: &Place,
        (last, to): (Moment, Moment),
        (holds, at): (&W::Truth, NodeRef),
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Gives what `one` says, made at the first of `moments` and leaving the
    /// second: what each call of its `do` list says, then its rules, then each
    /// call they name.
    fn call_says(
        &mut self,
        one: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        (parts, read): (&mut Parts<'m, W>, &mut TurnsRead<'m, W>),
        w: &mut W,
    ) {
        todo!()
    }

    /// What `one` is given: an argument it writes is the place it names, and
    /// each other is the value the rule that names the call reads.
    pub(super) fn argued(&self, one: &NamedCall<'m, W>) -> Vec<Argued<'m, W>> {
        todo!()
    }

    /// Gives what each call of the `do` list of `one` says, made in order from
    /// the first of the moments of `one`.
    fn does(
        &mut self,
        one: &NamedCall<'m, W>,
        argued: &[Argued<'m, W>],
        (from, to): (Moment, Moment),
        (parts, read): (&mut Parts<'m, W>, &mut TurnsRead<'m, W>),
        w: &mut W,
    ) -> Done {
        todo!()
    }

    /// The call `call` of the `do` list of `doer`, as `one`, a call of `doer`
    /// given `argued`, makes it at the first of `moments`.
    fn call_done(
        &mut self,
        (one, argued): (&NamedCall<'m, W>, &[Argued<'m, W>]),
        (doer, call): (Doer, CallRef<'m>),
        moments: (Moment, Moment),
        w: &mut W,
    ) -> Result<NamedCall<'m, W>, Why> {
        todo!()
    }
}
