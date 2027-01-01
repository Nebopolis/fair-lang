//! The design tool's edits, and the lines a tool adds. Each is made as
//! edits of the trees of the files it changes and written; fmt then follows
//! the ids table to the files written, so a renamed or moved node keeps its
//! key. A request is taken whole: its names are resolved here, and every
//! refusal is made here.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use fair_base::{DesignPath, FolderPath, Name, NodeKey, NodePath, PartKey};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared};
use fair_syntax::{Draft, Error as DraftError, MadeLine, NodeRef, PutAt, TopRun};

use crate::files::{DesignFiles, DesignText, Seed};
use crate::ids;
use crate::keyed::Keyed;
use crate::keys;
use crate::name::NodeName;
use crate::node::NodePart;
use crate::refused::{Error, Refusal};

/// An edit of the design tool, each node named as a person names it and
/// each file by its path under the design folder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EditRequest {
    /// Renames a node or a member, and every name of it.
    Rename {
        /// The node, or a member as its node's path and its own name.
        node: NodeName,
        /// Its new name.
        to: Name,
    },
    /// Moves a top-level node to the end of a file, its folder's or
    /// another's, with the `use` lines that then name it.
    Move {
        /// The node.
        node: NodeName,
        /// The file, made when there is none.
        to: DesignPath,
    },
    /// Adds a field to a record, `retries: int = 0`, or a variant to an enum.
    Add {
        /// The record or enum.
        node: NodeName,
        /// The member as written.
        member: String,
    },
    /// Marks a node `pub`.
    Export(NodeName),
    /// Takes a node's `pub` mark away.
    Unexport(NodeName),
    /// Puts a value into the hole a node holds. A const whose value is the
    /// hole is inlined when no other folder names it; one that another folder
    /// names keeps its declaration and its row with the value written in.
    Resolve {
        /// The node.
        hole: NodeName,
        /// The value as written.
        value: String,
    },
    /// Writes a new value for a const that holds one, or in the place of the
    /// hole it holds, which keeps the const.
    Set {
        /// The const.
        node: NodeName,
        /// The value as written.
        value: String,
    },
    /// Moves a section and its nodes out of its file into another of its folder.
    SplitFile {
        /// The section.
        section: NodeName,
        /// The file, made when there is none.
        to: DesignPath,
    },
    /// Starts a new section at a node of a section.
    SplitAt {
        /// The section.
        section: NodeName,
        /// The node the new section starts at.
        at: NodeName,
        /// The new section's name.
        name: Name,
    },
    /// Moves every node of a file to the end of another of its folder, and
    /// removes the file.
    MergeFiles {
        /// The file that goes.
        from: DesignPath,
        /// The file that takes its nodes.
        into: DesignPath,
    },
    /// Moves a section's nodes after another section's, and removes its line.
    MergeSections {
        /// The section that goes.
        from: NodeName,
        /// The section that takes its nodes.
        into: NodeName,
    },
    /// Removes a top-level node that is no section, with every line under
    /// it, and its row of the ids table.
    Remove(NodeName),
    /// Settles a doubted node's row in `meta/ids.tsv`, pairing it with an
    /// existing row key or minting a fresh row when `row` is `None`.
    Settle {
        /// The file holding the doubted node.
        file: DesignPath,
        /// The first line of the doubted node, from 1.
        line: NonZeroU32,
        /// The existing row key to pair the node with, or `None` to mint a fresh row.
        row: Option<NodeKey>,
    },
}

/// The files an edit changes, each as a draft of its tree, and the files
/// it removes.
struct Drafts<'d> {
    keyed: &'d Keyed,
    open: BTreeMap<DesignPath, Draft<'d>>,
    gone: BTreeSet<DesignPath>,
}

