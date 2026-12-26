//! What Z3 finds of each goal the checker asks: a second prover reads the
//! same recorded questions, by a translation of its own, and what it finds is
//! held against what the checker decided.

mod walk;

use std::collections::BTreeMap;
use std::path::Path;
use std::thread;
use std::time::Duration;

use fair_core::question::{Asked, Machine, Question, Questions, Shared, Term};
use fair_form::{Print, Printer};
use fair_os::{Processes, Run, Runner as _, WholeFile as _};

use crate::smt::{Aim, Script, script};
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
pub(crate) enum Found {
    /// It holds.
    Holds,
    /// It breaks.
    Breaks,
    /// It is not found, for this reason.
    Open(String),
}

/// How what the second prover finds stands to what the checker decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stands {
    /// Both say the same.
    Same,
    /// Each says the opposite of the other.
    Otherwise,
    /// One of them does not decide it.
    Apart,
}

/// One goal the checker was asked, with what the second prover finds of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct CrossedGoal {
    /// What the goal is about, where, and its form.
    pub(crate) goal: String,
    /// What the checker decided of it.
    pub(crate) verdict: String,
    /// What the second prover finds.
    pub(crate) found: Found,
}

impl CrossedGoal {
    /// How the two answers stand to each other. A rule no state a run comes to
    /// breaks may break in a state no run comes to, and Z3 is asked of both.
    pub(crate) fn stands(&self) -> Stands {
        match (self.verdict.as_str(), &self.found) {
            ("holds" | TAKEN | ALONG_RUNS, Found::Holds) | ("breaks", Found::Breaks) => {
                Stands::Same
            }
            ("holds" | TAKEN, Found::Breaks) | ("breaks", Found::Holds) => Stands::Otherwise,
            _ => Stands::Apart,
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

/// Z3 as the second prover.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Z3<'a> {
    /// How long it may take over one script.
    pub(crate) seconds: u32,
    /// The folder each script it is asked is kept in.
    pub(crate) keep: Option<&'a Path>,
}

/// The verdict of a law: the checker takes it as true where it reads it.
const TAKEN: &str = "taken";

/// The verdict of a rule no state a run comes to breaks.
const ALONG_RUNS: &str = "holds along every run";

/// The part of a question that asks a law.
const LAW: &str = "law";

/// The part of a question that asks what calls give, whose answer is known.
const CALL: &str = "calls";

/// Each law of the design a question of `questions` is given that is to be
/// shown, as a question of its own. Those of std are proved in `lean/`.
fn laws(questions: &Questions) -> Vec<(&str, Question)> {
    let owed = |one: &&Shared| one.fact.footing == "owed";
    let shares: Vec<String> = (questions.facts.iter())
        .filter(|one| !owed(one))
        .map(|one| one.name.clone())
        .collect();
    let asked = questions.facts.iter().filter(owed);
    let asked = asked.filter(|one| !one.fact.from.starts_with("law(std."));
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

/// One question as Z3 is asked it, and the name its scripts are kept under.
struct Asking<'a> {
    z3: Z3<'a>,
    questions: &'a Questions,
    question: &'a Question,
    name: String,
}

impl Z3<'_> {
    /// What Z3 finds of each law and goal of `questions` that has a question.
    ///
    /// # Errors
    /// Z3 does not run.
    pub(crate) fn cross(self, questions: &Questions) -> Result<Vec<CrossedGoal>, String> {
        self.runs()?;
        let laws = laws(questions);
        let mut goals: Vec<CrossedGoal> = laws
            .iter()
            .map(|(name, law)| CrossedGoal {
                goal: format!("{name} (law)"),
                verdict: TAKEN.to_owned(),
                found: self.asked(questions, name, std::slice::from_ref(law)),
            })
            .collect();
        let machines = questions.machines.iter().enumerate();
        let followed: BTreeMap<&str, Followed<'_>> = machines
            .map(|(nth, machine)| {
                (
                    machine.name.as_str(),
                    self.followed(questions, nth, machine),
                )
            })
            .collect();
        for (nth, goal) in questions.goals.iter().enumerate() {
            let name = nth.to_string();
            let reach = |machine: &str, asked: Reach, state: &str| match followed.get(machine) {
                Some(followed) => self.reach((questions, followed), &name, (asked, state)),
                None => Found::Open(format!("no machine is {machine}")),
            };
            let (found, state) = match &goal.asked {
                Asked::Questions { each } => (self.asked(questions, &name, each), String::new()),
                Asked::Reached { machine, state } => {
                    (reach(machine, Reach::Reached, state), format!(" {state}"))
                }
                Asked::Left { machine, state } => {
                    (reach(machine, Reach::Left, state), format!(" {state}"))
                }
                Asked::Computed | Asked::Runs | Asked::Gap { .. } => continue,
            };
            let step = (goal.step.first()).map_or_else(String::new, |step| format!(" at {step}"));
            goals.push(CrossedGoal {
                goal: format!("{} {} ({}{state}{step})", goal.at, goal.about, goal.form),
                verdict: goal.verdict.first().cloned().unwrap_or_default(),
                found,
            });
        }
        Ok(goals)
    }

    /// `machine` with whether the guard of each case can hold, as Z3 finds.
    fn followed<'q>(self, questions: &Questions, nth: usize, machine: &'q Machine) -> Followed<'q> {
        let can = machine.cases.iter().enumerate().map(|(place, case)| {
            let Some(question) = case.guard.first() else {
                return Can::Holds;
            };
            let guard = Asking {
                z3: self,
                questions,
                question,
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
                name: format!("{name}-{}", if strict { "strict" } else { "loose" }),
            };
            asking.found()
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

    /// What Z3 finds of the goal `name`, which breaks where one of `each`
    /// does, and holds where each does.
    fn asked(self, questions: &Questions, name: &str, each: &[Question]) -> Found {
        let mut all = Found::Holds;
        for (place, question) in each.iter().enumerate() {
            let asking = Asking {
                z3: self,
                questions,
                question,
                name: format!(
                    "{}-{place}",
                    name.replace(|one: char| !one.is_alphanumeric(), "_")
                ),
            };
            match (asking.found(), &all) {
                (Found::Breaks, _) => return Found::Breaks,
                (open @ Found::Open(_), Found::Holds) => all = open,
                _ => {}
            }
        }
        all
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
        let script = match script(self.questions, self.question, aim) {
            Ok(script) => script,
            Err(why) => return Answer::Unknown(format!("not written: {why}")),
        };
        if let Some(keep) = self.z3.keep {
            let at = keep.join(format!("{}-{part}.smt2", self.name));
            at.write_whole(&RawText(&script.text))
                .expect("a script is kept");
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

    /// What Z3 finds of the question.
    ///
    /// Less is said of what a script leaves open, so a model of it may be
    /// none of the question, and a refutation is one still.
    fn found(&self) -> Found {
        match self.question.asks.as_str() {
            "always" => match self.answer(Aim::Fails) {
                Answer::Unsat => Found::Holds,
                model if model.is_model() => Found::Breaks,
                other => other.open(),
            },
            "sometimes" | "stated" => match self.answer(Aim::Holds) {
                Answer::Unsat => Found::Breaks,
                model if model.is_model() => Found::Holds,
                // What the bodies and the contracts imply can hold wherever they can.
                _ if self.question.asks == "stated" && self.answer(Aim::Fails) == Answer::Unsat => {
                    Found::Holds
                }
                other => other.open(),
            },
            "takes" => match self.answer(Aim::Given) {
                Answer::Unsat => match self.answer(Aim::GivenBare) {
                    Answer::Unsat => Found::Holds,
                    model if model.is_model() => Found::Breaks,
                    other => other.open(),
                },
                model if model.is_model() => Found::Holds,
                other => other.open(),
            },
            "kept" => self.kept(),
            other => Found::Open(format!("it asks `{other}`")),
        }
    }

    /// Where no value the step leaves fails the claim it is kept, and where
    /// none meets it and the step can be taken it is not. Between them, one
    /// step may leave a value that meets it and another none, which no one
    /// script asks.
    fn kept(&self) -> Found {
        let fails = self.answer(Aim::Fails);
        if fails == Answer::Unsat {
            return Found::Holds;
        }
        if self.answer(Aim::Holds) != Answer::Unsat {
            let why = "some values it leaves meet the claim, and some may not";
            return Found::Open(match fails {
                Answer::Unknown(why) => why,
                Answer::Unsat | Answer::Sat(_) => why.to_owned(),
            });
        }
        match self.answer(Aim::Given) {
            Answer::Unsat => Found::Holds,
            model if model.is_model() => Found::Breaks,
            other => other.open(),
        }
    }
}
