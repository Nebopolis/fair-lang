//! The calls the rules of a body name. A rule only states, so each such call
//! is a fact of the whole body: it finds what the body finds and leaves what
//! the body leaves, and no order between two of them is said. A `do` list
//! alone says one, so the calls of the `do` list of a call so named are made
//! one after another, and the state each leaves is a moment of its own.

use fair_names::symbols::Doer;
use fair_sema::model::effects::Touch;
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Place, PlaceAt, Reach};
use fair_sema::model::{EffectCalls, Modelled};
use fair_syntax::NodeRef;
use fair_terms::{CallRef, Callee, Passed, StepMade, TermRef};
use fair_value::EvalValue;

use crate::moment::Moment;

use super::atom::Atom;
use super::case::call_shown;
use super::handles::{GivenOf, Why};
use super::machine::opened_rule;
use super::readback::Clash;
use super::session::{MadeAt, NamedCall, Session, Truthful, TypesAre};
use super::step::{Argued, Parts, bind_result};
use super::theory::{Readout, Theory, World};
use super::truths::{self, both, then};

/// The stretch of a step that a call of the `do` list of a call a rule names
/// takes.
pub(super) struct Turn<T> {
    /// The moment it is made at.
    from: Moment,
    callee: Callee,
    writes: Reach,
    /// Where it is made.
    holds: T,
}

/// Two calls that the rules of one body name, of which one writes a place the
/// other reads or writes: what the body leaves depends on which is made first.
pub(super) struct Unordered<'m, W: Theory<'m>> {
    pub(super) calls: [MadeAt<'m, W>; 2],
    /// A place whose value depends on it.
    pub(super) place: Option<Place>,
    /// Where both are made, and are not one call named twice.
    pub(super) clash: Truthful<'m, W>,
}

impl<'m, W: World<'m>> Unordered<'m, W> {
    /// The two calls and the place, as a finding names them.
    pub(super) fn said(&self, model: &'m Modelled) -> Clash<'m> {
        todo!()
    }
}

/// What the calls of a `do` list leave, once each is made.
pub(super) struct Done {
    pub(super) last: Moment,
    pub(super) writes: Reach,
}

/// Whether `w` knows `truth` to be `known`.
fn is_known<'m, W: World<'m>>(truth: &W::Truth, known: bool, w: &W) -> bool {
    todo!()
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The call of a named call's `do` list that leaves `moment`.
    fn turn(&self, moment: Moment) -> Option<&Turn<W::Truth>> {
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

    /// What `one` is given: an argument it writes is the place it names, and
    /// each other is the value the rule that names the call reads.
    pub(super) fn argued(&self, one: &NamedCall<'m, W>) -> Vec<Argued<'m, W>> {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// How many calls the rules read so far name.
    pub(super) fn named_len(&self) -> usize {
        todo!()
    }

    /// Gives what each call says that the rules of a body name, from the
    /// `from`th named: they are the rules read since.
    pub(super) fn named_calls(&mut self, from: usize, parts: &mut Parts<'m, W>, w: &mut W) {
        todo!()
    }

    /// Where the order of `one` and `other` changes what the design states:
    /// both are made, are not one call named twice, and one writes a thing that
    /// the other, of which some rule says what it does, reads or writes. None
    /// where that is nowhere.
    fn unordered(
        &mut self,
        one: &NamedCall<'m, W>,
        other: &NamedCall<'m, W>,
        w: &mut W,
    ) -> Option<Unordered<'m, W>> {
        todo!()
    }

    /// Whether what `made` gives as its argument of that number names a file or
    /// another thing of the store, where any other value is of the state.
    fn names_thing(&self, made: &MadeAt<'m, W>, nth: usize) -> bool {
        todo!()
    }

    /// That what the first of two calls writes as its argument of that number
    /// is what the second is given as its own, `is_written` being whether the
    /// second writes it.
    fn is_one_thing(
        &mut self,
        [(one, nth), (other, other_nth)]: [(&MadeAt<'m, W>, usize); 2],
        is_written: bool,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That `one` and `other` are both made, and are not one call named twice.
    fn both_made(
        &mut self,
        one: &NamedCall<'m, W>,
        other: &NamedCall<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Gives what `one` says, made at the first of `moments` and leaving the
    /// second: what each call of its `do` list says, then its rules, then each
    /// call they name.
    pub(super) fn call_says(
        &mut self,
        one: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        parts: &mut Parts<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    /// Makes each call of the `do` list of `one`, given `argued`, in order from
    /// the first of the moments of `one`, and gives each to `each` with the
    /// moments it is made at and leaves. None where it has no such list.
    pub(super) fn does(
        &mut self,
        one: &NamedCall<'m, W>,
        argued: &[Argued<'m, W>],
        (from, to): (Moment, Moment),
        w: &mut W,
        mut each: impl FnMut(&mut Self, &NamedCall<'m, W>, (Moment, Moment), &mut W),
    ) -> Result<Option<Done>, Why> {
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

    /// That each place the calls of a `do` list wrote holds at `to`, which the
    /// call that makes them leaves, what the last of them left there. A run
    /// finds it there where that call `is_made`.
    pub(super) fn stay(
        &mut self,
        done: &Done,
        (to, at): (Moment, NodeRef),
        is_made: bool,
        w: &mut W,
    ) -> Vec<Truthful<'m, W>> {
        todo!()
    }

    /// Whether the step may make two calls whose order changes what it leaves
    /// and is said by no `do` list.
    #[must_use]
    pub fn may_be_unordered(&self) -> bool {
        todo!()
    }

    /// Where each two such calls of the step are both made.
    pub(super) fn clashes(&mut self, w: &mut W) -> Vec<W::Truth> {
        todo!()
    }

    /// That no two such calls of the step are both made.
    pub fn is_ordered(&mut self, w: &mut W) -> W::Truth {
        todo!()
    }
}
