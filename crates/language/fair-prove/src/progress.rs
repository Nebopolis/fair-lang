//! The progress check, which decides a rule over a run from the steps of
//! the machines:
//! - `when O then ◇≤ d · P` over one machine's states holds when every
//!   path from the states the occasion leaves the machine in reaches a
//!   state where P holds, each state on the way leaves by a transition on
//!   its own timer's event or the reply it waits for, and what the slowest
//!   path waits, in its states and in the calls its steps make, adds to no
//!   more than d (the timeline module composes the waits);
//! - every call of an op that a step of a machine takes answers within the
//!   op's `clock.limit`, composed the same way;
//! - `when P then once Q` over one machine's states holds when no path
//!   from the initial state reaches a state where P holds without passing
//!   a state where Q holds;
//! - `◇ (R.c = v)`, where `R.c` is a var of the component R and v a var
//!   that holds records E, holds when a flow `via latest` carries E to R,
//!   and every step that changes what v holds sends an E.

use std::collections::{BTreeMap, BTreeSet};

use fair_interp::eval::Eval;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::{Branded, MachineRef, Own, Per, State, StepRef};
use fair_sema::model::machine::Asked;
use fair_sema::term::Contract;
use fair_terms::{RunClaim, TermRef};

use crate::lower::{Concluding, NoTerm, Taken};
use crate::prover::Prover;
use crate::timeline::{Cut, Held, Walk};
use crate::verdict::{Blocker, Concluded, Overrun, Stall, StallAt, StallsOmitted, Witness};

/// The most stalling states one progress finding lists before stating how many it left out.
const MOST_STALLS: usize = 16;

/// A value kept for each state of a machine.
type PerState<'m, 'b, V> = Per<'m, 'b, State<'m>, V>;

/// Starts collected for a bounded progress rule, with any undecided guard/condition error.
struct CollectedStarts<'m> {
    starts: Vec<(State<'m>, StepRef<'m>)>,
    undecided: Option<NoTerm<'m>>,
}

/// What the progress check reads besides the rule.
pub(crate) struct Runs<'p, 'm> {
    pub(crate) prover: &'p Prover<'m>,
}

