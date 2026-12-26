//! The values the cases of one size give, made where evaluation first reads
//! them. Each choice a value takes is a step of one path, and the next case
//! takes the next step.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

use fair_lang_base::Rational;
use fair_names::symbols::{FieldId, RuleId, Sym, VarId, VariantId};
use fair_sema::model::Modelled;
use fair_sema::model::place::Root;
use fair_syntax::{CollectionKind, NodeRef};
use fair_terms::ReadBy;
use fair_types::kind::{Base, EnumHeld, TyForm, TyId, kinds};
use fair_types::num::NumBase;
use fair_value::{EvalValue, Opaque, OpaqueKind, ValueOf};

use super::along::{Along, Claim, Graph};
use super::mail::Mail;
use super::run::{At, Far, Held, Kept, Running};
use super::{Cut, Input, Reads, Stand, for_each_leaf};
use crate::eval::Eval;
use crate::interp::ends::Ends;

/// The most ints a type holds that are each tried.
const EVERY: usize = 4096;

/// The most ints a type holds that are each tried of one input or member
/// among others.
const FEW: usize = 256;

/// The most states of runs that are kept.
const STATES: usize = 20_000;

/// How many types within one another are read for how many values one has.
const NESTED: usize = 4;

/// How deep a value nests before each part of it is its least.
const DEEP: usize = 12;

/// The texts of the forms a design's types ask for, but for those of one
/// letter alone.
const TEXTS: [&str; 8] = ["/a", "/b", "a/b", "a.rs", "b.rs", "a/b.rs", "1", ""];

/// How long the new texts of one letter alone are.
const LONG: [usize; 21] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 20, 24, 32, 40, 64,
];

/// The new texts a value is made of, in order: a letter, then those of the
/// forms a design's types ask for, then longer ones.
fn plain_texts() -> impl Iterator<Item = String> {
    todo!()
}

/// The new numbers a value is made of.
const NUMBERS: [i128; 24] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 20, 50, 99, 100, 101, 1000, 1024, 10_000, 100_000, 1_000_000,
    -1, -2, -3,
];

/// How many opaque values are told apart.
const OPAQUE: u32 = 64;

/// The most texts a question writes that the texts it reads inside are made of.
const PIECES: usize = 3;

/// The choices one case takes, of which the next case takes the next.
#[derive(Default)]
struct Path {
    /// Each choice taken, with how many there were.
    taken: Vec<(usize, usize)>,
    /// How many of them this case has read.
    at: usize,
}

impl Path {
    /// The choice this case takes of `count`.
    fn of(&mut self, count: usize) -> usize {
        todo!()
    }

    /// Takes the next choices after the first `from` of this case, which
    /// stand: false where there are none.
    fn again(&mut self, from: usize) -> bool {
        todo!()
    }
}

/// What the cases so far were found to read, which each later one varies.
#[derive(Default)]
struct Learned {
    /// The fields read of a record or a variant.
    fields: BTreeSet<FieldId>,
    /// The types whose texts or numbers are read inside.
    inside: BTreeSet<TyId>,
    /// The texts and numbers written in what is read.
    written: BTreeSet<EvalValue>,
    /// The records and the variants with fields written in what is read.
    wholes: BTreeSet<EvalValue>,
    /// The texts its functions look for.
    sought: BTreeSet<&'static str>,
    /// The machines beside its own a run takes steps of.
    machines: BTreeSet<usize>,
    /// The rules of states a run is given.
    rules: BTreeSet<RuleId>,
    /// Whether runs note when each event comes.
    timed: bool,
    /// Whether what a step sends comes once, and in turn.
    ordered: bool,
}

impl Learned {
    /// How much it holds, which only grows.
    fn count(&self) -> usize {
        todo!()
    }
}

/// How many values that differ are kept of a type.
const WAYS: usize = 64;

/// Things that differ, such as the values of a type.
#[derive(Clone)]
struct Ways<T> {
    each: Rc<[T]>,
    /// Whether there is no other.
    whole: bool,
}

/// The fields of a record or a variant, each with a value.
type Filled = Vec<(FieldId, EvalValue)>;

