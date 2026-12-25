//! Linear forms: a sum of variables each times a coefficient, the sum with
//! a constant that a numeric term is, and the bound that a leaf of
//! arithmetic states of one.

use std::cmp::Ordering;
use std::num::NonZeroU128;

use fair_base::OutOfRange;
use fair_lang_base::{Rational, gcd};

use crate::answer::Checked;
use crate::store::num::NumSort;
use crate::store::sort::TermId;
use crate::store::sort::held::Sort;

fn zero() -> Rational {
    todo!()
}

/// A number that a form is valued in: it adds, and scales by a rational.
pub(crate) trait Scales: Copy {
    /// The number that adds nothing.
    fn zero() -> Self;

    /// `self + n·o`.
    fn plus(self, o: Self, n: Rational) -> Checked<Self>;
}

impl Scales for Rational {
    fn zero() -> Rational {
        todo!()
    }

    fn plus(self, o: Rational, n: Rational) -> Checked<Rational> {
        todo!()
    }
}

/// A sum of variables, each times a coefficient that is not 0. It is the
/// one form of a linear combination: of a term's variables, of a bound's,
/// and of a row of the simplex.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Form<V: Ord>(Vec<(V, Rational)>);

impl<V: Ord + Copy> Form<V> {
    pub(crate) fn zero() -> Form<V> {
        todo!()
    }

    /// The variable alone.
    pub(crate) fn of(v: V) -> Form<V> {
        todo!()
    }

    /// `self + n·o`. The terms of each are in the order of their
    /// variables, and so are the sum's.
    pub(crate) fn plus(&self, o: &Form<V>, n: Rational) -> Checked<Form<V>> {
        todo!()
    }

    pub(crate) fn times(&self, n: Rational) -> Checked<Form<V>> {
        todo!()
    }

    /// The sum of the terms, each a variable and its coefficient.
    pub(crate) fn of_all(terms: impl IntoIterator<Item = (V, Rational)>) -> Checked<Form<V>> {
        todo!()
    }

    fn place(&self, v: V) -> Result<usize, usize> {
        todo!()
    }

    /// The coefficient of the variable, 0 where the form does not read it.
    pub(crate) fn coeff(&self, v: V) -> Rational {
        todo!()
    }

    /// The form with the variable's term taken out.
    pub(crate) fn without(&self, v: V) -> Form<V> {
        todo!()
    }

    pub(crate) fn terms(&self) -> impl Iterator<Item = (V, Rational)> + '_ {
        todo!()
    }

    pub(crate) fn is_zero(&self) -> bool {
        todo!()
    }

    /// The variable and its coefficient, where the form reads one variable.
    pub(crate) fn only(&self) -> Option<(V, Rational)> {
        todo!()
    }

    /// The form times the positive number that makes its coefficients ints
    /// that share no divisor, and that number.
    pub(crate) fn coprime(&self) -> Checked<(Form<V>, Rational)> {
        todo!()
    }

    /// Its value where each variable has the value `at` gives.
    pub(crate) fn value<N: Scales>(&self, at: impl Fn(V) -> N) -> Checked<N> {
        todo!()
    }
}

impl Form<ArithVar> {
    /// Whether it reads int variables alone.
    pub(crate) fn integral(&self) -> bool {
        todo!()
    }

    /// Whether it takes only ints: int variables with int coefficients.
    pub(crate) fn whole(&self) -> bool {
        todo!()
    }
}

/// A number arithmetic solves for: the term it stands for, and whether it
/// takes only ints.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct ArithVar {
    pub(crate) id: TermId,
    pub(crate) int: bool,
}

impl ArithVar {
    /// The number the term of the sort stands for: of ints alone where the
    /// sort is the ints.
    pub(crate) fn of(id: TermId, sort: Sort) -> ArithVar {
        todo!()
    }
}

/// A form and a constant: what a numeric term is.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Linear {
    form: Form<ArithVar>,
    k: Rational,
}

impl Linear {
    pub(crate) fn var(v: ArithVar) -> Linear {
        todo!()
    }

    /// The form with no constant.
    pub(crate) fn of(form: Form<ArithVar>) -> Linear {
        todo!()
    }

    pub(crate) fn constant(k: Rational) -> Linear {
        todo!()
    }

    /// `self + n·o`.
    pub(crate) fn plus(&self, o: &Linear, n: Rational) -> Checked<Linear> {
        todo!()
    }

    pub(crate) fn times(&self, n: Rational) -> Checked<Linear> {
        todo!()
    }

    /// Its value, where it reads no variable.
    pub(crate) fn constant_value(&self) -> Option<Rational> {
        todo!()
    }

