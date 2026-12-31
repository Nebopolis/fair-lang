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
use fair_kept::KeptChecks;
use fair_lang::{
    Declarations, Design, Exports, Finding, Judge, Kinds, LanguageVersion, NoDesign, Notes,
    ProverLimits, Query, Sameness, Std, View,
};
use fair_model::{
    carry_back_observations, covering_traces, load_probes_dir, probe_coverage, run_probe,
    uncovered_reachable, verify_jsonl_trace_file_report, write_jsonl_trace_file,
};
use fair_os::{Disk, Places, WorkingTree};
use serde::Serialize;

use crate::cli::{CheckArgs, Cli, Command, OutputFrom, OutsideArgs};

/// Exit status distinguishing pass, finding failure, and usage/load error.
enum Outcome {
    Pass,
    Fail,
}

/// Top-level CLI error.
struct AppError(String);

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<io::Error> for AppError {
    fn from(err: io::Error) -> Self {
        Self(err.to_string())
    }
}

impl From<fair_lang::Error> for AppError {
    fn from(err: fair_lang::Error) -> Self {
        Self(err.to_string())
    }
}

impl From<NoDesign> for AppError {
    fn from(why: NoDesign) -> Self {
        Self(why.to_string())
    }
}

impl From<fair_base::Unreadable> for AppError {
    fn from(err: fair_base::Unreadable) -> Self {
        Self(err.to_string())
    }
}

impl From<fair_base::Unwritten> for AppError {
    fn from(err: fair_base::Unwritten) -> Self {
        Self(err.to_string())
    }
}

impl From<fair_os::OsError> for AppError {
    fn from(err: fair_os::OsError) -> Self {
        Self(err.to_string())
    }
}

pub(crate) fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(told) => return tell(&told),
    };
    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    // Without a place to keep what a check shows, each asks every goal.
    let kept = KeptChecks::of_user().ok().flatten();
    let ran = run(cli.command, kept, &mut out, &mut err);
    match ran.and_then(|outcome| Ok(out.flush().map(|()| outcome)?)) {
        Ok(Outcome::Pass) => ExitCode::SUCCESS,
        Ok(Outcome::Fail) => ExitCode::from(1),
        Err(why) => {
            let _ = writeln!(err, "error: {why}");
            ExitCode::from(2)
        }
    }
}

/// Prints the help, the version or the fault of a command line that asks for no command.
fn tell(told: &clap::Error) -> ExitCode {
    let printed = told.print().and_then(|()| io::stdout().flush());
    match (printed, u8::try_from(told.exit_code())) {
        (Ok(()), Ok(code)) => ExitCode::from(code),
        _ => ExitCode::from(2),
    }
}

fn load_std() -> Result<Std, AppError> {
    let kinds = Kinds::new(Vec::new()).map_err(|why| AppError(why.to_string()))?;
    let declarations = Declarations::new(kinds, Vec::new())?;
    Ok(Std::load(&declarations)?.deciding_by(fair_os::on_each_core))
}

fn resolve_dir(path: &Path) -> Result<PathBuf, AppError> {
    match Disk::resolved(path)? {
        Some(resolved) => Ok(resolved.to_path_buf()),
        None => Err(NoDesign::missing(&Places::working()?.join(path)).into()),
    }
}

/// How `fair` handles `deliver.<kind>` declarations whose kind is not registered.
#[derive(Clone, Copy)]
enum DeliverableMode {
    AllowUnregistered,
    Strict,
}

impl DeliverableMode {
    const fn from_strict(strict: bool) -> Self {
        if strict {
            Self::Strict
        } else {
            Self::AllowUnregistered
        }
    }
}

/// The design in the folder `dir`, refused where it holds none, so no command answers for a design it did not read.
fn read_design(
    dir: &Path,
    mode: DeliverableMode,
) -> Result<(Design, WorkingTree, PathBuf), AppError> {
    let resolved = resolve_dir(dir)?;
    let std = load_std()?;
    let top = RepoDir::from(&FolderPath::top());
    let tree = WorkingTree::mounted(None, top.clone(), resolved.clone());
    let design = match mode {
        DeliverableMode::Strict => Design::read_in(&std, &tree, &top)?,
        DeliverableMode::AllowUnregistered => {
            Design::read_in_allowing_unregistered(&std, &tree, &top)??
        }
    };
    if let Some(why) = NoDesign::of(&resolved, design.files().paths()) {
        return Err(why.into());
    }
    Ok((design, tree, resolved))
}