/// Each way to take one value of each of `parts`, at most [`WAYS`], the first
/// part's changing fastest.
fn products(parts: &[Ways<EvalValue>]) -> Ways<Vec<EvalValue>> {
    todo!()
}

/// The whole numbers beside `n`.
fn beside(n: Rational) -> [Rational; 2] {
    todo!()
}

/// The small texts or numbers of a type, with the place of each.
struct Small {
    each: Vec<EvalValue>,
    at: BTreeMap<EvalValue, usize>,
    /// Why they are not every value of it, none where they are.
    cut: Option<Cut>,
}

/// What the value a case makes is.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Makes {
    /// What a place holds before a step of a run.
    Before,
    #[default]
    Other,
}

/// What one case holds.
#[derive(Clone, Default)]
pub(super) struct Now {
    /// Each input the case read, with its value, or none where it has none.
    pub(super) inputs: Vec<(Input, Option<EvalValue>)>,
    /// The texts, numbers and opaque values it holds, by their type with no
    /// refinement.
    met: Vec<(TyId, EvalValue)>,
    /// The type each was made of.
    made_of: Vec<(EvalValue, TyId)>,
    /// Each way the fields a type's values are only compared by were filled.
    rests: Vec<(Holder, usize)>,
    /// The value of each input that is no text, number or opaque value, by
    /// its type with no refinement.
    wholes: Vec<(TyId, EvalValue)>,
    /// How many of the values it holds, and of the ways their other fields
    /// are filled, were new where made.
    new: usize,
    /// How many calls it was asked the value of.
    pub(super) given: usize,
    /// Whether a call it gave no value yet has none.
    pub(super) closed: bool,
    /// Whether what breaks at it is asked whether functions the design allows
    /// give the results it gave.
    pub(super) fills: bool,
    /// Each call it gave a value at which all that is stated of it was given.
    pub(super) stated: Vec<Input>,
    /// Whether it gave an input a value its type refuses.
    pub(super) refused: bool,
    /// The texts, numbers and opaque values it gave inputs and calls.
    gave: BTreeSet<EvalValue>,
    /// The value each binder being read over every value of a type is read at,
    /// with one no binder in it is to take for a new one, the innermost last.
    pub(super) held: Vec<(EvalValue, Option<EvalValue>)>,
    /// How many members such binders were read at.
    pub(super) places: usize,
    /// Whether small values stand for each in such a binder.
    pub(super) stand: Stand,
    makes: Makes,
    /// Where the run it takes stands, where it takes one.
    pub(super) run: Option<Running>,
}

/// A call of what no body computes, at its arguments.
type Call = (ReadBy, Box<[EvalValue]>);

/// All that what comes after a state of a run reads of what was before.
#[derive(Clone, PartialEq, Eq, Hash)]
struct State {
    /// What each place read or written so far holds there.
    held: BTreeMap<At, Option<EvalValue>>,
    /// What each call gave, the same all along the run.
    calls: BTreeMap<Call, Option<EvalValue>>,
    kept: Kept,
}

/// The places and the calls a state says something of.
type SaysOf = (Box<[At]>, Box<[Call]>);

/// The states runs reached.
#[derive(Default)]
struct Reached {
    /// Each with its place in the graph, where a rule asks for one.
    each: HashMap<State, usize>,
    /// What each says something of.
    said: BTreeSet<SaysOf>,
}

impl Reached {
    /// Whether what may come after `state` may come after one already reached:
    /// one that says the same of less, as what it does not say may be anything.
    fn covers(&self, state: &State) -> bool {
        todo!()
    }

    /// Adds `state`, with its place in the graph.
    fn adds(&mut self, state: State, at: usize) {
        todo!()
    }
}

/// A record or a variant, by its type with no refinement.
type Holder = (TyId, Option<VariantId>);

/// What values hold.
#[derive(Default)]
struct Had {
    /// The texts, numbers and opaque values, by their type with no refinement.
    met: Vec<(TyId, EvalValue)>,
    /// How the fields nothing reads were filled.
    rests: BTreeSet<(Holder, usize)>,
}

