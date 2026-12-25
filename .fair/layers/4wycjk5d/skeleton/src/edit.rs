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
    /// Writes a new value for a const that holds one, not a hole.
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
        todo!()
    }

    /// The draft of the file `path`: of its tree, or of a new file.
    fn of(&mut self, path: &DesignPath) -> &mut Draft<'d> {
        todo!()
    }

    /// Removes the file `path`.
    fn remove(&mut self, path: &DesignPath) {
        todo!()
    }

    /// The text of each file the edit changes, or none for one it removes.
    fn written(self) -> Result<BTreeMap<DesignPath, Option<String>>, Error> {
        todo!()
    }
}

/// The refusal of an edit that leaves a file that does not read.
fn unread(why: &DraftError) -> Error {
    todo!()
}

impl Keyed {
    /// Makes `request` in memory: the design's files as it leaves them,
    /// with the ids table followed to them, a key minted for each node it
    /// adds. `meaning` is the model of these files, which a rename, a move
    /// and a resolve ask by position.
    ///
    /// # Errors
    /// A name of the request names no node, or the design refuses it.
    pub fn edit(&self, meaning: &Modelled, request: &EditRequest) -> Result<DesignFiles, Error> {
        todo!()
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
        todo!()
    }

    /// The design's files as `drafts` leave them, with the ids table
    /// followed to them.
    fn drafted(&self, drafts: Drafts<'_>) -> Result<DesignFiles, Error> {
        todo!()
    }

    /// The file of the node `key`, a node with an arena of its own, and the
    /// node there.
    fn slot(&self, key: NodeKey) -> Result<(DesignPath, NodeRef), Error> {
        todo!()
    }

    /// The keyed node `key` as a part, and the file it is in.
    fn part_of(&self, key: NodeKey) -> Result<(&DesignPath, &NodePart), Error> {
        todo!()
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
        todo!()
    }

    fn rename(
        &self,
        meaning: &Modelled,
        node: &NodeName,
        to: &Name,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        todo!()
    }

    /// The declaration the keyed node `key` declares, where it declares one.
    fn declared<'m>(&self, meaning: &'m Modelled, key: NodeKey) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// The declaration `name` names: a keyed node's, or a member of one.
    fn declaration<'m>(
        &self,
        meaning: &'m Modelled,
        name: &NodeName,
    ) -> Result<Declared<'m, Any>, Error> {
        todo!()
    }

    /// The keyed node written over the node `node`, the innermost one.
    fn keyed_over(&self, node: NodeRef) -> Option<NodeKey> {
        todo!()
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
        todo!()
    }

    fn move_to(
        &self,
        meaning: &Modelled,
        key: NodeKey,
        to: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        todo!()
    }

    fn remove(&self, key: NodeKey, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        todo!()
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
        todo!()
    }

    /// The draft's refusal `why` of an edit of the node `key`.
    fn refused(&self, key: NodeKey, why: fair_syntax::EditRefused) -> Error {
        todo!()
    }

    fn add(&self, key: NodeKey, member: &str, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        todo!()
    }

    fn export(&self, key: NodeKey, export: bool, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        todo!()
    }

    fn set(&self, key: NodeKey, value: &str, drafts: &mut Drafts<'_>) -> Result<(), Error> {
        todo!()
    }

    fn resolve(
        &self,
        meaning: &Modelled,
        key: NodeKey,
        value: &str,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        todo!()
    }

    fn settle(
        &self,
        file: &DesignPath,
        line: NonZeroU32,
        row: Option<NodeKey>,
    ) -> Result<DesignFiles, Error> {
        todo!()
    }

    fn split_file(
        &self,
        section: NodeKey,
        to: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        todo!()
    }

    fn split_at(
        &self,
        section: NodeKey,
        at: NodeKey,
        name: &Name,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        todo!()
    }

    fn merge_files(
        &self,
        from: &DesignPath,
        into: &DesignPath,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        todo!()
    }

    fn merge_sections(
        &self,
        from: NodeKey,
        into: NodeKey,
        drafts: &mut Drafts<'_>,
    ) -> Result<(), Error> {
        todo!()
    }
}