/// How many `.fair` files `design` was read from, in words.
fn files_read(design: &Design) -> String {
    format!("{} .fair files", design.files().paths().count())
}

fn prover_limits(work: Option<NonZeroU64>, timeline: Option<NonZeroUsize>) -> ProverLimits {
    let mut limits = ProverLimits::defaults();
    if let Some(work) = work {
        limits = limits.with_work_budget(work);
    }
    if let Some(timeline) = timeline {
        limits = limits.with_timeline_points(timeline);
    }
    limits
}

#[derive(Serialize)]
struct CheckJson<'a> {
    ok: bool,
    files: usize,
    errors: usize,
    warnings: usize,
    notes: usize,
    /// How many functions have no answer shown, as [`fair_lang::Checked::unanswered`] says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    unanswered: Option<usize>,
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
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Note => "note",
        Severity::Expected => "expected",
        Severity::Gap => "gap",
    }
}

/// The designs a command answers from, with each file of them its answer leaves out.
struct Designs {
    left_out: RefCell<BTreeSet<PathBuf>>,
    /// What earlier checks showed, where the user has a place for it.
    kept: Option<KeptChecks>,
}

impl Designs {
    /// The design in `dir`, as [`read_design`] reads it.
    fn load(
        &self,
        dir: &Path,
        mode: DeliverableMode,
    ) -> Result<(Design, WorkingTree, PathBuf), AppError> {
        let (design, tree, resolved) = read_design(dir, mode)?;
        let unread = design.unread().iter();
        let unread = unread.map(|file| resolved.join(file.to_string()));
        self.left_out.borrow_mut().extend(unread);
        Ok((design, tree, resolved))
    }

    /// Names each file left out, and whether there was any.
    fn name_left_out(self, err: &mut dyn Write) -> io::Result<bool> {
        let left_out = self.left_out.into_inner();
        for file in &left_out {
            writeln!(err, "left out, as it does not read: {}", file.display())?;
        }
        Ok(!left_out.is_empty())
    }
}

/// Runs `command`, which may read and add to what earlier checks showed, `kept`.
/// An answer that leaves out a file does not pass.
fn run(
    command: Command,
    kept: Option<KeptChecks>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let left_out = RefCell::default();
    let designs = Designs { left_out, kept };
    let answer = answer(command, &designs, out, err);
    match (designs.name_left_out(err)?, answer?) {
        (false, outcome) => Ok(outcome),
        (true, _) => Ok(Outcome::Fail),
    }
}

fn answer(
    command: Command,
    designs: &Designs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    match command {
        Command::Check(args) => run_check(designs, &args, out, err),
        Command::Fmt { dir, check } => run_fmt(&dir, check, out, err),
        Command::WriteTraces { dir, out: to } => run_write_traces(designs, &dir, &to, out, err),
        Command::Questions {
            dir,
            known,
            std,
            laws,
            judged,
        } => run_questions(
            designs,
            &dir,
            QuestionsOf::asked(known, std, laws, judged),
            out,
        ),
        Command::Obligations { dir } => run_obligations(designs, &dir, out),
        Command::Audit { dir } => run_audit(designs, &dir, out),
        Command::Same { dir, base } => run_same(designs, &dir, &base, out),
        Command::Walk { dir, scope } => run_walk(designs, &dir, scope.as_deref(), out),
        Command::Map { dir, unproved } => run_map(designs, &dir, unproved, out, err),
        Command::Blind { dir, out: to } => run_blind(designs, &dir, &to, out),
        Command::Poke { dir, scope } => run_poke(designs, &dir, scope.as_deref(), out),
        Command::View { view, output, dir } => run_view(designs, &dir, &view, &output, out),
        Command::Reference { topic } => {
            let std = load_std()?;
            let part = std.topic(topic.as_ref())?;
            write!(out, "{}", std.reference(&part))?;
            Ok(Outcome::Pass)
        }
        Command::Costs { dir, region, json } => {
            run_costs(designs, &dir, region.as_deref(), json, out)
        }
        Command::Version => {
            writeln!(
                out,
                "fair {} (language {})",
                env!("CARGO_PKG_VERSION"),
                LanguageVersion::CURRENT
            )?;
            Ok(Outcome::Pass)
        }
        other => run_inspect(other, designs, out, err),
    }
}