/// What a question looks for among its cases, which says what a call no body
/// gives may give there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Seeks {
    /// One it breaks at. No value of what the design says nothing of breaks it.
    Break,
    /// Results of calls that meet all that is stated of them.
    Table,
    /// One it holds at, which any value the design allows may show.
    Holding,
}

/// The values of the cases of one size.
pub(super) struct Values<'m> {
    model: &'m Modelled,
    /// What holds a value to its type.
    typed: Eval<'m>,
    /// What that reads.
    type_reads: Rc<RefCell<Reads>>,
    /// A node of the model, at which a value is asked whether it is of a type.
    at: Option<NodeRef>,
    size: usize,
    /// How many more steps evaluation may take.
    left: Rc<Cell<u64>>,
    path: Path,
    learned: Learned,
    /// How much was learned when the cases last started, none before they do.
    counted: Option<usize>,
    /// Whether a type asks something of its values whole.
    asking: HashMap<TyId, bool>,
    /// Whether a text, a number or an opaque value is of a type.
    allowed: HashMap<(TyId, EvalValue), bool>,
    /// The types that did not answer whether some value is of them.
    unread: BTreeSet<TyId>,
    /// The values found of each type the question only compares.
    pools: HashMap<TyId, Ways<EvalValue>>,
    /// Values that differ of each type the question does not read.
    ways: HashMap<TyId, Ways<EvalValue>>,
    /// The ways to fill the fields the question does not read.
    /// The first of each are those the question writes, this many.
    rests: HashMap<Holder, (usize, Ways<Filled>)>,
    /// The small values of each type read inside.
    smalls: HashMap<TyId, Rc<Small>>,
    /// The results a call is given one of, by its type, where the case fills a
    /// table of calls.
    listed: HashMap<TyId, Rc<[EvalValue]>>,
    pub(super) seeks: Seeks,
    /// Whether a call was given one of some of the results of its type alone.
    pub(super) lists_some: bool,
    /// Whether a table was given what is stated at some of the values of its
    /// variables alone.
    pub(super) leaves_some: bool,
    pub(super) cut: BTreeSet<Cut>,
    /// The first type of which too few values were found.
    pub(super) unmade: Option<TyId>,
    reached: Reached,
    pub(super) graph: Graph,
    /// Those the cases to come go on from, the nearest to a start first.
    from: VecDeque<Now>,
    /// What each case starts with: the state it goes on from, where it is of a
    /// run that started.
    root: Now,
    /// Whether runs go on from there, the same for each step they may take:
    /// none until one is asked for.
    goes_on: Option<bool>,
    pub(super) now: Now,
}

impl<'m> Values<'m> {
    /// The values of the size `size`, held to their types by `typed`, which
    /// notes in `type_reads` what it reads.
    pub(super) fn of(
        model: &'m Modelled,
        (typed, type_reads): (Eval<'m>, Rc<RefCell<Reads>>),
        at: Option<NodeRef>,
        size: usize,
        left: Rc<Cell<u64>>,
    ) -> Values<'m> {
        todo!()
    }

    /// Moves to the next case, false after the last of this size. What the
    /// last case was found to read, `reads`, starts them again where some of
    /// it is new.
    pub(super) fn next(&mut self, reads: Reads) -> bool {
        todo!()
    }

    /// Takes the case from its first choice again.
    pub(super) fn again(&mut self) {
        todo!()
    }

    /// Takes in what evaluation was found to read.
    fn learn(&mut self, reads: Reads) {
        todo!()
    }

    /// The choice this case takes of `count` things that are no value.
    pub(super) fn choose(&mut self, count: usize) -> usize {
        todo!()
    }

    /// std's `now`.
    pub(super) fn now_var(&self) -> VarId {
        todo!()
    }

    /// The type of what the place at `path` of `root` holds, through the
    /// fields of records.
    pub(super) fn place_ty(&self, root: Root, path: &[FieldId]) -> Option<TyId> {
        todo!()
    }

    /// The fields of a record of `ty`, none for any other type.
    pub(super) fn fields_of(&self, ty: TyId) -> Option<Vec<FieldId>> {
        todo!()
    }

    /// The record of `ty` whose fields hold `each`: none, which refuses the
    /// case, where `ty` has none such.
    pub(super) fn record(&mut self, ty: TyId, each: Filled) -> Option<EvalValue> {
        todo!()
    }

