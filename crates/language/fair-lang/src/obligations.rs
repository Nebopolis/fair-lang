//! Obligation ledger and machine specification export for model checking.
//!
//! [`Design::obligations`] lists every rule declared in the design with its
//! grade (`must`/`should`/`may`), declared discharge mechanism (`check`,
//! `model`/`proof`, `test`, `review`, `assumption`, `open`), and verdict
//! against a [`Checked`] run.
//!
//! [`Design::machines`] exports every state machine's finite transition graph
//! and attached rules as plain data so external targets (such as
//! `fair-target-verify`) can lower `.fair` machines to TLA+ and check them
//! without reaching into internal language crates.

use fair_base::{NodeKey, NodePath, Parts as _, ShortHash};
use fair_lang_base::Diag;
use fair_names::language::Discharge;
use fair_names::symbols::Group as _;
use fair_names::symbols::{FieldId, MachineId, RecordId};
use fair_sema::form::KeptRule;
use fair_sema::model::declared::{Any, Declared, kind};
pub use fair_sema::model::finite::{
    Between, FieldNext, FieldValues, MachineInvariant, ModelLoss, ReadUpdate, StateExpr,
    StateFieldSpec, VarOut, each_value,
};
use fair_sema::model::finite::{FiniteContext, FiniteStep, MOST_VALUES};
pub use fair_sema::model::handles::UntakenPair;
use fair_sema::model::handles::{StepRef, StepTaking};
use fair_sema::term::Opened;
use fair_syntax::NodeRef;
use fair_terms::{
    Arm, Atom, Form, HoleLimit, Operation, Pat, TermRef, Test, Undecided, Viewed, Written,
};
use fair_types::asks::{Ask, PartStep, RefineId};
use fair_types::kind::{TyForm, TyId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::{Checked, Design, RowOutcome};

pub(crate) mod inventory;
use inventory::{RuleDecision, RuleInventory};

/// How an obligation is discharged according to its rule declaration.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ObligationDischarge {
    /// Decided directly by the language checker (`by check`).
    Check,
    /// Accepted as an external assumption (`by assumption` or `observed.fact`).
    Assumption,
    /// No valid discharge stated yet.
    Open,
}

impl fmt::Display for ObligationDischarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ObligationDischarge::Check => "check",
            ObligationDischarge::Assumption => "assumption",
            ObligationDischarge::Open => "open",
        })
    }
}

/// Current status of an obligation against a [`Checked`] run.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ObligationStatus {
    /// Checked, and the design shows it at each goal asked of it.
    Discharged,
    /// One or more checker findings failed on this rule.
    Failed,
    /// The check does not show it: it is undecided, states what a function with no body gives, is
    /// checked up to a size, is a `may`, or is not asked.
    Open,
    /// It says what a call of an effect, an op or a function with no body does. Every goal over
    /// the call takes it as given, and the code alone can show it.
    OfCall,
    /// Declared as an explicit external assumption.
    Assumption,
}

impl fmt::Display for ObligationStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ObligationStatus::Discharged => "discharged",
            ObligationStatus::Failed => "failed",
            ObligationStatus::Open => "open",
            ObligationStatus::OfCall => "of a call",
            ObligationStatus::Assumption => "assumption",
        })
    }
}

/// One row of a design's obligation ledger.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Obligation {
    /// Fully qualified path of the rule.
    pub rule: NodePath,
    /// Strength (`must` or `should`/`may`).
    pub must: bool,
    /// Declared discharge mechanism.
    pub discharge: ObligationDischarge,
    /// Current status against the checked run.
    pub status: ObligationStatus,
    /// Whether this rule carries `observed.fact`.
    pub world_fact: bool,
}

/// Summary audit of a design's formality and external assumptions.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DesignAudit {
    /// Total rules declared by the design.
    pub total_rules: usize,
    /// Rules the check shows from the rest of the design.
    pub proved_rules: usize,
    /// Rules the check neither shows nor finds broken.
    pub open_rules: Vec<NodePath>,
    /// Rules that say what a call does, which the code alone can show.
    pub call_rules: Vec<NodePath>,
    /// Rules discharged `by assumption` or marked `observed.fact`.
    pub assumptions: Vec<NodePath>,
    /// Failed rules.
    pub failed_rules: Vec<NodePath>,
    /// Total state machines declared by the design.
    pub total_machines: usize,
    /// Total transitions across all declared machines.
    pub total_transitions: usize,
}

impl DesignAudit {
    /// How many rules there are, and what became of them, in words.
    #[must_use]
    pub fn rules_said(&self) -> String {
        format!(
            "rules: {} total ({} proved, {} not shown, {} of what calls do, {} assumptions, {} failed)",
            self.total_rules,
            self.proved_rules,
            self.open_rules.len(),
            self.call_rules.len(),
            self.assumptions.len(),
            self.failed_rules.len()
        )
    }
}

/// One directed transition edge of a state machine.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct MachineTransition {
    /// Source state name.
    pub from: String,
    /// Triggering event or op name.
    pub event: String,
    /// Destination state name.
    pub to: String,
    /// Whether the step has a `when` guard condition.
    pub guarded: bool,
    /// Declared calls (ops, effects, or routines) made during this step.
    pub calls: Vec<String>,
    /// Lowered finite-state guard predicate for this step, if any.
    pub guard_expr: Option<StateExpr>,
    /// Whether the implementation must take it wherever `guard_expr` holds: its transition is
    /// `must` and its guard lowers whole. A `may` or `should` one, or one whose guard lowers in
    /// part, is allowed and not required.
    pub binds: bool,
    /// Lowered finite-field postcondition updates from this step's `do` calls.
    pub field_updates: BTreeMap<String, FieldNext>,
    /// The rules of the step's `do` calls that `field_updates` reads whole and holds.
    pub reads: Vec<ReadUpdate>,
    /// The `must` rules of the step's `do` calls whose update the model does not read whole, or
    /// cannot hold after the step.
    pub lost_updates: Vec<NodePath>,
    /// Whether `guard_expr` is the step's whole guard.
    pub guard_whole: bool,
}

/// A case of a machine that lands in no state: one written `→ refuse` or `→ exit`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct MachineCase {
    /// Source state name.
    pub from: String,
    /// Triggering event or op name.
    pub event: String,
    /// Lowered finite-state guard predicate, if any.
    pub guard_expr: Option<StateExpr>,
    /// Whether the case answers its pair wherever `guard_expr` holds, as
    /// [`MachineTransition::binds`] says.
    pub binds: bool,
}

/// A state and an event or op of a machine, with what its design says of the pair where no
/// case takes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MachinePair {
    /// State name.
    pub state: String,
    /// Event or op path.
    pub event: String,
    /// What the design says of it where no case takes it.
    pub untaken: UntakenPair,
}

/// A rule standing on a state machine.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MachineRule {
    /// Rule path.
    pub name: NodePath,
    /// Whether the rule is `must`.
    pub must: bool,
    /// Declared discharge mechanism.
    pub discharge: ObligationDischarge,
}

/// The nodes that hold one machine's state ([`Design::machine_state_nodes`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StateNodes {
    /// The machine's path.
    pub machine: String,
    /// The record its state is a field of.
    pub record: Option<NodeKey>,
    /// The enum whose variants are its states.
    pub states: Option<NodeKey>,
}

/// A finite state machine specification exported from a [`Design`]. One whose machine cannot be
/// read holds its name and, in `losses`, the errors that say why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MachineSpec {
    /// Machine path.
    pub name: NodePath,
    /// Hosting component path, if declared.
    pub component: Option<NodePath>,
    /// Upper-level machine this machine refines, if any.
    pub refines: Option<NodePath>,
    /// Declared field names on the machine's state record, if any.
    pub state_fields: Vec<String>,
    /// The one of `state_fields` that holds the machine's state, where it is a field of a record.
    pub phase_field: Option<String>,
    /// Modeled finite-domain fields on the state record, then the design vars beside it that the
    /// machine's steps alone write.
    pub finite_fields: Vec<StateFieldSpec>,
    /// The inputs its guards and updates read, each named by its fn's path: a value of a finite
    /// type the design leaves to the world, which may differ at each step.
    pub inputs: Vec<StateFieldSpec>,
    /// What the state record states of itself, each part a predicate over the phase and the
    /// finite fields that holds in every state.
    pub within: Vec<StateExpr>,
    /// Whether `within` is all the record states of the finite fields.
    pub within_whole: bool,
    /// All state variant names in declaration order.
    pub states: Vec<String>,
    /// Initial state names.
    pub initial: Vec<String>,
    /// Terminal state names.
    pub terminal: Vec<String>,
    /// Event and op names accepted by the machine.
    pub events: Vec<String>,
    /// Explicit transitions (`from --[event]--> to`).
    pub transitions: Vec<MachineTransition>,
    /// The cases written `→ refuse`.
    pub refusals: Vec<MachineCase>,
    /// The cases written `→ exit`, which end the run.
    pub exits: Vec<MachineCase>,
    /// Each state with each event or op, and what the design says of the pair where no case
    /// takes it.
    pub pairs: Vec<MachinePair>,
    /// Rules attached to this machine.
    pub rules: Vec<MachineRule>,
    /// Lowered finite-state invariants (`rule ... for M`) for model checking.
    pub invariants: Vec<MachineInvariant>,
    /// What the finite model leaves out of the design, each once.
    pub losses: Vec<ModelLoss>,
    /// Those of `losses` that cost no statement of the set: each step that ends the run, and each
    /// pair no case answers at every input.
    pub unstated: Vec<ModelLoss>,
}

/// The tag of a rule's statements.
const RULE: &str = "rule";

/// The id of the statement of `node` whole, one that takes no arm of a match, as `tag` names
/// its kind.
fn whole_id(tag: &str, node: &str) -> String {
    format!("{tag}:{node}")
}

/// The id of the statement of the rule `rule` whole: what a check of its claim at once takes.
pub(crate) fn rule_statement_id(rule: &str) -> String {
    whole_id(RULE, rule)
}

impl MachineTransition {
    /// This transition with each conjunct of its guard that reads an input left out, binding only
    /// where its guard reads none, and each update that reads one free: the reading its id is
    /// numbered by.
    fn read_without_inputs(&self) -> MachineTransition {
        let guard_expr = self.guard_expr.as_ref().and_then(|guard| match guard {
            StateExpr::And(items) => {
                let kept: Vec<StateExpr> = (items.iter())
                    .filter(|item| !item.reads_input())
                    .cloned()
                    .collect();
                match kept.len() {
                    0 => None,
                    1 => kept.into_iter().next(),
                    _ => Some(StateExpr::And(kept)),
                }
            }
            one => (!one.reads_input()).then(|| one.clone()),
        });
        let field_updates = (self.field_updates.iter())
            .map(|(field, next)| {
                let mut read = BTreeSet::new();
                next.referenced_inputs(&mut read);
                let next = if read.is_empty() {
                    next.clone()
                } else {
                    FieldNext::Any
                };
                (field.clone(), next)
            })
            .collect();
        MachineTransition {
            binds: self.binds && !self.guard_expr.as_ref().is_some_and(StateExpr::reads_input),
            guard_expr,
            field_updates,
            ..self.clone()
        }
    }
}

