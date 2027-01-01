//! The checks of what a component's steps call, which std modules
//! declare: `frames` (std.store), a component `via store.frame` writes no
//! file, dir or log its frame omits; `waits` (std.clock), a component
//! `via clock.responsive` makes no call that waits; and `execs`
//! (std.process), an op made by exec ends its step and its machine. A
//! component's steps are the steps of its machines and the rules whose
//! occasion is an op it serves. And `world` (std.observed): what a fact or
//! an observed value names as the outside is one, and a fact holds from no
//! later version than the outside the design assumes.

use std::collections::BTreeSet;

use crate::codes::{CheckerCode, FramesCode, ProcessCode, SecretsCode, WaitsCode, WorldCode};
use fair_interp::eval::Eval;
use fair_sema::model::declared::kind;
use fair_sema::model::declared::{Any, Declared, SubKind};
use fair_sema::model::value::{ModelNoValue, ModelValue};

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::unread::{Looking, Unread};
use crate::within::Subject;
use fair_base::{Cited, CitedText, DeclaredCode, NodePath};
use fair_syntax::NodeRef;

/// The value the attribute of `record` on `on` gives `field`, none where
/// `on` carries no such attribute.
///
/// # Errors
/// The value does not compute.
fn given<'m>(
    cx: &'m Cx<'_>,
    on: Declared<'m, Any>,
    record: Declared<'_, kind::Record>,
    field: Declared<'m, kind::Field>,
) -> Result<Option<ModelValue<'m>>, ModelNoValue<'m>> {
    let Some(attr) = on.attrs().find(|attr| attr.record() == record) else {
        return Ok(None);
    };
    Eval::over(cx.within()).given(attr, field).map(Some)
}

/// `field` of what `on` carries, as a finding names it.
pub(crate) fn of_on(field: Declared<'_, kind::Field>, on: Declared<'_, Any>) -> CitedText<Cited> {
    CitedText::new()
        .text("`")
        .text(field.name().as_str())
        .text("` of ")
        .cite(on.path())
}

/// The declarations of kind `K` a value names, as a set of them.
fn declared_set<'m, K: SubKind<Any>>(value: Option<&ModelValue<'m>>) -> BTreeSet<Declared<'m, K>> {
    let members = value.and_then(ModelValue::members).unwrap_or_default();
    members
        .into_iter()
        .filter_map(|one| one.declared()?.as_kind::<K>())
        .collect()
}

/// A step of a framed component that writes what its frame omits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct FrameWrite {
    component: NodePath,
    /// What the step calls.
    callee: NodePath,
    /// The place of the store it writes.
    place: NodePath,
}

impl Found for FrameWrite {
    fn code(&self) -> &'static DeclaredCode {
        FramesCode::Writes.declared()
    }
}

fair_base::words!(FrameWrite: fair_deliver::FindingCites {
    FrameWrite { component, callee, place } => [
        cite(component), " writes only what its `store.frame` names, and this step calls ",
        cite(callee), ", which writes ", cite(place),
    ],
});

/// Each step of a component `via store.frame` that writes a file, dir or
/// log its frame omits.
pub(crate) fn frames(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let roles = cx.roles();
    let (frame_mark, writes) = (roles.frame, roles.frame_writes);
    for component in cx.declared::<kind::Component>() {
        if !component.carries(frame_mark) {
            continue;
        }
        let frame = match given(cx, component.any(), frame_mark, writes) {
            Ok(frame) => frame,
            Err(why) => {
                let what = of_on(writes, component.any());
                if let (Some(unread), Some(at)) =
                    (Unread::of(Looking::Frames, what, &why), component.at())
                {
                    out.say((at, Subject::declared(component.any())), &unread);
                }
                continue;
            }
        };
        let allowed: BTreeSet<Declared<'_, kind::Value>> = declared_set(frame.as_ref());
        for (callee, at, writes) in component.component_calls() {
            let Some(places) = writes.places() else {
                continue;
            };
            for place in places {
                let Some(value) = place.store() else {
                    continue;
                };
                if allowed.contains(&value) {
                    continue;
                }
                let found = FrameWrite {
                    component: component.path(),
                    callee: callee.path(),
                    place: value.path(),
                };
                out.say((at, Subject::declared(value)), &found);
            }
        }
    }
}