impl<'d> Drafts<'d> {
    fn new(keyed: &'d Keyed) -> Drafts<'d> {
        Drafts {
            keyed,
            open: BTreeMap::new(),
            gone: BTreeSet::new(),
        }
    }

    /// The draft of the file `path`: of its tree, or of a new file.
    fn of(&mut self, path: &DesignPath) -> &mut Draft<'d> {
        let keyed = self.keyed;
        self.open.entry(path.clone()).or_insert_with(|| {
            let language = keyed.parsed().language();
            match keyed.tree(path) {
                Some(file) => language.edit(file),
                None if path.is_project() => language.blank_project(keyed.new_id(path)),
                None => language.blank(keyed.new_id(path)),
            }
        })
    }

    /// Removes the file `path`.
    fn remove(&mut self, path: &DesignPath) {
        self.open.remove(path);
        self.gone.insert(path.clone());
    }

    /// The text of each file the edit changes, or none for one it removes.
    fn written(self) -> Result<BTreeMap<DesignPath, Option<String>>, Error> {
        let mut out = BTreeMap::new();
        for (path, draft) in self.open {
            let text = draft.write().map_err(|why| unread(&why))?;
            out.insert(path, Some(text));
        }
        out.extend(self.gone.into_iter().map(|path| (path, None)));
        Ok(out)
    }
}

/// The refusal of an edit that leaves a file that does not read.
fn unread(why: &DraftError) -> Error {
    Error(Refusal::Unread(why.clone()))
}

impl Keyed {
    /// Makes `request` in memory: the design's files as it leaves them,
    /// with the ids table followed to them, a key minted for each node it
    /// adds. `meaning` is the model of these files, which a rename, a move
    /// and a resolve ask by position. A set and a resolve of a hole that
    /// names its values ask `takes` whether, in the files it is given, the
    /// hole of the node takes its `interim`.
    ///
    /// # Errors
    /// A name of the request names no node, or the design refuses it.
    pub fn edit(
        &self,
        meaning: &Modelled,
        request: &EditRequest,
        takes: impl Fn(DesignFiles, NodeKey) -> bool,
    ) -> Result<DesignFiles, Error> {
        let mut drafts = Drafts::new(self);
        match request {
            EditRequest::Rename { node, to } => self.rename(meaning, node, to, &mut drafts)?,
            EditRequest::Move { node, to } => {
                self.move_to(meaning, self.named(node)?, to, &mut drafts)?;
            }
            EditRequest::Add { node, member } => {
                self.add(self.named(node)?, member, &mut drafts)?;
            }
            EditRequest::Export(node) => self.export(self.named(node)?, true, &mut drafts)?,
            EditRequest::Unexport(node) => self.export(self.named(node)?, false, &mut drafts)?,
            EditRequest::Resolve { hole, value } => {
                let key = self.named(hole)?;
                self.resolve(meaning, key, value, &mut drafts)?;
                self.keep_to_hole(key, value, takes)?;
            }
            EditRequest::Set { node, value } => {
                let key = self.named(node)?;
                self.set(key, value, &mut drafts)?;
                self.keep_to_hole(key, value, takes)?;
            }
            EditRequest::SplitFile { section, to } => {
                self.split_file(self.named(section)?, to, &mut drafts)?;
            }
            EditRequest::SplitAt { section, at, name } => {
                self.split_at(self.named(section)?, self.named(at)?, name, &mut drafts)?;
            }
            EditRequest::MergeFiles { from, into } => self.merge_files(from, into, &mut drafts)?,
            EditRequest::MergeSections { from, into } => {
                self.merge_sections(self.named(from)?, self.named(into)?, &mut drafts)?;
            }
            EditRequest::Remove(node) => self.remove(self.named(node)?, &mut drafts)?,
            EditRequest::Settle { file, line, row } => return self.settle(file, *line, *row),
        }
        self.drafted(drafts)
    }

    /// The design's files with each file's lines of `added` after its own,
    /// in order, a file made where the design has none, a provision under
    /// the node it names, and the ids table followed to them, a key minted
    /// for each new node.
    ///
    /// # Errors
    /// A provision names no node of its file, a file with its lines added
    /// does not write, or the ids table does not follow.
    pub fn add_lines(
        &self,
        added: &BTreeMap<DesignPath, Vec<MadeLine>>,
    ) -> Result<DesignFiles, Error> {
        let mut drafts = Drafts::new(self);
        for (path, lines) in added {
            let draft = drafts.of(path);
            for line in lines {
                draft.append(line);
            }
        }
        self.drafted(drafts)
    }

