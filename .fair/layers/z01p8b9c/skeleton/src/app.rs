//! Command execution for `fair`, under the full workspace disallowed-item gate.

#![forbid(unsafe_code, clippy::disallowed_methods, clippy::disallowed_types)]

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::{self, Write};
use std::num::{NonZeroU64, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser as _;
use fair_base::{
    DesignFile, Files as _, FilesWrite as _, FolderPath, RepoDir, RepoPath, Severity, Word as _,
};
use fair_lang::{
    Declarations, Design, Exports, Finding, Kinds, LanguageVersion, NoDesign, Notes, ProverLimits,
    Query, Sameness, Std, View,
};
use fair_model::{
    BuiltinChecker, CheckOutcome, Found, LoweredMachine, ModelChecker as _, ProductOutcome, Stands,
    TlcChecker, Z3, carry_back_observations, check_design, check_interacting_products,
    covering_traces, emit_lowered, load_probes_dir, probe_coverage, run_probe, uncovered_reachable,
    verify_jsonl_trace_file_report, write_jsonl_trace_file,
};
use fair_os::{Disk, Places, WorkingTree};
use serde::Serialize;

use crate::cli::{Cli, Command, OutputFrom};

/// Exit status distinguishing pass, finding failure, and usage/load error.
enum Outcome {
    Pass,
    Fail,
}

/// Top-level CLI error.
struct AppError(String);

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl From<io::Error> for AppError {
    fn from(err: io::Error) -> Self {
        todo!()
    }
}

impl From<fair_lang::Error> for AppError {
    fn from(err: fair_lang::Error) -> Self {
        todo!()
    }
}

impl From<NoDesign> for AppError {
    fn from(why: NoDesign) -> Self {
        todo!()
    }
}

impl From<fair_base::Unreadable> for AppError {
    fn from(err: fair_base::Unreadable) -> Self {
        todo!()
    }
}

impl From<fair_base::Unwritten> for AppError {
    fn from(err: fair_base::Unwritten) -> Self {
        todo!()
    }
}

impl From<fair_os::OsError> for AppError {
    fn from(err: fair_os::OsError) -> Self {
        todo!()
    }
}

pub(crate) fn main() -> ExitCode {
    todo!()
}

/// Prints the help, the version or the fault of a command line that asks for no command.
fn tell(told: &clap::Error) -> ExitCode {
    todo!()
}

fn load_std() -> Result<Std, AppError> {
    todo!()
}

fn resolve_dir(path: &Path) -> Result<PathBuf, AppError> {
    todo!()
}

/// How `fair` handles `deliver.<kind>` declarations whose kind is not registered.
#[derive(Clone, Copy)]
enum DeliverableMode {
    AllowUnregistered,
    Strict,
}

impl DeliverableMode {
    const fn from_strict(strict: bool) -> Self {
        todo!()
    }
}

/// The design in the folder `dir`, refused where it holds none, so no command answers for a design it did not read.
fn read_design(
    dir: &Path,
    mode: DeliverableMode,
) -> Result<(Design, WorkingTree, PathBuf), AppError> {
    todo!()
}

/// How many `.fair` files `design` was read from, in words.
fn files_read(design: &Design) -> String {
    todo!()
}

fn prover_limits(work: Option<NonZeroU64>, timeline: Option<NonZeroUsize>) -> ProverLimits {
    todo!()
}

#[derive(Serialize)]
struct CheckJson<'a> {
    ok: bool,
    files: usize,
    errors: usize,
    warnings: usize,
    notes: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unregistered_deliverables: Vec<&'a str>,
    findings: Vec<FindingJson>,
}

#[derive(Serialize)]
struct FindingJson {
    severity: &'static str,
    code: String,
    at: String,
    message: String,
}

fn severity_str(severity: Severity) -> &'static str {
    todo!()
}

/// The designs a command answers from, with each file of them its answer leaves out.
#[derive(Default)]
struct Designs(RefCell<BTreeSet<PathBuf>>);

impl Designs {
    /// The design in `dir`, as [`read_design`] reads it.
    fn load(
        &self,
        dir: &Path,
        mode: DeliverableMode,
    ) -> Result<(Design, WorkingTree, PathBuf), AppError> {
        todo!()
    }