/// A call a responsive component's step makes that waits.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Blocks {
    component: NodePath,
    /// What the step calls, which waits.
    called: NodePath,
    /// What waits where it is not the callee itself: what it calls at some depth.
    through: Option<NodePath>,
}

impl Found for Blocks {
    fn code(&self) -> &'static DeclaredCode {
        WaitsCode::Blocks.declared()
    }
}

fair_base::words!(Blocks: fair_deliver::FindingCites {
    Blocks { component, called, through } => [
        cite(component), " is responsive, and this step calls ", cite(called), ", which waits",
        each(through, "", |one| [" through ", cite(one)]),
    ],
});

/// Each call a step of a component `via clock.responsive` makes that
/// waits: an op, or an effect `via clock.blocking`, at any depth, unless `process.detached`
/// cuts the call off.
pub(crate) fn waits(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let responsive = cx.roles().responsive;
    for component in cx.declared::<kind::Component>() {
        if !component.carries(responsive) {
            continue;
        }
        for (callee, at, _) in component.component_calls() {
            let wait = callee.waits();
            let Some(waiting) = wait.waiting() else {
                continue;
            };
            let found = Blocks {
                component: component.path(),
                called: callee.path(),
                through: waiting.through().cloned(),
            };
            out.say((at, Subject::declared(callee.declared())), &found);
        }
    }
}

/// A step that makes an op by exec and does not end with it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum ExecStep {
    /// A call follows the op, which is made by exec.
    Followed { op: NodePath },
    /// The step does not end the machine.
    Unended { op: NodePath },
}

impl Found for ExecStep {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            ExecStep::Followed { .. } | ExecStep::Unended { .. } => ProcessCode::Exec.declared(),
        }
    }
}

fair_base::words!(ExecStep: fair_deliver::FindingCites {
    ExecStep::Followed { op } => [cite(op), " is made by exec, so no call can follow it"],
    ExecStep::Unended { op } => [
        cite(op),
        " is made by exec, so the step ends the machine: its target is `exit` or a terminal state",
    ],
});

/// Each step that makes an op `via process.exec` and either calls more
/// after it or does not end its machine.
pub(crate) fn execs(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let exec_mark = cx.roles().exec;
    for model in cx
        .declared::<kind::Machine>()
        .filter_map(|machine| machine.model()?.ok())
    {
        for step in model.steps() {
            let calls: Vec<_> = step.calls().map(|(callee, _, _)| callee).collect();
            let exec = calls.iter().enumerate().find_map(|(nth, callee)| {
                if !callee.makes_step() {
                    return None;
                }
                let op = callee.declared().as_kind::<kind::Op>()?;
                op.carries(exec_mark).then_some((nth, op))
            });
            let Some((nth, op)) = exec else { continue };
            let followed = nth + 1 < calls.len();
            if !followed && step.ends_run() {
                continue;
            }
            let subject = Subject::step(step.named());
            let op = op.path();
            let said = if followed {
                ExecStep::Followed { op }
            } else {
                ExecStep::Unended { op }
            };
            out.say((step.at(), subject), &said);
        }
    }
}

/// What the world check finds of a fact or an observed value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum WorldGap {
    /// What it names as the outside carries no `observed.outside`.
    NotOutside { named: NodePath },
    /// What it names as the outside is an op served by components that
    /// carry no `observed.outside`.
    Served {
        named: NodePath,
        serving: Vec<NodePath>,
    },
    /// A fact that holds from a later version than the outside the design assumes.
    Later {
        of: NodePath,
        since: Version,
        assumed: Version,
    },
    /// An observed value that names its source by both `by` and `of`.
    Both,
    /// A rule that is a fact of the outside and says only what the design defines.
    Own { rule: NodePath },
}

impl Found for WorldGap {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            WorldGap::NotOutside { .. } | WorldGap::Served { .. } => WorldCode::Outside,
            WorldGap::Own { .. } => WorldCode::Own,
            WorldGap::Later { .. } => WorldCode::Version,
            WorldGap::Both => WorldCode::By,
        }
        .declared()
    }
}

