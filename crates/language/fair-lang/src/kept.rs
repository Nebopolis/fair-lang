//! What one check of a design showed, kept so that the next asks only what a
//! change since reaches.
//!
//! A goal that broke or was not decided is asked again, so what is wrong with
//! a design always comes from an answer of the check that says it. One that asks
//! whether some value meets a contract, and was not decided, is told by no finding:
//! it is kept too, since the same work ends the same way.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, DesignFile, Digest, NodePath, WordsOf};
use fair_check::{Asking, Before, HeldBy, LeftOpen};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use serde::{Deserialize, Serialize};

use crate::goals::{Alike, GoalName, named};
use crate::{BlockerKind, Design, DesignFiles, DesignText, EvidenceKind, Ledger, LedgerRow};

/// The digest of each file of a design's text.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct TextSums(BTreeMap<DesignFile, Digest>);

impl TextSums {
    /// Those of `design`.
    #[must_use]
    pub fn of(design: &Design) -> TextSums {
        let texts = design.files().texts().iter();
        let sums = texts.map(|(file, text)| {
            let sum = Digest::of(text.text().as_bytes());
            (DesignFile::from(file.clone()), sum)
        });
        TextSums(sums.collect())
    }

    /// How many files `other` has with the same text.
    #[must_use]
    pub fn alike(&self, other: &TextSums) -> usize {
        let files = self.0.iter();
        files
            .filter(|(file, sum)| other.0.get(file) == Some(sum))
            .count()
    }
}

/// What one check of a design showed. Another build of the checker may ask
/// other goals or answer them another way, so it is read by the build that
/// wrote it alone.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Shown {
    /// The std the design was read over, with the projects it imports.
    over: Digest,
    /// The text checked.
    files: BTreeMap<DesignFile, String>,
    /// How many rows its ledger had.
    rows: usize,
    /// Each goal that holds, by its row.
    goals: BTreeMap<usize, GoalHeld>,
    /// Each question of a contract with no answer, by its row.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    open: BTreeMap<usize, GoalOpen>,
}

/// A place that keeps what checks showed between runs. What it cannot read or
/// keep costs the time of a check, and changes nothing the check says. It is
/// asked while the design's goals are decided, so it asks the design for no
/// finding and no goal, which would wait on itself.
pub trait KeepsChecks: Send + Sync {
    /// What the check that read the text nearest to that of `design` showed.
    fn nearest(&self, design: &Design) -> Option<Shown>;

    /// Keeps `shown`, what the check of `design` showed.
    fn keep(&self, design: &Design, shown: &Shown);
}

/// A goal that holds.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct GoalHeld {
    /// The line it is on and the step it is asked across, by which a later
    /// check knows it reads the row as it was written.
    at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    step: Option<String>,
    /// What it holds by, as [`HeldBy`] has it.
    by: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    laws: Vec<NodePath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    assumed: Vec<NodePath>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stated: Vec<NodePath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    said: Option<WordsOf<Cited, ()>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unproved: Option<NodePath>,
}

impl GoalHeld {
    /// The goal of `row`, none where it does not hold.
    fn of(row: &LedgerRow) -> Option<GoalHeld> {
        let held = row.holds_by()?;
        Some(GoalHeld {
            at: row.at.to_string(),
            step: row.step().map(|step| fair_base::Plainly(step).to_string()),
            by: held.evidence.to_string(),
            laws: held.laws,
            assumed: held.assumed,
            stated: held.stated,
            said: held.said.map(|said| WordsOf::new((), said)),
            unproved: held.unproved,
        })
    }

    /// What it holds by. None where this build knows no such evidence.
    fn by(&self) -> Option<HeldBy> {
        Some(HeldBy {
            evidence: EvidenceKind::named(&self.by)?,
            laws: self.laws.clone(),
            assumed: self.assumed.clone(),
            stated: self.stated.clone(),
            said: self.said.as_ref().map(|said| said.text().clone()),
            unproved: self.unproved.clone(),
        })
    }
}

/// A question whether some value meets a contract that was not decided.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
struct GoalOpen {
    /// The line it is on, by which a later check knows it reads the row as it was written.
    at: String,
    /// What left it undecided, as [`BlockerKind`] has it, none where the checker faulted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    said: Option<WordsOf<Cited, ()>>,
}

impl GoalOpen {
    /// The question of `row`, none where it asks another or was answered.
    fn of(row: &LedgerRow) -> Option<GoalOpen> {
        let open = row.left_open()?;
        Some(GoalOpen {
            at: row.at.to_string(),
            by: open.by.map(|by| by.to_string()),
            said: open.said.map(|said| WordsOf::new((), said)),
        })
    }

    /// Why it was left open. None where this build knows no such blocker.
    fn why(&self) -> Option<LeftOpen> {
        let by = match &self.by {
            Some(by) => Some(BlockerKind::named(by)?),
            None => None,
        };
        let said = self.said.as_ref().map(|said| said.text().clone());
        Some(LeftOpen { by, said })
    }
}

