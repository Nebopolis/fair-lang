//! A goal computed at every small value of what it reads: a value that breaks
//! it is an example, and where none does it holds up to that size. It is
//! asked of a goal the solver leaves open, and of one stated to be checked up
//! to a size.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use fair_base::{Cited, CitedText};
use fair_interp::eval::Eval;
use fair_interp::interp::case::{Asked, Cases, Far, OfRuns, Said, Waited};
use fair_interp::interp::interpreted::{self, Interpreted};
use fair_interp::interp::session::Trusted;
use fair_lang_base::Rational;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::{Graded as _, MachineRef, State, StepRef};
use fair_sema::model::value::ModelValue;
use fair_terms::TermRef;

use crate::goal::{Goal, GoalForms, StepGoal};
use crate::profile::SizeProfile;
use crate::prover::{ProverLimits, contract};
use crate::verdict::{Blocker, Concluded, Evidence, Fits, Verdict, Witness};

/// The most cases with no answer before the goal is left as it is.
const UNREAD: usize = 64;

/// The most inputs a question may have to be computed before any solver runs.
const SHORT: usize = 64;

/// The largest size a goal the solver leaves open is computed at.
const LARGEST: usize = 8;

/// The most steps a run takes to the step a goal is asked of, where longer
/// runs are all that is left to ask.
const LONGEST: usize = 64;

/// What the small values say of a goal.
pub(crate) enum Small<'m> {
    /// It breaks at one of them, or they are every value it is asked of.
    Concluded(Concluded<'m>),
    /// It holds at each up to this size.
    UpTo(usize),
    /// They do not answer it.
    Silent(Silence),
}

/// Why the small values of what a goal reads do not answer it.
pub(crate) enum Silence {
    /// It is asked of a run or a step, whose state no small value gives.
    OfRun,
    /// The size it is stated to be checked to has no value.
    NoSize,
    /// None of them up to this size meets what the goal is given.
    NoneMeet(usize),
    /// No run of up to this many steps over values up to this size takes the
    /// step it is asked of, and longer ones may.
    NoRun(usize),
    /// These rules, held before each step, are not all true in any state the
    /// machine starts in, so no run starts.
    NoStart(Vec<CitedText<Cited>>),
    /// It breaks where what a step sends comes again or out of turn, and is
    /// found to break nowhere else.
    OutOfTurn,
    /// What it says comes in the end is found to where what a step sends comes
    /// once and in turn, and the design does not say that it does.
    InTurn,
    /// What it says comes in the end comes only by a step that rests on what
    /// the design does not say.
    Unsaid,
    /// Those of the least size are more than the check computes.
    TooMany,
    /// Too few values are found of this type.
    Few(CitedText<Cited>),
    /// The goal has no answer at some, for this reason where one is known.
    Unread(Option<CitedText<Cited>>),
    /// None of them up to this size settles what it says of every value of
    /// this variable.
    Unsettled(usize, CitedText<Cited>),
    /// One breaks the law it asks, so what else is stated does not imply it.
    Unimplied,
}

impl Silence {
    /// It, as a message says it.
    pub(crate) fn said(&self) -> CitedText<Cited> {
        let text = CitedText::new();
        match self {
            Silence::OfRun => text.text("it is asked of a run or a step"),
            Silence::NoSize => text.text("the size it states has no value"),
            Silence::NoneMeet(size) => text.text(&format!(
                "no value up to size {size} meets what it is given"
            )),
            Silence::NoRun(size) => text.text(&format!(
                "no run of up to {size} steps over values up to size {size} takes the step: state `via upto` with a larger size, or a rule that no state it breaks from meets"
            )),
            Silence::NoStart(rules) => {
                let mut said = text.text("no run starts: ");
                for (nth, rule) in rules.iter().enumerate() {
                    let join = match nth {
                        0 => "",
                        _ if nth + 1 == rules.len() => " and ",
                        _ => ", ",
                    };
                    said = said.text(join).then(rule);
                }
                said.text(if rules.len() == 1 {
                    " is false in each state the machine starts in"
                } else {
                    " are not all true in any state the machine starts in"
                })
            }
            Silence::OutOfTurn => text.text(
                "it breaks in a run where an event a step sent comes again or before one sent first, and in none found where each comes once and in turn"
            ),
            Silence::InTurn => text.text(
                "a run always goes on to a state that has it where each event a step sends comes once and in turn, and no line says how they come"
            ),
            Silence::Unsaid => text.text(
                "a run goes on to a state that has it only by a step that rests on what the design does not say, such as what an effect with no rule leaves"
            ),
            Silence::TooMany => text.text("the values of size 1 are too many to check"),
            Silence::Few(of) => text.text("too few values are found of ").then(of),
            Silence::Unread(None) => text.text("it has no answer at some values"),
            Silence::Unread(Some(why)) => text.text("it has no answer at some values: ").then(why),
            Silence::Unsettled(size, var) => {
                (text.text("no value up to size ").text(&size.to_string()))
                    .text(" settles what it says of every value of ")
                    .then(var)
                    .text(": give the variable a range, or its type both ends")
            }
            Silence::Unimplied => text.text("what else is stated does not imply it"),
        }
    }
}