fair_base::words!(WorldGap: fair_deliver::FindingCites {
    WorldGap::NotOutside { named } => [
        cite(named), " carries no `observed.outside`, so it is no outside component",
    ],
    WorldGap::Served { named, serving } => [
        cite(named), " is served by ", each(serving, ", ", |one| [cite(one)]),
        ", which carries no `observed.outside`, so it is no outside component",
    ],
    WorldGap::Later { of, since, assumed } => [
        "the fact holds from ", cite(of), " ", text(since), ", and the design assumes ", cite(of),
        " at ", text(assumed),
    ],
    WorldGap::Both => ["`of` names the source, so `by` goes"],
    WorldGap::Own { rule } => [
        cite(rule), " says nothing of what is outside the design: the design defines all it reads, so the check has to prove it. Take `via fact` off the rule",
    ],
});

/// A value the checker read of a form its field's type rules out.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ReadFault {
    field: NodePath,
}

impl Found for ReadFault {
    fn code(&self) -> &'static DeclaredCode {
        CheckerCode::Fault.declared()
    }
}

fair_base::words!(ReadFault: fair_deliver::FindingCites {
    ReadFault { field } => [
        "the checker read a value of ", cite(field), " of a form its type rules out: a fault of the checker's own",
    ],
});

/// A version as the design writes it, read once into its runs of digits and
/// of other characters, without the `.` between them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Version {
    written: Box<str>,
    runs: Vec<Run>,
}

/// One run of a version. Numbers are ordered by their value and come before
/// every other run.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Run {
    /// A number: how many digits it has after its leading zeros, then them.
    Number(usize, Box<str>),
    /// Characters that are no digits.
    Other(Box<str>),
}

impl Version {
    /// The version `text` writes.
    fn read(text: &str) -> Version {
        let mut runs = Vec::new();
        for part in text.split('.') {
            let each = part.chars().collect::<Vec<char>>();
            for run in each.chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit()) {
                let said: String = run.iter().collect();
                runs.push(if run.iter().all(char::is_ascii_digit) {
                    let digits = said.trim_start_matches('0');
                    Run::Number(digits.len(), digits.into())
                } else {
                    Run::Other(said.into())
                });
            }
        }
        Version {
            written: text.into(),
            runs,
        }
    }

    /// Whether it comes after `other`: at the first run in which they differ,
    /// or where it goes on after the other's runs.
    fn is_after(&self, other: &Version) -> bool {
        self.runs > other.runs
    }

    /// The version a value of `field`, a `text?` term, states: a text read as
    /// a version, none for no value, and a fault for any other form.
    fn stated(
        value: &ModelValue<'_>,
        field: Declared<'_, kind::Field>,
    ) -> Result<Option<Version>, ReadFault> {
        match value.raw().optional_text() {
            Some(None) => Ok(None),
            Some(Some(text)) => Ok(Some(Version::read(text))),
            None => Err(ReadFault {
                field: field.path(),
            }),
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.written)
    }
}

/// A record or a field `via secret`: what it is, the component it stays
/// in, and those it is given to.
struct SecretMark<'m> {
    on: Declared<'m, Any>,
    stays: Declared<'m, kind::Component>,
    /// None where it was not read, and no flow is judged.
    to: Option<BTreeSet<Declared<'m, kind::Component>>>,
}

/// What std.secret's check finds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Leak {
    /// A secret a flow carries to a component it does not stay in.
    Carried {
        secret: NodePath,
        stays: NodePath,
        path: CitedText<Cited>,
        to: NodePath,
    },
    /// A secret a flow answers back to a component it does not stay in.
    Answered {
        secret: NodePath,
        stays: NodePath,
        path: CitedText<Cited>,
        to: NodePath,
    },
    /// A secret a log's entry holds.
    Logged {
        secret: NodePath,
        stays: NodePath,
        log: NodePath,
        path: CitedText<Cited>,
    },
}

impl Found for Leak {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Leak::Carried { .. } | Leak::Answered { .. } => SecretsCode::Leak,
            Leak::Logged { .. } => SecretsCode::Logged,
        }
        .declared()
    }
}

