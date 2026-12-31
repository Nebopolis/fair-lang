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
    ProvidedAt, ReadOpen, Token, Unmeant,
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
        Err(of.unread())
    }

    fn stated(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        Err(at.unstated())
    }

    fn made(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Result<bool, NoValue> {
        Err(at.unrun())
    }

    fn gave(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        Err(at.unrun())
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
        &self.given
    }
}

impl<'m, V: Vocabulary<'m>> Evaluator<'m, V> {
    /// The evaluator over `vocabulary`.
    pub(crate) const fn new(vocabulary: V) -> Evaluator<'m, V> {
        Evaluator {
            vocabulary,
            vacuous: None,
            unread_fact: None,
            given: GivenHolds::Holds,
            of_model: PhantomData,
        }
    }

    /// The place of the first fact given that the evaluation computes
    /// false, taken: the goal it was given for holds vacuously.
    pub(crate) const fn vacuous(&mut self) -> Option<u32> {
        self.vacuous.take()
    }

    /// Why a fact given that has no truth has none, taken: a goal it was
    /// given for may never be reached.
    pub(crate) const fn unread_fact(&mut self) -> Option<UnreadFact> {
        self.unread_fact.take()
    }

    /// The vocabulary it reads, which a reader asks what it read.
    pub(crate) const fn vocabulary(&mut self) -> &mut V {
        &mut self.vocabulary
    }
}

/// Why an operation the evaluator was asked has no value: the reason of its
/// first operand that has none, or a checker fault where every operand has
/// a value (the interpreter folds an operation whose operands are all known).
fn first_reason<'a, T: 'a>(
    operands: impl IntoIterator<Item = &'a Result<T, Option<NoValue>>>,
) -> Option<NoValue> {
    let mut failed = operands.into_iter().filter_map(|one| one.as_ref().err());
    match failed.next() {
        Some(why) => why.clone(),
        None => Some(NoValue::Fault(CheckerFault::MalformedTerm)),
    }
}

/// The values of `args` where every one has one, else the first reason.
fn known(args: &[Reckoned]) -> Result<Vec<EvalValue>, Option<NoValue>> {
    args.iter().cloned().collect()
}

/// Why a binder over `over` has no value.
fn ranged(over: Result<Vec<EvalValue>, Option<NoValue>>) -> Option<NoValue> {
    over.err().flatten()
}

/// Every sort is `()`: a value's type is the model's.
impl<'m, V: Vocabulary<'m>> Sorts<'m> for Evaluator<'m, V> {
    type Sort = ();
    type Family = ();
    type Unlaid = ();

    fn truth_sort(&mut self) {}

    fn int_sort(&mut self) {}

    fn ratio_sort(&mut self) {}

    fn text_sort(&mut self) {}

    fn list_sort(&mut self, (): &()) {}

    fn set_sort(&mut self, (): &()) {}

    fn map_sort(&mut self, (): &(), (): &()) {}

