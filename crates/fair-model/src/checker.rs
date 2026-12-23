use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

use fair_lang::{Design, MachineTransition, StateFieldSpec};
use fair_os::{End, Processes, Run, Runner as _, Scratch};

use crate::lower::{LoweredMachine, emit_lowered, lower_design};
use crate::trace::{TraceEvent, TraceFieldValue};

/// One step in a model-checker counterexample or witness trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceStep {
    /// State before this step (or initial state when `event` is `"INIT"`).
    pub state: String,
    /// Event triggering the transition (or `"INIT"` for the initial state).
    pub event: String,
}

/// Verdict of checking one [`LoweredMachine`] with a [`ModelChecker`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    /// Exhaustive exploration finished with zero invariant or deadlock violations.
    Passed {
        /// Number of distinct reachable states explored.
        distinct_states: usize,
        /// Number of state transitions traversed.
        transitions_explored: usize,
        /// Maximum shortest-path depth from any initial state.
        diameter: usize,
        /// Declared states unreachable from the initial state(s).
        unreachable_states: Vec<String>,
        /// Reachable non-terminal bottom strongly connected components (trap cycles / livelocks)
        /// reported when the machine declares terminal states.
        trap_cycles: Vec<Vec<String>>,
        /// The bounds that cut states or successors off the search, so the pass covers only part of the space; none where it searched the whole space.
        cut: Option<Cut>,
    },
    /// A reachable non-terminal state has zero outgoing transitions (deadlock).
    Deadlock {
        /// Deadlocked state name.
        state: String,
        /// Shortest trace from an initial state to the deadlock.
        trace: Vec<TraceStep>,
    },
    /// A safety invariant or state-membership property was violated.
    Violation {
        /// Name or summary of the violated property.
        property: String,
        /// Shortest counterexample trace from an initial state.
        trace: Vec<TraceStep>,
    },
    /// The external checker backend (such as TLC) is unavailable on this machine.
    Unavailable {
        /// Reason the backend could not run.
        reason: String,
    },
}

/// Which bounds of the built-in search cut part of a machine's space off, which only the verdict words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    /// The bound of `MAX_FIELD_BFS_STATES` states, at the start or in the search.
    pub(crate) states: bool,
    /// The bound of `MAX_MOVE_SUCCESSORS` successors of one move.
    pub(crate) successors: bool,
}

impl Cut {
    /// Whether the search hit [`MAX_FIELD_BFS_STATES`].
    #[must_use]
    pub const fn states(self) -> bool {
        self.states
    }

    /// Whether a transition hit [`MAX_MOVE_SUCCESSORS`].
    #[must_use]
    pub const fn successors(self) -> bool {
        self.successors
    }
}

/// Pluggable model-checking backend seam.
pub trait ModelChecker {
    /// Human-readable backend name (e.g. `"builtin-bfs"` or `"tlc"`).
    fn name(&self) -> &'static str;

    /// Checks one lowered state machine specification.
    fn check(&self, machine: &LoweredMachine) -> CheckOutcome;
}

/// Pure-Rust explicit-state BFS model checker over [`LoweredMachine`].
///
/// Explores every reachable state from `initial`, checks state-set membership
/// (`TypeOK` / `NoInvalidState`), detects non-terminal deadlocks, and computes
/// shortest counterexample traces and unreachable states without any JVM.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuiltinChecker;

impl ModelChecker for BuiltinChecker {
    fn name(&self) -> &'static str {
        "builtin-bfs"
    }

    fn check(&self, machine: &LoweredMachine) -> CheckOutcome {
        if !machine.finite_fields.is_empty() || !machine.invariants.is_empty() {
            return check_with_fields(machine);
        }
        let valid_states: BTreeSet<&str> = machine.states.iter().map(String::as_str).collect();
        let terminal: BTreeSet<&str> = machine.terminal.iter().map(String::as_str).collect();

        let mut outgoing: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
        for tr in &machine.transitions {
            outgoing
                .entry(tr.from.as_str())
                .or_default()
                .push((tr.event.as_str(), tr.to.as_str()));
        }

        let seeds: Vec<&str> = if machine.initial.is_empty() {
            machine.states.iter().map(String::as_str).collect()
        } else {
            machine.initial.iter().map(String::as_str).collect()
        };

        let mut visited: BTreeMap<&str, (usize, Vec<TraceStep>)> = BTreeMap::new();
        let mut queue: VecDeque<&str> = VecDeque::new();
        for seed in seeds {
            if !valid_states.contains(seed) {
                return CheckOutcome::Violation {
                    property: format!("initial state `{seed}` is not in States"),
                    trace: vec![TraceStep {
                        state: seed.to_owned(),
                        event: "INIT".to_owned(),
                    }],
                };
            }
            if !visited.contains_key(seed) {
                let trace = vec![TraceStep {
                    state: seed.to_owned(),
                    event: "INIT".to_owned(),
                }];
                visited.insert(seed, (0, trace));
                queue.push_back(seed);
            }
        }

        let mut transitions_explored = 0usize;
        let mut diameter = 0usize;

        while let Some(cur) = queue.pop_front() {
            let (depth, trace) = match visited.get(cur) {
                Some((d, t)) => (*d, t.clone()),
                None => continue,
            };
            diameter = diameter.max(depth);
            let edges = outgoing.get(cur).map_or(&[][..], Vec::as_slice);
            if edges.is_empty() && !terminal.contains(cur) && !machine.transitions.is_empty() {
                return CheckOutcome::Deadlock {
                    state: cur.to_owned(),
                    trace,
                };
            }
            for &(ev, next) in edges {
                transitions_explored += 1;
                if !valid_states.contains(next) {
                    let mut bad_trace = trace.clone();
                    bad_trace.push(TraceStep {
                        state: next.to_owned(),
                        event: ev.to_owned(),
                    });
                    return CheckOutcome::Violation {
                        property: format!("state `{next}` reached via `{ev}` is not in States"),
                        trace: bad_trace,
                    };
                }
                if !visited.contains_key(next) {
                    let mut next_trace = trace.clone();
                    next_trace.push(TraceStep {
                        state: next.to_owned(),
                        event: ev.to_owned(),
                    });
                    visited.insert(next, (depth + 1, next_trace));
                    queue.push_back(next);
                }
            }
        }

        let unreachable_states: Vec<String> = machine
            .states
            .iter()
            .filter(|s| !visited.contains_key(s.as_str()))
            .cloned()
            .collect();

        let reachable: BTreeSet<&str> = visited.keys().copied().collect();
        let trap_cycles = if terminal.is_empty() {
            Vec::new()
        } else {
            find_non_terminal_trap_cycles(&reachable, &outgoing, &terminal)
        };

        CheckOutcome::Passed {
            distinct_states: visited.len(),
            transitions_explored,
            diameter,
            unreachable_states,
            trap_cycles,
            cut: None,
        }
    }
}

