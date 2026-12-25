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
    /// The inputs its guards and updates read, each a value the world gives afresh at each step.
    pub inputs: Vec<StateFieldSpec>,
    /// What the state record states of itself, which holds in every state.
    pub within: Vec<StateExpr>,
    /// Whether `within` is all the record states of `finite_fields`.
    pub within_whole: bool,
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

impl LoweredMachine {
    /// Its inputs, where each that `took` gives a value of has that one alone.
    pub(crate) fn inputs_as<'v>(
        &self,
        took: impl Fn(&str) -> Option<&'v str>,
    ) -> Vec<StateFieldSpec> {
        (self.inputs.iter())
            .map(|input| match took(&input.name) {
                Some(value) => StateFieldSpec {
                    domain: vec![value.to_owned()],
                    ..input.clone()
                },
                None => input.clone(),
            })
            .collect()
    }
}

/// Converts a `.fair` node path into a deterministic valid TLA+ identifier.
fn tla_ident(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        out.insert_str(0, "M_");
    }
    out
}

/// Formats a slice of string literals as a TLA+ set literal `{"a", "b"}`.
fn tla_string_set(items: &[String]) -> String {
    if items.is_empty() {
        return "{}".to_owned();
    }
    let quoted: Vec<String> = items.iter().map(|s| format!("\"{s}\"")).collect();
    format!("{{{}}}", quoted.join(", "))
}

/// Formats a finite field value for TLA+: `TRUE`/`FALSE` for booleans, quoted string for enums.
fn tla_field_val(val: &str, is_bool: bool) -> String {
    if is_bool {
        if val == "true" {
            "TRUE".to_owned()
        } else {
            "FALSE".to_owned()
        }
    } else {
        format!("\"{val}\"")
    }
}

/// The TLA+ variable of the input whose fn's path is `input`, apart from every field's.
fn input_var(input: &str) -> String {
    format!("in_{}", tla_ident(input))
}

/// Formats a [`StateExpr`] as a TLA+ boolean expression.
fn tla_state_expr(expr: &StateExpr, field_vars: &BTreeMap<&str, (String, bool)>) -> String {
    match expr {
        StateExpr::True => "TRUE".to_owned(),
        StateExpr::False => "FALSE".to_owned(),
        StateExpr::PhaseIs(v) => format!("state = \"{v}\""),
        StateExpr::FieldIs { field, value } => {
            if let Some((var, is_bool)) = field_vars.get(field.as_str()) {
                format!("{var} = {}", tla_field_val(value, *is_bool))
            } else {
                format!("f_{} = \"{value}\"", tla_ident(field))
            }
        }
        // No enum variant is named `true` or `false`, so those name a `bool` input's values.
        StateExpr::InputIs { input, value } => format!(
            "{} = {}",
            input_var(input),
            tla_field_val(value, matches!(value.as_str(), "true" | "false"))
        ),
        StateExpr::Not(inner) => format!("~({})", tla_state_expr(inner, field_vars)),
        StateExpr::And(items) => {
            if items.is_empty() {
                "TRUE".to_owned()
            } else {
                let parts: Vec<String> = items
                    .iter()
                    .map(|e| format!("({})", tla_state_expr(e, field_vars)))
                    .collect();
                parts.join(" /\\ ")
            }
        }
        StateExpr::Or(items) => {
            if items.is_empty() {
                "FALSE".to_owned()
            } else {
                let parts: Vec<String> = items
                    .iter()
                    .map(|e| format!("({})", tla_state_expr(e, field_vars)))
                    .collect();
                parts.join(" \\/ ")
            }
        }
        StateExpr::Implies(lhs, rhs) => format!(
            "(({}) => ({}))",
            tla_state_expr(lhs, field_vars),
            tla_state_expr(rhs, field_vars)
        ),
    }
}

