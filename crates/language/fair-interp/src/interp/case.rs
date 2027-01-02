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
use fair_names::symbols::{Callable, FieldId, RuleId, Sym};
use fair_sema::model::declared::{Declared, ObligationRef, kind};
use fair_sema::model::place::Place;
use fair_sema::model::start::GivenIn;
use fair_sema::model::value::{ModelPartial, ModelValue};
use fair_sema::term::Contract;
use fair_terms::{Op, ReadBy};
use fair_types::SignedFiles;
use fair_types::kind::TyId;
use fair_value::{EvalValue, NoValue, Partial, Value, ValueOf};

use super::atom::{Atom, AtomOf};
use super::forms::skolem_plan;
use super::handles::AtTypes;
use super::interpreted::{Computed, Interpreted, Once, Told};
use super::laws::{Beside, Linked};
use super::readback::BreakingInputs;
use super::session::{Asker, Interpreting, Session, Trusted};
use super::trial::{Trial, input_atom};
use crate::eval::{DesignStated, Eval, Evaluator, GivenHolds, Met};

mod along;
mod fixed;
mod made;
mod mail;
mod run;

use along::Along;
pub use along::Waited;
use fixed::FixedEval;
use made::{Seeks, Values};
use run::Runs;
pub use run::{Far, OfRuns, Ran, Stuck, Walked};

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
    /// Whether a text was read letter by letter.
    letters: bool,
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
        self.values.extend(other.values);
        self.unknown |= other.unknown;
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
    /// Inputs and fields fixed by the question's condition, none when none are fixed.
    fixed: Option<Rc<FixedEval<'m>>>,
    /// Each call computed at known arguments, with what it read inside.
    calls: Rc<RefCell<HashMap<Once, Called>>>,
}

impl std::fmt::Debug for Case<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Case")
    }
}

