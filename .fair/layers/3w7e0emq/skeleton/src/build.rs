//! The public interface: the engine's builders, one block for each theory,
//! the question, and the reads of a model. Every builder is of a scope
//! `'s`, and takes and gives handles of that scope alone.

use std::hash::Hash;
use std::num::{NonZeroU32, NonZeroU128};

use fair_base::OutOfRange;
use fair_lang_base::{Rational, gcd};

use crate::answer::{Answer, Defect, Error, NotBuilt, Unanswered, Unknown};
use crate::computed::Computing;
use crate::engine::{Asks, Engine, Question};
use crate::linear::Linear;
use crate::model::Model;
use crate::store::data::Data;
use crate::store::handle::Term;
use crate::store::head::{Combine, DecimalOp, Moving, SeqOp, SetOp};
use crate::store::node::Unfolds;
use crate::store::sort::sealed::{At, Made, SortKind};
use crate::store::sort::{
    AnyS, AnySort, BoolS, Collection, Family, FinS, FinSort, FinValue, FnSym, IntS, MapS, MapSort,
    Number, Operand, SeqS, SeqSort, SetS, SetSort, Sort, SortForm, SortTag, Sorted, Sx, TermId,
    TimeS, held,
};
use crate::store::value::Value;

/// The unit of the time points of a question, in which each bound of it is a whole number: the
/// difference logic counts whole units, so a fractional bound is scaled here and nowhere else.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TimeUnit(i128);

impl TimeUnit {
    /// The unit in which each of `bounds` is whole: the least common multiple of their
    /// denominators.
    ///
    /// # Errors
    /// The unit is out of range.
    pub fn fitting(bounds: impl IntoIterator<Item = Rational>) -> Result<TimeUnit, OutOfRange> {
        todo!()
    }

    /// `bound` in units, where it is whole in them.
    fn whole(self, bound: Rational) -> Result<i128, OutOfRange> {
        todo!()
    }
}

/// What holds an engine, so a binder's body gets back the whole of it.
pub trait Builds<'s, K> {
    /// The engine this value holds.
    fn engine(&mut self) -> &mut Engine<'s, K>;
}

impl<'s, K> Builds<'s, K> for Engine<'s, K> {
    fn engine(&mut self) -> &mut Engine<'s, K> {
        todo!()
    }
}

/// What computes the value of a function [`Engine::computed`] made one
/// the caller computes, at argument values. A value of a data sort is
/// whole, as a model gives it.
pub trait Computes<'s> {
    /// The value `f` gives at `args`, or none where it is not computed.
    fn compute(&mut self, f: FnSym<'s>, args: &[Value]) -> Option<Value>;

    /// The question is searched again from the start: forget what was met
    /// computing for the search before.
    fn again(&mut self) {
        todo!()
    }
}

/// Computes nothing.
impl Computes<'_> for () {
    fn compute(&mut self, _: FnSym<'_>, _: &[Value]) -> Option<Value> {
        todo!()
    }
}

/// The caller's computation, as the engine holds its functions.
pub(crate) struct Caller<'c, 's>(pub(crate) &'c mut dyn Computes<'s>);

impl Computing for Caller<'_, '_> {
    fn compute(&mut self, f: held::FnSym, args: &[Value]) -> Option<Value> {
        todo!()
    }

    fn again(&mut self) {
        todo!()
    }
}

/// A truth a question may be asked of: no binder was open where it was
/// checked, and it reads no variable a binder binds. Only
/// [`Engine::closed`] makes one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Closed<'s>(Sx<'s, BoolS>);

/// What the body of a law states.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stated<'s> {
    /// What holds at every value of the law's variables.
    pub holds: Sx<'s, BoolS>,
    /// Each trigger: a set of terms that together read every variable.
    pub triggers: Vec<Vec<Term<'s>>>,
}

/// What a model gives some terms, as facts: so two models give the facts
/// alike exactly where no theory tells their values of the terms apart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagram<'s> {
    /// Each truth, number and value of a finite sort, and of the opaque
    /// values and sets, which two are one and which set holds which value,
    /// and of the time points, the two gaps against the first that fix each
    /// difference.
    pub facts: Vec<Sx<'s, BoolS>>,
    /// Whether a term is or holds a number or is a time point, whose
    /// values have no end.
    pub numbers: bool,
}