impl MachineSpec {
    /// The id of the statement of each of its transitions, in order: `machine:<machine>.<from>.
    /// <event>.<to>`, and `#<n>` after it for the `n`th transition of the same states and event.
    /// They are numbered in the order of their readings without inputs, so a guard's inputs move
    /// no other transition's number; where inputs split one such reading into several, the first
    /// keeps its number and the others take the next numbers after the rest.
    pub(crate) fn transition_ids(&self) -> Vec<String> {
        let name = &self.name;
        let read: Vec<MachineTransition> = (self.transitions.iter())
            .map(MachineTransition::read_without_inputs)
            .collect();
        let mut seen: BTreeMap<(&str, &str, &str), usize> = BTreeMap::new();
        let mut numbered: BTreeMap<&MachineTransition, usize> = BTreeMap::new();
        for t in read.iter().collect::<BTreeSet<_>>() {
            let count =
                (seen.entry((t.from.as_str(), t.event.as_str(), t.to.as_str()))).or_insert(0);
            *count += 1;
            numbered.insert(t, *count);
        }
        let mut kept = BTreeSet::new();
        (read.iter())
            .map(|t| {
                let count = match numbered.get(t) {
                    Some(&first) if kept.insert(t) => first,
                    _ => {
                        let count =
                            (seen.entry((t.from.as_str(), t.event.as_str(), t.to.as_str())))
                                .or_insert(0);
                        *count += 1;
                        *count
                    }
                };
                let id = format!("machine:{name}.{}.{}.{}", t.from, t.event, t.to);
                if count == 1 {
                    id
                } else {
                    format!("{id}#{count}")
                }
            })
            .collect()
    }
}

fn map_discharge(discharge: Option<Discharge>, world_fact: bool) -> ObligationDischarge {
    if world_fact {
        return ObligationDischarge::Assumption;
    }
    match discharge {
        Some(Discharge::Check) => ObligationDischarge::Check,
        Some(Discharge::Assumption) => ObligationDischarge::Assumption,
        None => ObligationDischarge::Open,
    }
}

/// What a transition is of (its event, its calls and, once its machine is read whole, what holds
/// the machine's state) and the step that first makes it.
type MadeBy<'m> = (Vec<Declared<'m, Any>>, StepRef<'m>);

/// The cases and losses of one machine's steps, gathered step by step.
#[derive(Default)]
struct MachineSteps<'m> {
    events: BTreeSet<String>,
    /// Each transition with what it is of and the step that first makes it.
    transitions: BTreeMap<MachineTransition, MadeBy<'m>>,
    refusals: BTreeSet<MachineCase>,
    exits: BTreeSet<MachineCase>,
    finite: Vec<FiniteStep>,
    losses: BTreeSet<ModelLoss>,
    /// The exits, which cost no statement.
    exit_losses: BTreeSet<ModelLoss>,
}

impl<'m> MachineSteps<'m> {
    fn take(&mut self, step: StepRef<'m>, finite: &FiniteContext<'_>) {
        if !step.is_case() {
            return;
        }
        let step_events: Vec<(String, Declared<'m, Any>)> = (step.events())
            .map(|ev| (ev.path().to_string(), ev.any()))
            .collect();
        let finite_step = finite.step(step);
        let guarded = matches!(step.taking(), StepTaking::Guarded);
        let binds = step.is_must() && finite_step.guard_whole;
        let called: BTreeMap<String, Declared<'m, Any>> = (step.calls())
            .map(|(callee, _, _)| (callee.path().to_string(), callee.declared()))
            .collect();
        let calls: Vec<String> = called.keys().cloned().collect();
        let from_states: Vec<String> = step
            .sets_left()
            .into_iter()
            .flatten()
            .flat_map(|set| set.members())
            .map(|s| s.name().to_string())
            .collect();
        let to_states: Vec<String> = step
            .target_states()
            .ok()
            .flatten()
            .into_iter()
            .flat_map(|set| set.members())
            .map(|s| s.name().to_string())
            .collect();
        self.events
            .extend(step_events.iter().map(|(ev, _)| ev.clone()));
        if step.exits() {
            let step = fair_base::Plainly(&step.said()).to_string();
            self.exit_losses.insert(ModelLoss::Exit { step });
        }
        for from in &from_states {
            for (ev, event) in &step_events {
                let case = MachineCase {
                    from: from.clone(),
                    event: ev.clone(),
                    guard_expr: finite_step.guard.clone(),
                    binds,
                };
                if step.refuses() {
                    self.refusals.insert(case);
                } else if step.exits() {
                    self.exits.insert(case);
                }
                let stay = step.stays().then_some(from);
                for to in to_states.iter().chain(stay) {
                    let of = [*event].into_iter().chain(called.values().copied());
                    let transition = MachineTransition {
                        from: from.clone(),
                        event: ev.clone(),
                        to: to.clone(),
                        guarded,
                        calls: calls.clone(),
                        guard_expr: finite_step.guard.clone(),
                        binds,
                        field_updates: finite_step.updates.clone(),
                        reads: finite_step.reads.clone(),
                        lost_updates: finite_step.lost.clone(),
                        guard_whole: finite_step.guard_whole,
                    };
                    self.transitions
                        .entry(transition)
                        .or_insert_with(|| (of.collect(), step));
                }
            }
        }
        self.losses.extend(finite_step.losses());
        self.finite.push(finite_step);
    }
}

/// Each of `pairs` whose answer where no case takes it is `untaken`, and that no case of
/// `transitions` and `cases` which binds takes for every value of the finite `fields` and of the
/// `inputs` its guards read.
fn untaken<'p>(
    (pairs, untaken): (&'p [MachinePair], UntakenPair),
    transitions: impl Iterator<Item = &'p MachineTransition>,
    cases: impl Iterator<Item = &'p MachineCase>,
    of: (&'p [StateFieldSpec], &'p [StateFieldSpec]),
) -> impl Iterator<Item = &'p MachinePair> {
    let transitions = transitions.map(|t| (&t.from, &t.event, t.binds, t.guard_expr.as_ref()));
    let cases = cases.map(|c| (&c.from, &c.event, c.binds, c.guard_expr.as_ref()));
    let taking: Vec<_> = (transitions.chain(cases))
        .filter(|(_, _, binds, _)| *binds)
        .collect();
    let pairs = pairs.iter().filter(move |pair| pair.untaken == untaken);
    pairs.filter(move |pair| {
        let guards: Vec<Option<&StateExpr>> = (taking.iter())
            .filter(|(from, event, _, _)| **from == pair.state && **event == pair.event)
            .map(|(_, _, _, guard)| *guard)
            .collect();
        !answers_every_value(&pair.state, &guards, of)
    })
}

impl MachineSpec {
    /// The pairs the machine may stay on by `otherwise stay`: those some value of its fields and
    /// inputs leaves to no case.
    pub fn stays(&self) -> impl Iterator<Item = &MachinePair> {
        untaken(
            (&self.pairs, UntakenPair::Stays),
            self.transitions.iter(),
            self.refusals.iter().chain(&self.exits),
            (&self.finite_fields, &self.inputs),
        )
    }

    /// Each error of the design the machine rests on, after its place. Where there is one, this
    /// spec holds only what reads of the machine.
    pub fn errors(&self) -> impl Iterator<Item = String> + '_ {
        self.losses.iter().filter_map(|loss| match loss {
            ModelLoss::Error { at, error } => Some(format!("{at}: {error}")),
            _ => None,
        })
    }
}

/// The spec of `machine`, whose model does not read: its name and the errors `losses`.
fn unmodelled(machine: Declared<'_, kind::Machine>, losses: Vec<ModelLoss>) -> MachineSpec {
    MachineSpec {
        name: machine.path(),
        component: machine.home().map(|c| Declared::path(&c)),
        refines: machine.refines().map(|p| p.path()),
        state_fields: Vec::new(),
        phase_field: None,
        finite_fields: Vec::new(),
        inputs: Vec::new(),
        within: Vec::new(),
        within_whole: true,
        states: Vec::new(),
        initial: Vec::new(),
        terminal: Vec::new(),
        events: Vec::new(),
        transitions: Vec::new(),
        refusals: Vec::new(),
        exits: Vec::new(),
        pairs: Vec::new(),
        rules: Vec::new(),
        invariants: Vec::new(),
        losses,
        unstated: Vec::new(),
    }
}

/// Whether one of `guards` holds in `state` for every value of the finite `fields` and `inputs`
/// they read, a guard of none holding always.
fn answers_every_value(
    state: &str,
    guards: &[Option<&StateExpr>],
    of: (&[StateFieldSpec], &[StateFieldSpec]),
) -> bool {
    if guards.iter().any(Option::is_none) {
        return true;
    }
    if guards.is_empty() {
        return false;
    }
    let Some(values) = read_values(of, guards.iter().flatten().copied(), &BTreeSet::new()) else {
        return false;
    };
    values.iter().all(|(fields, inputs)| {
        guards
            .iter()
            .flatten()
            .any(|guard| guard.eval_in(state, fields, inputs))
    })
}

/// The finite fields and the inputs one step may hold, each by its name.
type Values<'a> = (BTreeMap<&'a str, &'a str>, BTreeMap<&'a str, &'a str>);

/// Each value of the finite `fields` and `inputs` that `guards` read, with the fields in
/// `updated`: the only ones whose values can change what the guards and those updates give.
/// None where they have more than [`MOST_VALUES`] values together.
fn read_values<'a>(
    (fields, inputs): (&'a [StateFieldSpec], &'a [StateFieldSpec]),
    guards: impl Iterator<Item = &'a StateExpr>,
    updated: &BTreeSet<String>,
) -> Option<Vec<Values<'a>>> {
    let (mut read, mut read_inputs) = (updated.clone(), BTreeSet::new());
    for guard in guards {
        guard.referenced_fields(&mut read);
        guard.referenced_inputs(&mut read_inputs);
    }
    let fields = each_value(fields.iter().filter(|field| read.contains(&field.name)))?;
    let worlds = each_value(
        inputs
            .iter()
            .filter(|input| read_inputs.contains(&input.name)),
    )?;
    if fields.len().saturating_mul(worlds.len()) > MOST_VALUES {
        return None;
    }
    Some(
        (fields.iter())
            .flat_map(|known| worlds.iter().map(|world| (known.clone(), world.clone())))
            .collect(),
    )
}

impl Design {
    /// Builds the obligation ledger over every rule declared by this design against `checked`.
    #[must_use]
    pub fn obligations(&self, checked: &Checked) -> Vec<Obligation> {
        let model = self.modelled();
        let fact_mark = model.fact_mark();
        let mut failed_places: BTreeSet<_> = (checked.findings().iter())
            .filter(|found| found.severity().is_error())
            .map(|found| found.key().place.owner())
            .collect();
        let mut shown_places: BTreeMap<_, bool> = BTreeMap::new();
        let mut call_places = BTreeSet::new();
        for row in self.ledger().rows() {
            let owner = row.place.owner();
            if row.outcome() == RowOutcome::Breaks {
                failed_places.insert(owner);
            }
            if row.outcome() == RowOutcome::OfCall {
                call_places.insert(owner);
            }
            *shown_places.entry(owner).or_insert(true) &= row.outcome().is_shown();
        }

        let mut rows = Vec::new();
        for rule in model.declared_by_design::<kind::Rule>() {
            let world_fact = fact_mark.is_some_and(|mark| rule.carries(mark));
            let discharge = map_discharge(rule.discharge(), world_fact);
            let place = rule.at().map(|at| crate::found::place(self, at));
            let failed = place.as_ref().is_some_and(|p| failed_places.contains(p));
            let shown = (place.as_ref()).and_then(|p| shown_places.get(p)) == Some(&true);

            let status = if failed {
                ObligationStatus::Failed
            } else if discharge == ObligationDischarge::Assumption {
                ObligationStatus::Assumption
            } else if discharge == ObligationDischarge::Check && shown && !rule.is_may() {
                ObligationStatus::Discharged
            } else if place.as_ref().is_some_and(|p| call_places.contains(p)) {
                ObligationStatus::OfCall
            } else {
                ObligationStatus::Open
            };

            rows.push(Obligation {
                rule: rule.path(),
                must: rule.is_must(),
                discharge,
                status,
                world_fact,
            });
        }
        rows
    }

