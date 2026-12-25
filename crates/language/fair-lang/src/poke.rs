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
        match self {
            Met::Unnoticed | Met::Unread => true,
            Met::Refused | Met::Breaks | Met::Undecided => false,
        }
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
        if let Some(line) = self.line {
            write!(f, "{line}: ")?;
        }
        if self.becomes.is_empty() {
            write!(f, "without `{}`", self.was)?;
        } else {
            write!(f, "with `{}` for `{}`", self.becomes, self.was)?;
        }
        write!(f, " in `{}`", self.says)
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
        self.poked.iter().filter(|one| met(one.met)).count()
    }
}

/// Each node some change of goes unnoticed, by its file, with those changes
/// where some goal reads the node, and then how many changes met what.
impl fmt::Display for Pokes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut nodes: Vec<OfNode<'_>> = Vec::new();
        for one in &self.poked {
            match nodes.last_mut().filter(|last| {
                (last.poked.first())
                    .is_some_and(|first| (&first.file, &first.node) == (&one.file, &one.node))
            }) {
                Some(last) => last.poked.push(one),
                None => nodes.push(OfNode { poked: vec![one] }),
            }
        }
        for node in &nodes {
            let (Some(first), all) = (node.poked.first(), node.poked.len()) else {
                continue;
            };
            let unnoticed = node.count(Met::is_unnoticed);
            if unnoticed == 0 {
                continue;
            }
            write!(f, "{}", first.file)?;
            if let Some((_, name)) = &first.node {
                write!(f, " {}", name.cited())?;
            }
            if node.count(|met| met == Met::Unread) == unnoticed {
                writeln!(
                    f,
                    ": no goal reads it, so {unnoticed} of {all} changes go unnoticed"
                )?;
                continue;
            }
            writeln!(f, ": {unnoticed} of {all} changes go unnoticed")?;
            for one in node.poked.iter().filter(|one| one.met.is_unnoticed()) {
                writeln!(f, "  {one}")?;
            }
        }
        for name in &self.unshown {
            writeln!(
                f,
                "no change is held to {}, which the check does not show",
                name.cited()
            )?;
        }
        let count = |met: Met| self.poked.iter().filter(|one| one.met == met).count();
        write!(
            f,
            "{} changes: {} break a rule or a type, {} leave a goal undecided, {} are refused before any goal is asked, {} go unnoticed, {} of them where no goal reads",
            self.poked.len(),
            count(Met::Breaks),
            count(Met::Undecided),
            count(Met::Refused),
            count(Met::Unnoticed) + count(Met::Unread),
            count(Met::Unread),
        )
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
    let work = (WORK.get(work).copied()).and_then(NonZeroU64::new);
    ProverLimits::defaults().with_work_budget(work.unwrap_or(NonZeroU64::MIN))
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
    let mut alike: BTreeMap<(FindingPlace, &'static str, Option<String>), usize> = BTreeMap::new();
    asking.goals().map(move |asked| {
        let step = (asked.step.as_ref()).map(|step| fair_base::Plainly(step).to_string());
        let place = crate::found::place(design, asked.node).owner().clone();
        let form = asked.goal.form();
        let nth = alike
            .entry((place.clone(), form, step.clone()))
            .and_modify(|nth| *nth += 1)
            .or_insert(0);
        let goal = (place, form, step, *nth);
        (asked, goal)
    })
}

/// How many findings the checks of `asking` make with no goal decided, by their
/// code and what they are about. A change moves what is written after it, so
/// where in a node one stands does not tell it from another.
fn found(asking: &Asking<'_, Design>) -> BTreeMap<FindingKey, usize> {
    let mut out = BTreeMap::new();
    for one in asking.findings().iter() {
        *out.entry(crate::found::finding(&one).key().without_line())
            .or_insert(0) += 1;
    }
    out
}

