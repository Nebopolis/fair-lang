//! The evaluator domain: the interpretation over values the design
//! states. The interpreter folds every form whose operands it knows, so an operation
//! the domain is asked has an operand with no value, and the domain gives
//! that operand's reason. Where it has none to say, it gives none, and the interpreter
//! words the reason at the term's type. Its three-valued joins are the one
//! join of `truths`. What the design leaves to a run, it asks its
//! vocabulary.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use fair_lang_base::Rational;

use crate::interp::handles::{
    ArmAt, CallAt, Calling, DataShape, DeclaredData, Entity, Enumerated, Given, OpaqueSort, PartAt,
    ReadOpen, Token, Unmeant,
};
use crate::interp::theory::{
    CallBody, CoreNatives, LawBody, MemberKeys, MemberValue, Readout, Sorts, Theory, TupleHolds,
    ValueHolds, World,
};
use fair_sema::model::Modelled;
use fair_value::{CheckerFault, EvalValue, Evaluated, NoValue};

/// What an evaluation reads that the design leaves to a run: the value a
/// run gives an entity, and the calls the design reads by their contract
/// alone or a step makes.
pub(crate) trait Vocabulary<'m> {
    /// The value the run gives `of`.
    fn fresh(&mut self, of: &Entity<'m>) -> Evaluated;
    /// The value of the call `at`, read by its contract alone, at `args`.
    fn stated(&mut self, at: CallAt<'m>, args: &[EvalValue]) -> Evaluated;
    /// Whether the step makes the call `at` at `args`, or at any where
    /// none are given.
    fn made(&mut self, at: CallAt<'m>, args: &[EvalValue]) -> Result<bool, NoValue>;
    /// What the step's call `at` at `args` gave.
    fn gave(&mut self, at: CallAt<'m>, args: &[EvalValue]) -> Evaluated;
}

/// The vocabulary of a check that reads no run: what the design leaves to
/// a run has no value.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DesignStated;

impl<'m> Vocabulary<'m> for DesignStated {
    fn fresh(&mut self, of: &Entity<'m>) -> Evaluated {
        todo!()
    }

    fn stated(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        todo!()
    }

    fn made(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Result<bool, NoValue> {
        todo!()
    }

    fn gave(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        todo!()
    }
}

/// Whether what an evaluation was given holds.
#[derive(Debug)]
pub(crate) enum GivenHolds {
    /// All of it does.
    Holds,
    /// Something given has no truth, for the first such reason, and nothing
    /// given is false.
    Unread(Option<NoValue>),
    /// Something given is false.
    Refused,
}

/// That a fact given has no truth, with the reason where there is one.
#[derive(Debug)]
pub(crate) struct UnreadFact(pub(crate) Option<NoValue>);

/// The evaluator domain over the vocabulary `V`.
pub(crate) struct Evaluator<'m, V> {
    vocabulary: V,
    /// The place in the goal's list of the first fact given that the
    /// evaluation computes false.
    vacuous: Option<u32>,
    /// Why a fact given that has no truth has none.
    unread_fact: Option<UnreadFact>,
    given: GivenHolds,
    of_model: PhantomData<&'m Modelled>,
}

impl<V> Evaluator<'_, V> {
    /// Whether all it was given holds.
    pub(crate) const fn given_holds(&self) -> &GivenHolds {
        todo!()
    }
}

impl<'m, V: Vocabulary<'m>> Evaluator<'m, V> {
    /// The evaluator over `vocabulary`.
    pub(crate) const fn new(vocabulary: V) -> Evaluator<'m, V> {
        todo!()
    }

    /// The place of the first fact given that the evaluation computes
    /// false, taken: the goal it was given for holds vacuously.
    pub(crate) const fn vacuous(&mut self) -> Option<u32> {
        todo!()
    }

    /// Why a fact given that has no truth has none, taken: a goal it was
    /// given for may never be reached.
    pub(crate) const fn unread_fact(&mut self) -> Option<UnreadFact> {
        todo!()
    }

    /// The vocabulary it reads, which a reader asks what it read.
    pub(crate) const fn vocabulary(&mut self) -> &mut V {
        todo!()
    }
}

/// Why an operation the evaluator was asked has no value: the reason of its
/// first operand that has none, or a checker fault where every operand has
/// a value (the interpreter folds an operation whose operands are all known).
fn first_reason<'a, T: 'a>(
    operands: impl IntoIterator<Item = &'a Result<T, Option<NoValue>>>,
) -> Option<NoValue> {
    todo!()
}

/// The values of `args` where every one has one, else the first reason.
fn known(args: &[Reckoned]) -> Result<Vec<EvalValue>, Option<NoValue>> {
    todo!()
}

/// Why a binder over `over` has no value.
fn ranged(over: Result<Vec<EvalValue>, Option<NoValue>>) -> Option<NoValue> {
    todo!()
}

/// Every sort is `()`: a value's type is the model's.
impl<'m, V: Vocabulary<'m>> Sorts<'m> for Evaluator<'m, V> {
    type Sort = ();
    type Family = ();
    type Unlaid = ();

