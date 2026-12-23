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
        Delta {
            real,
            eps: Rational::from(eps),
        }
    }

    /// The rational itself.
    pub(crate) fn at(real: Rational) -> Delta {
        Delta::with(real, 0)
    }

    /// The greatest value below the rational.
    pub(crate) fn below(real: Rational) -> Delta {
        Delta::with(real, -1)
    }

    /// The least value above the rational.
    pub(crate) fn above(real: Rational) -> Delta {
        Delta::with(real, 1)
    }

    /// The int at or below, and whether the value is that int.
    fn floor(self) -> Checked<(i128, bool)> {
        let zero = Rational::from(0);
        Ok(match self.real.as_int() {
            Some(int) if self.eps < zero => (int.checked_sub(1).ok_or(OutOfRange)?, false),
            Some(int) => (int, self.eps == zero),
            None => (self.real.floor(), false),
        })
    }

    /// The rational it is where the infinitesimal is `grain`.
    fn grained(self, grain: Rational) -> Checked<Rational> {
        self.real.plus(self.eps, grain)
    }
}

impl Scales for Delta {
    fn zero() -> Delta {
        Delta::with(Rational::from(0), 0)
    }

    fn plus(self, o: Delta, n: Rational) -> Checked<Delta> {
        Ok(Delta {
            real: self.real.plus(o.real, n)?,
            eps: self.eps.plus(o.eps, n)?,
        })
    }
}

/// A variable of the simplex.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Col(usize);

impl Col {
    /// Its place among the variables, in the order they were made.
    pub(crate) fn place(self) -> usize {
        self.0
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
        match self {
            Side::Lower => Side::Upper,
            Side::Upper => Side::Lower,
        }
    }

    /// Whether a value at `at` is past a limit of this side at `limit`.
    fn past(self, at: Delta, limit: Delta) -> bool {
        match self {
            Side::Lower => at < limit,
            Side::Upper => at > limit,
        }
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
        match side {
            Side::Lower => self.lower,
            Side::Upper => self.upper,
        }
    }

    fn set(&mut self, side: Side, limit: Option<SimplexLimit<W>>) {
        match side {
            Side::Lower => self.lower = limit,
            Side::Upper => self.upper = limit,
        }
    }

    /// Both limits, where the variable has both and each is a rational.
    fn span(&self) -> Option<(SimplexLimit<W>, SimplexLimit<W>)> {
        let exact = |l: &SimplexLimit<W>| l.at.eps == Rational::from(0);
        Some((self.lower.filter(exact)?, self.upper.filter(exact)?))
    }

    /// Both limits, where they hold the variable to one value.
    fn fixed(&self) -> Option<(SimplexLimit<W>, SimplexLimit<W>)> {
        self.span().filter(|(l, u)| l.at == u.at)
    }

    /// Whether the variable has no limit on either side.
    fn unlimited(&self) -> bool {
        self.lower.is_none() && self.upper.is_none()
    }

    /// Whether the value can move to this side.
    fn room(&self, side: Side) -> bool {
        self.limit(side)
            .is_none_or(|l| side.other().past(self.value, l.at))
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
        Simplex {
            cols: Vec::new(),
            rows: Vec::new(),
            unchecked: BTreeSet::new(),
            trail: Vec::new(),
            marks: Vec::new(),
            work: 0,
        }
    }
}

impl<W: Copy> Simplex<W> {
    fn add(&mut self, value: Delta, row: Option<usize>, whole: bool) -> Col {
        self.cols.push(Column {
            lower: None,
            upper: None,
            value,
            row,
            whole,
        });
        Col(self.cols.len() - 1)
    }

    /// A variable with no limit.
    pub(crate) fn column(&mut self, whole: bool) -> Col {
        self.add(Delta::zero(), None, whole)
    }

    /// The variable that is the sum.
    pub(crate) fn sum(&mut self, of: &Form<Col>, whole: bool) -> Checked<Col> {
        let mut form = Form::zero();
        for (col, c) in of.terms() {
            let part = match self.cols[col.0].row {
                Some(row) => self.rows[row].form.clone(),
                None => Form::of(col),
            };
            form = form.plus(&part, c)?;
        }
        let value = form.value(|col| self.cols[col.0].value)?;
        let owner = self.add(value, Some(self.rows.len()), whole);
        self.unchecked.insert(self.rows.len());
        self.rows.push(Row { owner, form });
        Ok(owner)
    }