    /// Which machines beside its own a run takes steps of, among those of the
    /// design, and the rules of states it is given.
    pub(super) fn needed(&self) -> (BTreeSet<usize>, BTreeSet<RuleId>) {
        todo!()
    }

    /// How much runs were found to need.
    pub(super) fn needs(&self) -> usize {
        todo!()
    }

    /// Notes that runs take steps of `machines` too.
    pub(super) fn joins(&mut self, machines: Vec<usize>) {
        todo!()
    }

    /// Notes that `rule` is given of each state of a run.
    pub(super) fn gives(&mut self, rule: RuleId) {
        todo!()
    }

    /// Whether runs note when each event comes.
    pub(super) const fn is_timed(&self) -> bool {
        todo!()
    }

    /// Notes that runs note when each event comes: whether that is new.
    pub(super) const fn times(&mut self) -> bool {
        todo!()
    }

    /// Whether what a step sends comes once, and in turn.
    pub(super) const fn is_ordered(&self) -> bool {
        todo!()
    }

    /// Notes that what a step sends is to come once, and in turn.
    pub(super) const fn orders(&mut self) {
        todo!()
    }

    /// Whether runs may take more steps than `far` says each does: as long as
    /// they are all there is left to ask.
    pub(super) fn may_go_on(&mut self, taken: usize, far: Far) -> bool {
        todo!()
    }

    /// Has cases go on from the state the run stands in, after those from each
    /// state reached before.
    pub(super) fn goes_on_from(&mut self) {
        todo!()
    }

    /// Notes that runs go on from the state the run stands in that are not
    /// followed.
    pub(super) fn leaves_off(&mut self) {
        todo!()
    }

    /// Whether some run reached a state.
    pub(super) fn has_reached(&self) -> bool {
        todo!()
    }

    /// Whether a run, along which `along` is asked where some rule is, is the
    /// first to reach the state it stands in: another that does goes on as it
    /// did.
    pub(super) fn reaches(&mut self, along: Option<&Along<'_>>) -> bool {
        todo!()
    }

    /// Forgets each value the run met that no place holds any more, nor what
    /// was sent, nor a call that has its result: what it takes from here on may
    /// be it as well as any other new one.
    pub(super) fn forget(&mut self, held: &Held, mail: &Mail) {
        todo!()
    }

    /// Adds to `had` what `value`, of `ty`, holds.
    fn holds(&self, ty: TyId, value: &EvalValue, had: &mut Had) {
        todo!()
    }

    /// Adds to `had` how the fields of `value`, of `holder`, that nothing reads
    /// were filled.
    fn filled(&self, holder: Holder, value: &EvalValue, had: &mut Had) {
        todo!()
    }

    pub(super) fn bare(&self, ty: TyId) -> TyId {
        todo!()
    }

    /// The value of `input`, of the type `ty`, the same at each read.
    pub(super) fn input(&mut self, input: Input, ty: TyId) -> Option<EvalValue> {
        todo!()
    }

    /// Gives the call `call` the value `value`, chosen already.
    pub(super) fn give(&mut self, call: Input, value: &EvalValue) {
        todo!()
    }

    /// Adds to `each`, values of `ty`, those of `values` that are of it.
    pub(super) fn add_of(
        &mut self,
        ty: TyId,
        values: &[(TyId, EvalValue)],
        each: &mut Vec<EvalValue>,
    ) {
        todo!()
    }

    /// Whether the case gives calls results that are to meet all that is stated.
    pub(super) fn fills(&self) -> bool {
        todo!()
    }

    /// A value of `ty` out of those a table gives its calls.
    fn listed(&mut self, ty: TyId) -> Option<EvalValue> {
        todo!()
    }

    /// The first values of `ty`, one more of them than the size, or each it
    /// has where `every`: none where it then has more than are found.
    pub(super) fn first_of(&mut self, ty: TyId, every: bool) -> Option<Vec<EvalValue>> {
        todo!()
    }

    /// The values of `ty` the case met, those of `seen`, which its terms had,
    /// and those the binders around hold.
    pub(super) fn members(&mut self, ty: TyId, seen: &BTreeSet<EvalValue>) -> Vec<EvalValue> {
        todo!()
    }

