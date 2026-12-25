use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use fair_form::{Print, Printer};
use fair_lang::{
    Design, FieldNext, FieldValues, MachineInvariant, MachineSpec, MachineTransition, StateExpr,
    StateFieldSpec,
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

/// Deterministically lowers every state machine declared in `design`.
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
