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
use crate::store::node::{ConstantValue, Unfolds};
use crate::store::sort::sealed::{At, Made, SortKind};
use crate::store::sort::{
    AnyS, AnySort, BoolS, Collection, Family, FinS, FinSort, FinValue, FnSym, IntS, MapS, MapSort,
    Number, Operand, SeqS, SeqSort, SetS, SetSort, Sort, SortForm, SortTag, Sorted, Sx, TermId,
    TimeS, held,
};
use crate::store::term::{SetImage, Telling};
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
        let unit = bounds.into_iter().try_fold(1_i128, |unit, bound| {
            let denom = NonZeroU128::new(bound.denom().unsigned_abs())?;
            let common = i128::try_from(gcd(unit.unsigned_abs(), denom).get()).ok()?;
            unit.checked_mul(bound.denom() / common)
        });
        unit.map(TimeUnit).ok_or(OutOfRange)
    }

    /// `bound` in units, where it is whole in them.
    fn whole(self, bound: Rational) -> Result<i128, OutOfRange> {
        if self.0 % bound.denom() != 0 {
            return Err(OutOfRange);
        }
        let whole = bound.numer().checked_mul(self.0 / bound.denom());
        whole.ok_or(OutOfRange)
    }
}

/// What holds an engine, so a binder's body gets back the whole of it.
pub trait Builds<'s, K> {
    /// The engine this value holds.
    fn engine(&mut self) -> &mut Engine<'s, K>;
}

impl<'s, K> Builds<'s, K> for Engine<'s, K> {
    fn engine(&mut self) -> &mut Engine<'s, K> {
        self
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
    fn again(&mut self) {}
}

/// Computes nothing.
impl Computes<'_> for () {
    fn compute(&mut self, _: FnSym<'_>, _: &[Value]) -> Option<Value> {
        None
    }
}

/// The caller's computation, as the engine holds its functions.
pub(crate) struct Caller<'c, 's>(pub(crate) &'c mut dyn Computes<'s>);

impl Computing for Caller<'_, '_> {
    fn compute(&mut self, f: held::FnSym, args: &[Value]) -> Option<Value> {
        self.0.compute(f, args)
    }

    fn again(&mut self) {
        self.0.again();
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

/// What a model gives some terms, as facts: another model gives the facts
/// exactly where no theory tells its values of the terms from this one's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagram<'s> {
    /// What each term is, written out. An opaque value is named by the first
    /// term that gives it, or by a member some set has, and no two names are one.
    /// A map is its keys and what it holds under each, and a time point is the two
    /// gaps against the first that fix each difference.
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
        sort.handle(At(self.store.var(sort.sort().held(), key)))
    }