impl<'m> Runs<'_, 'm> {
    /// The verdict on the rule `rule`, opened as `contract`, over a run,
    /// where it is one of the forms the check reads.
    pub(crate) fn decide(
        &self,
        rule: Declared<'m, kind::Rule>,
        contract: &Contract<'m>,
    ) -> Option<Concluding<'m>> {
        match contract.run_claim()? {
            RunClaim::Within { bound, target } => self.bounded(rule, contract, (bound, target)),
            RunClaim::Always(_) => None,
            // `◇` with no `when` is decided by catching up.
            RunClaim::Eventually(target) => {
                let unasked = contract.when().is_none();
                unasked.then(|| self.catches_up(target)).flatten()
            }
            RunClaim::Once(target) => self.once(rule, contract, target),
        }
    }

    /// Whether every call of `op` that a step of a machine takes answers within the least `clock.limit` in effect on the op: the waits of the calls each such step makes, composed as for a bounded run. An op with a limit that no step takes holds: the limit is a bound no step can break. An op with no limit has no bound to prove.
    pub(crate) fn answers(&self, op: Declared<'m, kind::Op>) -> Concluding<'m> {
        let within = self.prover.within();
        let mut eval = Eval::over(within);
        let limit = match eval.limit(op, None) {
            Ok(Some(limit)) => limit,
            Ok(None) => return Err(NoTerm::NO_TACTIC),
            Err(why) => return Err(NoTerm::from(why)),
        };
        let mut walk = Walk::new(self.prover, &mut eval);
        for taker in op.takers() {
            let why = match walk.answers(taker, limit) {
                Ok(true) => continue,
                Ok(false) => Overrun::Late,
                Err(Held::Waits(why)) => why,
                Err(Held::Undecided(why)) => {
                    crate::profile::record_timeline_points(walk.points());
                    return Err(why);
                }
            };
            crate::profile::record_timeline_points(walk.points());
            return Ok(Concluded::Breaks(Witness::Answers { op, why }));
        }
        crate::profile::record_timeline_points(walk.points());
        Ok(Concluded::computed(within.model(), true))
    }

    /// The machine a rule stands under.
    fn machine(rule: Declared<'m, kind::Rule>) -> Option<MachineRef<'m>> {
        rule.machine()?.model()?.ok()
    }

    /// Collects the `(state, step)` starts for a bounded progress rule, along with
    /// the first undecided guard/condition error encountered while filtering steps.
    fn collect_starts<'b>(
        &self,
        m: Branded<'m, 'b>,
        contract: &Contract<'m>,
    ) -> Result<CollectedStarts<'m>, NoTerm<'m>> {
        let mut starts = Vec::new();
        let mut undecided = None;
        for step in steps_on(m, contract)? {
            if let Some(when) = contract.when() {
                match self.prover.step_taken_where(*step, when) {
                    Ok(Concluded::Breaks(_)) => continue,
                    Err(why) => undecided = undecided.or(Some(why)),
                    Ok(Concluded::Holds(_)) => {}
                }
            }
            starts.extend(step.entered().into_iter().map(|state| (*state, *step)));
        }
        starts.sort_by_key(|(state, _)| *state);
        starts.dedup();
        Ok(CollectedStarts { starts, undecided })
    }

    /// `◇≤ d · P`, from the states the steps on the occasion's events leave
    /// the machine in, of the steps taken where the condition holds.
    fn bounded(
        &self,
        rule: Declared<'m, kind::Rule>,
        contract: &Contract<'m>,
        (bound, target): (TermRef<'m>, TermRef<'m>),
    ) -> Option<Concluding<'m>> {
        let within = self.prover.within();
        Self::machine(rule)?.branded(|m| {
            let mut eval = Eval::over(within);
            let targets = match targets(m, target, &mut eval) {
                Ok(Some(targets)) => targets,
                Ok(None) => return None,
                Err(why) => return Some(Err(why.into())),
            };
            // A bound that is no number is as unread as one that has no value.
            let limit = eval.value(bound).ok()?.raw().as_num()?;
            let goal: BTreeSet<_> = (targets.iter())
                .filter(|(_, on)| **on)
                .map(|(state, _)| *state)
                .collect();
            let CollectedStarts { starts, undecided } = match self.collect_starts(m, contract) {
                Ok(found) => found,
                Err(why) => return Some(Err(why)),
            };
            let mut walk = Walk::new(self.prover, &mut eval);
            let mut stalls: BTreeMap<StallAt<'m>, Stall<'m>> = BTreeMap::new();
            let mut unread = false;
            let mut walk_undecided = None;
            let rule_points = self.prover.limits().timeline_points().saturating_mul(4);
            let mut spent = 0usize;
            let mut budget_hit = false;
            let mut unchecked = BTreeSet::new();
            for (at, start) in starts.iter().enumerate() {
                if !stalls.is_empty() && spent >= rule_points {
                    budget_hit = true;
                    for (state, _) in &starts[at..] {
                        if !goal.contains(state) && !stalls.contains_key(&StallAt::State(*state)) {
                            unchecked.insert(*state);
                        }
                    }
                    break;
                }
                // Each start is its own timeline, sharing the machine's evaluated timers.
                let mut scope = match walk.to(&goal, &mut stalls) {
                    Ok(scope) => scope,
                    Err(why) => {
                        crate::profile::record_timeline_points(spent);
                        return Some(Err(why));
                    }
                };
                let outcome = walk.holds(&mut scope, *start, limit);
                spent = spent.saturating_add(walk.points());
                match outcome {
                    Ok(true) => {}
                    Ok(false) => {
                        let key = if goal.contains(&start.0) {
                            StallAt::Step(start.1)
                        } else {
                            StallAt::State(start.0)
                        };
                        stalls.entry(key).or_insert(Stall::Waits(Overrun::Late));
                    }
                    Err(Cut::Stall(at, why)) => {
                        stalls.entry(at).or_insert(why);
                    }
                    Err(Cut::Waits(why)) => {
                        stalls
                            .entry(StallAt::Step(start.1))
                            .or_insert(Stall::Waits(why));
                    }
                    Err(Cut::Unread) => unread = true,
                    Err(Cut::Undecided(why)) => {
                        if matches!(why, NoTerm::Undecided(Blocker::Timeline(_))) {
                            budget_hit = true;
                            if !goal.contains(&start.0)
                                && !stalls.contains_key(&StallAt::State(start.0))
                            {
                                unchecked.insert(start.0);
                            }
                        }
                        walk_undecided = walk_undecided.or(Some(why));
                    }
                }
            }
            crate::profile::record_timeline_points(spent);
            unchecked.retain(|state| !stalls.contains_key(&StallAt::State(*state)));
            if let Some(witness) = stalls_witness(stalls, budget_hit, unchecked.len()) {
                return Some(match undecided {
                    Some(why) => Err(why),
                    None => Ok(Concluded::Breaks(witness)),
                });
            }
            if unread {
                return None;
            }
            if let Some(why) = walk_undecided {
                return Some(Err(why));
            }
            Some(Ok(Concluded::computed(within.model(), true)))
        })
    }

    /// `when P then once Q`: a search from the initial state that never
    /// enters a state where Q holds finds no state where P holds. It goes on
    /// by each step that can be taken, and a state it finds only by a step
    /// whose guard is not decided leaves the rule undecided.
    fn once(
        &self,
        rule: Declared<'m, kind::Rule>,
        contract: &Contract<'m>,
        target: TermRef<'m>,
    ) -> Option<Concluding<'m>> {
        let within = self.prover.within();
        Self::machine(rule)?.branded(|m| {
            if contract.names_steps() {
                return None;
            }
            let mut eval = Eval::over(within);
            let occasion = match targets(m, contract.when()?, &mut eval) {
                Ok(Some(targets)) => targets,
                Ok(None) => return None,
                Err(why) => return Some(Err(why.into())),
            };
            let passed = match targets(m, target, &mut eval) {
                Ok(Some(targets)) => targets,
                Ok(None) => return None,
                Err(why) => return Some(Err(why.into())),
            };
            let initial = m.initial().ok()?;
            let mut doubt = None;
            // By the steps that can be taken, then by those not decided too.
            for goes_by_doubted in [false, true] {
                let mut seen = m.per_state(|_| false);
                let mut open: Vec<_> = initial.members().collect();
                while let Some(state) = open.pop() {
                    let is_target = *passed.get(state);
                    let was_seen = std::mem::replace(seen.get_mut(state), true);
                    if is_target || was_seen {
                        continue;
                    }
                    if *occasion.get(state) {
                        return Some(match doubt {
                            Some(why) if goes_by_doubted => Err(why),
                            _ => Ok(Concluded::computed(within.model(), false)),
                        });
                    }
                    for step in m.steps().filter(|step| step.leaves(*state)) {
                        match self.prover.step_guard(*step) {
                            Taken::Always | Taken::Can => {}
                            Taken::Never => continue,
                            Taken::Maybe(why) => {
                                doubt.get_or_insert(why);
                                if !goes_by_doubted {
                                    continue;
                                }
                            }
                        }
                        open.extend(step.target_set().into_iter().flat_map(|set| set.members()));
                    }
                }
                if doubt.is_none() {
                    break;
                }
            }
            Some(Ok(Concluded::computed(within.model(), true)))
        })
    }

    /// `◇ (R.c = v)`.
    fn catches_up(&self, target: TermRef<'m>) -> Option<Concluding<'m>> {
        let within = self.prover.within();
        let (left, right) = target.equated()?;
        let var = |side: TermRef<'m>| {
            let path = side.place()?;
            let var = within.model().place(&path)?.var()?;
            path.is_whole().then(|| (var, var.component()))
        };
        let (left, right) = (var(left)?, var(right)?);
        let (((_, Some(receiver)), (value, _)) | ((value, _), (_, Some(receiver)))) = (left, right)
        else {
            return None;
        };
        let [element] = value.named_records()[..] else {
            return None;
        };
        let unsent = |step| {
            Concluded::Breaks(Witness::Unsent {
                record: element,
                to: receiver,
                step,
            })
        };
        if !receiver.takes_latest(element) {
            return Some(Ok(unsent(None)));
        }
        // A step that surely sends none breaks it, whatever another holds.
        let mut unread = None;
        for machine in within.model().modelled_machines() {
            for step in machine.steps() {
                if !step.changes_var(value, element) {
                    continue;
                }
                match step.sends(element) {
                    Ok(true) => {}
                    Ok(false) => match step.unmade_send(element) {
                        Ok(Some(unmade)) => {
                            return Some(Err(
                                crate::verdict::Blocker::Unmeant(unmade.said()).into()
                            ));
                        }
                        Ok(None) => {
                            return Some(Ok(unsent(step.first_pair())));
                        }
                        Err(why) => unread = unread.or(Some(why)),
                    },
                    Err(why) => unread = unread.or(Some(why)),
                }
            }
        }
        for end in within.model().lifespan_ends() {
            let Some((fair_sema::model::lifespan::CutStep::Machine(step), _)) = end.cut() else {
                continue;
            };
            if !end.changes_var(value, element) {
                continue;
            }
            match end.sends(element) {
                Ok(true) => {}
                Ok(false) => {
                    return Some(Ok(unsent(step.first_pair())));
                }
                Err(why) => unread = unread.or(Some(why)),
            }
        }
        Some(match unread {
            Some(why) => Err(NoTerm::Failed(why.clone())),
            None => Ok(Concluded::computed(within.model(), true)),
        })
    }
}

