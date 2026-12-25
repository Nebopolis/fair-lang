//! The one fold of a form on known operands (D17): where the interpreter knows every
//! operand, the value's own method gives the result, and a fold that is
//! refused gives its reason, never the domain's answer. Where an operand
//! has no known value, or the form leaves its known operands to the
//! domain, the domain's operation on the operands written gives it.

use fair_types::kind::TyId;
use fair_value::{NoValue, Value};

use super::forms::known_of;
use super::handles::Why;
use super::session::{Interpreting, Meaning, Meant, Standing, Truthful};
use super::theory::{Theory, World};
use super::truths::Reach;

/// What the fold of a form gives on the known values of its operands.
pub(super) enum Fold<T> {
    /// The form's value.
    Known(T),
    /// No value, for this reason.
    Refused(Why),
    /// The domain gives it: an operand is not known, or the form leaves
    /// its known operands to the domain.
    Unfolded,
}

impl<T> From<Result<T, NoValue>> for Fold<T> {
    fn from(folded: Result<T, NoValue>) -> Fold<T> {
        todo!()
    }
}

impl<T> Fold<T> {
    /// The fold's value made by `made`.
    pub(super) fn map<U>(self, made: impl FnOnce(T) -> U) -> Fold<U> {
        todo!()
    }

    /// The fold's value made by `made`, turning an error into a refusal.
    pub(super) fn try_map<U>(self, made: impl FnOnce(T) -> Result<U, Why>) -> Fold<U> {
        todo!()
    }

    /// The one rule of a fold: its value, or the reason it is refused,
    /// and only where it is unfolded what `ask` has the domain give.
    ///
    /// # Errors
    /// The fold is refused, or `ask` fails.
    pub(super) fn or_ask(self, ask: impl FnOnce() -> Result<T, Why>) -> Result<T, Why> {
        todo!()
    }
}

/// The whole known value of each of `operands`, where the interpreter knows every one.
pub(super) fn all_known<'a, 'm: 'a, W: World<'m> + 'a>(
    operands: impl IntoIterator<Item = &'a Meant<'m, W>>,
) -> Option<Vec<&'a Value>> {
    todo!()
}

/// `known` of the values of `operands`, where the interpreter knows each.
fn fold_of<'m, W: World<'m>, T, const N: usize>(
    operands: &[Meant<'m, W>; N],
    known: impl FnOnce([&Value; N]) -> Result<T, NoValue>,
) -> Fold<T> {
    todo!()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The value of an operation on `operands`, of `ty`: `known` of their
    /// values where the interpreter knows each, and else what `ask` has the domain
    /// give of them.
    ///
    /// # Errors
    /// `known` gives no value, for its reason, or `ask` fails.
    pub(super) fn folded<const N: usize>(
        &mut self,
        operands: [Meant<'m, W>; N],
        ty: TyId,
        known: impl FnOnce([&Value; N]) -> Result<Value, NoValue>,
        ask: impl FnOnce(&mut Self, [Meant<'m, W>; N], &mut W) -> Result<W::Value, Why>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The truth of a test of `operands`, of the truth type `ty`: `known`
    /// of their values where the interpreter knows each, and else what `ask` has the
    /// domain give of them.
    ///
    /// # Errors
    /// `known` gives no truth, for its reason, or `ask` fails.
    pub(super) fn folded_truth<const N: usize>(
        &mut self,
        operands: [Meant<'m, W>; N],
        ty: TyId,
        known: impl FnOnce([&Value; N]) -> Result<bool, NoValue>,
        ask: impl FnOnce(&mut Self, [Meant<'m, W>; N], &mut W) -> Result<W::Truth, Why>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The domain's truth of a test of `operands`: `known` of their values
    /// where the interpreter knows each, and else what `ask` has the domain give.
    ///
    /// # Errors
    /// `known` gives no truth, for its reason, or `ask` fails.
    pub(super) fn folded_test<const N: usize>(
        &mut self,
        operands: [Meant<'m, W>; N],
        known: impl FnOnce([&Value; N]) -> Result<bool, NoValue>,
        ask: impl FnOnce(&mut Self, [Meant<'m, W>; N], &mut W) -> Truthful<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// A case of a choice whose test is `test`: the test and the case's
    /// value, which `value` means, read only where the test is not known
    /// false, since such a case's value is never the choice's.
    ///
    /// # Errors
    /// `test` is no truth, or `value` has no meaning where it is read.
    pub(super) fn case_of(
        &mut self,
        test: Meant<'m, W>,
        value: impl FnOnce(&mut Self, &mut W) -> Meaning<'m, W>,
        w: &mut W,
    ) -> Result<Case<'m, W>, Why> {
        todo!()
    }

    /// The value of the first case `next` gives whose test holds, of the
    /// type `ty`. Where each test up to the first that holds is known, it
    /// is that case's value, and `next` is asked no further. No case holds
    /// where each is known not to. Else the domain chooses among them all.
    ///
    /// # Errors
    /// A case `next` gives has no meaning, or no case holds, which is a
    /// value of `ty` evaluation does not read.
    pub(super) fn first_holding(
        &mut self,
        ty: TyId,
        covers: bool,
        mut next: impl FnMut(&mut Self, &mut W) -> Option<Result<Case<'m, W>, Why>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }
}

/// A case of a choice: skipped where its test is known false, else its test
/// and its value.
pub(super) enum Case<'m, W: Theory<'m>> {
    Skipped,
    Taken {
        test: Meant<'m, W>,
        value: Meant<'m, W>,
    },
}
