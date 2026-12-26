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
use fair_form::{Print, Printer};
use fair_os::{Disk, Processes, Run, Runner as _, WholeFile as _, side_by_side};

use walk::{Can, Followed, Reach};

/// The text of a script.
struct RawText<'a>(&'a str);

impl Print for RawText<'_> {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        use std::io::Write as _;
        to.write_all(self.0.as_bytes())
    }
}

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
        match (self.verdict.as_str(), &self.found) {
            ("holds" | TAKEN | ALONG_RUNS, Found::Holds) | ("breaks", Found::Breaks) => {
                Stands::Same
            }
            ("holds" | TAKEN, Found::Breaks) | ("breaks", Found::Holds) => Stands::Otherwise,
            (ALONG_RUNS, Found::Breaks | Found::Open(_))
            | ("holds" | TAKEN | "breaks", Found::Open(_)) => Stands::Unmatched,
            (_, Found::Holds | Found::Breaks) => Stands::Further,
            (_, Found::Open(_)) => Stands::Neither,
        }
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
        Found::Open(match self {
            Answer::Unsat => "nothing holds with it".to_owned(),
            Answer::Sat(open) if open.is_empty() => "a model".to_owned(),
            Answer::Sat(open) => format!("a model, with nothing said of {}", open.join(", ")),
            Answer::Unknown(why) => why,
        })
    }

    fn is_model(&self) -> bool {
        matches!(self, Answer::Sat(open) if open.is_empty())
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
        let path = self.dir.join(&name);
        let written = path.write_whole(&RawText(&script.text));
        let mut scripts = self.scripts.lock().unwrap_or_else(PoisonError::into_inner);
        match written {
            Ok(()) => {
                scripts.0.insert(name);
            }
            Err(why) => {
                scripts.1.get_or_insert(why.to_string());
            }
        }
    }

    /// How many scripts it wrote.
    ///
    /// # Errors
    /// One was not written.
    fn count(self) -> Result<usize, String> {
        let (written, fault) = (self.scripts.into_inner()).unwrap_or_else(PoisonError::into_inner);
        fault.map_or(Ok(written.len()), Err)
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
    let owed = |one: &&Shared| one.fact.footing == "owed";
    let shares: Vec<String> = (questions.facts.iter())
        .filter(|one| !owed(one))
        .map(|one| one.name.clone())
        .collect();
    let asked = questions.facts.iter().filter(owed);
    let asked = asked.filter(|one| std || !one.fact.from.starts_with("law(std."));
    let each = asked.map(|one| {
        let question = Question {
            part: LAW.to_owned(),
            asks: "always".to_owned(),
            values: Vec::new(),
            functions: Vec::new(),
            given: Vec::new(),
            shares: shares.clone(),
            claim: one.fact.holds.clone(),
            notes: Vec::new(),
            lacks: Vec::new(),
        };
        (one.fact.from.as_str(), question)
    });
    each.collect()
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
        if let Some(keep) = keep {
            Disk::make_dir(keep).map_err(|why| why.to_string())?;
        }
        let kept = keep.map(|dir| Kept {
            dir,
            scripts: Mutex::default(),
        });
        let keep = kept.as_ref();
        self.runs()?;
        let laws = laws(questions, self.std);
        let mut goals = side_by_side(&laws, self.at_once, |(name, law)| {
            let (found, contradicts) = self.asked(questions, name, std::slice::from_ref(law), keep);
            CrossedGoal {
                goal: format!("{name} (law)"),
                verdict: TAKEN.to_owned(),
                found,
                contradicts,
            }
        });
        let machines: Vec<(usize, &Machine)> = questions.machines.iter().enumerate().collect();
        let followed = side_by_side(&machines, self.at_once, |(nth, machine)| {
            self.followed(questions, (*nth, machine), keep)
        });
        let followed: BTreeMap<&str, Followed<'_>> = (followed.into_iter())
            .map(|one| (one.machine.name.as_str(), one))
            .collect();
        let mut unasked: BTreeMap<&'static str, usize> = BTreeMap::new();
        let mut asked: Vec<(usize, &Goal)> = Vec::new();
        for (nth, goal) in questions.goals.iter().enumerate() {
            let why = match &goal.asked {
                Asked::Questions { .. } | Asked::Reached { .. } | Asked::Left { .. } => {
                    asked.push((nth, goal));
                    continue;
                }
                Asked::Computed => "computed from the design alone",
                Asked::Runs => "over runs",
                Asked::Gap { .. } => "with no question",
            };
            *unasked.entry(why).or_default() += 1;
        }
        goals.extend(side_by_side(&asked, self.at_once, |(nth, goal)| {
            let name = nth.to_string();
            let reach = |machine: &str, asked: (Reach, &str)| {
                let found = match followed.get(machine) {
                    Some(followed) => self.reach((questions, followed), &name, asked, keep),
                    None => Found::Open(format!("no machine is {machine}")),
                };
                (found, None)
            };
            let (found, contradicts) = match &goal.asked {
                Asked::Questions { each } => self.asked(questions, &name, each, keep),
                Asked::Reached { machine, state } => reach(machine, (Reach::Reached, state)),
                Asked::Left { machine, state } => reach(machine, (Reach::Left, state)),
                Asked::Computed | Asked::Runs | Asked::Gap { .. } => {
                    (Found::Open("it is not asked".to_owned()), None)
                }
            };
            let state = match &goal.asked {
                Asked::Reached { state, .. } | Asked::Left { state, .. } => format!(" {state}"),
                _ => String::new(),
            };
            let step = (goal.step.first()).map_or_else(String::new, |step| format!(" at {step}"));
            CrossedGoal {
                goal: format!("{} {} ({}{state}{step})", goal.at, goal.about, goal.form),
                verdict: goal.verdict.first().cloned().unwrap_or_default(),
                found,
                contradicts,
            }
        }));
        Ok(Crossing {
            goals,
            unasked,
            kept: kept.map_or(Ok(0), Kept::count)?,
        })
    }

    /// `machine` with whether the guard of each case can hold, as Z3 finds.
    fn followed<'q>(
        self,
        questions: &Questions,
        (nth, machine): (usize, &'q Machine),
        keep: Option<&Kept<'_>>,
    ) -> Followed<'q> {
        let can = machine.cases.iter().enumerate().map(|(place, case)| {
            let Some(question) = case.guard.first() else {
                return Can::Holds;
            };
            let guard = Asking {
                z3: self,
                questions,
                question,
                keep,
                name: format!("guard-{nth}-{place}"),
            };
            match guard.answer(Aim::Holds) {
                Answer::Unsat => Can::Never,
                model if model.is_model() => Can::Holds,
                Answer::Sat(_) | Answer::Unknown(_) => Can::Maybe,
            }
        });
        Followed {
            can: can.collect(),
            machine,
        }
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
        if let Some(why) = followed.machine.gap.first() {
            return Found::Open(why.clone());
        }
        let find = |strict: bool| {
            let question = followed.claims(asked, state, strict);
            if let Term::Truth { v } = question.claim {
                return if v { Found::Holds } else { Found::Breaks };
            }
            let asking = Asking {
                z3: self,
                questions,
                question: &question,
                keep,
                name: format!("{name}-{}", if strict { "strict" } else { "loose" }),
            };
            asking.found().0
        };
        if find(true) == Found::Holds {
            return Found::Holds;
        }
        match find(false) {
            Found::Breaks => Found::Breaks,
            Found::Holds => Found::Open("whether a guard on the way can hold".to_owned()),
            open @ Found::Open(_) => open,
        }
    }

    /// That Z3 is there to be asked.
    fn runs(self) -> Result<(), String> {
        let script = Script {
            text: "(assert false)\n(check-sat)\n".to_owned(),
            open: Vec::new(),
            free: Vec::new(),
        };
        match self.ask(&script)? {
            Answer::Unsat => Ok(()),
            other => Err(format!("Z3 answers {other:?} of what cannot hold")),
        }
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
        let mut open = None;
        let mut breaks = false;
        let mut contradicts = None;
        for (place, question) in each.iter().enumerate() {
            let asking = Asking {
                z3: self,
                questions,
                question,
                keep,
                name: format!(
                    "{}-{place}",
                    name.replace(|one: char| !one.is_alphanumeric(), "_")
                ),
            };
            let (found, contradicted) = asking.found();
            match found {
                Found::Holds => {}
                Found::Breaks => breaks = true,
                Found::Open(why) => {
                    open.get_or_insert(why);
                }
            }
            if contradicted {
                contradicts.get_or_insert(asking.name);
            }
        }
        // A goal breaks where one of its questions does, and holds where each does.
        let found = match (breaks, open) {
            (true, _) => Found::Breaks,
            (false, Some(why)) => Found::Open(why),
            (false, None) => Found::Holds,
        };
        (found, contradicts)
    }

    /// What Z3 answers of `script`: under its own settings, and where it gives
    /// up soon, under each other.
    fn ask(self, script: &Script) -> Result<Answer, String> {
        let first = OWN.answers(script, 1.min(self.seconds))?;
        let Answer::Unknown(_) = first else {
            return Ok(first);
        };
        let each = thread::scope(|scope| {
            let each = SETTINGS.map(|one| scope.spawn(move || one.answers(script, self.seconds)));
            each.map(|one| {
                one.join()
                    .unwrap_or_else(|_| Err("Z3's run fails".to_owned()))
            })
        });
        let mut last = first;
        for answer in each {
            match answer? {
                Answer::Unknown(why) => last = Answer::Unknown(why),
                answered @ (Answer::Unsat | Answer::Sat(_)) => return Ok(answered),
            }
        }
        Ok(last)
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
        let mut command = std::process::Command::new("z3");
        command.arg(format!("-T:{seconds}")).args(self.options);
        command.arg("-in");
        let bound = Duration::from_secs(u64::from(seconds) + 5);
        let end = Run::new(command, bound)
            .stdin(&RawText(&script.text))
            .and_then(|run| Processes.wait(run))
            .map_err(|why| format!("Z3 is not available on PATH: {why}"))?;
        let printed = end.printed().out().to_string();
        Ok(match printed.lines().next().unwrap_or("").trim() {
            "unsat" => Answer::Unsat,
            "sat" if self.models => Answer::Sat(script.open.clone()),
            other => Answer::Unknown(other.to_owned()),
        })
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
        let part = match aim {
            Aim::Fails => "fails",
            Aim::Holds => "holds",
            Aim::Given => "given",
            Aim::GivenBare => "given-bare",
        };
        let script = match self.questions.script(self.question, aim) {
            Ok(script) => script,
            Err(why) => return Answer::Unknown(format!("not written: {why}")),
        };
        if let Some(keep) = self.keep {
            keep.write(format!("{}-{part}.smt2", self.name), &script);
        }
        match self.z3.ask(&script) {
            // What a law or a known call says of a function no body gives states it, and
            // follows from nothing.
            Ok(Answer::Sat(_))
                if [LAW, CALL].contains(&self.question.part.as_str())
                    && !script.free.is_empty() =>
            {
                let of = script.free.join(", ");
                Answer::Unknown(format!("it states what {of} gives, which no body shows"))
            }
            Ok(answer) => answer,
            Err(why) => Answer::Unknown(why),
        }
    }

    /// What Z3 finds of the question, and whether all it is given cannot hold.
    ///
    /// Less is said of what a script leaves open, so a model of it may be
    /// none of the question, and a refutation is one still.
    fn found(&self) -> (Found, bool) {
        match self.question.asks.as_str() {
            "always" => match self.answer(Aim::Fails) {
                Answer::Unsat => (Found::Holds, self.answer(Aim::Given) == Answer::Unsat),
                model if model.is_model() => (Found::Breaks, false),
                other => (other.open(), false),
            },
            "sometimes" | "stated" => match self.answer(Aim::Holds) {
                Answer::Unsat => (Found::Breaks, self.answer(Aim::Given) == Answer::Unsat),
                model if model.is_model() => (Found::Holds, false),
                // What the bodies and the contracts imply can hold wherever they can.
                _ if self.question.asks == "stated" && self.answer(Aim::Fails) == Answer::Unsat => {
                    (Found::Holds, self.answer(Aim::Given) == Answer::Unsat)
                }
                other => (other.open(), false),
            },
            "takes" => match self.answer(Aim::Given) {
                Answer::Unsat => match self.answer(Aim::GivenBare) {
                    Answer::Unsat => (Found::Holds, true),
                    model if model.is_model() => (Found::Breaks, false),
                    other => (other.open(), false),
                },
                model if model.is_model() => (Found::Holds, false),
                other => (other.open(), false),
            },
            "kept" => self.kept(),
            other => (Found::Open(format!("it asks `{other}`")), false),
        }
    }

    /// Where no value the step leaves fails the claim it is kept, and where
    /// none meets it and the step can be taken it is not. Between them, one
    /// step may leave a value that meets it and another none, which no one
    /// script asks.
    fn kept(&self) -> (Found, bool) {
        let fails = self.answer(Aim::Fails);
        if fails == Answer::Unsat {
            return (Found::Holds, self.answer(Aim::Given) == Answer::Unsat);
        }
        if self.answer(Aim::Holds) != Answer::Unsat {
            let why = "some values it leaves meet the claim, and some may not";
            return match fails {
                Answer::Unknown(why) => (Found::Open(why), false),
                Answer::Unsat | Answer::Sat(_) => (Found::Open(why.to_owned()), false),
            };
        }
        match self.answer(Aim::Given) {
            Answer::Unsat => (Found::Holds, true),
            model if model.is_model() => (Found::Breaks, false),
            other => (other.open(), false),
        }
    }
}