/// What the small values of what `goal`, which the solver leaves open,
/// reads say of it.
pub(crate) fn decide<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
    limits: ProverLimits,
) -> Small<'m> {
    let bounds = Bounds {
        most: LARGEST,
        every: true,
        steps: limits.steps(),
    };
    asked(goal, within, bounds)
}

/// Decides `goal` directly when its input space (after applying fixed inputs
/// and fields) is whole and short; returns `None` immediately when it is not.
pub(crate) fn decide_whole<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
    limits: ProverLimits,
) -> Option<Concluded<'m>> {
    let left = Rc::new(Cell::new(limits.steps()));
    let run = |asked, shown: &dyn Fn(&Cases<'_, 'm>) -> Option<Witness<'m>>| {
        Cases::is_whole_and_short(within, asked, SHORT).then(|| {
            match at_size(asked, within, (1, &left), &shown) {
                AtSize::Said(Small::Concluded(said)) => Some(said),
                _ => None,
            }
        })?
    };
    match &goal.0 {
        GoalForms::ForInputs(goal) if !goal.across() => {
            let trial = goal.trial().ok()?;
            let said = run(Asked::Inputs(&trial, goal.trusted()), &|c| {
                Some(Witness::Inputs(c.gives(&trial)?, c.named_calls()))
            })?;
            (!goal.mentions_an_interface() || !matches!(said, Concluded::Holds(_))).then_some(said)
        }
        GoalForms::Holds(goal)
            if goal.rule.given_law().is_none()
                && goal.beside(within.model()).is_none()
                && !goal.rule.route().is_some_and(|r| r.over_run()) =>
        {
            let rule = contract(goal.rule).ok()?;
            (!rule
                .when()
                .into_iter()
                .chain([rule.then()])
                .any(TermRef::reads_state))
            .then(|| run(Asked::Rule(rule, Trusted::All), &|_| None))?
        }
        _ => None,
    }
}

/// What runs over small values say of whether each run of `machine` can go on to
/// its end, where one that comes to a state that is none of `untold` can, in as
/// many `steps` of evaluation.
pub(crate) fn ends<'m>(
    (machine, untold): (MachineRef<'m>, &[State<'m>]),
    within: &'m Interpreted,
    steps: u64,
) -> Small<'m> {
    let bounds = Bounds {
        most: LARGEST,
        every: true,
        steps,
    };
    of_runs(OfRuns::Ends(machine, untold), within, bounds)
}

/// What `read` reads of a run over small values that ends by taking `step`,
/// on the `on`th of its events where one is given, found in as many `steps`
/// of evaluation, so all that says what it does can hold together.
pub(crate) fn taking<'m, T>(
    (step, on): (StepRef<'m>, Option<usize>),
    within: &'m Interpreted,
    steps: u64,
    read: impl Fn(&Cases<'_, 'm>) -> T,
) -> Option<T> {
    let left = Rc::new(Cell::new(steps));
    (1..=LARGEST).find_map(|size| {
        let far = Far {
            each: size,
            most: size,
        };
        let asked = Asked::Run(OfRuns::Takes(step, on), far);
        let mut cases = Cases::of(within, asked, size, &left);
        let mut each = std::iter::from_fn(|| cases.next_said());
        let is_found = each.any(|said| said == Said::Held);
        is_found.then(|| read(&cases))
    })
}

