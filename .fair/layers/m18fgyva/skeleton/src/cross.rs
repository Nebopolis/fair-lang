//! What Z3 finds of each goal the checker asks: a second prover reads the
//! same recorded questions, by a translation of its own, and what it finds is
//! held against what the checker decided.

mod walk;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use fair_core::question::{Asked, Goal, Machine, Question, Questions, Shared, Term};
use fair_core::smt::{Aim, Script};
use fair_os::{Disk, Processes, Run, Runner as _, WholeFile as _, side_by_side};

use crate::lower::RawText;
use walk::{Can, Followed, Reach};

/// What the second prover finds of a goal or of one of its questions.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Found {
    /// It holds.
    Holds,
    /// It breaks.
    Breaks,
    /// It is not found, for this reason.
    Open(String),
}

/// How what the second prover finds stands to what the checker decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stands {
    /// Both say the same.
    Same,
    /// Each says the opposite of the other.
    Otherwise,
    /// The checker decided it, and the second prover does not.
    Unmatched,
    /// The checker left it undecided, and the second prover decides it.
    Further,
    /// Neither decides it.
    Neither,
}

/// One goal the checker was asked, with what the second prover finds of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CrossedGoal {
    /// What the goal is about, where, and its form.
    pub goal: String,
    /// What the checker decided of it.
    pub verdict: String,
    /// What the second prover finds.
    pub found: Found,
    /// The question whose givens cannot all hold, so that anything follows
    /// from them.
    pub contradicts: Option<String>,
}

impl CrossedGoal {
    /// How the two answers stand to each other.
    #[must_use]
    pub fn stands(&self) -> Stands {
        todo!()
    }
}

/// What Z3 answers of one script.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Answer {
    Unsat,
    /// A model, with what the script says nothing of.
    Sat(Vec<String>),
    /// Neither, with what it printed first.
    Unknown(String),
}

impl Answer {
    /// Why the answer shows nothing.
    fn open(self) -> Found {
        todo!()
    }

    fn is_model(&self) -> bool {
        todo!()
    }
}

/// Z3 as the second prover, given `seconds` for each script.
#[derive(Clone, Copy, Debug)]
pub struct Z3 {
    /// How long it may take over one script.
    pub seconds: u32,
    /// Whether it is asked std's laws too, and not the design's alone.
    pub std: bool,
    /// How many scripts it is asked at a time.
    pub at_once: NonZeroUsize,
}

/// What the second prover finds of a design.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Crossing {
    /// Each law a question is given, then each goal it is asked.
    pub goals: Vec<CrossedGoal>,
    /// How many goals it is not asked, by what they are.
    pub unasked: BTreeMap<&'static str, usize>,
    /// How many scripts it wrote where they are kept.
    pub kept: usize,
}

/// Where each script Z3 is asked is written, with the names written and the first that was not.
struct Kept<'a> {
    dir: &'a Path,
    scripts: Mutex<(BTreeSet<String>, Option<String>)>,
}

impl Kept<'_> {
    /// Writes `script` as the file `name`.
    fn write(&self, name: String, script: &Script) {
        todo!()
    }

    /// How many scripts it wrote.
    ///
    /// # Errors
    /// One was not written.
    fn count(self) -> Result<usize, String> {
        todo!()
    }
}

/// The verdict of a law: the checker takes it as true where it reads it.
const TAKEN: &str = "taken";

/// The verdict of a rule no state a run comes to breaks. The second prover is
/// asked of every state the rules allow, one no run comes to among them.
const ALONG_RUNS: &str = "holds along every run";

/// The part of a question that asks a law.
const LAW: &str = "law";

/// The part of a question that asks what calls give, whose answer is known.
const CALL: &str = "calls";

/// Each law a question of `questions` is given that is to be shown, as a
/// question of its own: std's only where `std`.
fn laws(questions: &Questions, std: bool) -> Vec<(&str, Question)> {
    todo!()
}

/// One question as Z3 is asked it: where its scripts are written, and under
/// what name.
struct Asking<'a> {
    z3: Z3,
    questions: &'a Questions,
    question: &'a Question,
    keep: Option<&'a Kept<'a>>,
    name: String,
}

impl Z3 {
    /// What Z3 finds of each law and goal of `questions`, several at a time.
    /// Writes each script it asks into `keep`, where it is given.
    ///
    /// # Errors
    /// Z3 does not run, or the folder or a script in it is not written.
    pub fn cross(self, questions: &Questions, keep: Option<&Path>) -> Result<Crossing, String> {
        todo!()
    }

    /// `machine` with whether the guard of each case can hold, as Z3 finds.
    fn followed<'q>(
        self,
        questions: &Questions,
        (nth, machine): (usize, &'q Machine),
        keep: Option<&Kept<'_>>,
    ) -> Followed<'q> {
        todo!()
    }

    /// What Z3 finds of what the goal `name` asks of the reach of `state`:
    /// it holds where its strict claim does whatever the consts are, and
    /// breaks where the other fails for some.
    fn reach(
        self,
        (questions, followed): (&Questions, &Followed<'_>),
        name: &str,
        (asked, state): (Reach, &str),
        keep: Option<&Kept<'_>>,
    ) -> Found {
        todo!()
    }

    /// That Z3 is there to be asked.
    fn runs(self) -> Result<(), String> {
        todo!()
    }

    /// What Z3 finds of the goal `name`, which holds where each of `each`
    /// does, and the first of them whose givens contradict.
    fn asked(
        self,
        questions: &Questions,
        name: &str,
        each: &[Question],
        keep: Option<&Kept<'_>>,
    ) -> (Found, Option<String>) {
        todo!()
    }

    /// What Z3 answers of `script`: under its own settings, and where it gives
    /// up soon, under each other.
    fn ask(self, script: &Script) -> Result<Answer, String> {
        todo!()
    }
}

/// How Z3 is set for one run.
struct Setting {
    options: &'static [&'static str],
    /// Whether a model it finds is one: not where it leaves a theory out.
    models: bool,
}

impl Setting {
    /// What Z3, set so, answers of `script` in `seconds`.
    fn answers(&self, script: &Script, seconds: u32) -> Result<Answer, String> {
        todo!()
    }
}

/// Its own settings.
const OWN: Setting = Setting {
    options: &[],
    models: true,
};

/// Those it is asked under where it gives up soon: its own with more time,
/// its older arithmetic, and matching alone with texts and lists left as
/// functions nothing is said of.
const SETTINGS: [&Setting; 3] = [
    &OWN,
    &Setting {
        options: &["smt.arith.solver=2"],
        models: true,
    },
    &Setting {
        options: &[
            "smt.auto_config=false",
            "smt.mbqi=false",
            "smt.string_solver=none",
        ],
        models: false,
    },
];

impl Asking<'_> {
    /// What Z3 answers where it is asked `aim`.
    fn answer(&self, aim: Aim) -> Answer {
        todo!()
    }

    /// What Z3 finds of the question, and whether all it is given cannot hold.
    ///
    /// Less is said of what a script leaves open, so a model of it may be
    /// none of the question, and a refutation is one still.
    fn found(&self) -> (Found, bool) {
        todo!()
    }

    /// Where no value the step leaves fails the claim it is kept, and where
    /// none meets it and the step can be taken it is not. Between them, one
    /// step may leave a value that meets it and another none, which no one
    /// script asks.
    fn kept(&self) -> (Found, bool) {
        todo!()
    }
}
