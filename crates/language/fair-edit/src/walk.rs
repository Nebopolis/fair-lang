//! The one walk of a design's keyed nodes: each keyed node as written, each
//! as a part, and each folder's own lines as a part.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use fair_base::{DesignPath, Digest, FolderPath, Name, NodeKey, NodePath, PartKey};
use fair_syntax::PartKind;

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
        let mut folders: BTreeMap<FolderPath, Vec<&str>> = BTreeMap::new();
        for sheet in sheets.clone() {
            let lines = folders.entry(sheet.path.folder().clone()).or_default();
            lines.extend(sheet.folder_lines());
        }
        let mut out = Walking::default();
        for (folder, lines) in folders {
            let text: String = lines.iter().flat_map(|line| [line.trim(), "\n"]).collect();
            out.parts.push(folder_part(folder.clone(), &text));
            out.folders.insert(folder, text);
        }
        for sheet in sheets {
            let folder = PartKey::Folder(sheet.path.folder().clone());
            let mut group = folder.clone();
            for top in sheet.tops() {
                let key = keys.get(&top.at()).copied();
                let own = if top.kind().is_section() {
                    group = key.map_or_else(|| folder.clone(), PartKey::Section);
                    folder.clone()
                } else {
                    group.clone()
                };
                let above = Standing {
                    folder: sheet.path.folder().names().to_vec(),
                    names: Vec::new(),
                    whole: true,
                    parent: None,
                    group: own,
                };
                out.node(top, &above, top.name(), keys);
            }
        }
        Walked {
            parts: DesignParts::new(out.parts),
            folders: out.folders,
            seen: out.seen,
        }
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
        let key = keys.get(&node.at()).copied();
        let mut below = above.clone();
        match step {
            Some(name) if above.whole => below.names.push(name.clone()),
            _ => below.whole = false,
        }
        if let Some(key) = key {
            let written = node.written(false);
            self.parts.push(part(node, key, &written, above, &below));
            let seen = Seen::new(node.own(), written, node.fingerprint(), node.extent());
            self.seen.insert(key, seen);
            below.parent = Some(key);
        }
        let children: Vec<(OutlinedNode<'_>, Option<&Name>)> = node
            .children()
            .into_iter()
            .map(|child| (child, child.path_step()))
            .collect();
        let mut step_counts: BTreeMap<&Name, usize> = BTreeMap::new();
        for (_, child_step) in &children {
            if let Some(child_step) = *child_step {
                *step_counts.entry(child_step).or_default() += 1;
            }
        }
        for (child, child_step) in children {
            let resolved = child
                .name()
                .or_else(|| child_step.filter(|name| step_counts.get(name) == Some(&1)));
            self.node(child, &below, resolved, keys);
        }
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
    let steps = || below.folder.iter().chain(&below.names).cloned().collect();
    let path = (!below.names.is_empty())
        .then(|| NodePath::of(steps()))
        .flatten();
    let label = match path {
        Some(path) if below.whole => NodeLabel::of_path(path),
        anchor => NodeLabel::unnamed(anchor, node.head_text().into()),
    };
    let sheet = node.sheet();
    Part {
        // How a line is spaced is no content of its own.
        digest: Digest::of(text.split_whitespace().collect::<String>().as_bytes()),
        file: sheet.path.clone(),
        lines: line_count(text),
        is: PartIs::node(NodePart {
            key,
            kind: node.kind(),
            label,
            group: above.group.clone(),
            parent: above.parent,
            line: node.line().unwrap_or(NonZeroU32::MIN),
            hole: node.holds_hole(),
            must: node.is_must(),
            exported: if node.exported() {
                crate::node::ExportMark::Exported
            } else {
                crate::node::ExportMark::Internal
            },
            in_prose: node.in_prose(),
        }),
    }
}

/// How a part changed, from as it was to as it is, each with its node's
/// own lines as seen: renamed, moved, and edited where its lines changed
/// beyond its name. Whether it is new or gone is its presence's.
pub(crate) fn hows(
    (was, last): (&Part, Option<&Seen>),
    (now, seen): (&Part, Option<&Seen>),
) -> Vec<Changed> {
    let mut out = Vec::new();
    let (Some(was_node), Some(now_node)) = (was.as_node(), now.as_node()) else {
        return out;
    };
    let has_own_name = |kind: PartKind| !matches!(kind, PartKind::Provision | PartKind::Provided);
    if has_own_name(was_node.kind)
        && has_own_name(now_node.kind)
        && let (Some(from), Some(to)) = (was_node.label.path(), now_node.label.path())
        && from.last() != to.last()
    {
        out.push(Changed::Renamed {
            from: was_node.label.clone(),
        });
    }
    if was.file != now.file {
        out.push(Changed::Moved(Moved::File {
            from: was.file.clone(),
            to: now.file.clone(),
        }));
    } else if was_node.parent != now_node.parent {
        out.push(Changed::Moved(Moved::Under {
            from: was_node.label.clone(),
            to: now_node.label.clone(),
        }));
    }
    if let (Some(last), Some(seen)) = (last, seen)
        && last.own() != seen.own()
    {
        out.push(Changed::Edited {
            before: last.written().to_owned(),
            after: seen.written().to_owned(),
        });
    }
    out
}

/// The line count of `text`, at least 1.
fn line_count(text: &str) -> NonZeroU32 {
    NonZeroU32::new(u32::try_from(text.lines().count()).unwrap_or(u32::MAX))
        .unwrap_or(NonZeroU32::MIN)
}

/// The part of a folder's own lines, which its `pub.fair` is the file of.
fn folder_part(folder: FolderPath, text: &str) -> Part {
    Part {
        digest: Digest::of(text.as_bytes()),
        file: DesignPath::of(&folder, &FOLDER_STEM),
        lines: line_count(text),
        is: PartIs::folder(folder),
    }
}
