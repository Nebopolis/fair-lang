//! The attributes check: each attribute against what its type's
//! `via attr` allows, the attribute types in effect on each node against
//! each other, and each value a node's own attribute gives against the
//! one it inherits, which the prover decides.

use crate::codes::AttrsCode;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::oblige::{About, Asked, Describes, Narrows};
use crate::within::Subject;
use fair_base::{Cited, CitedText, DeclaredCode, NodePath};
use fair_names::language::OwnEnum as _;
use fair_sema::model::applied::AttrMisuse;

/// What the attributes check finds, each design name by its path. Every
/// fault of an attribute is an error.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Fault {
    /// A record after `via` that carries no `via attr`.
    NoType { record: NodePath },
    /// An attribute on a node of a kind its type's `on` does not list.
    Place {
        record: NodePath,
        on: CitedText<Cited>,
        allowed: Vec<&'static str>,
    },
    /// An attribute of a type that is not repeatable, written again on
    /// one node.
    Repeated { record: NodePath },
    /// An attribute of a type that the other's `conflicts` names.
    Conflicts {
        record: NodePath,
        with: NodePath,
        from: CitedText<Cited>,
    },
    /// A field of an attribute type in effect that no attribute of it
    /// gives and that has no default.
    Missing { record: NodePath, field: NodePath },
}

impl Found for Fault {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(Fault: fair_deliver::FindingCites {
    Fault::NoType { record } => [cite(record), " is no attribute type: it carries no `via attr`"],
    Fault::Place { record, on, allowed } => [
        "via ", cite(record), " may stand on ", each(allowed, ", ", |kind| [text(kind)]),
        ", not on ", then(on),
    ],
    Fault::Repeated { record } => ["via ", cite(record), " is written twice here, and it is not repeatable"],
    Fault::Conflicts { record, with, from } => [
        "via ", cite(record), " conflicts with via ", cite(with), " from ", then(from),
    ],
    Fault::Missing { record, field } => [
        "via ", cite(record), " in effect here gives ", cite(field), " no value, and it has no default",
    ],
});

/// Each attribute where it stands, and each node's attribute types
/// together.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Each node's own values against those it inherits.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}
