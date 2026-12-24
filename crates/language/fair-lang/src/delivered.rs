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
        if let Some(folder) = self.folders.folder_of(value) {
            return Some(PartKey::Folder(folder));
        }
        let key = self.uses.keyed(value.declared()?.at()?)?;
        Some(PartKey::Section(key))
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
        let within = self.within;
        let model: &Modelled = within.model();
        let reads = fair_deliver::declared(model)?;
        let records: Vec<(Declared<'_, kind::Record>, &Kind)> = (kinds.iter())
            .filter_map(|kind| Some((fair_deliver::kind_record(kind, model)?, kind)))
            .collect();
        let mut eval = Eval::over(within);
        let folders: BTreeSet<FolderPath> =
            (within.folders()).map_or_else(BTreeSet::new, |folders| folders.all());
        let mut lines: Vec<DeliverLine> = (model.failed_attributes())
            .filter_map(|(at, why)| {
                let (_, key, node) = self.via_line(at)?;
                let why = why.clone();
                Some(DeliverLine::Failed(FailedLine { key, node, why }))
            })
            .collect();
        for attr in model.written() {
            let record = attr.record();
            let Some((_, kind)) = records.iter().find(|(held, _)| *held == record) else {
                continue;
            };
            let on = attr.on_declared().map(Declared::value);
            let folder = on.and_then(|on| within.folders()?.folder_of(&on));
            let (Some(folder), Some((at, key, node))) = (folder, self.via_line(attr.at())) else {
                continue;
            };
            let fields = match eval.written(attr) {
                Ok(fields) => fields,
                Err(no_value) => {
                    lines.push(match no_value.error().cloned() {
                        Some(why) => DeliverLine::Failed(FailedLine { key, node, why }),
                        None => DeliverLine::Unread(UnreadValue {
                            key: Some(key),
                            node,
                            what: CitedText::new().text("the line of ").cite(record.path()),
                            why: no_value.said(),
                        }),
                    });
                    continue;
                }
            };
            let fields = ModelPartial::whole(fields);
            let on = DeclaredOn::Folder(folder);
            let each = (record, *kind);
            lines.extend(self.read(&reads, each, &fields, (at, key, node), on));
        }
        for (record, kind) in &records {
            if !kind.named() {
                continue;
            }
            lines.extend(self.unread(*record).iter().filter_map(Self::unread_value));
            for value in self.each(*record, |fields| Some(fields.clone())) {
                let (Some(key), Some(path)) = (value.key, self.keyed.path(value.node.file)) else {
                    continue;
                };
                let on = DeclaredOn::Named(path.folder().clone());
                let at = (value.at, key, value.node);
                let each = (*record, *kind);
                match self.read(&reads, each, &value.value, at, on) {
                    Some(line) => lines.push(line),
                    None => lines.extend(Self::unread_field(
                        (Some(key), value.node),
                        value.name.as_str(),
                        &value.value,
                    )),
                }
            }
        }
        let checks = self.checks(&reads, &mut lines);
        Ok(fair_deliver::resolve(&folders, lines, checks))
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
        let folders = self.within.folders()?;
        let parts = PartKeys {
            uses: self.uses,
            folders,
        };
        let value = ReadDeliverable {
            record,
            value: fields,
            roles: reads,
            key,
            at,
            node,
            on,
            folders,
            home: self.keyed.files().home(),
            parts: &parts,
        };
        // Malformed fields are already reported by the type checks, a field
        // not read by the caller, and a path left out by the deliverables
        // check.
        let written = fair_deliver::read(kind, &value).ok()?;
        Some(DeliverLine::Written(Box::new(written)))
    }

    /// Each check the design declares of the record of a check, named by
    /// its node's path; one with a value not read is added to `lines`.
    fn checks(&self, reads: &DeliverReads<'d>, lines: &mut Vec<DeliverLine>) -> Vec<WrittenCheck> {
        let check = reads.check_record();
        lines.extend(self.unread(check).iter().filter_map(Self::unread_value));
        let values = self.each(check, |fields| Some(fields.clone()));
        (values.into_iter())
            .filter_map(|value| {
                let folder = self.keyed.path(value.node.file)?.folder().clone();
                let path = NodePath::under(folder.names().iter().cloned(), value.name.clone());
                let node = (path, value.key, value.node);
                // A check with missing or mistyped fields already carries its
                // own declaration error.
                WrittenCheck::read(node, folder, value.at, &value.value, reads)
                    .map_err(|_| {
                        let of = (value.key, value.node);
                        lines.extend(Self::unread_field(of, value.name.as_str(), &value.value));
                    })
                    .ok()
            })
            .collect()
    }

    /// The line of a named value that has no value at all; none where it
    /// rests on an error, which shows itself.
    fn unread_value(value: &DeclaredValue<ModelNoValue<'d>>) -> Option<DeliverLine> {
        value.value.error().is_none().then(|| {
            DeliverLine::Unread(UnreadValue {
                key: value.key,
                node: value.node,
                what: CitedText::new()
                    .text("the value of `")
                    .text(value.name.as_str())
                    .text("`"),
                why: value.value.said(),
            })
        })
    }

    /// The line of the value `name` a field of which was not read; none
    /// where each was, or it rests on an error, which shows itself.
    fn unread_field(
        (key, node): (Option<NodeKey>, NodeRef),
        name: &str,
        fields: &ModelPartial<'_>,
    ) -> Option<DeliverLine> {
        let (field, why) = fields.lacking(|_| true)?;
        why.error().is_none().then(|| {
            DeliverLine::Unread(UnreadValue {
                key,
                node,
                what: CitedText::new()
                    .text("`")
                    .text(field.name().as_str())
                    .text("` of `")
                    .text(name)
                    .text("`"),
                why: why.said(),
            })
        })
    }

    /// Where the folder's `via` line whose record's name ends at `at` is
    /// written, with the key of its row and its node.
    fn via_line(&self, at: NodeRef) -> Option<(Located, NodeKey, NodeRef)> {
        let (located, key) = self.keyed.via_located(at)?;
        Some((located, key, at))
    }
}
