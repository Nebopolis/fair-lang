//! The progress check, which decides a rule over a run from the steps of
//! the machines:
//! - `when O then ◇≤ d · P` over one machine's states holds when every
//!   path from the states the occasion leaves the machine in reaches a
//!   state where P holds, each state on the way leaves by a transition on
//!   its own timer's event or the reply it waits for, and what the slowest
//!   path waits, in its states and in the calls its steps make, adds to no
//!   more than d (the timeline module composes the waits);
//! - every call of an op that a step of a machine takes answers within the
//!   op's `ends_within` bound, composed the same way;
//! - `when P then once Q` over one machine's states holds when no path
//!   from the initial state reaches a state where P holds without passing
//!   a state where Q holds;
//! - `◇ P` (with no `when`) holds when, from a state where `P` holds and
//!   nothing is on the way, every step that changes what `P` reads or sends
//!   toward it, followed by the receiver steps for each sent item in order,
//!   leaves `P` true; under `via delivers { as = newest }`, `P` must hold
//!   after the newest item alone regardless of what the receiver held.

use std::collections::{BTreeMap, BTreeSet};

use fair_interp::eval::Eval;
use fair_interp::interp::session::{SendAt, Settle, SettleHop, SkipHop};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::{
    Branded, MachineRef, Own, Per, State, StepGuard, StepRef, StepTaking,
};
use fair_sema::model::lines::LineRef;
use fair_sema::model::machine::{Asked, Event};
use fair_sema::model::place::{Place, PlaceAt};
use fair_sema::model::steps::{DesignStep, SettleSteps};
use fair_sema::std_items::{DeliveryMode, GivenFn};
use fair_sema::term::Contract;
use fair_terms::{Callee, Form, Operation, RunClaim, TermRef, Written};
use fair_value::ValueOf;

use crate::lower::{Concluding, NoTerm, Taken};
use crate::prover::Prover;
use crate::timeline::{Cut, Held, Walk};
use crate::verdict::{
    Blocker, Concluded, Evidence, Overrun, Stall, StallAt, StallsOmitted, Witness,
};