/// What is decided of `goal`, stated to be checked at each value up to
/// `size`.
///
/// # Errors
/// Why its values do not answer it.
pub(crate) fn up_to<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
    size: usize,
    limits: ProverLimits,
) -> Result<Verdict<'m>, Silence> {
    let bounds = Bounds {
        most: size,
        every: false,
        steps: limits.stated_steps(),
    };
    Ok(match asked(goal, within, bounds) {
        Small::Concluded(concluded) => Verdict::Concluded(concluded),
        Small::UpTo(reached) if reached == size => {
            Verdict::Concluded(Concluded::Holds(Evidence::UpTo(size)))
        }
        Small::UpTo(reached) => Verdict::Undecided(Blocker::Short(reached, size)),
        Small::Silent(why) => return Err(why),
    })
}

/// What the search for results of the calls no body gives says of a rule that
/// states something of them.
pub(crate) enum Tabled<'m> {
    /// Some meet all that is stated of them, this far.
    Fits(Fits<'m>),
    /// None do, with what these state.
    Cannot(Vec<Declared<'m, Any>>),
}

/// How far results of the calls no body gives are found that meet what
/// `goal`, a rule that states something of them, and all else that is stated
/// of them say, up to the size `via upto` states where it states one: none
/// where none are found at the least. The solver left it open for `why`, and
/// `told_beside` tells the search of the functions beside the rule.
pub(crate) fn fits<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
    limits: ProverLimits,
    why: &Blocker<'m>,
    told_beside: impl FnOnce(Declared<'m, kind::Rule>) -> interpreted::Told,
) -> Option<Tabled<'m>> {
    let GoalForms::Holds(asked) = &goal.0 else {
        return None;
    };
    let told = told_beside(asked.rule);
    let stated = stated_size(goal, within).and_then(Result::ok);
    let steps = match stated {
        Some(_) => limits.stated_steps(),
        None => limits.steps(),
    };
    let left = Rc::new(Cell::new(steps));
    let first = |cases: &mut Cases<'_, 'm>| {
        std::iter::from_fn(|| cases.next_said()).find(|said| *said != Said::Refused)
    };
    let mut upto = None;
    for size in 1..=stated.unwrap_or(LARGEST) {
        let table = Asked::Table(asked.rule.id(), &told);
        let mut cases = Cases::of(within, table, size, &left);
        match first(&mut cases) {
            _ if cases.unmade().is_some() => break,
            None if cases.spent() || !cases.gives_each_result() => break,
            None => {
                // What cannot hold without it is no fault of its own.
                let others = Asked::TableBesides(asked.rule.id(), &told);
                let mut others = Cases::of(within, others, size, &left);
                if first(&mut others) != Some(Said::Held)
                    || others.unmade().is_some()
                    || others.stands_for().is_some()
                {
                    return Some(Tabled::Fits(Fits::Undecided(Blocker::Clashing)));
                }
                let beside = within.stated_beside(asked.rule.id()).into_iter();
                let beside = beside.map(|of| within.model().handle::<Any>(of));
                return Some(Tabled::Cannot(beside.collect()));
            }
            Some(Said::Held) => {}
            Some(_) => break,
        }
        if cases.complete() {
            return Some(Tabled::Fits(Fits::Shown));
        }
        upto = Some(size);
    }
    let upto = upto?;
    Some(Tabled::Fits(if stated == Some(upto) {
        Fits::UpTo(upto)
    } else {
        Fits::Undecided(Blocker::Fitting(upto, why.reason()))
    }))
}

/// The rule or the law `goal` asks, which `via upto` may stand on.
pub(crate) fn stated_by<'m>(goal: &Goal<'m>) -> Option<Declared<'m, Any>> {
    match &goal.0 {
        GoalForms::ForInputs(goal) => Some(goal.stated_by()),
        GoalForms::Holds(goal) => Some(goal.rule.any()),
        GoalForms::Step(StepGoal::Keeps(goal)) => Some(goal.held.rule().any()),
        GoalForms::Step(StepGoal::Instances(goal)) => Some(goal.member.rule().any()),
        GoalForms::KeepsAlone(goal) => Some(goal.rule.rule().any()),
        GoalForms::KeepsEnd(goal) => Some(goal.rule.rule().any()),
        _ => None,
    }
}

