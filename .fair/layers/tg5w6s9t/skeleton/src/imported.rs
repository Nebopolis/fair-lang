//! What a design rests on in a project it imports, and what the check of that
//! project finds on those parts alone.

use std::collections::BTreeSet;

use fair_base::{Name, NodeKey, NodePath};
use fair_check::GoalSelection;
use fair_lang_base::Span;
use fair_names::standard::EXTRA;
use fair_sema::model::declared::{Any, Declared, kind};

use super::{Design, Error, Finding, NodeName};

impl Design {
    /// The nodes this design's files name in the project mounted under
    /// `extra.PROJECT`, by their paths from that project's top. A member is
    /// given as the folder's own node that holds it.
    #[must_use]
    pub fn rests_on(&self, project: &Name) -> BTreeSet<NodePath> {
        todo!()
    }

    /// The findings on the nodes `paths` name and on what those read, and on
    /// what a proof over them may use where no line names it: each law of the
    /// design, and each rule that states what a function they reach with no
    /// body gives. Only the goals on those nodes are proved.
    ///
    /// # Errors
    /// A path of `paths` names no node of the design.
    pub fn findings_on(&self, paths: &BTreeSet<NodePath>) -> Result<Vec<Finding>, Error> {
        todo!()
    }
}