/// The terms every engine builds: variables, the connectives, equality at
/// any sort, a choice between two terms, and what a term is built of.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The variable of the sort with the key, as a term of the sort's
    /// handle: a typed sort gives a typed term.
    pub fn var<S: Sorted<'s>>(&mut self, sort: S, key: K) -> S::Term {
        todo!()
    }

    /// True or false.
    pub fn truth(&mut self, holds: bool) -> Sx<'s, BoolS> {
        todo!()
    }

    /// Constant boolean value of `t` if it folded to `true` or `false`.
    #[must_use]
    pub fn const_truth(&self, t: Sx<'s, BoolS>) -> Option<bool> {
        todo!()
    }

    /// Whether `t` is a top-level structural constructor (data `Make`, listed set, or listed sequence).
    #[must_use]
    pub fn is_constructed(&self, t: Term<'s>) -> bool {
        todo!()
    }

    /// Whether `t` is a small pure structural DAG without quantifiers, conditionals, or function calls.
    #[must_use]
    pub fn is_pure_structural(&self, t: Term<'s>) -> bool {
        todo!()
    }

    /// Whether `t` contains any `Every` or `Forall` subterm.
    #[must_use]
    pub fn has_quantifier(&self, t: Sx<'s, BoolS>) -> bool {
        todo!()
    }

    /// Flattened top-level conjuncts of `t`.
    #[must_use]
    pub fn conjuncts(&self, t: Sx<'s, BoolS>) -> Vec<Sx<'s, BoolS>> {
        todo!()
    }

    /// The negation.
    pub fn not(&mut self, a: Sx<'s, BoolS>) -> Sx<'s, BoolS> {
        todo!()
    }

    /// The conjunction.
    pub fn and(&mut self, parts: &[Sx<'s, BoolS>]) -> Sx<'s, BoolS> {
        todo!()
    }

    /// The disjunction.
    pub fn or(&mut self, parts: &[Sx<'s, BoolS>]) -> Sx<'s, BoolS> {
        todo!()
    }

    /// `a` only where `b`.
    pub fn implies(&mut self, a: Sx<'s, BoolS>, b: Sx<'s, BoolS>) -> Sx<'s, BoolS> {
        todo!()
    }

    /// That two terms are one value. An int and a rational are compared
    /// as numbers.
    ///
    /// # Errors
    /// The two are of sorts that do not meet, or a number is out of range.
    pub fn same(
        &mut self,
        a: impl Into<Term<'s>>,
        b: impl Into<Term<'s>>,
    ) -> Result<Sx<'s, BoolS>, NotBuilt> {
        todo!()
    }

    /// The value of `then` where `cond` holds, else of `other`, as a handle
    /// of theirs: of a [`Term`] or a [`Number`](crate::Number), at the sort
    /// the two meet at. A model gives it the value of the case its
    /// condition picks. A choice of truths is the connective, not a term of
    /// its own.
    ///
    /// # Errors
    /// The two are of sorts that do not meet.
    pub fn ite<T: crate::Choice<'s>>(
        &mut self,
        cond: Sx<'s, BoolS>,
        then: T,
        other: T,
    ) -> Result<T, Error> {
        todo!()
    }

    /// The term, where it stands where `sort` is asked: of that sort, or an
    /// int where a rational is asked. It stays a term of its own sort.
    ///
    /// # Errors
    /// The term does not stand where `sort` is asked.
    pub fn fit(&self, term: Term<'s>, sort: Sort<'s>) -> Result<Term<'s>, Error> {
        todo!()
    }

    /// The keys of the variables the terms read, each once, through every
    /// part, a law's body included.
    #[must_use]
    pub fn reads(&self, terms: &[Term<'s>]) -> Vec<&K> {
        todo!()
    }

    /// The variables the terms are built of whose key `input` holds of, and
    /// each application they are built of that reads such variables alone
    /// and no variable a binder binds, each once.
    pub fn inputs(&self, terms: &[Term<'s>], input: &dyn Fn(&K) -> bool) -> Vec<Term<'s>> {
        todo!()
    }
}

/// The terms of finite sorts. A variable takes exactly one of its sort's
/// values.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// A finite sort of `size` values, unlike every other. It is of this
    /// engine alone:
    ///
    /// ```compile_fail
    /// use std::num::NonZeroU32;
    /// use fair_solve::Engine;
    /// Engine::<u8>::with(|one, _| {
    ///     let states = one.finite_sort(NonZeroU32::MIN);
    ///     Engine::<u8>::with(|other, _| {
    ///         other.var(states, 0);
    ///     });
    /// });
    /// ```
    pub fn finite_sort(&mut self, size: NonZeroU32) -> FinSort<'s> {
        todo!()
    }

    /// The value as a term.
    pub fn fin(&mut self, value: FinValue<'s>) -> Sx<'s, FinS> {
        todo!()
    }

    /// That the term has the value.
    ///
    /// # Errors
    /// The value is of another sort.
    pub fn is(&mut self, a: Sx<'s, FinS>, value: FinValue<'s>) -> Result<Sx<'s, BoolS>, Error> {
        todo!()
    }
}

/// The terms of equality: opaque sorts and uninterpreted functions.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// An opaque sort, unlike every other.
    pub fn opaque_sort(&mut self) -> AnySort<'s> {
        todo!()
    }

    /// A family of functions, unlike every other.
    pub fn family(&mut self) -> Family<'s> {
        todo!()
    }

    /// The one function of `family` from the sorts to the result sort, of
    /// the result's handle. A law whose trigger applies a function of a
    /// family matches an application of any function of it.
    pub fn function<R: Sorted<'s>>(
        &mut self,
        family: Family<'s>,
        takes: &[Sort<'s>],
        result: R,
    ) -> FnSym<'s, R> {
        todo!()
    }

    /// The function's result at the arguments, of the result's handle.
    ///
    /// # Errors
    /// The count or a sort of the arguments is not what the function takes.
    pub fn apply<R: Sorted<'s>>(
        &mut self,
        f: FnSym<'s, R>,
        args: &[Term<'s>],
    ) -> Result<R::Term, Error> {
        todo!()
    }

    /// Makes `f` a function whose value at any argument values the caller
    /// computes: a question asked with [`Engine::prove`] holds each
    /// application of it at the value the caller computes at its
    /// arguments' values, where it computes one and a term writes it out.
    pub fn computed(&mut self, f: FnSym<'s>) {
        todo!()
    }

    /// Holds `defines`, what the application `app` is, out of each
    /// question until a model needs it: a model whose value of `app`
    /// differs from what the caller computes at its arguments' values, or
    /// where the caller computes none. The question then takes it, at most
    /// once, and its search runs again. A model stands only where each
    /// application held this way that it reads computes to its value.
    ///
    /// # Errors
    /// `app` is no function's application.
    pub fn held(&mut self, app: Term<'s>, defines: Closed<'s>) -> Result<(), Error> {
        todo!()
    }
}