fair_base::words!(Leak: fair_deliver::FindingCites {
    Leak::Carried { secret, stays, path, to } => [
        cite(secret), " stays in ", cite(stays), ", and ", then(path), " carries it to ", cite(to),
    ],
    Leak::Answered { secret, stays, path, to } => [
        cite(secret), " stays in ", cite(stays), ", and ", then(path), " answers it to ", cite(to),
    ],
    Leak::Logged { secret, stays, log, path } => [
        cite(secret), " stays in ", cite(stays), ", and the log ", cite(log), " holds it at ",
        then(path),
    ],
});

/// Each flow item that holds a value `via secret` and carries it to a
/// component it does not stay in, and each log whose entry holds one.
pub(crate) fn secrets(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let marked = marked(cx, out);
    if marked.is_empty() {
        return;
    }
    let picks = |member: Declared<'_, Any>| marked.iter().any(|one| one.on == member);
    for line in cx.lines() {
        for held in line.held_marks(&picks) {
            let secrets = marked.iter().filter(|one| one.on == held.member());
            for secret in secrets {
                let to = if held.back() { line.from() } else { line.to() };
                let Some(given) = &secret.to else {
                    continue;
                };
                if secret.stays == to || given.contains(&to) {
                    continue;
                }
                let (secret_path, stays) = (secret.on.path(), secret.stays.path());
                let (path, to) = (held.said(), to.path());
                let found = if held.back() {
                    Leak::Answered {
                        secret: secret_path,
                        stays,
                        path,
                        to,
                    }
                } else {
                    Leak::Carried {
                        secret: secret_path,
                        stays,
                        path,
                        to,
                    }
                };
                out.say((line.at(), Subject::declared(secret.on)), &found);
            }
        }
    }
    let roles = cx.roles();
    let Some(log_record) = cx.model().vocab().log().map(|id| cx.model().handle(id)) else {
        return;
    };
    let log_entry = roles.log_entry;
    for (log, value) in cx.within().declared_values(log_record) {
        let Some(at) = log.at() else {
            continue;
        };
        // Read the entry field from whole or partial records.
        let part = match value {
            Ok(part) => part,
            Err(why) => {
                let what = CitedText::new().text("the log ").cite(log.path());
                if let Some(unread) = Unread::of(Looking::Secrets, what, &why) {
                    out.say((at, Subject::WHOLE), &unread);
                }
                continue;
            }
        };
        if let Some((_, why)) = part.lacking(|field| field == log_entry) {
            let what = of_on(log_entry, log);
            if let Some(unread) = Unread::of(Looking::Secrets, what, &why) {
                out.say((at, Subject::WHOLE), &unread);
            }
        }
        let Some(entry) = part.field(log_entry).and_then(|entry| entry.declared()) else {
            continue;
        };
        for held in entry.held_marks(&picks) {
            for secret in marked.iter().filter(|one| one.on == held.member()) {
                let found = Leak::Logged {
                    secret: secret.on.path(),
                    stays: secret.stays.path(),
                    log: log.path(),
                    path: held.said(),
                };
                out.say((at, Subject::declared(secret.on)), &found);
            }
        }
    }
}

/// Each record and field `via secret` whose component it stays in is read,
/// saying of `out` each value of one that is not.
fn marked<'m>(cx: &'m Cx<'_>, out: &mut Report<'_, '_>) -> Vec<SecretMark<'m>> {
    let roles = cx.roles();
    let (secret, stays_field, to_field) = (roles.secret, roles.secret_stays, roles.secret_to);
    let mut marked = Vec::new();
    for attr in cx.written() {
        let (true, Some(on)) = (attr.record() == secret, attr.on_declared()) else {
            continue;
        };
        let mut unread = |field, why: &ModelNoValue<'_>| {
            if let Some(unread) = Unread::of(Looking::Secrets, of_on(field, on), why) {
                let at = on.at().unwrap_or_else(|| attr.at());
                out.say((at, Subject::declared(on)), &unread);
            }
        };
        let stays = match given(cx, on, secret, stays_field) {
            Ok(stays) => stays,
            Err(why) => {
                unread(stays_field, &why);
                continue;
            }
        };
        let Some(stays) = (stays.as_ref())
            .and_then(ModelValue::declared)
            .and_then(Declared::as_kind::<kind::Component>)
        else {
            continue;
        };
        let to = match given(cx, on, secret, to_field) {
            Ok(to) => Some(declared_set(to.as_ref())),
            Err(why) => {
                unread(to_field, &why);
                None
            }
        };
        marked.push(SecretMark { on, stays, to });
    }
    marked
}