    fn finite_sort(&mut self, _: Enumerated<'m>) {}

    fn family(&mut self, _: DeclaredData<'m>, _: &[()]) {}

    fn define(&mut self, (): &(), _: DataShape<'m, ()>) -> Result<(), ()> {
        Ok(())
    }

    fn data_sort(&mut self, (): &(), _: &[()]) -> ((), ()) {
        ((), ())
    }

    fn lay_out(&mut self, (): (), _: DataShape<'m, ()>) {}

    fn opaque_sort(&mut self, _: OpaqueSort<'m>) {}

    fn failed_sort(&mut self, _: Unmeant<'m>) {}
}

/// A value of the evaluator, or why it has none: no reason where the
/// evaluator has none to say, which the interpreter words at the term's type.
pub(crate) type Reckoned = Result<EvalValue, Option<NoValue>>;

/// A truth of the evaluator, or why it has none, as [`Reckoned`].
pub(crate) type ReckonedTruth = Result<bool, Option<NoValue>>;

/// What the interpreter reads of an evaluator's answer.
fn answered<K: Clone>(answer: &Result<K, Option<NoValue>>) -> Readout<K> {
    match answer {
        Ok(known) => Readout::Known(known.clone()),
        Err(Some(why)) => Readout::Without(why.clone()),
        Err(None) => Readout::Unread,
    }
}

impl<'m, V: Vocabulary<'m>> Theory<'m> for Evaluator<'m, V> {
    type Value = Reckoned;
    type Truth = ReckonedTruth;

    fn answered(&self, value: &Reckoned) -> Readout<EvalValue> {
        answered(value)
    }

    fn answered_truth(&self, truth: &ReckonedTruth) -> Readout<bool> {
        answered(truth)
    }

    fn truth_of(&mut self, holds: bool) -> ReckonedTruth {
        Ok(holds)
    }

    fn number(&mut self, n: Rational, (): &()) -> Reckoned {
        Ok(EvalValue::Num(n))
    }

    fn text(&mut self, text: &str, (): &()) -> Reckoned {
        Ok(EvalValue::Text(Box::from(text)))
    }

    fn finite(&mut self, (): &(), arm: ArmAt<'m>) -> Reckoned {
        arm.make(Vec::new())
            .ok_or(Some(NoValue::Fault(CheckerFault::FiniteDomain)))
    }

    fn opaque(&mut self, (): &(), token: Token<'m>) -> Reckoned {
        Ok(token.read_back())
    }

    fn as_value(&mut self, t: ReckonedTruth) -> Reckoned {
        t.map(EvalValue::Truth)
    }

    fn as_truth(&mut self, v: Reckoned) -> ReckonedTruth {
        let EvalValue::Truth(truth) = v? else {
            return Err(Some(NoValue::Fault(CheckerFault::UnexpectedForm)));
        };
        Ok(truth)
    }

    fn not(&mut self, a: ReckonedTruth) -> ReckonedTruth {
        a.map(|holds| !holds)
    }

    fn and(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        crate::interp::truths::join_truths(&mut (), fair_terms::Logic::And, a, |()| b)
    }

    fn or(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        crate::interp::truths::join_truths(&mut (), fair_terms::Logic::Or, a, |()| b)
    }

    fn implies(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        crate::interp::truths::join_truths(&mut (), fair_terms::Logic::Implies, a, |()| b)
    }

    fn iff(&mut self, a: ReckonedTruth, b: ReckonedTruth) -> ReckonedTruth {
        crate::interp::truths::join_truths(&mut (), fair_terms::Logic::Iff, a, |()| b)
    }

    fn equal(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        match (a, b) {
            (Ok(a), Ok(b)) => Ok(a == b),
            (a, b) => Err(first_reason([&a, &b])),
        }
    }

    fn less(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        Err(first_reason([&a, &b]))
    }

    fn at_most(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        Err(first_reason([&a, &b]))
    }

    fn add(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn sub(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn mul(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn div(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn neg(&mut self, a: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a]))
    }

    fn union(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn inter(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn without(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn concat(&mut self, a: Reckoned, b: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&a, &b]))
    }

    fn subset(&mut self, a: Reckoned, b: Reckoned, (): &()) -> ReckonedTruth {
        Err(first_reason([&a, &b]))
    }

    fn member(&mut self, v: Reckoned, of: Reckoned, (): &()) -> ReckonedTruth {
        Err(first_reason([&v, &of]))
    }

    fn list(&mut self, (): &(), items: Vec<Reckoned>) -> Reckoned {
        Ok(EvalValue::List(known(&items)?.into()))
    }

    fn set(&mut self, (): &(), items: Vec<Reckoned>) -> Reckoned {
        Ok(EvalValue::Set(known(&items)?.into_iter().collect()))
    }

    fn empty_map(&mut self, (): &()) -> Reckoned {
        Ok(EvalValue::Map(BTreeMap::new()))
    }

    fn map(&mut self, (): &(), pairs: Vec<(Reckoned, Reckoned)>) -> Reckoned {
        let mut made = Vec::with_capacity(pairs.len());
        for (key, held) in pairs {
            made.push((key?, held?));
        }
        Ok(EvalValue::Map(made.into_iter().collect()))
    }

    fn range(&mut self, low: Reckoned, high: Reckoned, (): &()) -> Reckoned {
        Err(first_reason([&low, &high]))
    }

    fn make(&mut self, (): &(), arm: ArmAt<'m>, parts: Vec<Reckoned>) -> Reckoned {
        let parts = known(&parts)?;
        arm.make(parts)
            .ok_or(Some(NoValue::Fault(CheckerFault::FiniteDomain)))
    }

    fn part(&mut self, v: Reckoned, _: PartAt<'m>, (): &(), (): &()) -> Reckoned {
        Err(first_reason([&v]))
    }

    fn is_arm(&mut self, v: Reckoned, _: ArmAt<'m>, (): &()) -> ReckonedTruth {
        Err(first_reason([&v]))
    }

    fn inject(&mut self, v: Reckoned, (): &(), (): &()) -> Reckoned {
        Err(first_reason([&v]))
    }

    fn provide(&mut self, v: Reckoned, (): &(), (): &(), _: ProvidedAt) -> Reckoned {
        Err(first_reason([&v]))
    }

    fn whole_part(&mut self, v: Reckoned, (): &(), (): &()) -> Reckoned {
        Err(first_reason([&v]))
    }

    fn choose(&mut self, (): &(), cases: Vec<(ReckonedTruth, Reckoned)>, _: bool) -> Reckoned {
        for (test, value) in cases {
            if test? {
                return value;
            }
        }
        Err(None)
    }

    fn failed(&mut self, why: Unmeant<'m>, (): &()) -> Reckoned {
        Err(Some(why.no_value()))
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
        self.vocabulary.fresh(&of).map_err(Some)
    }

    /// A case's value reads alike whatever selects it.
    fn under<T>(&mut self, _: ReckonedTruth, read: impl FnOnce(&mut Self) -> T) -> T {
        read(self)
    }

    /// A place's value reads alike wherever it is read.
    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        read(self)
    }

    fn assume(&mut self, holds: ReckonedTruth, from: Given<'m>) {
        if self.vacuous.is_none() && matches!(holds, Ok(false)) {
            self.vacuous = from.fact();
        }
        // A local with no value is only an input not given, so another reason says more.
        if matches!(
            self.unread_fact,
            None | Some(UnreadFact(Some(NoValue::Unbound(_))))
        ) && from.fact().is_some()
            && let Err(why) = &holds
        {
            self.unread_fact = Some(UnreadFact(why.clone()));
        }
        match (holds, &self.given) {
            (Ok(true), _) | (_, GivenHolds::Refused) | (Err(_), GivenHolds::Unread(_)) => {}
            (Ok(false), _) => self.given = GivenHolds::Refused,
            (Err(why), GivenHolds::Holds) => self.given = GivenHolds::Unread(why),
        }
    }

    fn read_open(&mut self, _: ReadOpen<'m>, _: Option<ReckonedTruth>) {}

    fn callee(&mut self, _: Calling<'m>) {}

    fn computed_callee(&mut self, _: Calling<'m>) {}

    fn function(&mut self, (): &(), _: &[()], (): &()) {}

    fn apply(&mut self, (): &(), at: CallAt<'m>, args: &[Reckoned]) -> Reckoned {
        self.vocabulary.stated(at, &known(args)?).map_err(Some)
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
        Err(ranged(known(&args)))
    }

    fn made(&mut self, call: CallAt<'m>, args: Vec<(Reckoned, ())>) -> ReckonedTruth {
        let args: Vec<Reckoned> = args.into_iter().map(|(arg, ())| arg).collect();
        self.vocabulary.made(call, &known(&args)?).map_err(Some)
    }

    fn gave(&mut self, call: CallAt<'m>, args: Vec<(Reckoned, ())>, (): &()) -> Reckoned {
        let args: Vec<Reckoned> = args.into_iter().map(|(arg, ())| arg).collect();
        self.vocabulary.gave(call, &known(&args)?).map_err(Some)
    }

    fn over_items(&mut self, items: Vec<Reckoned>, (): &()) -> Self::Ranges {
        known(&items)
    }

    fn over_collection(&mut self, of: Reckoned, (): &()) -> Self::Ranges {
        Err(of.err().flatten())
    }

    fn over_sort(
        &mut self,
        (): &(),
        unlisted: Unmeant<'m>,
        _: ValueHolds<'_, Self, ReckonedTruth, Reckoned>,
    ) -> Self::Ranges {
        Err(Some(unlisted.no_value()))
    }

    fn over_range(
        &mut self,
        (low, high): (Reckoned, Reckoned),
        _: Option<usize>,
        (): &(),
    ) -> Self::Ranges {
        // The interpreter reads a range of known ends itself, and asks here
        // of one only where a binder gives no value of its members.
        known(&[low, high])
    }

    fn every(
        &mut self,
        over: Self::Ranges,
        _: usize,
        _: TupleHolds<'_, Self, ReckonedTruth, Reckoned>,
    ) -> ReckonedTruth {
        Err(ranged(over))
    }

    fn some(
        &mut self,
        over: Self::Ranges,
        _: usize,
        _: TupleHolds<'_, Self, ReckonedTruth, Reckoned>,
    ) -> ReckonedTruth {
        Err(ranged(over))
    }

    fn count(
        &mut self,
        over: Self::Ranges,
        _: usize,
        _: TupleHolds<'_, Self, ReckonedTruth, Reckoned>,
        (): &(),
    ) -> Reckoned {
        Err(ranged(over))
    }

    fn sum(
        &mut self,
        over: Self::Ranges,
        _: MemberValue<'_, Self, ReckonedTruth, Reckoned>,
        (): &(),
    ) -> Reckoned {
        Err(ranged(over))
    }

    fn image(
        &mut self,
        over: Self::Ranges,
        _: MemberValue<'_, Self, ReckonedTruth, Reckoned>,
        (): &(),
    ) -> Reckoned {
        Err(ranged(over))
    }

    fn extreme(
        &mut self,
        over: Self::Ranges,
        _: MemberValue<'_, Self, ReckonedTruth, Reckoned>,
        _: bool,
        (): &(),
    ) -> Reckoned {
        Err(ranged(over))
    }

    fn first_by(
        &mut self,
        over: Self::Ranges,
        _: MemberKeys<'_, Self, ReckonedTruth, Reckoned>,
        _: bool,
        (): &(),
    ) -> Reckoned {
        Err(ranged(over))
    }

    fn law(
        &mut self,
        _: &[()],
        _: &[()],
        _: LawBody<'_, Self, ReckonedTruth, Reckoned>,
        _: bool,
        _: Given<'m>,
    ) -> bool {
        false
    }
}