/// What `via holds_by` may stand on for `goal`: the rule or the law it asks, the
/// definition it asks a rule of its op of, or what states the body whose value it
/// asks the type of. None where `goal` asks whether a rule can hold, which no body
/// left unread shows.
pub(crate) fn named_on<'m>(goal: &Goal<'m>) -> Option<Declared<'m, Any>> {
    match &goal.0 {
        GoalForms::Meets(goal) => {
            (!goal.obligation.is_in_a_contract()).then(|| goal.obligation.owner())
        }
        GoalForms::ForInputs(goal) if goal.promised().is_some() => Some(goal.function().any()),
        GoalForms::CanGive(goal) => goal.states_an_answer().then(|| goal.named_on()),
        GoalForms::Holds(goal) => {
            let _ = contract(goal.rule).ok()?;
            (!goal.rule.reads_state()).then(|| goal.rule.any())
        }
        _ => stated_by(goal),
    }
}

/// The size `via upto` states the rule or the law `goal` asks is checked to,
/// or that it has no value: none where no size is stated.
pub(crate) fn stated_size<'m>(
    goal: &Goal<'m>,
    within: &'m Interpreted,
) -> Option<Result<usize, Silence>> {
    let (mark, size) = within.model().upto_mark();
    let attr = (stated_by(goal)?.attrs()).find(|attr| attr.record() == mark)?;
    let size = Eval::over(within).given(attr, size).ok();
    let size = size.and_then(|size| size.raw().as_num().and_then(Rational::as_int));
    let size = size.and_then(|size| usize::try_from(size).ok());
    Some(size.ok_or(Silence::NoSize))
}

/// How far a goal is computed at small values.
#[derive(Clone, Copy)]
struct Bounds {
    /// The largest size, one after the other.
    most: usize,
    /// Whether it is then asked of every value, where its types have few.
    every: bool,
    /// The most steps evaluation takes.
    steps: u64,
}

/// What the values of what `goal` reads say of it within `bounds`.
fn asked<'m>(goal: &Goal<'m>, within: &'m Interpreted, bounds: Bounds) -> Small<'m> {
    match &goal.0 {
        GoalForms::Meets(goal) => {
            let given = goal.obligation.given_in();
            let asked = Asked::Meets(goal.obligation, &given);
            at_sizes(asked, within, bounds, |cases| {
                Witness::broken(cases.met(goal.obligation), || cases.named()).ok()
            })
        }
        // One asked across a call is a step, whose state no case gives.
        GoalForms::ForInputs(goal) if !goal.across() => match goal.trial() {
            Ok(trial) => {
                let asked = Asked::Inputs(&trial, goal.trusted());
                let said = at_sizes(asked, within, bounds, |cases| {
                    let inputs = cases.gives(&trial)?;
                    Some(Witness::Inputs(inputs, cases.named_calls()))
                });
                match said {
                    // An op was given what its interface promises, which a provider has to show.
                    Small::Concluded(Concluded::Holds(_)) if goal.mentions_an_interface() => {
                        Small::Silent(Silence::Unread(None))
                    }
                    said => said,
                }
            }
            Err(_) => Small::Silent(Silence::Unread(None)),
        },
        GoalForms::Holds(goal) => {
            let Ok(rule) = contract(goal.rule) else {
                return Small::Silent(Silence::Unread(None));
            };
            if goal.rule.route().is_some_and(|route| route.over_run()) {
                let machine = goal.rule.machine().and_then(|one| one.model()?.ok());
                return machine.map_or(Small::Silent(Silence::OfRun), |machine| {
                    of_runs(OfRuns::Along(rule, machine), within, bounds)
                });
            }
            let mut said = rule.when().into_iter().chain([rule.then()]);
            if said.any(TermRef::reads_state) {
                return Small::Silent(Silence::OfRun);
            }
            // A law of what no body gives is no reason for itself.
            let law = goal.rule.given_law().is_some();
            let given = if law {
                Trusted::Besides(goal.rule.id())
            } else {
                Trusted::All
            };
            match at_sizes(Asked::Rule(rule, given), within, bounds, |_| None) {
                Small::Concluded(Concluded::Breaks(_)) if law => Small::Silent(Silence::Unimplied),
                said => said,
            }
        }
        GoalForms::Step(StepGoal::Keeps(goal)) => of_runs(OfRuns::Step(goal.held), within, bounds),
        GoalForms::Step(StepGoal::Instances(goal)) => {
            of_runs(OfRuns::Member(goal.member), within, bounds)
        }
        _ => Small::Silent(Silence::OfRun),
    }
}