impl Case<'_> {
    /// The value of the input `atom`, of the type `ty`, the same at each
    /// read; none where the case makes none.
    pub(super) fn input(&self, atom: &Atom, ty: TyId) -> Option<EvalValue> {
        let values_cell = self.values.as_ref()?;
        let (input, existing, refused) = {
            let values = values_cell.borrow();
            // What an op a step takes carries is each step's own.
            let input = match (&atom.root, &values.now.run) {
                (AtomOf::OpArg(..) | AtomOf::CallArg(..), Some(run)) => {
                    Input::At(run.taken(), atom.clone())
                }
                _ => Input::Atom(atom.clone()),
            };
            let existing = (values.now.inputs.iter())
                .find(|read| read.input == input)
                .map(|read| read.value.clone());
            (input, existing, values.now.refused)
        };
        if let Some(known) = existing {
            return known;
        }
        if refused {
            return None;
        }
        if atom.parts.is_empty()
            && let AtomOf::Local(sym) = atom.root
            && let Some(parts) = self.fixed.as_ref().and_then(|f| f.resolve(self, sym))
        {
            return values_cell.borrow_mut().input_fixed(input, ty, parts);
        }
        values_cell.borrow_mut().input(input, ty)
    }

    /// The value of the call of `of`, which no body computes, at `args`, of
    /// the type `ty`, the same at each call; none where the case makes none.
    pub(super) fn called(
        &self,
        of: AtTypes<ReadBy>,
        args: Vec<EvalValue>,
        ty: TyId,
    ) -> Option<EvalValue> {
        let mut values = self.values.as_ref()?.borrow_mut();
        let call = Input::Call(of, args.into());
        if values.now.closed && !values.now.inputs.iter().any(|read| read.input == call) {
            return None;
        }
        values.now.given += 1;
        values.cut.insert(Cut::Called);
        values.input(call, ty)
    }

    /// Says whether a call it gave no value yet is given one.
    pub(super) fn makes_calls(&self, makes: bool) {
        if let Some(values) = &self.values {
            values.borrow_mut().now.closed = !makes;
        }
    }

    /// Each call it gave a value, with its arguments.
    pub(super) fn calls_given(&self) -> Vec<(AtTypes<ReadBy>, Box<[EvalValue]>)> {
        let Some(values) = &self.values else {
            return Vec::new();
        };
        let values = values.borrow();
        let calls = values
            .now
            .inputs
            .iter()
            .filter_map(|read| match &read.input {
                Input::Call(of, args) => Some((*of, args.clone())),
                Input::Atom(_) | Input::At(..) => None,
            });
        calls.collect()
    }

    /// Notes that all the design states of what the call of `of` at `args`
    /// gives was given there.
    pub(super) fn stated(&self, of: AtTypes<ReadBy>, args: Vec<EvalValue>) {
        if let Some(values) = &self.values {
            let call = Input::Call(of, args.into());
            values.borrow_mut().now.stated.push(call);
        }
    }

    /// Whether the case gave the call of `of` at `args` its value.
    pub(super) fn gave(&self, of: AtTypes<ReadBy>, args: Vec<EvalValue>) -> bool {
        let call = Input::Call(of, args.into());
        self.values.as_ref().is_some_and(|values| {
            let inputs = &values.borrow().now.inputs;
            inputs.iter().any(|read| read.input == call)
        })
    }

    /// Whether what the design states may rule out a value the case gave a
    /// call: not all of it was given there.
    fn leaves_calls_open(&self) -> bool {
        self.values.as_ref().is_some_and(|values| {
            let now = &values.borrow().now;
            (now.inputs.iter().map(|read| &read.input))
                .any(|input| matches!(input, Input::Call(..)) && !now.stated.contains(input))
        })
    }

    /// How many calls it was asked the value of.
    fn given(&self) -> usize {
        (self.values.as_ref()).map_or(0, |values| values.borrow().now.given)
    }

    /// The values of `ty` that what is being read met, which a binder over
    /// every value of it is read at: none where the case makes none.
    pub(super) fn members(&self, ty: TyId) -> Option<Vec<EvalValue>> {
        let reads = self.reads.borrow();
        let seen = reads.around.iter().chain([&reads.seen]);
        let seen: BTreeSet<EvalValue> = seen.flat_map(|one| &one.values).cloned().collect();
        drop(reads);
        Some(self.values.as_ref()?.borrow_mut().members(ty, &seen))
    }

    /// Those of `values` that are of `ty`.
    pub(super) fn of_type(&self, ty: TyId, values: &BTreeSet<EvalValue>) -> Vec<EvalValue> {
        (self.values.as_ref()).map_or_else(Vec::new, |own| own.borrow_mut().of_type(ty, values))
    }

    /// Each text or number of `ty` that the size holds, none of another type.
    pub(super) fn small(&self, ty: TyId) -> Vec<EvalValue> {
        (self.values.as_ref()).map_or_else(Vec::new, |own| own.borrow_mut().small_ones(ty))
    }

    /// Whether the small values of its type stand for every value of the
    /// variable `var`, which none of them settles, or notes that they would.
    pub(super) fn small_stand(&self, var: Sym) -> bool {
        self.values.as_ref().is_some_and(|values| {
            let stand = &mut values.borrow_mut().now.stand;
            *stand = match *stand {
                Stand::No | Stand::Would => Stand::Would,
                Stand::May => Stand::Do(var),
                Stand::Do(first) => Stand::Do(first),
            };
            matches!(stand, Stand::Do(_))
        })
    }

    /// Each value `ty` has, where those are few.
    pub(super) fn every_of(&self, ty: TyId) -> Option<Vec<EvalValue>> {
        self.values.as_ref()?.borrow_mut().every_of(ty)
    }

    /// Whether `ty` asks something of its values.
    pub(super) fn asks(&self, ty: TyId) -> bool {
        (self.values.as_ref()).is_none_or(|values| values.borrow_mut().asks(ty))
    }

    /// Two values of `ty`, a type whose values are told apart by comparing
    /// them, that are none of `had` nor held by a binder being read: none
    /// where two are not found.
    pub(super) fn new_two(&self, ty: TyId, had: &BTreeSet<EvalValue>) -> Option<[EvalValue; 2]> {
        self.values.as_ref()?.borrow_mut().new_two(ty, had)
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
        if let Some(values) = &self.values {
            let held = (value.clone(), beside.cloned());
            values.borrow_mut().now.held.push(held);
        }
        let found = self.watched(read);
        if let Some(values) = &self.values {
            values.borrow_mut().now.held.pop();
        }
        found
    }

    /// What `read` gives, with what its terms had for values.
    fn watched<R>(&self, read: impl FnOnce() -> R) -> (R, Seen) {
        {
            let mut reads = self.reads.borrow_mut();
            let around = std::mem::take(&mut reads.seen);
            reads.around.push(around);
        }
        let found = read();
        let mut reads = self.reads.borrow_mut();
        let around = reads.around.pop().unwrap_or_default();
        (found, std::mem::replace(&mut reads.seen, around))
    }

    /// Notes what terms that were read had for values.
    pub(super) fn saw(&self, seen: Seen) {
        self.reads.borrow_mut().seen.join(seen);
    }

    /// Notes that a term had `value`, none where it is not known whole.
    pub(super) fn had(&self, value: Option<&Value>) {
        let mut reads = self.reads.borrow_mut();
        let Some(value) = value else {
            reads.seen.unknown = true;
            return;
        };
        for_each_leaf(value, &mut |one| {
            let Ok(one) = one.clone().leave() else {
                reads.seen.unknown = true;
                return;
            };
            reads.seen.values.insert(one);
        });
    }

    /// The place of a member a binder over every value of a type is read at,
    /// which no other has.
    pub(super) fn place(&self) -> usize {
        self.values.as_ref().map_or(0, |values| {
            let now = &mut values.borrow_mut().now;
            now.places += 1;
            now.places
        })
    }

    /// Whether it gives calls no body gives results that are to meet all that
    /// is stated of them.
    pub(super) fn fills(&self) -> bool {
        (self.values.as_ref()).is_some_and(|values| values.borrow().fills())
    }

    /// Whether the question looks for a case it holds at.
    pub(super) fn seeks_holding(&self) -> bool {
        (self.values.as_ref()).is_some_and(|values| values.borrow().seeks == Seeks::Holding)
    }

    /// The first values of `ty`, or each it has where `every`: none where it
    /// then has more than few.
    fn first_of(&self, ty: TyId, every: bool) -> Option<Vec<EvalValue>> {
        self.values.as_ref()?.borrow_mut().first_of(ty, every)
    }

    /// What `compute` finds of the call `once`, computed once at a case of one
    /// question. Where frames ran out under a deep caller it has no value, and
    /// each caller then reads the body itself.
    pub(super) fn call(&self, once: Once, compute: impl FnOnce(&Once) -> Computed) -> Computed {
        /// The most calls held at once.
        const HELD: usize = 4096;
        if let Some((found, inside, seen)) = self.calls.borrow().get(&once) {
            let mut reads = self.reads.borrow_mut();
            reads.inside.extend(inside.iter().cloned());
            reads.seen.join(seen.clone());
            return found.clone();
        }
        self.step(1);
        let before = std::mem::take(&mut self.reads.borrow_mut().inside);
        let given = self.given();
        let (mut found, seen) = self.watched(|| compute(&once));
        // What is stated of a call the case gives a value is given where the goal reads it.
        if self.given() > given {
            found.known = None;
        }
        let mut reads = self.reads.borrow_mut();
        let inside = std::mem::replace(&mut reads.inside, before);
        reads.inside.extend(inside.iter().cloned());
        reads.seen.join(seen.clone());
        let mut calls = self.calls.borrow_mut();
        if calls.len() >= HELD {
            calls.clear();
        }
        calls.insert(once, (found.clone(), inside, seen));
        found
    }

    /// Takes `count` of the steps left.
    pub(super) fn step(&self, count: u64) {
        self.left.set(self.left.get().saturating_sub(count));
    }

    /// Whether no step is left.
    pub(super) fn spent(&self) -> bool {
        self.left.get() == 0
    }

    /// Notes that evaluation read `field` of a value.
    pub(super) fn read_field(&self, field: FieldId) {
        self.step(1);
        self.reads.borrow_mut().fields.insert(field);
    }

    /// Notes that evaluation read inside each text and number of `values`.
    pub(super) fn read_into<'v>(&self, values: impl IntoIterator<Item = &'v EvalValue>) {
        self.step(1);
        let mut reads = self.reads.borrow_mut();
        for value in values {
            for_each_literal(value, &mut |one| {
                reads.inside.insert(one);
            });
        }
    }

    /// Notes that evaluation asked the native `op` of `args`: one that moves
    /// members about compares them alone, and any other reads inside each.
    pub(super) fn asked(&self, op: Op, args: &[EvalValue]) {
        let sought = match op {
            Op::Length
            | Op::First
            | Op::Index
            | Op::Take
            | Op::Drop
            | Op::Nth
            | Op::InsertAt
            | Op::ReplaceAt
            | Op::Flatten
            | Op::Zip
            | Op::Lookup
            | Op::Keys
            | Op::Values
            | Op::Entries
            | Op::SetOf
            | Op::Dedupe
            | Op::OrderedUnion
            | Op::UnionAll
            | Op::Sees => None,
            Op::SplitOnce
            | Op::Split
            | Op::StartsWith
            | Op::EndsWith
            | Op::Contains
            | Op::Head
            | Op::Tail
            | Op::Chars
            | Op::Abs
            | Op::Decimal
            | Op::Fresh
            | Op::Median => Some([].as_slice()),
            Op::Lines | Op::SplitLines | Op::Paragraphs => Some(["\n"].as_slice()),
            Op::Trim | Op::TrimEnd | Op::Words => Some([" "].as_slice()),
            Op::Lower => Some(["A"].as_slice()),
            Op::ParseDecimal => Some(["0", "1", "-"].as_slice()),
        };
        if let Some(sought) = sought {
            let mut reads = self.reads.borrow_mut();
            reads.sought.extend(sought);
            reads.letters |= op == Op::Chars;
            drop(reads);
            return self.read_into(args);
        }
        // What a map holds is listed in the order of its keys.
        if matches!(op, Op::Values | Op::Entries) {
            for arg in args {
                if let ValueOf::Map(pairs) = arg {
                    self.read_into(pairs.keys());
                }
            }
        }
        // A place in a list is a number it counts to, and a text's length its letters'.
        let counted = args.iter().filter(|one| match one {
            ValueOf::Num(_) => true,
            ValueOf::Text(_) => op == Op::Length,
            _ => false,
        });
        self.read_into(counted);
    }

    /// Notes that what is read holds `value`, written out.
    pub(super) fn wrote(&self, value: &EvalValue) {
        let mut reads = self.reads.borrow_mut();
        for_each_part(value, &mut |one| {
            match one {
                ValueOf::Text(_) | ValueOf::Num(_) => reads.written.insert(one.clone()),
                ValueOf::Record(_) | ValueOf::Variant(_) => reads.wholes.insert(one.clone()),
                _ => false,
            };
        });
    }
}

