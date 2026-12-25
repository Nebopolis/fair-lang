//! The flows check: what the data flow's tables say of each flow, each
//! send and op call, and each machine's events. Every question it asks
//! is decided by the tables, so it asks the prover nothing.

use crate::codes::FlowsCode;
use fair_base::{DeclaredCode, NodePath};

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::flow::NotTaken;
use fair_sema::model::lines::{LineRef, SentRef, Unraised};

/// What the flows check finds, each design name by its path.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Gap {
    /// An op or sent item a flow carries to a receiver that takes it in no
    /// transition, rule or machine.
    Refused {
        item: NodePath,
        to: NodePath,
        refusal: NotTaken,
    },
    /// A `send` no flow from this component carries.
    Uncarried { from: NodePath },
    /// An event a flow carries that no `send` of its sender raises.
    Unraised { from: NodePath, item: NodePath },
    /// An event a flow carries from a component that has no machine and is
    /// not the outside, where nothing sends, times or observes it.
    Unsent { from: NodePath, item: NodePath },
    /// An observed event a flow carries from a component other than the
    /// outside.
    NotOutside { from: NodePath, item: NodePath },
    /// An event of a machine that nothing brings.
    Unbrought { event: NodePath },
    /// An op this component calls, and does not serve, that no flow from
    /// it carries.
    Unrouted { from: NodePath },
    /// An op called that no component serves and no flow carries.
    Unowned { op: NodePath },
    /// A send or a call of an op a flow carries that a writing definition
    /// makes and no rule of its op names.
    Unnamed { definition: NodePath, op: NodePath },
}

impl Found for Gap {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(Gap: fair_deliver::FindingCites {
    Gap::Refused { item, to, .. } => [
        cite(item), " flows to ", cite(to), ", which takes it in no transition, rule or machine",
    ],
    Gap::Uncarried { from } => [cite(from), " sends this, and no flow from ", cite(from), " carries it"],
    Gap::Unraised { from, item } => [
        "no `send` of ", cite(from), " raises ", cite(item), ", which this flow carries",
    ],
    Gap::Unsent { from, item } => [
        cite(from), " has no machine and is not the outside, and nothing sends, times or observes ",
        cite(item), ", which its flow carries",
    ],
    Gap::NotOutside { from, item } => [
        cite(item), " is `via observed`, so the world raises it, but ", cite(from), " is not the outside",
    ],
    Gap::Unbrought { event } => [
        "nothing brings ", cite(event),
        ": no flow from the outside, send or timer raises it, and it carries no `via observed`",
    ],
    Gap::Unrouted { from } => [cite(from), " calls this op, which no flow from it carries"],
    Gap::Unowned { op } => [
        "no flow carries ", cite(op), ", no transition takes it and no rule has it as its occasion",
    ],
    Gap::Unnamed { definition, op } => [
        cite(definition), " makes this, and no rule of ", cite(op),
        " names it, so a step that calls the op through its interface is not told of it",
    ],
});

/// Each flow's items against its two ends, each send and op call against
/// the flows from its component, and each machine's events against what
/// brings them.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Each send and call of an op a flow carries that a writing definition makes and no rule
/// of its op names.
fn unnamed(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// The events `flow` carries that no send of its sender raises.
fn raised(_cx: &Cx<'_>, flow: LineRef<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Each send no flow from its component carries, and each op call that no
/// component serves or no flow from its component carries.
fn sent(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// The findings of a send of `items` that leaves its component.
fn sent_items(sent: SentRef<'_>, items: &[Declared<'_, kind::Item>], out: &mut Report<'_, '_>) {
    todo!()
}

/// The findings of a call of `op` that leaves its component.
fn called(cx: &Cx<'_>, sent: SentRef<'_>, op: Declared<'_, kind::Op>, out: &mut Report<'_, '_>) {
    todo!()
}