fn run_inspect(
    command: Command,
    designs: &Designs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    match command {
        Command::Surface { dir } => {
            let (design, _, _) = designs.load(&dir, DeliverableMode::AllowUnregistered)?;
            write!(out, "{}", design.project_surface())?;
            Ok(Outcome::Pass)
        }
        Command::Show { node, dir } => run_query(designs, &dir, &Query::Show(node), out, err),
        Command::Refs { node, dir } => run_query(designs, &dir, &Query::Refs(node), out, err),
        Command::Interface { folders, view, dir } => {
            run_interface(designs, &dir, &folders, view, out, err)
        }
        Command::Grants { component, dir } => {
            run_query(designs, &dir, &Query::Grants(component), out, err)
        }
        Command::Shape { dir, region, list } => {
            let (design, _, _) = designs.load(&dir, DeliverableMode::AllowUnregistered)?;
            let region = region
                .as_deref()
                .map(|words| design.region(words))
                .transpose()?;
            let answer = design.ask(&Query::Shape { region, list }, &Notes::default())?;
            print_answer(&answer, out, err)
        }
        Command::Untyped { dir, list } => {
            run_query(designs, &dir, &Query::Untyped { list }, out, err)
        }
        Command::Open { dir } => run_query(designs, &dir, &Query::Open, out, err),
        Command::Explain {
            rule,
            dir,
            work_limit,
            timeline_limit,
        } => run_query(
            designs,
            &dir,
            &Query::Explain {
                rule,
                limits: prover_limits(work_limit, timeline_limit),
            },
            out,
            err,
        ),
        Command::Profile {
            filter,
            dir,
            top,
            all,
            undecided,
            min_ms,
            work_limit,
            timeline_limit,
        } => run_query(
            designs,
            &dir,
            &Query::Profile {
                filter,
                top,
                all,
                undecided,
                min_ms,
                limits: prover_limits(work_limit, timeline_limit),
            },
            out,
            err,
        ),
        Command::Render {
            nodes,
            annotated,
            dir,
        } => run_query(
            designs,
            &dir,
            &Query::Render {
                nodes,
                view: if annotated {
                    View::Annotated
                } else {
                    View::Design
                },
            },
            out,
            err,
        ),
        Command::Check { .. }
        | Command::Fmt { .. }
        | Command::WriteTraces { .. }
        | Command::Questions { .. }
        | Command::Obligations { .. }
        | Command::Audit { .. }
        | Command::Same { .. }
        | Command::Poke { .. }
        | Command::Blind { .. }
        | Command::Map { .. }
        | Command::Walk { .. }
        | Command::View { .. }
        | Command::Reference { .. }
        | Command::Costs { .. }
        | Command::Version => unreachable!("handled in run"),
    }
}

fn run_interface(
    designs: &Designs,
    dir: &Path,
    folders: &[String],
    view: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let resolved: Vec<FolderPath> = if folders.is_empty() {
        vec![FolderPath::top()]
    } else {
        folders
            .iter()
            .map(|words| design.folder(words))
            .collect::<Result<_, _>>()?
    };
    let shown = if view { Exports::View } else { Exports::Heads };
    let answer = design.ask(
        &Query::Interface {
            folders: resolved,
            shown,
        },
        &Notes::default(),
    )?;
    print_answer(&answer, out, err)
}

fn run_query(
    designs: &Designs,
    dir: &Path,
    query: &Query,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let answer = design.ask(query, &Notes::default())?;
    print_answer(&answer, out, err)
}

fn print_answer(
    answer: &fair_lang::ReadAnswer,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let text = answer.to_string();
    if !text.is_empty() {
        write!(out, "{text}")?;
        if !text.ends_with('\n') {
            writeln!(out)?;
        }
    }
    for why in answer.unfound() {
        writeln!(err, "{why}")?;
    }
    Ok(if answer.unfound().is_empty() {
        Outcome::Pass
    } else {
        Outcome::Fail
    })
}