    /// Gives `col` the value, and has a check look at its row again.
    fn put(&mut self, col: Col, value: Delta) {
        let column = &mut self.cols[col.0];
        column.value = value;
        if let Some(row) = column.row {
            self.unchecked.insert(row);
        }
    }

    /// The work done since this was last asked.
    pub(crate) fn work(&mut self) -> u64 {
        std::mem::take(&mut self.work)
    }

    fn spend(&mut self, coefficients: usize) {
        self.work = (self.work).saturating_add(u64::try_from(coefficients).unwrap_or(u64::MAX));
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
        let column = &self.cols[col.0];
        let held = column.limit(side);
        if held.is_some_and(|l| !side.past(l.at, at)) {
            return Ok(None);
        }
        if let Some(across) = column.limit(side.other())
            && side.past(across.at, at)
        {
            let one = Rational::from(1);
            return Ok(Some(vec![(why, one), (across.why, one)]));
        }
        match column.row {
            Some(row) => {
                self.unchecked.insert(row);
            }
            None if side.past(column.value, at) => self.shift(col, at)?,
            None => {}
        }
        self.trail.push((col, side, held));
        self.cols[col.0].set(side, Some(SimplexLimit { at, why }));
        Ok(None)
    }

    /// The values of the row owners after the free variable `col` moves by
    /// `step`.
    fn moved(&mut self, col: Col, step: Delta) -> Checked<Vec<(Col, Delta)>> {
        self.spend(self.rows.len());
        let mut out = Vec::new();
        for row in &self.rows {
            let by = row.form.coeff(col);
            if by != Rational::from(0) {
                out.push((row.owner, self.cols[row.owner.0].value.plus(step, by)?));
            }
        }
        Ok(out)
    }

    /// Whether the moved owners all stay within their limits, none that
    /// takes only ints leaves an int, and one comes to an int.
    fn gains(&self, moved: &[(Col, Delta)]) -> Checked<bool> {
        let mut gained = false;
        for &(col, value) in moved {
            let column = &self.cols[col.0];
            let past = |side: Side| column.limit(side).is_some_and(|l| side.past(value, l.at));
            if past(Side::Lower) || past(Side::Upper) {
                return Ok(false);
            }
            match (column.whole, column.value.floor()?.1, value.floor()?.1) {
                (true, true, false) => return Ok(false),
                (true, false, true) => gained = true,
                (true, true, true) | (true, false, false) | (false, _, _) => {}
            }
        }
        Ok(gained)
    }