/// Each fact and observed value whose outside is none, and each fact that
/// holds from a later version than the design assumes.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let roles = cx.roles();
    let (fact_of, fact_since) = (roles.fact_of, roles.fact_since);
    let fact = cx.fact_mark();
    let (observed_of, outside_version) = (cx.observed_of(), cx.outside_version());
    let observed_mark = cx.observed_mark();
    let outside_mark = cx.outside_mark();
    let outside = |component: Declared<'_, kind::Component>| {
        outside_mark.is_some_and(|mark| component.carries(mark))
    };
    let mut eval = Eval::over(cx.within());
    for attr in cx.written() {
        let observed = observed_mark == Some(attr.record());
        if !observed && fact != Some(attr.record()) {
            continue;
        }
        if !attr.has_body() {
            continue;
        }
        let Some(of_field) = (if observed { observed_of } else { Some(fact_of) }) else {
            continue;
        };
        // A finding stands on the node that carries the attribute.
        let on = attr.on_declared().and_then(|decl| decl.at());
        let at = (on.unwrap_or_else(|| attr.at()), Subject::WHOLE);
        let mut value = |field, out: &mut Report<'_, '_>| {
            let value = eval.given(attr, field);
            if let (Err(why), Some(on)) = (&value, attr.on_declared())
                && let Some(unread) = Unread::of(Looking::World, of_on(field, on), why)
            {
                out.say(at.clone(), &unread);
            }
            value.ok()
        };
        let Some(named) = value(of_field, out).as_ref().and_then(ModelValue::declared) else {
            continue;
        };
        if !observed
            && let Some(rule) = (attr.on_declared()).and_then(Declared::as_kind::<kind::Rule>)
            && !rule.says_of_outside(outside)
        {
            out.say(at.clone(), &WorldGap::Own { rule: rule.path() });
        }
        if attr.observed_writes_by() {
            out.say(at.clone(), &WorldGap::Both);
        }
        let not_outside = match (
            named.as_kind::<kind::Component>(),
            named.as_kind::<kind::Op>(),
        ) {
            (Some(component), _) if !outside(component) => Some(Vec::new()),
            (_, Some(op)) if observed => {
                let serving: Vec<_> = cx
                    .declared::<kind::Component>()
                    .filter(|one| !outside(*one) && one.serves(op))
                    .collect();
                (!serving.is_empty()).then_some(serving)
            }
            _ => None,
        };
        if let Some(serving) = not_outside {
            let named = named.path();
            let gap = if serving.is_empty() {
                WorldGap::NotOutside { named }
            } else {
                let serving = serving.iter().map(Declared::path).collect();
                WorldGap::Served { named, serving }
            };
            out.say(at.clone(), &gap);
            continue;
        }
        if observed {
            continue;
        }
        let since = value(fact_since, out);
        let since = match since.as_ref().map(|v| Version::stated(v, fact_since)) {
            None | Some(Ok(None)) => continue,
            Some(Ok(Some(since))) => since,
            Some(Err(fault)) => {
                out.say(at, &fault);
                continue;
            }
        };
        let Some(component) = named.as_kind::<kind::Component>() else {
            continue;
        };
        let (Some(version_field), Some(outside)) = (outside_version, outside_mark) else {
            continue;
        };
        later(cx, (component, outside, version_field), since, at, out);
    }
}

/// Says of the fact at `at` that it holds from `since`, where that is later
/// than the version of `component` that its `outside` attribute assumes.
fn later<'m>(
    cx: &'m Cx<'_>,
    (component, outside, version_field): (
        Declared<'m, kind::Component>,
        Declared<'_, kind::Record>,
        Declared<'m, kind::Field>,
    ),
    since: Version,
    at: (NodeRef, Subject),
    out: &mut Report<'_, '_>,
) {
    let assumed = match given(cx, component.any(), outside, version_field) {
        Ok(assumed) => assumed,
        Err(why) => {
            let what = of_on(version_field, component.any());
            if let Some(unread) = Unread::of(Looking::World, what, &why) {
                out.say(at, &unread);
            }
            return;
        }
    };
    match assumed.as_ref().map(|v| Version::stated(v, version_field)) {
        Some(Ok(Some(assumed))) if since.is_after(&assumed) => {
            let of = component.path();
            out.say(at, &WorldGap::Later { of, since, assumed });
        }
        None | Some(Ok(_)) => {}
        Some(Err(fault)) => out.say(at, &fault),
    }
}