    fn truth_sort(&mut self) {
        todo!()
    }

    fn int_sort(&mut self) {
        todo!()
    }

    fn ratio_sort(&mut self) {
        todo!()
    }

    fn text_sort(&mut self) {
        todo!()
    }

    fn list_sort(&mut self, (): &()) {
        todo!()
    }

    fn set_sort(&mut self, (): &()) {
        todo!()
    }

    fn map_sort(&mut self, (): &(), (): &()) {
        todo!()
    }

    fn finite_sort(&mut self, _: Enumerated<'m>) {
        todo!()
    }

    fn family(&mut self, _: DeclaredData<'m>, _: &[()]) {
        todo!()
    }

    fn define(&mut self, (): &(), _: DataShape<'m, ()>) -> Result<(), ()> {
        todo!()
    }

    fn data_sort(&mut self, (): &(), _: &[()]) -> ((), ()) {
        todo!()
    }

    fn lay_out(&mut self, (): (), _: DataShape<'m, ()>) {
        todo!()
    }

    fn opaque_sort(&mut self, _: OpaqueSort<'m>) {
        todo!()
    }

    fn failed_sort(&mut self, _: Unmeant<'m>) {
        todo!()
    }
}

/// A value of the evaluator, or why it has none: no reason where the
/// evaluator has none to say, which the interpreter words at the term's type.
pub(crate) type Reckoned = Result<EvalValue, Option<NoValue>>;

/// A truth of the evaluator, or why it has none, as [`Reckoned`].
pub(crate) type ReckonedTruth = Result<bool, Option<NoValue>>;

/// What the interpreter reads of an evaluator's answer.
fn answered<K: Clone>(answer: &Result<K, Option<NoValue>>) -> Readout<K> {
    todo!()
}

impl<'m, V: Vocabulary<'m>> Theory<'m> for Evaluator<'m, V> {
    type Value = Reckoned;
    type Truth = ReckonedTruth;

    fn answered(&self, value: &Reckoned) -> Readout<EvalValue> {
        todo!()
    }

    fn answered_truth(&self, truth: &ReckonedTruth) -> Readout<bool> {
        todo!()
    }

    fn truth_of(&mut self, holds: bool) -> ReckonedTruth {
        todo!()
    }

    fn number(&mut self, n: Rational, (): &()) -> Reckoned {
        todo!()
    }

    fn text(&mut self, text: &str, (): &()) -> Reckoned {
        todo!()
    }

    fn finite(&mut self, (): &(), arm: ArmAt<'m>) -> Reckoned {
        todo!()
    }

    fn opaque(&mut self, (): &(), token: Token<'m>) -> Reckoned {
        todo!()
    }

    fn as_value(&mut self, t: ReckonedTruth) -> Reckoned {
        todo!()
    }

    fn as_truth(&mut self, v: Reckoned) -> ReckonedTruth {
        todo!()
    }

    fn not(&mut self, a: ReckonedTruth) -> ReckonedTruth {
        todo!()
    }

    fn and(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        todo!()
    }

    fn or(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        todo!()
    }

    fn implies(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        todo!()
    }

    fn iff(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        todo!()
    }

    fn equal(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        todo!()
    }

    fn less(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        todo!()
    }

    fn at_most(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        todo!()
    }

