//! What the check of a design says of each small change of it.
//!
//! A line that can say something else with no rule or type the worse for it
//! is a line that nothing the design claims rests on.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};
use std::ops::ControlFlow;
use std::sync::OnceLock;

use fair_base::{DesignPath, FolderPath, NodeKey};
use fair_check::{AskedGoal, Asking};
use fair_syntax::Change;

use crate::checked::FindingPlace;
use crate::region::Regions;
use crate::same::changed_keys;
use crate::{Design, Error, FindingKey, NodeName, ProverLimits, Region, RowOutcome};

/// What the check of a design says of one small change of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Met {
    /// The changed text does not read, or a check of it that asks no goal
    /// finds something.
    Refused,
    /// A rule or a type breaks.
    Breaks,
    /// Nothing breaks, and something that was shown is not.
    Undecided,
    /// All that was shown is.
    Unnoticed,
    /// No goal reads the line.
    Unread,
}

impl Met {
    /// Whether the change stands with nothing said against it.
    #[must_use]
    pub const fn is_unnoticed(self) -> bool {
        todo!()
    }
}

/// A small change of a design, with what its check says of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Poked {
    /// The file changed.
    pub file: DesignPath,
    /// The line changed, from 1.
    pub line: Option<NonZeroU32>,
    /// The innermost keyed node the line is of.
    pub node: Option<(NodeKey, NodeName)>,
    /// The line as it is written.
    pub says: String,
    /// What is changed in it.
    pub was: String,
    /// What that becomes, empty where it goes.
    pub becomes: String,
    /// What the check says.
    pub met: Met,
}

impl fmt::Display for Poked {
    /// Its line's number, what stands for what in it, and the line as written.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// What the check of a design says of each small change of some of its lines.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pokes {
    /// Each change, in the order of their places.
    pub poked: Vec<Poked>,
    /// The nodes with a goal the check does not show of the design as it
    /// stands, so that no change was held to it.
    pub unshown: Vec<NodeName>,
}

/// The changes of one node.
#[derive(Default)]
struct OfNode<'p> {
    poked: Vec<&'p Poked>,
}

impl OfNode<'_> {
    fn count(&self, met: impl Fn(Met) -> bool) -> usize {
        todo!()
    }
}

/// Each node some change of goes unnoticed, by its file, with those changes
/// where some goal reads the node, and then how many changes met what.
impl fmt::Display for Pokes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A goal, the same in each change of its design: the node it is about or is
/// written in, its form, the step it is asked across, and which of the goals
/// alike in all three it is.
type Goal = (FindingPlace, &'static str, Option<String>, usize);

/// What it took to show a goal of the design as it stands: the least of
/// [`WORK`] that showed it, by its place there, and then how long that took.
type Took = (usize, u64);

/// The work a goal gets, the first that shows it. Nearly every goal shows
/// with the first, and one that a change leaves with no proof spends all it
/// gets.
const WORK: [u64; 2] = [
    ProverLimits::DEFAULT_WORK_BUDGET / 40,
    ProverLimits::DEFAULT_WORK_BUDGET,
];

fn limits(work: usize) -> ProverLimits {
    todo!()
}

/// The small changes of a design, to be held to its check one at a time, in
/// any order and side by side.
pub struct Poking<'d> {
    design: &'d Design,
    changes: Vec<(DesignPath, Change)>,
    asking: Asking<'d, Design>,
    /// What the check finds of the design as it stands with no goal decided.
    found: BTreeMap<FindingKey, usize>,
    stands: BTreeMap<Goal, Stands>,
}

/// A goal of the design as it stands.
struct Stands {
    row: usize,
    /// What it took to show, none where it is not shown. A goal no change
    /// reaches is not asked.
    took: OnceLock<Option<Took>>,
}

/// Each goal `asking` asks of `design`, by what names it in each change of it.
fn named<'a, 'd>(
    design: &'d Design,
    asking: &'a Asking<'d, Design>,
) -> impl Iterator<Item = (AskedGoal<'a, 'd>, Goal)> {
    todo!()
}

/// How many findings the checks of `asking` make with no goal decided, by their
/// code and what they are about. A change moves what is written after it, so
/// where in a node one stands does not tell it from another.
fn found(asking: &Asking<'_, Design>) -> BTreeMap<FindingKey, usize> {
    todo!()
}

impl Design {
    /// The small changes of the lines of `region`, a folder with those in it or
    /// a node, or of the whole design where none is given.
    ///
    /// # Errors
    /// Std lacks a declaration the checks read.
    pub fn poking(&self, region: Option<&Region>) -> Result<Poking<'_>, Error> {
        todo!()
    }

    /// The small changes that the change from `before` to this design may have
    /// left unnoticed: those of the lines of each node that changed, and of each
    /// node that one that changed or went read before it, through any number of
    /// reads, in the folders the change is of. Of those, [`Poking::leaves`] over
    /// `before` tells the ones that went unnoticed there too.
    ///
    /// # Errors
    /// Std lacks a declaration the checks read.
    pub fn poking_since(&self, before: &Design) -> Result<Poking<'_>, Error> {
        todo!()
    }

    fn poking_of(&self, changes: Vec<(DesignPath, Change)>) -> Result<Poking<'_>, Error> {
        todo!()
    }

    /// Each small change of a line of `region`, with the file it is of.
    fn changes_in(&self, region: Option<&Region>) -> Vec<(DesignPath, Change)> {
        todo!()
    }
}

impl Poking<'_> {
    /// How many changes there are.
    #[must_use]
    pub fn count(&self) -> usize {
        todo!()
    }

    /// The change `nth`, in the order of their places, with what the check of
    /// the design with it made says. None where there are not so many.
    ///
    /// # Errors
    /// Std lacks a declaration the checks read.
    pub fn poke(&self, nth: usize) -> Result<Option<Poked>, Error> {
        todo!()
    }

    /// `change` of the file `path` in words, with what the check says of it.
    fn told(&self, path: &DesignPath, change: &Change, met: Met) -> Option<Poked> {
        todo!()
    }

    /// Whether this design leaves the change `poked` of another one unnoticed
    /// too: it holds one that puts the same in the place of the same in the same
    /// line of the same node, and nothing its check shows rests on that.
    ///
    /// # Errors
    /// Std lacks a declaration the checks read.
    pub fn leaves(&self, poked: &Poked) -> Result<bool, Error> {
        todo!()
    }

    /// `poked`, what [`Poking::poke`] gave of each change, as one report.
    #[must_use]
    pub fn reported(&self, poked: Vec<Poked>) -> Pokes {
        todo!()
    }

    /// What it takes to show `goal` of the design as it stands, none where the
    /// check does not. A goal the design does not ask as it stands took nothing.
    fn took(&self, goal: &Goal) -> Option<Took> {
        todo!()
    }

    /// What the check says of the design with `change` made in the file `path`.
    fn met(&self, path: &DesignPath, change: &Change) -> Result<Met, Error> {
        todo!()
    }
}

const fn std_fault(why: fair_names::standard::StdError) -> Error {
    todo!()
}

/// `text` on one line.
fn one_line(text: &str) -> String {
    todo!()
}
