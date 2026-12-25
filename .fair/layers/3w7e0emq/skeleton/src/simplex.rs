//! The simplex over the rationals: whether limits on variables, and on sums
//! of them, can hold together. Each sum is one more variable, tied to those
//! it sums by a row. Limits are taken and forgotten by level, a check moves
//! the values only as far as the limits ask, and limits that cannot hold
//! together are named from the row that shows it.
//!
//! A limit that leaves its own value out is that value less or more an
//! infinitesimal, so `<` is decided exactly. Every step is checked: a
//! number out of range is an error and leaves the rows as they were.

use std::collections::BTreeSet;
use std::num::NonZeroU128;

use fair_base::OutOfRange;
use fair_lang_base::{Rational, gcd};

use crate::answer::Checked;
use crate::linear::{Form, Scales};

/// A rational and a multiple of one infinitesimal, ordered by the rational
/// first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Delta {
    real: Rational,
    eps: Rational,
}

impl Delta {
    fn with(real: Rational, eps: i128) -> Delta {
        todo!()
    }

    /// The rational itself.
    pub(crate) fn at(real: Rational) -> Delta {
        todo!()
    }

    /// The greatest value below the rational.
    pub(crate) fn below(real: Rational) -> Delta {
        todo!()
    }

    /// The least value above the rational.
    pub(crate) fn above(real: Rational) -> Delta {
        todo!()
    }

    /// The int at or below, and whether the value is that int.
    fn floor(self) -> Checked<(i128, bool)> {
        todo!()
    }

    /// The rational it is where the infinitesimal is `grain`.
    fn grained(self, grain: Rational) -> Checked<Rational> {
        todo!()
    }
}

impl Scales for Delta {
    fn zero() -> Delta {
        todo!()
    }

    fn plus(self, o: Delta, n: Rational) -> Checked<Delta> {
        todo!()
    }
}

/// A variable of the simplex.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Col(usize);

impl Col {
    /// Its place among the variables, in the order they were made.
    pub(crate) fn place(self) -> usize {
        todo!()
    }
}

/// The side of a variable a limit is on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    Lower,
    Upper,
}

impl Side {
    fn other(self) -> Side {
        todo!()
    }

    /// Whether a value at `at` is past a limit of this side at `limit`.
    fn past(self, at: Delta, limit: Delta) -> bool {
        todo!()
    }
}

/// A limit, and what it was taken for.
#[derive(Clone, Copy)]
struct SimplexLimit<W> {
    at: Delta,
    why: W,
}

#[derive(Clone)]
struct Column<W> {
    lower: Option<SimplexLimit<W>>,
    upper: Option<SimplexLimit<W>>,
    value: Delta,
    /// The row that gives the variable, where it is not free to move.
    row: Option<usize>,
    /// Whether it takes only ints.
    whole: bool,
}

impl<W: Copy> Column<W> {
    fn limit(&self, side: Side) -> Option<SimplexLimit<W>> {
        todo!()
    }

    fn set(&mut self, side: Side, limit: Option<SimplexLimit<W>>) {
        todo!()
    }

    /// Both limits, where the variable has both and each is a rational.
    fn span(&self) -> Option<(SimplexLimit<W>, SimplexLimit<W>)> {
        todo!()
    }

    /// Both limits, where they hold the variable to one value.
    fn fixed(&self) -> Option<(SimplexLimit<W>, SimplexLimit<W>)> {
        todo!()
    }

    /// Whether the variable has no limit on either side.
    fn unlimited(&self) -> bool {
        todo!()
    }

    /// Whether the value can move to this side.
    fn room(&self, side: Side) -> bool {
        todo!()
    }
}

/// What shows a row has no ints: each variable held to one value, with
/// what its two limits were taken for and its coefficient, and each that
/// takes only ints, with its coefficient and, where it has both, what its
/// limits were taken for.
pub(crate) struct Divided<W> {
    pub(crate) fixed: Vec<(W, W, Rational)>,
    pub(crate) ints: Vec<(Col, Rational, Option<Both<W>>)>,
}

/// What a variable's lower and upper limits were taken for.
pub(crate) type Both<W> = (W, W);

/// `owner = form`, with every variable of the form free to move.
#[derive(Clone)]
struct Row {
    owner: Col,
    form: Form<Col>,
}

/// The simplex. `W` is what a limit is taken for.
pub(crate) struct Simplex<W> {
    cols: Vec<Column<W>>,
    rows: Vec<Row>,
    /// The rows whose owner's value or limits changed since a check last
    /// found them within: every other row is.
    unchecked: BTreeSet<usize>,
    /// The limits replaced, newest last, to put back.
    trail: Vec<(Col, Side, Option<SimplexLimit<W>>)>,
    marks: Vec<usize>,
    /// The coefficients read since the work was last asked for.
    work: u64,
}

impl<W> Default for Simplex<W> {
    fn default() -> Simplex<W> {
        todo!()
    }
}

impl<W: Copy> Simplex<W> {
    fn add(&mut self, value: Delta, row: Option<usize>, whole: bool) -> Col {
        todo!()
    }

    /// A variable with no limit.
    pub(crate) fn column(&mut self, whole: bool) -> Col {
        todo!()
    }

    /// The variable that is the sum.
    pub(crate) fn sum(&mut self, of: &Form<Col>, whole: bool) -> Checked<Col> {
        todo!()
    }