/// How many goals share each name.
fn counts(names: &BTreeMap<usize, GoalName>) -> BTreeMap<&Alike, usize> {
    let mut counts = BTreeMap::new();
    for (alike, _) in names.values() {
        *counts.entry(alike).or_insert(0) += 1;
    }
    counts
}

impl Shown {
    /// What the check of `design` showed, whose ledger is `ledger`. None where
    /// a file of it does not read, since the check then asks less than it can.
    pub(crate) fn of(design: &Design, ledger: &Ledger) -> Option<Shown> {
        if !design.unread().is_empty() || design.has_version_mismatch() {
            return None;
        }
        let rows = ledger.rows();
        let each = || rows.iter().enumerate();
        let goals = each().filter_map(|(nth, row)| Some((nth, GoalHeld::of(row)?)));
        let open = each().filter_map(|(nth, row)| Some((nth, GoalOpen::of(row)?)));
        let texts = design.files().texts().iter();
        let files = texts.map(|(file, text)| (file.clone().into(), text.text().to_owned()));
        Some(Shown {
            over: design.std().text_sum(),
            files: files.collect(),
            rows: rows.len(),
            goals: goals.collect(),
            open: open.collect(),
        })
    }

    /// The line and the step of what is kept of the row `row`.
    fn stood(&self, row: usize) -> Option<(&str, Option<&str>)> {
        let held = self.goals.get(&row);
        let held = held.map(|held| (held.at.as_str(), held.step.as_deref()));
        held.or_else(|| Some((self.open.get(&row)?.at.as_str(), None)))
    }

    /// The text checked. None where it is no design's.
    fn files(&self) -> Option<DesignFiles> {
        let each = self.files.iter().map(|(file, text)| {
            let text = DesignText::read_bytes(text.as_bytes()).ok()?;
            Some((file.clone(), text))
        });
        each.collect()
    }

    /// The goals of `was`, the design it was of, by their rows. None where
    /// they are not those it was written of.
    fn asked_of(&self, was: &Design) -> Option<BTreeMap<usize, GoalName>> {
        let asked = Asking::of(was).ok()?;
        let mut names = BTreeMap::new();
        let mut known = 0;
        for (goal, name) in named(was, &asked) {
            if let Some(stood) = self.stood(goal.row) {
                let at = crate::found::whereabouts(was, goal.span).to_string();
                if (at.as_str(), name.0.2.as_deref()) != stood {
                    return None;
                }
                known += 1;
            }
            names.insert(goal.row, name);
        }
        let kept = self.goals.len() + self.open.len();
        (known == kept && asked.rows() == self.rows).then_some(names)
    }

    /// What is kept of each goal `asking` asks of `design` that no change since
    /// reaches, by its row. None where the reach of the change is not known. A
    /// file that does not read any more is a change of all that stood in it.
    pub(crate) fn still(
        &self,
        design: &Design,
        asking: &Asking<'_, Design>,
    ) -> Option<Vec<(usize, Before)>> {
        if design.has_version_mismatch() || self.over != design.std().text_sum() {
            return None;
        }
        let was = design.load_again(self.files()?.lying_at(design.files().home().clone()));
        let before = self.asked_of(&was)?;
        let impact = crate::compare::impact(&was, design)?;
        let reached: BTreeSet<usize> = asking.reached(&impact).map(|goal| goal.row).collect();
        let held = self.goals.iter();
        let held = held.filter_map(|(row, held)| Some((*row, Before::Held(held.by()?))));
        let open = self.open.iter();
        let open = open.filter_map(|(row, open)| Some((*row, Before::LeftOpen(open.why()?))));
        let mut stood: BTreeMap<&GoalName, Before> = (held.chain(open))
            .filter_map(|(row, stood)| Some((before.get(&row)?, stood)))
            .collect();
        // One that is evaluated costs less to ask than to keep.
        let quick = asking.goals().filter(|goal| goal.goal.is_fast_eval());
        let quick: BTreeSet<usize> = quick.map(|goal| goal.row).collect();
        let now = named(design, asking).map(|(goal, name)| (goal.row, name));
        let now: BTreeMap<usize, GoalName> = now.collect();
        // Goals that share a name are told apart by their order alone, so they
        // are taken where all of them stand as they did.
        let (counted_before, counted) = (counts(&before), counts(&now));
        let moved = reached.iter().filter_map(|row| Some(&now.get(row)?.0));
        let moved: BTreeSet<&Alike> = moved.collect();
        let still = now.iter().filter_map(|(row, name)| {
            let alike = &name.0;
            let is_kept = !moved.contains(alike)
                && !quick.contains(row)
                && counted_before.get(alike) == counted.get(alike);
            let stood = if is_kept { stood.remove(name) } else { None };
            Some((*row, stood?))
        });
        Some(still.collect())
    }
}
