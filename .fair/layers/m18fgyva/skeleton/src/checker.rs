use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::time::Duration;

use fair_lang::{Design, FieldNext, MachineTransition, StateExpr, StateFieldSpec, each_value};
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
    /// A reachable non-terminal state that no transition and no exit leaves (deadlock).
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
    /// A deadlock or a violation was found only through a step or a start that the model does not
    /// read whole, which the design may not have.
    Undecided {
        /// What was found.
        found: String,
        /// Shortest trace from an initial state to it.
        trace: Vec<TraceStep>,
    },
    /// Nothing was found: the backend (such as TLC) could not run, or the machine rests on an
    /// error of its design.
    Unavailable {
        /// Why nothing was found.
        reason: String,
    },
}

impl CheckOutcome {
    /// Whether it says that something is wrong with the machine.
    fn is_fault(&self) -> bool {
        todo!()
    }

    /// The same finding as one the design may not have.
    fn not_decided(self) -> CheckOutcome {
        todo!()
    }
}

/// Why nothing is answered for `machine`, none where its design has no error.
pub(crate) fn unread(machine: &LoweredMachine) -> Option<String> {
    todo!()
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
        todo!()
    }

    /// Whether a transition hit [`MAX_MOVE_SUCCESSORS`].
    #[must_use]
    pub const fn successors(self) -> bool {
        todo!()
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
/// (`TypeOK` / `NoInvalidState`), detects non-terminal deadlocks that no exit leaves, and computes
/// shortest counterexample traces and unreachable states without any JVM.
#[derive(Clone, Copy, Debug, Default)]
pub struct BuiltinChecker;

impl ModelChecker for BuiltinChecker {
    fn name(&self) -> &'static str {
        todo!()
    }

    fn check(&self, machine: &LoweredMachine) -> CheckOutcome {
        todo!()
    }
}

/// Which starts and steps a search follows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Followed {
    /// Each the model has.
    All,
    /// Each the design has for sure, since the model reads it whole.
    ReadWhole,
}

impl Followed {
    fn step(self, machine: &LoweredMachine, tr: &MachineTransition) -> bool {
        todo!()
    }

    /// Whether it follows all that [`Followed::All`] does.
    fn is_all(self, machine: &LoweredMachine) -> bool {
        todo!()
    }

    fn starts(self, machine: &LoweredMachine) -> bool {
        todo!()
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
        todo!()
    }

    fn label(&self, specs: &[StateFieldSpec]) -> String {
        todo!()
    }
}

/// The rows of the product of `choices`, each holding one choice per field, and how many there are.
fn product(choices: &[Vec<&str>]) -> (impl Iterator<Item = Vec<String>>, usize) {
    todo!()
}

/// Expands the initial finite-field value combinations up to `limit`, and whether the bound cut some.
fn expand_initial_values(fields: &[StateFieldSpec], limit: usize) -> (Vec<Vec<String>>, bool) {
    todo!()
}

/// Whether the state record of `machine` can hold `values` in `phase`.
fn is_within(machine: &LoweredMachine, phase: &str, values: &[String]) -> bool {
    todo!()
}

/// Computes the field-value vectors `tr` may leave after `cur`, up to `limit`, and whether the bound cut some: none where its guard is false there, and only those the state record can hold where it can hold one. Its guard and its updates read one value of each input, but where those inputs have more values than [`each_value`] lists.
fn successors(
    machine: &LoweredMachine,
    cur: &ConcreteState,
    tr: &MachineTransition,
    limit: usize,
) -> (Vec<Vec<String>>, bool) {
    todo!()
}

/// Returns the name of the first violated invariant on `state`, if any.
fn violated_invariant(machine: &LoweredMachine, state: &ConcreteState) -> Option<String> {
    todo!()
}

type FieldVisited = BTreeMap<ConcreteState, (usize, Vec<TraceStep>)>;

/// Seeds initial concrete states for finite-field BFS, checking initial invariants.
fn seed_initial_states(
    machine: &LoweredMachine,
    valid_states: &BTreeSet<&str>,
) -> Result<(FieldVisited, VecDeque<ConcreteState>, bool), CheckOutcome> {
    todo!()
}

fn transition_violation(
    machine: &LoweredMachine,
    valid_states: &BTreeSet<&str>,
    next: &ConcreteState,
    event: &str,
    trace: &[TraceStep],
) -> Option<CheckOutcome> {
    todo!()
}

/// Explicit-state BFS over `(phase, finite_fields)` checking all lowered `rule ... for M`
/// invariants, state-set membership, deadlocks, unreachable phases, and non-terminal trap cycles.
fn search(machine: &LoweredMachine, followed: Followed) -> CheckOutcome {
    todo!()
}

