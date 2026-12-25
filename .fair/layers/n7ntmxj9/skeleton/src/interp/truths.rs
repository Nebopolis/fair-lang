//! The joins of truths, each stated once: what every reader in the
//! interpretation calls to join the truths it built, and the one
//! three-valued join that a truth known on one side settles.

use fair_terms::Logic;
use fair_types::kind::TyId;

use fair_value::Value;

use super::forms::known_of;
use super::handles::Why;
use super::session::{Interpreting, Meaning, Meant, Standing, Truthful};
use super::theory::{Theory, World};

/// What reaches a part: a case's selection, or the opening of a join's right
/// side or of a named call's rules.
pub(super) enum Reach<T> {
    /// The path that selects a case, which the domain follows: what it gives
    /// meanwhile holds only where the case is selected.
    Case(T),
    /// Where a join's right side decides it, or a named call is made: the calls
    /// made there alone.
    Opening(T),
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
    todo!()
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
    todo!()
}

/// `a` and `b`.
pub(super) fn both<'m, W: Theory<'m>>(a: W::Truth, b: &W::Truth, w: &mut W) -> W::Truth {
    todo!()
}

/// `a` or `b`.
pub(super) fn either<'m, W: Theory<'m>>(a: W::Truth, b: &W::Truth, w: &mut W) -> W::Truth {
    todo!()
}

/// `a` only where `b`.
pub(super) fn then<'m, W: Theory<'m>>(a: W::Truth, b: &W::Truth, w: &mut W) -> W::Truth {
    todo!()
}

/// Every one of `parts`: true where there is none.
pub(super) fn all<'m, W: Theory<'m>>(parts: Vec<W::Truth>, w: &mut W) -> W::Truth {
    todo!()
}

/// One of `parts`: false where there is none.
pub(super) fn any<'m, W: Theory<'m>>(parts: Vec<W::Truth>, w: &mut W) -> W::Truth {
    todo!()
}

/// Every one of `parts`, or why one has no truth.
pub(super) fn all_truthful<'m, W: Theory<'m>>(
    parts: Vec<Truthful<'m, W>>,
    w: &mut W,
) -> Truthful<'m, W> {
    todo!()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }
}