/// Maximum concrete `(phase, fields)` states explored by finite-field BFS.
pub const MAX_FIELD_BFS_STATES: usize = 10_000;

/// Maximum successors of one move from one concrete state that the search follows.
pub const MAX_MOVE_SUCCESSORS: usize = 64;

/// Concrete state for finite-field BFS: `(phase, values in machine.finite_fields order)`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct ConcreteState {
    phase: String,
    values: Vec<String>,
}

impl ConcreteState {
    fn field_map<'a>(&'a self, specs: &'a [StateFieldSpec]) -> BTreeMap<&'a str, &'a str> {
        specs
            .iter()
            .zip(self.values.iter())
            .map(|(spec, val)| (spec.name.as_str(), val.as_str()))
            .collect()
    }

    fn label(&self, specs: &[StateFieldSpec]) -> String {
        if specs.is_empty() {
            return self.phase.clone();
        }
        let pairs: Vec<String> = specs
            .iter()
            .zip(self.values.iter())
            .map(|(s, v)| format!("{}={v}", s.name))
            .collect();
        format!("{} ({})", self.phase, pairs.join(", "))
    }
}

/// The first `limit` rows of the product of `choices`, each row holding one choice per field, and whether the bound cut rows off.
fn bounded_product(choices: &[Vec<&str>], limit: usize) -> (Vec<Vec<String>>, bool) {
    let total = choices
        .iter()
        .try_fold(1usize, |acc, c| acc.checked_mul(c.len()));
    let kept = total.map_or(limit, |t| t.min(limit));
    let rows = (0..kept)
        .map(|mut at| {
            let mut row: Vec<String> = choices
                .iter()
                .rev()
                .map(|c| {
                    let choice = c[at % c.len()];
                    at /= c.len();
                    choice.to_owned()
                })
                .collect();
            row.reverse();
            row
        })
        .collect();
    (rows, total.is_none_or(|t| t > limit))
}

/// Expands the initial finite-field value combinations up to `limit`, and whether the bound cut some.
fn expand_initial_values(fields: &[StateFieldSpec], limit: usize) -> (Vec<Vec<String>>, bool) {
    let choices: Vec<Vec<&str>> = fields
        .iter()
        .map(|field| match &field.default {
            Some(def) => vec![def.as_str()],
            None => field.domain.iter().map(String::as_str).collect(),
        })
        .collect();
    bounded_product(&choices, limit)
}

/// Computes the successor field-value vectors produced by applying `tr` to `cur`, up to `limit`, and whether the bound cut some.
fn apply_transition_updates(
    cur: &ConcreteState,
    tr: &MachineTransition,
    fields: &[StateFieldSpec],
    limit: usize,
) -> (Vec<Vec<String>>, bool) {
    let env = cur.field_map(fields);
    let choices: Vec<Vec<&str>> = fields
        .iter()
        .enumerate()
        .map(|(idx, field)| match tr.field_updates.get(&field.name) {
            Some(next) => next.values(field, &cur.phase, &env),
            None => vec![cur.values[idx].as_str()],
        })
        .collect();
    bounded_product(&choices, limit)
}

/// Returns the name of the first violated invariant on `state`, if any.
fn violated_invariant(machine: &LoweredMachine, state: &ConcreteState) -> Option<String> {
    let env = state.field_map(&machine.finite_fields);
    for inv in &machine.invariants {
        if !inv.expr().eval(&state.phase, &env) {
            return Some(inv.name.to_string());
        }
    }
    None
}

type FieldVisited = BTreeMap<ConcreteState, (usize, Vec<TraceStep>)>;