impl Design {
    /// The small changes of the lines of `region`, a folder with those in it or
    /// a node, or of the whole design where none is given.
    ///
    /// # Errors
    /// Std lacks a declaration the checks read.
    pub fn poking(&self, region: Option<&Region>) -> Result<Poking<'_>, Error> {
        self.poking_of(self.changes_in(region))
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
        let moved = changed_keys(before, self);
        let places = |design: &Design| -> BTreeMap<NodeKey, FolderPath> {
            (design.parts().iter())
                .filter_map(|part| Some((part.as_node()?.key, part.file.folder().clone())))
                .collect()
        };
        let (was, now) = (places(before), places(self));
        let folder = |key: &NodeKey| now.get(key).or_else(|| was.get(key));
        let folders: BTreeSet<&FolderPath> = moved.iter().filter_map(folder).collect();
        let stood = moved.iter().flat_map(|key| before.under(*key));
        let read = (before.uses().reached(stood).into_iter())
            .filter(|key| folder(key).is_some_and(|folder| folders.contains(folder)));
        let tried: BTreeSet<NodeKey> = (read.chain(moved.iter().copied()))
            .flat_map(|key| self.under(key))
            .collect();
        let mut changes = self.changes_in(None);
        changes.retain(|(_, change)| {
            (self.keyed().keyed_around(change.at)).is_some_and(|node| tried.contains(&node))
        });
        self.poking_of(changes)
    }

    fn poking_of(&self, changes: Vec<(DesignPath, Change)>) -> Result<Poking<'_>, Error> {
        let asking = Asking::of(self).map_err(std_fault)?;
        let stands = named(self, &asking)
            .map(|(asked, goal)| {
                let (row, took) = (asked.row, OnceLock::new());
                (goal, Stands { row, took })
            })
            .collect();
        Ok(Poking {
            design: self,
            changes,
            found: found(&asking),
            asking,
            stands,
        })
    }

    /// Each small change of a line of `region`, with the file it is of.
    fn changes_in(&self, region: Option<&Region>) -> Vec<(DesignPath, Change)> {
        let under = match region.map(|region| &region.0) {
            Some(Regions::Node(key)) => self.under(*key),
            Some(Regions::Folder(_)) | None => BTreeSet::new(),
        };
        let holds = |path: &DesignPath, change: &Change| match region.map(|region| &region.0) {
            None => true,
            Some(Regions::Folder(folder)) => path.folder().names().starts_with(folder.names()),
            Some(Regions::Node(_)) => {
                (self.keyed().keyed_around(change.at)).is_some_and(|node| under.contains(&node))
            }
        };
        (self.sheets())
            .flat_map(|sheet| {
                let changes = sheet.changes().into_iter();
                changes.map(move |change| (sheet.path.clone(), change))
            })
            .filter(|(path, change)| holds(path, change))
            .collect()
    }
}