/// A project node writing a path owned by an outside component (`world.owns`).
#[derive(Clone, PartialEq, Eq, Debug)]
struct WorldClobber {
    writer: NodePath,
    path: String,
    owner: NodePath,
}

impl Found for WorldClobber {
    fn code(&self) -> &'static DeclaredCode {
        WorldCode::Clobbers.declared()
    }
}

fair_base::words!(WorldClobber: fair_deliver::FindingCites {
    WorldClobber { writer, path, owner } => [
        cite(writer), " writes `", text(path), "`, which outside component ", cite(owner), " owns",
    ],
});

/// Two `must` guarantees in a `world` folder sharing an occasion with no `when` guard.
#[derive(Clone, PartialEq, Eq, Debug)]
struct WorldOverlap {
    rule: NodePath,
    other: NodePath,
    occasion: NodePath,
}

impl Found for WorldOverlap {
    fn code(&self) -> &'static DeclaredCode {
        WorldCode::Overlap.declared()
    }
}

fair_base::words!(WorldOverlap: fair_deliver::FindingCites {
    WorldOverlap { rule, other, occasion } => [
        cite(rule), " and ", cite(other), " are both unguarded `must` guarantees on ",
        cite(occasion), " in a `world` folder",
    ],
});

/// Extracts the string members of a `set[text]` model value.
fn text_set(value: Option<&ModelValue<'_>>) -> Vec<String> {
    let Some(members) = value.and_then(ModelValue::members) else {
        return Vec::new();
    };
    members
        .into_iter()
        .filter_map(|one| one.raw().optional_text().flatten().map(str::to_owned))
        .collect()
}

/// Whether `written` overlaps an owned file or directory prefix `owned`.
fn path_overlaps(written: &str, owned: &str) -> bool {
    if written.is_empty() || owned.is_empty() {
        return false;
    }
    let w = written.trim_start_matches("./");
    let o = owned.trim_start_matches("./");
    // `/` holds every path, and the folder of the repository each path
    // written from it.
    let is_root = |path: &str| !path.is_empty() && path.trim_start_matches('/').is_empty();
    let is_here = |path: &str| path.is_empty() || path == ".";
    if is_root(w) || is_root(o) {
        return true;
    }
    if is_here(w) || is_here(o) {
        return [w, o]
            .iter()
            .all(|path| !path.starts_with(['/', '~']) && !path.starts_with(".."));
    }
    let dir_contains = |dir_with_slash: &str, dir: &str, other: &str| {
        let other_trimmed = other.trim_end_matches('/');
        other_trimmed == dir
            || other.starts_with(dir_with_slash)
            || other.contains(&format!("/{dir}/"))
            || other_trimmed.ends_with(&format!("/{dir}"))
    };
    if let Some(dir) = o.strip_suffix('/')
        && !dir.is_empty()
        && dir_contains(o, dir, w)
    {
        return true;
    }
    if let Some(dir) = w.strip_suffix('/')
        && !dir.is_empty()
        && dir_contains(w, dir, o)
    {
        return true;
    }
    let w_trimmed = w.trim_end_matches('/');
    let o_trimmed = o.trim_end_matches('/');
    w_trimmed == o_trimmed || w_trimmed.ends_with(&format!("/{o_trimmed}"))
}

/// Checks `world.touches` writes against paths owned (`world.owns`) by outside components,
/// and flags unguarded overlapping `must` guarantees in `world` folders.
pub(crate) fn ownership(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    check_clobbers(cx, out);
    check_overlap(cx, out);
}