    /// The design's files as `drafts` leave them, with the ids table
    /// followed to them.
    fn drafted(&self, drafts: Drafts<'_>) -> Result<DesignFiles, Error> {
        let mut files = self.files().clone();
        for (path, text) in drafts.written()? {
            match text {
                Some(text) => files.put_fair(path, text),
                None => files.remove_fair(&path),
            }
        }
        let drafted = self.again(files.clone());
        // A draft writes in the printer's spelling, so only the ids follow is taken: the edit writes no file it did not draft.
        let formatted = (drafted.formatted(Some(self), None))
            .map_err(|why| Error(Refusal::IdsUnfollowed(why)))?;
        if let Some(ids) = formatted.ids {
            files.put_ids(ids);
        }
        Ok(files)
    }

    /// The file of the node `key`, a node with an arena of its own, and the
    /// node there.
    fn slot(&self, key: NodeKey) -> Result<(DesignPath, NodeRef), Error> {
        let node = self.slot_of(key);
        let path = node.and_then(|node| self.path(node.file));
        match (node, path) {
            (Some(node), Some(path)) => Ok((path.clone(), node)),
            _ => Err(Error(Refusal::Unaddressed(self.labelled(key)))),
        }
    }

    /// The keyed node `key` as a part, and the file it is in.
    fn part_of(&self, key: NodeKey) -> Result<(&DesignPath, &NodePart), Error> {
        let part = self.parts().get(&PartKey::Section(key));
        let node = part.and_then(|part| Some((&part.file, part.as_node()?)));
        node.ok_or_else(|| Error(Refusal::NoNode(NodeName::from(key))))
    }

    /// The file of the node `key`, a section, its node there and the
    /// section.
    fn section(
        &self,
        key: NodeKey,
    ) -> Result<
        (
            DesignPath,
            NodeRef,
            fair_lang_base::Id<fair_syntax::SectionDecl>,
        ),
        Error,
    > {
        let (file, node) = self.slot(key)?;
        let Some(id) = node.slot.of::<fair_syntax::SectionDecl>() else {
            return Err(Error(Refusal::NoSection(self.labelled(key))));
        };
        Ok((file, node, id))
    }

    fn rename(
        &self,
        meaning: &Modelled,
        node: &NodeName,
        to: &Name,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        let declaration = self.declaration(meaning, node)?;
        if declaration.name() == to {
            return Err(Error(Refusal::NamedAlready(declaration.path())));
        }
        for one in declaration.names() {
            let Some(path) = self.path(one.node.file) else {
                continue;
            };
            (drafts.of(path).rename(one.node, to)).map_err(|why| unread(&why))?;
        }
        Ok(())
    }