/// Maximum number of receiver hops in one settle chain before returning undecided.
const MAX_SETTLE_HOPS: usize = 8;
/// Maximum number of settle chains explored for one root step.
const MAX_SETTLE_BRANCHES: usize = 64;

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
        if let Some(claim) = contract.run_claim() {
            return match claim {
                RunClaim::Within { bound, target } => self.bounded(rule, contract, (bound, target)),
                RunClaim::Always(_) => None,
                // `◇ P` with no `when` settles when all sent items are taken,
                // except single-machine liveness over one home (`small.rs`).
                RunClaim::Eventually(target) => {
                    let unasked = contract.when().is_none();
                    unasked.then(|| self.settles(rule, target)).flatten()
                }
                RunClaim::Once(target) => self.once(rule, contract, PastClaim::State(target)),
            };
        }
        let event = history_occurred(self.prover.within().model(), contract.then())?;
        self.once(rule, contract, PastClaim::Event(event))
    }

    /// Whether every call of `op` that a step of a machine takes answers within its `ends_within` bound: the waits of the calls each such step makes, composed as for a bounded run. An op with a bound that no step takes holds: the bound is one no step can break. An op with no bound has none to prove.
    pub(crate) fn answers(&self, op: Declared<'m, kind::Op>) -> Concluding<'m> {
        let within = self.prover.within();
        let mut eval = Eval::over(within);
        let limit = match eval.ends_within(op, None) {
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
        for (step, events) in steps_on(m, contract)? {
            if matches!(step.step_guard(), Ok(StepGuard::Untaken)) {
                if !step.stays() {
                    continue;
                }
                for state in step.entered() {
                    if state.is_terminal() {
                        continue;
                    }
                    let mut taken = false;
                    for &event in &events {
                        let pair = state.on(event);
                        if contract.when().is_none() {
                            if !pair.has_takers() {
                                taken = true;
                                break;
                            }
                            if pair.takers().any(|taker| {
                                matches!(taker.step().taking(), StepTaking::Always)
                                    && taker.step().sets_left().is_ok_and(|mut sets| {
                                        sets.any(|set| set.contains(*state) && !set.chooses())
                                    })
                            }) {
                                continue;
                            }
                        }
                        match self.prover.untaken_where(pair, contract.when()) {
                            Ok(Concluded::Breaks(_)) => {}
                            Err(why) => {
                                undecided = undecided.or(Some(why));
                                taken = true;
                                break;
                            }
                            Ok(Concluded::Holds(_)) => {
                                taken = true;
                                break;
                            }
                        }
                    }
                    if taken {
                        starts.push((*state, *step));
                    }
                }
                continue;
            }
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

    /// `when P then once Q`, `last(e) ≠ none`, or `since(e) ≠ none`: a search
    /// from the initial state that never enters a state where Q holds (or never
    /// takes a step on event `e`) finds no state where P holds. It goes on by
    /// each step that can be taken, and a state it finds only by a step whose
    /// guard is not decided leaves the rule undecided.
    fn once(
        &self,
        rule: Declared<'m, kind::Rule>,
        contract: &Contract<'m>,
        claim: PastClaim<'m>,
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
            let past = match claim {
                PastClaim::State(target) => match targets(m, target, &mut eval) {
                    Ok(Some(targets)) => Past::State(targets),
                    Ok(None) => return None,
                    Err(why) => return Some(Err(why.into())),
                },
                PastClaim::Event(event) => {
                    let ValueOf::Node(node) = eval.value(event).ok()?.into_raw() else {
                        return None;
                    };
                    let event = within
                        .model()
                        .declaration(node.declaration()?)
                        .as_kind::<kind::Event>()?;
                    Past::Event(event)
                }
            };
            let initial = m.initial().ok()?;
            let mut doubt = None;
            // By the steps that can be taken, then by those not decided too.
            for goes_by_doubted in [false, true] {
                let mut seen = m.per_state(|_| false);
                let mut open: Vec<_> = initial.members().collect();
                while let Some(state) = open.pop() {
                    let is_target = match &past {
                        Past::State(passed) => *passed.get(state),
                        Past::Event(_) => false,
                    };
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
                        let Some(targets) = step.target_set() else {
                            continue;
                        };
                        if let Past::Event(event) = past {
                            let has_any = step.events().next().is_some();
                            if has_any && step.events().all(|ev| ev == event) {
                                continue;
                            }
                            if step.events().any(|ev| ev == event)
                                && !matches!(step.taking(), StepTaking::Always)
                            {
                                return None;
                            }
                        }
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
                        open.extend(targets.members());
                    }
                }
                if doubt.is_none() {
                    break;
                }
            }
            Some(Ok(Concluded::computed(within.model(), true)))
        })
    }

    /// `◇ P` (with no `when`): from a state where `P` holds and nothing is on
    /// the way, every step that changes what `P` reads or sends toward it,
    /// followed by receiver steps for each item sent in delivery order, leaves
    /// `P` true.
    fn settles(
        &self,
        rule: Declared<'m, kind::Rule>,
        target: TermRef<'m>,
    ) -> Option<Concluding<'m>> {
        let within = self.prover.within();
        let model = within.model();
        let reads = rule.reads_term(target);
        let SettleSteps {
            receivers,
            roots,
            between,
        } = match model.settle_steps(&reads, within.waits()) {
            Ok(found) => found,
            Err(why) => return Some(Err(NoTerm::Failed(why.clone()))),
        };

        // Single-machine liveness (`machine m { rule r must then ◇ (state = shut) }`)
        // over one home with no other writer falls through to `small.rs`.
        if let Some(owner_machine) = Self::machine(rule)
            && !model.reads_multiple_homes(&reads)
            && !receivers.iter().any(|&m| m != owner_machine)
            && !roots
                .iter()
                .any(|s| !matches!(s, DesignStep::Machine(st) if st.machine() == owner_machine))
        {
            return None;
        }

        let mut eval = Eval::over(within);
        let mut evidence = Vec::new();
        let mut undecided: Option<NoTerm<'m>> = None;

        // Expand chains for every root step first so we know every receiver step
        // on the way before checking independence.
        let mut root_chains: Vec<(DesignStep<'m>, Vec<ExpandedChain<'m>>)> =
            Vec::with_capacity(roots.len());
        let mut recv_steps: Vec<StepRef<'m>> = Vec::new();
        for &root in &roots {
            if let Some(why) = root.failure() {
                return Some(Err(NoTerm::Failed(why.clone())));
            }
            match root.unmade_sends() {
                Ok(Some(unmade)) => return Some(Err(Blocker::Unmeant(unmade.said()).into())),
                Ok(None) => {}
                Err(why) => return Some(Err(NoTerm::Failed(why.clone()))),
            }
            let stage0_sends = match step_sends(root, &receivers, &mut eval) {
                Ok(sends) => sends,
                Err(why) => return Some(Err(why)),
            };
            let chains = match expand_chains(stage0_sends, &receivers, &mut eval) {
                Ok(chains) => chains,
                Err(why) => {
                    undecided = undecided.or(Some(why));
                    continue;
                }
            };
            for chain in &chains {
                for hop in &chain.hops {
                    if let Some(step) = hop.step
                        && !recv_steps.contains(&step)
                    {
                        recv_steps.push(step);
                    }
                }
            }
            root_chains.push((root, chains));
        }

        if let Some(words) = first_interference(model, &roots, &recv_steps) {
            return Some(Err(Blocker::Unmeant(words).into()));
        }

        // Places that live in no lifespan and are not kept have no start rule,
        // so `P` must follow from the state rules alone where a run starts.
        if model.has_unlifespanned_place(&reads) {
            match self.prover.settles_at_start(rule, target, &reads) {
                Ok(Concluded::Holds(by)) => evidence.push(by),
                Ok(breaks @ Concluded::Breaks(_)) => return Some(Ok(breaks)),
                Err(why) => undecided = undecided.or(Some(why)),
            }
        }

        for (root, chains) in root_chains {
            for chain in chains {
                let settle = Settle {
                    rule,
                    target,
                    root,
                    hops: chain.hops,
                    assume_before: chain.assume_before,
                    between: between.clone(),
                };
                match self.prover.keeps_settle(&settle) {
                    Ok(Concluded::Holds(by)) => evidence.push(by),
                    Ok(Concluded::Breaks(witness)) => {
                        return Some(Ok(Concluded::Breaks(wrap_settles_witness(
                            witness,
                            root,
                            chain.unpromised,
                        ))));
                    }
                    Err(why) => undecided = undecided.or(Some(why)),
                }
            }
        }

        if let Some(why) = undecided {
            return Some(Err(why));
        }
        Some(Ok(if evidence.is_empty() {
            Concluded::computed(model, true)
        } else {
            Concluded::Holds(Evidence::all(&evidence))
        }))
    }
}

