//! What the engine reads off its owner, which it saves, orders its lanes
//! by, and names to a person when a read fails.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Is;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Is)]
#[serde(rename_all = "snake_case")]
#[is(on = ReadKind, has)]
pub(crate) enum Reads {
    /// The commits past the tip, and the ids rows a design edit left off.
    #[is(built)]
    Look,
    /// The reader's start.
    #[is(built)]
    Reader,
    /// A reading checked against the span and the design.
    #[is(built)]
    Reading,
    /// The follow of the edit's commits.
    #[is(built)]
    Follow,
    /// A change's plan.
    #[is(built)]
    Plan,
    /// A task's steps.
    #[is(built)]
    Step,
    /// A task's result judged.
    #[is(built)]
    Judge,
    /// A worker's report named against its task's design.
    #[is(built)]
    Report,
    /// A commit of the job's own built.
    #[is(built)]
    Build,
    /// The pass.
    #[is(built)]
    Pass,
    /// The tip's code index.
    #[is(built)]
    Index,
    /// A quiet tip: what it owes, or its settle's checks.
    #[is(built)]
    Settle,
    /// The commits under a running change, against what it writes.
    #[is(built)]
    Under,
}

/// What a read is, for its lane, its order and its wording, saved as its
/// word in snake case. Another crate states its own facts of each kind as a
/// row on [`read_kind`]'s types.
#[derive(Clone, Copy, Debug, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReadKind(pub(crate) Reads);

/// A person reads what the engine was reading.
impl fmt::Display for ReadKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Reads::Look => "the commits past the tip",
            Reads::Reader => "the reader's start",
            Reads::Reading => "a reading",
            Reads::Follow => "the follow of the edit's commits",
            Reads::Plan => "a change's plan",
            Reads::Step => "a task's steps",
            Reads::Judge => "a task's result",
            Reads::Report => "a worker's report",
            Reads::Build => "a commit of the job's own",
            Reads::Pass => "the pass",
            Reads::Index => "the tip's code index",
            Reads::Settle => "a quiet tip",
            Reads::Under => "the commits under the running change",
        })
    }
}