    /// Audits formality across the design: external assumptions and state
    /// machine counts.
    #[must_use]
    pub fn audit(&self, checked: &Checked) -> DesignAudit {
        let obligations = self.obligations(checked);
        let machines = self.machines();
        let mut proved_rules = 0usize;
        let (mut assumptions, mut failed_rules) = (vec![], vec![]);
        let (mut open_rules, mut call_rules) = (vec![], vec![]);
        for ob in &obligations {
            match ob.status {
                ObligationStatus::Discharged => proved_rules += 1,
                ObligationStatus::Failed => failed_rules.push(ob.rule.clone()),
                ObligationStatus::Open => open_rules.push(ob.rule.clone()),
                ObligationStatus::OfCall => call_rules.push(ob.rule.clone()),
                ObligationStatus::Assumption => assumptions.push(ob.rule.clone()),
            }
        }

        let total_transitions = machines.iter().map(|m| m.transitions.len()).sum();
        DesignAudit {
            total_rules: obligations.len(),
            proved_rules,
            open_rules,
            call_rules,
            assumptions,
            failed_rules,
            total_machines: machines.len(),
            total_transitions,
        }
    }

    /// Exports every state machine declared by this design as a plain [`MachineSpec`].
    #[must_use]
    pub fn machines(&self) -> Vec<MachineSpec> {
        (self.machines_of().into_iter())
            .map(|(_, spec, _)| spec)
            .collect()
    }

    /// Exports every keyed state machine declared by this design alongside its [`NodeKey`].
    pub(crate) fn keyed_machines(&self) -> Vec<(NodeKey, MachineSpec)> {
        (self.machines_of().into_iter())
            .filter_map(|(key, spec, _)| Some((key?, spec)))
            .collect()
    }

    /// The errors each machine rests on, for each that rests on one.
    fn machine_errors(&self) -> BTreeMap<MachineId, Vec<ModelLoss>> {
        let loss = |error: &Diag| ModelLoss::Error {
            at: crate::found::whereabouts(self, error.at()).to_string(),
            error: fair_base::Plainly(error.what()).to_string(),
        };
        (self.modelled().machine_errors().into_iter())
            .map(|(machine, errors)| (machine, errors.into_iter().map(loss).collect()))
            .collect()
    }

    /// Every state machine declared by this design, with what each of its transitions is of (its
    /// event, its calls, and what holds the machine's state, [`machine_state`]) and its step.
    fn machines_of(&self) -> Vec<(Option<NodeKey>, MachineSpec, Vec<MadeBy<'_>>)> {
        let model = self.modelled();
        let fact_mark = model.fact_mark();
        let mut errors = self.machine_errors();
        let mut specs = Vec::new();

        for machine in model.declared_by_design::<kind::Machine>() {
            let machine_key = machine.at().and_then(|node| self.key_at(node));
            let errors = errors.remove(&machine.id()).unwrap_or_default();
            let Ok(Some(m)) = machine.model().transpose() else {
                specs.push((machine_key, unmodelled(machine, errors), Vec::new()));
                continue;
            };
            let states: Vec<String> = m.states().map(|s| s.name().to_string()).collect();
            let initial: Vec<String> = m
                .initial_states()
                .iter()
                .map(|s| s.name().to_string())
                .collect();
            let terminal: Vec<String> = m
                .states()
                .filter(fair_sema::model::handles::State::is_terminal)
                .map(|s| s.name().to_string())
                .collect();

            let state_fields: Vec<String> = m.state_record().map_or_default(|rec| {
                rec.members()
                    .map(|member| member.name().to_string())
                    .collect()
            });

            let finite_ctx = FiniteContext::of(m);
            let mut steps = MachineSteps {
                events: m.events().map(|ev| ev.path().to_string()).collect(),
                ..MachineSteps::default()
            };
            for step in m.steps() {
                steps.take(step, &finite_ctx);
            }
            let finite_machine = finite_ctx.finish(&steps.finite);
            let pairs: Vec<MachinePair> = (m.untaken_pairs())
                .map(|(pair, untaken)| MachinePair {
                    state: pair.state().name().to_string(),
                    event: pair.event().path().to_string(),
                    untaken,
                })
                .collect();
            let mut unstated = std::mem::take(&mut steps.exit_losses);
            let owed = untaken(
                (&pairs, UntakenPair::Owed),
                steps.transitions.keys(),
                steps.refusals.iter().chain(&steps.exits),
                (&finite_machine.fields, &finite_machine.inputs),
            );
            unstated.extend(owed.map(|pair| ModelLoss::Open {
                state: pair.state.clone(),
                event: pair.event.clone(),
            }));
            let state = machine_state(machine);
            let (transitions, of): (Vec<MachineTransition>, Vec<_>) =
                (std::mem::take(&mut steps.transitions).into_iter())
                    .map(|(transition, (mut of, step))| {
                        of.push(state);
                        (transition, (of, step))
                    })
                    .unzip();
            steps.losses.extend(finite_machine.losses);
            (steps.losses).extend(unstated.iter().cloned().chain(errors));

            let rules: Vec<MachineRule> = (machine.rules())
                .map(|r| {
                    let wf = fact_mark.is_some_and(|mark| r.carries(mark));
                    MachineRule {
                        name: r.path(),
                        must: r.is_must(),
                        discharge: map_discharge(r.discharge(), wf),
                    }
                })
                .collect();

            let spec = MachineSpec {
                name: machine.path(),
                component: machine.home().map(|c| Declared::path(&c)),
                refines: machine.refines().map(|p| p.path()),
                state_fields,
                phase_field: phase_field(machine),
                finite_fields: finite_machine.fields,
                inputs: finite_machine.inputs,
                within: finite_machine.within,
                within_whole: finite_machine.within_whole,
                states,
                initial,
                terminal,
                events: steps.events.into_iter().collect(),
                transitions,
                refusals: steps.refusals.into_iter().collect(),
                exits: steps.exits.into_iter().collect(),
                pairs,
                rules,
                invariants: finite_machine.invariants,
                losses: steps.losses.into_iter().collect(),
                unstated: unstated.into_iter().collect(),
            };
            specs.push((machine_key, spec, of));
        }

        specs
    }

    /// The nodes that hold the state of each machine the design declares: the record its state
    /// is a field of and the enum of its states, each where the design declares one.
    #[must_use]
    pub fn machine_state_nodes(&self) -> Vec<StateNodes> {
        let model = self.modelled();
        (model.declared_by_design::<kind::Machine>())
            .filter_map(|machine| {
                let Ok(Some(m)) = machine.model().transpose() else {
                    return None;
                };
                Some(StateNodes {
                    machine: machine.path().to_string(),
                    record: (m.state_record()).and_then(|record| self.statement_key(record.at())),
                    states: (m.state_enum()).and_then(|states| self.statement_key(states.at())),
                })
            })
            .collect()
    }

    /// The statement set of the nodes in `scope`, every node where `scope` is empty, as
    /// [`Design::emit_rust_oracle`] reads its scope: each branch of each body, each law, each
    /// contract, each record invariant and the two sides of each comparison against a named
    /// constant, beside what `pub opaque` records, `machine` transitions and `std.*` attributes
    /// (budgets among them) oblige, the refinements of each field and op result the code must
    /// carry, and the value of each `const` the code must carry whose value the design fixes.
    #[must_use]
    pub fn derived_obligations(&self, scope: &BTreeSet<NodeKey>) -> Vec<DerivedObligation> {
        (self.obligations_in(scope, Cut::Leaves, None).into_iter())
            .map(|(statement, _)| statement)
            .collect()
    }

    /// The statements with their terms, also accounting for rejected rules in a preview.
    pub(crate) fn statement_terms(
        &self,
        scope: &BTreeSet<NodeKey>,
        inventory: Option<&mut RuleInventory>,
    ) -> Vec<(DerivedObligation, Option<Term<'_>>)> {
        self.obligations_in(scope, Cut::Leaves, inventory)
    }

    /// What a verification suite asks of the nodes in `scope` until it asks each statement: the
    /// obligations of `pub opaque` records, `machine` transitions and `std.*` attributes, and one
    /// statement whole, under its `when`, for each rule and each op the code's callers reach.
    #[must_use]
    pub fn asked_obligations(&self, scope: &BTreeSet<NodeKey>) -> Vec<DerivedObligation> {
        (self.obligations_in(scope, Cut::Whole, None).into_iter())
            .map(|(statement, _)| statement)
            .collect()
    }

    fn obligations_in(
        &self,
        scope: &BTreeSet<NodeKey>,
        cut: Cut,
        inventory: Option<&mut RuleInventory>,
    ) -> Vec<(DerivedObligation, Option<Term<'_>>)> {
        let mut out: Set<'_> = BTreeMap::new();

        // 1. `pub opaque record` obligations -> negative compile-fail & field-privacy checks.
        for part in self.parts() {
            let Some(node) = part.as_node() else {
                continue;
            };
            if !self.node_is_pub(node.key) || !self.node_is_opaque(node.key) {
                continue;
            }
            let Some(path) = node.label.path() else {
                continue;
            };
            let node_str = path.to_string();
            let pub_fields: Vec<String> =
                self.node_opaque_pub_fields(node.key).into_iter().collect();
            let statement = DerivedObligation {
                id: format!("opaque:{node_str}"),
                node: node_str,
                key: Some(node.key),
                kind: ObligationKind::OpaqueType,
                source: "pub opaque record".to_owned(),
                spec: format!("pub_fields=[{}]", pub_fields.join(", ")),
                condition: Vec::new(),
            };
            put(
                &mut out,
                statement,
                self.declared(node.key).map(|it| Term::Of(vec![it])),
            );
        }

        // 2. Reachable `machine` transition obligations -> live execution trace coverage checks.
        for (_, machine, of) in self.machines_of() {
            let m_name = machine.name.to_string();
            let m_key = self
                .resolve(&fair_edit::NodeName::written(&machine.name))
                .ok();
            let ids = machine.transition_ids();
            for ((t, id), (of, _)) in machine.transitions.iter().zip(ids).zip(of) {
                let calls = if t.calls.is_empty() {
                    String::new()
                } else {
                    format!(" do [{}]", t.calls.join(", "))
                };
                let statement = DerivedObligation {
                    id,
                    node: m_name.clone(),
                    key: m_key,
                    kind: ObligationKind::MachineTransition,
                    source: "machine.transition".to_owned(),
                    spec: format!("{} --[{}]--> {}{calls}", t.from, t.event, t.to),
                    condition: Vec::new(),
                };
                let transition = Transition { of };
                put(&mut out, statement, Some(Term::Transition(transition)));
            }
        }

        // 3. `std.*` operational & boundary attributes (`std.cost`, `std.clock`, `std.load`,
        //    `std.store`, `std.process`, `std.lock`, `std.world`, `std.must_use`, `std.reject`,
        //    `std.restrict`).
        self.collect_std_attr_obligations(&mut out);

        // 4. The statements of bodies, contracts, laws and invariants.
        self.collect_callable_statements(cut, &mut out);
        self.collect_rule_statements(scope, cut, &mut out, inventory);
        if cut == Cut::Leaves {
            self.collect_invariant_statements(&mut out);
            self.collect_refinement_statements(&mut out);
            self.collect_const_value_statements(&mut out);
        }

        out.into_iter()
            .filter(|(ob, _)| in_scope(scope, ob.key))
            .collect()
    }

