//! The lines of each view at a command: its members are told apart by
//! name, and a call of std.view's `lines` whose view is known writes each
//! member it shows.

use std::collections::BTreeMap;

use fair_base::{DeclaredCode, NodePath};
use fair_sema::model::view::{UnreadLayout, ViewLayout};
use fair_types::codes::TypesCode;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;

/// What a view's lines cannot write, each design name by its path and each
/// member as its path is written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Unwritten {
    /// The view states no layout at its command, so it states no lines.
    Unlaid { view: NodePath },
    /// A member the view shows whose value is no text, int, bool or enum
    /// of what the view is of.
    Member { view: NodePath, member: Box<str> },
    /// Two members the view shows are written under one name.
    OneName {
        view: NodePath,
        first: Box<str>,
        second: Box<str>,
    },
}

impl Found for Unwritten {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Unwritten::Unlaid { .. } | Unwritten::Member { .. } | Unwritten::OneName { .. } => {
                TypesCode::Mismatch
            }
        }
        .declared()
    }
}

fair_base::words!(Unwritten: fair_deliver::FindingCites {
    Unwritten::Unlaid { view } => [
        "the view ", cite(view),
        " states no `layout` at a command, so `lines` of it writes nothing: give its command a layout",
    ],
    Unwritten::Member { view, member } => [
        "`lines` of ", cite(view), " cannot write `", text(member),
        "`, which is no text, int, bool or enum of what the view is of: show a function to text in its place",
    ],
    Unwritten::OneName { view, first, second } => [
        "the view ", cite(view), " shows `", text(first), "` and `", text(second),
        "` under one name, so its lines do not read back by name and `lines` of it gives no value: show a function in place of one",
    ],
});

/// Each view at a command that shows two members under one name, and each
/// call of `lines` on a declared view that states no layout, or that shows
/// a member its lines cannot write.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let model = cx.model();
    let record = ViewLayout::record(model);
    let mut views = BTreeMap::new();
    for (view, value) in cx.within().declared_values(record) {
        let Ok(value) = value else {
            continue;
        };
        let read = ViewLayout::read(&value);
        if let (Some(at), Err(UnreadLayout::OneName(both))) = (view.at(), &read) {
            let [first, second] = &**both;
            let said = Unwritten::OneName {
                view: view.path(),
                first: first.clone(),
                second: second.clone(),
            };
            out.say((at, Subject::WHOLE), &said);
        }
        views.insert(view.sym(), read);
    }
    let symbols = model.signed().names().symbols();
    for (at, view) in ViewLayout::calls(model) {
        let Some(read) = views.get(&view.sym()) else {
            continue;
        };
        let at = (at, Subject::WHOLE);
        match read {
            Ok(None) => out.say(at, &Unwritten::Unlaid { view: view.path() }),
            Ok(Some(layout)) => {
                for member in layout.unwritten(model) {
                    let said = Unwritten::Member {
                        view: view.path(),
                        member: member.written(symbols).into(),
                    };
                    out.say(at.clone(), &said);
                }
            }
            // A view whose fields do not read has its own finding.
            Err(_) => {}
        }
    }
}
