//! How a check's run ended, which the checks save and the protocol sends.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Leaf;

/// How a check's run ended: passed, failed, or no verdict and why, saved as
/// its word in snake case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Leaf)]
#[serde(rename_all = "snake_case")]
pub enum CheckEnd {
    /// It passed.
    Passed,
    /// A program exited with a code other than 0, a signal, or an unread exit, the design check found an error or a warning, or the design did not read.
    Failed,
    /// It says nothing of what it ran on, so it is not kept.
    NoVerdict(NoVerdict),
}

impl CheckEnd {
    /// Whether it passed.
    #[must_use]
    pub const fn passed(&self) -> bool {
        matches!(self, CheckEnd::Passed)
    }

    /// Whether it failed with a verdict.
    #[must_use]
    pub const fn failed(&self) -> bool {
        matches!(self, CheckEnd::Failed)
    }

    /// Why it gave no verdict, none when it gave one.
    #[must_use]
    pub const fn no_verdict(&self) -> Option<NoVerdict> {
        match *self {
            CheckEnd::NoVerdict(why) => Some(why),
            CheckEnd::Passed | CheckEnd::Failed => None,
        }
    }

    /// The exit status a command that ran the check ends with: 0 passed, 1 failed, 2 no verdict, as CI reads it.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            CheckEnd::Passed => 0,
            CheckEnd::Failed => 1,
            CheckEnd::NoVerdict(_) => 2,
        }
    }

    /// Whether it says anything of the tree it ran on: a verdict does, and so does a run a person stopped, the timeout ended, that did not start, that found no design, or whose scope named nothing; a run the pool's stop, a lost thread, or git or the disk failing ended does not, so its check is still owed there.
    #[must_use]
    pub const fn of_tree(&self) -> bool {
        match self {
            CheckEnd::Passed
            | CheckEnd::Failed
            | CheckEnd::NoVerdict(
                NoVerdict::Stopped
                | NoVerdict::TimedOut
                | NoVerdict::Unrun
                | NoVerdict::NoDesign
                | NoVerdict::NoScope,
            ) => true,
            CheckEnd::NoVerdict(
                NoVerdict::PoolStopped | NoVerdict::Machine | NoVerdict::Unheard,
            ) => false,
        }
    }
}

/// Why a check gave no verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Leaf)]
#[serde(rename_all = "snake_case")]
pub enum NoVerdict {
    /// A person's choice on a stuck event stopped it.
    Stopped,
    /// It still ran at the check timeout.
    TimedOut,
    /// Its program did not start, or its slot or the shared target could not be set up.
    Unrun,
    /// The pool was stopping.
    PoolStopped,
    /// Git or the disk failed while the check read the tree, which says nothing of the tree. A design that does not read is no such fault: its check fails.
    Machine,
    /// Its run ended with no word of how, as when its thread failed.
    Unheard,
    /// The design check found no `.fair` file in the design folder.
    NoDesign,
    /// The design check was asked of a scope that names no folder or node of the design it read.
    NoScope,
}

impl NoVerdict {
    /// Whether the run itself failed without a verdict (machine error or lost thread), rather than a stop, timeout, or pool shutdown.
    #[must_use]
    pub const fn is_lost(self) -> bool {
        matches!(self, NoVerdict::Machine | NoVerdict::Unheard)
    }

    /// Whether a check run that gave this no-verdict is worth running once more before sticking its task: lost runs, timeouts, and setup or spawn failures retry; pool shutdown, a person's stop, and a missing design or scope do not.
    #[must_use]
    pub const fn retries(self) -> bool {
        matches!(
            self,
            NoVerdict::Machine | NoVerdict::Unheard | NoVerdict::Unrun | NoVerdict::TimedOut
        )
    }
}

/// A person reads `passed`, `failed`, or `no verdict` and why.
impl fmt::Display for CheckEnd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CheckEnd::Passed => f.write_str("passed"),
            CheckEnd::Failed => f.write_str("failed"),
            CheckEnd::NoVerdict(why) => write!(f, "no verdict: {why}"),
        }
    }
}

/// A person reads why in a few words.
impl fmt::Display for NoVerdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NoVerdict::Stopped => "a person stopped it",
            NoVerdict::TimedOut => "it still ran at the check timeout",
            NoVerdict::Unrun => "it did not start",
            NoVerdict::PoolStopped => "the checks were stopping",
            NoVerdict::Machine => "git or the disk failed reading the tree",
            NoVerdict::Unheard => "its run ended with no word of how",
            NoVerdict::NoDesign => "it found no design",
            NoVerdict::NoScope => "its scope names no folder or node of the design",
        })
    }
}
