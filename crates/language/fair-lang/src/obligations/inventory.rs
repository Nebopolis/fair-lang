//! Rules in a deliverable, including the ones from which the compiler derives no statement.

use std::fmt;

use fair_base::NodeKey;
use fair_check::RuleShape;
use fair_names::language::Warrant;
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
        let exclusion = if !rule.is_must() {
            Some(Exclusion::Advisory)
        } else if rule.warrant() == Some(Warrant::Fact) {
            Some(Exclusion::Assumption)
        } else if decl_is_outside_code(self.modelled(), rule.any()) {
            Some(Exclusion::OutsideCode)
        } else if rule.route().is_some_and(|route| route.over_model()) {
            Some(Exclusion::ModelOnly)
        } else {
            None
        };
        if let Some(reason) = RuleShape::first(rule) {
            RuleDecision::Invalid { reason, exclusion }
        } else if let Some(reason) = exclusion {
            RuleDecision::Excluded { reason }
        } else {
            RuleDecision::Included
        }
    }
}

impl RuleInventory {
    pub(super) fn record(
        &mut self,
        node: NodeKey,
        id: String,
        decision: RuleDecision,
    ) -> &mut RuleSource {
        match decision {
            RuleDecision::Included => self.parents += 1,
            RuleDecision::Invalid { exclusion, .. } => {
                self.invalid += 1;
                self.excluded += usize::from(exclusion.is_some());
            }
            RuleDecision::Excluded { .. } => self.excluded += 1,
            RuleDecision::Unresolved => self.unresolved += 1,
        }
        self.sources.push_mut(RuleSource {
            node,
            id,
            decision,
            condition: Vec::new(),
            conjuncts: Vec::new(),
            leaves: Vec::new(),
            sides: Vec::new(),
        })
    }

    pub(super) fn finish(&mut self) {
        self.declared = self.sources.len();
        self.sources
            .sort_by(|a, b| (&a.id, a.node).cmp(&(&b.id, b.node)));
        self.leaves = self.sources.iter().map(|source| source.leaves.len()).sum();
        self.sides = self.sources.iter().map(|source| source.sides.len()).sum();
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
        let RuleDecision::Invalid {
            reason: RuleShape::TautologicalSubexpression,
            exclusion,
        } = self.decision
        else {
            return;
        };
        let claim = parts.premised();
        let clauses: Vec<_> = claim
            .consequent
            .conjuncts()
            .into_iter()
            .filter(|term| !term.is_tautology() && !term.is_contradiction())
            .collect();
        self.condition = claim
            .premise
            .iter()
            .filter_map(|&term| design.said(term))
            .collect();
        self.conjuncts = clauses
            .iter()
            .filter_map(|&term| design.said(term))
            .collect();
        if exclusion.is_some() || clauses.is_empty() {
            return;
        }
        let statement = design.rule_statement(rule, parts, self.node);
        let retained = DerivedObligation {
            id: self.id.clone(),
            node: statement.node,
            key: Some(self.node),
            kind: statement.kind,
            source: statement.tag.to_owned(),
            spec: statement.whole,
            condition: self.condition.clone(),
        };
        let terms = claim.premise.into_iter().chain(clauses).collect();
        let inputs = claim.inputs.iter().map(|var| var.ty()).collect();
        put(
            out,
            retained,
            Some(Term::MixedRule {
                rule,
                terms,
                inputs,
            }),
        );
    }
}