    /// Deterministically derives negative verification cases directly from `.fair` declarations:
    /// - `pub opaque record` -> `compile_fail` reject
    /// - `via must_use` -> `compile_fail` reject
    /// - `via reject { kind = ... }` -> reject of the declared `reject_kind`
    /// - non-`pub` `record` / `enum` declarations inside folders that also export `pub` items ->
    ///   private export rejection
    #[must_use]
    pub fn derived_negatives(&self) -> Vec<DerivedNegative> {
        let mut out: BTreeSet<DerivedNegative> = BTreeSet::new();

        // 1. `pub opaque record`
        for part in self.parts() {
            let Some(node) = part.as_node() else {
                continue;
            };
            if !self.node_is_pub(node.key) || !self.node_is_opaque(node.key) {
                continue;
            }
            let Some(path) = node.label.path() else {
                continue;
            };
            let node_str = path.to_string();
            let pub_fields: Vec<String> =
                self.node_opaque_pub_fields(node.key).into_iter().collect();
            out.insert(DerivedNegative {
                id: format!("opaque:{node_str}"),
                node: node_str,
                key: Some(node.key),
                kind: "compile_fail".to_owned(),
                snippet: format!("pub opaque record; pub_fields=[{}]", pub_fields.join(", ")),
            });
        }

        // 2. `via must_use` and `via reject`
        let delivered = self.interpreted();
        let model = delivered.model();
        let mut eval = fair_interp::eval::Eval::over(delivered);
        for attr in model.written() {
            if attr.at().file.is_std() {
                continue;
            }
            let raw_attr_path = attr.record().path().to_string();
            let norm = raw_attr_path.strip_prefix("std.").unwrap_or(&raw_attr_path);
            let norm = norm.strip_prefix("core.").unwrap_or(norm);
            if norm != "must_use" && norm != "reject" {
                continue;
            }
            let Some((node_str, key)) = self.attr_target_node(attr) else {
                continue;
            };
            if norm == "must_use" {
                out.insert(DerivedNegative {
                    id: format!("must_use:{node_str}"),
                    node: node_str.clone(),
                    key,
                    kind: "compile_fail".to_owned(),
                    snippet: format!("via must_use on `{node_str}`"),
                });
            } else {
                let kind_str = eval
                    .written(attr)
                    .ok()
                    .and_then(|val| {
                        let rec = attr.record();
                        let field = rec.fields().find(|f| f.name().as_str() == "kind")?;
                        let v = val.raw().field(field.id())?;
                        let sym = v.named()?;
                        Some(
                            model
                                .signed()
                                .names()
                                .symbols()
                                .get(sym)
                                .name()
                                .as_str()
                                .to_owned(),
                        )
                    })
                    .unwrap_or_else(|| "compile_fail".to_owned());
                out.insert(DerivedNegative {
                    id: format!("reject:{node_str}"),
                    node: node_str.clone(),
                    key,
                    kind: kind_str.clone(),
                    snippet: format!("via reject({kind_str}) on `{node_str}`"),
                });
            }
        }

        out.into_iter().collect()
    }

    /// Deterministically derives caller-restriction specifications from `.fair` `via restrict`
    /// attributes so `deliver.verify` can generate `boundaries.tsv` with zero hand-written TSV.
    #[must_use]
    pub fn derived_restrictions(&self) -> Vec<DerivedRestriction> {
        let delivered = self.interpreted();
        let model = delivered.model();
        let mut eval = fair_interp::eval::Eval::over(delivered);
        let mut out: BTreeSet<DerivedRestriction> = BTreeSet::new();

        for attr in model.written() {
            if attr.at().file.is_std() {
                continue;
            }
            let raw_attr_path = attr.record().path().to_string();
            let norm = raw_attr_path.strip_prefix("std.").unwrap_or(&raw_attr_path);
            let norm = norm.strip_prefix("core.").unwrap_or(norm);
            if norm != "restrict" {
                continue;
            }
            let Some((node_str, key)) = self.attr_target_node(attr) else {
                continue;
            };
            let mut callers = BTreeSet::new();
            if let Ok(val) = eval.written(attr)
                && let Some(field) = attr
                    .record()
                    .fields()
                    .find(|f| f.name().as_str() == "callers")
                && let Some(field_val) = val.raw().field(field.id())
                && let Some(members) = field_val.members()
            {
                for member in members {
                    if let Some(Some(text)) = member.optional_text() {
                        callers.insert(text.to_owned());
                    }
                }
            }
            let is_scope = key.is_none_or(|k| {
                self.node(k)
                    .is_some_and(|n| matches!(n.kind, fair_syntax::PartKind::Section))
            });
            let clause = self
                .keyed()
                .attribute(attr.at())
                .unwrap_or_else(|| "via restrict".to_owned());
            out.insert(DerivedRestriction {
                node: node_str,
                key,
                is_scope,
                callers,
                spec: clause,
            });
        }

        out.into_iter().collect()
    }

    /// Lists all non-`pub` `record` and `enum` type names declared inside `folder` (excluding
    /// state-machine internal phase/event/state scaffolding).
    #[must_use]
    pub fn private_types_in_part(&self, part: &crate::Part) -> Option<(NodeKey, String)> {
        let node = part.as_node()?;
        if self.node_is_pub(node.key) {
            return None;
        }
        if !matches!(
            node.kind,
            fair_syntax::PartKind::Record | fair_syntax::PartKind::Enum
        ) {
            return None;
        }
        let path = node.label.path()?;
        let name = path.steps().last()?.as_str();
        // Skip lowercase snake_case internal machine phase/event/state helper declarations.
        if !name.chars().next().is_some_and(char::is_uppercase) {
            return None;
        }
        Some((node.key, name.to_owned()))
    }

    fn attr_target_node(
        &self,
        attr: fair_sema::model::lines::AttrRef<'_>,
    ) -> Option<(String, Option<NodeKey>)> {
        let on_ref = attr.on();
        let direct_key = self.uses().keyed(on_ref);
        let node_str = if let Some(key) = direct_key
            && let Some(path) = self.node(key).and_then(|n| n.label.path())
        {
            path.to_string()
        } else {
            let said = fair_base::Plainly(&attr.on_said()).to_string();
            if said.is_empty() {
                direct_key?.to_string()
            } else {
                said
            }
        };
        let key = direct_key.or_else(|| {
            let mut prefix = node_str.as_str();
            while let Some((head, _)) = prefix.rsplit_once('.') {
                if let Ok(name) = head.parse::<fair_edit::NodeName>()
                    && let Ok(k) = self.resolve(&name)
                {
                    return Some(k);
                }
                prefix = head;
            }
            None
        });
        Some((node_str, key))
    }