/// Builds the witness for a breaking bounded-progress rule from the collected
/// stalls, capping the listing at [`MOST_STALLS`].
fn stalls_witness<'m>(
    stalls: BTreeMap<StallAt<'m>, Stall<'m>>,
    budget_hit: bool,
    unchecked: usize,
) -> Option<Witness<'m>> {
    let mut entries = stalls.into_iter();
    let first = entries.next()?;
    let rest: Box<[_]> = entries.by_ref().take(MOST_STALLS - 1).collect();
    let more = entries.count();
    let omitted = if budget_hit {
        StallsOmitted::Budget { more, unchecked }
    } else if more > 0 {
        StallsOmitted::More(more)
    } else {
        StallsOmitted::None
    };
    Some(Witness::Stalls {
        first,
        rest,
        omitted,
    })
}

/// The states `P` names: `state ∈ S` or `state = v`, where `state` reads
/// the machine's state and the other side computes.
///
/// Returns `Ok(None)` when `target` is not of that syntactic form or fails to
/// evaluate to a known value; returns `Err(Fault::Misformed)` when evaluation
/// produced a value ruled out by the machine's state enum type.
fn targets<'m, 'b>(
    m: Branded<'m, 'b>,
    target: TermRef<'m>,
    eval: &mut Eval<'m>,
) -> Result<Option<PerState<'m, 'b, bool>>, crate::lower::Fault> {
    let machine = m.machine();
    let (in_set, (state, named)) = match target.member_of() {
        Some(found) => (true, found),
        None => match target.equated() {
            Some(found) => (false, found),
            None => return Ok(None),
        },
    };
    if !machine.is_state(state) {
        return Ok(None);
    }
    let Ok(value) = eval.value(named) else {
        return Ok(None);
    };
    let named = if in_set {
        let members = value.members().ok_or(crate::lower::Fault::Misformed)?;
        machine
            .named(members.iter())
            .map_err(|_| crate::lower::Fault::Misformed)?
    } else {
        machine
            .named([&value])
            .map_err(|_| crate::lower::Fault::Misformed)?
    };
    Ok(Some(m.per_state(|state| named.contains(&*state))))
}

/// The steps on one of the occasion's events.
///
/// # Errors
/// The occasion matches an event's fields with a pattern: the steps a run
/// takes on it are not read without the fields.
fn steps_on<'m, 'b>(
    m: Branded<'m, 'b>,
    rule: &Contract<'m>,
) -> Result<Vec<Own<'b, StepRef<'m>>>, NoTerm<'m>> {
    let mut steps = Vec::new();
    for step in m.steps() {
        let mut asked = false;
        for event in step.events() {
            match rule.asked(m.machine(), event.id()) {
                Asked::No => {}
                Asked::Plain => asked = true,
                Asked::Matching(_) => {
                    let what = fair_base::CitedText::new().text(
                        "the occasion matches an event's fields with a pattern, \
                         which a run is not read by",
                    );
                    return Err(crate::verdict::Blocker::Unmeant(what).into());
                }
            }
        }
        if asked {
            steps.push(step);
        }
    }
    Ok(steps)
}
