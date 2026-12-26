//! What the checks find in designs read over std as it ships, one file each.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

mod attrs;
mod binders;
mod c6_paths;
mod contracts;
mod cost;
mod eval;
mod flows;
mod functions;
mod laws;
mod listed;
mod load;
mod machines;
mod passes;
mod served;
mod shapes;
mod small;
mod solve;
mod std_text;
mod steps;
mod type_tests;
mod unread;
mod writes;

use crate::ledger::{Ledger, Outcome, Row};
use fair_deliver::Deliverables;
use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Diags;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, Kind};

pub(crate) use crate::ModelCheck;
pub(crate) use crate::oblige::Goal;
pub(crate) use fair_prove::{Decided, Decision};

/// The declaration of kind `K` whose path is `path`, or a path that ends in it.
pub(crate) fn find<'m, K: Kind>(modelled: &'m Modelled, path: &str) -> Declared<'m, K> {
    todo!()
}

/// What was decided of each row that asks `want`.
pub(crate) fn decided_of<'c, 'm>(ledger: &'c Ledger<'m>, want: &Goal<'m>) -> Vec<&'c Decided<'m>> {
    todo!()
}

/// What the tests read of a decision, whatever was decided.
pub(crate) trait Read<'m> {
    /// The sentence that shows its goal breaks, where it breaks, each design
    /// name as its cited path.
    fn shown(&self) -> Option<String>;
}

impl<'m> Read<'m> for Decided<'m> {
    fn shown(&self) -> Option<String> {
        todo!()
    }
}

/// One file of a design, `a/x.fair`, modelled over std with its delivered stage.
pub(crate) struct Design {
    delivered: fair_deliver::DeliveredDesign,
}

impl Design {
    /// `text`, after the file's first line, as the design.
    pub(crate) fn load(text: &str) -> Design {
        todo!()
    }

    pub(crate) fn modelled(&self) -> &Modelled {
        todo!()
    }

    /// The design with std's natives and its deliverables.
    pub(crate) fn interpreted(&self) -> &Interpreted {
        todo!()
    }

    /// The design checked, with no kind of deliverable and none declared.
    pub(crate) fn checked(&self) -> ModelCheck<'_, fair_deliver::DeliveredDesign> {
        todo!()
    }

    pub(crate) fn diags(&self) -> Diags<'_> {
        todo!()
    }
}

struct CitedNodes(Vec<String>);

impl fair_base::Render<fair_deliver::FindingCites> for CitedNodes {
    fn text(&mut self, _text: &str) -> std::fmt::Result {
        todo!()
    }

    fn reference(&mut self, to: &fair_deliver::FindingCites) -> std::fmt::Result {
        todo!()
    }
}

fn cited_nodes(words: &fair_deliver::FindingWords) -> Vec<String> {
    todo!()
}

#[test]
fn staged_diagnostic_cites_design_names_in_finding_words() {
    todo!()
}

#[test]
fn type_witness_cites_design_names_in_finding_words() {
    todo!()
}