/// One `(event, flow, delivery)` arm of a `send` call.
type SendVariant<'m> = (Event, Option<LineRef<'m>>, Option<DeliveryMode>);

/// One send made by a stage toward one receiver machine, grouping alternative
/// variants of the same send call.
#[derive(Clone)]
struct StageSend<'m> {
    send_at: SendAt,
    receiver: MachineRef<'m>,
    variants: Vec<SendVariant<'m>>,
    conditional: bool,
}

/// One fully expanded chain of receiver hops from a root step.
struct ExpandedChain<'m> {
    hops: Vec<SettleHop<'m>>,
    assume_before: bool,
    unpromised: Vec<LineRef<'m>>,
}

/// Checks that no root step meets a receiver step on the way, and no two
/// receiver steps of different machines meet each other.
fn first_interference<'m>(
    model: &'m fair_sema::model::Modelled,
    roots: &[DesignStep<'m>],
    recv_steps: &[StepRef<'m>],
) -> Option<fair_base::CitedText<fair_base::Cited>> {
    for &root in roots {
        for &recv in recv_steps {
            if let Some(place) = root.meets_receiver(recv) {
                return Some(meeting_words(model, root, recv, place));
            }
        }
    }
    for (idx, &first) in recv_steps.iter().enumerate() {
        for &second in &recv_steps[idx + 1..] {
            if first.machine() == second.machine() {
                continue;
            }
            let first_step = DesignStep::Machine(first);
            if let Some(place) = first_step.meets_receiver(second) {
                return Some(meeting_words(model, first_step, second, place));
            }
        }
    }
    None
}

fn meeting_words<'m>(
    model: &'m fair_sema::model::Modelled,
    root: DesignStep<'m>,
    recv: StepRef<'m>,
    place: Option<Place>,
) -> fair_base::CitedText<fair_base::Cited> {
    let mut what = root.said().text(" and ").then(&recv.said_of_machine());
    what = match place {
        Some(place) => what
            .text(" both touch ")
            .then(&PlaceAt::new(model, place).said()),
        None => what.text(" may touch a place in common"),
    };
    what.text(
        ": send in the item what the receiver reads of the sender, \
         and have the sender read nothing of the receiver",
    )
}

