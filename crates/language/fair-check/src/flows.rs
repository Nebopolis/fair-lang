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
        match self {
            Gap::Refused { refusal, .. } => match refusal {
                NotTaken::Unserved => FlowsCode::Unserved,
                NotTaken::Untaken => FlowsCode::Untaken,
            },
            Gap::Uncarried { .. } => FlowsCode::Uncarried,
            Gap::Unraised { .. } | Gap::NotOutside { .. } => FlowsCode::Unraised,
            Gap::Unsent { .. } => FlowsCode::Unsent,
            Gap::Unbrought { .. } => FlowsCode::Unbrought,
            Gap::Unrouted { .. } => FlowsCode::Unrouted,
            Gap::Unowned { .. } => FlowsCode::Unowned,
            Gap::Unnamed { .. } => FlowsCode::Unnamed,
        }
        .declared()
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
    for flow in cx.lines() {
        for (carried_at, item, refusal) in flow.refused() {
            let at = (flow.at(), Subject::node(carried_at));
            let said = Gap::Refused {
                item: item.path(),
                to: flow.to().path(),
                refusal,
            };
            out.say(at, &said);
        }
        raised(cx, flow, out);
    }
    sent(cx, out);
    unnamed(cx, out);
    let waits = cx.within().waits();
    for machine in cx.declared::<kind::Machine>() {
        let Some(at) = machine.at() else {
            continue;
        };
        for event in machine.unbrought(waits) {
            let event_path = event.path();
            out.say(
                (at, Subject::declared(event)),
                &Gap::Unbrought { event: event_path },
            );
        }
    }
}

/// Each send and call of an op a flow carries that a writing definition makes and no rule
/// of its op names.
fn unnamed(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for definition in cx.declared::<kind::Answer>() {
        let Some(op) = definition.op() else {
            continue;
        };
        for at in definition.unnamed() {
            let said = Gap::Unnamed {
                definition: definition.path(),
                op: op.path(),
            };
            out.say((at, Subject::declared(definition)), &said);
        }
    }
}

/// The events `flow` carries that no send of its sender raises.
fn raised(cx: &Cx<'_>, flow: LineRef<'_>, out: &mut Report<'_, '_>) {
    let from = flow.from().path();
    for (carried_at, item, why) in flow.unraised(cx.within().waits()) {
        let gap = match why {
            Unraised::Unraised => Gap::Unraised {
                from: from.clone(),
                item: item.path(),
            },
            Unraised::Unsent => Gap::Unsent {
                from: from.clone(),
                item: item.path(),
            },
            Unraised::NotOutside => Gap::NotOutside {
                from: from.clone(),
                item: item.path(),
            },
        };
        out.say((flow.at(), Subject::node(carried_at)), &gap);
    }
}

/// Each send no flow from its component carries, and each op call that no
/// component serves or no flow from its component carries.
fn sent(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for sent in cx.sends() {
        if let Some(op) = sent.called() {
            called(cx, sent, op, out);
        } else {
            let items: Vec<_> = sent.items().collect();
            sent_items(sent, &items, out);
        }
    }
}

/// The findings of a send of `items` that leaves its component.
fn sent_items(sent: SentRef<'_>, items: &[Declared<'_, kind::Item>], out: &mut Report<'_, '_>) {
    if items.is_empty() || items.iter().any(Declared::folder_event) {
        return;
    }
    for from in sent.senders() {
        if !sent.leaves(from) {
            let subject = Subject::declared(from);
            (out).say((sent.at(), subject), &Gap::Uncarried { from: from.path() });
        }
    }
}

/// The findings of a call of `op` that leaves its component.
fn called(cx: &Cx<'_>, sent: SentRef<'_>, op: Declared<'_, kind::Op>, out: &mut Report<'_, '_>) {
    let item = Declared::<kind::Item>::from(op);
    // An op a flow carries to a receiver that does not serve it is that flow's finding.
    let owned = op.has_server() || cx.lines().any(|line| line.items().any(|one| one == item));
    if !owned {
        (out).say(
            (sent.at(), Subject::declared(op)),
            &Gap::Unowned { op: op.path() },
        );
        return;
    }
    for from in sent.senders() {
        if !from.routes(item) {
            let subject = Subject::declared(from);
            (out).say((sent.at(), subject), &Gap::Unrouted { from: from.path() });
        }
    }
}