/// The terms of data: records, optionals, sums and variants that carry
/// fields, each an opaque sort whose values its variants make.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// Makes the opaque sort one of data whose values `data` gives.
    ///
    /// # Errors
    /// The data does not fit the sort, or the sort
    /// was made data of another declaration.
    pub fn data(&mut self, sort: AnySort<'s>, data: &Data<'s>) -> Result<(), Error> {
        todo!()
    }

    /// The one data family with the key, over the opaque sorts `params`:
    /// a data sort at each list of sorts put for them. It gives the
    /// family's sort at `params` themselves, which [`Engine::data`]
    /// declares and a law over `params` reads. An instance of such a law
    /// reads the family at the sorts it is put at.
    ///
    /// # Errors
    /// The key names a sort of another form, or a family over other
    /// parameters.
    pub fn data_family(&mut self, key: K, params: &[AnySort<'s>]) -> Result<AnySort<'s>, Error> {
        todo!()
    }

    /// The sort of the family whose sort at its parameters is `family`, at
    /// `parts` put for them, declared as the family is at those sorts.
    ///
    /// # Errors
    /// `family` is no family's sort at its parameters,
    /// or `parts` are not one for each of them.
    pub fn data_at(
        &mut self,
        family: AnySort<'s>,
        parts: &[Sort<'s>],
    ) -> Result<AnySort<'s>, Error> {
        todo!()
    }

    /// The value of the data sort the variant at the place makes of the
    /// fields: of that variant, with each field.
    ///
    /// # Errors
    /// The sort has no such variant, or the fields
    /// do not fit it.
    pub fn make(
        &mut self,
        sort: AnySort<'s>,
        variant: usize,
        fields: &[Term<'s>],
    ) -> Result<Sx<'s, AnyS>, Error> {
        todo!()
    }

    /// The variant index and field terms of a constructed data value, if `t`
    /// was built by [`Engine::make`].
    #[must_use]
    pub fn made_fields(&self, t: Term<'s>) -> Option<(usize, Vec<Term<'s>>)> {
        todo!()
    }
}

/// The terms of linear arithmetic over ints and rationals.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The int.
    pub fn int(&mut self, n: i128) -> Sx<'s, IntS> {
        todo!()
    }

    /// The rational, an int where it has no fraction.
    pub fn rat(&mut self, q: Rational) -> Number<'s> {
        todo!()
    }

    /// The sum, at the sort the two meet at.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn add<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<N, Unknown> {
        todo!()
    }

    /// `a` less `b`, at the sort the two meet at.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn sub<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<N, Unknown> {
        todo!()
    }

    /// `k` times the term.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn scale<N: Operand<'s>>(&mut self, k: i128, a: N) -> Result<N, Unknown> {
        todo!()
    }

    /// The product, at the sort the two meet at. Where both read a
    /// variable, arithmetic reads it as one more unknown, and ties it to
    /// its factors only at the values of a factor that a model was found
    /// with. A proof that reads it holds, a model refutes only where it
    /// gives the product its factors' product, and a factor with no end of
    /// values may end the question as unknown.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn mul<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<N, Unknown> {
        todo!()
    }

    /// `a ≤ b`.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn le<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<Sx<'s, BoolS>, Unknown> {
        todo!()
    }

    /// `a < b`.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn lt<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<Sx<'s, BoolS>, Unknown> {
        todo!()
    }
}

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// That `later` comes at most `most` units after `earlier`:
    /// `later − earlier ≤ most`. A negative `most` puts `later` at least
    /// `−most` before `earlier`, so `a < b` is `within(b, a, -1)`.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn within(
        &mut self,
        earlier: Sx<'s, TimeS>,
        later: Sx<'s, TimeS>,
        most: i128,
    ) -> Result<Sx<'s, BoolS>, Unknown> {
        todo!()
    }

    /// [`Engine::within`] with `most` a bound in time, whole in `unit`: `later − earlier ≤
    /// most`, where each time point's difference counts in `unit`s.
    ///
    /// # Errors
    /// `most` is not whole in `unit`, or a number is out of range.
    pub fn within_in(
        &mut self,
        unit: TimeUnit,
        (earlier, later): (Sx<'s, TimeS>, Sx<'s, TimeS>),
        most: Rational,
    ) -> Result<Sx<'s, BoolS>, Unknown> {
        todo!()
    }
}

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The term the store built, with its sort.
    fn made(&self, id: TermId) -> Made {
        todo!()
    }

    /// `a` plus `k` times `b`, a handle like `a`.
    fn summed<N: Operand<'s>>(&mut self, a: N, b: N, k: Rational) -> Result<N, Unknown> {
        todo!()
    }

    /// `k` times `a`, a handle like `a`.
    fn scaled<N: Operand<'s>>(&mut self, k: Rational, a: N) -> Result<N, Unknown> {
        todo!()
    }
}