    /// Those of `values` that are of `ty`.
    pub(super) fn of_type(&mut self, ty: TyId, values: &BTreeSet<EvalValue>) -> Vec<EvalValue> {
        todo!()
    }

    /// Each text or number of `ty` that the size holds, none of another type.
    pub(super) fn small_ones(&mut self, ty: TyId) -> Vec<EvalValue> {
        todo!()
    }

    /// The variable small values stand for each value of, where they do.
    pub(super) fn stood(&self) -> Option<Sym> {
        todo!()
    }

    /// Each value of `ty`, a type of ints that states both ends, where they
    /// are few.
    pub(super) fn every_of(&mut self, ty: TyId) -> Option<Vec<EvalValue>> {
        todo!()
    }

    /// The ints from one end `ty` states to the other, where they are few.
    fn between(&mut self, ty: TyId) -> Option<std::ops::RangeInclusive<i128>> {
        todo!()
    }

    /// Whether `ty` asks something of its values.
    pub(super) fn asks(&mut self, ty: TyId) -> bool {
        todo!()
    }

    /// Two values of `ty` that are none of `had`, nor held or met: none where
    /// two are not found, or its values are not told apart by comparing them.
    pub(super) fn new_two(
        &mut self,
        ty: TyId,
        had: &BTreeSet<EvalValue>,
    ) -> Option<[EvalValue; 2]> {
        todo!()
    }

    /// Whether `ty` asks something of its values whole.
    fn asks_whole(&mut self, ty: TyId) -> bool {
        todo!()
    }

    /// Whether `value`, each part of which is of its type, meets all `ty`
    /// asks of its values.
    pub(super) fn allows(&mut self, ty: TyId, value: &EvalValue) -> bool {
        todo!()
    }

    /// The values of `bare` the case met or the question writes that `ty` allows.
    fn known(&mut self, ty: TyId, bare: TyId) -> Vec<EvalValue> {
        todo!()
    }

    /// Whether a value of `bare` is a text, a number or an opaque value.
    pub(super) fn is_leaf(&self, bare: TyId) -> bool {
        todo!()
    }

    /// Whether the text or number `value` has the form of a value of `bare`.
    pub(super) fn is_leaf_of(&self, bare: TyId, value: &EvalValue) -> bool {
        todo!()
    }

    /// Each value of `ty`, a text, a number or an opaque value of `bare`,
    /// that is found: of the plain ones, then of those made of the texts and
    /// numbers its type writes.
    fn pool(&mut self, ty: TyId, bare: TyId) -> Ways<EvalValue> {
        todo!()
    }

    /// Adds to `each`, ints of `ty`, those of it beside one of them in turn,
    /// up to a few.
    fn reached(&mut self, ty: TyId, each: &mut Vec<EvalValue>) {
        todo!()
    }

    /// Adds to `each`, where they are ratios of `ty`, those halfway between
    /// two of them in turn, up to a few.
    fn halved(&mut self, ty: TyId, each: &mut Vec<EvalValue>) {
        todo!()
    }

    /// The first value found of `ty` that the case has not met and is not in
    /// `had`.
    fn unmet(&mut self, ty: TyId, bare: TyId, had: &[EvalValue]) -> Option<EvalValue> {
        todo!()
    }

    /// Each small text or number of `ty`, a value of `bare`.
    fn small_of(&mut self, ty: TyId, bare: TyId) -> Rc<Small> {
        todo!()
    }

    /// Adds to `each`, small ints of `bare`, those nearest each end that `ty`
    /// states: why they are then not every value of it, none where they are.
    fn near_ends(&mut self, ty: TyId, bare: TyId, each: &mut Vec<EvalValue>) -> Option<Cut> {
        todo!()
    }

    /// Notes that no value of `ty` is had here, so the case says nothing.
    fn none_of(&mut self, ty: TyId) {
        todo!()
    }

    /// A text, a number or an opaque value of `ty`: one the case holds or a
    /// new one where the question only compares it, and else each small one.
    fn leaf(&mut self, ty: TyId, bare: TyId) -> Option<EvalValue> {
        todo!()
    }

