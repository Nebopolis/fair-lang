//! The ends a type states of the ints that are values of it, so a type that
//! has few is asked of each.

use fair_terms::{Form, LocalRef, Logic, MemberIn, Operation, Ordered, TermRef};
use fair_types::kind::TyId;
use fair_value::ValueOf;

use crate::eval::{Evaluator, Vocabulary};

use super::parts::Says;
use super::session::{Interpreting, Standing};

/// The least and the greatest int that may be of a type, each none where the
/// type states none that has a value.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(crate) struct Ends {
    pub(crate) least: Option<i128>,
    pub(crate) most: Option<i128>,
}

impl Ends {
    const fn from(least: Option<i128>) -> Ends {
        todo!()
    }

    const fn to(most: Option<i128>) -> Ends {
        todo!()
    }

    /// Those of what is within both.
    fn and(self, other: Ends) -> Ends {
        todo!()
    }

    /// Those of what is within one or the other.
    fn or(self, other: Ends) -> Ends {
        todo!()
    }
}

impl<'m, V: Vocabulary<'m>, Over: Standing<'m>> Interpreting<'m, Evaluator<'m, V>, Over> {
    /// The ends `ty` states of its values whole: each value of it is within
    /// them, and not each int within them is one.
    pub(crate) fn ends(&mut self, ty: TyId, w: &mut Evaluator<'m, V>) -> Ends {
        todo!()
    }

    /// The ends `term`, a condition on the int `it`, states of it.
    fn ends_said(&mut self, term: TermRef<'m>, it: LocalRef<'m>, w: &mut Evaluator<'m, V>) -> Ends {
        todo!()
    }

    /// The least int that is not below `term`, a number or a collection of
    /// them that does not read `it`.
    fn least_at(
        &mut self,
        term: TermRef<'m>,
        it: LocalRef<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Option<i128> {
        todo!()
    }

    /// The greatest int that is not above it.
    fn most_at(
        &mut self,
        term: TermRef<'m>,
        it: LocalRef<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Option<i128> {
        todo!()
    }

    /// The number `term` is, or those it holds: none where it reads `it` or
    /// has no value.
    fn numbers_at(
        &mut self,
        term: TermRef<'m>,
        it: LocalRef<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Option<Vec<fair_lang_base::Rational>> {
        todo!()
    }
}
