//! The small values a question is asked at, each in turn. A case gives each
//! input of a question a value, made where evaluation first reads it, and
//! the next case takes the next choice of the last value that has one, so
//! each case differs in something the question reads.
//!
//! A value the question only compares is one it met or a new one, and no
//! more: which one says nothing. What the question reads inside, a field of
//! a record, the letters of a text or the size of a number, is found as it
//! is evaluated, and the cases then start again with that varied too.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use fair_base::{Cited, CitedText};
use fair_names::symbols::{FieldId, Sym};
use fair_sema::model::declared::{ObligationRef, kind};
use fair_sema::model::value::{ModelPartial, ModelValue};
use fair_sema::term::Contract;
use fair_terms::{Op, ReadBy};
use fair_types::SignedFiles;
use fair_types::kind::TyId;
use fair_value::{EvalValue, NoValue, Partial, ValueOf};

use super::atom::Atom;
use super::forms::skolem_plan;
use super::interpreted::{Computed, Interpreted, Once};
use super::readback::BreakingInputs;
use super::session::{Interpreting, Trusted};
use super::trial::{Trial, input_atom};
use crate::eval::{DesignStated, Eval, Evaluator, GivenHolds, Met};

mod made;

use made::Values;

/// What evaluation of a question read of the values it met.
#[derive(Default)]
struct Reads {
    /// Each field read of a record or a variant.
    fields: BTreeSet<FieldId>,
    /// The texts and numbers read inside.
    inside: BTreeSet<EvalValue>,
    /// The texts and numbers written in what was read.
    written: BTreeSet<EvalValue>,
    /// The texts the functions that read inside a text look for in it.
    sought: BTreeSet<&'static str>,
}

/// What a call computes, and the texts and numbers it read inside.
type Called = (Computed, BTreeSet<EvalValue>);