/// Computes strongly connected components (Tarjan's algorithm) over `reachable`
/// and returns every bottom SCC none of whose states is in `ends`, where a run
/// ends, and that has at least one internal edge (a livelock / trap cycle that
/// can never end).
fn find_non_terminal_trap_cycles(
    reachable: &BTreeSet<&str>,
    outgoing: &BTreeMap<&str, Vec<(&str, &str)>>,
    ends: &BTreeSet<&str>,
) -> Vec<Vec<String>> {
    todo!()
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
    /// Nothing was found: a machine rests on an error of its design.
    Unavailable {
        /// Why nothing was found.
        reason: String,
    },
}

/// Where a machine stands in a product once an exit has ended its run, which no state's name spells.
const ENDED: &str = "→ exit";

/// Builds initial product state tuples up to `limit`, and whether the bound cut some.
fn product_initials(machines: &[LoweredMachine], limit: usize) -> (Vec<Vec<&str>>, bool) {
    todo!()
}

/// Computes every enabled synchronized/interleaved move from `cur`. A machine whose run has ended
/// takes part in none, and one that stays on an event hears it with no move of its own.
fn product_moves<'a>(
    machines: &'a [LoweredMachine],
    event_owners: &BTreeMap<&'a str, Vec<usize>>,
    cur: &[&'a str],
) -> Vec<(&'a str, Vec<&'a str>)> {
    todo!()
}

/// Checks the synchronous-on-shared-event / interleaved-on-local-event product
/// of `machines` up to `max_states` reachable joint states.
///
/// Two machines synchronize on any event name that appears in both machines'
/// declared event alphabets; all other events interleave independently.
#[must_use]
pub fn check_product(machines: &[LoweredMachine], max_states: usize) -> ProductOutcome {
    todo!()
}

/// Partitions `machines` into connected interaction clusters (two machines are
/// connected when they share an event or one machine's transition calls an
/// event/op in the other's alphabet) and runs [`check_product`] on each
/// multi-machine cluster so independent machines do not explode combinatorially. Of a machine that
/// rests on an error nobody can tell which others it meets, so those are one cluster, and the only
/// one.
#[must_use]
pub fn check_interacting_products(
    machines: &[LoweredMachine],
    max_states: usize,
) -> Vec<(Vec<String>, ProductOutcome)> {
    todo!()
}

/// Optional official TLC oracle backend (`tlc` or `java -cp <tla2tools.jar> tlc2.TLC`).
#[derive(Clone, Debug, Default)]
pub struct TlcChecker {
    /// Optional explicit path to `tla2tools.jar`.
    pub jar: Option<PathBuf>,
}

impl ModelChecker for TlcChecker {
    fn name(&self) -> &'static str {
        todo!()
    }

    fn check(&self, machine: &LoweredMachine) -> CheckOutcome {
        todo!()
    }
}

fn parse_tlc_output(end: &End) -> CheckOutcome {
    todo!()
}

fn extract_tlc_number(text: &str, marker: &str) -> Option<usize> {
    todo!()
}

/// Lowers every state machine in `design` and checks each with `checker`.
#[must_use]
pub fn check_design(
    design: &Design,
    checker: &dyn ModelChecker,
) -> Vec<(LoweredMachine, CheckOutcome)> {
    todo!()
}

/// Converts a concrete finite-field value string into a typed [`TraceFieldValue`].
fn trace_field_value(raw: &str) -> TraceFieldValue {
    todo!()
}

/// Builds a typed `fields` snapshot for `state`, restricted to declared `state_fields`.
fn field_snapshot(
    machine: &LoweredMachine,
    state: &ConcreteState,
) -> BTreeMap<String, TraceFieldValue> {
    todo!()
}

/// Builds one `INIT` or transition [`TraceEvent`] for a witness trace.
fn witness_event(
    machine: &LoweredMachine,
    instance: &str,
    from: &ConcreteState,
    tr_idx: Option<usize>,
    to: &ConcreteState,
) -> TraceEvent {
    todo!()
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
    todo!()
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
    todo!()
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
    todo!()
}

/// Computes a compact set of `# fair-trace 1` witness traces covering every reachable
/// declared transition (and any isolated initial state) of `machine`.
///
/// Each returned `Vec<TraceEvent>` is a self-contained instance run starting with `INIT`
/// and chaining valid guarded transitions, suitable for formatting via [`crate::format_jsonl_trace`]
/// or driving model-based conformance tests without adding scaffolding to production code. A
/// machine that rests on an error has none.
#[must_use]
pub fn covering_traces(machine: &LoweredMachine) -> Vec<Vec<TraceEvent>> {
    todo!()
}
