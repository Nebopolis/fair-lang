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

/// One value the design declares of a record, as [`Interpreted`] memoizes
/// it: the value, the line it is written on, and what it computes to.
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
        self.range.owner().declaration(self.of.sym)
    }

    /// The line it is written on, none where no line declares it.
    #[must_use]
    pub(crate) fn at(&self) -> Option<NodeRef> {
        self.of.at
    }

    /// What it computes to, or why it has no value.
    ///
    /// # Errors
    /// It has no value, as the error says.
    pub(crate) fn value(&self) -> Result<&'m Partial, &'m NoValue> {
        self.of.value.as_ref()
    }

    /// The error this value holds, if any.
    fn error(&self) -> Option<&'m Reported> {
        self.of.value.as_ref().err().and_then(NoValue::error)
    }

    /// The tuples of the rule's values whose latest-declared member is on
    /// this value's line, or the unlined pool where no line declares it.
    #[must_use]
    pub(crate) fn latest(&self, within: &'m Interpreted) -> RangeAt<'m> {
        let line = self.at();
        RangeAt {
            range: self.range,
            line,
            failure: line.and_then(|_| self.error()),
            within,
        }
    }
}

/// Its record type's (or union of record types') declared values by the line
/// each is written on: those of no line first, then each line in order, and
/// within a line the order declared, as `within` evaluates them.
fn values<'m>(range: DeclaredRange<'m>, within: &'m Interpreted) -> Vec<InRange<'m>> {
    let model = range.owner();
    let signed = model.signed();
    let mut records: Vec<_> = signed
        .types()
        .ty(range.head().ty)
        .arms_of()
        .into_iter()
        .filter_map(fair_types::kind::Ty::laid_out_by)
        .collect();
    records.sort_unstable();
    records.dedup();
    let multi = records.len() > 1;
    let mut out: Vec<InRange<'m>> = records
        .into_iter()
        .flat_map(|record| {
            let decl = model.handle::<kind::Record>(record);
            within
                .range_values(decl)
                .iter()
                .filter(|of| signed.declares(of.sym, range.head().ty))
                .map(|of| InRange { range, of })
        })
        .collect();
    if multi {
        out.sort_by_key(|one| (one.at(), one.of.sym));
    }
    out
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
        self.range.rule() == other.range.rule() && self.line == other.line
    }
}

impl Eq for RangeAt<'_> {}

impl<'m> RangeAt<'m> {
    /// The ranged rule these tuples are asked of.
    #[must_use]
    pub fn rule(&self) -> Declared<'m, kind::Rule> {
        self.range.rule()
    }

    /// The tuples of values no line declares.
    #[must_use]
    pub(crate) const fn unlined(range: DeclaredRange<'m>, within: &'m Interpreted) -> RangeAt<'m> {
        RangeAt {
            range,
            line: None,
            failure: None,
            within,
        }
    }

    /// The tuples the model check asks `range` of, each by the line of its
    /// latest-declared member: one for each line that declares a value, in
    /// line order, then those of the values no line declares, where some
    /// value has no line or none is declared.
    pub fn each(
        range: DeclaredRange<'m>,
        within: &'m Interpreted,
    ) -> impl Iterator<Item = RangeAt<'m>> + use<'m> {
        Self::each_in(range, within, values(range, within).into_iter()).into_iter()
    }

    /// Groups sorted values `vals` into one [`RangeAt`] per distinct declaring
    /// line, followed by the unlined pool where any value has no line or none
    /// is declared.
    fn each_in(
        range: DeclaredRange<'m>,
        within: &'m Interpreted,
        vals: impl ExactSizeIterator<Item = InRange<'m>>,
    ) -> Vec<RangeAt<'m>> {
        let mut all_lined = vals.len() > 0;
        let mut each: Vec<RangeAt<'m>> = Vec::new();
        let mut last_line: Option<NodeRef> = None;
        for value in vals {
            if let Some(at) = value.at() {
                if last_line != Some(at) {
                    last_line = Some(at);
                    each.push(value.latest(within));
                } else if let Some(last) = each.last_mut()
                    && last.failure.is_none()
                {
                    last.failure = value.error();
                }
            } else {
                all_lined = false;
            }
        }
        if !all_lined {
            each.push(RangeAt::unlined(range, within));
        }
        each
    }

    /// The line its latest-declared value is written on, none for the
    /// tuples of values no line declares.
    #[must_use]
    pub const fn line(&self) -> Option<NodeRef> {
        self.line
    }

    /// The error a goal of its tuples rests on: the first error held by a
    /// value declared on its line, none for the tuples of values no line
    /// declares.
    #[must_use]
    pub const fn failure(&self) -> Option<&'m Reported> {
        self.failure
    }

    /// Each tuple of the rule's values whose latest member is on `last`'s
    /// line, or of values no line declares where `last` is none, one member
    /// for each of the rule's names.
    pub fn tuples(&self) -> impl Iterator<Item = RangeTuple<'m>> + use<'m> {
        let vals = values(self.range, self.within);
        let last = self.line();
        let pool = vals.partition_point(|value| match (value.at(), last) {
            (None, _) => true,
            (Some(at), Some(last)) => at <= last,
            (Some(_), None) => false,
        });
        let marked = match last {
            Some(last) => vals.partition_point(|value| value.at() < Some(last)),
            None => 0,
        };
        let range = self.range;
        let width = range.names().count();
        OnLast::new(pool, marked, width).map(move |tuple| RangeTuple {
            range,
            members: tuple.iter().map(|at| vals[*at]).collect(),
        })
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
        &self.range
    }

    /// The members, in the order of the rule's names.
    #[must_use]
    pub(crate) fn members(&self) -> &[InRange<'m>] {
        &self.members
    }

    /// Each of the rule's names with the value the tuple binds to it, in
    /// order.
    #[must_use]
    pub fn bound(&self) -> Box<[(Name, Declared<'m, Any>)]> {
        (self.range.names())
            .cloned()
            .zip(self.members.iter().map(InRange::declared))
            .collect()
    }

    /// Why the first member that has no value has none, bound to its model;
    /// none where each has one.
    #[must_use]
    pub fn unvalued(&self) -> Option<fair_sema::model::value::ModelNoValue<'m>> {
        let model = self.range.owner();
        let why = self
            .members
            .iter()
            .find_map(|member| member.value().err())?;
        Some(fair_sema::model::value::ModelNoValue::new(
            model,
            why.clone(),
        ))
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
        let mut first = vec![0; width];
        if let Some(last) = first.last_mut() {
            *last = marked;
        }
        OnLast {
            pool,
            marked,
            next: (marked < pool && width > 0).then_some(first),
        }
    }
}

