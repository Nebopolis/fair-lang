//! The deliverables a design declares, read through its model: each
//! folder's `via` line of a kind's record, each named value of a covering
//! kind's record, and each check, read and resolved once by `fair-deliver`.

use std::collections::BTreeSet;

use fair_base::{CitedText, FolderPath, Located, NodeKey, NodePath, PartKey};
use fair_deliver::{
    DeclaredOn, DeliverLine, DeliverReads, Deliverables, FailedLine, Kind, Kinds, PartsOf,
    ReadDeliverable, UnreadValue, WrittenCheck,
};
use fair_interp::eval::Eval;
use fair_interp::library::Folders;
use fair_names::standard::StdError;
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::value::{ModelNoValue, ModelPartial, ModelValue};
use fair_syntax::NodeRef;

use crate::uses::Uses;

use super::declares::{DeclaredValue, Declares};

/// How the design keys the parts a deliverable's values name.
struct PartKeys<'d> {
    uses: &'d Uses,
    folders: Folders<'d>,
}

impl PartsOf for PartKeys<'_> {
    fn part(&self, value: &ModelValue<'_>) -> Option<PartKey> {
        todo!()
    }
}

impl<'d> Declares<'d> {
    /// The deliverables and checks the design declares of the kinds
    /// `kinds`, each read by the `deliver` module's own fields, resolved
    /// over its folders.
    ///
    /// # Errors
    /// The model's `deliver` module lacks what its readers read, which the
    /// load of std rules out.
    pub(crate) fn delivery(&self, kinds: &Kinds) -> Result<Deliverables, StdError> {
        todo!()
    }

    /// The line of `kind` a value of its record, `fields`, states,
    /// declared `on` at `at`.
    fn read<'a>(
        &'a self,
        reads: &'a DeliverReads<'a>,
        (record, kind): (Declared<'a, kind::Record>, &Kind),
        fields: &'a ModelPartial<'a>,
        (at, key, node): (Located, NodeKey, NodeRef),
        on: DeclaredOn,
    ) -> Option<DeliverLine> {
        todo!()
    }

    /// Each check the design declares of the record of a check, named by
    /// its node's path; one with a value not read is added to `lines`.
    fn checks(&self, reads: &DeliverReads<'d>, lines: &mut Vec<DeliverLine>) -> Vec<WrittenCheck> {
        todo!()
    }

    /// The line of a named value that has no value at all; none where it
    /// rests on an error, which shows itself.
    fn unread_value(value: &DeclaredValue<ModelNoValue<'d>>) -> Option<DeliverLine> {
        todo!()
    }

    /// The line of the value `name` a field of which was not read; none
    /// where each was, or it rests on an error, which shows itself.
    fn unread_field(
        (key, node): (Option<NodeKey>, NodeRef),
        name: &str,
        fields: &ModelPartial<'_>,
    ) -> Option<DeliverLine> {
        todo!()
    }

    /// Where the folder's `via` line whose record's name ends at `at` is
    /// written, with the key of its row and its node.
    fn via_line(&self, at: NodeRef) -> Option<(Located, NodeKey, NodeRef)> {
        todo!()
    }
}
