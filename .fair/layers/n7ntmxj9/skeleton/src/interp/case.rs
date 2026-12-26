//! The small values a question is asked at, each in turn. A case gives each
//! input of a question a value, made where evaluation first reads it, and
//! the next case takes the next choice of the last value that has one, so
//! each case differs in something the question reads.
//!
//! A value the question only compares is one it met or a new one, and no
//! more: which one says nothing. What the question reads inside, a field of
//! a record, the letters of a text or the size of a number, is found as it
//! is evaluated, and the cases then start again with that varied too.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use fair_base::{Cited, CitedText};
use fair_names::symbols::{FieldId, RuleId, Sym};
use fair_sema::model::declared::{Declared, ObligationRef, kind};
use fair_sema::model::value::{ModelPartial, ModelValue};
use fair_sema::term::Contract;
use fair_terms::{Op, ReadBy};
use fair_types::SignedFiles;
use fair_types::kind::TyId;
use fair_value::{EvalValue, NoValue, Partial, Value, ValueOf};

use super::atom::{Atom, AtomOf};
use super::forms::skolem_plan;
use super::interpreted::{Computed, Interpreted, Once};
use super::laws::Linked;
use super::readback::BreakingInputs;
use super::session::{Interpreting, Session, Trusted};
use super::trial::{Trial, input_atom};
use crate::eval::{DesignStated, Eval, Evaluator, GivenHolds, Met};

mod along;
mod made;
mod mail;
mod run;

use along::Along;
pub use along::Waited;
use made::{Seeks, Values};
use run::Runs;
pub use run::{Far, OfRuns, Ran};

/// What evaluation of a question read of the values it met.
#[derive(Default)]
struct Reads {
    /// Each field read of a record or a variant.
    fields: BTreeSet<FieldId>,
    /// The texts and numbers read inside.
    inside: BTreeSet<EvalValue>,
    /// The texts and numbers written in what was read.
    written: BTreeSet<EvalValue>,
    /// The records and the variants with fields written in what was read.
    wholes: BTreeSet<EvalValue>,
    /// The texts the functions that read inside a text look for in it.
    sought: BTreeSet<&'static str>,
    /// What its terms had for values.
    seen: Seen,
    /// What the terms around those being read had, the outermost first.
    around: Vec<Seen>,
}

/// The values some terms had: each that one of them may have compared with
/// another is there.
#[derive(Clone, Default)]
pub(super) struct Seen {
    /// The texts, numbers and opaque values they hold.
    pub(super) values: BTreeSet<EvalValue>,
    /// Whether one of them had a value not known whole.
    pub(super) unknown: bool,
}

impl Seen {
    /// Takes in what other terms had.
    pub(super) fn join(&mut self, other: Seen) {
        todo!()
    }
}

/// What a call computes, the texts and numbers it read inside, and what its
/// terms had for values.
type Called = (Computed, BTreeSet<EvalValue>, Seen);

/// One case, which every session that asks a question of it shares.
#[derive(Clone)]
pub(crate) struct Case<'m> {
    reads: Rc<RefCell<Reads>>,
    /// How many more steps evaluation may take, each a read of a term or of a
    /// value's part, or a call.
    left: Rc<Cell<u64>>,
    /// The values it gives, none for a reading that records alone.
    values: Option<Rc<RefCell<Values<'m>>>>,
    /// Each call computed at known arguments, with what it read inside.
    calls: Rc<RefCell<HashMap<Once, Called>>>,
}