/// Result of [`Engine::seq_count`]: element-scoped givens and the integer count term.
pub struct SeqCounted<'s, R> {
    /// Core givens (`∀ x ∈ members(list) · core_given`).
    pub core_given: Sx<'s, BoolS>,
    /// Deferrable nested givens (`∀ x ∈ members(list) · nested_given`).
    pub nested_given: Sx<'s, BoolS>,
    /// Integer count of elements of `list` satisfying `pred`.
    pub count: Sx<'s, IntS>,
    /// Extra value returned by the predicate builder.
    pub rest: R,
}

/// Result of [`Engine::set_filter`]: element-scoped givens, filter axioms, and filtered set.
pub struct SetFiltered<'s, R> {
    /// Core givens (`∀ x ∈ set · core_given`).
    pub core_given: Sx<'s, BoolS>,
    /// Deferrable nested givens (`∀ x ∈ set · nested_given`).
    pub nested_given: Sx<'s, BoolS>,
    /// Subset inclusion axiom (`∀ x ∈ filtered · x ∈ set`).
    pub within: Sx<'s, BoolS>,
    /// Exactness axiom (`∀ x ∈ set · (x ∈ filtered ⇔ pred(x))`).
    pub exact: Sx<'s, BoolS>,
    /// Filtered subset `{ x ∈ set | pred(x) }`.
    pub filtered: Sx<'s, SetS>,
    /// Extra value returned by the predicate builder.
    pub rest: R,
}