/// Formats a [`FieldNext`] update as a TLA+ next-state predicate over `{var}'`.
fn tla_field_next(
    var: &str,
    is_bool: bool,
    domain: &[String],
    next: &FieldNext,
    field_vars: &BTreeMap<&str, (String, bool)>,
) -> String {
    let dom = || {
        if is_bool {
            "BOOLEAN".to_owned()
        } else {
            tla_string_set(domain)
        }
    };
    match next {
        FieldNext::Set(val) => format!("{var}' = {}", tla_field_val(val, is_bool)),
        FieldNext::Exclude(val) => format!(
            "({var}' \\in {} /\\ {var}' /= {})",
            dom(),
            tla_field_val(val, is_bool)
        ),
        FieldNext::Any => format!("{var}' \\in {}", dom()),
        FieldNext::Among(values) => {
            let values: Vec<String> = (values.iter())
                .map(|val| tla_field_val(val, is_bool))
                .collect();
            format!("{var}' \\in {{{}}}", values.join(", "))
        }
        FieldNext::When {
            branches,
            otherwise,
        } => {
            let mut expr = tla_field_next(var, is_bool, domain, otherwise, field_vars);
            for (cond, branch) in branches.iter().rev() {
                let c = tla_state_expr(cond, field_vars);
                let b = tla_field_next(var, is_bool, domain, branch, field_vars);
                expr = format!("(IF {c} THEN ({b}) ELSE ({expr}))");
            }
            expr
        }
    }
}

/// Emits the conjunct of the action of a case of `spec` that holds where its `guard` does and
/// where the fields change as `updates` say, each a TLA+ predicate with the update it is of. The
/// guard and the updates read one value of each input.
fn emit_tla_guard(
    tla: &mut String,
    spec: &MachineSpec,
    (guard, updates): (Option<&StateExpr>, &[(&FieldNext, String)]),
    field_vars: &BTreeMap<&str, (String, bool)>,
) {
    let mut read = BTreeSet::new();
    if let Some(guard) = guard {
        guard.referenced_inputs(&mut read);
    }
    for (next, _) in updates {
        next.referenced_inputs(&mut read);
    }
    let guard = guard.map(|guard| tla_state_expr(guard, field_vars));
    let said: Vec<String> = match (guard, updates) {
        (None, []) => return,
        (Some(guard), []) => vec![guard],
        (guard, updates) => (guard.into_iter())
            .chain(updates.iter().map(|(_, said)| said.clone()))
            .map(|one| format!("({one})"))
            .collect(),
    };
    let said = said.join(" /\\ ");
    // The world gives each input it reads afresh at the step.
    let chosen: Vec<String> = (spec.inputs.iter())
        .filter(|input| read.contains(&input.name))
        .map(|input| {
            let dom = if input.values == FieldValues::Bool {
                "BOOLEAN".to_owned()
            } else {
                tla_string_set(&input.domain)
            };
            format!("{} \\in {dom}", input_var(&input.name))
        })
        .collect();
    if chosen.is_empty() {
        let _ = writeln!(tla, "  /\\ {said}");
    } else {
        let _ = writeln!(tla, "  /\\ \\E {} : {said}", chosen.join(", "));
    }
}