impl std::fmt::Debug for Case<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl Case<'_> {
    /// The value of the input `atom`, of the type `ty`, the same at each
    /// read; none where the case makes none.
    pub(super) fn input(&self, atom: &Atom, ty: TyId) -> Option<EvalValue> {
        todo!()
    }

    /// The value of the call of `of`, which no body computes, at `args`, of
    /// the type `ty`, the same at each call; none where the case makes none.
    pub(super) fn called(&self, of: ReadBy, args: Vec<EvalValue>, ty: TyId) -> Option<EvalValue> {
        todo!()
    }

    /// Says whether a call it gave no value yet is given one.
    pub(super) fn makes_calls(&self, makes: bool) {
        todo!()
    }

    /// Each call it gave a value, with its arguments.
    pub(super) fn calls_given(&self) -> Vec<(ReadBy, Box<[EvalValue]>)> {
        todo!()
    }

    /// Notes that all the design states of what the call of `of` at `args`
    /// gives was given there.
    pub(super) fn stated(&self, of: ReadBy, args: Vec<EvalValue>) {
        todo!()
    }

    /// Whether the case gave the call of `of` at `args` its value.
    pub(super) fn gave(&self, of: ReadBy, args: Vec<EvalValue>) -> bool {
        todo!()
    }

    /// Whether what the design states may rule out a value the case gave a
    /// call: not all of it was given there.
    fn leaves_calls_open(&self) -> bool {
        todo!()
    }

    /// How many calls it was asked the value of.
    fn given(&self) -> usize {
        todo!()
    }

    /// The values of `ty` that what is being read met, which a binder over
    /// every value of it is read at: none where the case makes none.
    pub(super) fn members(&self, ty: TyId) -> Option<Vec<EvalValue>> {
        todo!()
    }

    /// Those of `values` that are of `ty`.
    pub(super) fn of_type(&self, ty: TyId, values: &BTreeSet<EvalValue>) -> Vec<EvalValue> {
        todo!()
    }

    /// Each text or number of `ty` that the size holds, none of another type.
    pub(super) fn small(&self, ty: TyId) -> Vec<EvalValue> {
        todo!()
    }

    /// Whether the small values of its type stand for every value of the
    /// variable `var`, which none of them settles, or notes that they would.
    pub(super) fn small_stand(&self, var: Sym) -> bool {
        todo!()
    }

    /// Each value `ty` has, where those are few.
    pub(super) fn every_of(&self, ty: TyId) -> Option<Vec<EvalValue>> {
        todo!()
    }

    /// Whether `ty` asks something of its values.
    pub(super) fn asks(&self, ty: TyId) -> bool {
        todo!()
    }

    /// Two values of `ty`, a type whose values are told apart by comparing
    /// them, that are none of `had` nor held by a binder being read: none
    /// where two are not found.
    pub(super) fn new_two(&self, ty: TyId, had: &BTreeSet<EvalValue>) -> Option<[EvalValue; 2]> {
        todo!()
    }

    /// What `read` gives while a binder over every value of a type is read at
    /// `value`, with what its terms had for values. `beside` is a value no
    /// binder in it is to take for a new one.
    pub(super) fn holding<R>(
        &self,
        value: &EvalValue,
        beside: Option<&EvalValue>,
        read: impl FnOnce() -> R,
    ) -> (R, Seen) {
        todo!()
    }

    /// What `read` gives, with what its terms had for values.
    fn watched<R>(&self, read: impl FnOnce() -> R) -> (R, Seen) {
        todo!()
    }

    /// Notes what terms that were read had for values.
    pub(super) fn saw(&self, seen: Seen) {
        todo!()
    }

    /// Notes that a term had `value`, none where it is not known whole.
    pub(super) fn had(&self, value: Option<&Value>) {
        todo!()
    }

    /// The place of a member a binder over every value of a type is read at,
    /// which no other has.
    pub(super) fn place(&self) -> usize {
        todo!()
    }

    /// Whether it gives calls no body gives results that are to meet all that
    /// is stated of them.
    pub(super) fn fills(&self) -> bool {
        todo!()
    }

    /// Whether the question looks for a case it holds at.
    pub(super) fn seeks_holding(&self) -> bool {
        todo!()
    }

    /// The first values of `ty`, or each it has where `every`: none where it
    /// then has more than few.
    fn first_of(&self, ty: TyId, every: bool) -> Option<Vec<EvalValue>> {
        todo!()
    }

    /// What `compute` finds of the call `once`, computed once at a case.
    pub(super) fn call(&self, once: Once, compute: impl FnOnce(&Once) -> Computed) -> Computed {
        todo!()
    }

    /// Takes `count` of the steps left.
    pub(super) fn step(&self, count: u64) {
        todo!()
    }

    /// Whether no step is left.
    pub(super) fn spent(&self) -> bool {
        todo!()
    }

    /// Notes that evaluation read `field` of a value.
    pub(super) fn read_field(&self, field: FieldId) {
        todo!()
    }

    /// Notes that evaluation read inside each text and number of `values`.
    pub(super) fn read_into<'v>(&self, values: impl IntoIterator<Item = &'v EvalValue>) {
        todo!()
    }

    /// Notes that evaluation asked the native `op` of `args`: one that moves
    /// members about compares them alone, and any other reads inside each.
    pub(super) fn asked(&self, op: Op, args: &[EvalValue]) {
        todo!()
    }

    /// Notes that what is read holds `value`, written out.
    pub(super) fn wrote(&self, value: &EvalValue) {
        todo!()
    }
}

/// Hands `each` every text and number `value` holds, as a value.
fn for_each_literal(value: &EvalValue, each: &mut dyn FnMut(EvalValue)) {
    todo!()
}

/// Hands `each` every text, number and opaque value `value` holds.
fn for_each_leaf<T: Ord>(value: &ValueOf<T>, each: &mut dyn FnMut(&ValueOf<T>)) {
    todo!()
}

/// Hands `each` `value` and every value it holds.
fn for_each_part<T: Ord>(value: &ValueOf<T>, each: &mut dyn FnMut(&ValueOf<T>)) {
    todo!()
}