/// Hands `each` every text and number `value` holds, as a value.
fn for_each_literal(value: &EvalValue, each: &mut dyn FnMut(EvalValue)) {
    for_each_leaf(value, &mut |one| {
        if matches!(one, ValueOf::Text(_) | ValueOf::Num(_)) {
            each(one.clone());
        }
    });
}

/// Hands `each` every text, number and opaque value `value` holds.
fn for_each_leaf<T: Ord>(value: &ValueOf<T>, each: &mut dyn FnMut(&ValueOf<T>)) {
    for_each_part(value, &mut |one| {
        if matches!(one, ValueOf::Text(_) | ValueOf::Num(_) | ValueOf::Opaque(_)) {
            each(one);
        }
    });
}

/// Hands `each` `value` and every value it holds.
fn for_each_part<T: Ord>(value: &ValueOf<T>, each: &mut dyn FnMut(&ValueOf<T>)) {
    each(value);
    match value {
        ValueOf::Record(fields) => fields.iter().for_each(|(_, one)| for_each_part(one, each)),
        ValueOf::Variant(fields) => fields.iter().for_each(|(_, one)| for_each_part(one, each)),
        ValueOf::List(items) | ValueOf::Tuple(items) => {
            items.iter().for_each(|one| for_each_part(one, each));
        }
        ValueOf::Set(items) => items.iter().for_each(|one| for_each_part(one, each)),
        ValueOf::Map(pairs) => pairs.iter().for_each(|(key, held)| {
            for_each_part(key, each);
            for_each_part(held, each);
        }),
        ValueOf::Provided(provided) => for_each_part(&provided.value, each),
        ValueOf::Text(_)
        | ValueOf::Num(_)
        | ValueOf::Opaque(_)
        | ValueOf::Truth(_)
        | ValueOf::None
        | ValueOf::Node(_)
        | ValueOf::Member(_)
        | ValueOf::Type(_)
        | ValueOf::Check(_) => {}
    }
}