fn wrap_settles_witness<'m>(
    witness: Witness<'m>,
    step: DesignStep<'m>,
    unpromised: Vec<LineRef<'m>>,
) -> Witness<'m> {
    let mut deduped = Vec::new();
    for line in unpromised {
        if !deduped.contains(&line) {
            deduped.push(line);
        }
    }
    let unpromised = deduped.into_boxed_slice();
    match witness {
        Witness::Step(reads) => Witness::Settles {
            step,
            unpromised,
            reads,
        },
        Witness::Assuming(inner, assumed) => match *inner {
            Witness::Step(reads) => Witness::Settles {
                step,
                unpromised,
                reads,
            }
            .assuming(Some(assumed)),
            other => Witness::Assuming(Box::new(other), assumed),
        },
        other => other,
    }
}

fn step_sends<'m>(
    step: DesignStep<'m>,
    receivers: &[MachineRef<'m>],
    eval: &mut Eval<'m>,
) -> Result<Vec<StageSend<'m>>, NoTerm<'m>> {
    let mut out = Vec::new();
    for send in step.sends().map_err(|why| NoTerm::Failed(why.clone()))? {
        let mut by_receiver: Vec<(MachineRef<'m>, Vec<SendVariant<'m>>)> = Vec::new();
        for arrival in send.arrivals {
            let Some(variant) = arrival.item_variant() else {
                continue;
            };
            let event = Event::Variant(variant);
            let line = arrival.line();
            let delivery = match line {
                Some(line) => eval.delivery(line).map_err(NoTerm::from)?,
                None => Some(DeliveryMode::Ordered),
            };
            for &machine in receivers {
                if !arrival.reaches_event(machine) {
                    continue;
                }
                let entry =
                    if let Some((_, list)) = by_receiver.iter_mut().find(|(m, _)| *m == machine) {
                        list
                    } else {
                        by_receiver.push((machine, Vec::new()));
                        let Some((_, list)) = by_receiver.last_mut() else {
                            continue;
                        };
                        list
                    };
                if !entry.iter().any(|(ev, l, _)| *ev == event && *l == line) {
                    entry.push((event, line, delivery));
                }
            }
        }
        for (receiver, variants) in by_receiver {
            out.push(StageSend {
                send_at: send.at,
                receiver,
                variants,
                conditional: send.conditional,
            });
        }
    }
    Ok(out)
}

