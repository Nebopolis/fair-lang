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
        Ends { least, most: None }
    }

    const fn to(most: Option<i128>) -> Ends {
        Ends { least: None, most }
    }

    /// Those of what is within both.
    fn and(self, other: Ends) -> Ends {
        let tighter = |one: Option<i128>, other: Option<i128>, of: fn(i128, i128) -> i128| {
            one.zip(other)
                .map_or(one.or(other), |(one, other)| Some(of(one, other)))
        };
        Ends {
            least: tighter(self.least, other.least, i128::max),
            most: tighter(self.most, other.most, i128::min),
        }
    }

    /// Those of what is within one or the other.
    fn or(self, other: Ends) -> Ends {
        Ends {
            least: self.least.zip(other.least).map(|(a, b)| a.min(b)),
            most: self.most.zip(other.most).map(|(a, b)| a.max(b)),
        }
    }
}

impl<'m, V: Vocabulary<'m>, Over: Standing<'m>> Interpreting<'m, Evaluator<'m, V>, Over> {
    /// The ends `ty` states of its values whole: each value of it is within
    /// them, and not each int within them is one.
    pub(crate) fn ends(&mut self, ty: TyId, w: &mut Evaluator<'m, V>) -> Ends {
        let mut ends = Ends::default();
        for says in self.says_whole(ty) {
            let Says::Asks(ask) = says else { continue };
            let Ok(Some(condition)) = self.model.bodies().open(ask.refine) else {
                continue;
            };
            let Some(it) = condition.itself() else {
                continue;
            };
            let said = self.callee(Vec::new(), |s| s.ends_said(condition.root(), it, w));
            ends = ends.and(said);
        }
        self.clear_goal();
        ends
    }

    /// The ends `term`, a condition on the int `it`, states of it.
    fn ends_said(&mut self, term: TermRef<'m>, it: LocalRef<'m>, w: &mut Evaluator<'m, V>) -> Ends {
        let is_it =
            |term: TermRef<'m>| matches!(term.same_value().form(), Form::Local(one) if one == it);
        let Form::Op(condition) = term.form() else {
            return Ends::default();
        };
        match condition {
            Operation::Logic(Logic::And, [one, other]) => {
                (self.ends_said(one, it, w)).and(self.ends_said(other, it, w))
            }
            Operation::Logic(Logic::Or, [one, other]) => {
                (self.ends_said(one, it, w)).or(self.ends_said(other, it, w))
            }
            Operation::Order(op, _, [left, right]) => {
                let up = matches!(op, Ordered::Less | Ordered::AtMost);
                match (is_it(left), is_it(right)) {
                    (true, false) if up => Ends::to(self.most_at(right, it, w)),
                    (true, false) => Ends::from(self.least_at(right, it, w)),
                    (false, true) if up => Ends::from(self.least_at(left, it, w)),
                    (false, true) => Ends::to(self.most_at(left, it, w)),
                    _ => Ends::default(),
                }
            }
            Operation::Equal(_, _, [left, right]) => {
                let other = match (is_it(left), is_it(right)) {
                    (true, false) => right,
                    (false, true) => left,
                    _ => return Ends::default(),
                };
                Ends {
                    least: self.least_at(other, it, w),
                    most: self.most_at(other, it, w),
                }
            }
            Operation::Member { elem, of, .. } if is_it(elem) => match of {
                MemberIn::Range(range) => Ends {
                    least: self.least_at(range.low, it, w),
                    most: self.most_at(range.high, it, w),
                },
                MemberIn::Collection(of, _) => Ends {
                    least: self.least_at(of, it, w),
                    most: self.most_at(of, it, w),
                },
                MemberIn::Type(..) => Ends::default(),
            },
            _ => Ends::default(),
        }
    }

    /// The least int that is not below `term`, a number or a collection of
    /// them that does not read `it`.
    fn least_at(
        &mut self,
        term: TermRef<'m>,
        it: LocalRef<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Option<i128> {
        let each = self.numbers_at(term, it, w)?;
        each.into_iter().map(fair_lang_base::Rational::ceil).min()
    }

    /// The greatest int that is not above it.
    fn most_at(
        &mut self,
        term: TermRef<'m>,
        it: LocalRef<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Option<i128> {
        let each = self.numbers_at(term, it, w)?;
        each.into_iter().map(fair_lang_base::Rational::floor).max()
    }

    /// The number `term` is, or those it holds: none where it reads `it` or
    /// has no value.
    fn numbers_at(
        &mut self,
        term: TermRef<'m>,
        it: LocalRef<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Option<Vec<fair_lang_base::Rational>> {
        let reads_it = |one: TermRef<'m>| matches!(one.form(), Form::Local(local) if local == it);
        if term.descendants().into_iter().any(reads_it) {
            return None;
        }
        match Self::whole_of(self.meant(term, w)).ok()? {
            ValueOf::Num(n) => Some(vec![n]),
            ValueOf::List(each) => each.iter().map(ValueOf::as_num).collect(),
            ValueOf::Set(each) => each.iter().map(ValueOf::as_num).collect(),
            _ => None,
        }
    }
}