    /// Gives `col` the value, and has a check look at its row again.
    fn put(&mut self, col: Col, value: Delta) {
        todo!()
    }

    /// The work done since this was last asked.
    pub(crate) fn work(&mut self) -> u64 {
        todo!()
    }

    fn spend(&mut self, coefficients: usize) {
        todo!()
    }

    /// Takes a limit at the current level, where it is tighter than the one
    /// held. A limit that crosses the other side's is not taken, and comes
    /// back with what both were taken for, each times 1.
    pub(crate) fn limit(
        &mut self,
        col: Col,
        side: Side,
        at: Delta,
        why: W,
    ) -> Checked<Option<Vec<(W, Rational)>>> {
        todo!()
    }

    /// The values of the row owners after the free variable `col` moves by
    /// `step`.
    fn moved(&mut self, col: Col, step: Delta) -> Checked<Vec<(Col, Delta)>> {
        todo!()
    }

    /// Whether the moved owners all stay within their limits, none that
    /// takes only ints leaves an int, and one comes to an int.
    fn gains(&self, moved: &[(Col, Delta)]) -> Checked<bool> {
        todo!()
    }

    /// Moves free variables that have no limit and take only ints, each by
    /// an int, wherever that brings a row owner that takes only ints to an
    /// int and none away from one. The limits held are still met, so what
    /// a check found of them stands, and branching is left the variables
    /// that no such move settles.
    pub(crate) fn patch(&mut self) -> Checked<()> {
        todo!()
    }

    /// Moves the free variable to the value, and the row owners with it.
    fn shift(&mut self, col: Col, to: Delta) -> Checked<()> {
        todo!()
    }

    /// Frees the owner of the row at the value `to`, with the free variable
    /// `col` of its form taking its place.
    fn pivot(&mut self, at: usize, col: Col, to: Delta) -> Checked<()> {
        todo!()
    }

    /// Whether the limits held can hold together: `None`, with a value for
    /// each variable within its limits, or what the limits that cannot were
    /// taken for, each with the multiplier that sums them to a contradiction.
    pub(crate) fn check(&mut self) -> Checked<Option<Vec<(W, Rational)>>> {
        todo!()
    }

    /// Opens a level.
    pub(crate) fn push(&mut self) {
        todo!()
    }

    /// Forgets the limits the last `levels` levels took. The values stay,
    /// and are within the limits left.
    pub(crate) fn pop(&mut self, levels: usize) {
        todo!()
    }

    /// A variable that takes only ints and whose value is none, with the
    /// int below its value. Of those the one whose row reads the fewest
    /// variables with no limit is given: its value is the least free to
    /// move without a branch on it.
    pub(crate) fn fraction(&self) -> Checked<Option<(Col, i128)>> {
        todo!()
    }

    /// The row as `rest + constant = 0`: the constant the variables held to
    /// one value sum to, each with what its limits were taken for, and the
    /// others, each with what limits it has on both sides. None where one of
    /// the others takes fractions.
    fn read_row(&self, row: &Row) -> Checked<Option<(Rational, Divided<W>)>> {
        todo!()
    }

    /// What the limits were taken for that leave some row no ints, where
    /// one is found: a row over variables that take only ints, read as an
    /// equation with int coefficients that share no divisor.
    pub(crate) fn indivisible(&mut self) -> Checked<Option<Divided<W>>> {
        todo!()
    }

    /// A variable to branch on that no value shows: one that stands at its
    /// only limit in a row whose other variables, all ints with no limit
    /// on both sides, share a divisor, where the row leaves it only values
    /// further in. The int given is the nearest such value, or the int
    /// before it, so that one side of the branch is the limit moved there
    /// and the other is a span the row has no ints in.
    pub(crate) fn congruent(&self) -> Checked<Option<(Col, i128)>> {
        todo!()
    }

    /// Makes each free variable that takes rationals and is not held to
    /// one value the owner of a row, in place of an owner that takes only
    /// ints or is held to one value, so the rows left read ints alone. No
    /// value changes.
    fn own_fractions(&mut self) -> Checked<()> {
        todo!()
    }

    /// A rational for the infinitesimal, small enough that every value
    /// stays within its limits.
    fn grain(&self) -> Checked<Rational> {
        todo!()
    }

    /// Maximum integer multiple `d >= 0` by which moving `column` by `d * k`
    /// (`k > 0`) in the given direction keeps `column` within its current
    /// limits, or `None` when `column` has no limit on that side.
    fn room_steps(column: &Column<W>, decreasing: bool, k: Rational) -> Checked<Option<i128>> {
        todo!()
    }

    /// Moves the free integral variable `free` by an integer step in the given
    /// direction, capped at `want` steps, as far as every bound and integrality
    /// constraint allows.
    fn nudge_free(&mut self, free: Col, decreasing: bool, want: i128) -> Checked<()> {
        todo!()
    }

    /// Pulls each positive integral variable in `targets` closer to 0 without
    /// violating any bound, row equation, or integrality.
    pub(crate) fn minimize_positive(&mut self, targets: &[Col]) -> Checked<()> {
        todo!()
    }

    /// The rational each variable is, after a check that found the limits
    /// to hold together.
    pub(crate) fn values(&self) -> Checked<impl Fn(Col) -> Checked<Rational> + '_> {
        todo!()
    }
}
