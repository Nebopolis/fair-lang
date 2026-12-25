//! What a design shows its readers beyond its parts: the nodes a ties table
//! is written against, the tile and review briefs, the types a set of nodes
//! names, the sections a set of covers names, and each node's provisional
//! mark. A caller adds what it knows beside the design through `Notes`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use fair_base::{Located, NodeKey, NodePath, PartKey, TiedNode, Word as _};
use fair_sema::model::declared::{Declared, kind};

use fair_edit::{Described, NodePart};

use fair_deliver::Covered;

use super::{
    Design, Error, FindingKey, Labelled, NodeLabel, NodeName, Notes, OpenKind, Part, PartKind,
    Section,
};
use crate::trace::Rests;

/// The reviewer's brief of a change between two designs, as [`Design::review`] writes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReviewBrief(pub(crate) String);

impl fmt::Display for ReviewBrief {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

fair_base::typed_text!(ReviewBrief);

/// An attribute in effect on a node: as written, and each node it comes from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Attribute {
    /// The attribute as its first holder writes it.
    pub(crate) text: String,
    /// Each holder it comes from, the nearest first.
    pub(crate) from: Vec<AttributeSource>,
}

/// A node an attribute comes from, and where it writes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct AttributeSource {
    /// The node by the name the language's reader reads back, none for a
    /// folder's attribute.
    pub(crate) holder: Option<NodeName>,
    /// Where it writes it.
    pub(crate) at: Located,
}

impl fmt::Display for Attribute {
    /// The attribute, and each holder by its name, or by its file for a
    /// folder's attribute, with where it writes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// What each node rests on that the design leaves open.
pub(crate) struct Marks {
    /// What each node that leaves something open leaves, by its key.
    open: BTreeMap<NodeKey, BTreeSet<OpenKind>>,
    /// The nodes each node rests on, through what it reads, that leave
    /// something open.
    rests: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
}

impl Design {
    /// The key of the node written at `node`, where the ids table keys it.
    pub(crate) fn key_at(&self, node: fair_syntax::NodeRef) -> Option<NodeKey> {
        todo!()
    }

    /// The node `key`'s own lines as written, the nodes under it left out.
    #[must_use]
    pub(crate) fn written(&self, key: NodeKey) -> Option<&str> {
        todo!()
    }

    /// The node `key` as written, with the nodes under it.
    #[must_use]
    pub fn whole(&self, key: NodeKey) -> Option<&str> {
        todo!()
    }

    /// What each node rests on, read once.
    fn marks(&self) -> &Marks {
        todo!()
    }

    /// What the node `key` rests on that the design leaves open, of the
    /// kinds `keep` takes.
    pub(crate) fn rests(&self, key: NodeKey, keep: &dyn Fn(&OpenKind) -> bool) -> Rests {
        todo!()
    }

    /// The node `key`'s provisional mark, where it rests on something the
    /// design leaves open, as [`Design::rests`] reads it.
    pub(crate) fn mark(&self, key: NodeKey, keep: &dyn Fn(&OpenKind) -> bool) -> Option<Rests> {
        todo!()
    }

    /// The node `key`'s name: its path where it has one, else its key. Write
    /// [`NodeName::cited`] where a person reads it; [`NodeName`]'s `Display`
    /// is the form the language's reader reads back.
    #[must_use]
    pub fn shown(&self, key: NodeKey) -> NodeName {
        todo!()
    }

    /// The keyed nodes a ties table is written against, each with its
    /// fingerprint and the keyed node it sits under, read once.
    #[must_use]
    pub fn tied_nodes(&self) -> &BTreeMap<NodeKey, TiedNode> {
        todo!()
    }

    /// A node of the design as a refusal names it.
    pub(crate) fn labelled(&self, key: NodeKey) -> Labelled {
        todo!()
    }

    fn read_tied_nodes(&self) -> BTreeMap<NodeKey, TiedNode> {
        todo!()
    }

    /// The keyed nodes under `key`, in file and line order.
    pub(crate) fn children(&self, key: NodeKey) -> Vec<&Part> {
        todo!()
    }

    /// `key` and every keyed node it sits under.
    pub(crate) fn above(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }

    /// `key` and every keyed node under it.
    #[must_use]
    pub fn under(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        todo!()
    }

    fn kind_of(&self, key: NodeKey) -> Option<PartKind> {
        todo!()
    }

    /// The keys of the design's own types that the nodes of each of `sets`
    /// name, the records a named record spreads among them.
    #[must_use]
    pub(crate) fn types_named(&self, sets: &[Vec<NodeKey>]) -> Vec<BTreeSet<NodeKey>> {
        todo!()
    }