impl Iterator for OnLast {
    type Item = Vec<usize>;

    fn next(&mut self) -> Option<Vec<usize>> {
        let tuple = self.next.take()?;
        let width = tuple.len();
        let mut after = tuple.clone();
        for place in (0..width).rev() {
            if after[place] + 1 >= self.pool {
                continue;
            }
            after[place] += 1;
            after[place + 1..].fill(0);
            // The last place takes the first marked member where no place before it has one.
            if !after.iter().any(|member| *member >= self.marked) {
                after[width - 1] = self.marked;
            }
            self.next = Some(after);
            break;
        }
        Some(tuple)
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
        let text = "# fair\nuse std.view { view }\nuse std.world { declared }\n\
            record task { n: int }\n\
            deliver.page readme { path = \"../README.md\", covers = { task } }\n\
            view left { of = task, at = page { doc = readme }, shows = [n], by = { n }, page = 10 }\n\
            rule r_all_paged must then ∀ v ∈ declared(view) · v.page ≠ none\n";
        let built = fair_deliver::fixture::design(&[("a/x.fair", text)]);
        let within = Interpreted::for_test(Arc::clone(built.interpreted.model()));
        let model = within.model();
        let rule_name = fair_base::fixed!(Name, "r_all_paged");
        let Some(range) = model
            .every::<kind::Rule>()
            .find(|rule| *rule.name() == rule_name)
            .and_then(|rule| rule.ranged())
        else {
            panic!("ranged rule r_all_paged not found");
        };
        let Some(left_val) = model
            .declared_by_design::<kind::Value>()
            .find(|val| *val.name() == fair_base::fixed!(Name, "left"))
        else {
            panic!("value left not found");
        };
        let unlined_entry = RangeValue {
            sym: left_val.sym(),
            at: None,
            value: Ok(Partial::Whole(EvalValue::Truth(true))),
        };
        let in_range = InRange {
            range,
            of: &unlined_entry,
        };
        let from_latest = in_range.latest(&within);
        let pool = RangeAt::unlined(range, &within);
        assert_eq!(from_latest, pool);
        assert_eq!(from_latest.line(), None);

        let grouped = RangeAt::each_in(range, &within, std::iter::once(in_range));
        assert_eq!(grouped, vec![pool]);
    }