/// Name the leaf from its parent and path, retaining that same path for a preview.
pub(super) fn leaf_id(parent: &str, steps: &[Step<'_>], source: Option<&mut RuleSource>) -> String {
    let path: Vec<_> = steps
        .iter()
        .map(|step| Choice {
            place: step.place,
            arm: step.arm,
        })
        .collect();
    let steps: Vec<_> = path
        .iter()
        .map(|step| format!("{}.{}", step.place, step.arm))
        .collect();
    let id = format!("{parent}@{}", steps.join("/"));
    if let Some(source) = source {
        source.leaves.push(RuleLeaf {
            id: id.clone(),
            path,
        });
    }
    id
}

impl fmt::Display for RuleDecision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::Included => return f.write_str("included"),
            Self::Unresolved => return f.write_str("unresolved"),
            Self::Excluded { reason } => reason,
            Self::Invalid { reason, exclusion } => {
                write!(f, "invalid ({})", reason.code())?;
                let Some(exclusion) = exclusion else {
                    return Ok(());
                };
                f.write_str("\t")?;
                exclusion
            }
        };
        f.write_str(match reason {
            Exclusion::Advisory => "excluded (advisory)",
            Exclusion::Assumption => "excluded (assumption)",
            Exclusion::OutsideCode => "excluded (outside code)",
            Exclusion::ModelOnly => "excluded (model only)",
        })
    }
}