/// What a case gives a value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Input {
    /// An input of the goal, or a choice of the design.
    Atom(Atom),
    /// What the step a run takes after this many reads that is its own.
    At(u32, Atom),
    /// A call at these arguments of what no body computes.
    Call(ReadBy, Box<[EvalValue]>),
}

impl Input {
    /// Whether a run gives it in one of its states: what a place holds there,
    /// or what is a step's own.
    fn is_of_run(&self) -> bool {
        todo!()
    }

    /// It, as a message names it: `n`, `load(1)`.
    fn shown(&self, signed: &SignedFiles) -> CitedText<Cited> {
        todo!()
    }
}

/// The call of `of` at `args`, as a message names it: `load(1)`.
pub(super) fn call_shown(
    of: impl Into<Sym>,
    args: &[EvalValue],
    signed: &SignedFiles,
) -> CitedText<Cited> {
    todo!()
}

/// Why the cases of one size are not every value of what the question reads.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Cut {
    /// A collection may hold more members.
    Members,
    /// A text it reads inside may be longer, or a number larger.
    Inside,
    /// An int it reads inside is of a type that has few, each of which is
    /// tried at this size.
    Ends(usize),
    /// A value may nest deeper.
    Depth,
    /// It only compares values, which the cases take as the same or not.
    Compared,
    /// It reads what nothing computes, which gives any value the design
    /// allows.
    Called,
    /// The small values of the type of this variable, of a `∀` or a `∃`,
    /// stand for every value of it.
    Stand(Sym),
    /// A run may take more steps.
    Steps,
}

/// Whether the small values of a type stand for every value of a variable of a
/// `∀` or a `∃` over it that none of them settles.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Stand {
    #[default]
    No,
    /// They do not, and the case would say more where they did.
    Would,
    /// They do where one asks.
    May,
    /// They do for this one, and any after it.
    Do(Sym),
}

impl Cut {
    /// Whether a larger size has cases this one has not.
    const fn grows(self) -> bool {
        todo!()
    }
}