    /// The records the record `key` spreads, `...pool`, as its layout takes them.
    pub(crate) fn spreads(&self, key: NodeKey) -> Vec<NodeKey> {
        todo!()
    }

    /// The code tile brief of the nodes `keys`: each node with its mark,
    /// its tie rows and its attributes in effect, restated with each name it
    /// reads resolved, and the nodes under it; then what they call and read,
    /// the rules about them, and the design's own types they name.
    ///
    /// # Errors
    /// No key names a node of the design.
    pub(crate) fn tile(&self, keys: &[NodeKey], notes: &Notes) -> Result<String, Error> {
        todo!()
    }

    /// The first non-comment line of the node `key` as written, with any trailing `#` comment stripped.
    #[must_use]
    pub fn head(&self, key: NodeKey) -> Option<&str> {
        todo!()
    }

    /// Each attribute in effect on the node `key`: its text, and each node
    /// it comes from with where that is written.
    pub(crate) fn attributes(&self, key: NodeKey) -> Vec<Attribute> {
        todo!()
    }

    /// The reviewer's brief of the whole change from `before`: what changed
    /// by key, the findings of the steps, machines and model checks it adds
    /// and removes, and the nodes it makes provisional.
    #[must_use]
    pub fn review(&self, before: &Design, _notes: &Notes, _before_notes: &Notes) -> ReviewBrief {
        todo!()
    }

    /// The sections of the parts the covering deliverable `covered` covers,
    /// in the design's order: a folder's own lines and its nodes outside
    /// any section, then each of its sections; a section or a node with the
    /// nodes under it. Each holds the nodes its reader sees, with their own
    /// lines and provisional marks, then the notes of those nodes. A public
    /// reach sees its own folder's nodes and what other folders export.
    ///
    /// # Errors
    /// Refuses where it covers a part the design does not hold.
    pub fn sections(&self, covered: Covered<'_>, notes: &Notes) -> Result<Vec<Section>, Error> {
        todo!()
    }

    /// The lines of the folder `dir`'s own, under no node, in file order.
    fn folder_lines(&self, dir: &fair_base::FolderPath) -> Vec<String> {
        todo!()
    }

    /// The design facts of a section: the folder's own lines `own`, then
    /// each node of `keys` with its own lines, indented by how deep it sits
    /// among them, then the provisional marks its reader is told: a reader
    /// of exported nodes only the holes, a reader of internals all but
    /// what rules owe.
    fn facts(&self, own: &[String], keys: &[NodeKey], covered: Covered<'_>) -> String {
        todo!()
    }
}

/// A tile brief as it is written: each name restated once.
struct Brief<'d> {
    design: &'d Design,
    said: BTreeSet<(String, NodePath)>,
}

impl<'d> Brief<'d> {
    fn new(design: &'d Design) -> Brief<'d> {
        todo!()
    }

    /// Each of `keys` with where it is written and its mark, restated one
    /// level in.
    fn restated(&mut self, keys: &BTreeSet<NodeKey>) -> String {
        todo!()
    }

    /// The node `key` restated at `depth`: its own lines, each name they
    /// read with what it names, and the nodes under it the same way, a case
    /// with the earlier cases it comes after.
    fn restate(&mut self, key: NodeKey, depth: usize) -> String {
        todo!()
    }

    /// Each name the node `key`'s own lines read that the brief has not
    /// restated, with what it names. No name of a type is restated, std's
    /// included. The design's own types are left to the list at the brief's
    /// end.
    fn names(&mut self, key: NodeKey) -> Vec<(String, String)> {
        todo!()
    }
}

/// The runs of parts the part `cover` covers: a folder's loose nodes and
/// then each of its sections, or one node or section and the nodes under it.
impl Design {
    pub(crate) fn runs<'p>(&'p self, parts: &'p [Part], cover: &Part) -> Vec<Run<'p>> {
        todo!()
    }
}

/// Strips `#` comments from `.fair` source lines outside string literals (`"..."`),
/// omitting lines that become blank after stripping.
pub(crate) fn strip_fair_comments(text: &str) -> Vec<&str> {
    todo!()
}

/// One run of parts a section reads: its lead, its own lines, its name and
/// the parts it covers.
pub(crate) struct Run<'p> {
    pub(crate) lead: PartKey,
    pub(crate) own: Vec<String>,
    pub(crate) name: NodeName,
    pub(crate) members: Vec<&'p Part>,
}

#[cfg(test)]
mod tests {
    use super::strip_fair_comments;

    #[test]
    fn strip_fair_comments_drops_comments_and_keeps_strings() {
        todo!()
    }
}
