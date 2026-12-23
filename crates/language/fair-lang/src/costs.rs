//! What the cost check reads of each command `via cost.budget`, each placed
//! where it is written, and the listing of them costliest first.

use std::fmt;

use fair_base::{Located, NodeKey, NodePath, Plainly};
use fair_check::CommandCost;
use serde::{Serialize, Serializer};

use super::Design;
use crate::region::{Region, Regions};

/// One command's reads, with where it is written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Placed {
    at: Located,
    key: Option<NodeKey>,
    cost: CommandCost,
}

/// Each command the cost check weighs, by its rank and then its name. Its
/// `Display` is a table of each command's rank, grade, and of the worst
/// product whose judgment sets that grade, how many factors it multiplies,
/// each as often as its power, and the order of magnitude its hints state,
/// then the command and where it is written and that product; below it,
/// the worst product against its budget of each other unit, each regime the
/// product rests on and why each tolerance that accepts it does. Its JSON
/// is a list of one object of those for each.
#[derive(Clone, Debug)]
pub struct Costs(Vec<Placed>);

/// Read-only structured view of one command weighed by the cost check.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CostEntry<'a> {
    /// Keyed node of the budgeted command, when the ids table keys it.
    pub key: Option<NodeKey>,
    /// Fully qualified command path.
    pub command: &'a NodePath,
    /// Cost rank across all budgeted commands (`1` is costliest).
    pub rank: usize,
    /// Weighed abstract `.fair` cost growth and tolerance details, or `None` when unweighed.
    pub weighed: Option<WeighedCost<'a>>,
}

/// Read-only structured view of a weighed command's abstract `.fair` cost growth and tolerances.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WeighedCost<'a> {
    /// Grade label (`"in_budget"`, `"tolerated"`, or breach kind).
    pub grade: String,
    /// Number of multiplied growth factors (counting powers).
    pub factors: u32,
    /// Estimated order of magnitude (`~10^n`) when hints provide one.
    pub magnitude: Option<i64>,
    /// Plain rendering of the worst abstract `.fair` product setting the grade.
    pub worst: String,
    /// Plain renderings of regimes the worst product rests on.
    pub regimes: Vec<String>,
    /// Written `cost.tolerate { why = "..." }` rationales accepting the product.
    pub tolerated: &'a [String],
}

impl Costs {
    /// Structured read-only entries for every command in this cost listing, in rank order.
    #[must_use]
    pub fn entries(&self) -> Vec<CostEntry<'_>> {
        self.0
            .iter()
            .map(|Placed { key, cost, .. }| CostEntry {
                key: *key,
                command: &cost.command,
                rank: cost.rank,
                weighed: cost.weighed.as_ref().map(|weighed| WeighedCost {
                    grade: weighed.grade.to_string(),
                    factors: weighed.factors,
                    magnitude: weighed.magnitude,
                    worst: Plainly(&weighed.worst).to_string(),
                    regimes: weighed
                        .regimes
                        .iter()
                        .map(|regime| Plainly(regime).to_string())
                        .collect(),
                    tolerated: &weighed.tolerated,
                }),
            })
            .collect()
    }
}

/// `cost` placed in `design`, none where no design file holds it.
pub(crate) fn placed(design: &Design, cost: &CommandCost) -> Option<Placed> {
    let keyed = design.keyed();
    Some(Placed {
        at: keyed.located(design.modelled().span(cost.node))?,
        key: design.key_at(cost.node),
        cost: cost.clone(),
    })
}

impl Design {
    /// Each command `via cost.budget` in `region`, a folder with the folders
    /// in it or a node with the nodes under it, or the whole design, by its
    /// rank, as the cost check weighs it before any accept or expect.
    #[must_use]
    pub fn costs(&self, region: Option<&Region>) -> Costs {
        let under = match region {
            Some(Region(Regions::Node(key))) => Some(self.under(*key)),
            Some(Region(Regions::Folder(_))) | None => None,
        };
        let holds = |placed: &&Placed| match region {
            None => true,
            Some(Region(Regions::Folder(folder))) => {
                (placed.at.file.as_fair()).is_some_and(|path| path.folder().lies_in(folder))
            }
            Some(Region(Regions::Node(_))) => (placed.key)
                .is_some_and(|key| under.as_ref().is_some_and(|under| under.contains(&key))),
        };
        let mut listed: Vec<Placed> = self.costed().iter().filter(holds).cloned().collect();
        listed.sort_by_key(|placed| (placed.cost.rank, placed.cost.command.clone()));
        Costs(listed)
    }
}