/// What a case gives a value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Input {
    /// An input of the goal, or a choice of the design.
    Atom(Atom),
    /// What the step a run takes after this many reads that is its own.
    At(u32, Atom),
    /// A call at these arguments of what no body computes.
    Call(AtTypes<ReadBy>, Box<[EvalValue]>),
}

impl Input {
    /// Whether a run gives it in one of its states: what a place holds there,
    /// or what is a step's own.
    fn is_of_run(&self) -> bool {
        match self {
            Input::At(..) => true,
            Input::Atom(atom) => atom.held_at().is_some(),
            Input::Call(..) => false,
        }
    }

    /// It, as a message names it: `n`, `load(1)`.
    fn shown(&self, signed: &SignedFiles) -> CitedText<Cited> {
        let symbols = signed.names().symbols();
        match self {
            Input::Atom(atom) | Input::At(_, atom) => atom.shown(symbols),
            Input::Call(of, args) => call_shown(of.map(Sym::from), args, signed),
        }
    }
}

/// The call of `of` at `args`, as a message names it: `load(1)`.
pub(super) fn call_shown(
    of: AtTypes<Sym>,
    args: &[EvalValue],
    signed: &SignedFiles,
) -> CitedText<Cited> {
    let mut said = of.cited(signed);
    if args.is_empty() {
        return said;
    }
    said = said.text("(");
    for (at, arg) in args.iter().enumerate() {
        said = said
            .text(if at == 0 { "" } else { ", " })
            .then(&arg.said(signed));
    }
    said.text(")")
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
    /// A call that no step makes may change what a run reads between two of its
    /// steps.
    Alone,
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
        match self {
            Cut::Members | Cut::Inside | Cut::Ends(_) | Cut::Depth | Cut::Stand(_) | Cut::Steps => {
                true
            }
            Cut::Compared | Cut::Called | Cut::Alone => false,
        }
    }
}

/// A question the values of a case answer.
#[derive(Clone, Copy, Debug)]
pub enum Asked<'q, 'm> {
    /// Whether what a type asks holds of a value given where it is asked, by what is
    /// known of the state there.
    Meets(ObligationRef<'m>, &'q GivenIn<'m>),
    /// Whether the rule of a trial holds at its inputs, by what it is given.
    Inputs(&'q Trial<'m>, Trusted),
    /// Whether a rule no step is held to holds, by what it is given.
    Rule(Contract<'m>, Trusted),
    /// Whether what the rule states of calls no body gives, and all else that
    /// is stated of those, holds of what the case gives them, at the first
    /// values of its variables. What a function promises of its own calls is
    /// followed from one to the next where this tells that each can meet it.
    Table(RuleId, &'q Told),
    /// Whether all else that is stated of them does.
    TableBesides(RuleId, &'q Told),
    /// Whether all that is stated of these calls no body gives does, each with
    /// what it gave, but for this rule and what these promise, as far as this
    /// does not tell that a promise rules nothing out.
    Calls {
        /// The calls no body gives, each with what it gave.
        gave: &'q [Gave],
        /// A rule left out of what is checked.
        but: Option<RuleId>,
        /// The functions and definitions whose promises are left out.
        unsaid: &'q BTreeSet<Sym>,
        /// What the question was told of functions that answer apart.
        told: &'q Told,
        /// Who asks, which decides which rules of other folders are visible.
        asker: Asker,
    },
    /// This, of runs that start in an initial state and take at most this
    /// many steps before the one asked last.
    Run(OfRuns<'q, 'm>, Far),
}

/// A call no body gives at the arguments `args`, and the value it gave.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Gave {
    pub(super) of: AtTypes<ReadBy>,
    pub(super) args: Vec<EvalValue>,
    pub(super) value: EvalValue,
    /// At which types a call may give the value.
    pub(super) gives_at: AtTypes<ReadBy>,
}

/// Whether functions the design allows are found that give the calls `gave` what they gave,
/// and that anything else is stated of what the functions `of_state` give, whose results at
/// two states differ and so are not compared. What the rule `but` says, and what each of
/// `unsaid` promises, is left out.
///
/// # Errors
/// What this function promises of them may rule it out, and `told` does not say whether it can.
pub(super) fn are_allowed(
    within: &Interpreted,
    gave: &[Gave],
    of_state: &[Sym],
    (but, unsaid, told, who): (Option<RuleId>, &BTreeSet<Sym>, &Told, Asker),
) -> Result<bool, Callable> {
    let is_apart = |by| told.is_apart(by);
    let symbols = within.model().signed().names().symbols();
    let beside = Beside {
        but,
        unsaid,
        is_apart: &is_apart,
        asker: who,
    };
    let mut of: Vec<Sym> = gave.iter().map(|one| one.of.of.symbol()).collect();
    of.extend(of_state);
    if let Some(by) = within.laws().waits_on(&of, beside, told, symbols) {
        return Err(by);
    }
    let asked = Asked::Calls {
        gave,
        but,
        unsaid,
        told,
        asker: who,
    };
    Ok(!within.laws().are_stated(of_state, beside, symbols) && are_found(within, asked))
}

/// Whether values are found that the further calls may give beside those `asked` gives, so
/// that all that is stated of any of them holds, as far as is tried.
fn are_found(within: &Interpreted, asked: Asked<'_, '_>) -> bool {
    /// The most steps this takes.
    const STEPS: u64 = 1 << 18;
    /// The largest size it is asked at, where a type has more values.
    const LARGEST: usize = 3;
    let left = Rc::new(Cell::new(STEPS));
    for size in 1..=LARGEST {
        let mut cases = Cases::of(within, asked, size, &left);
        let said = std::iter::from_fn(|| cases.next_said()).find(|said| *said != Said::Refused);
        match said {
            // It may break at a value that the small ones only stand for.
            Some(Said::Held) => return cases.unmade().is_none() && cases.stands_for().is_none(),
            // More values tell no more of calls that go on without end.
            Some(_) if !cases.gives_each_result() => return false,
            Some(_) | None => {}
        }
    }
    false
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
        f.write_str("Cases")
    }
}

/// The values of the size `size`, for which evaluation takes at most the steps `left`.
fn values_of<'m>(within: &'m Interpreted, size: usize, left: &Rc<Cell<u64>>) -> Values<'m> {
    let model = within.model();
    let type_reads = Rc::new(RefCell::new(Reads::default()));
    let typed = Case {
        reads: Rc::clone(&type_reads),
        left: Rc::clone(left),
        values: None,
        fixed: None,
        calls: Rc::default(),
    };
    let typed = (Eval::at_case(within, Place::doer(), typed), type_reads);
    let at = model.every::<kind::Fn>().find_map(|one| one.at());
    Values::of(model, typed, at, size, Rc::clone(left))
}