/// Seeds initial concrete states for finite-field BFS, checking initial invariants.
fn seed_initial_states(
    machine: &LoweredMachine,
    valid_states: &BTreeSet<&str>,
) -> Result<(FieldVisited, VecDeque<ConcreteState>, bool), CheckOutcome> {
    let seeds: Vec<&str> = if machine.initial.is_empty() {
        machine.states.iter().map(String::as_str).collect()
    } else {
        machine.initial.iter().map(String::as_str).collect()
    };

    let all_have_defaults = machine.finite_fields.iter().all(|f| f.default.is_some());
    let (init_combos, mut cut) =
        expand_initial_values(&machine.finite_fields, MAX_FIELD_BFS_STATES);
    let mut visited: BTreeMap<ConcreteState, (usize, Vec<TraceStep>)> = BTreeMap::new();
    let mut queue: VecDeque<ConcreteState> = VecDeque::new();

    for seed in seeds {
        if !valid_states.contains(seed) {
            return Err(CheckOutcome::Violation {
                property: format!("initial state `{seed}` is not in States"),
                trace: vec![TraceStep {
                    state: seed.to_owned(),
                    event: "INIT".to_owned(),
                }],
            });
        }
        let mut accepted_for_seed = 0usize;
        let mut first_violation: Option<(String, ConcreteState)> = None;
        for vals in &init_combos {
            let state = ConcreteState {
                phase: seed.to_owned(),
                values: vals.clone(),
            };
            if let Some(inv_name) = violated_invariant(machine, &state) {
                if all_have_defaults {
                    return Err(CheckOutcome::Violation {
                        property: format!("invariant `{inv_name}` violated at initial state"),
                        trace: vec![TraceStep {
                            state: state.label(&machine.finite_fields),
                            event: "INIT".to_owned(),
                        }],
                    });
                }
                if first_violation.is_none() {
                    first_violation = Some((inv_name, state));
                }
                continue;
            }
            accepted_for_seed += 1;
            if !visited.contains_key(&state) {
                if visited.len() >= MAX_FIELD_BFS_STATES {
                    cut = true;
                    continue;
                }
                let trace = vec![TraceStep {
                    state: state.label(&machine.finite_fields),
                    event: "INIT".to_owned(),
                }];
                visited.insert(state.clone(), (0, trace));
                queue.push_back(state);
            }
        }
        if accepted_for_seed == 0
            && let Some((inv_name, bad)) = first_violation
        {
            return Err(CheckOutcome::Violation {
                property: format!("no initial state for `{seed}` satisfies invariant `{inv_name}`"),
                trace: vec![TraceStep {
                    state: bad.label(&machine.finite_fields),
                    event: "INIT".to_owned(),
                }],
            });
        }
    }
    Ok((visited, queue, cut))
}

fn transition_violation(
    machine: &LoweredMachine,
    valid_states: &BTreeSet<&str>,
    next: &ConcreteState,
    event: &str,
    trace: &[TraceStep],
) -> Option<CheckOutcome> {
    let property = if valid_states.contains(next.phase.as_str()) {
        let inv_name = violated_invariant(machine, next)?;
        format!("invariant `{inv_name}` violated")
    } else {
        format!(
            "state `{}` reached via `{event}` is not in States",
            next.phase
        )
    };
    let mut bad_trace = trace.to_vec();
    bad_trace.push(TraceStep {
        state: next.label(&machine.finite_fields),
        event: event.to_owned(),
    });
    Some(CheckOutcome::Violation {
        property,
        trace: bad_trace,
    })
}

/// Explicit-state BFS over `(phase, finite_fields)` checking all lowered `rule ... for M`
/// invariants, state-set membership, deadlocks, unreachable phases, and non-terminal trap cycles.
fn check_with_fields(machine: &LoweredMachine) -> CheckOutcome {
    let valid_states: BTreeSet<&str> = machine.states.iter().map(String::as_str).collect();
    let terminal: BTreeSet<&str> = machine.terminal.iter().map(String::as_str).collect();
    let mut by_from: BTreeMap<&str, Vec<&MachineTransition>> = BTreeMap::new();
    for tr in &machine.transitions {
        by_from.entry(tr.from.as_str()).or_default().push(tr);
    }

    let mut successors_cut = false;
    let (mut visited, mut queue, mut states_cut) = match seed_initial_states(machine, &valid_states)
    {
        Ok(seeded) => seeded,
        Err(violation) => return violation,
    };

    let mut transitions_explored = 0usize;
    let mut diameter = 0usize;
    let mut phase_edges: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();

    while let Some(cur) = queue.pop_front() {
        let Some((depth, trace)) = visited.get(&cur).map(|(d, t)| (*d, t.clone())) else {
            continue;
        };
        diameter = diameter.max(depth);
        let env = cur.field_map(&machine.finite_fields);
        let candidates = by_from
            .get(cur.phase.as_str())
            .map_or(&[][..], Vec::as_slice);
        let mut enabled = 0usize;

        for tr in candidates {
            if let Some(guard) = &tr.guard_expr
                && !guard.may_hold(&cur.phase, &env, &machine.inputs)
            {
                continue;
            }
            let (successors, cut_here) =
                apply_transition_updates(&cur, tr, &machine.finite_fields, MAX_MOVE_SUCCESSORS);
            successors_cut |= cut_here;
            for vals in successors {
                enabled += 1;
                transitions_explored += 1;
                let next = ConcreteState {
                    phase: tr.to.clone(),
                    values: vals,
                };
                if let Some(err) =
                    transition_violation(machine, &valid_states, &next, &tr.event, &trace)
                {
                    return err;
                }
                phase_edges
                    .entry(tr.from.as_str())
                    .or_default()
                    .push((tr.event.as_str(), tr.to.as_str()));
                if !visited.contains_key(&next) {
                    if visited.len() >= MAX_FIELD_BFS_STATES {
                        states_cut = true;
                        continue;
                    }
                    let mut next_trace = trace.clone();
                    next_trace.push(TraceStep {
                        state: next.label(&machine.finite_fields),
                        event: tr.event.clone(),
                    });
                    visited.insert(next.clone(), (depth + 1, next_trace));
                    queue.push_back(next);
                }
            }
        }

        if enabled == 0 && !terminal.contains(cur.phase.as_str()) && !machine.transitions.is_empty()
        {
            return CheckOutcome::Deadlock {
                state: cur.label(&machine.finite_fields),
                trace,
            };
        }
    }

    let reachable_phases: BTreeSet<&str> = visited.keys().map(|s| s.phase.as_str()).collect();
    let unreachable_states: Vec<String> = machine
        .states
        .iter()
        .filter(|s| !reachable_phases.contains(s.as_str()))
        .cloned()
        .collect();
    let trap_cycles = if terminal.is_empty() {
        Vec::new()
    } else {
        find_non_terminal_trap_cycles(&reachable_phases, &phase_edges, &terminal)
    };

    CheckOutcome::Passed {
        distinct_states: visited.len(),
        transitions_explored,
        diameter,
        unreachable_states,
        trap_cycles,
        cut: (states_cut || successors_cut).then_some(Cut {
            states: states_cut,
            successors: successors_cut,
        }),
    }
}