fn receiver_steps(machine: MachineRef<'_>, event: Event) -> Vec<StepRef<'_>> {
    let mut steps = Vec::new();
    for state in machine.states() {
        for taker in state.on(event).takers() {
            let step = taker.step();
            if !steps.contains(&step) {
                steps.push(step);
            }
        }
    }
    steps
}

fn needs_untaken(machine: MachineRef<'_>, event: Event) -> bool {
    machine.states().any(|state| {
        !state
            .on(event)
            .takers()
            .any(|taker| matches!(taker.step().taking(), StepTaking::Always))
    })
}

fn is_superseded_newest<'m>(send: &StageSend<'m>, queue: &[(usize, StageSend<'m>)]) -> bool {
    send.variants.iter().all(|(_, line, delivery)| {
        *delivery == Some(DeliveryMode::Newest)
            && line.is_some_and(|l| {
                queue.iter().any(|(_, later)| {
                    !later.conditional
                        && later.receiver == send.receiver
                        && later
                            .variants
                            .iter()
                            .any(|(_, ll, d)| *ll == Some(l) && *d == Some(DeliveryMode::Newest))
                })
            })
    })
}

fn skipped_hop<'m>(
    from_stage: usize,
    send: &StageSend<'m>,
    event: Event,
    skip: SkipHop,
) -> SettleHop<'m> {
    SettleHop {
        from_stage,
        send_at: send.send_at,
        receiver: send.receiver,
        event,
        step: None,
        skip: Some(skip),
    }
}