/// Makes the check of `design` from what the nearest check of `kept` showed,
/// and keeps there what it shows itself.
fn check_from(kept: &KeptChecks, design: &Design, err: &mut dyn Write) -> io::Result<()> {
    let taken = match kept.nearest(design) {
        Ok(last) => last.map_or(0, |last| design.check_since(&last)),
        Err(why) => {
            writeln!(
                err,
                "every goal is asked, since what is kept does not read: {why}"
            )?;
            0
        }
    };
    if taken > 0 {
        let count = design.ledger().rows().len();
        writeln!(
            err,
            "{taken} of {count} goals stand as an earlier check found (`--fresh` asks every one)"
        )?;
    }
    if let Some(shown) = design.check_shown()
        && let Err(why) = kept.keep(design, &shown)
    {
        writeln!(err, "what this check showed is not kept: {why}")?;
    }
    Ok(())
}

fn run_check(
    designs: &Designs,
    args: &CheckArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let mode = DeliverableMode::from_strict(args.strict_deliverables);
    let (design, _, resolved) = designs.load(&args.dir, mode)?;
    // Before the goals are asked, so what cannot be compared is refused at once.
    let compared = Compared::of(&design, &resolved, &args.outside)?;
    let limits = prover_limits(args.work_limit, args.timeline_limit);
    let checked = if let Some(part) = args.part {
        design.check_part(Vec::new(), limits, part)
    } else {
        let kept = designs.kept.as_ref();
        if let Some(kept) = kept.filter(|_| limits.is_default() && !args.fresh) {
            check_from(kept, &design, err)?;
        }
        design.check_with_limits(Vec::new(), limits)
    };
    let scoped_findings: Vec<Finding>;
    let findings: &[Finding] = match args.scope.as_deref() {
        None | Some(".") => checked.findings(),
        Some(words) => {
            let path = words
                .parse::<fair_base::NodePath>()
                .map_err(|_| AppError(format!("invalid scope path `{words}`")))?;
            scoped_findings = checked.scope(&path)?.findings;
            &scoped_findings
        }
    };

    let count = |severity| {
        let of_it = findings.iter().filter(|f| f.severity() == severity);
        of_it.count()
    };
    let (errors, warnings) = (count(Severity::Error), count(Severity::Warning));
    let notes = count(Severity::Note);
    let ok = errors == 0 && warnings == 0;
    let is_scoped = args.scope.as_deref().is_some_and(|scope| scope != ".");
    let unanswered = checked.unanswered().filter(|_| !is_scoped);

    if args.printed.json {
        let report = CheckJson {
            ok,
            files: checked.files_read(),
            errors,
            warnings,
            notes,
            unanswered,
            unregistered_deliverables: design
                .unregistered_deliverables()
                .iter()
                .map(fair_base::Name::as_str)
                .collect(),
            findings: findings
                .iter()
                .map(|finding| FindingJson {
                    severity: severity_str(finding.severity()),
                    code: finding.key().code.to_string(),
                    at: finding.at().to_string(),
                    message: fair_base::Plainly(finding.text()).to_string(),
                })
                .collect(),
        };
        fair_form::Printout::of(&fair_form::Json(&report))?.write_to(out)?;
        writeln!(out)?;
    } else {
        for finding in findings {
            writeln!(out, "{finding}")?;
        }
        if args.printed.unanswered {
            for row in design.ledger().unanswered() {
                writeln!(out, "unanswered {row}")?;
            }
        }
        writeln!(
            out,
            "summary: {errors} errors, {warnings} warnings, {notes} notes in {}",
            files_read(&design)
        )?;
        // A part says it of none too, since whoever adds the parts up cannot tell silence from none.
        if let Some(count) = unanswered.filter(|count| *count > 0 || args.part.is_some()) {
            writeln!(
                out,
                "unanswered: {} with no body, where no answer is shown to meet all that is stated{}",
                functions(count),
                if args.part.is_some() {
                    ", in this part"
                } else if args.printed.unanswered {
                    ""
                } else {
                    " (`--unanswered` lists them)"
                }
            )?;
        }
    }
    out.write_all(&compared.out)?;
    err.write_all(&compared.err)?;

    Ok(if ok && compared.agrees {
        Outcome::Pass
    } else {
        Outcome::Fail
    })
}