/// A question the values of a case answer.
#[derive(Clone, Copy, Debug)]
pub enum Asked<'q, 'm> {
    /// Whether what a type asks holds of a value given where it is asked.
    Meets(ObligationRef<'m>),
    /// Whether the rule of a trial holds at its inputs, by what it is given.
    Inputs(&'q Trial<'m>, Trusted),
    /// Whether a rule no step is held to holds, by what it is given.
    Rule(Contract<'m>, Trusted),
    /// Whether what the rule states of calls no body gives, and all else that
    /// is stated of those, holds of what the case gives them, at the first
    /// values of its variables.
    Table(RuleId),
    /// Whether all else that is stated of them does.
    TableBesides(RuleId),
    /// Whether all that is stated of these calls no body gives does, each with
    /// what it gave, but for this rule.
    Calls(&'q [Gave], Option<RuleId>),
    /// This, of runs that start in an initial state and take at most this
    /// many steps before the one asked last.
    Run(OfRuns<'m>, Far),
}

/// A call no body gives at these arguments, and what it gave.
pub(super) type Gave = (ReadBy, Vec<EvalValue>, EvalValue);

/// Whether functions the design allows give what some calls gave.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Allowed {
    /// They may, as far as is tried.
    Can,
    /// None do.
    Cannot,
    /// It is not told.
    Unread,
}

/// Whether functions the design allows give the calls `gave` what they gave,
/// where what is stated of them says more of one call by another: each result
/// alone meets what is stated of it alone.
pub(super) fn allowed(within: &Interpreted, gave: &[Gave], but: Option<RuleId>) -> Allowed {
    todo!()
}

/// What evaluation says of a question at one case.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Said {
    /// It holds there.
    Held,
    /// It breaks there.
    Broke,
    /// Something it is given is false there.
    Refused,
    /// It has no answer there.
    Unread,
}

/// The cases of a question at one size.
pub struct Cases<'q, 'm> {
    within: &'m Interpreted,
    asked: Asked<'q, 'm>,
    /// Why the first case with no answer had none.
    why: RefCell<Option<NoValue>>,
    case: Case<'m>,
    values: Rc<RefCell<Values<'m>>>,
    /// Each machine whose steps a run may take, the goal's own first.
    runs: OnceCell<Vec<Runs<'m>>>,
    /// What the rule asked along each run asks of it: none within where that
    /// is not read.
    along: OnceCell<Option<Along<'m>>>,
    /// What the rule read in the step of a run that breaks it.
    read: RefCell<Vec<(Atom, EvalValue)>>,
}

impl std::fmt::Debug for Cases<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl<'q, 'm> Cases<'q, 'm> {
    /// The cases of `asked` of the design `within` interprets in which
    /// each collection has at most `size` members, each text read inside
    /// at most `size` letters, and each number read inside lies from
    /// `-size` to `size` or beside one written. Evaluation takes at most the
    /// steps `left`, which it counts down.
    #[must_use]
    pub fn of(
        within: &'m Interpreted,
        asked: Asked<'q, 'm>,
        size: usize,
        left: &Rc<Cell<u64>>,
    ) -> Cases<'q, 'm> {
        todo!()
    }

    /// What evaluation says of the question at the next case, none after the
    /// last of this size. What the last case was found to read that no case
    /// varied yet starts them again.
    pub fn next_said(&mut self) -> Option<Said> {
        todo!()
    }

    /// What evaluation says of the question at the case.
    fn said(&self) -> Said {
        todo!()
    }

    /// What evaluation says of a question that `holds` or not at the case by
    /// what it is given, and whether all it was given before the laws of its
    /// calls was read.
    fn concluded(
        &self,
        holds: Result<bool, Option<NoValue>>,
        (was_read, given): (bool, &GivenHolds),
        trusted: Trusted,
    ) -> Said {
        todo!()
    }

    /// That the case has no answer, for `why` where that is known.
    fn no_answer(&self, why: Option<NoValue>) -> Said {
        todo!()
    }

    /// Whether the calls the case gave results, and each other call of what no
    /// body gives, have results that meet all that is stated of them, so what
    /// breaks there breaks for some functions the design allows: unread where
    /// they are of more values than few.
    fn completed(&self, trusted: Trusted) -> Said {
        todo!()
    }

    /// Whether all that `linked` states holds of what the case gives the calls
    /// it reads, at each of the first values of its variables, or at each they
    /// have where `every`. The first it does not hold at ends the case, so the
    /// next gives the last call read there another result.
    fn filled(&self, linked: &[Linked<'_>], every: bool) -> Said {
        todo!()
    }

    /// Moves to the next case: false after the last of this size.
    fn next_case(&mut self) -> bool {
        todo!()
    }

    /// Whether the case asked last gave an input a value its type refuses.
    fn refused(&self) -> bool {
        todo!()
    }

    /// Whether these are every value of what the question reads: for a table,
    /// every value of the variables of what is stated.
    #[must_use]
    pub fn complete(&self) -> bool {
        todo!()
    }

    /// Whether each call no body gives was given each result its type has.
    #[must_use]
    pub fn gives_each_result(&self) -> bool {
        todo!()
    }

    /// The variable of a `∀` or a `∃` over every value of a type for which the
    /// small values of the type stand, none where they stand for none.
    #[must_use]
    pub fn stands_for(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// Whether a larger size has cases this one has not.
    #[must_use]
    pub fn grows(&self) -> bool {
        todo!()
    }

    /// Whether these are runs up to a step, some of which start.
    #[must_use]
    pub fn runs_start(&self) -> bool {
        todo!()
    }

    /// The rules of states that leave these, runs up to a step, no state to
    /// start in.
    #[must_use]
    pub fn never_start(&self) -> Vec<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// Whether what is asked breaks where what a step sends comes again or out
    /// of turn, so these are the runs where it does not.
    #[must_use]
    pub fn comes_in_turn(&self) -> bool {
        todo!()
    }

    /// Whether what is asked says that something holds in the end.
    #[must_use]
    pub fn waits(&self) -> bool {
        todo!()
    }

    /// Whether these are runs up to a step.
    const fn is_to_step(&self) -> bool {
        todo!()
    }

    /// Whether runs that take more steps are all a larger size adds.
    #[must_use]
    pub fn goes_on(&self) -> bool {
        todo!()
    }

    /// The size at which these are every value of what the question reads,
    /// where the types of the ints it reads say all that is left.
    #[must_use]
    pub fn every_at(&self) -> Option<usize> {
        todo!()
    }

    /// Whether evaluation took each step it may.
    #[must_use]
    pub fn spent(&self) -> bool {
        todo!()
    }

    /// The first type of which too few values were found, as a message names it.
    #[must_use]
    pub fn unmade(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// Why the first case with no answer had none.
    #[must_use]
    pub fn unread(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// Each input the case asked last read, as a message names it, with its
    /// value, in the order read.
    #[must_use]
    pub fn named(&self) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        todo!()
    }

    /// Each call the case asked last gave a value, as a message names it, with it.
    #[must_use]
    pub fn named_calls(&self) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        todo!()
    }

    fn named_where(&self, which: fn(&Input) -> bool) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        todo!()
    }

    /// What the refinement `owed` asks says of its value at the case asked last.
    #[must_use]
    pub fn met(&self, owed: ObligationRef<'m>) -> Met<'m> {
        todo!()
    }

    /// The inputs of the case asked last and what the function of `trial`
    /// gives for them; none where it does not compute.
    #[must_use]
    pub fn gives(&self, trial: &Trial<'m>) -> Option<BreakingInputs<'m>> {
        todo!()
    }
}
