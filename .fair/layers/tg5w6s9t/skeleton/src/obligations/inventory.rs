//! Rules in a deliverable, including the ones from which the compiler derives no statement.

use std::fmt;

use fair_base::NodeKey;
use fair_check::RuleShape;
use fair_names::language::Discharge;
use fair_sema::form::KeptRule;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::term::Opened;
use serde::Serialize;

use super::{Set, Step, Term, decl_is_outside_code, put};
use crate::{DerivedObligation, Design};

/// The source rules, their disposition and the statements of each, before assignment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct RuleInventory {
    declared: usize,
    parents: usize,
    leaves: usize,
    sides: usize,
    excluded: usize,
    invalid: usize,
    unresolved: usize,
    sources: Vec<RuleSource>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct RuleSource {
    id: String,
    node: NodeKey,
    #[serde(flatten)]
    decision: RuleDecision,
    condition: Vec<String>,
    conjuncts: Vec<String>,
    leaves: Vec<RuleLeaf>,
    pub(super) sides: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct RuleLeaf {
    id: String,
    path: Vec<Choice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
struct Choice {
    place: usize,
    arm: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum RuleDecision {
    Included,
    Excluded {
        reason: Exclusion,
    },
    Invalid {
        #[serde(serialize_with = "fair_base::__derived::write_word")]
        reason: RuleShape,
        #[serde(skip_serializing_if = "Option::is_none")]
        exclusion: Option<Exclusion>,
    },
    Unresolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Exclusion {
    Advisory,
    Assumption,
    OutsideCode,
    ModelOnly,
}

impl Design {
    /// The compiler takes only included rules. The preview retains the reason for the rest.
    pub(super) fn rule_decision(&self, rule: Declared<'_, kind::Rule>) -> RuleDecision {
        todo!()
    }
}

impl RuleInventory {
    pub(super) fn record(
        &mut self,
        node: NodeKey,
        id: String,
        decision: RuleDecision,
    ) -> &mut RuleSource {
        todo!()
    }

    pub(super) fn finish(&mut self) {
        todo!()
    }
}

impl RuleSource {
    /// Keep what the rule still asks, under its original quantification and premise.
    pub(super) fn retain_clauses<'s>(
        &mut self,
        design: &Design,
        rule: Declared<'s, kind::Rule>,
        parts: &Opened<'s, KeptRule>,
        out: &mut Set<'s>,
    ) {
        todo!()
    }
}

/// Name the leaf from its parent and path, retaining that same path for a preview.
pub(super) fn leaf_id(parent: &str, steps: &[Step<'_>], source: Option<&mut RuleSource>) -> String {
    todo!()
}

impl fmt::Display for RuleDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for RuleInventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::tests::{keyed_design, mixed_rules};
    use super::{Choice, Exclusion, RuleDecision, RuleShape};
    use crate::Design;

    fn nodes(design: &Design) -> BTreeSet<fair_base::NodeKey> {
        todo!()
    }

    #[test]
    fn each_skipped_rule_has_a_reason_and_the_remaining_claim_cannot_run() {
        todo!()
    }

    #[test]
    fn an_unresolved_claim_is_distinct_from_an_assumption_or_advice() {
        todo!()
    }

    #[test]
    fn a_mixed_assumption_keeps_its_error_and_clause_without_assigning_them() {
        todo!()
    }

    #[test]
    fn the_rule_inventory_keeps_the_premise_of_a_mixed_rule() {
        todo!()
    }

    #[test]
    fn a_discarded_tautology_cannot_require_its_helper() {
        todo!()
    }

    #[test]
    fn one_parent_owns_the_nested_paths_and_both_constant_sides() {
        todo!()
    }
}