/// `count` functions, in words.
fn functions(count: usize) -> String {
    match count {
        1 => "1 function".to_owned(),
        _ => format!("{count} functions"),
    }
}

/// How a design stands to what is outside it.
struct Compared {
    /// Whether nothing departs from the design, and each thing that was asked was compared.
    agrees: bool,
    /// What it prints on standard output, after the findings of the check.
    out: Vec<u8>,
    /// What it prints on standard error, then.
    err: Vec<u8>,
}

impl Compared {
    /// `design`, read from the folder `dir`, with what `asked` names.
    ///
    /// # Errors
    /// There is nothing to compare, or it does not read.
    fn of(design: &Design, dir: &Path, asked: &OutsideArgs) -> Result<Compared, AppError> {
        let mut compared = Compared {
            agrees: true,
            out: Vec::new(),
            err: Vec::new(),
        };
        let runs_probes = asked.probes || asked.probes_dir.is_some() || asked.write_probes;
        if asked.traces.is_none() && !runs_probes {
            return Ok(compared);
        }
        let (out, err) = (&mut compared.out, &mut compared.err);
        // An error hides what it breaks, so nobody can tell which machines are read whole.
        if !design.errors().is_empty() {
            writeln!(err, "nothing is compared while the design has an error")?;
            compared.agrees = false;
            return Ok(compared);
        }
        if let Some(traces) = &asked.traces {
            let judge = judge_of_machines(design, dir)?;
            compared.agrees &= report_traces(&judge, traces, asked.require_coverage, out, err)?;
        }
        if runs_probes {
            compared.agrees &= run_probes(dir, design, asked, out, err)?;
        }
        Ok(compared)
    }
}

/// What judges the state machines of `design`, read from the folder `dir`.
///
/// # Errors
/// When the design declares no state machine.
fn judge_of_machines<'d>(design: &'d Design, dir: &Path) -> Result<Judge<'d>, AppError> {
    let judge = design.judge(|_| true);
    if judge.machines().len() == 0 {
        return Err(AppError(format!(
            "the design in {} declares no state machine",
            dir.display()
        )));
    }
    Ok(judge)
}

fn run_fmt(
    dir: &Path,
    check: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, tree, _) = read_design(dir, DeliverableMode::AllowUnregistered)?;
    // A design with no ties table has nothing that knows a node by its key.
    let ties = RepoPath::from(&DesignFile::Ties);
    let written = if tree.is_file(&ties)? {
        design.fmt(None)
    } else {
        design.fmt_known(None, &BTreeSet::new())
    };
    let writes = match written {
        Ok(writes) => writes,
        Err(why) => {
            writeln!(err, "{why}")?;
            return Ok(Outcome::Fail);
        }
    };
    if check {
        for file in writes.files().keys() {
            writeln!(out, "{}", dir.join(file.to_string()).display())?;
        }
        if !writes.is_empty() {
            return Ok(Outcome::Fail);
        }
    } else if !writes.is_empty() {
        tree.write_files(&writes.file_writes()?)?;
    }
    writeln!(
        out,
        "read {}, {} {}",
        files_read(&design),
        writes.files().len(),
        if check {
            "files to change"
        } else {
            "files written"
        }
    )?;
    let doubts = design.doubts_after(&writes);
    for doubt in &doubts {
        writeln!(err, "{doubt}")?;
    }
    Ok(if doubts.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Fail
    })
}

fn run_obligations(
    designs: &Designs,
    dir: &Path,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let set = design.derived_obligations(&BTreeSet::new());
    let mut by_kind: BTreeMap<fair_lang::ObligationKind, usize> = BTreeMap::new();
    writeln!(out, "{}", fair_lang::DerivedObligation::COLUMNS)?;
    for statement in &set {
        writeln!(out, "{statement}")?;
        *by_kind.entry(statement.kind).or_insert(0) += 1;
    }
    let counts: Vec<String> = by_kind
        .iter()
        .map(|(kind, count)| format!("{count} {kind}"))
        .collect();
    writeln!(
        out,
        "\nsummary: {} statements ({})",
        set.len(),
        counts.join(", ")
    )?;
    Ok(Outcome::Pass)
}