impl Poking<'_> {
    /// How many changes there are.
    #[must_use]
    pub fn count(&self) -> usize {
        self.changes.len()
    }

    /// The change `nth`, in the order of their places, with what the check of
    /// the design with it made says. None where there are not so many.
    ///
    /// # Errors
    /// Std lacks a declaration the checks read.
    pub fn poke(&self, nth: usize) -> Result<Option<Poked>, Error> {
        let Some((path, change)) = self.changes.get(nth) else {
            return Ok(None);
        };
        let met = self.met(path, change)?;
        Ok(self.told(path, change, met))
    }

    /// `change` of the file `path` in words, with what the check says of it.
    fn told(&self, path: &DesignPath, change: &Change, met: Met) -> Option<Poked> {
        let keyed = self.design.keyed();
        let sheet = keyed.sheet(change.at.file())?;
        let node = keyed.keyed_around(change.at);
        Some(Poked {
            file: path.clone(),
            line: sheet.located(change.at.start() as usize).line,
            node: node.and_then(|key| Some((key, self.design.node_part(key)?.name()))),
            says: one_line(sheet.line_over(change.at)),
            was: one_line(sheet.text_over(change.at).unwrap_or_default()),
            becomes: one_line(&change.becomes),
            met,
        })
    }

    /// Whether this design leaves the change `poked` of another one unnoticed
    /// too: it holds one that puts the same in the place of the same in the same
    /// line of the same node, and nothing its check shows rests on that.
    ///
    /// # Errors
    /// Std lacks a declaration the checks read.
    pub fn leaves(&self, poked: &Poked) -> Result<bool, Error> {
        let of = |one: &Poked| one.node.as_ref().map(|(key, _)| *key);
        for (path, change) in &self.changes {
            let is_alike = self.told(path, change, poked.met).is_some_and(|one| {
                (of(&one), &one.says, &one.was, &one.becomes)
                    == (of(poked), &poked.says, &poked.was, &poked.becomes)
            });
            if is_alike && self.met(path, change)?.is_unnoticed() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `poked`, what [`Poking::poke`] gave of each change, as one report.
    #[must_use]
    pub fn reported(&self, poked: Vec<Poked>) -> Pokes {
        let unshown = (self.stands.iter()).filter(|(_, goal)| goal.took.get() == Some(&None));
        let nodes: BTreeSet<NodeKey> = unshown
            .filter_map(|((place, ..), _)| place.node())
            .collect();
        Pokes {
            poked,
            unshown: (nodes.into_iter())
                .filter_map(|key| Some(self.design.node_part(key)?.name()))
                .collect(),
        }
    }

    /// What it takes to show `goal` of the design as it stands, none where the
    /// check does not. A goal the design does not ask as it stands took nothing.
    fn took(&self, goal: &Goal) -> Option<Took> {
        let Some(stands) = self.stands.get(goal) else {
            return Some((0, 0));
        };
        *stands.took.get_or_init(|| {
            (0..WORK.len()).find_map(|work| {
                let mut took = None;
                self.asking.decide(limits(work), [stands.row], |row| {
                    if row.became().outcome().is_shown() {
                        took = Some((work, row.profile().map_or(0, |profile| profile.elapsed_us)));
                    }
                    ControlFlow::Break(())
                });
                took
            })
        })
    }

    /// What the check says of the design with `change` made in the file `path`.
    fn met(&self, path: &DesignPath, change: &Change) -> Result<Met, Error> {
        let design = self.design;
        let Some(files) = design.files().changed(path, [change]) else {
            return Ok(Met::Refused);
        };
        let changed = design.load_again(files);
        if changed.unread() != design.unread() {
            return Ok(Met::Refused);
        }
        let asking = Asking::of(&changed).map_err(std_fault)?;
        let is_new = |(key, count)| self.found.get(&key).is_none_or(|had| *had < count);
        if found(&asking).into_iter().any(is_new) {
            return Ok(Met::Refused);
        }
        let reached: BTreeSet<usize> = match crate::compare::impact(design, &changed) {
            Some(impact) => asking.reached(&impact).map(|goal| goal.row).collect(),
            None => asking.goals().map(|goal| goal.row).collect(),
        };
        let mut met = Met::Unread;
        // The cheapest first, since one that breaks ends it.
        let mut goals: BTreeSet<(Took, usize)> = BTreeSet::new();
        for (asked, goal) in named(&changed, &asking) {
            let is_reached = reached.contains(&asked.row);
            // Std's own rules read every design, whatever its lines say.
            if is_reached && !matches!(goal.0, FindingPlace::Std(_)) {
                met = Met::Unnoticed;
            }
            // One that is evaluated costs less to ask than to leave out.
            if is_reached || asked.goal.is_fast_eval() {
                goals.extend(self.took(&goal).map(|took| (took, asked.row)));
            }
        }
        for work in 0..WORK.len() {
            let rows = goals.iter().filter(|((took, _), _)| *took == work);
            asking.decide(limits(work), rows.map(|(_, row)| *row), |row| {
                let outcome = row.became().outcome();
                if outcome == RowOutcome::Breaks {
                    met = Met::Breaks;
                    return ControlFlow::Break(());
                }
                if !outcome.is_shown() {
                    met = Met::Undecided;
                }
                ControlFlow::Continue(())
            });
            if met == Met::Breaks {
                break;
            }
        }
        Ok(met)
    }
}

const fn std_fault(why: fair_names::standard::StdError) -> Error {
    Error(crate::error::Failed::Std(why))
}

/// `text` on one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