/// Emits the TLA+2 action definitions for `spec` into `tla`, returning their names.
fn emit_tla_actions(
    tla: &mut String,
    spec: &MachineSpec,
    field_vars: &BTreeMap<&str, (String, bool)>,
) -> Vec<String> {
    let mut action_names = Vec::new();
    let mut seen_names: BTreeSet<String> = BTreeSet::new();
    for (idx, tr) in spec.transitions.iter().enumerate() {
        let base = format!(
            "Step_{}_{}_{}",
            tla_ident(&tr.from),
            tla_ident(&tr.event),
            tla_ident(&tr.to)
        );
        let action = if seen_names.insert(base.clone()) {
            base
        } else {
            format!("{base}_{idx}")
        };
        if !tr.calls.is_empty() {
            let _ = writeln!(tla, "\\* calls: {}", tr.calls.join(", "));
        }
        let _ = writeln!(tla, "{action} ==");
        let _ = writeln!(tla, "  /\\ state = \"{}\"", tr.from);
        let (mut unchanged, mut chosen, mut others) = (Vec::new(), Vec::new(), Vec::new());
        for f in &spec.finite_fields {
            let Some((var, is_bool)) = field_vars.get(f.name.as_str()) else {
                continue;
            };
            match tr.field_updates.get(&f.name) {
                Some(next) => {
                    let said = tla_field_next(var, *is_bool, &f.domain, next, field_vars);
                    let mut read = BTreeSet::new();
                    next.referenced_inputs(&mut read);
                    if read.is_empty() {
                        others.push(said);
                    } else {
                        chosen.push((next, said));
                    }
                }
                None => unchanged.push(var.as_str()),
            }
        }
        emit_tla_guard(tla, spec, (tr.guard_expr.as_ref(), &chosen), field_vars);
        let _ = writeln!(tla, "  /\\ state' = \"{}\"", tr.to);
        let _ = writeln!(tla, "  /\\ last_event' = \"{}\"", tr.event);
        for said in others {
            let _ = writeln!(tla, "  /\\ {said}");
        }
        if !unchanged.is_empty() {
            let _ = writeln!(tla, "  /\\ UNCHANGED <<{}>>", unchanged.join(", "));
        }
        // TLC reads a primed variable only once the action has set it.
        if !spec.within.is_empty() {
            let _ = writeln!(tla, "  /\\ Within'");
        }
        let _ = writeln!(tla);
        action_names.push(action);
    }
    // A run that ends stutters, so TLC does not report its end as a deadlock.
    for (idx, exit) in spec.exits.iter().enumerate() {
        let action = format!(
            "Exit_{}_{}_{idx}",
            tla_ident(&exit.from),
            tla_ident(&exit.event)
        );
        let _ = writeln!(tla, "{action} ==");
        let _ = writeln!(tla, "  /\\ state = \"{}\"", exit.from);
        emit_tla_guard(tla, spec, (exit.guard_expr.as_ref(), &[]), field_vars);
        let _ = writeln!(tla, "  /\\ UNCHANGED vars");
        let _ = writeln!(tla);
        action_names.push(action);
    }
    action_names
}

/// Emits the TLA+ module header, variables, domains, `TypeOK`, the invariants, and `Init`.
fn emit_tla_preamble(
    tla: &mut String,
    module_name: &str,
    source_name: &str,
    spec: &MachineSpec,
    field_vars: &BTreeMap<&str, (String, bool)>,
) {
    let _ = writeln!(tla, "---- MODULE {module_name} ----");
    let _ = writeln!(
        tla,
        "\\* Deterministically lowered from .fair machine `{source_name}`."
    );
    if let Some(comp) = &spec.component {
        let _ = writeln!(tla, "\\* Hosting component: `{comp}`.");
    }
    if let Some(upper) = &spec.refines {
        let _ = writeln!(tla, "\\* Refines: `{upper}`.");
    }
    if !spec.state_fields.is_empty() {
        let _ = writeln!(
            tla,
            "\\* State record fields: {}.",
            spec.state_fields.join(", ")
        );
    }
    let mut all_vars: Vec<String> = vec!["state".to_owned(), "last_event".to_owned()];
    for f in &spec.finite_fields {
        if let Some((var, _)) = field_vars.get(f.name.as_str()) {
            all_vars.push(var.clone());
        }
    }

    let _ = writeln!(tla, "EXTENDS FiniteSets");
    let _ = writeln!(tla);
    let _ = writeln!(tla, "VARIABLES {}", all_vars.join(", "));
    let _ = writeln!(tla, "vars == <<{}>>", all_vars.join(", "));
    let _ = writeln!(tla);
    let _ = writeln!(tla, "States == {}", tla_string_set(&spec.states));
    let _ = writeln!(tla, "TerminalStates == {}", tla_string_set(&spec.terminal));
    let _ = writeln!(tla, "NonTerminalStates == States \\ TerminalStates");
    let events_with_init: Vec<String> = std::iter::once("INIT".to_owned())
        .chain(spec.events.iter().cloned())
        .collect();
    let _ = writeln!(tla, "Events == {}", tla_string_set(&events_with_init));
    let _ = writeln!(tla);
    let _ = writeln!(tla, "TypeOK ==");
    let _ = writeln!(tla, "  /\\ state \\in States");
    let _ = writeln!(tla, "  /\\ last_event \\in Events");
    for f in &spec.finite_fields {
        if let Some((var, is_bool)) = field_vars.get(f.name.as_str()) {
            let dom = if *is_bool {
                "BOOLEAN".to_owned()
            } else {
                tla_string_set(&f.domain)
            };
            let _ = writeln!(tla, "  /\\ {var} \\in {dom}");
        }
    }
    let _ = writeln!(tla);
    if !spec.within.is_empty() {
        let within = StateExpr::And(spec.within.clone());
        let _ = writeln!(tla, "Within == {}", tla_state_expr(&within, field_vars));
        let _ = writeln!(tla);
    }
    let _ = writeln!(tla, "NoInvalidState == state \\in States");
    for inv in &spec.invariants {
        let said = tla_state_expr(&inv.expr(), field_vars);
        let _ = writeln!(tla, "{} == {said}", invariant_name(inv));
    }
    let _ = writeln!(tla);
    let _ = writeln!(tla, "Init ==");
    if spec.initial.is_empty() {
        let _ = writeln!(tla, "  /\\ state \\in States");
    } else {
        let _ = writeln!(tla, "  /\\ state \\in {}", tla_string_set(&spec.initial));
    }
    let _ = writeln!(tla, "  /\\ last_event = \"INIT\"");
    for f in &spec.finite_fields {
        if let Some((var, is_bool)) = field_vars.get(f.name.as_str()) {
            if let Some(def) = &f.default {
                let _ = writeln!(tla, "  /\\ {var} = {}", tla_field_val(def, *is_bool));
            } else {
                let dom = if *is_bool {
                    "BOOLEAN".to_owned()
                } else {
                    tla_string_set(&f.domain)
                };
                let _ = writeln!(tla, "  /\\ {var} \\in {dom}");
            }
        }
    }
    if !spec.within.is_empty() {
        let _ = writeln!(tla, "  /\\ Within");
    }
    // A field with no default starts at any value the rules allow.
    if spec
        .finite_fields
        .iter()
        .any(|field| field.default.is_none())
    {
        for inv in &spec.invariants {
            let _ = writeln!(tla, "  /\\ {}", invariant_name(inv));
        }
    }
    let _ = writeln!(tla);
}