    /// True or false.
    pub fn truth(&mut self, holds: bool) -> Sx<'s, BoolS> {
        Sx::new(self.store.konst(holds))
    }

    /// Constant boolean value of `t` if it folded to `true` or `false`.
    #[must_use]
    pub fn const_truth(&self, t: Sx<'s, BoolS>) -> Option<bool> {
        self.store.truth_of(t.id())
    }

    /// Whether `t` is a top-level structural constructor (data `Make`, listed set, or listed sequence).
    #[must_use]
    pub fn is_constructed(&self, t: Term<'s>) -> bool {
        self.store.is_constructed(t.id())
    }

    /// Whether `t` is a small pure structural DAG without quantifiers, conditionals, or function calls.
    #[must_use]
    pub fn is_pure_structural(&self, t: Term<'s>) -> bool {
        self.store.is_pure_structural(t.id())
    }

    /// Whether `t` contains any `Every` or `Forall` subterm.
    #[must_use]
    pub fn has_quantifier(&self, t: Sx<'s, BoolS>) -> bool {
        self.store.has_quantifier(t.id())
    }

    /// Flattened top-level conjuncts of `t`.
    #[must_use]
    pub fn conjuncts(&self, t: Sx<'s, BoolS>) -> Vec<Sx<'s, BoolS>> {
        self.store
            .conjuncts(t.id())
            .into_iter()
            .map(Sx::new)
            .collect()
    }

    /// Notes that each part of `holds` states what the application `app` is, so that a
    /// statement over a type is told of a value where that application of it is.
    pub fn note_definition(&mut self, app: Term<'s>, holds: Sx<'s, BoolS>) {
        self.store.note_definition(app.id(), holds.id());
    }

    /// The negation.
    pub fn not(&mut self, a: Sx<'s, BoolS>) -> Sx<'s, BoolS> {
        Sx::new(self.store.not(a.id()))
    }

    /// The conjunction.
    pub fn and(&mut self, parts: &[Sx<'s, BoolS>]) -> Sx<'s, BoolS> {
        Sx::new(self.store.and(parts.iter().map(|p| p.id())))
    }

    /// The disjunction.
    pub fn or(&mut self, parts: &[Sx<'s, BoolS>]) -> Sx<'s, BoolS> {
        Sx::new(self.store.or(parts.iter().map(|p| p.id())))
    }

    /// `a` only where `b`.
    pub fn implies(&mut self, a: Sx<'s, BoolS>, b: Sx<'s, BoolS>) -> Sx<'s, BoolS> {
        Sx::new(self.store.implies(a.id(), b.id()))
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
        let (a, b) = (a.into().id(), b.into().id());
        if !self.store.sort(a).meets(self.store.sort(b)) {
            return Err(Error::WRONG_SORT.into());
        }
        Ok(Sx::new(self.store.same(a, b)?))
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
        let (a, b) = (then.into().id(), other.into().id());
        if !self.store.sort(a).meets(self.store.sort(b)) {
            return Err(Error::WRONG_SORT);
        }
        let id = self.store.ite(cond.id(), a, b);
        Ok(then.like(self.made(id)))
    }

    /// The term, where it stands where `sort` is asked: of that sort, or an
    /// int where a rational is asked. It stays a term of its own sort.
    ///
    /// # Errors
    /// The term does not stand where `sort` is asked.
    pub fn fit(&self, term: Term<'s>, sort: Sort<'s>) -> Result<Term<'s>, Error> {
        if self.store.sort(term.id()).fits(sort.held()) {
            Ok(term)
        } else {
            Err(Error::WRONG_SORT)
        }
    }

    /// The keys of the variables the terms read, each once, through every
    /// part, a law's body included.
    #[must_use]
    pub fn reads(&self, terms: &[Term<'s>]) -> Vec<&K> {
        let ids: Vec<_> = terms.iter().map(|t| t.id()).collect();
        self.store.reads(&ids)
    }

    /// The variables the terms are built of whose key `input` holds of, and
    /// each application they are built of that reads such variables alone
    /// and no variable a binder binds, each once.
    pub fn inputs(&self, terms: &[Term<'s>], input: &dyn Fn(&K) -> bool) -> Vec<Term<'s>> {
        let ids: Vec<_> = terms.iter().map(|t| t.id()).collect();
        (self.store.inputs(&ids, input).into_iter())
            .map(|id| Term::of(id, self.store.sort(id)))
            .collect()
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
        FinSort::new(self.store.fresh_sort(), size)
    }

    /// The value as a term.
    pub fn fin(&mut self, value: FinValue<'s>) -> Sx<'s, FinS> {
        let value = value.held();
        Sx::of(self.store.value(value), value.sort)
    }

    /// That the term has the value.
    ///
    /// # Errors
    /// The value is of another sort.
    pub fn is(&mut self, a: Sx<'s, FinS>, value: FinValue<'s>) -> Result<Sx<'s, BoolS>, Error> {
        let value = value.held();
        if self.store.sort(a.id()) != Sort::from(value.sort) {
            return Err(Error::WRONG_SORT);
        }
        Ok(Sx::new(self.store.is(a.id(), value)))
    }
}

/// The terms of equality: opaque sorts and uninterpreted functions.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// An opaque sort, unlike every other.
    pub fn opaque_sort(&mut self) -> AnySort<'s> {
        AnySort::new(self.store.fresh_sort())
    }

    /// A family of functions, unlike every other.
    pub fn family(&mut self) -> Family<'s> {
        Family::new(self.store.family().0)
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
        let takes: Vec<held::Sort> = takes.iter().map(|sort| sort.held()).collect();
        let made = (self.store).function_at(family.held(), &takes, result.sort().held());
        FnSym::new(made.at, result)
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
        let args: Vec<TermId> = args.iter().map(|a| a.id()).collect();
        let id = self.store.apply(f.held(), &args)?;
        Ok(f.result().handle(At(id)))
    }

    /// Makes `f` a function whose value at any argument values the caller
    /// computes: a question asked with [`Engine::prove`] holds each
    /// application of it at the value the caller computes at its
    /// arguments' values, where it computes one and a term writes it out.
    pub fn computed(&mut self, f: FnSym<'s>) {
        self.store.compute(f.held());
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
        let Some(applied) = self.store.app(app.id()) else {
            return Err(Error::NOT_APPLIED);
        };
        if !matches!(applied.head(), crate::store::head::Symbol::Fn(_)) {
            return Err(Error::NOT_APPLIED);
        }
        if self.store.reads_bound([app.id()]) {
            return Err(Error::UNBOUND);
        }
        self.store.hold_back(app.id(), defines.0.id());
        Ok(())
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
        self.store.declare(sort.held(), data.held())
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
        let params: Vec<_> = params.iter().map(|p| p.held()).collect();
        Ok(AnySort::new(self.store.data_family(key, &params)?.0))
    }

    /// Sets `sort` apart from each parameter that [`Engine::keep_apart`] names:
    /// where it is a family's at its parameters, every sort of the family.
    pub fn set_apart(&mut self, sort: AnySort<'s>) {
        self.store.set_apart(sort.held());
    }

    /// Has the parameter `param` of a law stand for no sort set apart: what the
    /// law says of it may be false there.
    pub fn keep_apart(&mut self, param: AnySort<'s>) {
        self.store.keep_apart(param.held());
    }

    /// Marks the family whose sort at its parameters is `family` as one whose sorts hold each
    /// value of each sort they are at, as an optional and a sum do.
    pub fn set_union(&mut self, family: AnySort<'s>) {
        self.store.set_union(family.held());
    }

    /// Has the parameter `param` of a law stand for no sort that may share a value with `sort`,
    /// or for no sort where there is none: what the law says of it may be false there.
    pub fn tell_apart(&mut self, param: AnySort<'s>, sort: Option<Sort<'s>>) {
        self.store.tell_apart(param.held(), sort.map(Sort::held));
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
        let parts: Vec<_> = parts.iter().map(|p| p.held()).collect();
        Ok(AnySort::new(self.store.data_at(family.held(), &parts)?.0))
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
        let fields: Vec<_> = fields.iter().map(|t| t.id()).collect();
        let made = self.store.make(sort.held(), variant, &fields)?;
        Ok(Sx::of(made, sort.held()))
    }

    /// The variant index and field terms of a constructed data value, if `t`
    /// was built by [`Engine::make`].
    #[must_use]
    pub fn made_fields(&self, t: Term<'s>) -> Option<(usize, Vec<Term<'s>>)> {
        let app = self.store.app(t.id())?;
        let crate::store::head::Symbol::Make(head) = app.head() else {
            return None;
        };
        let fields = app
            .args()
            .iter()
            .map(|&id| Term::of(id, self.store.sort(id)))
            .collect();
        Some((head.place, fields))
    }
}

/// The terms of linear arithmetic over ints and rationals.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The int.
    pub fn int(&mut self, n: i128) -> Sx<'s, IntS> {
        Sx::new(self.store.int(n))
    }

    /// The rational, an int where it has no fraction.
    pub fn rat(&mut self, q: Rational) -> Number<'s> {
        let made = self.store.number(Linear::constant(q));
        made.sort.number(made.id)
    }

    /// The sum, at the sort the two meet at.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn add<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<N, Unknown> {
        self.summed(a, b, Rational::from(1))
    }

    /// `a` less `b`, at the sort the two meet at.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn sub<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<N, Unknown> {
        self.summed(a, b, Rational::from(-1))
    }

    /// `k` times the term.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn scale<N: Operand<'s>>(&mut self, k: i128, a: N) -> Result<N, Unknown> {
        self.scaled(Rational::from(k), a)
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
        Ok(a.numbered(self.store.product(a.at().0, b.at().0)?))
    }

    /// `a ≤ b`.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn le<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<Sx<'s, BoolS>, Unknown> {
        Ok(Sx::new(self.store.at_most(a.at().0, b.at().0)?))
    }

    /// `a < b`.
    ///
    /// # Errors
    /// A number is out of range.
    pub fn lt<N: Operand<'s>>(&mut self, a: N, b: N) -> Result<Sx<'s, BoolS>, Unknown> {
        Ok(Sx::new(self.store.below(a.at().0, b.at().0)?))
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
        Ok(Sx::new(self.store.within(
            earlier.id(),
            later.id(),
            most,
        )?))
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
        self.within(earlier, later, unit.whole(most)?)
    }
}

impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The term the store built, with its sort.
    fn made(&self, id: TermId) -> Made {
        Made {
            id,
            sort: self.store.sort(id),
        }
    }

    /// `a` plus `k` times `b`, a handle like `a`.
    fn summed<N: Operand<'s>>(&mut self, a: N, b: N, k: Rational) -> Result<N, Unknown> {
        let (left, right) = (self.store.linear(a.at().0), self.store.linear(b.at().0));
        Ok(a.numbered(self.store.number(left.plus(&right, k)?)))
    }

    /// `k` times `a`, a handle like `a`.
    fn scaled<N: Operand<'s>>(&mut self, k: Rational, a: N) -> Result<N, Unknown> {
        let sum = self.store.linear(a.at().0).times(k)?;
        Ok(a.numbered(self.store.number(sum)))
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
    /// That the count is a function of the values `pred` reads from outside,
    /// so tests of one form that read equal values count alike.
    pub alike: Sx<'s, BoolS>,
    /// Extra value returned by the predicate builder.
    pub rest: R,
}

/// Result of [`Engine::sort_universe`]: the set, what each of its values is given and
/// meets, and what the body gave beside them.
pub type Universe<'s, R> = (Sx<'s, SetS>, [Sx<'s, BoolS>; 2], R);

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
        self.store.is_open()
    }
    /// The one sort of the finite sets of members of `member`.
    pub fn set_sort(&mut self, member: Sort<'s>) -> SetSort<'s> {
        SetSort::new(self.store.set_sort(member.held()).0)
    }

    /// That the term is a member of the set.
    ///
    /// # Errors
    /// The term is not of the set's member sort.
    pub fn member(&mut self, member: Term<'s>, set: Sx<'s, SetS>) -> Result<Sx<'s, BoolS>, Error> {
        Ok(Sx::new(self.store.member(
            set.sort(),
            member.id(),
            set.id(),
        )?))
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
        let ([holds], ()) = Self::every_each(holder, set, |holder, member| {
            body(holder, member).map(|holds| ([holds], ()))
        })?;
        Ok(holds)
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
        let engine = holder.engine();
        let of = engine.store.member_of(set.sort());
        let var = engine.store.open(of);
        let built = body(holder, Term::of(var, of));
        let engine = holder.engine();
        engine.store.close();
        let (bodies, rest) = built?;
        let each = bodies.map(|holds| Sx::new(engine.store.every(set.id(), var, holds.id())));
        Ok((each, rest))
    }

    /// The set of all values of the member sort of `set` that satisfy `given ∧ holds`, and
    /// `[∀ x ∈ set · given, ∀ x ∈ set · holds]`. It is `set`, or the set of an earlier call
    /// that asked the same of its values.
    ///
    /// # Errors
    /// Returns any error produced by `body`, and one of the engine where a number of
    /// `body` is out of range.
    pub fn sort_universe<H, R, E, F>(
        holder: &mut H,
        set: Sx<'s, SetS>,
        body: F,
    ) -> Result<Universe<'s, R>, E>
    where
        H: Builds<'s, K>,
        E: From<OutOfRange>,
        F: FnOnce(&mut H, Term<'s>) -> Result<([Sx<'s, BoolS>; 2], R), E>,
    {
        let engine = holder.engine();
        let of = engine.store.member_of(set.sort());
        let var = engine.store.open(of);
        let built = body(holder, Term::of(var, of));
        let store = &mut *holder.engine().store;
        store.close();
        let ([given, holds], rest) = built?;
        let mut univ = crate::store::term::SortUniverse {
            set: set.id(),
            var,
            given: given.id(),
            holds: holds.id(),
        };
        let own = &store.get(var).free;
        let is_closed = [univ.given, univ.holds]
            .iter()
            .all(|&one| store.get(one).free.iter().all(|at| own.contains(at)));
        if is_closed && store.get(univ.set).free.is_empty() {
            univ = store.one_universe(univ)?;
        }
        let each = [univ.given, univ.holds];
        let each = each.map(|one| Sx::new(store.every(univ.set, univ.var, one)));
        Ok((Sx::of(univ.set, set.sort()), each, rest))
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
        E: From<Error> + From<OutOfRange>,
        F: FnOnce(&mut H, Term<'s>) -> Result<([Sx<'s, BoolS>; 3], R), E>,
    {
        let engine = holder.engine();
        if engine.store.is_open() {
            return Err(Error::UNBOUND.into());
        }
        let seq_sort = list.sort();
        let elem_sort = engine.store.element_of(seq_sort);
        let var = engine.store.open(elem_sort);
        let var_free = engine.store.get(var).free.clone();
        let built = body(holder, Term::of(var, elem_sort));
        let engine = holder.engine();
        engine.store.close();
        let ([core_given, nested_given, pred], rest) = built?;
        let core_trivial = engine.store.truth_of(core_given.id()) == Some(true);
        let nested_trivial = engine.store.truth_of(nested_given.id()) == Some(true);
        let (all_core, all_nested) = if core_trivial && nested_trivial {
            let yes = Sx::new(engine.store.konst(true));
            (yes, yes)
        } else {
            let members_sort = engine.store.set_sort(elem_sort);
            let members =
                engine
                    .store
                    .seq_built(seq_sort, SeqOp::Members(members_sort), &[list.id()]);
            let all_core = if core_trivial {
                Sx::new(engine.store.konst(true))
            } else {
                Sx::new(engine.store.every(members, var, core_given.id()))
            };
            let all_nested = if nested_trivial {
                Sx::new(engine.store.konst(true))
            } else {
                Sx::new(engine.store.every(members, var, nested_given.id()))
            };
            (all_core, all_nested)
        };
        let mut alike = Sx::new(engine.store.konst(true));
        let count = match engine.store.truth_of(pred.id()) {
            Some(true) => Sx::new(
                engine
                    .store
                    .seq_built(seq_sort, SeqOp::Length, &[list.id()]),
            ),
            Some(false) => Sx::new(engine.store.int(0)),
            None => {
                if !engine
                    .store
                    .get(pred.id())
                    .free
                    .iter()
                    .all(|f| var_free.contains(f))
                {
                    return Err(Error::UNBOUND.into());
                }
                let func = engine.store.seq_count_fn(seq_sort, var, pred.id());
                let app = engine.store.seq_count_apply(func, list.id());
                let body = (var, &[pred.id()][..]);
                let made = engine
                    .store
                    .made_through(list.id(), held::Sort::INT, body)?;
                alike = Sx::new(engine.store.same(app, made)?);
                Sx::new(app)
            }
        };
        Ok(SeqCounted {
            core_given: all_core,
            nested_given: all_nested,
            count,
            alike,
            rest,
        })
    }

    /// The collection of the sort `to` that `from`, whose members are of the sort
    /// `member`, maps to through `body`, with nothing stated of it: bodies of one form
    /// that read equal values from outside give one, over equal collections. `body`
    /// gives whether the member it is given is taken, and its value.
    ///
    /// # Errors
    /// [`Error::UNBOUND`] inside an open binder, or where the body reads the
    /// variable of one. A number of the body runs past what one holds. What `body`
    /// fails with.
    pub fn image_named<H, E, F>(
        holder: &mut H,
        (from, member): (Term<'s>, Sort<'s>),
        to: Sort<'s>,
        body: F,
    ) -> Result<Term<'s>, E>
    where
        H: Builds<'s, K>,
        E: From<Error> + From<OutOfRange>,
        F: FnOnce(&mut H, Term<'s>) -> Result<(Sx<'s, BoolS>, Term<'s>), E>,
    {
        let store = &mut *holder.engine().store;
        if store.is_open() {
            return Err(Error::UNBOUND.into());
        }
        let (member, to) = (member.held(), to.held());
        let var = store.open(member);
        let built = body(holder, Term::of(var, member));
        let store = &mut *holder.engine().store;
        store.close();
        let (taken, value) = built?;
        let body = [taken.id(), value.id()];
        let bound =
            |id: TermId| (store.get(id).free.iter()).all(|f| store.get(var).free.contains(f));
        if !body.into_iter().all(bound) {
            return Err(Error::UNBOUND.into());
        }
        let image = store.made_through(from.id(), to, (var, &body))?;
        Ok(Term::of(image, to))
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
        let engine = holder.engine();
        if engine.store.is_open() {
            return Err(Error::UNBOUND.into());
        }
        let set_sort = set.sort();
        let elem_sort = engine.store.member_of(set_sort);
        let var = engine.store.open(elem_sort);
        let var_free = engine.store.get(var).free.clone();
        let built = body(holder, Term::of(var, elem_sort));
        let engine = holder.engine();
        engine.store.close();
        let ([core_given, nested_given, pred], rest) = built?;
        let yes = Sx::new(engine.store.konst(true));
        let all_core = if engine.store.truth_of(core_given.id()) == Some(true) {
            yes
        } else {
            Sx::new(engine.store.every(set.id(), var, core_given.id()))
        };
        let all_nested = if engine.store.truth_of(nested_given.id()) == Some(true) {
            yes
        } else {
            Sx::new(engine.store.every(set.id(), var, nested_given.id()))
        };
        match engine.store.truth_of(pred.id()) {
            Some(true) => Ok(SetFiltered {
                core_given: all_core,
                nested_given: all_nested,
                within: yes,
                exact: yes,
                filtered: set,
                rest,
            }),
            Some(false) => {
                let empty = Sx::of(engine.store.set_op(SetOp::listed(set_sort), &[]), set_sort);
                Ok(SetFiltered {
                    core_given: all_core,
                    nested_given: all_nested,
                    within: yes,
                    exact: yes,
                    filtered: empty,
                    rest,
                })
            }
            None => {
                if !engine
                    .store
                    .get(pred.id())
                    .free
                    .iter()
                    .all(|f| var_free.contains(f))
                {
                    return Err(Error::UNBOUND.into());
                }
                let made = engine.store.kept((set_sort, set.id()), (var, pred.id()));
                Ok(SetFiltered {
                    core_given: all_core,
                    nested_given: all_nested,
                    within: Sx::new(made.within),
                    exact: Sx::new(made.exact),
                    filtered: Sx::of(made.members, set_sort),
                    rest,
                })
            }
        }
    }

    /// Notes that `back` states each member of `image` to be the value of a
    /// member of `from`, a value that reads no member of `image`, so the
    /// image is no larger than `from`. `takes` is the member as `back` binds
    /// it and what holds of it there, where not each member has a value: the
    /// image is no larger than the members it holds of. A set of an open
    /// binder is not noted.
    ///
    /// # Errors
    /// A number of what is said of the member runs past what one holds.
    pub fn image_of(
        &mut self,
        back: Sx<'s, BoolS>,
        (image, from): (Sx<'s, SetS>, Sx<'s, SetS>),
        takes: Option<(Term<'s>, Sx<'s, BoolS>)>,
    ) -> Result<(), OutOfRange> {
        let store = &mut *self.store;
        let (back, image, from) = (back.id(), image.id(), from.id());
        let open = [back, image, from].map(|t| !store.get(t).free.is_empty());
        if store.is_open() || open.contains(&true) {
            return Ok(());
        }
        let mut of_member = None;
        if let Some((member, taken)) = takes
            && store.truth_of(taken.id()).is_none()
        {
            let var = store.local(store.sort(member.id()), 1);
            let pred = store.subst(taken.id(), member.id(), var)?;
            if store.get(pred).free == store.get(var).free {
                of_member = Some((var, pred));
            }
        }
        store.note_image(SetImage {
            image,
            back,
            from,
            takes: of_member,
        });
        Ok(())
    }

    /// The count of the collection's members: a sequence's length or a
    /// set's size.
    pub fn count(&mut self, of: Collection<'s>) -> Sx<'s, IntS> {
        match of {
            Collection::Seq(list) => self.length(list),
            Collection::Set(set) => self.size(set),
        }
    }

    /// The set of the collection's members: the set itself, or a
    /// sequence's elements.
    pub fn member_set(&mut self, of: Collection<'s>) -> Sx<'s, SetS> {
        match of {
            Collection::Seq(list) => self.members(list),
            Collection::Set(set) => set,
        }
    }

    /// The count of the set's members.
    pub fn size(&mut self, set: Sx<'s, SetS>) -> Sx<'s, IntS> {
        Sx::new(self.store.size(set.id()))
    }

    /// The members of either of two sets of one sort.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn union(&mut self, a: Sx<'s, SetS>, b: Sx<'s, SetS>) -> Result<Sx<'s, SetS>, Error> {
        self.combined(Combine::Union, a, b)
    }

    /// The members of both of two sets of one sort.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn inter(&mut self, a: Sx<'s, SetS>, b: Sx<'s, SetS>) -> Result<Sx<'s, SetS>, Error> {
        self.combined(Combine::Inter, a, b)
    }

    /// The members of `a` that are not of `b`.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn without(&mut self, a: Sx<'s, SetS>, b: Sx<'s, SetS>) -> Result<Sx<'s, SetS>, Error> {
        self.combined(Combine::Without, a, b)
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
        let sort = sort.held();
        let ids = self.of_sort(members, self.store.member_of(sort))?;
        Ok(Sx::of(self.store.set_op(SetOp::listed(sort), &ids), sort))
    }

    /// The written members of `set`, when `set` is a literal set term.
    #[must_use]
    pub fn set_items(&self, set: Sx<'s, SetS>) -> Option<Vec<Term<'s>>> {
        let member_sort = self.store.member_of(set.sorted().held());
        let ids = self.store.written_set(set.id())?;
        Some(ids.iter().map(|id| Term::of(*id, member_sort)).collect())
    }

    /// The ints from `low` to `high`, both included.
    pub fn range(&mut self, low: Sx<'s, IntS>, high: Sx<'s, IntS>) -> Sx<'s, SetS> {
        let ints = self.store.set_sort(held::Sort::INT);
        let range = self
            .store
            .set_op(SetOp::range(ints), &[low.id(), high.id()]);
        Sx::of(range, ints)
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
        Self::same_sort(a, b)?;
        let made = self.store.set_op(SetOp::Combined(how), &[a.id(), b.id()]);
        Ok(Sx::of(made, a.sort()))
    }

    /// That two terms of a sort with more than one form are of one sort.
    fn same_sort<S: SortTag>(a: Sx<'s, S>, b: Sx<'s, S>) -> Result<(), Error> {
        if a.sort() == b.sort() {
            Ok(())
        } else {
            Err(Error::WRONG_SORT)
        }
    }

    /// The term, where it stands where the sort `want` is asked.
    fn fitting(&self, term: Term<'s>, want: held::Sort) -> Result<TermId, Error> {
        if self.store.sort(term.id()).fits(want) {
            Ok(term.id())
        } else {
            Err(Error::WRONG_SORT)
        }
    }

    /// The terms, each where it stands where the sort `want` is asked.
    fn of_sort(&self, terms: &[Term<'s>], want: held::Sort) -> Result<Vec<TermId>, Error> {
        terms.iter().map(|t| self.fitting(*t, want)).collect()
    }

    /// The sequence operation on terms whose handles' types are the sorts
    /// it takes, `a` first.
    fn seq(&mut self, op: SeqOp, a: Sx<'s, SeqS>, rest: &[TermId]) -> TermId {
        let args: Vec<TermId> = [a.id()].into_iter().chain(rest.iter().copied()).collect();
        self.store.seq_built(a.sort(), op, &args)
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
        let x = self.fitting(x, self.store.element_of(a.sort()))?;
        let args: Vec<TermId> = before.iter().copied().chain([x]).collect();
        Ok(Sx::of(self.seq(op, a, &args), a.sort()))
    }
}

/// The terms of sequences: lists of a member sort, and texts, which are
/// sequences of chars. A place is an int counted from 0.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The one sort of the sequences of `member`.
    pub fn seq_sort(&mut self, member: Sort<'s>) -> SeqSort<'s> {
        SeqSort::new(self.store.seq_sort(member.held()).0)
    }

    /// The one sort of texts: the sequences of chars.
    pub fn text_sort(&mut self) -> SeqSort<'s> {
        self.seq_sort(Sort::CHAR)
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
        let sort = sort.held();
        let ids = self.of_sort(elements, self.store.element_of(sort))?;
        Ok(Sx::of(self.store.listed(sort, &ids), sort))
    }

    /// The written elements of `seq`, when `seq` is a literal list term.
    #[must_use]
    pub fn seq_items(&self, seq: Sx<'s, SeqS>) -> Option<Vec<Term<'s>>> {
        let elem_sort = self.store.element_of(seq.sorted().held());
        let ids = self.store.written(seq.id())?;
        Some(ids.iter().map(|id| Term::of(*id, elem_sort)).collect())
    }

    /// The two sequences that `seq` joins, where it is written as theirs joined.
    #[must_use]
    pub fn seq_joins(&self, seq: Sx<'s, SeqS>) -> Option<[Sx<'s, SeqS>; 2]> {
        let sides = self.store.joins(seq.id())?;
        Some(sides.map(|side| Sx::of(side, seq.sort())))
    }

    /// The text `term` writes out, when each element of it is a char written.
    #[must_use]
    pub fn written_text(&self, term: Term<'s>) -> Option<String> {
        let (_, elem_sort) = self.store.element_sort(term.id())?;
        if elem_sort != crate::store::sort::held::Sort::CHAR {
            return None;
        }
        let chars = self.store.written(term.id())?.iter();
        let read = chars.map(|at| match self.store.constant(*at)? {
            ConstantValue::Char(c) => Some(c),
            ConstantValue::Truth(_) | ConstantValue::Value(_) => None,
        });
        read.collect()
    }

    /// The text written.
    pub fn text(&mut self, text: &str) -> Sx<'s, SeqS> {
        let sort = self.text_sort().held();
        Sx::of(self.store.text(sort, text), sort)
    }

    /// The text of `n` in base ten: its digits, after a `-` where it is
    /// below 0, as the decimal theory states it.
    pub fn decimal(&mut self, n: Sx<'s, IntS>) -> Sx<'s, SeqS> {
        let sort = self.text_sort().held();
        Sx::of(
            self.store.decimal_built(sort, DecimalOp::Text, n.id()),
            sort,
        )
    }

    /// The char written.
    pub fn char(&mut self, c: char) -> Term<'s> {
        Term::from(Sx::<crate::store::sort::CharS>::new(self.store.char(c)))
    }

    /// `a`'s elements, then `b`'s.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn join(&mut self, a: Sx<'s, SeqS>, b: Sx<'s, SeqS>) -> Result<Sx<'s, SeqS>, Error> {
        Self::same_sort(a, b)?;
        Ok(Sx::of(self.store.join(a.sort(), a.id(), b.id()), a.sort()))
    }

    /// The count of the sequence's elements.
    pub fn length(&mut self, a: Sx<'s, SeqS>) -> Sx<'s, IntS> {
        Sx::new(self.seq(SeqOp::Length, a, &[]))
    }

    /// The element at the place, and a value of its sort no fact names
    /// where the place is not within the sequence.
    pub fn at(&mut self, a: Sx<'s, SeqS>, place: Sx<'s, IntS>) -> Term<'s> {
        let id = self.seq(SeqOp::At, a, &[place.id()]);
        Term::of(id, self.store.sort(id))
    }

    /// The first `n` elements, all where it has fewer.
    pub fn take(&mut self, a: Sx<'s, SeqS>, n: Sx<'s, IntS>) -> Sx<'s, SeqS> {
        Sx::of(self.seq(SeqOp::Moves(Moving::Take), a, &[n.id()]), a.sort())
    }

    /// The sequence without its first `n` elements.
    pub fn drop(&mut self, a: Sx<'s, SeqS>, n: Sx<'s, IntS>) -> Sx<'s, SeqS> {
        Sx::of(self.seq(SeqOp::Moves(Moving::Drop), a, &[n.id()]), a.sort())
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
        self.with_element(SeqOp::Moves(Moving::Replace), a, &[place.id()], x)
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
        self.with_element(SeqOp::Moves(Moving::Insert), a, &[place.id()], x)
    }

    /// The set of the sequence's elements.
    pub fn members(&mut self, a: Sx<'s, SeqS>) -> Sx<'s, SetS> {
        let set = self.store.set_sort(self.store.element_of(a.sort()));
        Sx::of(self.seq(SeqOp::Members(set), a, &[]), set)
    }

    /// Each element of the sequence as a sequence of it alone, in order.
    pub fn singly(&mut self, a: Sx<'s, SeqS>) -> Sx<'s, SeqS> {
        let outer = self.store.seq_sort(Sort(SortForm::Seq(a.sort())));
        Sx::of(self.seq(SeqOp::Moves(Moving::Singly(outer)), a, &[]), outer)
    }

    /// The elements of each sequence in `lists`, in order.
    ///
    /// # Errors
    /// `lists` is not a sequence of sequences.
    pub fn flatten(&mut self, lists: Sx<'s, SeqS>) -> Result<Sx<'s, SeqS>, Error> {
        let SortForm::Seq(inner) = self.store.element_of(lists.sort()).0 else {
            return Err(Error::WRONG_SORT);
        };
        Ok(Sx::of(self.seq(SeqOp::Flatten(inner), lists, &[]), inner))
    }

    /// The first place of `x` in the sequence, and -1 where it has none.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn index(&mut self, a: Sx<'s, SeqS>, x: Term<'s>) -> Result<Sx<'s, IntS>, Error> {
        let x = self.fitting(x, self.store.element_of(a.sort()))?;
        Ok(Sx::new(self.seq(SeqOp::Index, a, &[x])))
    }

    /// The last place of `x` in the sequence, and -1 where it has none.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn last_index(&mut self, a: Sx<'s, SeqS>, x: Term<'s>) -> Result<Sx<'s, IntS>, Error> {
        let x = self.fitting(x, self.store.element_of(a.sort()))?;
        Ok(Sx::new(self.seq(SeqOp::LastIndex, a, &[x])))
    }

    /// The sequence without its trailing `x` elements.
    ///
    /// # Errors
    /// `x` is not of the sequence's member sort.
    pub fn trim_end(&mut self, a: Sx<'s, SeqS>, x: Term<'s>) -> Result<Sx<'s, SeqS>, Error> {
        let x = self.fitting(x, self.store.element_of(a.sort()))?;
        Ok(Sx::of(self.seq(SeqOp::TrimEnd, a, &[x]), a.sort()))
    }

    /// That `b`'s elements stand in `a`, in a row.
    ///
    /// # Errors
    /// The two are of two sorts.
    pub fn contains(&mut self, a: Sx<'s, SeqS>, b: Sx<'s, SeqS>) -> Result<Sx<'s, BoolS>, Error> {
        Self::same_sort(a, b)?;
        Ok(Sx::new(self.seq(SeqOp::Contains, a, &[b.id()])))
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
        let length = self.length(b);
        let start = self.take(a, length);
        self.same(start, b)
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
        let (whole, part) = (self.length(a), self.length(b));
        let from = self.sub(whole, part)?;
        let (zero, end) = (self.int(0), self.drop(a, from));
        let fits = self.le(zero, from)?;
        let same = self.same(end, b)?;
        Ok(self.and(&[fits, same]))
    }
}