    fn collect_std_attr_obligations<'s>(&'s self, out: &mut Set<'s>) {
        let model = self.modelled();
        let mut seen_attr_counts: BTreeMap<(String, String), usize> = BTreeMap::new();
        for attr in model.written() {
            if attr.at().file.is_std() {
                continue;
            }
            let raw_attr_path = attr.record().path().to_string();
            let Some((kind, attr_path)) = classify_std_attr(&raw_attr_path) else {
                continue;
            };
            let on_ref = attr.on();
            let direct_key = self.uses().keyed(on_ref);
            if attr_path == "std.cost.uses"
                && direct_key
                    .is_some_and(|k| !self.node_is_pub(k) || self.node_cost_budget(k).is_some())
            {
                continue;
            }
            let node_str = if let Some(key) = direct_key
                && let Some(path) = self.node(key).and_then(|n| n.label.path())
            {
                path.to_string()
            } else {
                let said = fair_base::Plainly(&attr.on_said()).to_string();
                if !said.is_empty() {
                    said
                } else if let Some(key) = direct_key {
                    key.to_string()
                } else {
                    continue;
                }
            };
            let key = direct_key.or_else(|| {
                let mut prefix = node_str.as_str();
                if let Some((_, rest)) = prefix.split_once('`') {
                    prefix = rest.split_once('`').map_or(rest, |(inner, _)| inner);
                }
                while let Some((head, _)) = prefix.rsplit_once('.') {
                    if let Ok(name) = head.parse::<fair_edit::NodeName>()
                        && let Ok(k) = self.resolve(&name)
                    {
                        return Some(k);
                    }
                    prefix = head;
                }
                None
            });
            let clause = self
                .keyed()
                .attribute(attr.at())
                .unwrap_or_else(|| format!("via {attr_path}"));
            let spec = if attr_path == "std.cost.table" {
                format!(
                    "{clause}; indexed container contract: build N=250 vs N=2000 distinct keyed entries and run N keyed lookups/queries on {node_str}; assert sub-quadratic scaling (ratio < 20x, median of 3 runs after warmup, no fixed millisecond floor exemption)"
                )
            } else if attr_path == "std.cost.budget" {
                format!(
                    "{clause}; sub-quadratic operation contract: benchmark {node_str} at N=250 vs N=2000 realistic inputs (covering matching, modified, and conflicting entries/nodes/files); assert sub-quadratic scaling (ratio < 20x, median of 3 runs after warmup, no fixed millisecond floor exemption)"
                )
            } else {
                clause
            };
            let count = seen_attr_counts
                .entry((attr_path.clone(), node_str.clone()))
                .or_insert(0);
            *count += 1;
            let id = if *count == 1 {
                format!("{attr_path}:{node_str}")
            } else {
                format!("{attr_path}:{node_str}#{count}")
            };
            let on = key.and_then(|key| self.declared(key));
            let statement = DerivedObligation {
                id,
                node: node_str,
                key,
                kind,
                source: attr_path,
                spec,
                condition: Vec::new(),
            };
            put(out, statement, on.map(|on| Term::Of(vec![on])));
        }
    }

    /// For each `const` the code must carry whose value the design fixes, that the code's
    /// constant has that value.
    fn collect_const_value_statements<'s>(&'s self, out: &mut Set<'s>) {
        for decl in self.modelled().declared_by_design::<kind::Const>() {
            let Some(key) = self.statement_key(decl.at()) else {
                continue;
            };
            if !self.must_be_carried_in_code(key) {
                continue;
            }
            let Some(value) = self.fixed_value(key) else {
                continue;
            };
            let node = decl.path().to_string();
            let statement = DerivedObligation {
                id: format!("value:{node}"),
                node,
                key: Some(key),
                kind: ObligationKind::ConstValue,
                source: "pub const".to_owned(),
                spec: format!("= {value}"),
                condition: Vec::new(),
            };
            put(out, statement, Some(Term::Of(vec![decl.any()])));
        }
    }

    /// The key of the node `at` declares, as the oracle keys its scope.
    fn statement_key(&self, at: Option<NodeRef>) -> Option<NodeKey> {
        let at = at?;
        self.uses().keyed(at).or_else(|| self.keyed().key_of(at))
    }

    /// Each fn, inherent op and answer: a branch statement for each leaf arm of its body, or a
    /// contract statement for each leaf arm of its `where`, and none for an op with no body.
    fn collect_callable_statements<'s>(&'s self, cut: Cut, out: &mut Set<'s>) {
        for callable in self.modelled().declared_by_design::<kind::CallableDecl>() {
            let Some(body) = callable.sound() else {
                continue;
            };
            let Some((statement, stated)) = self.callable_statement(callable, body.root()) else {
                continue;
            };
            if cut == Cut::Whole && !self.asked_of_code(statement.key) {
                continue;
            }
            let op = callable.any();
            for (ob, region) in self.split(&statement, stated, cut, None) {
                put(out, ob, Some(Term::Op { op, region }));
            }
            if cut == Cut::Leaves {
                let sides = self.constant_sides(&statement.node, statement.key, &[stated]);
                let region = || Region::whole(stated);
                let within = || Term::Op {
                    op,
                    region: region(),
                };
                put_sides(out, (statement.kind, within), sides);
            }
        }
    }

    /// What the body `root` of `callable` states, and the term it states: its `where` where it
    /// has one, the body otherwise. None for a computed fn, one outside code, and an op with no
    /// body.
    fn callable_statement<'b>(
        &self,
        callable: Declared<'_, kind::CallableDecl>,
        root: TermRef<'b>,
    ) -> Option<(Stated, TermRef<'b>)> {
        if callable
            .as_kind::<kind::Fn>()
            .is_some_and(|f| f.is_computed())
            || decl_is_outside_code(self.modelled(), callable.any())
        {
            return None;
        }
        let key = self.statement_key(callable.at())?;
        let node = callable.path().to_string();
        let (stated, tag, kind) = match peel(root).form() {
            Form::Undecided(
                Undecided::Among {
                    holds: Some(cond), ..
                }
                | Undecided::Hole {
                    bound: Some(HoleLimit::Where(cond)),
                    ..
                },
            ) => (cond.holds, "where", ObligationKind::Contract),
            Form::Undecided(
                Undecided::Among { holds: None, .. }
                | Undecided::Hole {
                    bound: None | Some(HoleLimit::In(_)),
                    ..
                },
            ) => return None,
            _ => (root, "branch", ObligationKind::Branch),
        };
        let whole = self
            .said(stated)
            .or_else(|| self.whole(key).map(collapse_ws))
            .unwrap_or_else(|| format!("op {node}"));
        let statement = Stated {
            tag,
            node,
            key,
            kind,
            given: Vec::new(),
            whole,
        };
        Some((statement, stated))
    }

    /// Keep each source rule in the preview, even if its claim cannot be opened or checked.
    fn collect_rule_statements<'s>(
        &'s self,
        scope: &BTreeSet<NodeKey>,
        cut: Cut,
        out: &mut Set<'s>,
        mut inventory: Option<&mut RuleInventory>,
    ) {
        for rule in self.modelled().declared_by_design::<kind::Rule>() {
            let Some(key) = self.statement_key(rule.at()) else {
                continue;
            };
            if !in_scope(scope, Some(key)) {
                continue;
            }
            let parts = rule.sound();
            let decision = parts
                .as_ref()
                .map_or(RuleDecision::Unresolved, |_| self.rule_decision(rule));
            let mut source = inventory.as_deref_mut().map(|rules| {
                rules.record(key, rule_statement_id(&rule.path().to_string()), decision)
            });
            let Some(parts) = parts else {
                continue;
            };
            if decision != RuleDecision::Included {
                if let Some(source) = source {
                    source.retain_clauses(self, rule, &parts, out);
                }
                continue;
            }
            let statement = self.rule_statement(rule, &parts, key);
            for (ob, region) in self.split(&statement, parts.then(), cut, source.as_deref_mut()) {
                let premise = parts.when();
                put(
                    out,
                    ob,
                    Some(Term::Rule {
                        rule,
                        premise,
                        region,
                    }),
                );
            }
            if cut == Cut::Leaves {
                let sides = self.constant_sides(&statement.node, statement.key, &rule_read(&parts));
                if let Some(source) = source {
                    source.sides.extend(
                        sides
                            .iter()
                            .flat_map(|(_, pair)| pair.iter().map(|ob| ob.id.clone())),
                    );
                }
                let within = || Term::Rule {
                    rule,
                    premise: parts.when(),
                    region: Region::whole(parts.then()),
                };
                put_sides(out, (statement.kind, within), sides);
            }
        }
        if let Some(inventory) = inventory {
            inventory.finish();
        }
    }

    /// What a rule states under its premise, before splitting it into regions.
    fn rule_statement(
        &self,
        rule: Declared<'_, kind::Rule>,
        parts: &Opened<'_, KeptRule>,
        key: NodeKey,
    ) -> Stated {
        let node = rule.path().to_string();
        let nested = rule.above().is_some_and(|above| {
            above.as_kind::<kind::RoutineDecl>().is_some() || above.as_kind::<kind::Op>().is_some()
        });
        let whole = self
            .whole(key)
            .map(collapse_ws)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("rule {node}"));
        Stated {
            tag: RULE,
            node,
            key,
            kind: if nested {
                ObligationKind::Contract
            } else {
                ObligationKind::Law
            },
            given: parts
                .when()
                .and_then(|when| self.said(when))
                .into_iter()
                .collect(),
            whole,
        }
    }

    /// Each record the design declares with a `where`, with the refinement it states.
    pub(crate) fn record_invariants(&self) -> Vec<(Declared<'_, kind::Record>, RefineId)> {
        let model = self.modelled();
        let signed = model.signed();
        let shapes = signed.shapes();
        let types = signed.types();
        let invariants: BTreeMap<_, _> = (signed.refined_types().into_iter())
            .filter_map(|(refine, ty)| {
                let owner = shapes.refine_owner(refine);
                let TyForm::Record(record) = types.kind(ty) else {
                    return None;
                };
                (record.of.symbol() == owner).then_some((owner, refine))
            })
            .collect();
        (model.declared_by_design::<kind::Record>())
            .filter_map(|record| Some((record, *invariants.get(&record.sym())?)))
            .collect()
    }

    /// Each record's `where`: one invariant statement.
    fn collect_invariant_statements<'s>(&'s self, out: &mut Set<'s>) {
        let model = self.modelled();
        let shapes = model.signed().shapes();
        for (record, refine) in self.record_invariants() {
            if decl_is_outside_code(model, record.any()) {
                continue;
            }
            let Some(key) = self.statement_key(record.at()) else {
                continue;
            };
            let node = record.path().to_string();
            let (pred, _, _) = shapes.refine_site(refine);
            let spec = self
                .keyed()
                .expression(pred)
                .unwrap_or_else(|| format!("record {node} where"));
            let statement = DerivedObligation {
                id: invariant_id(&node),
                node: node.clone(),
                key: Some(key),
                kind: ObligationKind::Invariant,
                source: "record where".to_owned(),
                spec,
                condition: Vec::new(),
            };
            let cond = model.bodies().open(refine).ok().flatten();
            let of = record.any();
            let holds = cond.map(|cond| vec![(Vec::new(), cond.root())]);
            let term = holds.map(|holds| Term::Predicate { of, holds });
            put(out, statement, term);
            if let Some(cond) = cond {
                let sides = self.constant_sides(&node, key, &[cond.root()]);
                let within = || Term::Predicate {
                    of,
                    holds: vec![(Vec::new(), cond.root())],
                };
                put_sides(out, (ObligationKind::Invariant, within), sides);
            }
        }
    }

    /// What owes the refinement `ask` states of a part of a value ([`fair_types::SignedFiles::asks`]):
    /// the one answer to which statement states it of what the crate hands back.
    pub(crate) fn owes(&self, ask: &Ask) -> Owes {
        let signed = self.modelled().signed();
        let shapes = signed.shapes();
        let stated = shapes.refine_owner(ask.refine);
        if let Some(record) = RecordId::of(stated)
            && shapes.invariant(record) == Some(ask.refine)
        {
            return Owes::Invariant(record);
        }
        if let Some(field) = FieldId::of(stated) {
            return Owes::Field(field);
        }
        // An alias's refinement is the last field's on the path whose own type names it.
        let sigs = signed.sigs();
        (ask.path.iter().enumerate().rev())
            .find_map(|(at, step)| {
                let PartStep::Field(field) = *step else {
                    return None;
                };
                let rest = Ask {
                    refine: ask.refine,
                    path: ask.path[at + 1..].to_vec(),
                };
                let &ty = sigs.of(field).ok()?;
                signed
                    .asks(ty)
                    .contains(&rest)
                    .then_some(Owes::Field(field))
            })
            .unwrap_or(Owes::Value)
    }

    /// Each field of a record or enum the code carries, the result of each fn, inherent op and
    /// provided answer it carries, and each const it carries whose value the design leaves open,
    /// whose type asks a refinement it owes ([`Self::owes`]): one refinement statement, which
    /// every value of it the crate hands back must meet.
    fn collect_refinement_statements<'s>(&'s self, out: &mut Set<'s>) {
        let model = self.modelled();
        let sigs = model.signed().sigs();
        for field in model.declared_by_design::<kind::Field>() {
            let holder = field
                .above()
                .and_then(|above| match above.as_kind::<kind::Variant>() {
                    Some(variant) => variant.above(),
                    None => Some(above),
                });
            if let Some(holder) = holder
                && let Ok(&ty) = sigs.of(field.id())
            {
                let owed = Owes::Field(field.id());
                let stated =
                    self.refinement_statement(holder, field.any(), ty, owed, "field where");
                put_stated(out, stated);
            }
        }
        for callable in model.declared_by_design::<kind::CallableDecl>() {
            let (result, source) = if let Some(f) = callable.as_kind::<kind::Fn>() {
                let result = (!f.is_computed()).then(|| sigs.of(f.id()).ok()?.result);
                (result.flatten(), "result where")
            } else if let Some(m) = callable.as_kind::<kind::Method>() {
                (
                    sigs.of(m.id()).ok().and_then(|sig| sig.result),
                    "result where",
                )
            } else if let Some(answer) = callable.as_kind::<kind::Answer>() {
                let op = sigs.of(answer.id()).ok().map(|sig| sig.op);
                let result = op.and_then(|op| Some(sigs.of(op).ok()?.result.as_ref()?.ty));
                (result, "answered op's result where")
            } else {
                (None, "")
            };
            if let Some(ty) = result {
                let of = callable.any();
                put_stated(
                    out,
                    self.refinement_statement(of, of, ty, Owes::Value, source),
                );
            }
        }
        for konst in model.declared_by_design::<kind::Const>() {
            let open = (konst.sound()).is_some_and(|body| crate::reach::left_open(body.root()));
            if open && let Ok(&ty) = sigs.of(konst.id()) {
                let of = konst.any();
                put_stated(
                    out,
                    self.refinement_statement(of, of, ty, Owes::Value, "const where"),
                );
            }
        }
    }

    /// The refinement statement `refinement:<path>` of what `holder` declares at `at`, its own
    /// field or its own value, of the type `ty`: of the refinements `ty` asks that `owed` owes, or
    /// that no field below owes, with each refinement's term at its part of the value where it
    /// opens. It is a statement of `holder`'s node. None where the code need not carry `holder` or
    /// `ty` asks none.
    fn refinement_statement<'s>(
        &'s self,
        holder: Declared<'s, Any>,
        at: Declared<'s, Any>,
        ty: TyId,
        owed: Owes,
        source: &str,
    ) -> Option<(DerivedObligation, Option<Term<'s>>)> {
        if !self.declaration_carried_in_code(holder) {
            return None;
        }
        let model = self.modelled();
        let signed = model.signed();
        let asks: Vec<Ask> = (signed.asks(ty).into_iter())
            .filter(|ask| [Owes::Value, owed].contains(&self.owes(ask)))
            .collect();
        if asks.is_empty() {
            return None;
        }
        let stated: Vec<String> = (asks.iter())
            .map(|ask| {
                let (pred, _, _) = signed.shapes().refine_site(ask.refine);
                let cond = self.keyed().expression(pred).unwrap_or_default();
                match part_said(signed, &ask.path) {
                    Some(part) => format!("{part}: {cond}"),
                    None => cond,
                }
            })
            .collect();
        let holds: Option<Vec<(Vec<PartStep>, TermRef<'s>)>> = (asks.iter())
            .map(|ask| {
                let root = model.bodies().open(ask.refine).ok().flatten()?.root();
                Some((ask.path.clone(), root))
            })
            .collect();
        let statement = DerivedObligation {
            id: refinement_id(&at.path().to_string()),
            node: holder.path().to_string(),
            key: Some(self.statement_key(holder.at())?),
            kind: ObligationKind::Refinement,
            source: source.to_owned(),
            spec: stated.join(" ∧ "),
            condition: Vec::new(),
        };
        Some((
            statement,
            holds.map(|holds| Term::Predicate { of: holder, holds }),
        ))
    }

    /// One statement for each region of `stated` and each leaf arm of each match in it, where `cut`
    /// splits it, and one for `stated` whole otherwise, each with its region.
    fn split<'b>(
        &self,
        statement: &Stated,
        stated: TermRef<'b>,
        cut: Cut,
        mut source: Option<&mut inventory::RuleSource>,
    ) -> Vec<(DerivedObligation, Region<'b>)> {
        let mut leaves = Vec::new();
        match cut {
            Cut::Leaves => self.leaves(stated, &mut Vec::new(), &mut Vec::new(), &mut leaves),
            Cut::Whole => leaves.push(Leaf {
                steps: Vec::new(),
                guards: Vec::new(),
                value: stated,
            }),
        }
        let parent = whole_id(statement.tag, &statement.node);
        let mut split = Vec::with_capacity(leaves.len());
        for leaf in leaves {
            let (id, spec) = if leaf.steps.is_empty() {
                (parent.clone(), statement.whole.clone())
            } else {
                (
                    inventory::leaf_id(&parent, &leaf.steps, source.as_deref_mut()),
                    self.said(leaf.value)
                        .unwrap_or_else(|| statement.whole.clone()),
                )
            };
            let mut condition = statement.given.clone();
            condition.extend(leaf.guards);
            let statement = DerivedObligation {
                id,
                node: statement.node.clone(),
                key: Some(statement.key),
                kind: statement.kind,
                source: statement.tag.to_owned(),
                spec,
                condition,
            };
            let region = Region {
                stated,
                steps: leaf.steps,
            };
            split.push((statement, region));
        }
        split
    }

    /// The stateful walk of [`Design::split`] over a region, the stated term or an arm's value:
    /// the region is a statement unless it is a match itself, and each arm of each match in it
    /// pushes the guards that lead to it, as the design writes them, and its step: the match's
    /// place among the region's matches, and the arm's index.
    fn leaves<'b>(
        &self,
        term: TermRef<'b>,
        steps: &mut Vec<Step<'b>>,
        guards: &mut Vec<String>,
        out: &mut Vec<Leaf<'b>>,
    ) {
        let matches = matches_in(term);
        if matches.first().is_none_or(|first| *first != peel(term)) {
            out.push(Leaf {
                steps: steps.clone(),
                guards: guards.clone(),
                value: term,
            });
        }
        for (place, matched) in matches.into_iter().enumerate() {
            let Form::Match(subjects, arms) = matched.form() else {
                continue;
            };
            let at = Step {
                place,
                matched,
                arm: 0,
            };
            self.arm_leaves(at, &subjects, &arms, steps, guards, out);
        }
    }

    /// Each arm of the match `at` in its region, under the guards that lead to it.
    fn arm_leaves<'b>(
        &self,
        at: Step<'b>,
        subjects: &[TermRef<'b>],
        arms: &[Arm<Viewed<'b>>],
        steps: &mut Vec<Step<'b>>,
        guards: &mut Vec<String>,
        out: &mut Vec<Leaf<'b>>,
    ) {
        for (idx, arm) in arms.iter().enumerate() {
            let depth = guards.len();
            for prior in &arms[..idx] {
                if prior.disjoint(arm) {
                    continue;
                }
                let pieces = self.arm_pieces(subjects, prior);
                match pieces.as_slice() {
                    [] => {}
                    [(text, holds)] => guards.push(written(text, !holds)),
                    _ => {
                        let all: Vec<String> = pieces
                            .iter()
                            .map(|(text, holds)| written(text, *holds))
                            .collect();
                        guards.push(written(&all.join(" ∧ "), false));
                    }
                }
            }
            guards.extend(
                self.arm_pieces(subjects, arm)
                    .iter()
                    .map(|(text, holds)| written(text, *holds)),
            );
            steps.push(Step { arm: idx, ..at });
            self.leaves(arm.value, steps, guards, out);
            steps.pop();
            guards.truncate(depth);
        }
    }

    /// What taking `arm` asks, each as the design writes it and whether it must hold: a test of a
    /// subject by a pattern that can fail (a `true`/`false` pattern asks the subject itself), and
    /// the arm's `when`.
    fn arm_pieces(&self, subjects: &[TermRef<'_>], arm: &Arm<Viewed<'_>>) -> Vec<(String, bool)> {
        let mut pieces = Vec::new();
        for (subject, pat) in subjects.iter().zip(arm.pats.iter()) {
            if !pat.refutable().unwrap_or(true) {
                continue;
            }
            let Some(subject) = self.said(*subject) else {
                continue;
            };
            if let Pat::Test(Test::Written(Written::Truth(truth)), _) = pat.form() {
                pieces.push((subject, truth));
            } else if let Some(pattern) = self.keyed().pattern(pat.at()) {
                pieces.push((format!("{subject} is {pattern}"), true));
            }
        }
        if let Some(when) = arm.when.and_then(|when| self.said(when)) {
            pieces.push((when, true));
        }
        pieces
    }

    /// The two sides of each comparison against a named constant in `read`, the terms of the
    /// node `node` states, each comparison with its side holding and failing.
    fn constant_sides<'b>(
        &self,
        node: &str,
        key: NodeKey,
        read: &[TermRef<'b>],
    ) -> Vec<(TermRef<'b>, [DerivedObligation; 2])> {
        let model = self.modelled();
        let mut sides = Vec::new();
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut open: Vec<TermRef<'b>> = read.iter().rev().copied().collect();
        while let Some(term) = open.pop() {
            let form = term.form();
            if let Some([a, b]) = term.comparison_sides()
                && let Some(constant) = [a, b].into_iter().find_map(|side| {
                    let Form::Atom(Atom::Const(id)) = peel(side).form() else {
                        return None;
                    };
                    let constant = model.handle::<kind::Const>(id);
                    constant
                        .at()
                        .is_some_and(|at| !at.file.is_std())
                        .then_some(constant)
                })
                && let Some(comparison) = self.said(term)
            {
                let name = constant.path().to_string();
                let count = counts.entry(name.clone()).or_insert(0);
                *count += 1;
                let nth = if *count == 1 {
                    String::new()
                } else {
                    format!("#{count}")
                };
                let side = |side: &str, holds: bool| DerivedObligation {
                    id: format!("side:{node}:{name}{nth}:{side}"),
                    node: node.to_owned(),
                    key: Some(key),
                    kind: ObligationKind::ConstantSide,
                    source: "named constant".to_owned(),
                    spec: comparison.clone(),
                    condition: vec![written(&comparison, holds)],
                };
                sides.push((term, [side("holds", true), side("fails", false)]));
            }
            let mut parts: Vec<TermRef<'b>> = form.all_parts();
            parts.reverse();
            open.extend(parts);
        }
        sides
    }

    /// The term `term` as the design writes it, on one line: its expression, the name of the
    /// local it reads, or the field it reads of a term said so.
    fn said(&self, term: TermRef<'_>) -> Option<String> {
        let term = peel(term);
        let text = self
            .keyed()
            .expression(term.at())
            .or_else(|| match term.form() {
                Form::Local(local) => Some(local.name().as_str().to_owned()),
                Form::Op(Operation::Field(field, of)) => {
                    let symbols = self.modelled().signed().names().symbols();
                    let name = symbols.get(field.symbol()).name().as_str().to_owned();
                    Some(format!("{}.{name}", self.said(of)?))
                }
                Form::Atom(atom) => {
                    let model = self.modelled();
                    let path = match atom {
                        Atom::Const(id) => model.handle::<kind::Const>(id).path(),
                        Atom::Value(id) => model.handle::<kind::Value>(id).path(),
                    };
                    Some(path.steps().last()?.as_str().to_owned())
                }
                _ => None,
            })?;
        Some(collapse_ws(&text))
    }
}

/// An empty scope on the legacy APIs means the whole design.
fn in_scope(scope: &BTreeSet<NodeKey>, key: Option<NodeKey>) -> bool {
    scope.is_empty() || key.is_some_and(|key| scope.contains(&key))
}

/// Whether a stated term gives a statement for each leaf arm, or one for it whole.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    Leaves,
    Whole,
}