impl fmt::Display for Costs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return writeln!(f, "no command is via cost.budget here");
        }
        writeln!(
            f,
            "{:>4} {:<11} {:>7} {:>6}  command at: worst product",
            "rank", "grade", "factors", "~10^"
        )?;
        for Placed { at, cost, .. } in &self.0 {
            let Some(weighed) = &cost.weighed else {
                writeln!(
                    f,
                    "{:>4} {:<11} {:>7} {:>6}  {} {at}",
                    cost.rank, "unweighed", "-", "-", cost.command
                )?;
                continue;
            };
            let magnitude = weighed
                .magnitude
                .map_or_else(|| "-".to_owned(), |n| n.to_string());
            writeln!(
                f,
                "{:>4} {:<11} {:>7} {:>6}  {} {at}: {}",
                cost.rank,
                weighed.grade,
                weighed.factors,
                magnitude,
                cost.command,
                Plainly(&weighed.worst),
            )?;
            for (unit, said) in &weighed.others {
                writeln!(f, "{:>32}{unit}: {}", "", Plainly(said))?;
            }
            for regime in &weighed.regimes {
                writeln!(f, "{:>32}regime: {}", "", Plainly(regime))?;
            }
            for why in &weighed.tolerated {
                writeln!(f, "{:>32}tolerated: {why}", "")?;
            }
        }
        Ok(())
    }
}

/// One command of a listing as its JSON writes it, null where the check
/// does not weigh it.
#[derive(Serialize)]
struct Row<'c> {
    command: &'c NodePath,
    at: String,
    rank: usize,
    grade: String,
    unit: Option<String>,
    factor_count: Option<u32>,
    magnitude: Option<i64>,
    worst: Option<String>,
    others: Vec<Other>,
    regimes: Vec<String>,
    tolerated: Vec<&'c String>,
}

/// The worst product against its budget of another unit than the one that sets a command's grade.
#[derive(Serialize)]
struct Other {
    unit: String,
    worst: String,
}

impl Serialize for Costs {
    fn serialize<S: Serializer>(&self, out: S) -> Result<S::Ok, S::Error> {
        let rows: Vec<Row<'_>> = (self.0.iter())
            .map(|Placed { at, cost, .. }| {
                let weighed = cost.weighed.as_ref();
                Row {
                    command: &cost.command,
                    at: at.to_string(),
                    rank: cost.rank,
                    grade: weighed.map_or_else(|| "unweighed".to_owned(), |w| w.grade.to_string()),
                    unit: weighed.map(|weighed| weighed.unit.to_string()),
                    factor_count: weighed.map(|weighed| weighed.factors),
                    magnitude: weighed.and_then(|weighed| weighed.magnitude),
                    worst: weighed.map(|weighed| Plainly(&weighed.worst).to_string()),
                    others: (weighed.into_iter())
                        .flat_map(|weighed| &weighed.others)
                        .map(|(unit, said)| Other {
                            unit: unit.to_string(),
                            worst: Plainly(said).to_string(),
                        })
                        .collect(),
                    regimes: (weighed.into_iter())
                        .flat_map(|weighed| &weighed.regimes)
                        .map(|regime| Plainly(regime).to_string())
                        .collect(),
                    tolerated: (weighed.into_iter())
                        .flat_map(|weighed| &weighed.tolerated)
                        .collect(),
                }
            })
            .collect();
        rows.serialize(out)
    }
}

#[cfg(test)]
mod tests {
    use fair_base::{DesignFile, DesignPath};
    use fair_form::Format as _;

    use crate::{Declarations, Design, DesignText, Std, fixture};

    #[test]
    fn costs_entries_exposes_structured_weighed_and_tolerated_info() {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
        let std = Std::load(&declarations).expect("std");
        let path: DesignPath = "demo/costed.fair".parse().expect("design path");
        let source = r#"# fair
use std.cost

pub record Item { id: int via cost.key, weight: int }
pub record Store { items: set[Item] }
  via cost.table
  pub op scan_pairs(self) → int = count a ∈ self.items · (∃ b ∈ self.items · a.id = b.id)
    via cost.budget { all = true }
    via cost.tolerate { why = "small bounded table", blowup = { Store.items } }
"#;
        let text = DesignText::read_bytes(source.as_bytes()).expect("design text");
        let unkeyed = Design::load(
            &std,
            [(DesignFile::fair(path.clone()), text.clone())]
                .into_iter()
                .collect(),
        );
        let ids = unkeyed
            .minted(None)
            .expect("mint ids")
            .files()
            .get(&fair_base::TextFile::Ids)
            .cloned()
            .flatten()
            .expect("minted ids");
        let design = Design::load(
            &std,
            [(DesignFile::fair(path), text), (DesignFile::IDS, ids)]
                .into_iter()
                .collect(),
        );
        let costs = design.costs(None);
        assert!(
            !design.has_found(),
            "Design::costs must compute command costs without running the full design check"
        );
        let entries = costs.entries();
        assert_eq!(entries.len(), 1, "expected 1 budgeted command: {entries:?}");
        let entry = &entries[0];
        assert!(entry.key.is_some());
        assert_eq!(entry.command.to_string(), "demo.Store.scan_pairs");
        assert_eq!(entry.rank, 1);
        let weighed = entry.weighed.as_ref().expect("weighed cost");
        assert!(
            weighed.factors >= 2,
            "quadratic scan has >=2 factors: {weighed:?}"
        );
        assert_ne!(weighed.worst, "");
        assert_eq!(weighed.tolerated, &["small bounded table".to_owned()]);
    }
}