    /// The variable it is, where it is one variable and nothing more.
    pub(crate) fn as_var(&self) -> Option<ArithVar> {
        todo!()
    }

    /// The constant.
    pub(crate) fn k(&self) -> Rational {
        todo!()
    }

    pub(crate) fn terms(&self) -> impl Iterator<Item = (ArithVar, Rational)> + '_ {
        todo!()
    }

    /// Whether it takes only ints: int variables, int coefficients and an
    /// int constant.
    pub(crate) fn whole(&self) -> bool {
        todo!()
    }

    /// The sort of numbers its term is of: the ints where it is whole.
    pub(crate) fn numbers(&self) -> NumSort {
        todo!()
    }

    /// Its value where each variable has the value `at` gives.
    pub(crate) fn value(&self, at: impl Fn(ArithVar) -> Rational) -> Checked<Rational> {
        todo!()
    }
}

/// `≤` or `<`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Order {
    /// `≤`.
    AtMost,
    /// `<`.
    Below,
}

impl Order {
    /// Whether `sum` stands so to `limit`.
    pub(crate) fn holds(self, sum: Rational, limit: Rational) -> bool {
        todo!()
    }

    /// The order of the bound that holds where one of this order fails.
    pub(crate) fn turned(self) -> Order {
        todo!()
    }

    /// Whether it is `<`.
    pub(crate) fn is_strict(self) -> bool {
        todo!()
    }
}

/// A leaf as it is or negated.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Polarity {
    /// The leaf itself.
    Plain,
    /// The leaf negated.
    Negated,
}

impl Polarity {
    /// Whether the leaf stands negated.
    pub(crate) fn negated(self) -> bool {
        todo!()
    }
}

/// `form ≤ limit`, or `<` by its order, with int coefficients that share no
/// divisor. Over int variables alone the limit is rounded to an int and the
/// order is `≤`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct LinearBound {
    form: Form<ArithVar>,
    order: Order,
    limit: Rational,
}

impl LinearBound {
    /// `form ≤ limit`, as written.
    pub(crate) fn at_most(form: Form<ArithVar>, limit: Rational) -> LinearBound {
        todo!()
    }

    /// `t ≤ 0` or `t < 0`, or its truth where `t` reads no variable.
    pub(crate) fn of(t: &Linear, order: Order) -> Checked<Compared<LinearBound>> {
        todo!()
    }

    /// The one form of a bound over one or more variables.
    fn normal(form: &Form<ArithVar>, order: Order, at_most: Rational) -> Checked<LinearBound> {
        todo!()
    }

    /// `form − limit`, which is at most 0 where the bound holds.
    fn linear(&self) -> Checked<Linear> {
        todo!()
    }

    /// The bound that holds exactly where this one fails.
    pub(crate) fn negated(&self) -> Checked<LinearBound> {
        todo!()
    }

    /// Whether its first coefficient is negative. Of a bound and its
    /// negation one leads down, and a leaf stands for the other.
    fn leads_down(&self) -> bool {
        todo!()
    }

    pub(crate) fn form(&self) -> &Form<ArithVar> {
        todo!()
    }

    pub(crate) fn limit(&self) -> Rational {
        todo!()
    }

    pub(crate) fn order(&self) -> Order {
        todo!()
    }

    pub(crate) fn vars(&self) -> impl Iterator<Item = ArithVar> + '_ {
        todo!()
    }

    /// Whether it reads int variables alone.
    pub(crate) fn integral(&self) -> bool {
        todo!()
    }

    /// Whether it holds where each variable has its `value`.
    pub(crate) fn holds(&self, value: impl Fn(ArithVar) -> Rational) -> Checked<bool> {
        todo!()
    }
}

/// A leaf of arithmetic: a bound whose first coefficient is positive, and
/// the bound that holds where it fails.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Sides {
    pub(crate) holds: LinearBound,
    pub(crate) fails: LinearBound,
}

/// A comparison of sums: what it is where it reads a variable, or its truth
/// where it reads none. Its one reader acts on each.
pub(crate) enum Compared<T> {
    Reads(T),
    Truth(bool),
}

impl Sides {
    /// `t ≤ 0` or `t < 0`, as a leaf or the negation of one, or its truth
    /// where `t` reads no variable.
    pub(crate) fn of(t: &Linear, order: Order) -> Checked<Compared<(Sides, Polarity)>> {
        todo!()
    }

    /// `form − c` of the bound that holds, as a sum to rebuild it from.
    pub(crate) fn linear(&self) -> Checked<(Linear, Order)> {
        todo!()
    }
}
