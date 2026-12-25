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
    todo!()
}

/// `field` of what `on` carries, as a finding names it.
pub(crate) fn of_on(field: Declared<'_, kind::Field>, on: Declared<'_, Any>) -> CitedText<Cited> {
    todo!()
}

/// The declarations of kind `K` a value names, as a set of them.
fn declared_set<'m, K: SubKind<Any>>(value: Option<&ModelValue<'m>>) -> BTreeSet<Declared<'m, K>> {
    todo!()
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
        todo!()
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
    todo!()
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
        todo!()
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
    todo!()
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
        todo!()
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
    todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Whether it comes after `other`: at the first run in which they differ,
    /// or where it goes on after the other's runs.
    fn is_after(&self, other: &Version) -> bool {
        todo!()
    }

    /// The version a value of `field`, a `text?` term, states: a text read as
    /// a version, none for no value, and a fault for any other form.
    fn stated(
        value: &ModelValue<'_>,
        field: Declared<'_, kind::Field>,
    ) -> Result<Option<Version>, ReadFault> {
        todo!()
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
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
        todo!()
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
    todo!()
}

/// Each record and field `via secret` whose component it stays in is read,
/// saying of `out` each value of one that is not.
fn marked<'m>(cx: &'m Cx<'_>, out: &mut Report<'_, '_>) -> Vec<SecretMark<'m>> {
    todo!()
}

/// Each fact and observed value whose outside is none, and each fact that
/// holds from a later version than the design assumes.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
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
    todo!()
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
        todo!()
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
        todo!()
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
    todo!()
}

/// Whether `written` overlaps an owned file or directory prefix `owned`.
fn path_overlaps(written: &str, owned: &str) -> bool {
    todo!()
}

/// Checks `world.touches` writes against paths owned (`world.owns`) by outside components,
/// and flags unguarded overlapping `must` guarantees in `world` folders.
pub(crate) fn ownership(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

fn check_clobbers(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

fn check_overlap(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::{Version, path_overlaps};

    #[test]
    fn the_root_and_the_folder_of_the_repository_own_what_lies_in_them() {
        todo!()
    }

    #[test]
    fn versions_are_ordered_by_the_value_of_each_run_of_digits() {
        todo!()
    }

    #[test]
    fn path_overlaps_handles_written_directory_containing_owned_file() {
        todo!()
    }
}
