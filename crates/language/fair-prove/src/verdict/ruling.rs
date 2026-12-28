//! The closed ruling of a decided goal, its verdict word, its evidence kind, and its undecided blocker kind.

use std::fmt;

/// The closed ruling of a decided goal, pairing holding verdicts with their evidence kind and
/// undecided verdicts with their blocker kind so impossible combinations cannot be constructed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ruling {
    /// It holds, on this kind of evidence.
    Holds(EvidenceKind),
    /// It breaks.
    Breaks,
    /// It is not decided, for this kind of blocker.
    Undecided(BlockerKind),
    /// The checker could not ask it.
    Faulted,
}

impl Ruling {
    /// The verdict word without its evidence or blocker descriptor.
    #[must_use]
    pub const fn decision(self) -> Decision {
        match self {
            Ruling::Holds(_) => Decision::Holds,
            Ruling::Breaks => Decision::Breaks,
            Ruling::Undecided(_) => Decision::Undecided,
            Ruling::Faulted => Decision::Faulted,
        }
    }
}

impl fmt::Display for Ruling {
    /// `holds`, `given`, `not shown`, `breaks`, `undecided` or `faulted`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ruling::Holds(EvidenceKind::Stated) => f.write_str("given"),
            Ruling::Holds(EvidenceKind::StatedUndecided) => f.write_str("undecided"),
            Ruling::Holds(evidence) if !evidence.shows() => f.write_str("not shown"),
            Ruling::Holds(_) | Ruling::Breaks | Ruling::Undecided(_) | Ruling::Faulted => {
                write!(f, "{}", self.decision())
            }
        }
    }
}

/// The word of a goal's verdict, as a ledger row says it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Decision {
    /// It holds.
    Holds,
    /// It breaks.
    Breaks,
    /// It is not decided.
    Undecided,
    /// The checker could not ask it.
    Faulted,
}

impl fmt::Display for Decision {
    /// `holds`, `breaks`, `undecided` or `faulted`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Decision::Holds => "holds",
            Decision::Breaks => "breaks",
            Decision::Undecided => "undecided",
            Decision::Faulted => "faulted",
        })
    }
}

/// The kind of evidence a holding verdict rests on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, strum::VariantArray)]
pub enum EvidenceKind {
    /// Its value was computed, and is true.
    Computed,
    /// What it is asked of never stands there because an active fact computes false.
    Vacuous,
    /// The solver proved it from what it was given.
    Proved,
    /// The solver found values under which what it asks holds.
    Satisfied,
    /// It asks nothing because the step's calls state no rule.
    Unstated,
    /// The step changes nothing it reads.
    Unwritten,
    /// Each breaking model rests on an unstated value kept by its type.
    Kept,
    /// It breaks in no state a run comes to.
    Runs,
    /// It is a fact, part of what a function with no body is or so outside the
    /// design, and it conflicts with nothing else the design says.
    Stated,
    /// It is such a fact, and the search did not decide whether it conflicts
    /// with what else the design says.
    StatedUndecided,
    /// It was computed at each value of what it reads up to the size it is
    /// stated to be checked to, and is true at each.
    UpTo,
}

impl EvidenceKind {
    /// Whether the rest of the design shows the goal at every value. A fact is
    /// given and never shown, and a goal checked up to a size is not shown past it.
    #[must_use]
    pub const fn shows(self) -> bool {
        match self {
            EvidenceKind::Computed
            | EvidenceKind::Vacuous
            | EvidenceKind::Proved
            | EvidenceKind::Satisfied
            | EvidenceKind::Unstated
            | EvidenceKind::Unwritten
            | EvidenceKind::Kept
            | EvidenceKind::Runs => true,
            EvidenceKind::Stated | EvidenceKind::StatedUndecided | EvidenceKind::UpTo => false,
        }
    }

    /// The kind that shows as `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<EvidenceKind> {
        let kinds = <EvidenceKind as strum::VariantArray>::VARIANTS.iter();
        kinds.copied().find(|kind| kind.to_string() == name)
    }
}

impl fmt::Display for EvidenceKind {
    /// Lowercase snake name of the evidence kind.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            EvidenceKind::Computed => "computed",
            EvidenceKind::Vacuous => "vacuous",
            EvidenceKind::Proved => "proved",
            EvidenceKind::Satisfied => "satisfied",
            EvidenceKind::Unstated => "unstated",
            EvidenceKind::Unwritten => "unwritten",
            EvidenceKind::Kept => "kept",
            EvidenceKind::Runs => "runs",
            EvidenceKind::Stated => "stated",
            EvidenceKind::StatedUndecided => "stated_undecided",
            EvidenceKind::UpTo => "up_to",
        })
    }
}

/// The kind of blocker that left a goal undecided.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, strum::VariantArray)]
pub enum BlockerKind {
    /// The solver returned no answer within its limits.
    Solver,
    /// The goal or an input has no solver lowering for a design reason.
    Unlowered,
    /// The goal or an input has no solver meaning in the interpreter's words.
    Unmeant,
    /// No tactic reads a goal of this form yet.
    NoTactic,
    /// Evaluation did not compute what the goal or a solver model reads.
    Uncomputed,
    /// Evaluation disagreed with a model the solver found.
    Unconfirmed,
    /// Values break it, and functions the design allows are not found to give them.
    Unshown,
    /// No answer that was tried is shown to meet a contract.
    NoAnswer,
    /// Refinement search hit its limit on models of open call outputs.
    Refinements,
    /// Computed function values did not settle within the solver's limit.
    Unsettled,
    /// A breaking model depends on a write left open by a call.
    Open,
    /// A breaking model reads a call write with no rule stating its value.
    Unstated,
    /// A run's timeline passed its budget of time points.
    Timeline,
    /// The search for values where a law of ops with no body cannot hold
    /// ran out of tries.
    Rounds,
    /// The search found no values of the ops with no body that are shown
    /// to meet what else is stated of them.
    Unwitnessed,
    /// What else is stated of the ops with no body cannot hold at the law's
    /// calls even without it.
    Clashing,
    /// What the goal rests on states what no value meets.
    Unmet,
    /// It holds at each value of what it reads up to a size, and is not
    /// shown past it.
    UpTo,
    /// The values it is stated to be checked at do not answer it.
    Unsized,
}

impl BlockerKind {
    /// The kind that shows as `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<BlockerKind> {
        let kinds = <BlockerKind as strum::VariantArray>::VARIANTS.iter();
        kinds.copied().find(|kind| kind.to_string() == name)
    }
}

impl fmt::Display for BlockerKind {
    /// Lowercase snake name of the undecided blocker kind.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            BlockerKind::Solver => "solver",
            BlockerKind::Unlowered => "unlowered",
            BlockerKind::Unmeant => "unmeant",
            BlockerKind::NoTactic => "no_tactic",
            BlockerKind::Uncomputed => "uncomputed",
            BlockerKind::Unconfirmed => "unconfirmed",
            BlockerKind::Unshown => "unshown",
            BlockerKind::NoAnswer => "no_answer",
            BlockerKind::Refinements => "refinements",
            BlockerKind::Unsettled => "unsettled",
            BlockerKind::Open => "open",
            BlockerKind::Unstated => "unstated",
            BlockerKind::Timeline => "timeline",
            BlockerKind::Rounds => "rounds",
            BlockerKind::Unwitnessed => "unwitnessed",
            BlockerKind::Clashing => "clashing",
            BlockerKind::Unmet => "unmet",
            BlockerKind::UpTo => "up_to",
            BlockerKind::Unsized => "unsized",
        })
    }
}