/// The name of `inv` in its TLA+ module.
fn invariant_name(inv: &MachineInvariant) -> String {
    format!("Inv_{}", tla_ident(&inv.name.to_string()))
}

/// Deterministically lowers a single [`MachineSpec`] to TLA+ (`.tla`) and TLC config (`.cfg`).
#[must_use]
pub fn lower_machine(spec: &MachineSpec) -> LoweredMachine {
    lower_as(spec, tla_ident(&spec.name.to_string()))
}

/// Lowers `spec` to the TLA+ module `module_name`.
fn lower_as(spec: &MachineSpec, module_name: String) -> LoweredMachine {
    let source_name = spec.name.to_string();

    let field_vars: BTreeMap<&str, (String, bool)> = spec
        .finite_fields
        .iter()
        .map(|f| {
            (
                f.name.as_str(),
                (
                    format!("f_{}", tla_ident(&f.name)),
                    f.values == FieldValues::Bool,
                ),
            )
        })
        .collect();

    let mut tla = String::new();
    emit_tla_preamble(&mut tla, &module_name, &source_name, spec, &field_vars);

    let action_names = emit_tla_actions(&mut tla, spec, &field_vars);

    // Terminal states stutter cleanly so TLC does not report expected completion as deadlock.
    let _ = writeln!(tla, "Terminate ==");
    let _ = writeln!(tla, "  /\\ state \\in TerminalStates");
    let _ = writeln!(tla, "  /\\ UNCHANGED vars");
    let _ = writeln!(tla);

    let _ = writeln!(tla, "Next ==");
    if action_names.is_empty() {
        let _ = writeln!(tla, "  \\/ Terminate");
    } else {
        for action in &action_names {
            let _ = writeln!(tla, "  \\/ {action}");
        }
        if !spec.terminal.is_empty() {
            let _ = writeln!(tla, "  \\/ Terminate");
        }
    }
    let _ = writeln!(tla);
    let _ = writeln!(tla, "Spec == Init /\\ [][Next]_vars");
    let _ = writeln!(tla, "====");

    let mut cfg = String::new();
    let _ = writeln!(cfg, "SPECIFICATION Spec");
    let _ = writeln!(cfg, "INVARIANT TypeOK");
    let _ = writeln!(cfg, "INVARIANT NoInvalidState");
    for inv in &spec.invariants {
        let _ = writeln!(cfg, "INVARIANT {}", invariant_name(inv));
    }

    LoweredMachine {
        source_name,
        module_name,
        refines: spec.refines.as_ref().map(ToString::to_string),
        state_fields: spec.state_fields.clone(),
        phase_field: spec.phase_field.clone(),
        finite_fields: spec.finite_fields.clone(),
        inputs: spec.inputs.clone(),
        within: spec.within.clone(),
        within_whole: spec.within_whole,
        invariants: spec.invariants.clone(),
        tla,
        cfg,
        states: spec.states.clone(),
        initial: spec.initial.clone(),
        terminal: spec.terminal.clone(),
        events: spec.events.clone(),
        transitions: spec.transitions.clone(),
        exits: spec.exits.clone(),
        stays: spec.stays().cloned().collect(),
        errors: spec.errors().collect(),
    }
}