/// How many steps evaluation takes for the samples of one type.
const SAMPLED: u64 = 200_000;

/// How many samples of a type are made, less one.
const SAMPLES: usize = 3;

/// A few values of `ty` that meet all it asks of one, as many as evaluation finds.
pub(super) fn samples(within: &Interpreted, ty: TyId) -> Vec<EvalValue> {
    let left = Rc::new(Cell::new(SAMPLED));
    let found = values_of(within, SAMPLES, &left).first_of(ty, false);
    found.unwrap_or_default()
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
        let reads = Rc::new(RefCell::new(Reads::default()));
        let mut values = values_of(within, size, left);
        values.seeks = match asked {
            Asked::Table(..) | Asked::TableBesides(..) | Asked::Calls { .. } => Seeks::Table,
            Asked::Run(OfRuns::Takes(..), _) => Seeks::Holding,
            Asked::Meets(..) | Asked::Inputs(..) | Asked::Rule(..) | Asked::Run(..) => Seeks::Break,
        };
        let values = Rc::new(RefCell::new(values));
        let case = Case {
            reads,
            left: Rc::clone(left),
            values: Some(Rc::clone(&values)),
            fixed: None,
            calls: Rc::default(),
        };
        let mut cases = Cases {
            within,
            asked,
            why: RefCell::new(None),
            case,
            values,
            runs: OnceCell::new(),
            along: OnceCell::new(),
            read: RefCell::default(),
        };
        let trusted = match asked {
            Asked::Inputs(_, trusted) | Asked::Rule(_, trusted) => trusted,
            _ => Trusted::All,
        };
        cases.case.fixed = FixedEval::of(within, asked, cases.asker(), trusted);
        cases
    }

    /// Whether `asked` has a finite input space of at most `short` values once
    /// condition-fixed inputs and fields are applied, with no open unbodied calls.
    #[must_use]
    pub fn is_whole_and_short(within: &'m Interpreted, asked: Asked<'_, 'm>, short: usize) -> bool {
        fixed::is_whole_and_short(within, asked, short)
    }

    /// What evaluation says of the question at the next case, none after the
    /// last of this size. What the last case was found to read that no case
    /// varied yet starts them again.
    pub fn next_said(&mut self) -> Option<Said> {
        /// What a case costs whatever it reads.
        const EACH: u64 = 16;
        if self.spent() || !self.next_case() {
            return None;
        }
        self.case.step(EACH);
        let why = self.why.borrow().clone();
        let said = self.said();
        if (said, self.values.borrow().now.stand) != (Said::Unread, Stand::Would) {
            return Some(said);
        }
        // It holds up to this size where small values stand for each. One that
        // breaks so may hold by a larger one.
        self.case.calls.borrow_mut().clear();
        let seen = std::mem::take(&mut self.case.reads.borrow_mut().seen);
        {
            let mut values = self.values.borrow_mut();
            // A run takes its step again.
            if matches!(self.asked, Asked::Run(..)) {
                values.again();
            }
            (values.now.stand, values.now.fills) = (Stand::May, false);
        }
        let again = self.said();
        self.case.saw(seen);
        let mut values = self.values.borrow_mut();
        if let Stand::Do(var) = values.now.stand {
            values.cuts(Cut::Stand(var));
        }
        if again != Said::Held {
            return Some(said);
        }
        *self.why.borrow_mut() = why;
        Some(again)
    }

    /// Who asks the question of this case.
    pub(super) fn asker(&self) -> Asker {
        let model = self.within.model();
        match self.asked {
            Asked::Meets(owed, _) => Asker::of(model, owed.owner().sym()),
            Asked::Inputs(trial, _) => trial.asker(model),
            Asked::Rule(rule, _) => Asker::of(model, rule.then().body().owner()),
            Asked::Table(..) | Asked::TableBesides(..) => Asker::Everything,
            Asked::Calls { asker, .. } => asker,
            Asked::Run(of_runs, _) => of_runs.asker(model),
        }
    }

    /// What evaluation says of the question at the case.
    fn said(&self) -> Said {
        let mut w = Evaluator::new(DesignStated);
        let asker = self.asker();
        let trusted = match self.asked {
            Asked::Inputs(_, trusted) | Asked::Rule(_, trusted) => trusted,
            Asked::Meets(..)
            | Asked::Table(..)
            | Asked::TableBesides(..)
            | Asked::Calls { .. }
            | Asked::Run(..) => Trusted::All,
        };
        let s: Interpreting<'m, Evaluator<'m, DesignStated>> = match self.asked {
            Asked::Meets(_, given) => Interpreting::where_given(self.within, given, asker, trusted),
            _ => Interpreting::over(self.within, asker, trusted),
        };
        let mut s = s.at_case(Some(self.case.clone()));
        let holds = match self.asked {
            Asked::Meets(owed, given) => {
                let holds = s.meets(owed, (given, None), &mut w);
                s.give_deferred(&mut w);
                holds
            }
            Asked::Inputs(trial, _) => s.inputs(trial, None, &mut w),
            // Each variable the rule leads with is an input of it.
            Asked::Rule(rule, _) => match skolem_plan(rule) {
                Some(plan) => s.rule_truth_skolem(&plan, &mut w),
                None => s.rule_truth(rule, &mut w),
            },
            Asked::Table(rule, _) | Asked::TableBesides(rule, _) => {
                let laws = self.within.laws();
                let symbols = self.within.model().signed().names().symbols();
                let but = matches!(self.asked, Asked::TableBesides(..)).then_some(rule);
                let linked = laws.linked(laws.stated_of(rule), Beside::rule(but, asker), symbols);
                return linked.map_or(Said::Unread, |linked| self.filled(&linked, false));
            }
            Asked::Calls {
                gave,
                but,
                unsaid,
                told,
                asker,
            } => {
                let mut values = self.values.borrow_mut();
                for one in gave {
                    values.give(Input::Call(one.of, one.args.as_slice().into()), &one.value);
                }
                drop(values);
                let of: Vec<Sym> = gave.iter().map(|one| one.of.of.symbol()).collect();
                let is_apart = |by| told.is_apart(by);
                let symbols = self.within.model().signed().names().symbols();
                let beside = Beside {
                    but,
                    unsaid,
                    is_apart: &is_apart,
                    asker,
                };
                let linked = self.within.laws().linked(&of, beside, symbols);
                return linked.map_or(Said::Unread, |linked| self.filled(&linked, false));
            }
            Asked::Run(of_runs, far) => return self.run_to(of_runs, far),
        };
        let was_read = !matches!(w.given_holds(), GivenHolds::Unread(_));
        s.give_laws(&mut w);
        self.concluded(holds, (was_read, w.given_holds()), trusted)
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
        if self.refused() {
            return Said::Refused;
        }
        let why = match (given, holds) {
            (GivenHolds::Refused, _) => return Said::Refused,
            (_, Ok(true)) => return Said::Held,
            (given, Ok(false)) if was_read && self.case.leaves_calls_open() => {
                match self.completed(trusted) {
                    Said::Held => return Said::Broke,
                    Said::Refused | Said::Broke => return Said::Refused,
                    Said::Unread => match given {
                        GivenHolds::Unread(why) => why.clone(),
                        GivenHolds::Holds | GivenHolds::Refused => None,
                    },
                }
            }
            (GivenHolds::Holds, Ok(false)) => return Said::Broke,
            (GivenHolds::Unread(why), Ok(false)) => why.clone(),
            (_, Err(why)) => why,
        };
        self.no_answer(why)
    }

    /// That the case has no answer, for `why` where that is known.
    fn no_answer(&self, why: Option<NoValue>) -> Said {
        if let Some(why) = why {
            self.why.borrow_mut().get_or_insert(why);
        }
        Said::Unread
    }

    /// Whether the calls the case gave results, and each other call of what no
    /// body gives, have results that meet all that is stated of them, so what
    /// breaks there breaks for some functions the design allows: unread where
    /// they are of more values than few.
    fn completed(&self, trusted: Trusted) -> Said {
        let but = match trusted {
            Trusted::Besides(rule) => Some(rule),
            Trusted::Std
            | Trusted::Interfaces
            | Trusted::Shown
            | Trusted::All
            | Trusted::Promises => None,
        };
        let of: Vec<Sym> = (self.case.calls_given().into_iter())
            .map(|(of, _)| of.of.symbol())
            .collect();
        let symbols = self.within.model().signed().names().symbols();
        let Some(linked) = self
            .within
            .laws()
            .linked(&of, Beside::rule(but, self.asker()), symbols)
        else {
            return Said::Unread;
        };
        self.values.borrow_mut().now.fills = true;
        self.filled(&linked, true)
    }

    /// Whether all that `linked` states holds of what the case gives the calls
    /// it reads, at each of the first values of its variables, or at each they
    /// have where `every`, and else of each further call read there. The first it
    /// does not hold at ends the case, so the next gives the last call read there
    /// another result.
    fn filled(&self, linked: &[Linked<'_>], every: bool) -> Said {
        /// The most ways to give the variables of one of them values.
        const MOST: usize = 256;
        let mut w = Evaluator::new(DesignStated);
        let mut s: Interpreting<'m, Evaluator<'m, DesignStated>> =
            Interpreting::over(self.within, self.asker(), Trusted::All)
                .at_case(Some(self.case.clone()));
        // The first values are few, so what the calls already given are at is
        // among them.
        let calls = if every {
            Vec::new()
        } else {
            self.case.calls_given()
        };
        let at_calls: Vec<(TyId, EvalValue)> = (calls.into_iter())
            .filter_map(|(of, args)| {
                let by = of.of.callable()?;
                Some((s.types_of(Linked::Promise(of.map(|_| by)))?, args))
            })
            .flat_map(|(types, args)| types.into_iter().zip(args))
            .collect();
        let of_each = |one: &Linked<'_>| -> Option<Vec<Vec<EvalValue>>> {
            let types = s.types_of(*one)?;
            let each = types.into_iter().map(|ty| {
                let mut each = self.case.first_of(ty, every)?;
                self.values.borrow_mut().add_of(ty, &at_calls, &mut each);
                Some(each)
            });
            let each = each.collect::<Option<Vec<_>>>()?;
            let many = each
                .iter()
                .map(Vec::len)
                .try_fold(1usize, usize::checked_mul);
            many.is_some_and(|many| many <= MOST).then_some(each)
        };
        let Some(at) = linked.iter().map(of_each).collect::<Option<Vec<_>>>() else {
            return Said::Unread;
        };
        let mut said_at = |one: Linked<'_>, values: &[EvalValue]| {
            let holds = s.said_at(one, values, &mut w);
            let holds = s.said_truth(holds, &mut w);
            if self.refused() || matches!(w.given_holds(), GivenHolds::Refused) {
                return Said::Refused;
            }
            match (holds, w.given_holds()) {
                (Ok(true), GivenHolds::Holds) => Said::Held,
                (Ok(false), _) => Said::Refused,
                _ => Said::Unread,
            }
        };
        let mut asked = BTreeSet::new();
        // What holds where any of these calls is read is not ruled out by what does not read
        // them. Where that is not told, it holds only if it does at every value.
        if matches!(self.asked, Asked::Calls { .. }) {
            let said = self.followed(linked, &mut asked, &mut said_at);
            if said != Said::Unread || !self.complete() {
                return said;
            }
        }
        for ((of, one), each) in linked.iter().enumerate().zip(at) {
            for nth in 0..each.iter().map(Vec::len).product() {
                let mut left = nth;
                let values = each.iter().map(|of| {
                    let value = of[left % of.len()].clone();
                    left /= of.len();
                    value
                });
                let values: Vec<EvalValue> = values.collect();
                let said = said_at(*one, &values);
                if said != Said::Held {
                    return said;
                }
                asked.insert((of, values));
            }
        }
        if every {
            return Said::Held;
        }
        if matches!(self.asked, Asked::Calls { .. }) {
            // What each call is to meet alone is left.
            return self.followed(&[], &mut asked, &mut said_at);
        }
        match self.followed(linked, &mut asked, &mut said_at) {
            // It holds at the values it is asked at, and is not told past them.
            Said::Unread => Said::Held,
            said => said,
        }
    }

    /// Whether all that is stated of each call given holds, and of each further one that is
    /// read there, but for what `linked` states at the values `asked`, which takes on those
    /// asked here: unread where they go on further than is followed. `said_at` asks one
    /// statement at some values.
    fn followed(
        &self,
        linked: &[Linked<'_>],
        asked: &mut BTreeSet<(usize, Vec<EvalValue>)>,
        said_at: &mut dyn FnMut(Linked<'_>, &[EvalValue]) -> Said,
    ) -> Said {
        /// The most ways that some calls give one statement values.
        const MOST: usize = 256;
        /// The most calls that are followed from one to the next.
        const FOLLOWED: usize = 32;
        /// The most parts of what a call that is followed takes.
        const PARTS: usize = 256;
        let first = self.case.calls_given().len();
        let mut told = 0;
        loop {
            let calls = self.case.calls_given();
            let further = calls.get(told..).unwrap_or_default();
            if further.is_empty() {
                return Said::Held;
            }
            let is_large = |(_, args): &(AtTypes<ReadBy>, Box<[EvalValue]>)| {
                args.iter().any(|arg| !arg.has_at_most(PARTS))
            };
            if self.spent() || calls.len() > first + FOLLOWED || further.iter().any(is_large) {
                return Said::Unread;
            }
            told = calls.len();
            for (of, one) in linked.iter().enumerate() {
                let apart = |of| match self.asked {
                    Asked::Calls { told: told_of, .. }
                    | Asked::Table(_, told_of)
                    | Asked::TableBesides(_, told_of) => told_of.of(of),
                    Asked::Meets(..) | Asked::Inputs(..) | Asked::Rule(..) | Asked::Run(..) => None,
                };
                let Some(each) = self.within.laws().values_read(*one, &calls, &apart, MOST) else {
                    return Said::Unread;
                };
                for values in each {
                    if !asked.insert((of, values.clone())) {
                        continue;
                    }
                    let said = said_at(*one, &values);
                    if said != Said::Held {
                        return said;
                    }
                }
            }
            // One that promises something of its own call alone is not among `linked`.
            for (of, args) in further {
                let Some(by) = of.of.callable() else {
                    if self.within.model().promised(of.of).next().is_some() {
                        return Said::Unread;
                    }
                    continue;
                };
                let is_linked =
                    |one: &Linked<'_>| matches!(one, Linked::Promise(of) if of.of == by);
                let is_unsaid = matches!(self.asked, Asked::Calls { unsaid, .. }
                    if unsaid.contains(&Sym::from(by)));
                if is_unsaid || linked.iter().any(is_linked) {
                    continue;
                }
                let said = said_at(Linked::Promise(of.map(|_| by)), args);
                if said != Said::Held {
                    return said;
                }
            }
        }
    }

    /// Moves to the next case: false after the last of this size.
    fn next_case(&mut self) -> bool {
        let reads = std::mem::take(&mut *self.case.reads.borrow_mut());
        self.case.calls.borrow_mut().clear();
        self.values.borrow_mut().next(reads)
    }

    /// Whether the case asked last gave an input a value its type refuses.
    fn refused(&self) -> bool {
        self.values.borrow().now.refused
    }

    /// Whether these are every value of what the question reads: for a table,
    /// every value of the variables of what is stated.
    #[must_use]
    pub fn complete(&self) -> bool {
        let values = self.values.borrow();
        match self.asked {
            Asked::Table(..) | Asked::TableBesides(..) | Asked::Calls { .. } => {
                !values.leaves_some && values.stood().is_none()
            }
            Asked::Meets(..) | Asked::Inputs(..) | Asked::Rule(..) | Asked::Run(..) => {
                values.cut.is_empty()
            }
        }
    }

    /// Whether each call no body gives was given each result its type has.
    #[must_use]
    pub fn gives_each_result(&self) -> bool {
        !self.values.borrow().lists_some
    }

    /// The variable of a `∀` or a `∃` over every value of a type for which the
    /// small values of the type stand, none where they stand for none.
    #[must_use]
    pub fn stands_for(&self) -> Option<CitedText<Cited>> {
        let var = self.values.borrow().stood()?;
        let symbols = self.within.model().signed().names().symbols();
        Some(CitedText::new().cite(symbols.path(var)))
    }

    /// Whether a larger size has cases this one has not.
    #[must_use]
    pub fn grows(&self) -> bool {
        self.values.borrow().cut.iter().any(|cut| cut.grows())
    }

    /// Whether these are runs up to a step, some of which start.
    #[must_use]
    pub fn runs_start(&self) -> bool {
        self.is_to_step() && self.values.borrow().has_reached()
    }

    /// The rules of states that leave these, runs up to a step, no state to
    /// start in.
    #[must_use]
    pub fn never_start(&self) -> Vec<Declared<'m, kind::Rule>> {
        let values = self.values.borrow();
        if !self.is_to_step() || values.has_reached() {
            return Vec::new();
        }
        let rules = values.needed().1.into_iter();
        rules.map(|rule| self.within.model().handle(rule)).collect()
    }

    /// Whether what is asked breaks where what a step sends comes again or out
    /// of turn, so these are the runs where it does not.
    #[must_use]
    pub fn comes_in_turn(&self) -> bool {
        self.values.borrow().is_ordered()
    }

    /// Whether what is asked says that something holds in the end.
    #[must_use]
    pub fn waits(&self) -> bool {
        (self.along.get().and_then(Option::as_ref)).is_some_and(Along::waits)
    }

    /// Whether these are runs up to a step.
    const fn is_to_step(&self) -> bool {
        matches!(
            self.asked,
            Asked::Run(OfRuns::Step(_) | OfRuns::Member(_) | OfRuns::Takes(..), _)
        )
    }

    /// Whether runs that take more steps are all a larger size adds.
    #[must_use]
    pub fn goes_on(&self) -> bool {
        let values = self.values.borrow();
        let mut grows = values.cut.iter().filter(|cut| cut.grows());
        grows.next() == Some(&Cut::Steps) && grows.next().is_none()
    }

    /// The size at which these are every value of what the question reads,
    /// where the types of the ints it reads say all that is left.
    #[must_use]
    pub fn every_at(&self) -> Option<usize> {
        let values = self.values.borrow();
        let each = values.cut.iter().map(|cut| match cut {
            Cut::Ends(size) => Some(*size),
            Cut::Members
            | Cut::Inside
            | Cut::Depth
            | Cut::Compared
            | Cut::Called
            | Cut::Stand(_)
            | Cut::Steps
            | Cut::Alone => None,
        });
        each.collect::<Option<Vec<_>>>()?.into_iter().max()
    }

    /// Whether evaluation took each step it may.
    #[must_use]
    pub fn spent(&self) -> bool {
        self.case.spent()
    }

    /// The first type of which too few values were found, as a message names it.
    #[must_use]
    pub fn unmade(&self) -> Option<CitedText<Cited>> {
        let signed = self.within.model().signed();
        let ty = self.values.borrow().unmade?;
        Some(signed.types().said(ty, signed.names().symbols()))
    }

    /// Why the first case with no answer had none.
    #[must_use]
    pub fn unread(&self) -> Option<CitedText<Cited>> {
        let why = self.why.borrow();
        Some(why.as_ref()?.said(self.within.model().signed()))
    }

    /// Each input the case asked last read, as a message names it, with its
    /// value, in the order read.
    #[must_use]
    pub fn named(&self) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        self.named_where(|_| true)
    }

    /// Each call the case asked last gave a value, as a message names it, with it.
    #[must_use]
    pub fn named_calls(&self) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        self.named_where(|input| matches!(input, Input::Call(..)))
    }

    fn named_where(&self, which: fn(&Input) -> bool) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        let model = self.within.model();
        (self.values.borrow().now.inputs.iter())
            .filter(|read| which(&read.input))
            .filter_map(|read| {
                let mut value = ModelValue::new(model, read.value.clone()?);
                if let Some(ty) = read.ty {
                    value = value.of_type(ty);
                }
                Some((read.input.shown(model.signed()), value))
            })
            .collect()
    }

    /// What the refinement `owed` asks says of its value at the case asked last.
    #[must_use]
    pub fn met(&self, owed: ObligationRef<'m>) -> Met<'m> {
        let instance = match self.asked {
            Asked::Meets(_, given) => given.instance(),
            _ => Place::doer(),
        };
        Eval::at_case(self.within, instance, self.case.clone()).meets(owed)
    }

    /// The inputs of the case asked last and what the function of `trial`
    /// gives for them; none where it does not compute.
    #[must_use]
    pub fn gives(&self, trial: &Trial<'m>) -> Option<BreakingInputs<'m>> {
        let model = self.within.model();
        let mut session =
            (Interpreting::evaluating(self.within).of_a_goal()).at_case(Some(self.case.clone()));
        let (_, result) = session.trial_outcome(trial, None, &mut Evaluator::new(DesignStated));
        let result = Session::whole_of(result).ok()?;
        let symbols = model.signed().names().symbols();
        let values = self.values.borrow();
        let given = trial.params().filter_map(|(param, ty)| {
            let input = Input::Atom(input_atom(param));
            let read = values.now.inputs.iter().find(|read| read.input == input)?;
            let value = ModelPartial::new(model, Partial::Whole(read.value.clone()?));
            Some((Cited::from(symbols.path(param)), value.of_type(ty)))
        });
        Some(BreakingInputs {
            given: given.collect(),
            result: ModelValue::new(model, result).of_type(trial.gives_ty()),
        })
    }
}
