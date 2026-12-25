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
        todo!()
    }
}

/// `cost` placed in `design`, none where no design file holds it.
pub(crate) fn placed(design: &Design, cost: &CommandCost) -> Option<Placed> {
    todo!()
}

impl Design {
    /// Each command `via cost.budget` in `region`, a folder with the folders
    /// in it or a node with the nodes under it, or the whole design, by its
    /// rank, as the cost check weighs it before any accept or expect.
    #[must_use]
    pub fn costs(&self, region: Option<&Region>) -> Costs {
        todo!()
    }
}

impl fmt::Display for Costs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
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
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use fair_base::{DesignFile, DesignPath};
    use fair_form::Format as _;

    use crate::{Declarations, Design, DesignText, Std, fixture};

    #[test]
    fn costs_entries_exposes_structured_weighed_and_tolerated_info() {
        todo!()
    }
}