fn run_audit(designs: &Designs, dir: &Path, out: &mut dyn Write) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let checked = design.check(Vec::new());
    let summary = design.audit(&checked);
    writeln!(out, "{}", summary.rules_said())?;
    writeln!(
        out,
        "machines: {} total ({} transitions)",
        summary.total_machines, summary.total_transitions
    )?;
    if !summary.open_rules.is_empty() {
        writeln!(out, "\nrules not shown:")?;
        for open in &summary.open_rules {
            writeln!(out, "  - {open}")?;
        }
    }
    if !summary.call_rules.is_empty() {
        writeln!(
            out,
            "\nrules of what calls do, which the code alone can show:"
        )?;
        for of_call in &summary.call_rules {
            writeln!(out, "  - {of_call}")?;
        }
    }
    if !summary.assumptions.is_empty() {
        writeln!(out, "\nassumptions:")?;
        for assumption in &summary.assumptions {
            writeln!(out, "  - {assumption}")?;
        }
    }
    if !summary.failed_rules.is_empty() {
        writeln!(out, "\nfailed rules:")?;
        for failed in &summary.failed_rules {
            writeln!(out, "  - {failed}")?;
        }
    }
    Ok(if summary.failed_rules.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Fail
    })
}

fn run_same(
    designs: &Designs,
    dir: &Path,
    base: &Path,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (after, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let (before, _, _) = designs.load(base, DeliverableMode::AllowUnregistered)?;
    let nodes = after.sameness(&before)?;
    for node in &nodes {
        writeln!(out, "{node}")?;
    }
    let of = |is: fn(&Sameness) -> bool| nodes.iter().filter(|node| is(&node.is)).count();
    writeln!(
        out,
        "summary: {} nodes changed: {} same, {} to look at, {} new, {} gone",
        nodes.len(),
        of(Sameness::is_same),
        of(|is| matches!(is, Sameness::Look(_))),
        of(|is| *is == Sameness::New),
        of(|is| *is == Sameness::Gone),
    )?;
    Ok(Outcome::Pass)
}

fn run_walk(
    designs: &Designs,
    dir: &Path,
    scope: Option<&str>,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    // A walk names each node by its key, so new nodes get one here.
    let design = design.keyed_whole(None)?.unwrap_or(design);
    let region = scope.map(|words| design.region(words)).transpose()?;
    writeln!(out, "{}", design.walk_from(region.as_ref()))?;
    Ok(Outcome::Pass)
}

fn run_map(
    designs: &Designs,
    dir: &Path,
    unproved: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    // A map names each node by its key, so new nodes get one here where every file reads.
    let design = design.keyed_whole(None).ok().flatten().unwrap_or(design);
    let checked = if unproved {
        None
    } else {
        if let Some(kept) = &designs.kept {
            check_from(kept, &design, err)?;
        }
        Some(design.check(Vec::new()))
    };
    let map = design.map(checked.as_ref());
    fair_form::Printout::of(&fair_form::Json(&map))?.write_to(out)?;
    writeln!(out)?;
    Ok(Outcome::Pass)
}

fn run_blind(
    designs: &Designs,
    dir: &Path,
    to: &Path,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, resolved) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let whole = Places::working()?.join(to);
    for above in whole.ancestors() {
        if let Some(there) = Disk::resolved(above)? {
            if there.starts_with(&resolved) {
                let why = format!("{} is inside the design", to.display());
                return Err(AppError(why));
            }
            break;
        }
    }
    let blinded = design.blinded()?;
    if Disk::list(to)?.is_some_and(|entries| !entries.is_empty()) {
        return Err(AppError(format!("{} is not empty", to.display())));
    }
    Disk::make_dir(to)?;
    let top = RepoDir::from(&FolderPath::top());
    let tree = WorkingTree::mounted(None, top, Places::working()?.join(to));
    tree.write_files(&blinded.copy.file_writes()?)?;
    for name in &blinded.key {
        writeln!(out, "{name}")?;
    }
    Ok(Outcome::Pass)
}

