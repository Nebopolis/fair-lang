//! Declared-range evaluation: the tuples a ranged rule ranges over, ordered
//! by the line each value is declared on and evaluated through [`Interpreted`].

use fair_base::Name;
use fair_lang_base::Reported;
use fair_names::symbols::Sym;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::Graded as _;
use fair_sema::route::DeclaredRange;
use fair_syntax::NodeRef;
use fair_value::{NoValue, Partial};

use crate::interp::interpreted::Interpreted;

/// One value the design declares of a std record, as [`Interpreted`]
/// memoizes it: the value, the line it is written on, and what it computes to.
#[derive(Debug)]
pub(crate) struct RangeValue {
    pub(crate) sym: Sym,
    pub(crate) at: Option<NodeRef>,
    pub(crate) value: Result<Partial, NoValue>,
}

/// One value the design declares of a ranged rule's record.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InRange<'m> {
    range: DeclaredRange<'m>,
    of: &'m RangeValue,
}

impl<'m> InRange<'m> {
    /// The value, as the declaration that declares it.
    #[must_use]
    pub(crate) fn declared(&self) -> Declared<'m, Any> {
        todo!()
    }

    /// The line it is written on, none where no line declares it.
    #[must_use]
    pub(crate) fn at(&self) -> Option<NodeRef> {
        todo!()
    }

    /// What it computes to, or why it has no value.
    ///
    /// # Errors
    /// It has no value, as the error says.
    pub(crate) fn value(&self) -> Result<&'m Partial, &'m NoValue> {
        todo!()
    }

    /// The error this value holds, if any.
    fn error(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// The tuples of the rule's values whose latest-declared member is on
    /// this value's line, or the unlined pool where no line declares it.
    #[must_use]
    pub(crate) fn latest(&self, within: &'m Interpreted) -> RangeAt<'m> {
        todo!()
    }
}

/// Its record's declared values by the line each is written on: those
/// of no line first, then each line in order, and within a line the
/// order declared, as `within` evaluates them.
fn values<'m>(
    range: DeclaredRange<'m>,
    within: &'m Interpreted,
) -> impl ExactSizeIterator<Item = InRange<'m>> + Clone + use<'m> {
    todo!()
}

/// The tuples of a ranged rule's values whose latest-declared member is on
/// `line`, or the tuples of values no line declares where `line` is none.
/// Equal by the rule and `line`.
#[derive(Clone, Copy, Debug)]
pub struct RangeAt<'m> {
    range: DeclaredRange<'m>,
    line: Option<NodeRef>,
    /// The first error held by a value declared on `line`, none for the
    /// unlined pool or where every value on `line` has none.
    failure: Option<&'m Reported>,
    /// The interpretation its range's values were evaluated in.
    within: &'m Interpreted,
}

impl PartialEq for RangeAt<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for RangeAt<'_> {}

impl<'m> RangeAt<'m> {
    /// The ranged rule these tuples are asked of.
    #[must_use]
    pub fn rule(&self) -> Declared<'m, kind::Rule> {
        todo!()
    }

    /// The tuples of values no line declares.
    #[must_use]
    pub(crate) const fn unlined(range: DeclaredRange<'m>, within: &'m Interpreted) -> RangeAt<'m> {
        todo!()
    }

    /// The tuples the model check asks `range` of, each by the line of its
    /// latest-declared member: one for each line that declares a value, in
    /// line order, then those of the values no line declares, where some
    /// value has no line or none is declared.
    pub fn each(
        range: DeclaredRange<'m>,
        within: &'m Interpreted,
    ) -> impl Iterator<Item = RangeAt<'m>> + use<'m> {
        todo!()
    }

    /// Groups sorted values `vals` into one [`RangeAt`] per distinct declaring
    /// line, followed by the unlined pool where any value has no line or none
    /// is declared.
    fn each_in(
        range: DeclaredRange<'m>,
        within: &'m Interpreted,
        vals: impl ExactSizeIterator<Item = InRange<'m>>,
    ) -> Vec<RangeAt<'m>> {
        todo!()
    }

    /// The line its latest-declared value is written on, none for the
    /// tuples of values no line declares.
    #[must_use]
    pub const fn line(&self) -> Option<NodeRef> {
        todo!()
    }

    /// The error a goal of its tuples rests on: the first error held by a
    /// value declared on its line, none for the tuples of values no line
    /// declares.
    #[must_use]
    pub const fn failure(&self) -> Option<&'m Reported> {
        todo!()
    }

    /// Each tuple of the rule's values whose latest member is on `last`'s
    /// line, or of values no line declares where `last` is none, one member
    /// for each of the rule's names.
    pub fn tuples(&self) -> impl Iterator<Item = RangeTuple<'m>> + use<'m> {
        todo!()
    }
}

/// One tuple of a ranged rule's values, a member for each of its names in order.
#[derive(Clone, Debug)]
pub struct RangeTuple<'m> {
    range: DeclaredRange<'m>,
    members: Vec<InRange<'m>>,
}

impl<'m> RangeTuple<'m> {
    /// The ranged rule's head the tuple is of.
    pub(crate) const fn range(&self) -> &DeclaredRange<'m> {
        todo!()
    }

    /// The members, in the order of the rule's names.
    #[must_use]
    pub(crate) fn members(&self) -> &[InRange<'m>] {
        todo!()
    }

    /// Each of the rule's names with the value the tuple binds to it, in
    /// order.
    #[must_use]
    pub fn bound(&self) -> Box<[(Name, Declared<'m, Any>)]> {
        todo!()
    }

    /// Why the first member that has no value has none, bound to its model;
    /// none where each has one.
    #[must_use]
    pub fn unvalued(&self) -> Option<fair_sema::model::value::ModelNoValue<'m>> {
        todo!()
    }
}

/// Each tuple of `width` places over the first `pool` members, as their
/// indices, the last place varying fastest, that has a member at or after
/// `marked`: the tuples a walk of every tuple would give, less those with
/// no such member.
pub(crate) struct OnLast {
    pool: usize,
    marked: usize,
    next: Option<Vec<usize>>,
}

impl OnLast {
    pub(crate) fn new(pool: usize, marked: usize, width: usize) -> OnLast {
        todo!()
    }
}

impl Iterator for OnLast {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fair_base::Name;
    use fair_sema::model::declared::kind;
    use fair_value::{EvalValue, Partial};

    use super::{InRange, RangeAt, RangeValue};
    use crate::interp::interpreted::Interpreted;

    #[test]
    fn latest_on_unlined_value_equals_unlined_pool() {
        todo!()
    }

    #[test]
    fn two_values_on_one_line_give_one_range_goal() {
        todo!()
    }

    #[test]
    fn failure_records_first_line_error_and_none_for_unlined() {
        todo!()
    }
}