/// The terms of finite sets: membership, bodies over every member, and
/// size.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// Whether any binder is currently open in this engine.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        todo!()
    }
    /// The one sort of the finite sets of members of `member`.
    pub fn set_sort(&mut self, member: Sort<'s>) -> SetSort<'s> {
        todo!()
    }

    /// That the term is a member of the set.
    ///
    /// # Errors
    /// The term is not of the set's member sort.
    pub fn member(&mut self, member: Term<'s>, set: Sx<'s, SetS>) -> Result<Sx<'s, BoolS>, Error> {
        todo!()
    }

    /// That the body holds of every member. `body` builds it once, with the
    /// member bound, and fails as it fails. A term that reads the member
    /// and is kept past the body is refused where [`Engine::closed`] reads
    /// it, and so is a truth made closed inside the body:
    ///
    /// ```
    /// use fair_solve::{Engine, Error, Sort};
    /// Engine::<u8>::with(|e, _| {
    ///     let ints = e.set_sort(Sort::INT);
    ///     let pool = e.var(ints, 0);
    ///     let mut kept = None;
    ///     let built = Engine::every(e, pool, |e, member| {
    ///         kept = Some(e.member(member, pool)?);
    ///         let inside = kept.unwrap();
    ///         assert!(e.closed(inside).is_err());
    ///         Ok::<_, Error>(inside)
    ///     });
    ///     assert!(built.is_ok());
    ///     assert!(e.closed(kept.unwrap()).is_err());
    /// });
    /// ```
    ///
    /// # Errors
    /// What `body` fails with.
    pub fn every<H, E, F>(holder: &mut H, set: Sx<'s, SetS>, body: F) -> Result<Sx<'s, BoolS>, E>
    where
        H: Builds<'s, K>,
        F: FnOnce(&mut H, Term<'s>) -> Result<Sx<'s, BoolS>, E>,
    {
        todo!()
    }

    /// That each of the `N` bodies `body` builds, once and with one member
    /// bound, holds of every member: one truth for each body. What else
    /// `body` gives back is `R`; it fails as `body` fails. A truth of the body that
    /// reads a variable bound deeper than this binder is refused where
    /// [`Engine::closed`] reads it.
    ///
    /// # Errors
    /// What `body` fails with.
    pub fn every_each<H, const N: usize, R, E, F>(
        holder: &mut H,
        set: Sx<'s, SetS>,
        body: F,
    ) -> Result<([Sx<'s, BoolS>; N], R), E>
    where
        H: Builds<'s, K>,
        F: FnOnce(&mut H, Term<'s>) -> Result<([Sx<'s, BoolS>; N], R), E>,
    {
        todo!()
    }

    /// Registers a closed ground `set` as the sort-universe of all values of its
    /// member sort satisfying `given ∧ holds`, returning `[∀ x ∈ set · given, ∀ x ∈ set · holds]`.
    ///
    /// # Errors
    /// Returns any error produced by `body`.
    pub fn sort_universe<H, R, E, F>(
        holder: &mut H,
        set: Sx<'s, SetS>,
        body: F,
    ) -> Result<([Sx<'s, BoolS>; 2], R), E>
    where
        H: Builds<'s, K>,
        F: FnOnce(&mut H, Term<'s>) -> Result<([Sx<'s, BoolS>; 2], R), E>,
    {
        todo!()
    }

    /// Counts elements of `list` satisfying the predicate built by `body`.
    ///
    /// `body` receives the bound element variable of `list`'s element sort and
    /// returns `([core_given, nested_given, pred], rest)`. `pred` must depend
    /// only on that element variable (no outer bound variables), so equal
    /// sequences share one canonical count symbol and algebraic sequence laws
    /// apply directly.
    ///
    /// # Errors
    /// Returns [`Error::UNBOUND`] when called inside an open binder or when
    /// `pred` captures an outer bound variable, or any error produced by `body`.
    pub fn seq_count<H, R, E, F>(
        holder: &mut H,
        list: Sx<'s, SeqS>,
        body: F,
    ) -> Result<SeqCounted<'s, R>, E>
    where
        H: Builds<'s, K>,
        E: From<Error>,
        F: FnOnce(&mut H, Term<'s>) -> Result<([Sx<'s, BoolS>; 3], R), E>,
    {
        todo!()
    }

    /// Builds a congruent filtered subset `filter_fn(set) = { x ∈ set | pred(x) }`
    /// keyed canonically by `(set_sort, var, pred)`.
    ///
    /// # Errors
    /// Returns [`Error::UNBOUND`] when called inside an open binder or when
    /// `pred` captures an outer bound variable, or any error produced by `body`.
    pub fn set_filter<H, R, E, F>(
        holder: &mut H,
        set: Sx<'s, SetS>,
        body: F,
    ) -> Result<SetFiltered<'s, R>, E>
    where
        H: Builds<'s, K>,
        E: From<Error>,
        F: FnOnce(&mut H, Term<'s>) -> Result<([Sx<'s, BoolS>; 3], R), E>,
    {
        todo!()
    }

    /// The count of the collection's members: a sequence's length or a
    /// set's size.
    pub fn count(&mut self, of: Collection<'s>) -> Sx<'s, IntS> {
        todo!()
    }

    /// The set of the collection's members: the set itself, or a
    /// sequence's elements.
    pub fn member_set(&mut self, of: Collection<'s>) -> Sx<'s, SetS> {
        todo!()
    }

    /// The count of the set's members.
    pub fn size(&mut self, set: Sx<'s, SetS>) -> Sx<'s, IntS> {
        todo!()
    }

    /// The members of either of two sets of one sort.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn union(&mut self, a: Sx<'s, SetS>, b: Sx<'s, SetS>) -> Result<Sx<'s, SetS>, Error> {
        todo!()
    }

    /// The members of both of two sets of one sort.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn inter(&mut self, a: Sx<'s, SetS>, b: Sx<'s, SetS>) -> Result<Sx<'s, SetS>, Error> {
        todo!()
    }

    /// The members of `a` that are not of `b`.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn without(&mut self, a: Sx<'s, SetS>, b: Sx<'s, SetS>) -> Result<Sx<'s, SetS>, Error> {
        todo!()
    }

    /// The set of the sort with exactly the members written.
    ///
    /// # Errors
    /// A member is not of the sort's member sort.
    pub fn set_of(
        &mut self,
        sort: SetSort<'s>,
        members: &[Term<'s>],
    ) -> Result<Sx<'s, SetS>, Error> {
        todo!()
    }

    /// The written members of `set`, when `set` is a literal set term.
    #[must_use]
    pub fn set_items(&self, set: Sx<'s, SetS>) -> Option<Vec<Term<'s>>> {
        todo!()
    }

    /// The ints from `low` to `high`, both included.
    pub fn range(&mut self, low: Sx<'s, IntS>, high: Sx<'s, IntS>) -> Sx<'s, SetS> {
        todo!()
    }
}

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The set `how` makes of two sets of one sort.
    fn combined(
        &mut self,
        how: Combine,
        a: Sx<'s, SetS>,
        b: Sx<'s, SetS>,
    ) -> Result<Sx<'s, SetS>, Error> {
        todo!()
    }

    /// That two terms of a sort with more than one form are of one sort.
    fn same_sort<S: SortTag>(a: Sx<'s, S>, b: Sx<'s, S>) -> Result<(), Error> {
        todo!()
    }

    /// The term, where it stands where the sort `want` is asked.
    fn fitting(&self, term: Term<'s>, want: held::Sort) -> Result<TermId, Error> {
        todo!()
    }

    /// The terms, each where it stands where the sort `want` is asked.
    fn of_sort(&self, terms: &[Term<'s>], want: held::Sort) -> Result<Vec<TermId>, Error> {
        todo!()
    }

    /// The sequence operation on terms whose handles' types are the sorts
    /// it takes, `a` first.
    fn seq(&mut self, op: SeqOp, a: Sx<'s, SeqS>, rest: &[TermId]) -> TermId {
        todo!()
    }

    /// The sequence operation on `a` and an element `x`, of the sequence's
    /// element sort.
    fn with_element(
        &mut self,
        op: SeqOp,
        a: Sx<'s, SeqS>,
        before: &[TermId],
        x: Term<'s>,
    ) -> Result<Sx<'s, SeqS>, Error> {
        todo!()
    }
}

