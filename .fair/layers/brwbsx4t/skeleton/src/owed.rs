//! The `interim` a hole chosen among a set owes, read from the syntax tree.

use crate::codes::OpenCode;
use fair_base::DeclaredCode;
use fair_syntax::{File, Spot};

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;

/// What a node owes on a hole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owes {
    /// A hole chosen among a set with no `interim`.
    Interim,
}

impl Found for Owes {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(Owes: fair_deliver::FindingCites {
    Owes::Interim => ["a hole chosen among a set names the `interim` the code implements"],
});

/// The check of the `interim` each hole chosen among a set owes.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// What the node at `spot` of `file` owes.
fn owed(file: &File, spot: Spot) -> Vec<Owes> {
    todo!()
}
