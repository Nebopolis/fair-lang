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
    Rational::from(0)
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
        Rational::from(0)
    }

    fn plus(self, o: Rational, n: Rational) -> Checked<Rational> {
        self.checked_add(o.checked_mul(n)?)
    }
}

/// A sum of variables, each times a coefficient that is not 0. It is the
/// one form of a linear combination: of a term's variables, of a bound's,
/// and of a row of the simplex.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Form<V: Ord>(Vec<(V, Rational)>);

impl<V: Ord + Copy> Form<V> {
    pub(crate) fn zero() -> Form<V> {
        Form(Vec::new())
    }

    /// The variable alone.
    pub(crate) fn of(v: V) -> Form<V> {
        Form(vec![(v, Rational::from(1))])
    }

    /// `self + n·o`. The terms of each are in the order of their
    /// variables, and so are the sum's.
    pub(crate) fn plus(&self, o: &Form<V>, n: Rational) -> Checked<Form<V>> {
        let mut out = Vec::with_capacity(self.0.len() + o.0.len());
        let (mut left, mut right) = (self.0.iter().peekable(), o.0.iter().peekable());
        loop {
            let order = match (left.peek(), right.peek()) {
                (Some(l), Some(r)) => l.0.cmp(&r.0),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => return Ok(Form(out)),
            };
            let had = left.next_if(|_| order.is_le());
            let more = right.next_if(|_| order.is_ge());
            let term = match (had, more) {
                (Some(&had), None) => had,
                (had, Some(&(v, c))) => (v, had.map_or_else(zero, |h| h.1).plus(c, n)?),
                (None, None) => continue,
            };
            if term.1 != zero() {
                out.push(term);
            }
        }
    }

    pub(crate) fn times(&self, n: Rational) -> Checked<Form<V>> {
        Form::zero().plus(self, n)
    }

    /// The sum of the terms, each a variable and its coefficient.
    pub(crate) fn of_all(terms: impl IntoIterator<Item = (V, Rational)>) -> Checked<Form<V>> {
        let mut out = Form::zero();
        for (v, c) in terms {
            out = out.plus(&Form::of(v), c)?;
        }
        Ok(out)
    }

    fn place(&self, v: V) -> Result<usize, usize> {
        self.0.binary_search_by(|term| term.0.cmp(&v))
    }

    /// The coefficient of the variable, 0 where the form does not read it.
    pub(crate) fn coeff(&self, v: V) -> Rational {
        self.place(v).map_or_else(|_| zero(), |at| self.0[at].1)
    }

    /// The form with the variable's term taken out.
    pub(crate) fn without(&self, v: V) -> Form<V> {
        let mut out = self.0.clone();
        if let Ok(at) = self.place(v) {
            out.remove(at);
        }
        Form(out)
    }

    pub(crate) fn terms(&self) -> impl Iterator<Item = (V, Rational)> + '_ {
        self.0.iter().copied()
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    /// The variable and its coefficient, where the form reads one variable.
    pub(crate) fn only(&self) -> Option<(V, Rational)> {
        let mut terms = self.terms();
        match (terms.next(), terms.next()) {
            (Some(term), None) => Some(term),
            _ => None,
        }
    }

    /// The form times the positive number that makes its coefficients ints
    /// that share no divisor, and that number.
    pub(crate) fn coprime(&self) -> Checked<(Form<V>, Rational)> {
        // Times the least common denominator every coefficient is an int.
        let mut scale = NonZeroU128::MIN;
        for (_, c) in self.terms() {
            let d = NonZeroU128::new(c.denom().unsigned_abs()).ok_or(OutOfRange)?;
            let part = NonZeroU128::new(d.get() / gcd(scale.get(), d)).ok_or(OutOfRange)?;
            scale = scale.checked_mul(part).ok_or(OutOfRange)?;
        }
        let scale = Rational::from(i128::try_from(scale.get()).map_err(|_| OutOfRange)?);
        let mut shared = 0;
        for (_, c) in self.terms() {
            let int = c.checked_mul(scale)?.numer().unsigned_abs();
            shared = NonZeroU128::new(int).map_or(shared, |int| gcd(shared, int).get());
        }
        let shared = Rational::from(i128::try_from(shared).map_err(|_| OutOfRange)?);
        // A form that reads no variable is its own.
        let by = scale.checked_div(shared).unwrap_or(scale);
        Ok((self.times(by)?, by))
    }

    /// Its value where each variable has the value `at` gives.
    pub(crate) fn value<N: Scales>(&self, at: impl Fn(V) -> N) -> Checked<N> {
        let mut sum = N::zero();
        for (v, c) in self.terms() {
            sum = sum.plus(at(v), c)?;
        }
        Ok(sum)
    }
}

impl Form<ArithVar> {
    /// Whether it reads int variables alone.
    pub(crate) fn integral(&self) -> bool {
        self.terms().all(|(v, _)| v.int)
    }

    /// Whether it takes only ints: int variables with int coefficients.
    pub(crate) fn whole(&self) -> bool {
        self.terms().all(|(v, c)| v.int && c.as_int().is_some())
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
        ArithVar {
            id,
            int: sort == Sort::INT,
        }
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
        Linear {
            form: Form::of(v),
            k: zero(),
        }
    }

    /// The form with no constant.
    pub(crate) fn of(form: Form<ArithVar>) -> Linear {
        Linear { form, k: zero() }
    }

    pub(crate) fn constant(k: Rational) -> Linear {
        Linear {
            form: Form::zero(),
            k,
        }
    }