/// What every statement split from one stated term shares.
struct Stated {
    tag: &'static str,
    node: String,
    key: NodeKey,
    kind: ObligationKind,
    given: Vec<String>,
    whole: String,
}

/// One region of a stated term, with the step at each match on its path and the guards that lead
/// to it.
struct Leaf<'b> {
    steps: Vec<Step<'b>>,
    guards: Vec<String>,
    value: TermRef<'b>,
}

/// The arm a region's path takes of one match.
#[derive(Clone, Copy)]
pub(crate) struct Step<'b> {
    /// The match's place among its region's matches.
    place: usize,
    /// The match.
    pub(crate) matched: TermRef<'b>,
    /// The index of the arm it takes, where no arm before it that a value of both takes does.
    pub(crate) arm: usize,
}

/// A region of the stated term `stated`: its value under each arm its path takes, in the term
/// around it.
pub(crate) struct Region<'b> {
    pub(crate) stated: TermRef<'b>,
    pub(crate) steps: Vec<Step<'b>>,
}

/// What a statement of the set states, as the model's terms.
pub(crate) enum Term<'b> {
    /// A region of what the body or `where` of the op `op` states of its answer.
    Op {
        op: Declared<'b, Any>,
        region: Region<'b>,
    },
    /// A region of the claim of `rule`, under its premise.
    Rule {
        rule: Declared<'b, kind::Rule>,
        premise: Option<TermRef<'b>>,
        region: Region<'b>,
    },
    /// The retained clauses of a rejected rule and their premises, for classification alone.
    MixedRule {
        rule: Declared<'b, kind::Rule>,
        terms: Vec<TermRef<'b>>,
        inputs: Vec<TyId>,
    },
    /// A comparison against a named constant in what `within` states, on the side `holds` says.
    Side {
        comparison: TermRef<'b>,
        /// What states the comparison, over every input: the kind of statement it makes and its
        /// term whole, an op's, a rule's or a record's `where`.
        within: (ObligationKind, Box<Term<'b>>),
    },
    /// Each predicate that holds of each value `of` hands back, itself or one of its fields, or
    /// of a part of it, as the statement's id and spec say.
    Predicate {
        of: Declared<'b, Any>,
        /// Each predicate, with the path to the part of the value it holds of.
        holds: Vec<(Vec<PartStep>, TermRef<'b>)>,
    },
    /// A statement of these declarations that states no term: an opaque record, a `std.*`
    /// attribute or a const's value.
    Of(Vec<Declared<'b, Any>>),
    /// A machine's transition.
    Transition(Transition<'b>),
}

/// A transition of a machine, as its statement reads it.
pub(crate) struct Transition<'b> {
    /// Its event, its calls and its state's record.
    pub(crate) of: Vec<Declared<'b, Any>>,
}

/// Each statement of a set, with its term where it resolves.
type Set<'b> = BTreeMap<DerivedObligation, Option<Term<'b>>>;

/// Adds `statement` with `term` to `out`, where it holds no such statement yet.
fn put<'b>(out: &mut Set<'b>, statement: DerivedObligation, term: Option<Term<'b>>) {
    out.entry(statement).or_insert(term);
}

/// Adds each side of `sides`, comparisons against a named constant in what the statement of
/// `kind` whose term `within` gives states, to `out`.
fn put_sides<'b>(
    out: &mut Set<'b>,
    (kind, within): (ObligationKind, impl Fn() -> Term<'b>),
    sides: Vec<(TermRef<'b>, [DerivedObligation; 2])>,
) {
    for (comparison, statements) in sides {
        for statement in statements {
            let side = Term::Side {
                comparison,
                within: (kind, Box::new(within())),
            };
            put(out, statement, Some(side));
        }
    }
}

impl<'b> Region<'b> {
    /// The region of `stated` whole, on no arm of any match in it.
    fn whole(stated: TermRef<'b>) -> Self {
        Region {
            stated,
            steps: Vec::new(),
        }
    }
}

/// Adds the refinement statement `stated`, where there is one, to `out`.
fn put_stated<'b>(out: &mut Set<'b>, stated: Option<(DerivedObligation, Option<Term<'b>>)>) {
    if let Some((statement, term)) = stated {
        put(out, statement, term);
    }
}

/// The field of the state record that holds the state of `machine`, where a record does.
fn phase_field(machine: Declared<'_, kind::Machine>) -> Option<String> {
    let m = machine.model().and_then(Result::ok)?;
    let state_at = m.state().path().last().copied();
    (m.state_record()?.members())
        .filter_map(Declared::as_kind::<kind::Field>)
        .find(|field| Some(field.id()) == state_at)
        .map(|field| field.name().to_string())
}

/// What holds the state of `machine`: the record its state is a field of, else its one instance.
pub(crate) fn machine_state(machine: Declared<'_, kind::Machine>) -> Declared<'_, Any> {
    let record = (machine.model().and_then(Result::ok)).and_then(|m| m.state_record());
    record.map_or_else(|| machine.any(), Declared::any)
}

/// Each match in `term` outside another match's arms, in the order written, a match before the
/// matches in its subjects.
fn matches_in(term: TermRef<'_>) -> Vec<TermRef<'_>> {
    let mut found = Vec::new();
    let mut open = vec![term];
    while let Some(term) = open.pop() {
        let mut parts: Vec<TermRef<'_>> = match term.form() {
            Form::Match(subjects, _) => {
                found.push(term);
                subjects.into_vec()
            }
            form => form.all_parts(),
        };
        parts.reverse();
        open.extend(parts);
    }
    found
}

/// The terms a rule states: its `when` and its `then`.
fn rule_read<'b>(parts: &Opened<'b, KeptRule>) -> Vec<TermRef<'b>> {
    parts.when().into_iter().chain([parts.then()]).collect()
}

/// `text` where it must hold, its negation where it must fail.
fn written(text: &str, holds: bool) -> String {
    if holds {
        text.to_owned()
    } else {
        format!("¬ ({text})")
    }
}

/// The term `term` reads the value of, past narrowing and coercion.
pub(crate) fn peel(mut term: TermRef<'_>) -> TermRef<'_> {
    while let Form::Narrowed(inner) | Form::Op(Operation::Coerce(_, inner)) = term.form() {
        term = inner;
    }
    term
}

/// The id of the invariant statement of the record at `path`.
pub(crate) fn invariant_id(path: &str) -> String {
    format!("invariant:{path}")
}

/// The id of the refinement statement of the field or op result at `path`.
pub(crate) fn refinement_id(path: &str) -> String {
    format!("refinement:{path}")
}

/// What owes a refinement a value's type asks of a part of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owes {
    /// The record whose `where` it is: its invariant.
    Invariant(RecordId),
    /// The field whose own line names it, written there or through an alias: the last such on
    /// the path to the part.
    Field(FieldId),
    /// The value whose type is asked: an op's result, which owes it, or a parameter, which bounds
    /// the inputs and owes nothing.
    Value,
}

/// The part of a value `path` reaches, in words; none for the value itself.
fn part_said(signed: &fair_types::SignedFiles, path: &[PartStep]) -> Option<String> {
    let symbols = signed.names().symbols();
    let words: Vec<String> = (path.iter())
        .filter_map(|step| match step {
            PartStep::Present => Some("where present".to_owned()),
            PartStep::Element => Some("each element".to_owned()),
            PartStep::Key => Some("each key".to_owned()),
            PartStep::Value => Some("each value".to_owned()),
            PartStep::TupleIndex(index) => Some(format!("item {index}")),
            PartStep::Field(field) => Some(symbols.get(field.symbol()).name().to_string()),
            PartStep::Arm(_) | PartStep::Variant(_) => None,
        })
        .collect();
    (!words.is_empty()).then(|| words.join(", "))
}

pub(crate) fn decl_is_outside_code(
    model: &fair_sema::model::Modelled,
    decl: Declared<'_, Any>,
) -> bool {
    let observed = model.observed_mark();
    let fact = model.fact_mark();
    let outside = model.outside_mark();
    std::iter::successors(Some(decl), Declared::above).any(|ancestor| {
        observed.is_some_and(|mark| ancestor.carries(mark))
            || fact.is_some_and(|mark| ancestor.carries(mark))
            || outside.is_some_and(|mark| ancestor.carries(mark))
            || ancestor.as_kind::<kind::Fn>().is_some_and(|f| f.is_law())
            || ancestor.attrs().any(|attr| {
                fair_base::Word::word(&attr.record().path()).to_string() == "std.world.below"
            })
    })
}

fn collapse_ws(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Category of a deterministic verification obligation derived directly from `.fair` + `std.*`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObligationKind {
    /// `pub opaque record` must forbid external construction and non-`pub` field access.
    OpaqueType,
    /// Declared `machine` transition that live traces must conform to and cover.
    MachineTransition,
    /// `std.cost.*` algorithmic complexity, budget, or resource-lifetime contract.
    CostContract,
    /// `std.clock.*` responsiveness, timer, timeout, or cancellation contract.
    ClockContract,
    /// `std.load.*` retry, rate, fan-out, or capacity contract.
    LoadContract,
    /// `std.store.*` persistence, wire-compatibility, compaction, or frame contract.
    StoreContract,
    /// `std.process.*` process-group, pipe, detach, or exec contract.
    ProcessContract,
    /// `std.lock.*` ownership or lock-lifecycle contract.
    LockContract,
    /// `std.world.*` path ownership or touch boundary contract.
    WorldContract,
    /// `std.must_use` return-value consumption contract.
    MustUse,
    /// `std.reject` compile-time, schema, or API rejection contract.
    RejectContract,
    /// `std.restrict` cross-module caller restriction contract.
    RestrictContract,
    /// One leaf arm of a fn's, inherent op's or answer's body, under the guards that lead to it,
    /// or the whole body where it does not branch. Obligation files written before it read it as
    /// `interface_op`.
    #[serde(alias = "interface_op")]
    Branch,
    /// A non-trivial `must` rule not nested under an op, under its `when`. Obligation files
    /// written before it read it as `rule_contract`.
    #[serde(alias = "rule_contract")]
    Law,
    /// An op's `where` postcondition, or a `must` rule nested under an op under its `when`, one
    /// for each leaf arm where it is a match.
    Contract,
    /// What a record's `where` states of every value of it.
    Invariant,
    /// What the refinements a field's type or an op's result type asks state of every value of
    /// it the code hands back.
    Refinement,
    /// One side of a comparison against a named constant: the comparison holding, or failing.
    /// The case for each side sits next to the constant, so the two sides bound it.
    ConstantSide,
    /// A `const` the code must carry, whose value the design fixes: the code's constant has that
    /// value.
    ConstValue,
}

impl ObligationKind {
    /// Whether a crate test's `tests` row may name a statement of this kind.
    ///
    /// Excludes static host-read checks (`opaque:`, `std.must_use:`, `std.reject:`,
    /// `std.restrict:`) that the verifier checks directly from code and exports.
    #[must_use]
    pub const fn is_test_nameable(self) -> bool {
        match self {
            ObligationKind::OpaqueType
            | ObligationKind::MustUse
            | ObligationKind::RejectContract
            | ObligationKind::RestrictContract => false,
            ObligationKind::ConstValue
            | ObligationKind::MachineTransition
            | ObligationKind::CostContract
            | ObligationKind::ClockContract
            | ObligationKind::LoadContract
            | ObligationKind::StoreContract
            | ObligationKind::ProcessContract
            | ObligationKind::LockContract
            | ObligationKind::WorldContract
            | ObligationKind::Branch
            | ObligationKind::Law
            | ObligationKind::Contract
            | ObligationKind::Invariant
            | ObligationKind::Refinement
            | ObligationKind::ConstantSide => true,
        }
    }
}

impl fmt::Display for ObligationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ObligationKind::OpaqueType => "opaque type",
            ObligationKind::MachineTransition => "machine transition",
            ObligationKind::CostContract => "cost contract",
            ObligationKind::ClockContract => "clock contract",
            ObligationKind::LoadContract => "load contract",
            ObligationKind::StoreContract => "store contract",
            ObligationKind::ProcessContract => "process contract",
            ObligationKind::LockContract => "lock contract",
            ObligationKind::WorldContract => "world contract",
            ObligationKind::MustUse => "must use",
            ObligationKind::RejectContract => "reject contract",
            ObligationKind::RestrictContract => "restrict contract",
            ObligationKind::Branch => "branch",
            ObligationKind::Law => "law",
            ObligationKind::Contract => "contract",
            ObligationKind::Invariant => "invariant",
            ObligationKind::Refinement => "refinement",
            ObligationKind::ConstantSide => "constant side",
            ObligationKind::ConstValue => "const value",
        })
    }
}