    fn add(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn sub(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn mul(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn div(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn neg(&mut self, a: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn union(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn inter(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn without(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn concat(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn subset(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        todo!()
    }

    fn member(&mut self, v: Reckoned, of: Reckoned, (): &()) -> ReckonedTruth {
        todo!()
    }

    fn list(&mut self, (): &(), items: Vec<Reckoned>) -> Reckoned {
        todo!()
    }

    fn set(&mut self, (): &(), items: Vec<Reckoned>) -> Reckoned {
        todo!()
    }

    fn empty_map(&mut self, (): &()) -> Reckoned {
        todo!()
    }

    fn map(&mut self, (): &(), pairs: Vec<(Reckoned, Reckoned)>) -> Reckoned {
        todo!()
    }

    fn range(&mut self, low: Reckoned, high: Reckoned, (): &()) -> Reckoned {
        todo!()
    }

    fn make(&mut self, (): &(), arm: ArmAt<'m>, parts: Vec<Reckoned>) -> Reckoned {
        todo!()
    }

    fn part(&mut self, v: Reckoned, _: PartAt<'m>, (): &(), (): &()) -> Reckoned {
        todo!()
    }

    fn is_arm(&mut self, v: Reckoned, _: ArmAt<'m>, (): &()) -> ReckonedTruth {
        todo!()
    }

    fn inject(&mut self, v: Reckoned, (): &(), (): &()) -> Reckoned {
        todo!()
    }

    fn whole_part(&mut self, v: Reckoned, (): &(), (): &()) -> Reckoned {
        todo!()
    }

    fn choose(&mut self, (): &(), cases: Vec<(ReckonedTruth, Reckoned)>, _: bool) -> Reckoned {
        todo!()
    }

    fn failed(&mut self, why: Unmeant<'m>, (): &()) -> Reckoned {
        todo!()
    }
}

/// The evaluator's natives, one for each row of the table: each gives its
/// first argument's reason.
macro_rules! evaluator_natives {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
        impl<'m, V: Vocabulary<'m>> CoreNatives<'m> for Evaluator<'m, V> {
            $( fn $method(
                &mut self,
                $first: Reckoned,
                $($rest: Reckoned,)*
                (): &(),
            ) -> Option<Reckoned> {
                Some(Err(first_reason([&$first, $(&$rest),*])))
            } )*
        }
    };
}

fair_terms::with_computations!(evaluator_natives);

impl<'m, V: Vocabulary<'m>> World<'m> for Evaluator<'m, V> {
    type Ranges = Result<Vec<EvalValue>, Option<NoValue>>;
    type Callee = ();
    type Func = ();

    fn fresh(&mut self, (): &(), of: Entity<'m>) -> Reckoned {
        todo!()
    }

    /// A case's value reads alike whatever selects it.
    fn under<T>(&mut self, _: ReckonedTruth, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    /// A place's value reads alike wherever it is read.
    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    fn assume(&mut self, holds: ReckonedTruth, from: Given<'m>) {
        todo!()
    }

    fn read_open(&mut self, _: ReadOpen<'m>, _: Option<ReckonedTruth>) {
        todo!()
    }

    fn read_unstated(&mut self, _: ReadOpen<'m>) {
        todo!()
    }

    fn callee(&mut self, _: Calling<'m>) {
        todo!()
    }

    fn computed_callee(&mut self, _: Calling<'m>) {
        todo!()
    }

    fn function(&mut self, (): &(), _: &[()], (): &()) {
        todo!()
    }

    fn apply(&mut self, (): &(), at: CallAt<'m>, args: &[Reckoned]) -> Reckoned {
        todo!()
    }

    fn call(
        &mut self,
        (): &(),
        _: CallAt<'m>,
        args: Vec<Reckoned>,
        (): &(),
        _: CallBody<'_, Self, Reckoned>,
        _: ValueHolds<'_, Self, ReckonedTruth, Reckoned>,
    ) -> Reckoned {
        todo!()
    }

    fn made(&mut self, call: CallAt<'m>, args: Vec<(Reckoned, ())>) -> ReckonedTruth {
        todo!()
    }

    fn gave(&mut self, call: CallAt<'m>, args: Vec<(Reckoned, ())>, (): &()) -> Reckoned {
        todo!()
    }

    fn over_items(&mut self, items: Vec<Reckoned>, (): &()) -> Self::Ranges {
        todo!()
    }

    fn over_collection(&mut self, of: Reckoned, (): &()) -> Self::Ranges {
        todo!()
    }

    fn over_sort(
        &mut self,
        (): &(),
        unlisted: Unmeant<'m>,
        _: ValueHolds<'_, Self, ReckonedTruth, Reckoned>,
    ) -> Self::Ranges {
        todo!()
    }

    fn over_range(
        &mut self,
        (low, high): (Reckoned, Reckoned),
        _: Option<usize>,
        (): &(),
    ) -> Self::Ranges {
        todo!()
    }

    fn every(
        &mut self,
        over: Self::Ranges,
        _: usize,
        _: TupleHolds<'_, Self, ReckonedTruth, Reckoned>,
    ) -> ReckonedTruth {
        todo!()
    }

    fn some(
        &mut self,
        over: Self::Ranges,
        _: usize,
        _: TupleHolds<'_, Self, ReckonedTruth, Reckoned>,
    ) -> ReckonedTruth {
        todo!()
    }

    fn count(
        &mut self,
        over: Self::Ranges,
        _: usize,
        _: TupleHolds<'_, Self, ReckonedTruth, Reckoned>,
        (): &(),
    ) -> Reckoned {
        todo!()
    }

    fn sum(
        &mut self,
        over: Self::Ranges,
        _: MemberValue<'_, Self, ReckonedTruth, Reckoned>,
        (): &(),
    ) -> Reckoned {
        todo!()
    }

    fn image(
        &mut self,
        over: Self::Ranges,
        _: MemberValue<'_, Self, ReckonedTruth, Reckoned>,
        (): &(),
    ) -> Reckoned {
        todo!()
    }

    fn extreme(
        &mut self,
        over: Self::Ranges,
        _: MemberValue<'_, Self, ReckonedTruth, Reckoned>,
        _: bool,
        (): &(),
    ) -> Reckoned {
        todo!()
    }

    fn first_by(
        &mut self,
        over: Self::Ranges,
        _: MemberKeys<'_, Self, ReckonedTruth, Reckoned>,
        _: bool,
        (): &(),
    ) -> Reckoned {
        todo!()
    }

    fn law(
        &mut self,
        _: &[()],
        _: &[()],
        _: LawBody<'_, Self, ReckonedTruth, Reckoned>,
        _: bool,
        _: Given<'m>,
    ) -> bool {
        todo!()
    }
}