/// One case, which every session that asks a question of it shares.
#[derive(Clone)]
pub(crate) struct Case<'m> {
    reads: Rc<RefCell<Reads>>,
    /// How many more steps evaluation may take, each a read of a value's part
    /// or a call.
    left: Rc<Cell<u64>>,
    /// The values it gives, none for a reading that records alone.
    values: Option<Rc<RefCell<Values<'m>>>>,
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
        let input = Input::Atom(atom.clone());
        self.values.as_ref()?.borrow_mut().input(input, ty)
    }

    /// The value of the call of `of`, which no body computes, at `args`, of
    /// the type `ty`, the same at each call; none where the case makes none.
    pub(super) fn called(&self, of: ReadBy, args: Vec<EvalValue>, ty: TyId) -> Option<EvalValue> {
        let mut values = self.values.as_ref()?.borrow_mut();
        let call = Input::Call(of, args.into());
        if values.now.closed && !values.now.inputs.iter().any(|(input, _)| *input == call) {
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
    pub(super) fn calls_given(&self) -> Vec<(ReadBy, Box<[EvalValue]>)> {
        let Some(values) = &self.values else {
            return Vec::new();
        };
        let values = values.borrow();
        let calls = values
            .now
            .inputs
            .iter()
            .filter_map(|(input, _)| match input {
                Input::Call(of, args) => Some((*of, args.clone())),
                Input::Atom(_) => None,
            });
        calls.collect()
    }

    /// Notes that all the design states of what the call of `of` at `args`
    /// gives was given there.
    pub(super) fn stated(&self, of: ReadBy, args: Vec<EvalValue>) {
        if let Some(values) = &self.values {
            let call = Input::Call(of, args.into());
            values.borrow_mut().now.stated.push(call);
        }
    }

    /// Whether the case gave the call of `of` at `args` its value.
    pub(super) fn gave(&self, of: ReadBy, args: Vec<EvalValue>) -> bool {
        let call = Input::Call(of, args.into());
        self.values.as_ref().is_some_and(|values| {
            let inputs = &values.borrow().now.inputs;
            inputs.iter().any(|(input, _)| *input == call)
        })
    }

    /// Whether what the design states may rule out a value the case gave a
    /// call: not all of it was given there.
    fn leaves_calls_open(&self) -> bool {
        self.values.as_ref().is_some_and(|values| {
            let now = &values.borrow().now;
            (now.inputs.iter())
                .any(|(input, _)| matches!(input, Input::Call(..)) && !now.stated.contains(input))
        })
    }

    /// How many calls it was asked the value of.
    fn given(&self) -> usize {
        (self.values.as_ref()).map_or(0, |values| values.borrow().now.given)
    }

    /// The values a binder over every value of `ty` is read at: those the
    /// case met, and a new one. None where the case makes none.
    pub(super) fn members(&self, ty: TyId) -> Option<Vec<EvalValue>> {
        Some(self.values.as_ref()?.borrow_mut().members(ty))
    }

    /// What `compute` finds of the call `once`, computed once at a case.
    pub(super) fn call(&self, once: Once, compute: impl FnOnce(&Once) -> Computed) -> Computed {
        /// The most calls held at once.
        const HELD: usize = 4096;
        if let Some((found, inside)) = self.calls.borrow().get(&once) {
            let mut reads = self.reads.borrow_mut();
            reads.inside.extend(inside.iter().cloned());
            return found.clone();
        }
        self.step(1);
        let before = std::mem::take(&mut self.reads.borrow_mut().inside);
        let given = self.given();
        let mut found = compute(&once);
        // What is stated of a call the case gives a value is given where the goal reads it.
        if self.given() > given {
            found.known = None;
        }
        let mut reads = self.reads.borrow_mut();
        let inside = std::mem::replace(&mut reads.inside, before);
        reads.inside.extend(inside.iter().cloned());
        let mut calls = self.calls.borrow_mut();
        if calls.len() >= HELD {
            calls.clear();
        }
        calls.insert(once, (found.clone(), inside));
        found
    }

    /// Takes `count` of the steps left.
    pub(super) fn step(&self, count: u64) {
        self.left.set(self.left.get().saturating_sub(count));
    }

    /// Whether no step is left.
    fn spent(&self) -> bool {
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
            Op::Under | Op::PathText | Op::Absolute | Op::Parent | Op::BaseName | Op::JoinPath => {
                Some(["/"].as_slice())
            }
            Op::Plain | Op::Extension | Op::Stem => Some(["/", "."].as_slice()),
        };
        if let Some(sought) = sought {
            self.reads.borrow_mut().sought.extend(sought);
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
        for_each_literal(value, &mut |one| {
            reads.written.insert(one);
        });
    }
}

/// Hands `each` every text and number `value` holds, as a value.
fn for_each_literal(value: &EvalValue, each: &mut dyn FnMut(EvalValue)) {
    match value {
        ValueOf::Text(_) | ValueOf::Num(_) => each(value.clone()),
        ValueOf::Record(fields) => fields
            .iter()
            .for_each(|(_, one)| for_each_literal(one, each)),
        ValueOf::Variant(fields) => fields
            .iter()
            .for_each(|(_, one)| for_each_literal(one, each)),
        ValueOf::List(items) | ValueOf::Tuple(items) => {
            items.iter().for_each(|one| for_each_literal(one, each));
        }
        ValueOf::Set(items) => items.iter().for_each(|one| for_each_literal(one, each)),
        ValueOf::Map(pairs) => pairs.iter().for_each(|(key, held)| {
            for_each_literal(key, each);
            for_each_literal(held, each);
        }),
        ValueOf::Provided(provided) => for_each_literal(&provided.value, each),
        ValueOf::Truth(_)
        | ValueOf::None
        | ValueOf::Node(_)
        | ValueOf::Member(_)
        | ValueOf::Type(_)
        | ValueOf::Check(_)
        | ValueOf::Opaque(_)
        | ValueOf::Answerer(_) => {}
    }
}

/// What a case gives a value.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Input {
    /// An input of the goal, or a choice of the design.
    Atom(Atom),
    /// A call at these arguments of what no body computes.
    Call(ReadBy, Box<[EvalValue]>),
}

impl Input {
    /// It, as a message names it: `n`, `load(1)`.
    fn shown(&self, signed: &SignedFiles) -> CitedText<Cited> {
        let symbols = signed.names().symbols();
        match self {
            Input::Atom(atom) => atom.shown(symbols),
            Input::Call(of, args) => {
                let mut said = CitedText::new()
                    .cite(symbols.path(Sym::from(*of)))
                    .text("(");
                for (at, arg) in args.iter().enumerate() {
                    said = said
                        .text(if at == 0 { "" } else { ", " })
                        .then(&arg.said(signed));
                }
                said.text(")")
            }
        }
    }
}

/// Why the cases of one size are not every value of what the question reads.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Cut {
    /// A collection may hold more members.
    Members,
    /// A text it reads inside may be longer, or a number larger.
    Inside,
    /// A value may nest deeper.
    Depth,
    /// It only compares values, which the cases take as the same or not.
    Compared,
    /// It reads what nothing computes, which gives any value the design
    /// allows.
    Called,
}