/// The terms of finite maps: a map is its keys and the value it holds
/// under each.
impl<'s, K: Clone + Eq + Hash> Engine<'s, K> {
    /// The one sort of the maps of `key` to `value`.
    pub fn map_sort(&mut self, key: Sort<'s>, value: Sort<'s>) -> MapSort<'s> {
        MapSort::new(self.store.map_sort(key.held(), value.held()).0)
    }

    /// The map of the sort with no key.
    pub fn empty_map(&mut self, sort: MapSort<'s>) -> Sx<'s, MapS> {
        Sx::of(self.store.empty_map(sort.held()), sort.held())
    }

    /// The set of the map's keys.
    pub fn keys(&mut self, map: Sx<'s, MapS>) -> Sx<'s, SetS> {
        let set = self.store.set_sort(self.store.entries_of(map.sort()).0);
        Sx::of(self.store.keys(map.sort(), map.id()), set)
    }

    /// What the map holds under the key, and a value of its sort no fact
    /// names where the key is none of its keys.
    ///
    /// # Errors
    /// The key is not of the map's key sort.
    pub fn get(&mut self, map: Sx<'s, MapS>, key: Term<'s>) -> Result<Term<'s>, Error> {
        let id = self.store.get_at(map.sort(), map.id(), key.id())?;
        Ok(Term::of(id, self.store.sort(id)))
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
        let engine = holder.engine();
        let vars: Vec<(TermId, held::Sort)> = (sorts.iter())
            .map(|sort| (engine.store.open(sort.held()), sort.held()))
            .collect();
        let built = {
            let locals: Vec<Term<'s>> = (vars.iter())
                .map(|&(var, sort)| Term::of(var, sort))
                .collect();
            body(holder, &locals).map(|(Stated { holds, triggers }, rest)| {
                let triggers: Vec<Box<[TermId]>> = (triggers.iter())
                    .map(|one| one.iter().map(|t| t.id()).collect())
                    .collect();
                (holds.id(), triggers, rest)
            })
        };
        let engine = holder.engine();
        for _ in &vars {
            engine.store.close();
        }
        let (holds, triggers, rest) = built?;
        // One of no variables is what it says, which no term would trigger.
        if vars.is_empty() && params.is_empty() {
            return Ok((Sx::new(holds), rest));
        }
        let vars = vars.into_iter().map(|(var, _)| var).collect();
        let params = params.iter().map(|one| one.held()).collect();
        let law = (engine.store).forall(params, vars, holds, triggers.into(), unfolds);
        Ok((Sx::new(law), rest))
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
        if self.store.reads_bound([truth.id()]) {
            return Err(Error::UNBOUND);
        }
        Ok(Closed(truth))
    }

    /// Has each search state a list joined of others, or cut from one, as what
    /// it is by what those are known to be, and not by its elements alone.
    pub fn read_lists_as_known(&mut self) {
        self.store.reads_known = true;
    }

    /// Has each search tell a call the model gives a wrong value by a
    /// statement that fails of it, and by its own value where none does.
    pub fn tell_by_statements(&mut self) {
        self.store.telling = Telling::ByStatement;
    }

    /// As [`Self::tell_by_statements`], with what is said of each value of a type
    /// stated first of the values that its calls have in the question.
    pub fn fit_statements(&mut self) {
        self.store.telling = Telling::AsFits;
    }

    /// Enables per-search telemetry collection on this engine.
    pub fn enable_profiling(&mut self) {
        self.store.profiling = true;
    }

    /// Takes all search telemetry accumulated since the last call.
    pub fn take_search_stats(&mut self) -> Vec<crate::SearchStats> {
        std::mem::take(&mut self.store.searches)
    }

    /// Compact trace captured when the most recent search ended unanswered.
    #[must_use]
    pub fn last_halted(&self) -> Option<&crate::SearchTrace> {
        self.store.halted.as_ref()
    }

    /// Total number of interned terms in this engine's store.
    #[must_use]
    pub fn store_terms(&self) -> usize {
        self.store.term_count()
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
        self.prove_part(asks, given, goal, computes, 1)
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
        let given: Vec<TermId> = given.iter().map(|one| one.0.id()).collect();
        match self.ask_part(&given, goal.0.id(), &mut Caller(computes), part) {
            Ok(answer) => answer,
            Err(why) => Answer::Unanswered(why),
        }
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
        let given: Vec<TermId> = given.iter().map(|one| one.0.id()).collect();
        let (res, remaining) = self.ask_budget(&given, goal.0.id(), &mut Caller(computes), budget);
        let answer = match res {
            Ok(answer) => answer,
            Err(why) => Answer::Unanswered(why),
        };
        (answer, remaining)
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
        let ids: Vec<TermId> = given.iter().map(|one| one.0.id()).collect();
        self.open_question(&ids, goal.0.id(), budget)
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
        let ids: Vec<TermId> = given.iter().map(|one| one.0.id()).collect();
        self.push_givens(engine, &ids)
    }

    /// Has the givens at `places` told first where few of the givens are told.
    pub fn lead_with(&mut self, places: impl IntoIterator<Item = usize>) {
        self.leading = places.into_iter().collect();
    }

    /// Has the givens at `places` told after each other one that a model breaks, where few
    /// of the givens are told.
    pub fn trail_with(&mut self, places: impl IntoIterator<Item = usize>) {
        self.trailing = places.into_iter().collect();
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
        let most = step_cap.map_or(self.remaining_budget(), |cap| {
            cap.min(self.remaining_budget())
        });
        let end = self.remaining_budget() - most;
        let mut computes = Caller(computes);
        let first = most.div_ceil(WHOLE_PART);
        self.fell_short = false;
        let why = match self.check_budgeted(engine, &mut computes, Some(first)) {
            Ok(answer) => return answer,
            Err(why) => why,
        };
        self.fell_short = matches!(why, Unanswered::Withheld(why) if why.is_search_limit());
        computes.again();
        let left = self.remaining_budget().saturating_sub(end);
        (self.asked_of_few(engine, &mut computes, left)).unwrap_or(Answer::Unanswered(why))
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
        model.whole_value(self.store, term.id())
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
        Ok(<S as SortKind>::value(self.value(model, a.into())?).ok_or(Defect::UNREAD)?)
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
        let mut at: Vec<_> = truths.iter().map(|truth| truth.id()).collect();
        for var in self.store.vars(&at, put) {
            let value = model.whole_value(self.store, var)?;
            let Some(value) = self.store.value_term(&value, self.store.sort(var)) else {
                continue;
            };
            for truth in &mut at {
                *truth = self.store.subst(*truth, var, value)?;
            }
        }
        Ok(at.into_iter().map(Sx::new).collect())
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
        let mut valued = Vec::with_capacity(terms.len());
        for term in terms {
            valued.push((term.id(), model.whole_value(self.store, term.id())?));
        }
        let (facts, numbers) = self.store.diagram(&valued)?;
        Ok(Diagram {
            facts: facts.into_iter().map(Sx::new).collect(),
            numbers,
        })
    }
}