/// What runs say of `of`: at each size within `bounds`, those of as many
/// steps, and longer ones where the values of the size are all there are.
fn of_runs<'q, 'm>(of: OfRuns<'q, 'm>, within: &'m Interpreted, bounds: Bounds) -> Small<'m> {
    let shown = |cases: &Cases<'q, 'm>| Some(Witness::Run(cases.ran()));
    let left = Rc::new(Cell::new(bounds.steps));
    let (mut upto, mut untaken) = (0, 0);
    // How it depends on when what is sent comes, as the last size says.
    let mut in_turn = None;
    for size in 1..=bounds.most {
        let far = Far {
            each: size,
            most: if bounds.every { LONGEST } else { size },
        };
        match at_size(Asked::Run(of, far), within, (size, &left), &shown) {
            AtSize::Said(said) => return said,
            AtSize::Unsettled(why @ Silence::Unsettled(..)) => return Small::Silent(why),
            AtSize::Unsettled(why) => in_turn = Some(why),
            AtSize::Spent { .. } if upto > 0 || in_turn.is_some() => break,
            AtSize::Spent { taken: false } if untaken > 0 => break,
            AtSize::Spent { .. } => return Small::Silent(Silence::TooMany),
            AtSize::Unbroken {
                held: true,
                grows: false,
                ..
            } => return Small::UpTo(bounds.most),
            AtSize::Unbroken {
                held,
                untaken: is_untaken,
                grows,
                goes_on,
                ..
            } => {
                if held {
                    upto = size;
                } else if is_untaken {
                    untaken = size;
                }
                // A larger size has no other run, or longer ones alone.
                if !grows || goes_on && bounds.every {
                    break;
                }
            }
        }
    }
    if let Some(why) = in_turn {
        return Small::Silent(why);
    }
    match (upto, untaken) {
        (0, 0) => Small::Silent(Silence::NoneMeet(bounds.most)),
        (0, untaken) => Small::Silent(Silence::NoRun(untaken)),
        (upto, _) => Small::UpTo(upto),
    }
}

/// What one size said, told to the profile when it is left.
struct Told {
    size: SizeProfile,
    began: Instant,
    /// The steps left, and how many there were.
    left: (Rc<Cell<u64>>, u64),
}

impl Told {
    fn at(size: usize, left: &Rc<Cell<u64>>) -> Told {
        Told {
            size: SizeProfile {
                size,
                ..SizeProfile::default()
            },
            began: Instant::now(),
            left: (Rc::clone(left), left.get()),
        }
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        let (left, had) = &self.left;
        self.size.steps = had - left.get();
        self.size.elapsed_us = u64::try_from(self.began.elapsed().as_micros()).unwrap_or(u64::MAX);
        crate::profile::record_size(std::mem::take(&mut self.size));
    }
}

/// What the cases of one size say.
enum AtSize<'m> {
    /// This, whatever a larger size says.
    Said(Small<'m>),
    /// It breaks at none of them.
    Unbroken {
        /// Whether it holds at one, and what it is given is not false at each.
        held: bool,
        /// Whether they are runs that start, none of which takes the step it
        /// is asked of.
        untaken: bool,
        /// Whether a larger size has others.
        grows: bool,
        /// Whether those are longer runs alone.
        goes_on: bool,
        /// The size that has every one, where its types have few.
        every_at: Option<usize>,
    },
    /// They have no answer for this, and those of a larger size may.
    Unsettled(Silence),
    /// They are more than the steps left, with whether any run already took the step.
    Spent { taken: bool },
}

/// What the cases of `asked` of the size `size` say within the steps `left`,
/// with what `shown` says of the one that breaks it.
fn at_size<'q, 'm>(
    asked: Asked<'q, 'm>,
    within: &'m Interpreted,
    (size, left): (usize, &Rc<Cell<u64>>),
    shown: &impl Fn(&Cases<'q, 'm>) -> Option<Witness<'m>>,
) -> AtSize<'m> {
    let silent = |why| AtSize::Said(Small::Silent(why));
    let of_runs = matches!(asked, Asked::Run(..));
    let mut cases = Cases::of(within, asked, size, left);
    let mut told = Told::at(size, left);
    while let Some(said) = cases.next_said() {
        match said {
            Said::Held => told.size.held += 1,
            Said::Refused => told.size.refused += 1,
            Said::Broke => {
                let broken = shown(&cases).unwrap_or_else(|| {
                    let computed = ModelValue::truth(within.model(), false);
                    Witness::Value(computed, cases.named())
                });
                return AtSize::Said(Small::Concluded(Concluded::Breaks(broken)));
            }
            Said::Unread => {
                told.size.unread += 1;
                let why = cases.unread();
                told.size.why = why.map(|why| fair_base::Plainly(&why).to_string());
            }
        }
        if told.size.unread > UNREAD {
            break;
        }
    }
    if cases.spent() {
        return AtSize::Spent {
            taken: told.size.held > 0,
        };
    }
    if let Some(unmade) = cases.unmade() {
        let words = fair_base::Plainly(&unmade);
        told.size.why = Some(format!("too few values of {words} are found"));
        return silent(Silence::Few(unmade));
    }
    if told.size.unread > 0 {
        return match cases.stands_for() {
            Some(var) => AtSize::Unsettled(Silence::Unsettled(size, var)),
            None => silent(Silence::Unread(cases.unread())),
        };
    }
    let is_seen = match cases.waited() {
        Waited::Ends => true,
        Waited::Unseen => false,
        Waited::Stuck(ran) => {
            return AtSize::Said(Small::Concluded(Concluded::Breaks(Witness::Run(ran))));
        }
    };
    if cases.comes_in_turn() {
        let why = match cases.waits() {
            true if is_seen => Silence::InTurn,
            true => Silence::Unsaid,
            false => Silence::OutOfTurn,
        };
        // A larger size may break it in turn too.
        return if cases.grows() {
            AtSize::Unsettled(why)
        } else {
            silent(why)
        };
    }
    if !is_seen && !cases.grows() {
        return silent(Silence::Unsaid);
    }
    let stopped = cases.never_start();
    if !stopped.is_empty() && cases.complete() {
        let named = |rule: Declared<'m, kind::Rule>| CitedText::new().cite(rule.path());
        return silent(Silence::NoStart(stopped.into_iter().map(named).collect()));
    }
    let held = told.size.held > 0 && is_seen;
    let untaken = told.size.held == 0 && cases.runs_start();
    // A step no run takes breaks nothing.
    if (held || untaken) && cases.complete() {
        let by = if of_runs {
            Evidence::Runs
        } else {
            Evidence::Computed
        };
        return AtSize::Said(Small::Concluded(Concluded::Holds(by)));
    }
    AtSize::Unbroken {
        held,
        untaken,
        grows: cases.grows(),
        goes_on: cases.goes_on(),
        every_at: cases.every_at(),
    }
}