    /// Moves free variables that have no limit and take only ints, each by
    /// an int, wherever that brings a row owner that takes only ints to an
    /// int and none away from one. The limits held are still met, so what
    /// a check found of them stands, and branching is left the variables
    /// that no such move settles.
    pub(crate) fn patch(&mut self) -> Checked<()> {
        const MOST_STEP: i128 = 16;
        'patch: loop {
            for at in 0..self.rows.len() {
                let owner = &self.cols[self.rows[at].owner.0];
                if !owner.whole || owner.value.floor()?.1 {
                    continue;
                }
                let parts = owner.value.real.denom();
                let unlimited = |col: Col| {
                    let column = &self.cols[col.0];
                    column.whole && column.unlimited()
                };
                let free: Vec<(Col, Rational)> = (self.rows[at].form.terms())
                    .filter(|&(col, _)| unlimited(col))
                    .collect();
                for (col, by) in free {
                    let (_, whole) = self.cols[col.0].value.floor()?;
                    // A step past the denominators' product repeats one before it.
                    let most = parts.saturating_mul(by.denom()).min(MOST_STEP);
                    for step in (1..=most).filter(|_| whole).flat_map(|s| [s, -s]) {
                        let step = Delta::at(Rational::from(step));
                        let mut moved = self.moved(col, step)?;
                        if self.gains(&moved)? {
                            moved
                                .push((col, self.cols[col.0].value.plus(step, Rational::from(1))?));
                            for (col, value) in moved {
                                self.put(col, value);
                            }
                            continue 'patch;
                        }
                    }
                }
            }
            return Ok(());
        }
    }

    /// Moves the free variable to the value, and the row owners with it.
    fn shift(&mut self, col: Col, to: Delta) -> Checked<()> {
        let step = to.plus(self.cols[col.0].value, Rational::from(-1))?;
        let moved = self.moved(col, step)?;
        for (owner, value) in moved.into_iter().chain([(col, to)]) {
            self.put(owner, value);
        }
        Ok(())
    }

    /// Frees the owner of the row at the value `to`, with the free variable
    /// `col` of its form taking its place.
    fn pivot(&mut self, at: usize, col: Col, to: Delta) -> Checked<()> {
        let (owner, by) = (self.rows[at].owner, self.rows[at].form.coeff(col));
        let inverse = Rational::from(1).checked_div(by).map_err(|_| OutOfRange)?;
        let gap = to.plus(self.cols[owner.0].value, Rational::from(-1))?;
        let step = Delta::zero().plus(gap, inverse)?;
        let mut values = self.moved(col, step)?;
        values.retain(|v| v.0 != owner);
        values.push((owner, to));
        values.push((col, self.cols[col.0].value.plus(step, Rational::from(1))?));
        // col = owner/by − rest/by, put in for `col` in every other row.
        let rest = self.rows[at].form.without(col);
        let solved = Form::of(owner)
            .times(inverse)?
            .plus(&rest, inverse.checked_neg()?)?;
        let mut forms = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            let by = row.form.coeff(col);
            if i != at && by != Rational::from(0) {
                forms.push((i, row.form.without(col).plus(&solved, by)?));
            }
        }
        let written = forms.iter().map(|(_, form)| form.terms().count());
        self.spend(written.fold(self.rows.len(), usize::saturating_add));
        // Nothing failed, so the rows and the values change together.
        for (i, form) in forms {
            self.rows[i].form = form;
        }
        self.rows[at] = Row {
            owner: col,
            form: solved,
        };
        (self.cols[col.0].row, self.cols[owner.0].row) = (Some(at), None);
        for (col, value) in values {
            self.put(col, value);
        }
        Ok(())
    }

    /// Whether the limits held can hold together: `None`, with a value for
    /// each variable within its limits, or what the limits that cannot were
    /// taken for, each with the multiplier that sums them to a contradiction.
    pub(crate) fn check(&mut self) -> Checked<Option<Vec<(W, Rational)>>> {
        loop {
            // The first variable in order, and the first free one below,
            // so no state of the rows comes twice.
            let past = self.unchecked.iter().filter_map(|&at| {
                let row = &self.rows[at];
                let column = &self.cols[row.owner.0];
                let side = [Side::Lower, Side::Upper].into_iter().find(|&side| {
                    (column.limit(side)).is_some_and(|l| side.past(column.value, l.at))
                })?;
                Some((row.owner, at, side, column.limit(side)?))
            });
            let Some((_, at, side, limit)) = past.min_by_key(|p| p.0) else {
                self.unchecked.clear();
                return Ok(None);
            };
            // The side each free variable must move to, to bring the owner
            // back within its limit.
            let toward = |by: Rational| match (side, by > Rational::from(0)) {
                (Side::Lower, true) | (Side::Upper, false) => Side::Upper,
                (Side::Lower, false) | (Side::Upper, true) => Side::Lower,
            };
            let form = &self.rows[at].form;
            let free = (form.terms()).find(|&(col, by)| self.cols[col.0].room(toward(by)));
            let Some((col, _)) = free else {
                // The row gives its owner as a sum of variables that each
                // stand at the limit that stops them moving it back, so
                // those limits alone put the owner past its own limit: the
                // limits named cannot hold together. The owner's limit, and
                // each stop times its coefficient's size, sum to the row.
                let stops = (form.terms()).filter_map(|(col, by)| {
                    let held = self.cols[col.0].limit(toward(by))?;
                    Some((held.why, by.abs().ok()?))
                });
                let owner = (limit.why, Rational::from(1));
                return Ok(Some(stops.chain([owner]).collect()));
            };
            self.pivot(at, col, limit.at)?;
        }
    }

    /// Opens a level.
    pub(crate) fn push(&mut self) {
        self.marks.push(self.trail.len());
    }

    /// Forgets the limits the last `levels` levels took. The values stay,
    /// and are within the limits left.
    pub(crate) fn pop(&mut self, levels: usize) {
        let keep = self.marks.len().saturating_sub(levels);
        let Some(&mark) = self.marks.get(keep) else {
            return;
        };
        self.marks.truncate(keep);
        for (col, side, limit) in self.trail.drain(mark..).rev() {
            self.cols[col.0].set(side, limit);
        }
    }

    /// A variable that takes only ints and whose value is none, with the
    /// int below its value. Of those the one whose row reads the fewest
    /// variables with no limit is given: its value is the least free to
    /// move without a branch on it.
    pub(crate) fn fraction(&self) -> Checked<Option<(Col, i128)>> {
        let mut found: Option<(usize, Col, i128)> = None;
        for (i, column) in self.cols.iter().enumerate().filter(|c| c.1.whole) {
            let (floor, whole) = column.value.floor()?;
            if whole {
                continue;
            }
            let unlimited = |col: Col| self.cols[col.0].unlimited();
            let read = column
                .row
                .into_iter()
                .flat_map(|row| self.rows[row].form.terms());
            let loose = read.filter(|&(col, _)| unlimited(col)).count();
            if found.is_none_or(|f| loose < f.0) {
                found = Some((loose, Col(i), floor));
            }
        }
        Ok(found.map(|(_, col, floor)| (col, floor)))
    }

    /// The row as `rest + constant = 0`: the constant the variables held to
    /// one value sum to, each with what its limits were taken for, and the
    /// others, each with what limits it has on both sides. None where one of
    /// the others takes fractions.
    fn read_row(&self, row: &Row) -> Checked<Option<(Rational, Divided<W>)>> {
        let mut constant = Rational::from(0);
        let mut read = Divided {
            fixed: Vec::new(),
            ints: Vec::new(),
        };
        let owner = [(row.owner, Rational::from(-1))];
        for (col, by) in owner.into_iter().chain(row.form.terms()) {
            let column = &self.cols[col.0];
            if let Some((l, u)) = column.fixed() {
                constant = constant.plus(l.at.real, by)?;
                read.fixed.push((l.why, u.why, by));
            } else if column.whole {
                let span = column.span().map(|(l, u)| (l.why, u.why));
                read.ints.push((col, by, span));
            } else {
                return Ok(None);
            }
        }
        Ok(Some((constant, read)))
    }

    /// What the limits were taken for that leave some row no ints, where
    /// one is found: a row over variables that take only ints, read as an
    /// equation with int coefficients that share no divisor.
    pub(crate) fn indivisible(&mut self) -> Checked<Option<Divided<W>>> {
        self.own_fractions()?;
        self.spend(self.rows.len());
        for row in &self.rows {
            let Some((constant, why)) = self.read_row(row)? else {
                continue;
            };
            let rest = Form::of_all(why.ints.iter().map(|(col, by, _)| (*col, *by)))?;
            let (ints, by) = rest.coprime()?;
            let Some(constant) = constant.checked_mul(by)?.as_int().map(Rational::from) else {
                // Ints times ints sum to no fraction.
                return Ok(Some(why));
            };
            let (mut low, mut high, mut shared) = (constant, constant, 0);
            for (col, by) in ints.terms() {
                let Some((l, u)) = self.cols[col.0].span() else {
                    let by = NonZeroU128::new(by.numer().unsigned_abs()).ok_or(OutOfRange)?;
                    shared = gcd(shared, by).get();
                    continue;
                };
                let (near, far) = if by > Rational::from(0) {
                    (l, u)
                } else {
                    (u, l)
                };
                (low, high) = (low.plus(near.at.real, by)?, high.plus(far.at.real, by)?);
            }
            let Ok(shared) = i128::try_from(shared).map(Rational::from) else {
                continue;
            };
            // The constant and the variables with a limit on both sides
            // sum to an int from `low` to `high`, and the others to a
            // multiple of what their coefficients share. The two sum to
            // 0, so where no such multiple lies from `low` to `high`, the
            // limits read leave the row no ints.
            if let (Ok(least), Ok(most)) = (low.checked_div(shared), high.checked_div(shared))
                && least.ceil() > most.floor()
            {
                return Ok(Some(why));
            }
        }
        Ok(None)
    }

    /// A variable to branch on that no value shows: one that stands at its
    /// only limit in a row whose other variables, all ints with no limit
    /// on both sides, share a divisor, where the row leaves it only values
    /// further in. The int given is the nearest such value, or the int
    /// before it, so that one side of the branch is the limit moved there
    /// and the other is a span the row has no ints in.
    pub(crate) fn congruent(&self) -> Checked<Option<(Col, i128)>> {
        const MOST_STEPS: i128 = 64;
        for row in &self.rows {
            // Only a row whose int variables have no limit on both sides.
            let Some((constant, read)) = self.read_row(row)? else {
                continue;
            };
            if read.ints.iter().any(|(_, _, span)| span.is_some()) {
                continue;
            }
            let rest = Form::of_all(read.ints.iter().map(|(col, by, _)| (*col, *by)))?;
            let (ints, by) = rest.coprime()?;
            let Some(constant) = constant.checked_mul(by)?.as_int() else {
                continue;
            };
            for (col, own) in ints.terms() {
                let column = &self.cols[col.0];
                let (limit, toward) = match (column.lower, column.upper) {
                    (Some(l), None) => (l, 1),
                    (None, Some(u)) => (u, -1),
                    (None, None) | (Some(_), Some(_)) => continue,
                };
                let ((at, true), true) = (limit.at.floor()?, column.value == limit.at) else {
                    continue;
                };
                let mut shared = 0;
                for (_, by) in ints.terms().filter(|t| t.0 != col) {
                    let by = NonZeroU128::new(by.numer().unsigned_abs()).ok_or(OutOfRange)?;
                    shared = gcd(shared, by).get();
                }
                let Ok(shared) = i128::try_from(shared) else {
                    continue;
                };
                // own·x + constant is a multiple of what the others share.
                let fits = |x: i128| {
                    let sum = own
                        .numer()
                        .checked_mul(x)
                        .and_then(|s| s.checked_add(constant));
                    sum.is_some_and(|sum| sum % shared == 0)
                };
                let steps = (1..shared.min(MOST_STEPS)).filter(|_| shared > 1 && !fits(at));
                let further = steps.map(|k| at + toward * k).find(|&x| fits(x));
                if let Some(x) = further {
                    return Ok(Some((col, if toward < 0 { x } else { x - 1 })));
                }
            }
        }
        Ok(None)
    }

    /// Makes each free variable that takes rationals and is not held to
    /// one value the owner of a row, in place of an owner that takes only
    /// ints or is held to one value, so the rows left read ints alone. No
    /// value changes.
    fn own_fractions(&mut self) -> Checked<()> {
        let counted = |column: &Column<W>| column.whole || column.fixed().is_some();
        loop {
            let found = self.rows.iter().enumerate().find_map(|(at, row)| {
                let owner = &self.cols[row.owner.0];
                let mut free = row.form.terms().map(|(col, _)| col);
                let col = free.find(|col| !counted(&self.cols[col.0]))?;
                counted(owner).then_some((at, col, owner.value))
            });
            let Some((at, col, value)) = found else {
                return Ok(());
            };
            self.pivot(at, col, value)?;
        }
    }

    /// A rational for the infinitesimal, small enough that every value
    /// stays within its limits.
    fn grain(&self) -> Checked<Rational> {
        let mut grain = Rational::from(1);
        for column in &self.cols {
            let value = column.value;
            for limit in [column.lower, column.upper].into_iter().flatten() {
                // Where the rationals differ and the infinitesimals pull
                // the other way, the two meet at this grain.
                let (apart, pull) = (
                    value.real.plus(limit.at.real, Rational::from(-1))?,
                    limit.at.eps.plus(value.eps, Rational::from(-1))?,
                );
                let zero = Rational::from(0);
                if apart != zero && pull != zero && (apart > zero) == (pull > zero) {
                    grain = grain.min(apart.checked_div(pull).map_err(|_| OutOfRange)?);
                }
            }
        }
        Ok(grain)
    }

    /// Maximum integer multiple `d >= 0` by which moving `column` by `d * k`
    /// (`k > 0`) in the given direction keeps `column` within its current
    /// limits, or `None` when `column` has no limit on that side.
    fn room_steps(column: &Column<W>, decreasing: bool, k: Rational) -> Checked<Option<i128>> {
        let side = if decreasing { Side::Lower } else { Side::Upper };
        let Some(limit) = column.limit(side) else {
            return Ok(None);
        };
        let (gap, strict) = if decreasing {
            (
                column.value.real.plus(limit.at.real, Rational::from(-1))?,
                column.value.eps < limit.at.eps,
            )
        } else {
            (
                limit.at.real.plus(column.value.real, Rational::from(-1))?,
                column.value.eps > limit.at.eps,
            )
        };
        let ratio = gap.checked_div(k).map_err(|_| OutOfRange)?;
        let steps = if strict {
            ratio.ceil().checked_sub(1).ok_or(OutOfRange)?
        } else {
            ratio.floor()
        };
        Ok(Some(steps.max(0)))
    }

    /// Moves the free integral variable `free` by an integer step in the given
    /// direction, capped at `want` steps, as far as every bound and integrality
    /// constraint allows.
    fn nudge_free(&mut self, free: Col, decreasing: bool, want: i128) -> Checked<()> {
        if want <= 0 || self.cols[free.0].row.is_some() || !self.cols[free.0].whole {
            return Ok(());
        }
        let one = Rational::from(1);
        let mut max_d = want;
        if let Some(room) = Self::room_steps(&self.cols[free.0], decreasing, one)? {
            max_d = max_d.min(room);
        }
        if max_d <= 0 {
            return Ok(());
        }
        let mut step_unit: u128 = 1;
        for row in &self.rows {
            let by = row.form.coeff(free);
            if by == Rational::from(0) {
                continue;
            }
            let owner = &self.cols[row.owner.0];
            let k = by.abs()?;
            if owner.whole {
                let denom = k.denom().unsigned_abs();
                if let Some(d_nz) = NonZeroU128::new(denom) {
                    let g = gcd(step_unit, d_nz).get();
                    let Some(lcm) = (step_unit / g).checked_mul(denom) else {
                        return Ok(());
                    };
                    step_unit = lcm;
                }
            }
            let owner_dec = decreasing ^ (by < Rational::from(0));
            if let Some(room) = Self::room_steps(owner, owner_dec, k)? {
                max_d = max_d.min(room);
                if max_d <= 0 {
                    return Ok(());
                }
            }
        }
        let Ok(unit) = i128::try_from(step_unit) else {
            return Ok(());
        };
        let d = (max_d / unit) * unit;
        if d <= 0 {
            return Ok(());
        }
        let delta = if decreasing { -d } else { d };
        let to = self.cols[free.0]
            .value
            .plus(Delta::at(Rational::from(delta)), one)?;
        self.shift(free, to)
    }

    /// Pulls each positive integral variable in `targets` closer to 0 without
    /// violating any bound, row equation, or integrality.
    pub(crate) fn minimize_positive(&mut self, targets: &[Col]) -> Checked<()> {
        for &target in targets {
            let col = &self.cols[target.0];
            if !col.whole {
                continue;
            }
            let Some(val) = col.value.real.as_int() else {
                continue;
            };
            if val <= 0 || col.value.eps != Rational::from(0) {
                continue;
            }
            match col.row {
                None => self.nudge_free(target, true, val)?,
                Some(row_at) => {
                    let terms: Vec<(Col, Rational)> = self.rows[row_at].form.terms().collect();
                    for (free, by) in terms {
                        let Some(cur) = self.cols[target.0].value.real.as_int() else {
                            break;
                        };
                        if cur <= 0 {
                            break;
                        }
                        if !self.cols[free.0].whole {
                            continue;
                        }
                        let k = by.abs()?;
                        let want = Rational::from(cur)
                            .checked_div(k)
                            .map_err(|_| OutOfRange)?
                            .floor();
                        let decreasing = by > Rational::from(0);
                        self.nudge_free(free, decreasing, want)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// The rational each variable is, after a check that found the limits
    /// to hold together.
    pub(crate) fn values(&self) -> Checked<impl Fn(Col) -> Checked<Rational> + '_> {
        let grain = self.grain()?;
        Ok(move |col: Col| self.cols[col.0].value.grained(grain))
    }
}