/// The terms of sequences: lists of a member sort, and texts, which are
/// sequences of chars. A place is an int counted from 0.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The one sort of the sequences of `member`.
    pub fn seq_sort(&mut self, member: Sort<'s>) -> SeqSort<'s> {
        todo!()
    }

    /// The one sort of texts: the sequences of chars.
    pub fn text_sort(&mut self) -> SeqSort<'s> {
        todo!()
    }

    /// The sequence of the sort with the elements written, in order.
    ///
    /// # Errors
    /// An element is not of the sort's member sort.
    pub fn list(
        &mut self,
        sort: SeqSort<'s>,
        elements: &[Term<'s>],
    ) -> Result<Sx<'s, SeqS>, Error> {
        todo!()
    }

    /// The written elements of `seq`, when `seq` is a literal list term.
    #[must_use]
    pub fn seq_items(&self, seq: Sx<'s, SeqS>) -> Option<Vec<Term<'s>>> {
        todo!()
    }

    /// The text written.
    pub fn text(&mut self, text: &str) -> Sx<'s, SeqS> {
        todo!()
    }

    /// The text of `n` in base ten: its digits, after a `-` where it is
    /// below 0, as the decimal theory states it.
    pub fn decimal(&mut self, n: Sx<'s, IntS>) -> Sx<'s, SeqS> {
        todo!()
    }

    /// The char written.
    pub fn char(&mut self, c: char) -> Term<'s> {
        todo!()
    }

    /// `a`'s elements, then `b`'s.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn join(&mut self, a: Sx<'s, SeqS>, b: Sx<'s, SeqS>) -> Result<Sx<'s, SeqS>, Error> {
        todo!()
    }

    /// The count of the sequence's elements.
    pub fn length(&mut self, a: Sx<'s, SeqS>) -> Sx<'s, IntS> {
        todo!()
    }

    /// The element at the place, and a value of its sort no fact names
    /// where the place is not within the sequence.
    pub fn at(&mut self, a: Sx<'s, SeqS>, place: Sx<'s, IntS>) -> Term<'s> {
        todo!()
    }

    /// The first `n` elements, all where it has fewer.
    pub fn take(&mut self, a: Sx<'s, SeqS>, n: Sx<'s, IntS>) -> Sx<'s, SeqS> {
        todo!()
    }

    /// The sequence without its first `n` elements.
    pub fn drop(&mut self, a: Sx<'s, SeqS>, n: Sx<'s, IntS>) -> Sx<'s, SeqS> {
        todo!()
    }

    /// The sequence with `x` in place of the element at the place, and
    /// the sequence itself where the place is not within it.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn replace_at(
        &mut self,
        a: Sx<'s, SeqS>,
        place: Sx<'s, IntS>,
        x: Term<'s>,
    ) -> Result<Sx<'s, SeqS>, Error> {
        todo!()
    }

    /// The sequence with `x` put at the place, so the elements from it on
    /// move one place later: first where the place is below 0, last where
    /// it is past the end.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn insert_at(
        &mut self,
        a: Sx<'s, SeqS>,
        place: Sx<'s, IntS>,
        x: Term<'s>,
    ) -> Result<Sx<'s, SeqS>, Error> {
        todo!()
    }

    /// The set of the sequence's elements.
    pub fn members(&mut self, a: Sx<'s, SeqS>) -> Sx<'s, SetS> {
        todo!()
    }

    /// The elements of each sequence in `lists`, in order.
    ///
    /// # Errors
    /// `lists` is not a sequence of sequences.
    pub fn flatten(&mut self, lists: Sx<'s, SeqS>) -> Result<Sx<'s, SeqS>, Error> {
        todo!()
    }

    /// The first place of `x` in the sequence, and -1 where it has none.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn index(&mut self, a: Sx<'s, SeqS>, x: Term<'s>) -> Result<Sx<'s, IntS>, Error> {
        todo!()
    }

    /// The last place of `x` in the sequence, and -1 where it has none.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn last_index(&mut self, a: Sx<'s, SeqS>, x: Term<'s>) -> Result<Sx<'s, IntS>, Error> {
        todo!()
    }

    /// The sequence without its trailing `x` elements.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn trim_end(&mut self, a: Sx<'s, SeqS>, x: Term<'s>) -> Result<Sx<'s, SeqS>, Error> {
        todo!()
    }

    /// That `b`'s elements stand in `a`, in a row.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn contains(&mut self, a: Sx<'s, SeqS>, b: Sx<'s, SeqS>) -> Result<Sx<'s, BoolS>, Error> {
        todo!()
    }

    /// That `a` starts with `b`'s elements.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn starts_with(
        &mut self,
        a: Sx<'s, SeqS>,
        b: Sx<'s, SeqS>,
    ) -> Result<Sx<'s, BoolS>, NotBuilt> {
        todo!()
    }

    /// That `a` ends with `b`'s elements.
    ///
    /// # Errors
    /// The two are of two sorts, or a number is out of range.
    pub fn ends_with(
        &mut self,
        a: Sx<'s, SeqS>,
        b: Sx<'s, SeqS>,
    ) -> Result<Sx<'s, BoolS>, NotBuilt> {
        todo!()
    }
}