/// One negative verification case derived directly from `.fair` declarations and attributes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DerivedNegative {
    /// Deterministic unique identifier.
    pub id: String,
    /// Qualified `.fair` node path.
    pub node: String,
    /// Optional stable `NodeKey`.
    pub key: Option<NodeKey>,
    /// Rejection kind (`compile_fail`, `schema_reject`, `api_reject`).
    pub kind: String,
    /// Deterministic description of the rejected construct.
    pub snippet: String,
}

/// One cross-module caller restriction derived from `.fair` `via restrict`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DerivedRestriction {
    /// Qualified `.fair` node or folder path carrying `via restrict`.
    pub node: String,
    /// Optional stable `NodeKey` of the restricted node.
    pub key: Option<NodeKey>,
    /// True when attached to a folder or section (restricts package dependency),
    /// false when attached to a record/enum/fn/op (restricts carried symbol calls).
    pub is_scope: bool,
    /// Allowed `.fair` caller region paths (e.g. `"repository.project"`).
    pub callers: BTreeSet<String>,
    /// Original attribute clause text.
    pub spec: String,
}

/// One structured verification obligation derived directly from a `.fair` design.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct DerivedObligation {
    /// Deterministic unique identifier for this obligation.
    pub id: String,
    /// Qualified `.fair` node path from which this obligation was derived.
    pub node: String,
    /// Optional stable `NodeKey` of the declaring `.fair` node (omitted from wire output).
    #[serde(skip)]
    pub key: Option<NodeKey>,
    /// Obligation category.
    pub kind: ObligationKind,
    /// Originating `.fair` construct or `std.*` attribute path.
    pub source: String,
    /// Deterministic specification clause derived from `.fair`.
    pub spec: String,
    /// The input condition: each guard that must hold, as the design writes it. Empty where the
    /// statement holds at every input.
    #[serde(default)]
    pub condition: Vec<String>,
}

impl DerivedObligation {
    /// The header of the columns its `Display` writes.
    pub const COLUMNS: &str = "id\tkind\tcondition\tstatement";

    /// What it states on one line: its statement, after its input condition where it has one.
    #[must_use]
    pub fn text(&self) -> String {
        let spec = one_line(&self.spec);
        match self.condition_line() {
            Some(condition) => format!("{condition} ⇒ {spec}"),
            None => spec,
        }
    }

    /// The hash of its id, kind and text, which moves when one of them does and not when only the
    /// layout of its design text does. The declarations it reads are not folded in, since an
    /// enclosing node's fingerprint moves with every edit under it.
    #[must_use]
    pub fn fingerprint(&self) -> ShortHash {
        ShortHash::of(format!("{}\n{}\n{}", self.id, self.kind, self.text()))
    }

    /// Its guards joined on one line, none where it holds at every input.
    fn condition_line(&self) -> Option<String> {
        (!self.condition.is_empty()).then(|| one_line(&self.condition.join(" ∧ ")))
    }
}

/// A statement written over several lines, as one line.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl fmt::Display for DerivedObligation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}\t{}\t{}\t{}",
            self.id,
            self.kind,
            self.condition_line().as_deref().unwrap_or("true"),
            one_line(&self.spec)
        )
    }
}