/// Expands all delivery and receiver-transition branches from `stage0_sends`.
fn expand_chains<'m>(
    stage0_sends: Vec<StageSend<'m>>,
    receivers: &[MachineRef<'m>],
    eval: &mut Eval<'m>,
) -> Result<Vec<ExpandedChain<'m>>, NoTerm<'m>> {
    let initial: Vec<(usize, StageSend<'m>)> = stage0_sends.into_iter().map(|s| (0, s)).collect();
    let mut results = Vec::new();
    let mut work = vec![(
        Vec::<SettleHop<'m>>::new(),
        true,
        Vec::<LineRef<'m>>::new(),
        initial,
    )];

    while let Some((hops, assume_before, unpromised, mut queue)) = work.pop() {
        if results.len() + work.len() >= MAX_SETTLE_BRANCHES {
            return Err(Blocker::Unmeant(
                fair_base::CitedText::new()
                    .text("too many send and receiver branches to settle in one check"),
            )
            .into());
        }
        if queue.is_empty() {
            results.push(ExpandedChain {
                hops,
                assume_before,
                unpromised,
            });
            continue;
        }
        if hops.len() >= MAX_SETTLE_HOPS {
            return Err(Blocker::Unmeant(
                fair_base::CitedText::new()
                    .text("send chain exceeds the maximum depth for settling"),
            )
            .into());
        }
        let (from_stage, send) = queue.remove(0);
        let stage_idx = 1 + hops.len();

        if is_superseded_newest(&send, &queue) {
            let mut next_hops = hops;
            next_hops.push(skipped_hop(
                from_stage,
                &send,
                send.variants[0].0,
                SkipHop::Dropped,
            ));
            work.push((next_hops, false, unpromised, queue));
            continue;
        }

        if send.conditional {
            let mut next_hops = hops.clone();
            next_hops.push(skipped_hop(
                from_stage,
                &send,
                send.variants[0].0,
                SkipHop::Unsent,
            ));
            work.push((next_hops, assume_before, unpromised.clone(), queue.clone()));
        }

        for &(event, line, delivery) in &send.variants {
            let next_assume = assume_before && delivery != Some(DeliveryMode::Newest);
            if delivery.is_none() {
                let mut next_hops = hops.clone();
                let mut next_unpromised = unpromised.clone();
                next_unpromised.extend(line);
                next_hops.push(skipped_hop(from_stage, &send, event, SkipHop::Dropped));
                work.push((next_hops, next_assume, next_unpromised, queue.clone()));
                continue;
            }
            if needs_untaken(send.receiver, event) {
                let mut next_hops = hops.clone();
                next_hops.push(skipped_hop(from_stage, &send, event, SkipHop::Untaken));
                work.push((next_hops, next_assume, unpromised.clone(), queue.clone()));
            }
            for recv_step in receiver_steps(send.receiver, event) {
                let mut next_hops = hops.clone();
                next_hops.push(SettleHop {
                    from_stage,
                    send_at: send.send_at,
                    receiver: send.receiver,
                    event,
                    step: Some(recv_step),
                    skip: None,
                });
                let mut next_queue = queue.clone();
                for cascading in step_sends(DesignStep::Machine(recv_step), receivers, eval)? {
                    next_queue.push((stage_idx, cascading));
                }
                work.push((next_hops, next_assume, unpromised.clone(), next_queue));
            }
        }
    }

    Ok(results)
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

type MatchedStep<'m, 'b> = (Own<'b, StepRef<'m>>, Vec<Event>);

/// The steps on one of the occasion's events, each with the matching events.
///
/// # Errors
/// The occasion matches an event's fields with a pattern: the steps a run
/// takes on it are not read without the fields.
fn steps_on<'m, 'b>(
    m: Branded<'m, 'b>,
    rule: &Contract<'m>,
) -> Result<Vec<MatchedStep<'m, 'b>>, NoTerm<'m>> {
    let mut steps = Vec::new();
    for step in m.steps() {
        let mut matched = Vec::new();
        for event in step.events() {
            match rule.asked(m.machine(), event.id()) {
                Asked::No => {}
                Asked::Plain => matched.push(event.id()),
                Asked::Matching(_) => {
                    let what = fair_base::CitedText::new().text(
                        "the occasion matches an event's fields with a pattern, \
                         which a run is not read by",
                    );
                    return Err(crate::verdict::Blocker::Unmeant(what).into());
                }
            }
        }
        if !matched.is_empty() {
            steps.push((step, matched));
        }
    }
    Ok(steps)
}

/// What a `once` / `last(e) ≠ none` / `since(e) ≠ none` claim asks to have happened.
#[derive(Clone, Copy)]
enum PastClaim<'m> {
    State(TermRef<'m>),
    Event(TermRef<'m>),
}

/// Evaluated [`PastClaim`] for the machine reachability check.
enum Past<'m, 'b> {
    State(PerState<'m, 'b, bool>),
    Event(Declared<'m, kind::Event>),
}

/// If `term` is `last(e) ≠ none` or `since(e) ≠ none` (in either operand order),
/// returns the event argument `e`.
fn history_occurred<'m>(model: &Modelled, term: TermRef<'m>) -> Option<TermRef<'m>> {
    let Form::Op(Operation::Not { of, .. }) = term.form() else {
        return None;
    };
    let (left, right) = of.equated()?;
    let peel = |mut t: TermRef<'m>| loop {
        match t.form() {
            Form::Narrowed(inner) | Form::Op(Operation::Coerce(_, inner)) => t = inner,
            _ => return t,
        }
    };
    let (left, right) = (peel(left), peel(right));
    let is_none = |t: TermRef<'m>| matches!(t.form(), Form::Known(Written::None));
    let call = if is_none(left) {
        right
    } else if is_none(right) {
        left
    } else {
        return None;
    };
    let Form::Call(Callee::Fn(fn_id), _, args) = call.form() else {
        return None;
    };
    if !matches!(model.vocab().given_fn(fn_id), Some(GivenFn::History(_))) {
        return None;
    }
    let [arg] = args.as_ref() else {
        return None;
    };
    Some(*arg)
}