/// Deterministically lowers every state machine declared in `design`, each to a module of its own name.
#[must_use]
pub fn lower_design(design: &Design) -> Vec<LoweredMachine> {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let machines = design.machines();
    let lowered = machines.iter().map(|spec| {
        let base = tla_ident(&spec.name.to_string());
        let mut module_name = base.clone();
        let mut nth = 1;
        while !taken.insert(module_name.clone()) {
            nth += 1;
            module_name = format!("{base}_{nth}");
        }
        lower_as(spec, module_name)
    });
    lowered.collect()
}

/// A text printed as it is, to a file written whole or to a program's input.
pub(crate) struct RawText<'a>(pub(crate) &'a str);

impl Print for RawText<'_> {
    fn print(&self, to: &mut Printer<'_>) -> std::io::Result<()> {
        to.write_all(self.0.as_bytes())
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
    Disk::make_dir(dir)?;
    let mut written = Vec::with_capacity(lowered.len() * 2);
    for m in lowered {
        let tla_name = format!("{}.tla", m.module_name);
        let cfg_name = format!("{}.cfg", m.module_name);
        dir.join(&tla_name).write_whole(&RawText(&m.tla))?;
        dir.join(&cfg_name).write_whole(&RawText(&m.cfg))?;
        written.push(tla_name);
        written.push(cfg_name);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use fair_form::{Format as _, Whole};
    use fair_os::Scratch;

    use super::*;

    #[test]
    fn two_machines_whose_names_read_alike_get_files_of_their_own() {
        let kinds = fair_lang::Kinds::new(Vec::new()).unwrap();
        let declarations = fair_lang::Declarations::new(kinds, Vec::new()).unwrap();
        let std = fair_lang::Std::load(&declarations).unwrap();
        let text = "# fair\nenum st = a | b\nenum ev = go\nrecord item { state: st }\n\
                    var it: item\nmachine m over it.state on ev initial a terminal b \
                    otherwise refuse\n  a on go → b\n";
        let files = ["jobs/run/m.fair", "jobs_run/m.fair"].map(|path| {
            let text = fair_lang::DesignText::read_bytes(text.as_bytes()).unwrap();
            (fair_base::DesignFile::fair(path.parse().unwrap()), text)
        });
        let design = Design::load(&std, files.into_iter().collect());
        let lowered = lower_design(&design);
        let scratch = Scratch::new().unwrap();
        let written = emit_lowered(scratch.path(), &lowered).unwrap();
        let there = Disk::files_under(scratch.path(), |_| false).unwrap();
        assert_eq!((written.len(), there.len()), (4, 4), "{written:?}");
        for one in &lowered {
            let file = scratch.path().join(format!("{}.tla", one.module_name));
            let Whole(tla) = Disk::read::<Whole>(&file)
                .unwrap()
                .present()
                .unwrap()
                .unwrap();
            assert!(tla.contains(&format!("machine `{}`", one.source_name)));
        }
    }
}
