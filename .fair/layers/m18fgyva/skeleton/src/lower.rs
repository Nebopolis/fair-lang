use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use fair_form::{Print, Printer};
use fair_lang::{
    Design, FieldNext, FieldValues, MachineCase, MachineInvariant, MachinePair, MachineSpec,
    MachineTransition, StateExpr, StateFieldSpec,
};
use fair_os::{Disk, WholeFile as _};

/// One deterministically lowered state machine: its TLA+ module name, generated
/// `.tla` and `.cfg` files, and structured transition graph for model checking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoweredMachine {
    /// Original `.fair` path of the machine (e.g. `launch.launcher.launch_route`).
    pub source_name: String,
    /// Valid TLA+ module identifier derived deterministically from `source_name`.
    pub module_name: String,
    /// Upper-level machine this machine refines, if any.
    pub refines: Option<String>,
    /// Declared field names on the machine's state record, if any.
    pub state_fields: Vec<String>,
    /// The one of `state_fields` that holds the machine's state, where it is a field of a record.
    pub phase_field: Option<String>,
    /// Modeled finite-domain fields (`bool` and payloadless `enum`) on the state record.
    pub finite_fields: Vec<StateFieldSpec>,
    /// The inputs its guards read, each a value the world gives afresh at each step.
    pub inputs: Vec<StateFieldSpec>,
    /// Lowered finite-state invariants (`rule ... for M`).
    pub invariants: Vec<MachineInvariant>,
    /// Generated TLA+2 specification (`<module_name>.tla`).
    pub tla: String,
    /// Generated TLC model configuration (`<module_name>.cfg`).
    pub cfg: String,
    /// All state names in declaration order.
    pub states: Vec<String>,
    /// Initial state names.
    pub initial: Vec<String>,
    /// Terminal state names.
    pub terminal: Vec<String>,
    /// Event names.
    pub events: Vec<String>,
    /// Transition edges.
    pub transitions: Vec<MachineTransition>,
    /// The cases that end the run, which land in no state.
    pub exits: Vec<MachineCase>,
    /// The pairs of a state and an event that may leave the machine as it is by `otherwise stay`.
    pub stays: Vec<MachinePair>,
    /// Each error of the design the machine rests on, after its place. Where there is one, the
    /// other fields hold only what reads, and no checker answers for the machine.
    pub errors: Vec<String>,
}

/// Converts a `.fair` node path into a deterministic valid TLA+ identifier.
fn tla_ident(raw: &str) -> String {
    todo!()
}

/// Formats a slice of string literals as a TLA+ set literal `{"a", "b"}`.
fn tla_string_set(items: &[String]) -> String {
    todo!()
}

/// Formats a finite field value for TLA+: `TRUE`/`FALSE` for booleans, quoted string for enums.
fn tla_field_val(val: &str, is_bool: bool) -> String {
    todo!()
}

/// The TLA+ variable of the input whose fn's path is `input`, apart from every field's.
fn input_var(input: &str) -> String {
    todo!()
}

/// Formats a [`StateExpr`] as a TLA+ boolean expression.
fn tla_state_expr(expr: &StateExpr, field_vars: &BTreeMap<&str, (String, bool)>) -> String {
    todo!()
}

/// Formats a [`FieldNext`] update as a TLA+ next-state predicate over `{var}'`.
fn tla_field_next(
    var: &str,
    is_bool: bool,
    domain: &[String],
    next: &FieldNext,
    field_vars: &BTreeMap<&str, (String, bool)>,
) -> String {
    todo!()
}

/// Emits the conjunct of the action of a case of `spec` that holds where its `guard` does.
fn emit_tla_guard(
    tla: &mut String,
    spec: &MachineSpec,
    guard: Option<&StateExpr>,
    field_vars: &BTreeMap<&str, (String, bool)>,
) {
    todo!()
}

/// Emits the TLA+2 action definitions for `spec` into `tla`, returning their names.
fn emit_tla_actions(
    tla: &mut String,
    spec: &MachineSpec,
    field_vars: &BTreeMap<&str, (String, bool)>,
) -> Vec<String> {
    todo!()
}

/// Emits the TLA+ module header, variables, domains, `TypeOK`, and `Init`.
fn emit_tla_preamble(
    tla: &mut String,
    module_name: &str,
    source_name: &str,
    spec: &MachineSpec,
    field_vars: &BTreeMap<&str, (String, bool)>,
) {
    todo!()
}

/// Deterministically lowers a single [`MachineSpec`] to TLA+ (`.tla`) and TLC config (`.cfg`).
#[must_use]
pub fn lower_machine(spec: &MachineSpec) -> LoweredMachine {
    todo!()
}

/// Lowers `spec` to the TLA+ module `module_name`.
fn lower_as(spec: &MachineSpec, module_name: String) -> LoweredMachine {
    todo!()
}

/// Deterministically lowers every state machine declared in `design`, each to a module of its own name.
#[must_use]
pub fn lower_design(design: &Design) -> Vec<LoweredMachine> {
    todo!()
}

/// A text printed as it is, to a file written whole or to a program's input.
pub(crate) struct RawText<'a>(pub(crate) &'a str);

impl Print for RawText<'_> {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        todo!()
    }
}

/// Writes every lowered machine's `<module>.tla` and `<module>.cfg` into `dir`.
///
/// # Errors
/// Returns an [`fair_os::OsError`] if creating or atomically replacing a file fails.
pub fn emit_lowered(
    dir: &Path,
    lowered: &[LoweredMachine],
) -> Result<Vec<String>, fair_os::OsError> {
    todo!()
}

#[cfg(test)]
mod tests {
    use fair_form::{Format as _, Whole};
    use fair_os::Scratch;

    use super::*;

    #[test]
    fn two_machines_whose_names_read_alike_get_files_of_their_own() {
        todo!()
    }
}
