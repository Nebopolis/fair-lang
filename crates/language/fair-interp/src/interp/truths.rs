//! The joins of truths, each stated once: what every reader in the
//! interpretation calls to join the truths it built, and the one
//! three-valued join that a truth known on one side settles.

use fair_terms::Logic;
use fair_types::kind::TyId;

use fair_value::Value;

use super::forms::known_of;
use super::handles::Why;
use super::session::{Meaning, Meant, Session, Truthful};
use super::theory::{Readout, Theory, World};

/// Whether `w` knows `truth` to be `holds`.
pub(super) fn is_known<'m, W: World<'m>>(truth: &W::Truth, holds: bool, w: &W) -> bool {
    matches!(w.answered_truth(truth), Readout::Known(known) if known == holds)
}

/// What reaches a part: a case's selection, or the opening of a join's right
/// side or of a named call's rules.
#[derive(Clone)]
pub(super) enum Reach<T> {
    /// The path that selects a case, which the domain follows: what it gives
    /// meanwhile holds only where the case is selected.
    Case(T),
    /// Where a join's right side decides it, or a named call is made: the calls
    /// made there alone, and what is stated of the calls read there.
    Opening(T),
    /// Where a part that reads what a call leaves holds, of which this is what it asks
    /// before the call: it shows of no value that it is of its type.
    Asked(T),
}

impl<T> Reach<T> {
    /// The truth that reaches the part.
    pub(super) const fn truth(&self) -> &T {
        let (Reach::Case(holds) | Reach::Opening(holds) | Reach::Asked(holds)) = self;
        holds
    }
}

/// The join `op` of `left` and what `right` gives, each a side or why it
/// has none: a side whose `known` truth settles the join stands though the
/// other has none, as the side `settled` makes, and `right` is not read
/// where `left` settles it. `combine` joins two sides neither of which
/// settles it.
///
/// # Errors
/// Neither side settles it and one has none: the left's reason first; or
/// `known` gives the error of a side.
pub(crate) fn join<C, S, E>(
    cx: &mut C,
    op: Logic,
    left: Result<S, E>,
    right: impl FnOnce(&mut C) -> Result<S, E>,
    known: impl Fn(&S) -> Result<Option<bool>, E>,
    settled: impl FnOnce(bool) -> S,
    combine: impl FnOnce(&mut C, S, S) -> Result<S, E>,
) -> Result<S, E> {
    if let Ok(left) = &left
        && let Some(settled_to) = known(left)?.and_then(|known| op.settled_left(known))
    {
        return Ok(settled(settled_to));
    }
    let right = right(cx);
    if let Ok(right) = &right
        && let Some(settled_to) = known(right)?.and_then(|known| op.settled_right(known))
    {
        return Ok(settled(settled_to));
    }
    match (left, right) {
        (Ok(left), Ok(right)) => combine(cx, left, right),
        (Err(why), _) | (_, Err(why)) => Err(why),
    }
}

/// [`join`] of two truths, each a known truth or why it has none.
///
/// # Errors
/// Neither side settles it and one has no truth: the left's reason first.
pub(crate) fn join_truths<C, E>(
    cx: &mut C,
    op: Logic,
    left: Result<bool, E>,
    right: impl FnOnce(&mut C) -> Result<bool, E>,
) -> Result<bool, E> {
    join(
        cx,
        op,
        left,
        right,
        |truth| Ok(Some(*truth)),
        |truth| truth,
        |_, left, right| Ok(op.apply(left, right)),
    )
}

/// `a` and `b`.
pub(super) fn both<'m, W: Theory<'m>>(a: W::Truth, b: &W::Truth, w: &mut W) -> W::Truth {
    w.and(a, b.clone())
}

/// `a` or `b`.
pub(super) fn either<'m, W: Theory<'m>>(a: W::Truth, b: &W::Truth, w: &mut W) -> W::Truth {
    w.or(a, b.clone())
}

/// `a` only where `b`.
pub(super) fn then<'m, W: Theory<'m>>(a: W::Truth, b: &W::Truth, w: &mut W) -> W::Truth {
    w.implies(a, b.clone())
}

/// Every one of `parts`: true where there is none.
pub(super) fn all<'m, W: Theory<'m>>(parts: Vec<W::Truth>, w: &mut W) -> W::Truth {
    let mut parts = parts.into_iter();
    let Some(first) = parts.next() else {
        return w.truth_of(true);
    };
    parts.fold(first, |all, part| both(all, &part, w))
}

/// One of `parts`: false where there is none.
pub(super) fn any<'m, W: Theory<'m>>(parts: Vec<W::Truth>, w: &mut W) -> W::Truth {
    let mut parts = parts.into_iter();
    let Some(first) = parts.next() else {
        return w.truth_of(false);
    };
    parts.fold(first, |any, part| either(any, &part, w))
}

