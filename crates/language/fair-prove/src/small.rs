//! A goal computed at every small value of what it reads: a value that breaks
//! it is an example, and where none does it holds up to that size. It is
//! asked of a goal the solver leaves open, and of one stated to be checked up
//! to a size.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use fair_base::{Cited, CitedText};
use fair_interp::eval::Eval;
use fair_interp::interp::case::{Asked, Cases, Said};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::session::Trusted;
use fair_lang_base::Rational;
use fair_sema::model::declared::{Any, Declared};
use fair_sema::model::value::ModelValue;
use fair_terms::TermRef;

use crate::goal::{Goal, GoalForms};
use crate::profile::SizeProfile;
use crate::prover::{ProverLimits, contract};
use crate::verdict::{Blocker, Concluded, Evidence, Verdict, Witness};

/// The most cases with no answer before the goal is left as it is.
const UNREAD: usize = 64;

/// The largest size a goal the solver leaves open is computed at.
const LARGEST: usize = 8;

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
    /// Those of the least size are more than the check computes.
    TooMany,
    /// Too few values are found of this type.
    Few(CitedText<Cited>),
    /// The goal has no answer at some, for this reason where one is known.
    Unread(Option<CitedText<Cited>>),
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
            Silence::TooMany => text.text("the values of size 1 are too many to check"),
            Silence::Few(of) => text.text("too few values are found of ").then(of),
            Silence::Unread(None) => text.text("it has no answer at some values"),
            Silence::Unread(Some(why)) => text.text("it has no answer at some values: ").then(why),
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
    asked(goal, within, (LARGEST, limits.steps()))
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
    Ok(match asked(goal, within, (size, limits.stated_steps())) {
        Small::Concluded(concluded) => Verdict::Concluded(concluded),
        Small::UpTo(reached) if reached == size => {
            Verdict::Concluded(Concluded::Holds(Evidence::UpTo(size)))
        }
        Small::UpTo(reached) => Verdict::Undecided(Blocker::Short(reached, size)),
        Small::Silent(why) => return Err(why),
    })
}

/// The rule or the law `goal` asks, which `via upto` may stand on.
pub(crate) fn stated_by<'m>(goal: &Goal<'m>) -> Option<Declared<'m, Any>> {
    match &goal.0 {
        GoalForms::ForInputs(goal) => Some(goal.stated_by()),
        GoalForms::Holds(goal) => Some(goal.rule.any()),
        _ => None,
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

/// What the values of what `goal` reads say of it at each size up to the
/// first of `bounds`, within the second of steps.
fn asked<'m>(goal: &Goal<'m>, within: &'m Interpreted, bounds: (usize, u64)) -> Small<'m> {
    match &goal.0 {
        GoalForms::Meets(goal) => {
            let asked = Asked::Meets(goal.obligation);
            at_sizes(asked, within, bounds, |cases| {
                Witness::broken(cases.met(goal.obligation), || cases.named()).ok()
            })
        }
        // One asked across a call is a step, whose state no case gives.
        GoalForms::ForInputs(goal) if !goal.across() => match goal.trial() {
            Ok(trial) => {
                let asked = Asked::Inputs(&trial, goal.trusted());
                at_sizes(asked, within, bounds, |cases| {
                    let inputs = cases.gives(&trial)?;
                    Some(Witness::Inputs(inputs, cases.named_calls()))
                })
            }
            Err(_) => Small::Silent(Silence::Unread(None)),
        },
        GoalForms::Holds(goal) => {
            let over_run = goal.rule.route().is_some_and(|route| route.over_run());
            let Ok(rule) = contract(goal.rule) else {
                return Small::Silent(Silence::Unread(None));
            };
            let mut said = rule.when().into_iter().chain([rule.then()]);
            if over_run || said.any(TermRef::reads_state) {
                return Small::Silent(Silence::OfRun);
            }
            // A law of what no body gives is no reason for itself.
            let law = goal.rule.stated_law().is_some();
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
        _ => Small::Silent(Silence::OfRun),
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

/// What the cases of `asked` say at each size up to `most` in turn, within
/// `steps`, with what `shown` says of the one that breaks it.
fn at_sizes<'q, 'm>(
    asked: Asked<'q, 'm>,
    within: &'m Interpreted,
    (most, steps): (usize, u64),
    shown: impl Fn(&Cases<'q, 'm>) -> Option<Witness<'m>>,
) -> Small<'m> {
    let mut upto = 0;
    let left = Rc::new(Cell::new(steps));
    for size in 1..=most {
        let mut cases = Cases::of(within, asked, size, &left);
        let mut told = Told::at(size, &left);
        while let Some(said) = cases.next_said() {
            match said {
                Said::Held => told.size.held += 1,
                Said::Refused => told.size.refused += 1,
                Said::Broke => {
                    let broken = shown(&cases).unwrap_or_else(|| {
                        let computed = ModelValue::truth(within.model(), false);
                        Witness::Value(computed, cases.named())
                    });
                    return Small::Concluded(Concluded::Breaks(broken));
                }
                Said::Unread => {
                    told.size.unread += 1;
                    let why = cases.unread();
                    told.size.why = why.map(|why| fair_base::Plainly(&why).to_string());
                }
            }
            if told.size.unread > UNREAD {
                return Small::Silent(Silence::Unread(cases.unread()));
            }
        }
        if cases.spent() {
            return match (upto, size) {
                (0, 1) => Small::Silent(Silence::TooMany),
                (0, _) => Small::Silent(Silence::NoneMeet(size - 1)),
                (upto, _) => Small::UpTo(upto),
            };
        }
        if let Some(unmade) = cases.unmade() {
            let words = fair_base::Plainly(&unmade);
            told.size.why = Some(format!("too few values of {words} are found"));
            return Small::Silent(Silence::Few(unmade));
        }
        if told.size.unread > 0 {
            return Small::Silent(Silence::Unread(cases.unread()));
        }
        let held = told.size.held > 0;
        if held {
            upto = size;
            if cases.complete() {
                return Small::Concluded(Concluded::Holds(Evidence::Computed));
            }
        }
        // A larger size gives no other case.
        if !cases.grows() {
            return if held {
                Small::UpTo(most)
            } else {
                Small::Silent(Silence::NoneMeet(most))
            };
        }
    }
    if upto == most {
        Small::UpTo(upto)
    } else {
        Small::Silent(Silence::NoneMeet(most))
    }
}