fn check_clobbers(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let roles = cx.roles();
    let outside_mark = cx.outside_mark();
    let mut owned_paths: Vec<(Declared<'_, kind::Component>, String)> = Vec::new();

    for component in cx.every::<kind::Component>() {
        if !outside_mark.is_some_and(|mark| component.carries(mark)) {
            continue;
        }
        if !component.carries(roles.world_owns) {
            continue;
        }
        let val = match given(cx, component.any(), roles.world_owns, roles.owns_paths) {
            Ok(val) => val,
            Err(why) => {
                let what = of_on(roles.owns_paths, component.any());
                if let (Some(unread), Some(at)) =
                    (Unread::of(Looking::World, what, &why), component.at())
                {
                    out.say((at, Subject::declared(component.any())), &unread);
                }
                continue;
            }
        };
        for path in text_set(val.as_ref()) {
            owned_paths.push((component, path));
        }
    }

    if owned_paths.is_empty() {
        return;
    }

    let mut eval = Eval::over(cx.within());
    for attr in cx.written() {
        if attr.record() != roles.world_writes {
            continue;
        }
        let Some(on) = attr.on_declared() else {
            continue;
        };
        let at = on.at().unwrap_or_else(|| attr.at());
        let val = match eval.given(attr, roles.writes_paths) {
            Ok(val) => val,
            Err(why) => {
                let what = of_on(roles.writes_paths, on);
                if let Some(unread) = Unread::of(Looking::World, what, &why) {
                    out.say((at, Subject::declared(on)), &unread);
                }
                continue;
            }
        };
        for written in text_set(Some(&val)) {
            for (owner, owned) in &owned_paths {
                if on == owner.any() {
                    continue;
                }
                if path_overlaps(&written, owned) {
                    out.say(
                        (at, Subject::declared(owner.any())),
                        &WorldClobber {
                            writer: on.path(),
                            path: written.clone(),
                            owner: owner.path(),
                        },
                    );
                }
            }
        }
    }
}

fn check_overlap(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    use std::collections::BTreeMap;

    let mut by_occasion: BTreeMap<Declared<'_, Any>, Vec<Declared<'_, kind::Rule>>> =
        BTreeMap::new();
    for rule in cx.declared::<kind::Rule>() {
        if crate::levels::module_level(cx, rule.module()) != crate::items::DesignLevel::World {
            continue;
        }
        if !rule.is_must() {
            continue;
        }
        for occasion in rule.unguarded_events() {
            by_occasion.entry(occasion).or_default().push(rule);
        }
    }

    for (occasion, rules) in by_occasion {
        if rules.len() < 2 {
            continue;
        }
        let first = rules[0];
        for &other in &rules[1..] {
            let Some(at) = other.at() else {
                continue;
            };
            out.say(
                (at, Subject::declared(occasion)),
                &WorldOverlap {
                    rule: first.path(),
                    other: other.path(),
                    occasion: occasion.path(),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Version, path_overlaps};

    #[test]
    fn the_root_and_the_folder_of_the_repository_own_what_lies_in_them() {
        assert!(path_overlaps("src/lib.rs", "/"));
        assert!(path_overlaps("/etc/hosts", "/"));
        assert!(path_overlaps("src/lib.rs", "./"));
        assert!(path_overlaps("./", "src/lib.rs"));
        for outside in ["/etc/hosts", "~/.config", "../other/lib.rs"] {
            assert!(!path_overlaps(outside, "./"), "{outside}");
        }
        assert!(!path_overlaps("src/lib.rs", ""));
    }

    #[test]
    fn versions_are_ordered_by_the_value_of_each_run_of_digits() {
        let ordered = [
            "1",
            "1.0",
            "1.0a",
            "1.2",
            "1.2b",
            "1.10",
            "1.010.1",
            "2.9b",
            "2.10",
            "v2",
            "v10",
            "v18446744073709551616",
        ];
        for (at, earlier) in ordered.iter().enumerate() {
            for (after, later) in ordered.iter().enumerate() {
                let says = Version::read(later).is_after(&Version::read(earlier));
                assert_eq!(says, after > at, "{later} after {earlier}");
            }
        }
        assert!(!Version::read("1.02").is_after(&Version::read("1.2")));
    }

    #[test]
    fn path_overlaps_handles_written_directory_containing_owned_file() {
        assert!(path_overlaps(".git/", ".git/HEAD"));
        assert!(path_overlaps(".git/HEAD", ".git/"));
        assert!(path_overlaps(".git/", "a/.git/HEAD"));
        assert!(!path_overlaps("a/.git/", ".git/HEAD"));
        assert!(!path_overlaps("docs/", "src/lib.rs"));
    }
}
