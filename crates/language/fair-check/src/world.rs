//! The checks of what a component's steps call, which std modules
//! declare: `frames` (std.store), a component `via store.frame` writes no
//! file, dir or log its frame omits; `waits` (std.clock), a component
//! `via clock.responsive` makes no call that waits; and `execs`
//! (std.process), an op made by exec ends its step and its machine. A
//! component's steps are the steps of its machines and the rules whose
//! occasion is an op it serves. And `world` (std.observed): what a fact or
//! an observed value names as the outside is one, and a fact holds from no
//! later version than the outside the design assumes.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::codes::{CheckerCode, FramesCode, ProcessCode, SecretsCode, WaitsCode, WorldCode};
use fair_interp::eval::Eval;
use fair_sema::model::declared::kind;
use fair_sema::model::declared::{Any, Declared, SubKind};
use fair_sema::model::value::ModelValue;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;
use fair_base::{Cited, CitedText, DeclaredCode, NodePath};

/// The value the attribute of `record` on `on` gives `field`.
fn given<'m>(
    cx: &'m Cx<'_>,
    on: Declared<'m, Any>,
    record: Declared<'_, kind::Record>,
    field: Declared<'m, kind::Field>,
) -> Option<ModelValue<'m>> {
    let attr = on.attrs().find(|attr| attr.record() == record)?;
    Eval::over(cx.within()).given(attr, field).ok()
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
        let frame = given(cx, component.any(), frame_mark, writes);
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
}

impl Found for WorldGap {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            WorldGap::NotOutside { .. } | WorldGap::Served { .. } => WorldCode::Outside,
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

/// A version as the design writes it, read once into its parts: the parts
/// parted by `.`, ordered part by part, a number by its value, and a
/// version that goes on after another's parts after it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Version(Vec<VersionPart>);

/// One part of a version: its text, and its value where it is a number.
#[derive(Clone, Debug)]
struct VersionPart {
    text: Box<str>,
    number: Option<u64>,
}

impl Version {
    /// The version `text` writes.
    fn read(text: &str) -> Version {
        let part = |text: &str| VersionPart {
            text: text.into(),
            number: text.parse().ok(),
        };
        Version(text.split('.').map(part).collect())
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
        let texts: Vec<&str> = self.0.iter().map(|part| &*part.text).collect();
        f.write_str(&texts.join("."))
    }
}

impl Ord for VersionPart {
    fn cmp(&self, other: &VersionPart) -> Ordering {
        match (self.number, other.number) {
            (Some(mine), Some(theirs)) => mine.cmp(&theirs),
            _ => self.text.cmp(&other.text),
        }
    }
}

impl PartialOrd for VersionPart {
    fn partial_cmp(&self, other: &VersionPart) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for VersionPart {
    fn eq(&self, other: &VersionPart) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for VersionPart {}

/// A record or a field `via secret`: what it is, the component it stays
/// in, and those it is given to.
struct SecretMark<'m> {
    on: Declared<'m, Any>,
    stays: Declared<'m, kind::Component>,
    to: BTreeSet<Declared<'m, kind::Component>>,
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
    let marked = marked(cx);
    if marked.is_empty() {
        return;
    }
    let picks = |member: Declared<'_, Any>| marked.iter().any(|one| one.on == member);
    for line in cx.lines() {
        for held in line.held_marks(&picks) {
            let secrets = marked.iter().filter(|one| one.on == held.member());
            for secret in secrets {
                let to = if held.back() { line.from() } else { line.to() };
                if secret.stays == to || secret.to.contains(&to) {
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
    let (log_record, log_entry) = (roles.log, roles.log_entry);
    for (log, value) in cx.within().declared_values(log_record) {
        // Read the entry field from whole or partial records; if the declaration
        // or its entry field failed to evaluate, that fault is already reported
        // on the declaration itself.
        let Ok(part) = value else {
            continue;
        };
        let Some(entry) = part.field(log_entry).and_then(|entry| entry.declared()) else {
            continue;
        };
        let Some(at) = log.at() else {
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

/// Each record and field `via secret`.
fn marked<'m>(cx: &'m Cx<'_>) -> Vec<SecretMark<'m>> {
    let roles = cx.roles();
    let (secret, stays_field, to_field) = (roles.secret, roles.secret_stays, roles.secret_to);
    let mut marked = Vec::new();
    for attr in cx.written() {
        let (true, Some(on)) = (attr.record() == secret, attr.on_declared()) else {
            continue;
        };
        let stays = given(cx, on, secret, stays_field);
        let Some(stays) = (stays.as_ref())
            .and_then(ModelValue::declared)
            .and_then(Declared::as_kind::<kind::Component>)
        else {
            continue;
        };
        let to = given(cx, on, secret, to_field);
        marked.push(SecretMark {
            on,
            stays,
            to: declared_set(to.as_ref()),
        });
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
        let mut value = |field| eval.given(attr, field).ok();
        let Some(of_field) = (if observed { observed_of } else { Some(fact_of) }) else {
            continue;
        };
        let Some(named) = value(of_field).as_ref().and_then(ModelValue::declared) else {
            continue;
        };
        // A finding stands on the node that carries the attribute.
        let on = attr.on_declared().and_then(|decl| decl.at());
        let at = (on.unwrap_or_else(|| attr.at()), Subject::WHOLE);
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
        let since = value(fact_since).filter(|_| !observed);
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
        let Some(version_field) = outside_version else {
            continue;
        };
        let assumed =
            outside_mark.and_then(|outside| given(cx, component.any(), outside, version_field));
        let assumed = match assumed.as_ref().map(|v| Version::stated(v, version_field)) {
            None | Some(Ok(None)) => continue,
            Some(Ok(Some(assumed))) => assumed,
            Some(Err(fault)) => {
                out.say(at, &fault);
                continue;
            }
        };
        if since > assumed {
            let of = component.path();
            out.say(at, &WorldGap::Later { of, since, assumed });
        }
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
    let w = written.trim_start_matches("./");
    let o = owned.trim_start_matches("./");
    if o.is_empty() || w.is_empty() {
        return false;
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
        let val = given(cx, component.any(), roles.world_owns, roles.owns_paths);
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
        let Ok(val) = eval.given(attr, roles.writes_paths) else {
            continue;
        };
        let at = on.at().unwrap_or_else(|| attr.at());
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
    use super::path_overlaps;

    #[test]
    fn path_overlaps_handles_written_directory_containing_owned_file() {
        assert!(path_overlaps(".git/", ".git/HEAD"));
        assert!(path_overlaps(".git/HEAD", ".git/"));
        assert!(path_overlaps(".git/", "a/.git/HEAD"));
        assert!(!path_overlaps("a/.git/", ".git/HEAD"));
        assert!(!path_overlaps("docs/", "src/lib.rs"));
    }
}
