//! The deliverables check: what a design's lines say of its deliverables
//! that the kinds in use and the deliverables it declares do not have, and
//! imports across grouping deliverables.

use fair_base::{Cited, CitedText, Codes, DeclaredCode, FolderPath, RepoDir};
use fair_interp::library::Folders;
use fair_syntax::NodeRef;

use crate::scope::{LeftOutCause, left_out, reserved, unread};
use crate::{Deliverables, FindingCites, FindingWords};

/// The codes of the `deliver` kind: what a tool reads of the deliverables a
/// design declares, beside the rules of the `deliver` module.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "deliver")]
pub(crate) enum DeliverCode {
    /// Two deliverables whose kinds write a place the same way, declared
    /// on one folder.
    #[codes(code = "place", severity = Error)]
    Place,
    /// A deliverable whose path is absolute, climbs above the repository's
    /// top, holds a step no path holds, is not of the form its kind
    /// declares, or lies in a folder the host keeps. It is left out.
    #[codes(code = "path", severity = Error)]
    Path,
    /// A check that takes `design`, the design check's name, so no caller can run it.
    #[codes(code = "check", severity = Error)]
    Check,
    /// A folder that imports a folder of another grouping deliverable that is
    /// not in one of its public members.
    #[codes(code = "import", severity = Error)]
    Import,
    /// A value of a deliverable or a check, which did not compute, so it
    /// was not checked and declares nothing.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// Every finding code the deliverables check states.
pub const CODES: &[&DeclaredCode] = DeliverCode::DECLARED;

/// A finding of the deliverables check: its code, the node it sits on, and
/// its words.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeliverFinding {
    /// Its code.
    pub code: &'static DeclaredCode,
    /// The node of the model it sits on.
    pub node: NodeRef,
    /// Its sentence, in `fair-deliver`'s words.
    pub text: FindingWords,
}

struct Unread {
    what: CitedText<Cited>,
    why: CitedText<Cited>,
}

fair_base::words!(Unread: FindingCites {
    Unread { what, why } => ["not checked: ", then(what), " was not read: ", then(why)],
});

struct PrivateImport {
    importing: FolderPath,
    imported: FolderPath,
    group: FolderPath,
}

fair_base::words!(PrivateImport: FindingCites {
    PrivateImport { importing, imported, group } => [
        "the folder ", cite(&RepoDir::from(importing)),
        " imports ", cite(&RepoDir::from(imported)),
        ", which is not in a public member of ", cite(&RepoDir::from(group)),
    ],
});

/// Runs the deliverables check over `delivered` and the design's `folders`,
/// reporting left-out deliverables, checks taking the design check's name,
/// unread values, and imports of folders in another grouping deliverable's
/// non-public members.
#[must_use]
pub fn check(delivered: &Deliverables, folders: Option<Folders<'_>>) -> Vec<DeliverFinding> {
    let mut out = Vec::new();
    for one in left_out(delivered) {
        let code = match one.cause() {
            LeftOutCause::Place => DeliverCode::Place,
            LeftOutCause::Path => DeliverCode::Path,
        }
        .declared();
        out.push(DeliverFinding {
            code,
            node: one.node,
            text: fair_base::said!(one),
        });
    }
    for one in reserved(delivered) {
        out.push(DeliverFinding {
            code: DeliverCode::Check.declared(),
            node: one.node,
            text: fair_base::said!(one),
        });
    }
    for one in unread(delivered) {
        let said = Unread {
            what: one.what.clone(),
            why: one.why.clone(),
        };
        out.push(DeliverFinding {
            code: DeliverCode::Undecided.declared(),
            node: one.node,
            text: fair_base::said!(&said),
        });
    }
    if let Some(folders) = folders {
        for importing in folders.all() {
            let own_group = delivered.group_of(&importing);
            for (imported, node) in folders.import_sites(&importing) {
                let Some(group) = delivered.group_of(&imported) else {
                    continue;
                };
                if own_group == Some(group) {
                    continue;
                }
                let is_public = delivered
                    .member_of(&imported)
                    .is_some_and(|member| delivered.public_of(group).contains(&member));
                if !is_public {
                    let said = PrivateImport {
                        importing: importing.clone(),
                        imported,
                        group: group.clone(),
                    };
                    out.push(DeliverFinding {
                        code: DeliverCode::Import.declared(),
                        node,
                        text: fair_base::said!(&said),
                    });
                }
            }
        }
    }
    out
}