/// Every one of `parts`, or why one has no truth.
pub(super) fn all_truthful<'m, W: Theory<'m>>(
    parts: Vec<Truthful<'m, W>>,
    w: &mut W,
) -> Truthful<'m, W> {
    let mut each = Vec::with_capacity(parts.len());
    for part in parts {
        each.push(part?);
    }
    Ok(all(each, w))
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The join `op` of `left` and what `right` means, of the truth type
    /// `ty`, for every domain: where the interpreter knows a side that settles the
    /// join, it stands, and `right` is not read where `left` settles it.
    ///
    /// # Errors
    /// Neither side settles it and one has no meaning: the left's reason first.
    pub(super) fn joined(
        &mut self,
        op: Logic,
        left: Meaning<'m, W>,
        right: impl FnOnce(&mut Self, &mut W) -> Meaning<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        // The right side is reached where the left leaves the join open.
        let open = match (&left, op.opens_right()) {
            (Ok(side), Some(opens)) if side.known_truth()?.is_none() => {
                let truth = side.clone().into_truth(w).ok();
                truth.map(|truth| if opens { truth } else { w.not(truth) })
            }
            _ => None,
        };
        let mut cx = (self, w);
        join(
            &mut cx,
            op,
            left,
            |(s, w)| match open {
                Some(open) => s.reached_by(Reach::Opening(open), w, |s, w| right(s, w)),
                None => right(s, w),
            },
            Meant::known_truth,
            |truth| known_of(Value::Truth(truth), ty),
            |(_, w), left, right| Self::combined(op, left, right, ty, w),
        )
    }

    /// The join `op` of two meanings neither of which settles it: what a
    /// known side leaves of the other, or the domain's join of both.
    fn combined(
        op: Logic,
        left: Meant<'m, W>,
        right: Meant<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (known, rest) = match (left.known_truth()?, right.known_truth()?) {
            (Some(l), Some(r)) => return Ok(known_of(Value::Truth(op.apply(l, r)), ty)),
            (Some(known), None) => (known, right),
            (None, Some(known)) => (known, left),
            (None, None) => {
                let left = left.into_truth(w)?;
                let right = right.into_truth(w)?;
                let truth = match op {
                    Logic::And => both(left, &right, w),
                    Logic::Or => either(left, &right, w),
                    Logic::Implies => then(left, &right, w),
                    Logic::Iff => w.iff(left, right),
                };
                return Meant::answer_truth(truth, ty, w);
            }
        };
        if !op.negates_rest(known) {
            return Ok(rest.retyped(ty));
        }
        let truth = rest.into_truth(w)?;
        let not = w.not(truth);
        Meant::answer_truth(not, ty, w)
    }

    /// What `read` gives under `test`, or `skipped` where the interpreter
    /// knows `test` is false: a part under a known-false test is never read.
    ///
    /// # Errors
    /// `test` is no truth, or `read` fails where it is read.
    pub(super) fn under_test<T>(
        &mut self,
        test: Meant<'m, W>,
        skipped: impl FnOnce() -> T,
        read: impl FnOnce(&mut Self, Meant<'m, W>, &mut W) -> Result<T, Why>,
        w: &mut W,
    ) -> Result<T, Why> {
        if test.known_truth()? == Some(false) {
            return Ok(skipped());
        }
        if test.known_truth()? == Some(true) {
            return read(self, test, w);
        }
        let holds = test.clone().into_truth(w)?;
        self.reached_by(Reach::Case(holds), w, |s, w| read(s, test, w))
    }

    /// What `read` gives where the part it reads is reached by `reach` alone:
    /// the one door of where a part is reached. The domain's path follows the
    /// case reaches, which it takes as the path its givens hold under.
    pub(super) fn reached_by<T>(
        &mut self,
        reach: Reach<W::Truth>,
        w: &mut W,
        read: impl FnOnce(&mut Self, &mut W) -> T,
    ) -> T {
        let nth = self.reaches;
        self.reaches += 1;
        self.reach.push((nth, reach.clone()));
        let read = match reach {
            Reach::Case(holds) => World::under(w, holds, |w| read(self, w)),
            Reach::Opening(_) | Reach::Asked(_) => read(self, w),
        };
        self.reach.pop();
        read
    }

    /// What `read` gives with nothing around it that reaches it: what it gives holds
    /// wherever the goal reads it.
    pub(super) fn whole<T>(&mut self, w: &mut W, read: impl FnOnce(&mut Self, &mut W) -> T) -> T {
        let around = std::mem::take(&mut self.reach);
        let inlining = std::mem::take(&mut self.inlining);
        let read = World::whole(w, |w| read(self, w));
        self.inlining = inlining;
        self.reach = around;
        read
    }

    /// The join `op` of the test `left` and what `right` gives, for every
    /// domain: where the interpreter knows the test and it settles the join, `right`
    /// is never read, so a part read under a test known false is never
    /// asked.
    ///
    /// # Errors
    /// `left` is no truth, or `right` has no meaning where it is read.
    pub(super) fn guarded(
        &mut self,
        op: Logic,
        left: Meant<'m, W>,
        right: impl FnOnce(&mut Self, &mut W) -> Truthful<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let ty = self.truth_ty()?;
        let joined = self.joined(
            op,
            Ok(left),
            |s, w| {
                let truth = right(s, w)?;
                Meant::answer_truth(truth, ty, w)
            },
            ty,
            w,
        )?;
        joined.into_truth(w)
    }
}