fn classify_std_attr(path: &str) -> Option<(ObligationKind, String)> {
    let norm = path.strip_prefix("std.").unwrap_or(path);
    let core_norm = norm.strip_prefix("core.").unwrap_or(norm);
    let canonical = format!("std.{core_norm}");
    if let Some(rest) = norm.strip_prefix("cost.") {
        return match rest {
            "budget" | "order" | "uses" | "quota" | "call" | "table" | "key" | "runs" => {
                Some((ObligationKind::CostContract, canonical))
            }
            _ => None,
        };
    }
    if let Some(rest) = norm.strip_prefix("clock.") {
        return match rest {
            "responsive" | "timer" | "limit" | "cancel" | "blocking" => {
                Some((ObligationKind::ClockContract, canonical))
            }
            _ => None,
        };
    }
    if let Some(rest) = norm.strip_prefix("load.") {
        return match rest {
            "retries" | "rate" | "fan_out" | "capacity" | "hedged" => {
                Some((ObligationKind::LoadContract, canonical))
            }
            _ => None,
        };
    }
    if let Some(rest) = norm.strip_prefix("store.") {
        return match rest {
            "added_in" | "bound" | "sequenced" | "frame" | "kept" => {
                Some((ObligationKind::StoreContract, canonical))
            }
            _ => None,
        };
    }
    if let Some(rest) = norm.strip_prefix("process.") {
        return match rest {
            "exec" | "detached" | "own_group" | "holds_pipes" => {
                Some((ObligationKind::ProcessContract, canonical))
            }
            _ => None,
        };
    }
    if norm == "lock.owned" {
        return Some((ObligationKind::LockContract, canonical));
    }
    if let Some(rest) = norm.strip_prefix("world.") {
        return match rest {
            "owns" | "touches" => Some((ObligationKind::WorldContract, canonical)),
            _ => None,
        };
    }
    if core_norm == "must_use" {
        return Some((ObligationKind::MustUse, canonical));
    }
    if core_norm == "reject" {
        return Some((ObligationKind::RejectContract, canonical));
    }
    if core_norm == "restrict" {
        return Some((ObligationKind::RestrictContract, canonical));
    }
    None
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use fair_base::{DesignFile, DesignPath};
    use fair_form::Format as _;

    use crate::{Declarations, Design, DesignText, ObligationKind, Std, fixture};

    /// The design of the one file `a/a.fair` holding `text`, with its keys minted.
    pub(super) fn keyed_design(text: &str) -> Design {
        let kinds = fixture::kinds().expect("fixture kinds");
        let declarations = Declarations::new(kinds, Vec::new()).expect("unique codes");
        let std = Std::load(&declarations).expect("std loads");
        let path: DesignPath = "a/a.fair".parse().expect("design path");
        let mut files: BTreeMap<DesignFile, DesignText> = [(
            DesignFile::fair(path),
            DesignText::read_bytes(text.as_bytes()).expect("text"),
        )]
        .into();
        let unkeyed = Design::load(&std, files.clone().into_iter().collect());
        let formatted = unkeyed.fmt(None).expect("formats and mints keys");
        for (file, maybe_text) in formatted.files() {
            if let Some(formatted_text) = maybe_text {
                files.insert(DesignFile::Text(file.clone()), formatted_text.clone());
            }
        }
        Design::load(&std, files.into_iter().collect())
    }

    #[test]
    fn statement_set_states_invariants_constant_sides_laws_and_contracts() {
        let design = keyed_design(
            "\
# fair
const LIMIT: int = 10
pub record Batch { size: int } where size ≤ LIMIT
pub fn grade(n: int) → int = match n > LIMIT | true → 2 | false → 1
pub fn pick(n: int) → int ∈ int where (match n = 0 | true → self = 0 | false → self > n)
var level: int
rule r_level must when level > LIMIT then grade(level) = 2
",
        );
        let set = design.derived_obligations(&BTreeSet::new());
        let stated: BTreeSet<(&str, ObligationKind, Vec<&str>)> = set
            .iter()
            .filter(|ob| ob.node.starts_with("a."))
            .map(|ob| {
                (
                    ob.id.as_str(),
                    ob.kind,
                    ob.condition.iter().map(String::as_str).collect(),
                )
            })
            .collect();
        let expected: BTreeSet<(&str, ObligationKind, Vec<&str>)> = [
            ("invariant:a.Batch", ObligationKind::Invariant, vec![]),
            (
                "side:a.Batch:a.LIMIT:holds",
                ObligationKind::ConstantSide,
                vec!["size ≤ LIMIT"],
            ),
            (
                "side:a.Batch:a.LIMIT:fails",
                ObligationKind::ConstantSide,
                vec!["¬ (size ≤ LIMIT)"],
            ),
            (
                "branch:a.grade@0.0",
                ObligationKind::Branch,
                vec!["n > LIMIT"],
            ),
            (
                "branch:a.grade@0.1",
                ObligationKind::Branch,
                vec!["¬ (n > LIMIT)"],
            ),
            (
                "side:a.grade:a.LIMIT:holds",
                ObligationKind::ConstantSide,
                vec!["n > LIMIT"],
            ),
            (
                "side:a.grade:a.LIMIT:fails",
                ObligationKind::ConstantSide,
                vec!["¬ (n > LIMIT)"],
            ),
            ("where:a.pick@0.0", ObligationKind::Contract, vec!["n = 0"]),
            (
                "where:a.pick@0.1",
                ObligationKind::Contract,
                vec!["¬ (n = 0)"],
            ),
            ("rule:a.r_level", ObligationKind::Law, vec!["level > LIMIT"]),
            (
                "side:a.r_level:a.LIMIT:holds",
                ObligationKind::ConstantSide,
                vec!["level > LIMIT"],
            ),
            (
                "side:a.r_level:a.LIMIT:fails",
                ObligationKind::ConstantSide,
                vec!["¬ (level > LIMIT)"],
            ),
        ]
        .into();
        assert_eq!(stated, expected);
    }

    #[test]
    fn sibling_matches_under_a_conjunction_add_their_arms() {
        let design = keyed_design(
            "\
# fair
pub fn both(a: int, b: int) → bool = (match a > 0 | true → b > 0 | false → b < 0) ∧ (match b = 0 | true → a = 0 | false → a ≠ 0)
",
        );
        let stated: Vec<(String, Vec<String>)> = design
            .derived_obligations(&BTreeSet::new())
            .into_iter()
            .filter(|ob| ob.kind == ObligationKind::Branch && ob.node == "a.both")
            .map(|ob| (ob.id, ob.condition))
            .collect();
        let row = |id: &str, condition: &[&str]| {
            (
                id.to_owned(),
                condition
                    .iter()
                    .map(|c| (*c).to_owned())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            stated,
            vec![
                row("branch:a.both", &[]),
                row("branch:a.both@0.0", &["a > 0"]),
                row("branch:a.both@0.1", &["¬ (a > 0)"]),
                row("branch:a.both@1.0", &["b = 0"]),
                row("branch:a.both@1.1", &["¬ (b = 0)"]),
            ]
        );
    }

    #[test]
    fn an_op_a_record_provides_is_stated_under_the_record_and_the_interface() {
        let design = keyed_design(
            "\
# fair
pub interface Word
  op word() → text
pub interface Sized
  op size() → int
pub record Tag { name: text }
  provides Word
    op word = match this.name = \"\" | true → \"-\" | false → this.name
  provides Sized
    op size = length(this.name)
",
        );
        let stated: Vec<(String, ObligationKind)> = design
            .derived_obligations(&BTreeSet::new())
            .into_iter()
            .filter(|ob| ob.node.starts_with("a.Tag"))
            .map(|ob| (ob.id, ob.kind))
            .collect();
        let branch = |id: &str| (id.to_owned(), ObligationKind::Branch);
        assert_eq!(
            stated,
            [
                branch("branch:a.Tag.Sized.size"),
                branch("branch:a.Tag.Word.word@0.0"),
                branch("branch:a.Tag.Word.word@0.1"),
            ]
        );
    }

    #[test]
    fn a_match_in_an_arm_states_its_arms_under_the_guards_above_them() {
        let design = keyed_design(
            "\
# fair
pub fn nest(n: int, m: int) → int = match n > 0 | true → 1 | false → (match m > 0 | true → 2 | false → 3)
",
        );
        let stated: Vec<(String, Vec<String>)> = design
            .derived_obligations(&BTreeSet::new())
            .into_iter()
            .filter(|ob| ob.kind == ObligationKind::Branch && ob.node == "a.nest")
            .map(|ob| (ob.id, ob.condition))
            .collect();
        let row = |id: &str, condition: &[&str]| {
            (
                id.to_owned(),
                condition
                    .iter()
                    .map(|c| (*c).to_owned())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            stated,
            vec![
                row("branch:a.nest@0.0", &["n > 0"]),
                row("branch:a.nest@0.1/0.0", &["¬ (n > 0)", "m > 0"]),
                row("branch:a.nest@0.1/0.1", &["¬ (n > 0)", "¬ (m > 0)"]),
            ]
        );
    }

    #[test]
    fn asked_obligations_state_a_branching_op_whole() {
        let design = keyed_design(
            "\
# fair
pub record Gauge { n: int }
  pub op level(self) → int = match self.n > 10 | true → 2 | false → 1
",
        );
        let ids = |set: Vec<super::DerivedObligation>| -> Vec<(String, Vec<String>)> {
            set.into_iter()
                .filter(|ob| ob.node == "a.Gauge.level")
                .map(|ob| (ob.id, ob.condition))
                .collect()
        };
        assert_eq!(
            ids(design.derived_obligations(&BTreeSet::new())),
            vec![
                (
                    "branch:a.Gauge.level@0.0".to_owned(),
                    vec!["self.n > 10".to_owned()]
                ),
                (
                    "branch:a.Gauge.level@0.1".to_owned(),
                    vec!["¬ (self.n > 10)".to_owned()]
                ),
            ]
        );
        let asked = design.asked_obligations(&BTreeSet::new());
        assert_eq!(
            ids(asked.clone()),
            vec![("branch:a.Gauge.level".to_owned(), Vec::new())]
        );
        assert!(
            asked
                .iter()
                .any(|ob| ob.node == "a.Gauge.level" && ob.spec.starts_with("match self.n > 10")),
            "the op is asked whole: {asked:?}"
        );
    }

    #[test]
    fn deliverable_keeps_the_involution_beside_a_tautological_conjunct() {
        let design = keyed_design(
            "# fair
pub enum Mode = off | bright
pub fn flip(m: Mode) → Mode
pub rule r_flip_twice must then ∀ m ∈ Mode · flip(flip(m)) = m ∧ m = m
",
        );
        let nodes = design
            .parts()
            .iter()
            .filter_map(|part| part.as_node().map(|node| node.key))
            .collect();
        let (statements, rules) = design.sort_deliverable(&nodes);
        let rule = statements
            .iter()
            .find(|row| row.statement.id == "rule:a.r_flip_twice")
            .expect("the mixed rule must remain visible");
        assert_eq!(rule.class, crate::Class::Surface);
        assert!(rules.to_string().contains("flip(flip(m)) = m"));
        assert!(rules.to_string().contains("shapes.tautology"));
    }

    pub(super) fn mixed_rules() -> Design {
        keyed_design(
            "\
# fair
pub enum Mode = fast | slow
pub fn is_fast(m: Mode) → bool
  | Mode.fast → true
  | Mode.slow → false
rule r_taut_subexpr must then ∀ m ∈ Mode · (is_fast(m) ∨ ¬ is_fast(m)) ∧ (is_fast(m) ⇔ m = Mode.fast)
rule r_literal_only must then is_fast(Mode.fast) ∧ ¬ is_fast(Mode.slow)
rule r_real_law must then ∀ m ∈ Mode · is_fast(m) ⇔ m = Mode.fast
",
        )
    }

    #[test]
    fn derived_obligations_skip_tautological_subexpr_and_literal_only_rules() {
        let design = mixed_rules();
        let rule_nodes: Vec<String> = design
            .derived_obligations(&BTreeSet::new())
            .into_iter()
            .filter(|ob| ob.kind == ObligationKind::Law)
            .map(|ob| ob.node)
            .collect();
        assert_eq!(
            rule_nodes,
            vec!["a.r_real_law".to_owned()],
            "tautological-subexpr and literal-only rules must not produce obligations"
        );
    }

    #[test]
    fn derived_obligations_expand_cost_budget_into_scaling_contract() {
        let design = keyed_design(
            "\
# fair
use std.cost
pub record Item { id: int via cost.key, weight: int }
pub record Store { items: set[Item] }
  via cost.table
  pub op count_heavy(self, limit: int) → int = count x ∈ self.items · x.weight > limit
    via cost.budget { within = Store }
",
        );
        let obligations = design.derived_obligations(&BTreeSet::new());
        let budget_ob = obligations
            .iter()
            .find(|ob| ob.source == "std.cost.budget")
            .expect("std.cost.budget obligation emitted");
        assert_eq!(budget_ob.kind, ObligationKind::CostContract);
        assert!(
            budget_ob.spec.contains("sub-quadratic operation contract")
                && budget_ob.spec.contains("N=250 vs N=2000")
                && budget_ob.spec.contains("ratio < 20x"),
            "unexpected budget spec: {}",
            budget_ob.spec
        );
        let op_key = budget_ob.key.expect("budget obligation carries op NodeKey");
        assert!(
            design
                .node_cost_budget(op_key)
                .is_some_and(|clause| clause.contains("cost.budget")),
            "node_cost_budget should report the budget clause"
        );
    }
}