fn run_poke(
    designs: &Designs,
    dir: &Path,
    scope: Option<&str>,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, resolved) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let region = scope.map(|words| design.region(words)).transpose()?;
    let poking = design.poking(region.as_ref())?;
    if poking.count() == 0 {
        let of = scope.map_or_else(|| "the design".to_owned(), |scope| format!("`{scope}`"));
        return Err(AppError(format!(
            "{of} in {} says nothing that a small change can make say something else",
            resolved.display()
        )));
    }
    let each: Vec<usize> = (0..poking.count()).collect();
    let met = fair_os::side_by_side(&each, fair_os::cores(), |nth| poking.poke(*nth));
    let met: Vec<_> = met.into_iter().collect::<Result<_, _>>()?;
    let report = poking.reported(met.into_iter().flatten().collect());
    writeln!(out, "{report}")?;
    Ok(Outcome::Pass)
}

fn run_view(
    designs: &Designs,
    dir: &Path,
    view: &fair_lang::NodeName,
    output: &OutputFrom,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let rendered = output.read()?;
    let misfits = design.view_output(view, &rendered)?;
    for misfit in &misfits {
        writeln!(out, "{misfit}")?;
    }
    Ok(if misfits.is_empty() {
        Outcome::Pass
    } else {
        Outcome::Fail
    })
}

fn run_costs(
    designs: &Designs,
    dir: &Path,
    region: Option<&str>,
    json: bool,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let region = region.map(|words| design.region(words)).transpose()?;
    let costs = design.costs(region.as_ref());
    if json {
        fair_form::Printout::of(&fair_form::Json(&costs))?.write_to(out)?;
        writeln!(out)?;
    } else {
        writeln!(out, "{costs}")?;
    }
    Ok(Outcome::Pass)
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
        match known {
            Some(each) => QuestionsOf::Known { each, std },
            None if laws => QuestionsOf::Laws,
            None if judged => QuestionsOf::Judged,
            None => QuestionsOf::Goals,
        }
    }
}

/// Prints the questions `of` the design in `dir`.
fn run_questions(
    designs: &Designs,
    dir: &Path,
    of: QuestionsOf,
    out: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, _) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let questions = match of {
        QuestionsOf::Goals => design.questions()?,
        QuestionsOf::Judged => design.judged_questions()?,
        QuestionsOf::Known { each, std } => design.known_questions(std, each),
        QuestionsOf::Laws => design.std_law_questions(),
    };
    fair_form::Json(questions).write_line(out)?;
    Ok(Outcome::Pass)
}