/// Computes strongly connected components (Tarjan's algorithm) over `reachable`
/// and returns every bottom SCC whose states are all non-terminal and have at
/// least one internal edge (a livelock / trap cycle that can never reach any
/// terminal state).
fn find_non_terminal_trap_cycles(
    reachable: &BTreeSet<&str>,
    outgoing: &BTreeMap<&str, Vec<(&str, &str)>>,
    terminal: &BTreeSet<&str>,
) -> Vec<Vec<String>> {
    struct Tarjan<'a> {
        index: usize,
        indices: BTreeMap<&'a str, usize>,
        lowlink: BTreeMap<&'a str, usize>,
        on_stack: BTreeSet<&'a str>,
        stack: Vec<&'a str>,
        sccs: Vec<Vec<&'a str>>,
    }

    fn strongconnect<'a>(
        v: &'a str,
        reachable: &BTreeSet<&'a str>,
        outgoing: &BTreeMap<&'a str, Vec<(&'a str, &'a str)>>,
        state: &mut Tarjan<'a>,
    ) {
        let idx = state.index;
        state.index += 1;
        state.indices.insert(v, idx);
        state.lowlink.insert(v, idx);
        state.stack.push(v);
        state.on_stack.insert(v);

        if let Some(edges) = outgoing.get(v) {
            for &(_, w) in edges {
                if !reachable.contains(w) {
                    continue;
                }
                if !state.indices.contains_key(w) {
                    strongconnect(w, reachable, outgoing, state);
                    let low_w = state.lowlink[w];
                    if let Some(low_v) = state.lowlink.get_mut(v) {
                        *low_v = (*low_v).min(low_w);
                    }
                } else if state.on_stack.contains(w) {
                    let idx_w = state.indices[w];
                    if let Some(low_v) = state.lowlink.get_mut(v) {
                        *low_v = (*low_v).min(idx_w);
                    }
                }
            }
        }

        if state.lowlink[v] == state.indices[v] {
            let mut scc = Vec::new();
            while let Some(w) = state.stack.pop() {
                state.on_stack.remove(w);
                scc.push(w);
                if w == v {
                    break;
                }
            }
            scc.sort_unstable();
            state.sccs.push(scc);
        }
    }

    let mut tarjan = Tarjan {
        index: 0,
        indices: BTreeMap::new(),
        lowlink: BTreeMap::new(),
        on_stack: BTreeSet::new(),
        stack: Vec::new(),
        sccs: Vec::new(),
    };

    for &v in reachable {
        if !tarjan.indices.contains_key(v) {
            strongconnect(v, reachable, outgoing, &mut tarjan);
        }
    }

    let mut traps = Vec::new();
    for scc in tarjan.sccs {
        if scc.iter().any(|s| terminal.contains(s)) {
            continue;
        }
        let members: BTreeSet<&str> = scc.iter().copied().collect();
        let mut has_internal_edge = false;
        let mut escapes = false;
        for &v in &scc {
            if let Some(edges) = outgoing.get(v) {
                for &(_, to) in edges {
                    if members.contains(to) {
                        has_internal_edge = true;
                    } else {
                        escapes = true;
                    }
                }
            }
        }
        if has_internal_edge && !escapes {
            traps.push(scc.into_iter().map(str::to_owned).collect());
        }
    }
    traps.sort();
    traps
}

/// One step in a composed multi-machine product counterexample trace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProductStep {
    /// Event or synchronized action taken.
    pub event: String,
    /// `(machine, state)` pairs after this step.
    pub states: Vec<(String, String)>,
}

/// Verdict of checking a composed product of interacting machines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProductOutcome {
    /// Exhaustive (or state-capped) product exploration found no joint deadlock.
    Passed {
        /// Number of machines composed.
        machines_composed: usize,
        /// Distinct product states explored.
        distinct_states: usize,
        /// Product transitions traversed.
        transitions_explored: usize,
        /// Maximum shortest-path depth explored.
        diameter: usize,
        /// Whether exploration stopped early at `max_states`.
        truncated: bool,
    },
    /// A reachable joint state where at least one machine is non-terminal yet
    /// zero product transitions (synchronized or independent) are enabled.
    Deadlock {
        /// Joint `(machine, state)` tuple that deadlocked.
        states: Vec<(String, String)>,
        /// Shortest trace from an initial product state to the deadlock.
        trace: Vec<ProductStep>,
    },
}

