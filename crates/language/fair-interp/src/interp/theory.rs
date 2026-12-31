//! The traits a domain implements: the sorts its values take, the
//! operations on its values, the natives, and what it answers of a run.
//! The interpreter states each form's meaning once over these, and each method is one
//! operation, so no domain is handed an operator to decide on.

use fair_lang_base::Rational;
use fair_names::symbols::Callable;

use fair_value::{EvalValue, NoValue};

use super::handles::{
    ArmAt, AskedOfText, CallAt, Calling, DataShape, DeclaredData, Entity, Enumerated, Given,
    OpaqueSort, PartAt, ProvidedAt, ReadOpen, Token, Unmeant,
};
use super::interpreted::Told;

/// The body of a call, which the domain runs where it reads the call by it.
pub(crate) type CallBody<'a, W, V> = &'a mut (dyn FnMut(&mut W) -> V + 'a);

/// What a value meets: the contract of a call, and the filter of a sort's
/// values.
pub(crate) type ValueHolds<'a, W, T, V> = &'a mut (dyn FnMut(&mut W, &V) -> T + 'a);

/// What holds of the tuple of values one member of each variable gives.
pub(crate) type TupleHolds<'a, W, T, V> = &'a mut (dyn FnMut(&mut W, &[V]) -> T + 'a);

/// A member's filter, none where every member counts, and its value.
pub(crate) type MemberValue<'a, W, T, V> = &'a mut (dyn FnMut(&mut W, &V) -> (Option<T>, V) + 'a);

/// A member's filter, none where every member counts, and its keys, each
/// with its direction.
pub(crate) type MemberKeys<'a, W, T, V> =
    &'a mut (dyn FnMut(&mut W, &V) -> (Option<T>, Vec<(V, bool)>) + 'a);

/// A law's truth, with its triggers.
pub(crate) type LawBody<'a, W, T, V> = &'a mut (dyn FnMut(&mut W, &[V]) -> (T, Vec<Vec<V>>) + 'a);

/// What the interpreter reads of a domain's value or truth: whether it knows the
/// value, knows there is none and why, or holds the domain's own.
#[derive(Clone, Debug)]
pub enum Readout<K> {
    /// The value the interpreter knows it to be.
    Known(K),
    /// It has no value, for this reason.
    Without(NoValue),
    /// It has no value, and the domain says no reason: the interpreter words it as a
    /// value of the term's type that evaluation does not read.
    Unread,
    /// The domain's own, which the interpreter does not read.
    Own,
}

/// The sorts of a domain: one for each type, which the interpreter asks once per type
/// and once per data family. A data family and each of its sorts exist
/// before their parts are folded, so a part may read them, and the interpreter
/// defines the parts of each once, before the outermost ask of a sort
/// returns and before any operation reads a value of it.
pub trait Sorts<'m> {
    /// A sort.
    type Sort: Clone;
    /// A data family: the sorts one declaration of data gives at each
    /// list of arguments.
    type Family: Clone;
    /// A data sort whose parts are not laid out yet, which the interpreter lays out
    /// once with [`Sorts::lay_out`].
    type Unlaid;

    /// The sort of truths.
    fn truth_sort(&mut self) -> Self::Sort;
    /// The sort of whole numbers.
    fn int_sort(&mut self) -> Self::Sort;
    /// The sort of exact ratios: ratios, times, durations, quantities.
    fn ratio_sort(&mut self) -> Self::Sort;
    /// The sort of texts.
    fn text_sort(&mut self) -> Self::Sort;
    /// The sort of lists of `of`.
    fn list_sort(&mut self, of: &Self::Sort) -> Self::Sort;
    /// The sort of sets of `of`.
    fn set_sort(&mut self, of: &Self::Sort) -> Self::Sort;
    /// The sort of maps from `key` to `held`.
    fn map_sort(&mut self, key: &Self::Sort, held: &Self::Sort) -> Self::Sort;
    /// The sort of a fieldless enum's values.
    fn finite_sort(&mut self, of: Enumerated<'m>) -> Self::Sort;
    /// The family of the declaration of data `of` over `params`, an
    /// opaque sort for each of its type parameters.
    fn family(&mut self, of: DeclaredData<'m>, params: &[Self::Sort]) -> Self::Family;
    /// The parts of the family `of` at its own parameters, which say what
    /// a value of it is made of. The interpreter gives them once.
    ///
    /// # Errors
    /// The domain refuses the family, returning its failed sort.
    fn define(
        &mut self,
        of: &Self::Family,
        parts: DataShape<'m, Self::Sort>,
    ) -> Result<(), Self::Sort>;
    /// The sort of the family `of` at `args`, one sort for each of its
    /// parameters, and its parts to lay out.
    fn data_sort(&mut self, of: &Self::Family, args: &[Self::Sort]) -> (Self::Sort, Self::Unlaid);
    /// The parts of a data sort at its arguments.
    fn lay_out(&mut self, sort: Self::Unlaid, parts: DataShape<'m, Self::Sort>);
    /// The sort of values the domain knows nothing of but their identity.
    fn opaque_sort(&mut self, of: OpaqueSort<'m>) -> Self::Sort;
    /// Has a law over `param`, one of its type parameters, say nothing of a sort that may share
    /// a value with `sort`, or of any sort where there is none. A domain that puts no sort for
    /// the parameter of a law has nothing to do.
    fn tell_apart(&mut self, _param: &Self::Sort, _sort: Option<&Self::Sort>) {}
    /// The sort of a type that holds an error.
    fn failed_sort(&mut self, why: Unmeant<'m>) -> Self::Sort;
}

/// The operations on a domain's values, one method per operation.
pub trait Theory<'m>: Sorts<'m> {
    /// A value of some sort.
    type Value: Clone + PartialEq;
    /// A truth.
    type Truth: Clone;

    /// What the interpreter reads of `value`.
    fn answered(&self, value: &Self::Value) -> Readout<EvalValue>;
    /// What the interpreter reads of `truth`.
    fn answered_truth(&self, truth: &Self::Truth) -> Readout<bool>;

    /// The truth `holds`.
    fn truth_of(&mut self, holds: bool) -> Self::Truth;
    /// The number `n`, of `sort`.
    fn number(&mut self, n: Rational, sort: &Self::Sort) -> Self::Value;
    /// The text `text`, of `sort`.
    fn text(&mut self, text: &str, sort: &Self::Sort) -> Self::Value;
    /// The value of a finite sort that `arm` names.
    fn finite(&mut self, sort: &Self::Sort, arm: ArmAt<'m>) -> Self::Value;
    /// The value of an opaque sort that `token` is.
    fn opaque(&mut self, sort: &Self::Sort, token: Token<'m>) -> Self::Value;
    /// A truth read as a value of the truth sort.
    fn as_value(&mut self, t: Self::Truth) -> Self::Value;
    /// A value of the truth sort read as a truth.
    fn as_truth(&mut self, v: Self::Value) -> Self::Truth;

    /// `¬ a`.
    fn not(&mut self, a: Self::Truth) -> Self::Truth;
    /// `a ∧ b`.
    fn and(&mut self, a: Self::Truth, b: Self::Truth) -> Self::Truth;
    /// `a ∨ b`.
    fn or(&mut self, a: Self::Truth, b: Self::Truth) -> Self::Truth;
    /// `a ⇒ b`.
    fn implies(&mut self, a: Self::Truth, b: Self::Truth) -> Self::Truth;
    /// `a ⇔ b`.
    fn iff(&mut self, a: Self::Truth, b: Self::Truth) -> Self::Truth;

    /// `a = b`, both of `sort`.
    fn equal(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Truth;
    /// `a < b`, both of `sort`.
    fn less(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Truth;
    /// `a ≤ b`, both of `sort`.
    fn at_most(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Truth;

    /// `a + b`, of `sort`.
    fn add(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `a - b`, of `sort`.
    fn sub(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `a × b`, of `sort`.
    fn mul(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `a / b`, of `sort`.
    fn div(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `-a`, of `sort`.
    fn neg(&mut self, a: Self::Value, sort: &Self::Sort) -> Self::Value;

    /// `a ∪ b`, of `sort`.
    fn union(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `a ∩ b`, of `sort`.
    fn inter(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `a ∖ b`, of `sort`.
    fn without(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `a ++ b`, of `sort`.
    fn concat(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Value;
    /// `a ⊆ b`, two collections of `sort`.
    fn subset(&mut self, a: Self::Value, b: Self::Value, sort: &Self::Sort) -> Self::Truth;
    /// `v ∈ of`, where `of` is a collection of `sort`.
    fn member(&mut self, v: Self::Value, of: Self::Value, sort: &Self::Sort) -> Self::Truth;
    /// The list of `items`, of `sort`.
    fn list(&mut self, sort: &Self::Sort, items: Vec<Self::Value>) -> Self::Value;
    /// The set of `items`, of `sort`.
    fn set(&mut self, sort: &Self::Sort, items: Vec<Self::Value>) -> Self::Value;
    /// The map with no key, of `sort`.
    fn empty_map(&mut self, sort: &Self::Sort) -> Self::Value;
    /// The map that holds each pair's value at its key and has no other
    /// key, of `sort`.
    fn map(&mut self, sort: &Self::Sort, pairs: Vec<(Self::Value, Self::Value)>) -> Self::Value;
    /// The whole numbers from `low` to `high`, a set of `sort`.
    fn range(&mut self, low: Self::Value, high: Self::Value, sort: &Self::Sort) -> Self::Value;

    /// The value of a data sort that `arm` makes of `parts`.
    fn make(&mut self, sort: &Self::Sort, arm: ArmAt<'m>, parts: Vec<Self::Value>) -> Self::Value;
    /// The part `part` of `v`, a value of the data sort `sort`, of the sort `part_sort`.
    fn part(
        &mut self,
        v: Self::Value,
        part: PartAt<'m>,
        sort: &Self::Sort,
        part_sort: &Self::Sort,
    ) -> Self::Value;
    /// Whether `v`, of the data or finite sort `sort`, is of `arm`.
    fn is_arm(&mut self, v: Self::Value, arm: ArmAt<'m>, sort: &Self::Sort) -> Self::Truth;
    /// `v`, an int of `from`, read as the ratio it is, of `to`.
    fn inject(&mut self, v: Self::Value, from: &Self::Sort, to: &Self::Sort) -> Self::Value;
    /// `v`, a provider's value of `from`, read at `at` as its interface's, of `to`.
    fn provide(
        &mut self,
        v: Self::Value,
        from: &Self::Sort,
        to: &Self::Sort,
        at: ProvidedAt,
    ) -> Self::Value;
    /// The greatest int, of `int`, that is not above `v`, of `ratio`.
    fn whole_part(&mut self, v: Self::Value, ratio: &Self::Sort, int: &Self::Sort) -> Self::Value;
    /// The value of the first case whose truth holds, of `sort`. Where
    /// `covers`, some case always holds.
    fn choose(
        &mut self,
        sort: &Self::Sort,
        cases: Vec<(Self::Truth, Self::Value)>,
        covers: bool,
    ) -> Self::Value;
    /// No value, for `why`, of `sort`.
    fn failed(&mut self, why: Unmeant<'m>, sort: &Self::Sort) -> Self::Value;
    /// Whether this domain attaches evaluation cost to values, so call
    /// arguments and `match` subjects pay their evaluation cost once at the
    /// binding site rather than on every subsequent read of the binding.
    fn tracks_value_cost(&self) -> bool {
        false
    }
    /// `value` as an already-evaluated binding whose computation cost has
    /// already been charged at the binding site.
    fn bound_value(&mut self, value: Self::Value) -> Self::Value {
        value
    }
    /// `truth` as an already-evaluated binding whose computation cost has
    /// already been charged at the binding site.
    fn bound_truth(&mut self, truth: Self::Truth) -> Self::Truth {
        truth
    }
    /// `result` produced after first evaluating `evaluated` once.
    fn after(&mut self, _evaluated: &[Self::Value], result: Self::Value) -> Self::Value {
        result
    }
    /// `result` truth produced after first evaluating `evaluated` once.
    fn after_truth(&mut self, _evaluated: &[Self::Value], result: Self::Truth) -> Self::Truth {
        result
    }
}

/// The trait of the natives, one method for each row of the table.
macro_rules! core_natives {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
/// The natives std's core computes, one method each, in std's order. Each
/// takes its arguments in order and the result's sort, and gives none
/// where the domain has no theory of it, so the interpreter reads the call as any
/// other.
pub trait CoreNatives<'m>: Theory<'m> {
    $(
        $(#[$doc])*
        fn $method(
            &mut self,
            $first: Self::Value,
            $($rest: Self::Value,)*
            sort: &Self::Sort,
        ) -> Option<Self::Value>;
    )*
}
    };
}

fair_terms::with_computations!(core_natives);

/// What a domain answers of the run and the design: new values, what is
/// assumed, calls, and binders, through handles and closures only.
pub trait World<'m>: Theory<'m> + CoreNatives<'m> {
    /// What a binder ranges over.
    type Ranges: Clone;
    /// The one family of functions in the domain of what a [`Calling`] calls,
    /// one function at each list of sorts.
    type Callee: Clone;
    /// A function of the domain: one callable at the sorts of one call.
    type Func: Clone;
    /// Whether a value of a type that holds itself is said to be of it by a test, whose
    /// law the domain is given once for every value.
    const TESTS_TYPES: bool = false;

    /// A new value of `sort` that `of` stands for.
    fn fresh(&mut self, sort: &Self::Sort, of: Entity<'m>) -> Self::Value;
    /// Takes `holds` as given, for `from`. A truth that failed is a doubt
    /// of the goal, not a given.
    fn assume(&mut self, holds: Self::Truth, from: Given<'m>);
    /// Whether it takes a text whose type asks something of it as one of a few
    /// that meet the type. It is asked where there is such a text.
    fn samples_texts(&mut self) -> bool {
        false
    }
    /// The text `value` is, where the domain has each of its letters written.
    fn written_text(&self, _value: &Self::Value) -> Option<Box<str>> {
        None
    }
    /// That `text` meets `asked`, in a truth that tells nothing of its letters:
    /// none where it reads what that says.
    fn text_meets(&mut self, _asked: AskedOfText, _text: &Self::Value) -> Option<Self::Truth> {
        None
    }
    /// What `read` gives where `test` holds: the interpreter reads a case
    /// under the path that selects it, each earlier case's test unknown and
    /// failed and its own holding. What the domain takes as given meanwhile
    /// holds only where `test` does.
    fn under<T>(&mut self, test: Self::Truth, read: impl FnOnce(&mut Self) -> T) -> T
    where
        Self: Sized;

    /// The same where `test` is what is asked of `value`, one that is looked for, which
    /// may not be so of it.
    fn under_asked<T>(
        &mut self,
        (test, _value): (Self::Truth, &Self::Value),
        read: impl FnOnce(&mut Self) -> T,
    ) -> T
    where
        Self: Sized,
    {
        World::under(self, test, read)
    }

    /// Whether `value` is one that a value looked for may be read off, so what its type
    /// says of it is to be given: that is asked where the design makes it.
    fn is_stated(&mut self, _value: &Self::Value) -> bool {
        false
    }

    /// That `holds` where the tests of the cases it is read under do, which is what
    /// [`Self::assume`] would take as given here.
    fn where_taken(&mut self, holds: Self::Truth) -> Self::Truth {
        holds
    }

    /// What `read` gives with no case's test around it: a place's own facts,
    /// which hold wherever the place is read.
    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T
    where
        Self: Sized;

    /// Evaluates `read` while lowering a deferrable nested type refinement ask,
    /// so auxiliary givens emitted inside `read` can be deferred alongside it.
    fn nested_ask<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T
    where
        Self: Sized,
    {
        read(self)
    }
    /// A read the design does not pin because a call may write it, for `why`,
    /// with the truth that pins it where one does.
    fn read_open(&mut self, why: ReadOpen<'m>, pin: Option<Self::Truth>);

    /// The family of functions of the callable `of`, which the interpreter asks once
    /// per callable it calls.
    fn callee(&mut self, of: Calling<'m>) -> Self::Callee;
    /// The family of functions of a callable `of` that the checker computes at
    /// known arguments.
    fn computed_callee(&mut self, of: Calling<'m>) -> Self::Callee;
    /// The function of `of`'s family at the sorts `takes`, giving `gives`.
    fn function(
        &mut self,
        of: &Self::Callee,
        takes: &[Self::Sort],
        gives: &Self::Sort,
    ) -> Self::Func;
    /// `f` applied to `args` at the call `at`, read by its contract alone.
    fn apply(&mut self, f: &Self::Func, at: CallAt<'m>, args: &[Self::Value]) -> Self::Value;
    /// Whether the domain reads each call of `of` as a call, so the
    /// interpreter computes none at known arguments in its caller's place.
    fn reads_each_call(&self, _of: Callable) -> bool {
        false
    }
    /// Whether the domain knows what every call shares by a law and not at
    /// each call: a call of a function that reads no place is its
    /// application, the domain is given each such function's body, or what it
    /// promises where it has none, once for every argument, and that a value
    /// is of its type is one fact.
    fn reads_by_law(&self) -> bool {
        false
    }
    /// What the question the domain asks was told of the functions whose promises may keep
    /// it from an answer.
    fn told(&self) -> Told {
        Told::default()
    }
    /// Whether what was read so far took all the work the domain has for the
    /// goal, so reading on is of no use.
    fn is_spent(&self) -> bool {
        false
    }
    /// That `value`, of `sort`, meets what a type asks of a value of it,
    /// which `holds` says of any one.
    fn typed(
        &mut self,
        _sort: &Self::Sort,
        value: Self::Value,
        holds: ValueHolds<'_, Self, Self::Truth, Self::Value>,
    ) -> Self::Truth {
        holds(self, &value)
    }
    /// Whether the domain is given the type of what a call gives beside the body or the rules
    /// it reads of the call, where the goal may rest on that.
    fn takes_types(&self) -> bool {
        false
    }
    /// Whether the domain reads what an application means only where a value
    /// it finds for it rests on that.
    fn holds_back(&self) -> bool {
        false
    }
    /// Whether the domain keeps a call of `f`, of `sort`, as its application where it
    /// reads it now, and knows what its body gives by the law of that body.
    fn keeps_call(&mut self, _f: &Self::Func, _sort: &Self::Sort) -> bool {
        false
    }
    /// Holds back that the application `applied`, of `sort`, is `means`.
    fn hold_meaning(&mut self, _applied: &Self::Value, _means: &Self::Value, _sort: &Self::Sort) {}
    /// The call `at` of `f` at `args`, of `sort`: by `body` where the
    /// domain reads it, and else by `contract`, which states what the
    /// call's value meets.
    fn call(
        &mut self,
        f: &Self::Func,
        at: CallAt<'m>,
        args: Vec<Self::Value>,
        sort: &Self::Sort,
        body: CallBody<'_, Self, Self::Value>,
        contract: ValueHolds<'_, Self, Self::Truth, Self::Value>,
    ) -> Self::Value;
    /// That a line of the design states the function `f`, which is one at every sort of
    /// `params`.
    fn declared(&mut self, _params: &[Self::Sort], _f: &Self::Func) {}
    /// Whether the step makes the call `call` at `args`, each with its sort,
    /// or at any where none are given: a model's answer over every call the
    /// step makes, or a truth of its own, which the interpreter ties to the
    /// calls it records.
    fn made(&mut self, call: CallAt<'m>, args: Vec<(Self::Value, Self::Sort)>) -> Self::Truth;
    /// What the call `call` the step makes gave at `args`, each with its
    /// sort, of `sort`, where the interpreter plans no step.
    fn gave(
        &mut self,
        call: CallAt<'m>,
        args: Vec<(Self::Value, Self::Sort)>,
        sort: &Self::Sort,
    ) -> Self::Value;

    /// The members `items`, of the member sort `sort`.
    fn over_items(&mut self, items: Vec<Self::Value>, sort: &Self::Sort) -> Self::Ranges;
    /// The members of the collection `of`, of the collection sort `sort`.
    fn over_collection(&mut self, of: Self::Value, sort: &Self::Sort) -> Self::Ranges;
    /// The values of `sort` that `holds` takes, or `unlisted` where the
    /// domain cannot range over an open sort.
    fn over_sort(
        &mut self,
        sort: &Self::Sort,
        unlisted: Unmeant<'m>,
        holds: ValueHolds<'_, Self, Self::Truth, Self::Value>,
    ) -> Self::Ranges;
    /// The numbers from the first of `ends` to the second, of the number
    /// sort `sort`, `count` of them where both ends are known ints.
    fn over_range(
        &mut self,
        ends: (Self::Value, Self::Value),
        count: Option<usize>,
        sort: &Self::Sort,
    ) -> Self::Ranges;

    /// That `body` holds of every tuple of `vars` members of `over`.
    fn every(
        &mut self,
        over: Self::Ranges,
        vars: usize,
        body: TupleHolds<'_, Self, Self::Truth, Self::Value>,
    ) -> Self::Truth;
    /// That `body` holds of some tuple of `vars` members of `over`.
    fn some(
        &mut self,
        over: Self::Ranges,
        vars: usize,
        body: TupleHolds<'_, Self, Self::Truth, Self::Value>,
    ) -> Self::Truth;
    /// How many tuples of `vars` members of `over` `body` holds of, of `sort`.
    fn count(
        &mut self,
        over: Self::Ranges,
        vars: usize,
        body: TupleHolds<'_, Self, Self::Truth, Self::Value>,
        sort: &Self::Sort,
    ) -> Self::Value;
    /// The total of the numbers `body` gives of each member of `over` its
    /// filter takes, of `sort`, zero where it takes none.
    fn sum(
        &mut self,
        over: Self::Ranges,
        body: MemberValue<'_, Self, Self::Truth, Self::Value>,
        sort: &Self::Sort,
    ) -> Self::Value;
    /// The collection of `sort` of the value `body` gives of each member
    /// of `over` its filter takes, the filter none where every member counts.
    fn image(
        &mut self,
        over: Self::Ranges,
        body: MemberValue<'_, Self, Self::Truth, Self::Value>,
        sort: &Self::Sort,
    ) -> Self::Value;
    /// The value of `sort` that stands for what `body` gives of each member of `over`
    /// its filter takes, with nothing said of it. A domain may give one value for two
    /// bodies that read the same.
    fn image_unsaid(
        &mut self,
        _over: Self::Ranges,
        _body: MemberValue<'_, Self, Self::Truth, Self::Value>,
        sort: &Self::Sort,
    ) -> Self::Value {
        self.choose(sort, Vec::new(), false)
    }
    /// The least value `body` gives of a member of `over` its filter
    /// takes, of `sort`, or the greatest where `greatest`.
    fn extreme(
        &mut self,
        over: Self::Ranges,
        body: MemberValue<'_, Self, Self::Truth, Self::Value>,
        greatest: bool,
        sort: &Self::Sort,
    ) -> Self::Value;
    /// The member of `over` its filter takes that is least by its keys in
    /// turn, each key greatest first where its flag is set, of `sort`; or
    /// greatest where `greatest`.
    fn first_by(
        &mut self,
        over: Self::Ranges,
        keys: MemberKeys<'_, Self, Self::Truth, Self::Value>,
        greatest: bool,
        sort: &Self::Sort,
    ) -> Self::Value;
    /// A law over `params`, opaque sorts it holds at every sort of, and a
    /// variable of each of `vars`: the truth `body` gives of them, with
    /// its triggers, for `from`. Where the truth fails and no goal term
    /// `met` the law's triggers, the law is no law of the goal: the domain
    /// gives nothing and answers false. Else it gives the law, a failed
    /// truth as a doubt, and answers true.
    fn law(
        &mut self,
        params: &[Self::Sort],
        vars: &[Self::Sort],
        body: LawBody<'_, Self, Self::Truth, Self::Value>,
        met: bool,
        from: Given<'m>,
    ) -> bool;
}