    #[test]
    fn two_values_on_one_line_give_one_range_goal() {
        let text = "# fair\nuse std.view { view }\nuse std.world { declared }\n\
            record task { n: int }\n\
            deliver.page readme { path = \"../README.md\", covers = { task } }\n\
            view left { of = task, at = page { doc = readme }, shows = [n] }\n\
            view right { of = task, at = page { doc = readme }, shows = [n] }\n\
            rule r_all_paged must then ∀ v ∈ declared(view) · v.page ≠ none\n";
        let built = fair_deliver::fixture::design(&[("a/x.fair", text)]);
        let within = Interpreted::for_test(Arc::clone(built.interpreted.model()));
        let model = within.model();
        let rule_name = fair_base::fixed!(Name, "r_all_paged");
        let Some(range) = model
            .every::<kind::Rule>()
            .find(|rule| *rule.name() == rule_name)
            .and_then(|rule| rule.ranged())
        else {
            panic!("ranged rule r_all_paged not found");
        };
        let vals: Vec<_> = model
            .declared_by_design::<kind::Value>()
            .filter(|val| {
                *val.name() == fair_base::fixed!(Name, "left")
                    || *val.name() == fair_base::fixed!(Name, "right")
            })
            .collect();
        assert_eq!(vals.len(), 2);
        let shared_line = vals[0].at();
        assert!(shared_line.is_some());

        let entries = [
            RangeValue {
                sym: vals[0].sym(),
                at: shared_line,
                value: Ok(Partial::Whole(EvalValue::Truth(true))),
            },
            RangeValue {
                sym: vals[1].sym(),
                at: shared_line,
                value: Ok(Partial::Whole(EvalValue::Truth(true))),
            },
        ];
        let in_ranges: Vec<InRange<'_>> = entries.iter().map(|of| InRange { range, of }).collect();
        assert_eq!(in_ranges[0].latest(&within), in_ranges[1].latest(&within));
        let grouped = RangeAt::each_in(range, &within, in_ranges.into_iter());
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].line(), shared_line);
    }

    #[test]
    fn failure_records_first_line_error_and_none_for_unlined() {
        let text = "# fair\nuse std.view { view }\nuse std.world { declared }\n\
            record task { n: int }\n\
            deliver.page readme { path = \"../README.md\", covers = { task } }\n\
            view left { of = task, at = page { doc = readme }, shows = [n] }\n\
            view right { of = task, at = page { doc = readme }, shows = [n] }\n\
            rule r_all_paged must then ∀ v ∈ declared(view) · v.page ≠ none\n";
        let built = fair_deliver::fixture::design(&[("a/x.fair", text)]);
        let within = Interpreted::for_test(Arc::clone(built.interpreted.model()));
        let model = within.model();
        let rule_name = fair_base::fixed!(Name, "r_all_paged");
        let Some(range) = model
            .every::<kind::Rule>()
            .find(|rule| *rule.name() == rule_name)
            .and_then(|rule| rule.ranged())
        else {
            panic!("ranged rule r_all_paged not found");
        };
        let vals: Vec<_> = model
            .declared_by_design::<kind::Value>()
            .filter(|val| {
                *val.name() == fair_base::fixed!(Name, "left")
                    || *val.name() == fair_base::fixed!(Name, "right")
            })
            .collect();
        assert_eq!(vals.len(), 2);
        let shared_line = vals[0].at();
        assert!(shared_line.is_some());
        let span = model.span(shared_line.unwrap_or_else(|| panic!("shared line")));
        let first_err = fair_lang_base::Reported::new(
            fair_lang_base::error_code!(fair_sema::codes::MachinesCode::Shape),
            span,
            "first error".into(),
        );
        let second_err = fair_lang_base::Reported::new(
            fair_lang_base::error_code!(fair_sema::codes::MachinesCode::Shape),
            span,
            "second error".into(),
        );
        let entries = [
            RangeValue {
                sym: vals[0].sym(),
                at: None,
                value: Err(fair_value::NoValue::Error(second_err.clone())),
            },
            RangeValue {
                sym: vals[0].sym(),
                at: shared_line,
                value: Ok(Partial::Whole(EvalValue::Truth(true))),
            },
            RangeValue {
                sym: vals[1].sym(),
                at: shared_line,
                value: Err(fair_value::NoValue::Error(first_err.clone())),
            },
            RangeValue {
                sym: vals[1].sym(),
                at: shared_line,
                value: Err(fair_value::NoValue::Error(second_err)),
            },
        ];
        let in_ranges: Vec<InRange<'_>> = entries.iter().map(|of| InRange { range, of }).collect();
        let grouped = RangeAt::each_in(range, &within, in_ranges.into_iter());
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].line(), shared_line);
        assert_eq!(grouped[0].failure(), Some(&first_err));
        assert_eq!(grouped[1].line(), None);
        assert_eq!(grouped[1].failure(), None);
    }
}