    /// `self + n·o`.
    pub(crate) fn plus(&self, o: &Linear, n: Rational) -> Checked<Linear> {
        Ok(Linear {
            form: self.form.plus(&o.form, n)?,
            k: self.k.plus(o.k, n)?,
        })
    }

    pub(crate) fn times(&self, n: Rational) -> Checked<Linear> {
        Linear::constant(zero()).plus(self, n)
    }

    /// Its value, where it reads no variable.
    pub(crate) fn constant_value(&self) -> Option<Rational> {
        self.form.is_zero().then_some(self.k)
    }

    /// The variable it is, where it is one variable and nothing more.
    pub(crate) fn as_var(&self) -> Option<ArithVar> {
        let (v, c) = self.form.only()?;
        (c == Rational::from(1) && self.k == zero()).then_some(v)
    }

    /// The constant.
    pub(crate) fn k(&self) -> Rational {
        self.k
    }

    pub(crate) fn terms(&self) -> impl Iterator<Item = (ArithVar, Rational)> + '_ {
        self.form.terms()
    }

    /// Whether it takes only ints: int variables, int coefficients and an
    /// int constant.
    pub(crate) fn whole(&self) -> bool {
        self.k.as_int().is_some() && self.form.whole()
    }

    /// The sort of numbers its term is of: the ints where it is whole.
    pub(crate) fn numbers(&self) -> NumSort {
        if self.whole() {
            NumSort::Int
        } else {
            NumSort::Rat
        }
    }

    /// Its value where each variable has the value `at` gives.
    pub(crate) fn value(&self, at: impl Fn(ArithVar) -> Rational) -> Checked<Rational> {
        self.form.value(at)?.checked_add(self.k)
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
        match self {
            Order::AtMost => sum <= limit,
            Order::Below => sum < limit,
        }
    }

    /// The order of the bound that holds where one of this order fails.
    pub(crate) fn turned(self) -> Order {
        match self {
            Order::AtMost => Order::Below,
            Order::Below => Order::AtMost,
        }
    }

    /// Whether it is `<`.
    pub(crate) fn is_strict(self) -> bool {
        match self {
            Order::AtMost => false,
            Order::Below => true,
        }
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
        match self {
            Polarity::Plain => false,
            Polarity::Negated => true,
        }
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
        LinearBound {
            form,
            order: Order::AtMost,
            limit,
        }
    }

    /// `t ≤ 0` or `t < 0`, or its truth where `t` reads no variable.
    pub(crate) fn of(t: &Linear, order: Order) -> Checked<Compared<LinearBound>> {
        if t.form.is_zero() {
            return Ok(Compared::Truth(order.holds(t.k, zero())));
        }
        LinearBound::normal(&t.form, order, t.k.checked_neg()?).map(Compared::Reads)
    }

    /// The one form of a bound over one or more variables.
    fn normal(form: &Form<ArithVar>, order: Order, at_most: Rational) -> Checked<LinearBound> {
        let (form, by) = form.coprime()?;
        let at_most = at_most.checked_mul(by)?;
        if form.integral() {
            let at = if order.is_strict() {
                at_most.ceil().checked_sub(1).ok_or(OutOfRange)?
            } else {
                at_most.floor()
            };
            return Ok(LinearBound {
                form,
                order: Order::AtMost,
                limit: Rational::from(at),
            });
        }
        Ok(LinearBound {
            form,
            order,
            limit: at_most,
        })
    }

    /// `form − limit`, which is at most 0 where the bound holds.
    fn linear(&self) -> Checked<Linear> {
        Ok(Linear {
            form: self.form.clone(),
            k: self.limit.checked_neg()?,
        })
    }

    /// The bound that holds exactly where this one fails.
    pub(crate) fn negated(&self) -> Checked<LinearBound> {
        let turned = self.form.times(Rational::from(-1))?;
        LinearBound::normal(&turned, self.order.turned(), self.limit.checked_neg()?)
    }

    /// Whether its first coefficient is negative. Of a bound and its
    /// negation one leads down, and a leaf stands for the other.
    fn leads_down(&self) -> bool {
        (self.form.terms().next()).is_some_and(|(_, c)| c < zero())
    }

    pub(crate) fn form(&self) -> &Form<ArithVar> {
        &self.form
    }

    pub(crate) fn limit(&self) -> Rational {
        self.limit
    }

    pub(crate) fn order(&self) -> Order {
        self.order
    }

    pub(crate) fn vars(&self) -> impl Iterator<Item = ArithVar> + '_ {
        self.form.terms().map(|(v, _)| v)
    }

    /// Whether it reads int variables alone.
    pub(crate) fn integral(&self) -> bool {
        self.form.integral()
    }

    /// Whether it holds where each variable has its `value`.
    pub(crate) fn holds(&self, value: impl Fn(ArithVar) -> Rational) -> Checked<bool> {
        Ok(self.order.holds(self.form.value(value)?, self.limit))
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
        let bound = match LinearBound::of(t, order)? {
            Compared::Reads(bound) => bound,
            Compared::Truth(truth) => return Ok(Compared::Truth(truth)),
        };
        let other = bound.negated()?;
        Ok(Compared::Reads(if bound.leads_down() {
            let sides = Sides {
                holds: other,
                fails: bound,
            };
            (sides, Polarity::Negated)
        } else {
            let sides = Sides {
                holds: bound,
                fails: other,
            };
            (sides, Polarity::Plain)
        }))
    }

    /// `form − c` of the bound that holds, as a sum to rebuild it from.
    pub(crate) fn linear(&self) -> Checked<(Linear, Order)> {
        Ok((self.holds.linear()?, self.holds.order))
    }
}