/// Writes traces that together take each transition a run is found to take, and names each other
/// one: passes where there is none.
fn run_write_traces(
    designs: &Designs,
    dir: &Path,
    to: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Outcome, AppError> {
    let (design, _, resolved) = designs.load(dir, DeliverableMode::AllowUnregistered)?;
    let errors = design.errors();
    for error in &errors {
        writeln!(err, "{error}")?;
    }
    if !errors.is_empty() {
        let why = "no trace is written while the design has an error";
        return Err(AppError(why.to_owned()));
    }
    let judge = judge_of_machines(&design, &resolved)?;
    let mut events = Vec::new();
    let mut takes_each = true;
    for (nth, machine) in judge.machines().enumerate() {
        let traces = covering_traces(&judge, nth);
        events.extend(traces.runs.into_iter().flatten());
        for one in &traces.untaken {
            takes_each = false;
            writeln!(err, "{}: no run is found to take `{one}`", machine.name)?;
        }
    }
    write_jsonl_trace_file(to, &events).map_err(AppError)?;
    writeln!(out, "wrote {} events into {}", events.len(), to.display())?;
    Ok(if takes_each {
        Outcome::Pass
    } else {
        Outcome::Fail
    })
}

fn report_traces(
    judge: &Judge<'_>,
    trace_path: &Path,
    require_coverage: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<bool, AppError> {
    let report = verify_jsonl_trace_file_report(judge, trace_path)
        .map_err(|why| AppError(why.to_string()))?;
    if report.events_checked == 0 && report.mismatches.is_empty() {
        return Err(AppError(format!(
            "no trace event in {}",
            trace_path.display()
        )));
    }
    for mismatch in &report.mismatches {
        writeln!(err, "[trace] line {}: {}", mismatch.line, mismatch.message)?;
    }
    for machine in judge.machines() {
        for tr in uncovered_reachable(machine, std::slice::from_ref(&report)) {
            writeln!(
                err,
                "[trace] {}: uncovered reachable transition `{tr}`",
                machine.name
            )?;
        }
    }
    if !report.mismatches.is_empty() {
        let lines: BTreeSet<usize> = report.mismatches.iter().map(|one| one.line).collect();
        writeln!(
            err,
            "[trace] {}: departs from the design on {} lines ({} events). The code, its trace or the design may be what is wrong",
            trace_path.display(),
            lines.len(),
            report.events_checked
        )?;
        return Ok(false);
    }
    let total_s: usize = report.coverage.iter().map(|c| c.total_states).sum();
    let cov_s: usize = report.coverage.iter().map(|c| c.states_covered).sum();
    let total_t: usize = report.coverage.iter().map(|c| c.total_transitions).sum();
    let cov_t: usize = report.coverage.iter().map(|c| c.transitions_covered).sum();
    let verdict = if report.gaps.is_empty() {
        "conformant"
    } else {
        "no mismatch, but not all is checked"
    };
    writeln!(
        out,
        "[trace] {}: {verdict} ({} events, states {cov_s}/{total_s}, transitions {cov_t}/{total_t})",
        trace_path.display(),
        report.events_checked
    )?;
    for gap in &report.gaps {
        writeln!(
            out,
            "[trace] {}: not checked at {} steps: {}",
            gap.machine, gap.steps, gap.reason
        )?;
    }
    let mut ok = true;
    for cov in &report.coverage {
        writeln!(
            out,
            "  {}: states {}/{}, transitions {}/{}",
            cov.machine,
            cov.states_covered,
            cov.total_states,
            cov.transitions_covered,
            cov.total_transitions
        )?;
        if require_coverage && cov.observed() && !cov.is_complete() {
            ok = false;
            for missing in &cov.uncovered_states {
                writeln!(err, "[trace] {}: uncovered state `{missing}`", cov.machine)?;
            }
        }
    }
    Ok(ok)
}

fn run_probes(
    resolved_dir: &Path,
    design: &Design,
    asked: &OutsideArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<bool, AppError> {
    let working_dir = resolved_dir.parent().unwrap_or(resolved_dir);
    let default_dir = working_dir.join("verify/probes");
    let probes_dir = asked.probes_dir.as_deref().unwrap_or(&default_dir);
    let specs = load_probes_dir(probes_dir).map_err(AppError)?;
    if specs.is_empty() {
        return Err(AppError(format!(
            "no probe in {}: it holds no .toml file",
            probes_dir.display()
        )));
    }
    let mut observations = Vec::with_capacity(specs.len());
    let mut ok = true;
    for spec in &specs {
        let obs = run_probe(spec, working_dir);
        writeln!(out, "[probe] {obs}")?;
        if obs.status.is_failure() {
            ok = false;
            writeln!(err, "[probe] failed: {obs}")?;
        }
        observations.push(obs);
    }
    let observed: Vec<String> = design
        .observed_nodes()
        .iter()
        .map(|path| path.word().to_string())
        .collect();
    let cov = probe_coverage(&observed, &observations);
    writeln!(
        out,
        "[probe] grounded {}/{} observed nodes",
        cov.covered.len(),
        cov.total()
    )?;
    if asked.require_coverage && !cov.is_complete() {
        ok = false;
        for node in &cov.uncovered {
            writeln!(err, "[probe] uncovered observed node `{node}`")?;
        }
    }
    if asked.write_probes {
        let (p_rows, s_rows) = carry_back_observations(resolved_dir, &observations)
            .map_err(|why| AppError(why.to_string()))?;
        writeln!(
            out,
            "carried back {p_rows} probe rows and {s_rows} size rows into {}/meta/",
            resolved_dir.display()
        )?;
    }
    Ok(ok)
}

#[cfg(test)]
mod tests;