impl Cut {
    /// Whether a larger size has cases this one has not.
    const fn grows(self) -> bool {
        match self {
            Cut::Members | Cut::Inside | Cut::Depth => true,
            Cut::Compared | Cut::Called => false,
        }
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
}

impl std::fmt::Debug for Cases<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cases")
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
        let model = within.model();
        let type_reads = Rc::new(RefCell::new(Reads::default()));
        let typed = Case {
            reads: Rc::clone(&type_reads),
            left: Rc::clone(left),
            values: None,
            calls: Rc::default(),
        };
        let reads = Rc::new(RefCell::new(Reads::default()));
        let typed = (Eval::at_case(within, typed), type_reads);
        let at = model.every::<kind::Fn>().find_map(|one| one.at());
        let values = Values::of(model, typed, at, size, Rc::clone(left));
        let values = Rc::new(RefCell::new(values));
        let case = Case {
            reads,
            left: Rc::clone(left),
            values: Some(Rc::clone(&values)),
            calls: Rc::default(),
        };
        Cases {
            within,
            asked,
            why: RefCell::new(None),
            case,
            values,
        }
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
        Some(self.said())
    }

    /// What evaluation says of the question at the case.
    fn said(&self) -> Said {
        let mut w = Evaluator::new(DesignStated);
        let trusted = match self.asked {
            Asked::Inputs(_, trusted) | Asked::Rule(_, trusted) => trusted,
            Asked::Meets(_) => Trusted::All,
        };
        let mut s: Interpreting<'m, Evaluator<'m, DesignStated>> =
            Interpreting::over(self.within, trusted).at_case(Some(self.case.clone()));
        let holds = match self.asked {
            Asked::Meets(owed) => s.meets(owed, &mut w),
            Asked::Inputs(trial, _) => s.inputs(trial, &mut w),
            // Each variable the rule leads with is an input of it.
            Asked::Rule(rule, _) => match skolem_plan(rule) {
                Some(plan) => s.rule_truth_skolem(&plan, &mut w),
                None => s.rule_truth(rule, &mut w),
            },
        };
        s.give_laws(&mut w);
        if self.refused() {
            return Said::Refused;
        }
        let why = match (w.given_holds(), holds) {
            (GivenHolds::Refused, _) => return Said::Refused,
            (_, Ok(true)) => return Said::Held,
            (GivenHolds::Holds, Ok(false)) if !self.case.leaves_calls_open() => return Said::Broke,
            (GivenHolds::Holds, Ok(false)) => None,
            (GivenHolds::Unread(why), Ok(false)) => why.clone(),
            (_, Err(why)) => why,
        };
        if let Some(why) = why {
            self.why.borrow_mut().get_or_insert(why);
        }
        Said::Unread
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

    /// Whether these are every value of what the question reads.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.values.borrow().cut.is_empty()
    }

    /// Whether a larger size has cases this one has not.
    #[must_use]
    pub fn grows(&self) -> bool {
        self.values.borrow().cut.iter().any(|cut| cut.grows())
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
            .filter(|(input, _)| which(input))
            .filter_map(|(input, value)| {
                let value = ModelValue::new(model, value.clone()?);
                Some((input.shown(model.signed()), value))
            })
            .collect()
    }

    /// What the refinement `owed` asks says of its value at the case asked last.
    #[must_use]
    pub fn met(&self, owed: ObligationRef<'m>) -> Met<'m> {
        Eval::at_case(self.within, self.case.clone()).meets(owed)
    }

    /// The inputs of the case asked last and what the function of `trial`
    /// gives for them; none where it does not compute.
    #[must_use]
    pub fn gives(&self, trial: &Trial<'m>) -> Option<BreakingInputs<'m>> {
        let model = self.within.model();
        let mut session =
            (Interpreting::evaluating(self.within).of_a_goal()).at_case(Some(self.case.clone()));
        let (_, result) = session.trial_outcome(trial, &mut Evaluator::new(DesignStated));
        let result = Interpreting::<Evaluator<'m, DesignStated>>::whole_of(result).ok()?;
        let symbols = model.signed().names().symbols();
        let values = self.values.borrow();
        let given = trial.params().filter_map(|(param, _)| {
            let read = Input::Atom(input_atom(param));
            let (_, value) = values.now.inputs.iter().find(|(input, _)| *input == read)?;
            let value = ModelPartial::new(model, Partial::Whole(value.clone()?));
            Some((Cited::from(symbols.path(param)), value))
        });
        Some(BreakingInputs {
            given: given.collect(),
            result: ModelValue::new(model, result),
        })
    }
}