/// Builds initial product state tuples bounded by `limit`.
fn product_initials(machines: &[LoweredMachine], limit: usize) -> Vec<Vec<&str>> {
    let mut tuples: Vec<Vec<&str>> = vec![Vec::new()];
    for m in machines {
        let seeds: Vec<&str> = if m.initial.is_empty() {
            m.states.iter().map(String::as_str).collect()
        } else {
            m.initial.iter().map(String::as_str).collect()
        };
        let mut next = Vec::new();
        for prefix in &tuples {
            for &s in &seeds {
                if next.len() >= limit {
                    break;
                }
                let mut tuple = prefix.clone();
                tuple.push(s);
                next.push(tuple);
            }
        }
        tuples = next;
    }
    tuples
}

/// Computes every enabled synchronized/interleaved move from `cur`.
fn product_moves<'a>(
    machines: &'a [LoweredMachine],
    event_owners: &BTreeMap<&'a str, Vec<usize>>,
    cur: &[&'a str],
) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut next_moves: Vec<(&'a str, Vec<&'a str>)> = Vec::new();
    for (&ev, owners) in event_owners {
        let mut per_owner_targets: Vec<Vec<&'a str>> = Vec::with_capacity(owners.len());
        let mut all_enabled = true;
        for &m_idx in owners {
            let s = cur[m_idx];
            let targets: Vec<&'a str> = machines[m_idx]
                .transitions
                .iter()
                .filter(|tr| tr.from == s && tr.event == ev)
                .map(|tr| tr.to.as_str())
                .collect();
            if targets.is_empty() {
                all_enabled = false;
                break;
            }
            per_owner_targets.push(targets);
        }
        if !all_enabled {
            continue;
        }
        let mut combos: Vec<Vec<&'a str>> = vec![cur.to_vec()];
        for (&m_idx, targets) in owners.iter().zip(per_owner_targets.iter()) {
            let mut expanded = Vec::new();
            for base in &combos {
                for &to in targets {
                    let mut next_state = base.clone();
                    next_state[m_idx] = to;
                    expanded.push(next_state);
                }
            }
            combos = expanded;
        }
        for next_state in combos {
            next_moves.push((ev, next_state));
        }
    }
    next_moves
}

/// Checks the synchronous-on-shared-event / interleaved-on-local-event product
/// of `machines` up to `max_states` reachable joint states.
///
/// Two machines synchronize on any event name that appears in both machines'
/// declared event alphabets; all other events interleave independently.
#[must_use]
pub fn check_product(machines: &[LoweredMachine], max_states: usize) -> ProductOutcome {
    if machines.is_empty() {
        return ProductOutcome::Passed {
            machines_composed: 0,
            distinct_states: 0,
            transitions_explored: 0,
            diameter: 0,
            truncated: false,
        };
    }

    let limit = max_states.max(1);
    let mut event_owners: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (idx, m) in machines.iter().enumerate() {
        let unique: BTreeSet<&str> = m.events.iter().map(String::as_str).collect();
        for ev in unique {
            event_owners.entry(ev).or_default().push(idx);
        }
    }
    let terminals: Vec<BTreeSet<&str>> = machines
        .iter()
        .map(|m| m.terminal.iter().map(String::as_str).collect())
        .collect();
    let label_tuple = |tuple: &[&str]| -> Vec<(String, String)> {
        machines
            .iter()
            .zip(tuple.iter())
            .map(|(m, &s)| (m.source_name.clone(), s.to_owned()))
            .collect()
    };

    let mut visited: BTreeMap<Vec<&str>, (usize, Vec<ProductStep>)> = BTreeMap::new();
    let mut queue: VecDeque<Vec<&str>> = VecDeque::new();
    for init in product_initials(machines, limit) {
        if !visited.contains_key(&init) {
            let step = ProductStep {
                event: "INIT".to_owned(),
                states: label_tuple(&init),
            };
            visited.insert(init.clone(), (0, vec![step]));
            queue.push_back(init);
        }
    }

    let any_has_transitions = machines.iter().any(|m| !m.transitions.is_empty());
    let mut transitions_explored = 0usize;
    let mut diameter = 0usize;
    let mut truncated = false;

    while let Some(cur) = queue.pop_front() {
        let Some((depth, trace)) = visited.get(&cur).map(|(d, t)| (*d, t.clone())) else {
            continue;
        };
        diameter = diameter.max(depth);
        let next_moves = product_moves(machines, &event_owners, &cur);
        let all_terminal = cur
            .iter()
            .enumerate()
            .all(|(i, s)| terminals[i].contains(s));

        if next_moves.is_empty() && !all_terminal && any_has_transitions {
            return ProductOutcome::Deadlock {
                states: label_tuple(&cur),
                trace,
            };
        }

        for (ev, next_state) in next_moves {
            transitions_explored += 1;
            if !visited.contains_key(&next_state) {
                if visited.len() >= limit {
                    truncated = true;
                    continue;
                }
                let mut next_trace = trace.clone();
                next_trace.push(ProductStep {
                    event: ev.to_owned(),
                    states: label_tuple(&next_state),
                });
                visited.insert(next_state.clone(), (depth + 1, next_trace));
                queue.push_back(next_state);
            }
        }
    }

    ProductOutcome::Passed {
        machines_composed: machines.len(),
        distinct_states: visited.len(),
        transitions_explored,
        diameter,
        truncated,
    }
}