/// The terms of finite maps: a map is its keys and the value it holds
/// under each.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The one sort of the maps of `key` to `value`.
    pub fn map_sort(&mut self, key: Sort<'s>, value: Sort<'s>) -> MapSort<'s> {
        todo!()
    }

    /// The map of the sort with no key.
    pub fn empty_map(&mut self, sort: MapSort<'s>) -> Sx<'s, MapS> {
        todo!()
    }

    /// The set of the map's keys.
    pub fn keys(&mut self, map: Sx<'s, MapS>) -> Sx<'s, SetS> {
        todo!()
    }

    /// What the map holds under the key, and a value of its sort no fact
    /// names where the key is none of its keys.
    ///
    /// # Errors
    /// The key is not of the map's key sort.
    pub fn get(&mut self, map: Sx<'s, MapS>, key: Term<'s>) -> Result<Term<'s>, Error> {
        todo!()
    }
}

/// The terms of laws: quantified bodies, instantiated by the search.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The law whose body `body` builds once, with one variable of each of
    /// `sorts` bound. The law holds
    /// at every sort of each of the opaque sorts `params`: the search
    /// states an instance at the sorts of the terms its trigger matched,
    /// and `unfolds` says which instances a model needs. What else `body`
    /// gives back is `R`; it fails as `body` fails. A truth of the body that
    /// reads a variable bound deeper than the law's is refused where
    /// [`Engine::closed`] reads it.
    ///
    /// # Errors
    /// What `body` fails with.
    pub fn law<H, R, E, F>(
        holder: &mut H,
        params: &[AnySort<'s>],
        unfolds: Unfolds,
        sorts: &[Sort<'s>],
        body: F,
    ) -> Result<(Sx<'s, BoolS>, R), E>
    where
        H: Builds<'s, K>,
        F: FnOnce(&mut H, &[Term<'s>]) -> Result<(Stated<'s>, R), E>,
    {
        todo!()
    }
}

/// A solver: it answers whether a goal follows from what it is given, by
/// the right to ask it that [`Engine::with`] gave, and reads the model a
/// refuted goal comes with.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// `truth` as one a question may be asked of.
    ///
    /// # Errors
    /// [`Error::UNBOUND`] where a binder is open, or where `truth` reads a
    /// variable no binder binds.
    pub fn closed(&self, truth: Sx<'s, BoolS>) -> Result<Closed<'s>, Error> {
        todo!()
    }

    /// Enables per-search telemetry collection on this engine.
    pub fn enable_profiling(&mut self) {
        todo!()
    }

    /// Takes all search telemetry accumulated since the last call.
    pub fn take_search_stats(&mut self) -> Vec<crate::SearchStats> {
        todo!()
    }

    /// Compact trace captured when the most recent search ended unanswered.
    #[must_use]
    pub fn last_halted(&self) -> Option<&crate::SearchTrace> {
        todo!()
    }

    /// Total number of interned terms in this engine's store.
    #[must_use]
    pub fn store_terms(&self) -> usize {
        todo!()
    }

    /// Whether `goal` holds wherever `given` holds, with each function the
    /// caller computes held at the value `computes` gives. A goal that is
    /// refuted comes with a model in which every term of `given` evaluates
    /// to true and the goal to false. To ask whether something can hold,
    /// ask for its negation: refuted means it can. A question whose models
    /// keep giving a computed function other values past the rounds it may
    /// take is unknown, naming it.
    pub fn prove(
        &mut self,
        asks: &Asks<'s>,
        given: &[Closed<'s>],
        goal: Closed<'s>,
        computes: &mut dyn Computes<'s>,
    ) -> Answer<Model<'s>> {
        todo!()
    }

    /// As [`Self::prove`], scaling the search work budget down by `part.max(1)`
    /// for speculative lightweight passes while keeping both `Owing::Read` and
    /// `Owing::Every` active.
    pub fn prove_part(
        &mut self,
        _: &Asks<'s>,
        given: &[Closed<'s>],
        goal: Closed<'s>,
        computes: &mut dyn Computes<'s>,
        part: u64,
    ) -> Answer<Model<'s>> {
        todo!()
    }

    /// One-shot query bounded by `budget` work units, returning the answer and
    /// remaining work units.
    pub fn prove_budget(
        &mut self,
        _: &Asks<'s>,
        given: &[Closed<'s>],
        goal: Closed<'s>,
        computes: &mut dyn Computes<'s>,
        budget: u64,
    ) -> (Answer<Model<'s>>, u64) {
        todo!()
    }

    /// Opens an incremental solver session for `goal` with initial `given`
    /// terms and a shared `budget` of work units.
    ///
    /// # Errors
    /// A number left the range, or the work budget ran out, while lowering
    /// `given` or `goal`.
    pub fn question(
        &mut self,
        _: &Asks<'s>,
        given: &[Closed<'s>],
        goal: Closed<'s>,
        budget: u64,
    ) -> Result<Question<'s>, Unanswered> {
        todo!()
    }
}

/// The part of a check's work its own search of every given may spend: one
/// in this many.
const WHOLE_PART: u64 = 4;

impl<'s> Question<'s> {
    /// Adds closed givens incrementally to this live solver session.
    ///
    /// # Errors
    /// A number left the range, or the work budget ran out, while lowering
    /// the added givens.
    pub fn add_givens<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        given: &[Closed<'s>],
    ) -> Result<(), Unanswered> {
        todo!()
    }

    /// Checks the current incremental session for at most `step_cap` work units
    /// (bounded by remaining shared budget). What its own search does not
    /// answer in the first part of that work is asked of few of the givens
    /// with the rest.
    pub fn check<K: Clone + Eq + Hash>(
        &mut self,
        engine: &mut Engine<'s, K>,
        computes: &mut dyn Computes<'s>,
        step_cap: Option<u64>,
    ) -> Answer<Model<'s>> {
        todo!()
    }
}

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The value of the term in the model. A value of a data sort is whole,
    /// its variant and fields, through sets, sequences and maps. A variable
    /// no fact reads has a value of its sort, and so has a term built after
    /// the model was made. The model is one this engine gave:
    ///
    /// ```compile_fail
    /// use fair_solve::{Answer, Engine};
    /// Engine::<u8>::with(|one, asks| {
    ///     let never = one.truth(false);
    ///     let never = one.closed(never).unwrap();
    ///     let Answer::Refuted(model) = one.prove(&asks, &[], never, &mut ()) else {
    ///         return;
    ///     };
    ///     Engine::<u8>::with(|other, _| {
    ///         let never = other.truth(false);
    ///         other.read(&model, never).is_ok()
    ///     });
    /// });
    /// ```
    ///
    /// # Errors
    /// A number is out of range, or the solver's
    /// own fault. No other error is a model's.
    pub fn value(&self, model: &Model<'s>, term: Term<'s>) -> Result<Value, Unanswered> {
        todo!()
    }

    /// The value of the term in the model, as its sort holds one.
    ///
    /// # Errors
    /// A number is out of range, or the solver's
    /// own fault, such as a value of another sort.
    pub fn read<S: SortTag>(
        &self,
        model: &Model<'s>,
        a: Sx<'s, S>,
    ) -> Result<S::Value, Unanswered> {
        todo!()
    }

    /// The truths with each variable whose key `put` picks put as the value the
    /// model gives it. One whose value no term writes stays a variable.
    ///
    /// # Errors
    /// A number is out of range, or the solver's
    /// own fault.
    pub fn at_values(
        &mut self,
        model: &Model<'s>,
        truths: &[Sx<'s, BoolS>],
        put: &dyn Fn(&K) -> bool,
    ) -> Result<Vec<Sx<'s, BoolS>>, Unanswered> {
        todo!()
    }

    /// What the model gives each of the terms, as a [`Diagram`].
    ///
    /// # Errors
    /// A number is out of range, or the solver's
    /// own fault.
    pub fn diagram(
        &mut self,
        model: &Model<'s>,
        terms: &[Term<'s>],
    ) -> Result<Diagram<'s>, Unanswered> {
        todo!()
    }
}