    /// Names each file left out, and whether there was any.
    fn name_left_out(self, err: &mut dyn Write) -> io::Result<bool> {
        todo!()
    }
}

/// Runs `command`. An answer that leaves out a file does not pass.
fn run(command: Command, out: &mut dyn Write, err: &mut dyn Write) -> Result<Outcome, AppError> {
    todo!()
}

fn answer(
    command: Command,
    designs: &Designs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_inspect(
    command: Command,
    designs: &Designs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_interface(
    designs: &Designs,
    dir: &Path,
    folders: &[String],
    view: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_query(
    designs: &Designs,
    dir: &Path,
    query: &Query,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn print_answer(
    answer: &fair_lang::ReadAnswer,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_check(
    designs: &Designs,
    dir: &Path,
    scope: Option<&str>,
    json: bool,
    limits: ProverLimits,
    mode: DeliverableMode,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_fmt(
    dir: &Path,
    check: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_obligations(
    designs: &Designs,
    dir: &Path,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_audit(designs: &Designs, dir: &Path, out: &mut dyn Write) -> Result<Outcome, AppError> {
    todo!()
}

fn run_same(
    designs: &Designs,
    dir: &Path,
    base: &Path,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_walk(
    designs: &Designs,
    dir: &Path,
    scope: Option<&str>,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_blind(
    designs: &Designs,
    dir: &Path,
    to: &Path,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

/// How many cores this process may use. Each may run as two.
fn cores() -> NonZeroUsize {
    todo!()
}

fn run_poke(
    designs: &Designs,
    dir: &Path,
    scope: Option<&str>,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_view(
    designs: &Designs,
    dir: &Path,
    view: &fair_lang::NodeName,
    output: &OutputFrom,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

struct ProbeArgs<'a> {
    dir: Option<&'a Path>,
    write: bool,
}

struct VerifyArgs<'a> {
    emit: Option<&'a Path>,
    traces: Option<&'a Path>,
    witnesses: Option<&'a Path>,
    require_coverage: bool,
    product: bool,
    tlc: bool,
    z3: Option<Z3>,
    probes: Option<ProbeArgs<'a>>,
    deliverables: DeliverableMode,
}

fn run_verify(
    designs: &Designs,
    dir: &Path,
    args: &VerifyArgs<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

fn run_costs(
    designs: &Designs,
    dir: &Path,
    region: Option<&str>,
    json: bool,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

/// Which questions of a design are printed.
#[derive(Clone, Copy)]
enum QuestionsOf {
    /// What its goals ask.
    Goals,
    /// That, each with what the checker decides of it.
    Judged,
    /// What up to `each` calls of each function give, std's too where `std`.
    Known { each: usize, std: bool },
    /// The laws of std.
    Laws,
}

impl QuestionsOf {
    /// What the options of the command ask for.
    fn asked(known: Option<usize>, std: bool, laws: bool, judged: bool) -> QuestionsOf {
        todo!()
    }
}

/// Prints the questions `of` the design in `dir`.
fn run_questions(
    designs: &Designs,
    dir: &Path,
    of: QuestionsOf,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    todo!()
}

/// Reports how Z3 answers each goal the checker was asked, against what the
/// checker decided: whether none contradicts it, and how many scripts it kept.
fn report_crossed(
    design: &Design,
    z3: Z3,
    keep: Option<&Path>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(bool, usize), AppError> {
    todo!()
}

/// Reports what `backend` found of `machine`, and whether it passed. A backend that did not run
/// found nothing, so its machine is a fault.
fn report_machine(
    backend: &str,
    machine: &LoweredMachine,
    outcome: &CheckOutcome,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<bool, AppError> {
    todo!()
}

fn report_products(
    lowered: &[LoweredMachine],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<bool> {
    todo!()
}

fn report_traces(
    lowered: &[LoweredMachine],
    trace_path: &Path,
    require_coverage: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<bool, AppError> {
    todo!()
}

fn run_probes(
    resolved_dir: &Path,
    design: &Design,
    probes: &ProbeArgs<'_>,
    require_coverage: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<bool, AppError> {
    todo!()
}

#[cfg(test)]
mod tests;