/// Partitions `machines` into connected interaction clusters (two machines are
/// connected when they share an event or one machine's transition calls an
/// event/op in the other's alphabet) and runs [`check_product`] on each
/// multi-machine cluster so independent machines do not explode combinatorially.
#[must_use]
pub fn check_interacting_products(
    machines: &[LoweredMachine],
    max_states: usize,
) -> Vec<(Vec<String>, ProductOutcome)> {
    let n = machines.len();
    let event_sets: Vec<BTreeSet<&str>> = machines
        .iter()
        .map(|m| m.events.iter().map(String::as_str).collect())
        .collect();
    let call_sets: Vec<BTreeSet<&str>> = machines
        .iter()
        .map(|m| {
            m.transitions
                .iter()
                .flat_map(|t| t.calls.iter().map(String::as_str))
                .collect()
        })
        .collect();

    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in 0..n {
        for j in (i + 1)..n {
            let shares_event = event_sets[i].iter().any(|e| event_sets[j].contains(e));
            let i_calls_j = call_sets[i].iter().any(|c| event_sets[j].contains(c));
            let j_calls_i = call_sets[j].iter().any(|c| event_sets[i].contains(c));
            if shares_event || i_calls_j || j_calls_i {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
    }

    let mut visited = vec![false; n];
    let mut results = Vec::new();
    for start in 0..n {
        if visited[start] {
            continue;
        }
        let mut comp = Vec::new();
        let mut queue = VecDeque::new();
        visited[start] = true;
        queue.push_back(start);
        while let Some(u) = queue.pop_front() {
            comp.push(u);
            for &v in &adj[u] {
                if !visited[v] {
                    visited[v] = true;
                    queue.push_back(v);
                }
            }
        }
        comp.sort_unstable();
        if comp.len() < 2 {
            continue;
        }
        let cluster: Vec<LoweredMachine> = comp.iter().map(|&i| machines[i].clone()).collect();
        let names: Vec<String> = cluster.iter().map(|m| m.source_name.clone()).collect();
        let outcome = check_product(&cluster, max_states);
        results.push((names, outcome));
    }
    results
}

/// Optional official TLC oracle backend (`tlc` or `java -cp <tla2tools.jar> tlc2.TLC`).
#[derive(Clone, Debug, Default)]
pub struct TlcChecker {
    /// Optional explicit path to `tla2tools.jar`.
    pub jar: Option<PathBuf>,
}

impl ModelChecker for TlcChecker {
    fn name(&self) -> &'static str {
        "tlc"
    }

    fn check(&self, machine: &LoweredMachine) -> CheckOutcome {
        let Ok(scratch) = Scratch::new() else {
            return CheckOutcome::Unavailable {
                reason: "could not create temporary scratch directory for TLC".to_owned(),
            };
        };
        if let Err(err) = emit_lowered(scratch.path(), std::slice::from_ref(machine)) {
            return CheckOutcome::Unavailable {
                reason: format!("could not write TLA+ files for TLC: {err}"),
            };
        }

        let tla_file = format!("{}.tla", machine.module_name);
        let cfg_file = format!("{}.cfg", machine.module_name);
        let mut cmd = if let Some(jar) = &self.jar {
            let mut c = std::process::Command::new("java");
            c.arg("-XX:+UseParallelGC")
                .arg("-cp")
                .arg(jar)
                .arg("tlc2.TLC")
                .arg("-nowarning")
                .arg("-workers")
                .arg("1")
                .arg("-config")
                .arg(&cfg_file)
                .arg(&tla_file);
            c
        } else {
            let mut c = std::process::Command::new("tlc");
            c.arg("-nowarning")
                .arg("-workers")
                .arg("1")
                .arg("-config")
                .arg(&cfg_file)
                .arg(&tla_file);
            c
        };
        cmd.current_dir(scratch.path());

        let end = match Processes.wait(Run::new(cmd, Duration::from_secs(30))) {
            Ok(end) => end,
            Err(err) => {
                return CheckOutcome::Unavailable {
                    reason: format!("TLC is not available on PATH: {err}"),
                };
            }
        };

        parse_tlc_output(&end)
    }
}

fn parse_tlc_output(end: &End) -> CheckOutcome {
    let combined = format!("{}\n{}", end.printed().out(), end.printed().err());
    if combined.contains("Model checking completed. No error has been found.") {
        let distinct = extract_tlc_number(&combined, "distinct states found").unwrap_or(0);
        let total = extract_tlc_number(&combined, "states generated").unwrap_or(0);
        CheckOutcome::Passed {
            distinct_states: distinct,
            transitions_explored: total,
            diameter: 0,
            unreachable_states: Vec::new(),
            trap_cycles: Vec::new(),
            cut: None,
        }
    } else if combined.contains("Deadlock reached.") {
        CheckOutcome::Deadlock {
            state: "TLC deadlock".to_owned(),
            trace: Vec::new(),
        }
    } else if let Some(line) = combined.lines().find(|l| l.contains("Error:")) {
        CheckOutcome::Violation {
            property: line.trim().to_owned(),
            trace: Vec::new(),
        }
    } else {
        CheckOutcome::Unavailable {
            reason: format!("TLC exited unexpectedly: {end}"),
        }
    }
}

fn extract_tlc_number(text: &str, marker: &str) -> Option<usize> {
    let pos = text.find(marker)?;
    let before = text[..pos].trim_end();
    before
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

/// Lowers every state machine in `design` and checks each with `checker`.
#[must_use]
pub fn check_design(
    design: &Design,
    checker: &dyn ModelChecker,
) -> Vec<(LoweredMachine, CheckOutcome)> {
    lower_design(design)
        .into_iter()
        .map(|machine| {
            let outcome = checker.check(&machine);
            (machine, outcome)
        })
        .collect()
}

/// Converts a concrete finite-field value string into a typed [`TraceFieldValue`].
fn trace_field_value(raw: &str) -> TraceFieldValue {
    match raw {
        "true" => TraceFieldValue::Bool(true),
        "false" => TraceFieldValue::Bool(false),
        other => other.parse::<i64>().map_or_else(
            |_| TraceFieldValue::Text(other.to_owned()),
            TraceFieldValue::Int,
        ),
    }
}

/// Builds a typed `fields` snapshot for `state`, restricted to declared `state_fields`.
fn field_snapshot(
    machine: &LoweredMachine,
    state: &ConcreteState,
) -> BTreeMap<String, TraceFieldValue> {
    let mut fields = BTreeMap::new();
    for (spec, val) in machine.finite_fields.iter().zip(state.values.iter()) {
        if machine.state_fields.iter().any(|name| name == &spec.name) {
            fields.insert(spec.name.clone(), trace_field_value(val));
        }
    }
    fields
}

/// Builds one `INIT` or transition [`TraceEvent`] for a witness trace.
fn witness_event(
    machine: &LoweredMachine,
    instance: &str,
    from: &ConcreteState,
    tr_idx: Option<usize>,
    to: &ConcreteState,
) -> TraceEvent {
    let mut ev = match tr_idx {
        Some(idx) => {
            let tr = &machine.transitions[idx];
            TraceEvent::step(
                &machine.source_name,
                Some(instance),
                &from.phase,
                &tr.event,
                &to.phase,
            )
            .with_actions(tr.calls.iter().cloned())
        }
        None => TraceEvent::step(
            &machine.source_name,
            Some(instance),
            &to.phase,
            "INIT",
            &to.phase,
        ),
    };
    ev.fields = field_snapshot(machine, to);
    ev
}

/// Reachable concrete state graph used to synthesize edge-covering witness traces.
struct CoveringGraph {
    parent: BTreeMap<ConcreteState, Option<(ConcreteState, usize)>>,
    adj: BTreeMap<ConcreteState, Vec<(usize, ConcreteState)>>,
    first_witness: BTreeMap<usize, (ConcreteState, ConcreteState)>,
}

/// Explores the valid reachable state space of `machine` via BFS to record shortest
/// parent pointers and the first concrete witness firing each reachable transition.
fn explore_covering_graph(machine: &LoweredMachine) -> Option<CoveringGraph> {
    let valid_states: BTreeSet<&str> = machine.states.iter().map(String::as_str).collect();
    let (seeded, mut queue, _) = seed_initial_states(machine, &valid_states).ok()?;
    let mut by_from: BTreeMap<&str, Vec<(usize, &MachineTransition)>> = BTreeMap::new();
    for (idx, tr) in machine.transitions.iter().enumerate() {
        by_from.entry(tr.from.as_str()).or_default().push((idx, tr));
    }

    let mut parent: BTreeMap<ConcreteState, Option<(ConcreteState, usize)>> =
        seeded.into_keys().map(|state| (state, None)).collect();
    let mut adj: BTreeMap<ConcreteState, Vec<(usize, ConcreteState)>> = BTreeMap::new();
    let mut first_witness: BTreeMap<usize, (ConcreteState, ConcreteState)> = BTreeMap::new();

    while let Some(cur) = queue.pop_front() {
        let env = cur.field_map(&machine.finite_fields);
        let candidates = by_from
            .get(cur.phase.as_str())
            .map_or(&[][..], Vec::as_slice);
        for &(tr_idx, tr) in candidates {
            if let Some(guard) = &tr.guard_expr
                && !guard.may_hold(&cur.phase, &env, &machine.inputs)
            {
                continue;
            }
            for vals in
                apply_transition_updates(&cur, tr, &machine.finite_fields, MAX_MOVE_SUCCESSORS).0
            {
                let next = ConcreteState {
                    phase: tr.to.clone(),
                    values: vals,
                };
                if !valid_states.contains(next.phase.as_str())
                    || violated_invariant(machine, &next).is_some()
                {
                    continue;
                }
                adj.entry(cur.clone())
                    .or_default()
                    .push((tr_idx, next.clone()));
                first_witness
                    .entry(tr_idx)
                    .or_insert_with(|| (cur.clone(), next.clone()));
                if !parent.contains_key(&next) && parent.len() < MAX_FIELD_BFS_STATES {
                    parent.insert(next.clone(), Some((cur.clone(), tr_idx)));
                    queue.push_back(next);
                }
            }
        }
    }

    Some(CoveringGraph {
        parent,
        adj,
        first_witness,
    })
}

/// Reconstructs the shortest valid prefix from an initial state to `target`, marking covered edges and phases.
fn prefix_events(
    machine: &LoweredMachine,
    graph: &CoveringGraph,
    target: &ConcreteState,
    instance: &str,
    uncovered: &mut BTreeSet<usize>,
    covered_phases: &mut BTreeSet<String>,
) -> Vec<TraceEvent> {
    let mut chain: Vec<(&ConcreteState, usize, &ConcreteState)> = Vec::new();
    let mut cursor = target;
    while let Some(Some((prev, tr_idx))) = graph.parent.get(cursor) {
        chain.push((prev, *tr_idx, cursor));
        cursor = prev;
    }
    chain.reverse();

    let mut events = Vec::with_capacity(chain.len() + 1);
    covered_phases.insert(cursor.phase.clone());
    events.push(witness_event(machine, instance, cursor, None, cursor));
    for (prev, tr_idx, next) in chain {
        uncovered.remove(&tr_idx);
        covered_phases.insert(prev.phase.clone());
        covered_phases.insert(next.phase.clone());
        events.push(witness_event(machine, instance, prev, Some(tr_idx), next));
    }
    events
}

/// Searches for a valid witness `(reachable_base, env_adjusted_from, next)` for a transition
/// whose `from` phase is reachable, varying only environmental fields never written by any
/// transition in `machine` while preserving all invariants and written-field values.
fn find_env_witness(
    machine: &LoweredMachine,
    graph: &CoveringGraph,
    tr_idx: usize,
    written_fields: &BTreeSet<&str>,
) -> Option<(ConcreteState, ConcreteState, ConcreteState)> {
    let tr = &machine.transitions[tr_idx];
    let valid_states: BTreeSet<&str> = machine.states.iter().map(String::as_str).collect();
    for base in graph.parent.keys().filter(|s| s.phase == tr.from) {
        let choices: Vec<Vec<&str>> = (machine.finite_fields.iter().enumerate())
            .map(|(idx, field)| {
                if written_fields.contains(field.name.as_str()) {
                    vec![base.values[idx].as_str()]
                } else {
                    field.domain.iter().map(String::as_str).collect()
                }
            })
            .collect();
        for vals in bounded_product(&choices, 256).0 {
            let cand = ConcreteState {
                phase: base.phase.clone(),
                values: vals,
            };
            if violated_invariant(machine, &cand).is_some() {
                continue;
            }
            let env = cand.field_map(&machine.finite_fields);
            if let Some(guard) = &tr.guard_expr
                && !guard.may_hold(&cand.phase, &env, &machine.inputs)
            {
                continue;
            }
            for next_vals in apply_transition_updates(&cand, tr, &machine.finite_fields, 16).0 {
                let next = ConcreteState {
                    phase: tr.to.clone(),
                    values: next_vals,
                };
                if valid_states.contains(next.phase.as_str())
                    && violated_invariant(machine, &next).is_none()
                {
                    return Some((base.clone(), cand, next));
                }
            }
        }
    }
    None
}

/// Computes a compact set of `# fair-trace 1` witness traces covering every reachable
/// declared transition (and any isolated initial state) of `machine`.
///
/// Each returned `Vec<TraceEvent>` is a self-contained instance run starting with `INIT`
/// and chaining valid guarded transitions, suitable for formatting via [`crate::format_jsonl_trace`]
/// or driving model-based conformance tests without adding scaffolding to production code.
#[must_use]
pub fn covering_traces(machine: &LoweredMachine) -> Vec<Vec<TraceEvent>> {
    let Some(graph) = explore_covering_graph(machine) else {
        return Vec::new();
    };
    let mut uncovered: BTreeSet<usize> = graph.first_witness.keys().copied().collect();
    let mut covered_phases: BTreeSet<String> = BTreeSet::new();
    let mut traces: Vec<Vec<TraceEvent>> = Vec::new();

    while let Some(&tr_idx) = uncovered.iter().next() {
        let instance = format!("witness-{}", traces.len() + 1);
        let (start, first_next) = &graph.first_witness[&tr_idx];
        let mut trace = prefix_events(
            machine,
            &graph,
            start,
            &instance,
            &mut uncovered,
            &mut covered_phases,
        );
        uncovered.remove(&tr_idx);
        covered_phases.insert(start.phase.clone());
        covered_phases.insert(first_next.phase.clone());
        trace.push(witness_event(
            machine,
            &instance,
            start,
            Some(tr_idx),
            first_next,
        ));

        let mut cur = first_next.clone();
        while let Some((next_tr_idx, next_state)) = graph
            .adj
            .get(&cur)
            .and_then(|edges| edges.iter().find(|(idx, _)| uncovered.contains(idx)))
        {
            uncovered.remove(next_tr_idx);
            covered_phases.insert(cur.phase.clone());
            covered_phases.insert(next_state.phase.clone());
            trace.push(witness_event(
                machine,
                &instance,
                &cur,
                Some(*next_tr_idx),
                next_state,
            ));
            cur = next_state.clone();
        }
        traces.push(trace);
    }

    // Cover transitions whose `from` phase is reachable when external (unwritten) environment
    // fields take different valid values between steps.
    let written_fields: BTreeSet<&str> = machine
        .transitions
        .iter()
        .flat_map(|tr| tr.field_updates.keys().map(String::as_str))
        .collect();
    for tr_idx in 0..machine.transitions.len() {
        if graph.first_witness.contains_key(&tr_idx) {
            continue;
        }
        if let Some((base, cand, next)) = find_env_witness(machine, &graph, tr_idx, &written_fields)
        {
            let instance = format!("witness-{}", traces.len() + 1);
            let mut dummy = BTreeSet::new();
            let mut trace = prefix_events(
                machine,
                &graph,
                &base,
                &instance,
                &mut dummy,
                &mut covered_phases,
            );
            covered_phases.insert(cand.phase.clone());
            covered_phases.insert(next.phase.clone());
            trace.push(witness_event(
                machine,
                &instance,
                &cand,
                Some(tr_idx),
                &next,
            ));
            traces.push(trace);
        }
    }

    for (state, parent) in &graph.parent {
        if parent.is_none() && !covered_phases.contains(&state.phase) {
            let instance = format!("witness-{}", traces.len() + 1);
            covered_phases.insert(state.phase.clone());
            traces.push(vec![witness_event(machine, &instance, state, None, state)]);
        }
    }

    traces
}