impl fmt::Display for RuleInventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "sources\t{} rules\t{} included parents\t{} leaves\t{} constant sides\t{} excluded\t{} invalid\t{} unresolved",
            self.declared,
            self.parents,
            self.leaves,
            self.sides,
            self.excluded,
            self.invalid,
            self.unresolved
        )?;
        for source in &self.sources {
            writeln!(
                f,
                "source\t{}\tnode {}\t{}",
                source.id, source.node, source.decision
            )?;
            for clause in &source.conjuncts {
                write!(f, "conjunct\t{}\t", source.id)?;
                if !source.condition.is_empty() {
                    write!(f, "{} ⇒ ", source.condition.join(" ∧ "))?;
                }
                writeln!(f, "{clause}")?;
            }
            for leaf in &source.leaves {
                writeln!(f, "leaf\t{}\tparent {}", leaf.id, source.id)?;
            }
            for side in &source.sides {
                writeln!(f, "side\t{side}\tparent {}", source.id)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::tests::{keyed_design, mixed_rules};
    use super::{Choice, Exclusion, RuleDecision, RuleShape};
    use crate::Design;

    fn nodes(design: &Design) -> BTreeSet<fair_base::NodeKey> {
        design
            .parts()
            .iter()
            .filter_map(|part| part.as_node().map(|node| node.key))
            .collect()
    }

    #[test]
    fn each_skipped_rule_has_a_reason_and_the_remaining_claim_cannot_run() {
        let design = mixed_rules();
        let scope = nodes(&design);
        let (_, rules) = design.sort_deliverable(&scope);
        assert_eq!((rules.declared, rules.parents, rules.invalid), (3, 1, 2));
        let [literal, law, mixed] = rules.sources.as_slice() else {
            panic!("{rules:?}")
        };
        assert_eq!(
            literal.decision,
            RuleDecision::Invalid {
                reason: RuleShape::LiteralOnly,
                exclusion: None
            }
        );
        assert_eq!(law.decision, RuleDecision::Included);
        assert_eq!(
            mixed.decision,
            RuleDecision::Invalid {
                reason: RuleShape::TautologicalSubexpression,
                exclusion: None
            }
        );
        assert_eq!(mixed.conjuncts, ["is_fast(m) ⇔ m = Mode.fast"]);
    }

    #[test]
    fn an_unresolved_claim_is_distinct_from_an_assumption_or_advice() {
        let design = keyed_design(
            "# fair
use std.observed { fact, outside }
component belt
  via outside
pub fn step(n: int) → int
rule r_advice should then ∀ n ∈ int · step(n) > n
rule r_assumed must then ∀ n ∈ int · step(n) ≥ n
  via fact { of = belt, source = \"its manual\" }
rule r_unknown must then missing(0) > 0
",
        );
        let (statements, rules) = design.sort_deliverable(&nodes(&design));
        assert!(statements.is_empty(), "{statements:?}");
        assert_eq!(
            (rules.declared, rules.excluded, rules.unresolved),
            (3, 2, 1)
        );
        assert_eq!(
            rules.sources[0].decision,
            RuleDecision::Excluded {
                reason: Exclusion::Advisory
            }
        );
        assert_eq!(
            rules.sources[1].decision,
            RuleDecision::Excluded {
                reason: Exclusion::Assumption
            }
        );
        assert_eq!(rules.sources[2].decision, RuleDecision::Unresolved);
    }

    #[test]
    fn a_mixed_assumption_keeps_its_error_and_clause_without_assigning_them() {
        let design = keyed_design(
            "# fair
use std.observed { fact, outside }
component belt
  via outside
pub fn step(n: int) → int
rule r_step must then ∀ n ∈ int · step(n) > n ∧ n = n
  via fact { of = belt, source = \"its manual\" }
",
        );
        let (statements, rules) = design.sort_deliverable(&nodes(&design));
        assert_eq!(statements, []);
        assert_eq!((rules.declared, rules.excluded, rules.invalid), (1, 1, 1));
        let shown = rules.to_string();
        assert!(
            shown.contains("assumption") && shown.contains("shapes.tautology"),
            "{shown}"
        );
        assert!(shown.contains("step(n) > n"), "{shown}");
    }

    #[test]
    fn the_rule_inventory_keeps_the_premise_of_a_mixed_rule() {
        let design = keyed_design(
            "# fair
pub fn step(n: int) → int
rule r_step must then ∀ n ∈ int · n > 0 ⇒ (step(n) > n ∧ n = n)
",
        );
        let (_, rules) = design.sort_deliverable(&nodes(&design));
        let shown = rules.to_string();
        assert!(
            shown.lines().any(|line| line.starts_with("conjunct\t")
                && line.contains("n > 0")
                && line.contains("step(n) > n")),
            "{shown}"
        );
    }

    #[test]
    fn a_discarded_tautology_cannot_require_its_helper() {
        let design = keyed_design(
            "# fair
pub fn step(n: int) → int
fn invert(n: int) → int = 0 - n
rule r_step must then ∀ n ∈ int · step(n) > n ∧ invert(n) = invert(n)
",
        );
        let (statements, _) = design.sort_deliverable(&nodes(&design));
        let row = |id| {
            statements
                .iter()
                .find(|row| row.statement.id == id)
                .expect("statement")
        };
        assert_eq!(row("branch:a.invert").class, crate::Class::Design);
        assert_eq!(row("rule:a.r_step").class, crate::Class::Surface);
    }

    #[test]
    fn one_parent_owns_the_nested_paths_and_both_constant_sides() {
        let design = keyed_design(
            "# fair
pub const LIMIT: int = 2
pub fn step(n: int) → int
rule r_step must then ∀ n ∈ int · (
  match n > LIMIT
  | true → step(n) < n
  | false → (match n = 0 | true → step(n) = 0 | false → step(n) > n)
)
",
        );
        let asked = design.asked_obligations(&BTreeSet::new());
        let parent = asked
            .iter()
            .find(|ob| ob.node == "a.r_step")
            .expect("asked whole");
        let scope = [parent.key.expect("rule key")].into();
        let (statements, rules) = design.sort_deliverable(&scope);
        assert_eq!((rules.parents, rules.leaves, rules.sides), (1, 3, 2));
        let [rule] = rules.sources.as_slice() else {
            panic!("{rules:?}")
        };
        assert_eq!(rule.id, parent.id);
        assert_eq!(Some(rule.node), parent.key);
        assert_eq!(
            rule.leaves[1].path,
            [Choice { place: 0, arm: 1 }, Choice { place: 0, arm: 0 }]
        );
        for id in rule.leaves.iter().map(|leaf| &leaf.id).chain(&rule.sides) {
            assert!(
                statements
                    .iter()
                    .any(|row| row.statement.id == *id && row.statement.key == parent.key)
            );
        }
    }
}