    /// The declaration the keyed node `key` declares, where it declares one.
    fn declared<'m>(&self, meaning: &'m Modelled, key: NodeKey) -> Option<Declared<'m, Any>> {
        meaning.declared_at(self.slot_of(key)?)
    }

    /// The declaration `name` names: a keyed node's, or a member of one.
    fn declaration<'m>(
        &self,
        meaning: &'m Modelled,
        name: &NodeName,
    ) -> Result<Declared<'m, Any>, Error> {
        let no_own = if let Some(key) = self.parts().key(name) {
            if let Some(decl) = self.declared(meaning, key) {
                return Ok(decl);
            }
            Some(key)
        } else {
            None
        };
        if let Some(path) = name.as_path() {
            let steps: Vec<Name> = path.steps().to_vec();
            if let Some((last, owner)) = steps.split_last()
                && let Some(owner) = NodePath::of(owner.to_vec())
                && let Some(key) = self.parts().key(&NodeName::from(owner))
                && let Some(owner) = self.declared(meaning, key)
                && let Some(member) = owner.member(last)
            {
                return Ok(member);
            }
            return Err(match no_own {
                Some(key) => Error(Refusal::NoOwnName(self.labelled(key))),
                None => Error(Refusal::NoMember(path.clone())),
            });
        }
        Err(match no_own {
            Some(key) => Error(Refusal::NoOwnName(self.labelled(key))),
            None => Error(Refusal::NoNode(name.clone())),
        })
    }

    /// The keyed node written over the node `node`, the innermost one.
    fn keyed_over(&self, node: NodeRef) -> Option<NodeKey> {
        self.keyed_around(self.parsed().span(node)?)
    }

    /// The keyed nodes outside `under`, in the folder `from`, that a name
    /// written inside the nodes `under` names: each name asks the
    /// declaration it names, and the keyed one that holds it.
    fn named_from(
        &self,
        meaning: &Modelled,
        under: &BTreeSet<NodeKey>,
        from: &FolderPath,
    ) -> BTreeSet<NodeKey> {
        let written = meaning.names_written().filter(|(_, is)| !is.declares);
        let inside = written.filter(|(_, is)| {
            self.keyed_over(is.node)
                .is_some_and(|within| under.contains(&within))
        });
        let at = inside.filter_map(|(one, _)| self.keyed_over(one.declared_name()?));
        let outside = at.filter(|at| !under.contains(at));
        let in_folder = |at: &NodeKey| {
            let part = self.part_of(*at).ok();
            part.is_some_and(|(file, _)| file.folder() == from)
        };
        outside.filter(in_folder).collect()
    }

    fn move_to(
        &self,
        meaning: &Modelled,
        key: NodeKey,
        to: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        let (in_file, part) = self.part_of(key)?;
        if !part.top_level() {
            return Err(Error(Refusal::NotTopLevel(self.labelled(key))));
        }
        if in_file == to {
            return Err(Error(Refusal::InFileAlready {
                node: self.labelled(key),
                file: to.clone(),
            }));
        }
        let (file, node) = self.slot(key)?;
        let moved = (drafts.of(&file).take(TopRun::Node(node))).map_err(|why| unread(&why))?;
        let (from_folder, to_folder) = (file.folder(), to.folder());
        let mut imports: BTreeSet<Name> = BTreeSet::new();
        if from_folder != to_folder {
            let name = (part.label.path()).map(|path| path.last().clone());
            if let Some(name) = name {
                self.follow_uses(meaning, key, &name, to, drafts)?;
            }
            let under = self.under(key);
            for at in self.named_from(meaning, &under, from_folder) {
                let top = (self.above(at).into_iter())
                    .find(|up| self.node(*up).is_some_and(|part| part.parent.is_none()));
                let path = top.and_then(|top| self.node(top)?.label.path());
                if let Some(path) = path {
                    imports.insert(path.last().clone());
                }
            }
        }
        let target = drafts.of(to);
        for name in imports {
            target.import(from_folder, Some(&name));
        }
        (target.put(PutAt::End, &moved)).map_err(|why| unread(&why))
    }

    fn remove(&self, key: NodeKey, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        let (_, part) = self.part_of(key)?;
        if !part.top_level() {
            return Err(Error(Refusal::NotTopLevel(self.labelled(key))));
        }
        let (file, node) = self.slot(key)?;
        (drafts.of(&file).take(TopRun::Node(node))).map_err(|why| unread(&why))?;
        Ok(())
    }

    /// Writes each name of the node `key` outside it for its new file `to`,
    /// as the name alone: a file of another folder brings it from there by
    /// its `use` lines, and a file of `to`'s folder no longer brings it.
    fn follow_uses(
        &self,
        meaning: &Modelled,
        key: NodeKey,
        name: &Name,
        to: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        let Some(declaration) = self.declared(meaning, key) else {
            return Ok(());
        };
        let folder = to.folder();
        let mut readers: BTreeSet<DesignPath> = BTreeSet::new();
        let under = self.under(key);
        let outside = declaration.names().filter(|one| {
            let within = self.keyed_over(one.node);
            !one.declares && within.is_some_and(|at| !under.contains(&at))
        });
        for one in outside {
            let Some(path) = self.path(one.node.file) else {
                continue;
            };
            (drafts.of(path).unqualify(one.node)).map_err(|why| unread(&why))?;
            readers.insert(path.clone());
        }
        for path in readers {
            let draft = drafts.of(&path);
            draft.unuse(name);
            if path.folder() != folder && path != *to {
                draft.import(folder, Some(name));
            }
        }
        Ok(())
    }

    /// The draft's refusal `why` of an edit of the node `key`.
    fn refused(&self, key: NodeKey, why: fair_syntax::EditRefused) -> Error {
        Error(Refusal::Refused(crate::refused::DraftRefusal {
            node: self.labelled(key),
            why,
        }))
    }

    fn add(&self, key: NodeKey, member: &str, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        let member = member.trim();
        let (file, node) = self.slot(key)?;
        (drafts.of(&file).add(node, member)).map_err(|why| self.refused(key, why))
    }

    fn export(&self, key: NodeKey, export: bool, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        let (file, node) = self.slot(key)?;
        (drafts.of(&file).mark(node, export)).map_err(|why| self.refused(key, why))
    }

    fn set(&self, key: NodeKey, value: &str, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        let value = value.trim();
        let (file, node) = self.slot(key)?;
        (drafts.of(&file).set(node, value)).map_err(|why| self.refused(key, why))
    }

    fn resolve(
        &self,
        meaning: &Modelled,
        key: NodeKey,
        value: &str,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        let (_, part) = self.part_of(key)?;
        if !part.hole {
            return Err(Error(Refusal::NoHole(self.labelled(key))));
        }
        let value = value.trim();
        let (file, node) = self.slot(key)?;
        if part.kind.is_const() {
            let Some(declaration) = self.declared(meaning, key) else {
                return Err(Error(Refusal::ConstUnnamed));
            };
            let named_elsewhere = (declaration.names().filter(|one| !one.declares)).any(|one| {
                self.path(one.node.file)
                    .is_some_and(|path| path.folder() != file.folder())
            });
            if !named_elsewhere {
                for one in declaration.names().filter(|one| !one.declares) {
                    let Some(path) = self.path(one.node.file) else {
                        continue;
                    };
                    (drafts.of(path).inline(one.node, value))
                        .map_err(|why| self.refused(key, why))?;
                }
                (drafts.of(&file).take(TopRun::Node(node))).map_err(|why| unread(&why))?;
                return Ok(());
            }
        }
        (drafts.of(&file).resolve(node, value)).map_err(|why| self.refused(key, why))
    }

    /// Refuses `value` for the hole of the node `key`, where it holds one that
    /// names its values and does not take it.
    fn keep_to_hole(
        &self,
        key: NodeKey,
        value: &str,
        takes: impl Fn(DesignFiles, NodeKey) -> bool,
    ) -> Result<(), Error> {
        if !self.part_of(key)?.1.hole {
            return Ok(());
        }
        let value = value.trim();
        let (file, node) = self.slot(key)?;
        let mut trial = Drafts::new(self);
        let tried = trial.of(&file).try_value(node, value);
        let Some((word, at)) = tried.map_err(|why| self.refused(key, why))? else {
            return Ok(());
        };
        if takes(self.drafted(trial)?, key) {
            return Ok(());
        }
        let text = self.files().fair_text(&file).unwrap_or_default();
        let written = text.get(at.start() as usize..at.end() as usize);
        Err(Error(Refusal::OutsideHole {
            node: self.labelled(key),
            value: value.to_owned(),
            takes: format!("{word}{}", written.unwrap_or_default()),
        }))
    }

    fn settle(
        &self,
        file: &DesignPath,
        line: NonZeroU32,
        row: Option<NodeKey>,
    ) -> Result<DesignFiles, Error> {
        let Some(info) = self.doubted().get(&(file.clone(), line)) else {
            return Err(Error(Refusal::NotInDoubt {
                file: file.clone(),
                line,
            }));
        };
        let mut rows = self.rows().to_vec();
        let given = if let Some(target) = row {
            if self.node_of(target).is_some() {
                return Err(Error(Refusal::RowInUse(target)));
            }
            let mut matches = rows.iter_mut().filter(|r| r.id == target);
            let Some(existing) = matches.next() else {
                return Err(Error(Refusal::NoSuchRow(target)));
            };
            if matches.next().is_some() {
                return Err(Error(Refusal::RowInUse(target)));
            }
            if existing.meta.kind != info.meta.kind {
                return Err(Error(Refusal::RowKindMismatch {
                    row: target,
                    row_kind: existing.meta.kind,
                    node_kind: info.meta.kind,
                }));
            }
            *existing = info.to_row(target);
            target
        } else {
            let taken: BTreeSet<NodeKey> = rows.iter().map(|r| r.id).collect();
            let id = Seed::of(self.files()).mint(taken).mint();
            rows.push(info.to_row(id));
            id
        };
        let seed = Seed::of(self.files());
        let followed = ids::follow(&rows, &keys::folders(self.sheets()), Some(seed), None);
        let table = DesignText::from_written(ids::write(&followed.rows));
        let mut files = self.files().clone();
        files.put_ids(table);
        // The table holds no place, so a row of two nodes that read alike goes to the first of them.
        if self.again(files.clone()).key_at(info.at) != Some(given) {
            return Err(Error(Refusal::ReadsAsAnother {
                file: file.clone(),
                line,
                row: given,
            }));
        }
        Ok(files)
    }

    fn split_file(
        &self,
        section: NodeKey,
        to: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        let (file, _, id) = self.section(section)?;
        if file.folder() != to.folder() || self.files().fair_text(to).is_some() {
            return Err(Error(Refusal::NotNewFile {
                to: to.clone(),
                file,
            }));
        }
        let from = drafts.of(&file);
        let imports = from.lines(TopRun::Imports).map_err(|why| unread(&why))?;
        let moved = from.take(TopRun::Section(id)).map_err(|why| unread(&why))?;
        let made = drafts.of(to);
        (made.put(PutAt::Start, &imports)).map_err(|why| unread(&why))?;
        (made.put(PutAt::End, &moved)).map_err(|why| unread(&why))
    }

    fn split_at(
        &self,
        section: NodeKey,
        at: NodeKey,
        name: &Name,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        if !(self.node(at)).is_some_and(|part| part.group.in_section(section)) {
            return Err(Error(Refusal::NotInSection {
                node: self.labelled(at),
                section: self.labelled(section),
            }));
        }
        let (file, node) = self.slot(at)?;
        (drafts.of(&file).section(node, name)).map_err(|why| unread(&why))
    }

    fn merge_files(
        &self,
        from: &DesignPath,
        into: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        let (Some(_), Some(_)) = (self.tree(from), self.tree(into)) else {
            return Err(Error(Refusal::NoSuchFiles {
                from: from.clone(),
                into: into.clone(),
            }));
        };
        if from.folder() != into.folder() || from == into {
            return Err(Error(Refusal::NotOneFolder {
                from: from.clone(),
                into: into.clone(),
            }));
        }
        let gone = drafts.of(from);
        let imports = gone.lines(TopRun::Imports).map_err(|why| unread(&why))?;
        let body = gone.take(TopRun::Body).map_err(|why| unread(&why))?;
        let kept = drafts.of(into);
        (kept.put(PutAt::Start, &imports)).map_err(|why| unread(&why))?;
        (kept.put(PutAt::End, &body)).map_err(|why| unread(&why))?;
        drafts.remove(from);
        Ok(())
    }

    fn merge_sections(
        &self,
        from: NodeKey,
        into: NodeKey,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        let (file, line, gone) = self.section(from)?;
        let (target, _, kept) = self.section(into)?;
        if from == into || file.folder() != target.folder() {
            return Err(Error(Refusal::NotOneFolder {
                from: file,
                into: target,
            }));
        }
        let draft = drafts.of(&file);
        let members = draft
            .take(TopRun::Members(gone))
            .map_err(|why| unread(&why))?;
        (draft.take(TopRun::Node(line))).map_err(|why| unread(&why))?;
        (drafts.of(&target).put(PutAt::EndOf(kept), &members)).map_err(|why| unread(&why))
    }
}