    /// Each text or number of `bare` this size holds.
    fn small(&self, bare: TyId) -> Vec<EvalValue> {
        todo!()
    }

    /// Each text of at most this many pieces: the texts the question writes
    /// or its functions look for, the shortest first, and a plain letter.
    ///
    /// None, and no step left, where they are more than the steps left.
    fn small_texts(&self) -> Vec<EvalValue> {
        todo!()
    }

    /// A value `ty` allows; none where the case has none, which refuses it.
    fn value(&mut self, ty: TyId, depth: usize) -> Option<EvalValue> {
        todo!()
    }

    /// Whether the question or a type reads `field` on its own, or no two
    /// members of a collection share its value.
    fn is_read(&self, field: FieldId) -> bool {
        todo!()
    }

    /// The fields the values `all` hold that nothing reads, where each holds
    /// one value wherever it stands: which one says nothing.
    pub(super) fn unread_in<'v>(
        &self,
        all: impl Iterator<Item = &'v EvalValue>,
    ) -> BTreeSet<FieldId> {
        todo!()
    }

    /// The parts `fields` of a value of `holder`: each one the question or a
    /// type reads on its own, one no two members of a collection share the
    /// value of too, and the others together, as filled before or in a new way.
    fn fields(
        &mut self,
        holder: Holder,
        fields: Vec<FieldId>,
        depth: usize,
    ) -> Option<Vec<(FieldId, EvalValue)>> {
        todo!()
    }

    /// The fields `fields` of a value of `holder`, which the question does not
    /// read, filled as in a value the case had or the question writes, or in a
    /// new way.
    fn rest_of(&mut self, holder: Holder, fields: &[FieldId]) -> Option<Filled> {
        todo!()
    }

    /// How `fields` are filled in each value of `holder` the question writes.
    fn written_ways(&self, holder: Holder, fields: &[FieldId]) -> Vec<Filled> {
        todo!()
    }

    /// Ways to fill `fields` of a value of `holder`.
    fn field_ways(&mut self, holder: TyId, fields: &[FieldId]) -> Option<Ways<Filled>> {
        todo!()
    }

    /// The members of a collection: at most this size of them, and at most
    /// `all`, where it has no more.
    fn many(&mut self, ty: TyId, depth: usize, all: Option<usize>) -> Option<Vec<EvalValue>> {
        todo!()
    }

    /// How many values `ty` has at most, where its form alone says few, asked
    /// `deep` types within another.
    fn count_of(&mut self, ty: TyId, deep: usize) -> Option<usize> {
        todo!()
    }

    /// The fields of `ty`, a record, no two members of a collection a step
    /// starts from share the value of.
    fn unique_of(&self, ty: TyId) -> Vec<FieldId> {
        todo!()
    }

    /// The members of a set, each once. Where none holds what is new, any
    /// other order of them is another case, and one of them does.
    fn many_apart(&mut self, ty: TyId, depth: usize) -> Option<Vec<EvalValue>> {
        todo!()
    }

    /// The variants a value of an enum of the form `form` may be of at
    /// `depth`: past this size of nesting, those that carry nothing, where it
    /// has one.
    fn variants(&mut self, form: &kinds::Enum, depth: usize) -> Vec<VariantId> {
        todo!()
    }

    /// A value of the form of `bare`, whatever `ty` asks of it whole.
    fn form_of(&mut self, ty: TyId, bare: TyId, depth: usize) -> Option<EvalValue> {
        todo!()
    }

    /// Values of `ty` that differ.
    fn ways(&mut self, ty: TyId) -> Ways<EvalValue> {
        todo!()
    }

    /// Values of the form of `ty` that differ, whatever it asks of them
    /// whole, and whether the form has no other: none where it is none.
    fn ways_of(&mut self, ty: TyId) -> Option<(Vec<EvalValue>, bool)> {
        todo!()
    }

    /// Values of the variant `of` of `holder` that differ, and whether it has
    /// no other.
    fn variant_ways(&mut self, holder: TyId, of: VariantId) -> Option<(Vec<EvalValue>, bool)> {
        todo!()
    }
}
