//! The one walk of a design's keyed nodes: each keyed node as written, each
//! as a part, and each folder's own lines as a part.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use fair_base::{DesignPath, Digest, FolderPath, Name, NodeKey, NodePath, PartKey};
use fair_syntax::{PartKind, pieces};

use crate::changes::{Changed, Moved};
use crate::is_part::PartIs;
use crate::keyed::Seen;
use crate::keys::{KeyedRef, OutlinedNode, Sheet};
use crate::label::NodeLabel;
use crate::node::{NodePart, Part};
use crate::parts::DesignParts;

/// The stem of the file that holds a folder's own lines.
const FOLDER_STEM: Name = fair_base::fixed!(Name, "pub");

/// What the walk reads of a design: each part, each folder's own text, and
/// each keyed node as written.
pub(crate) struct Walked {
    pub parts: DesignParts,
    pub folders: BTreeMap<FolderPath, String>,
    pub seen: BTreeMap<NodeKey, Seen>,
}

/// What the walk gathers before the parts are put in order.
#[derive(Default)]
struct Walking {
    parts: Vec<Part>,
    folders: BTreeMap<FolderPath, String>,
    seen: BTreeMap<NodeKey, Seen>,
}

/// Where a node stands among those above it.
#[derive(Clone)]
struct Standing {
    /// The names of its folder.
    folder: Vec<Name>,
    /// The names of each node above it, down to the first that has none.
    names: Vec<Name>,
    /// Whether every node above it has a name.
    whole: bool,
    parent: Option<NodeKey>,
    group: PartKey,
}

impl Walked {
    /// Walks `sheets`, keyed by `keys`.
    pub(crate) fn of<'s>(
        sheets: impl IntoIterator<Item = Sheet<'s>> + Clone,
        keys: &BTreeMap<KeyedRef, NodeKey>,
    ) -> Walked {
        todo!()
    }
}

impl Walking {
    /// The part of `node`, if it has a key, and those of the nodes under it.
    fn node(
        &mut self,
        node: OutlinedNode<'_>,
        above: &Standing,
        step: Option<&Name>,
        keys: &BTreeMap<KeyedRef, NodeKey>,
    ) {
        todo!()
    }
}

/// The part of `node`, written as `text`, which stands under `above` and
/// over `below`.
fn part(
    node: OutlinedNode<'_>,
    key: NodeKey,
    text: &str,
    above: &Standing,
    below: &Standing,
) -> Part {
    todo!()
}

/// How a part changed, from as it was to as it is, each with its node's
/// own lines as seen: renamed, moved, and edited where its lines changed
/// beyond its name. Whether it is new or gone is its presence's.
pub(crate) fn hows(
    (was, last): (&Part, Option<&Seen>),
    (now, seen): (&Part, Option<&Seen>),
) -> Vec<Changed> {
    todo!()
}

/// The line count of `text`, at least 1.
fn line_count(text: &str) -> NonZeroU32 {
    todo!()
}

/// The part of a folder's own lines, which its `pub.fair` is the file of.
fn folder_part(folder: FolderPath, text: &str) -> Part {
    todo!()
}