/// What the cases of `asked` say at each size within `bounds` in turn, with
/// what `shown` says of the one that breaks it.
fn at_sizes<'q, 'm>(
    asked: Asked<'q, 'm>,
    within: &'m Interpreted,
    Bounds { most, every, steps }: Bounds,
    shown: impl Fn(&Cases<'q, 'm>) -> Option<Witness<'m>>,
) -> Small<'m> {
    let mut upto = 0;
    let mut unsettled = None;
    let mut every = every;
    let left = Rc::new(Cell::new(steps));
    for size in 1..=most {
        let (held, grows, every_at) = match at_size(asked, within, (size, &left), &shown) {
            AtSize::Said(said) => return said,
            AtSize::Unbroken {
                held,
                grows,
                every_at,
                ..
            } => (held, grows, every_at),
            AtSize::Unsettled(why) => {
                unsettled = Some(why);
                continue;
            }
            AtSize::Spent { .. } => {
                return match (upto, size, unsettled) {
                    (0, _, Some(why)) => Small::Silent(why),
                    (0, 1, None) => Small::Silent(Silence::TooMany),
                    (0, _, None) => Small::Silent(Silence::NoneMeet(size - 1)),
                    (upto, ..) => Small::UpTo(upto),
                };
            }
        };
        if held {
            upto = size;
        }
        // A larger size gives no other case.
        if !grows {
            return if held {
                Small::UpTo(most)
            } else {
                Small::Silent(Silence::NoneMeet(most))
            };
        }
        // Where its types have few values it is asked of every one, within
        // half of the steps, before the sizes between.
        if let Some(size) = every_at.filter(|_| every) {
            every = false;
            let kept = left.get() / 2;
            left.set(left.get() - kept);
            if let AtSize::Said(Small::Concluded(said)) =
                at_size(asked, within, (size, &left), &shown)
            {
                return Small::Concluded(said);
            }
            left.set(left.get() + kept);
        }
    }
    match unsettled {
        _ if upto > 0 => Small::UpTo(upto),
        Some(why) => Small::Silent(why),
        None => Small::Silent(Silence::NoneMeet(most)),
    }
}
