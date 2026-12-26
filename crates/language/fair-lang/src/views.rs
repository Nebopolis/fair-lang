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
    Design, Error, FindingKey, Labelled, NodeLabel, NodeName, Notes, OpenItem, OpenKind, Part,
    PartKind, Section,
};
use crate::trace::Rests;

/// The reviewer's brief of a change between two designs, as [`Design::review`] writes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReviewBrief(pub(crate) String);

impl fmt::Display for ReviewBrief {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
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
        write!(f, "{}  from ", self.text)?;
        for (i, source) in self.from.iter().enumerate() {
            let comma = if i == 0 { "" } else { ", " };
            match &source.holder {
                Some(holder) => write!(f, "{comma}{} {}", holder.cited(), source.at)?,
                None => write!(f, "{comma}{} {}", source.at.file, source.at)?,
            }
        }
        Ok(())
    }
}

/// Which of what a design leaves open a mark names.
#[derive(Clone, Copy)]
pub(crate) enum Marked {
    /// All of it. Asking decides every goal of the design.
    All,
    /// The holes alone. Asking decides no goal.
    Holes,
}

impl Marked {
    /// What the reader of `covered` is shown.
    pub(crate) const fn to(covered: Covered<'_>) -> Marked {
        if covered.shows_provisional(false) {
            Marked::All
        } else {
            Marked::Holes
        }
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
        self.keyed().key_of(node)
    }

    /// The node `key`'s own lines as written, the nodes under it left out.
    #[must_use]
    pub(crate) fn written(&self, key: NodeKey) -> Option<&str> {
        self.keyed().written(key)
    }

    /// The node `key` as written, with the nodes under it.
    #[must_use]
    pub fn whole(&self, key: NodeKey) -> Option<&str> {
        self.keyed().whole(key)
    }

    /// What each node rests on of what `marked` takes, read once.
    fn marks(&self, marked: Marked) -> &Marks {
        match marked {
            Marked::All => (self.read.marks).get_or_init(|| self.marks_of(self.open())),
            Marked::Holes => (self.read.hole_marks).get_or_init(|| self.marks_of(&self.holes())),
        }
    }

    fn marks_of(&self, items: &[OpenItem]) -> Marks {
        let mut open: BTreeMap<NodeKey, BTreeSet<OpenKind>> = BTreeMap::new();
        for item in items {
            if let Some(key) = item.place.node() {
                open.entry(key).or_default().insert(item.kind.clone());
            }
        }
        let mut rests: BTreeMap<NodeKey, BTreeSet<NodeKey>> = BTreeMap::new();
        for holder in open.keys() {
            for node in self.uses().reaching([*holder]) {
                rests.entry(node).or_default().insert(*holder);
            }
        }
        Marks { open, rests }
    }

    /// What the node `key` rests on that the design leaves open, of what
    /// `marked` takes.
    pub(crate) fn rests(&self, key: NodeKey, marked: Marked) -> Rests {
        let marks = self.marks(marked);
        let held = (marks.rests.get(&key).into_iter().flatten()).filter_map(|holder| {
            let kinds = marks.open.get(holder)?.clone();
            Some((self.node_at(*holder), kinds))
        });
        Rests { on: held.collect() }
    }

    /// The node `key`'s provisional mark, where it rests on something the
    /// design leaves open, as [`Design::rests`] reads it.
    pub(crate) fn mark(&self, key: NodeKey, marked: Marked) -> Option<Rests> {
        let rests = self.rests(key, marked);
        (!rests.on.is_empty()).then_some(rests)
    }

    /// The node `key`'s name: its path where it has one, else its key. Write
    /// [`NodeName::cited`] where a person reads it; [`NodeName`]'s `Display`
    /// is the form the language's reader reads back.
    #[must_use]
    pub fn shown(&self, key: NodeKey) -> NodeName {
        self.node(key)
            .map_or_else(|| NodeName::from(key), fair_edit::NodePart::name)
    }

    /// The keyed nodes a ties table is written against, each with its
    /// fingerprint and the keyed node it sits under, read once.
    #[must_use]
    pub fn tied_nodes(&self) -> &BTreeMap<NodeKey, TiedNode> {
        self.read.tied.get_or_init(|| self.read_tied_nodes())
    }

    /// A node of the design as a refusal names it.
    pub(crate) fn labelled(&self, key: NodeKey) -> Labelled {
        self.keyed().labelled(key)
    }

    fn read_tied_nodes(&self) -> BTreeMap<NodeKey, TiedNode> {
        self.keyed()
            .fingerprints()
            .map(|(key, fingerprint)| {
                let within = self.node(key).and_then(|node| node.parent);
                (
                    key,
                    TiedNode {
                        fingerprint,
                        within,
                    },
                )
            })
            .collect()
    }

    /// The keyed nodes under `key`, in file and line order.
    pub(crate) fn children(&self, key: NodeKey) -> Vec<&Part> {
        self.keyed().children(key)
    }

    /// `key` and every keyed node it sits under.
    pub(crate) fn above(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        self.keyed().above(key)
    }

    /// `key` and every keyed node under it.
    #[must_use]
    pub fn under(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        self.keyed().under(key)
    }

    fn kind_of(&self, key: NodeKey) -> Option<PartKind> {
        self.node(key).map(|node| node.kind)
    }

    /// The keys of the design's own types that the nodes of each of `sets`
    /// name, the records a named record spreads among them.
    #[must_use]
    pub(crate) fn types_named(&self, sets: &[Vec<NodeKey>]) -> Vec<BTreeSet<NodeKey>> {
        let uses = self.uses();
        let is_type = |key: &NodeKey| self.kind_of(*key).is_some_and(PartKind::is_type);
        (sets.iter())
            .map(|set| {
                let nodes: BTreeSet<NodeKey> =
                    set.iter().flat_map(|key| self.under(*key)).collect();
                let mut out: BTreeSet<NodeKey> = (uses.all().iter())
                    .filter(|one| !one.declares && one.within.is_some_and(|w| nodes.contains(&w)))
                    .filter_map(|one| one.to)
                    .filter(is_type)
                    .collect();
                let mut todo: Vec<NodeKey> = out.iter().copied().collect();
                while let Some(ty) = todo.pop() {
                    for spread in self.spreads(ty) {
                        if out.insert(spread) {
                            todo.push(spread);
                        }
                    }
                }
                out.retain(|named| !set.contains(named));
                out
            })
            .collect()
    }

    /// The records the record `key` spreads, `...pool`, as its layout takes them.
    pub(crate) fn spreads(&self, key: NodeKey) -> Vec<NodeKey> {
        let record = (self.declared(key)).and_then(Declared::as_kind::<kind::Record>);
        let Some(record) = record else {
            return Vec::new();
        };
        (record.spreads())
            .filter_map(|spread| self.uses().keyed(spread.at()?))
            .filter(|to| self.kind_of(*to).is_some_and(PartKind::is_record))
            .collect()
    }

    /// The code tile brief of the nodes `keys`: each node with its mark,
    /// its tie rows and its attributes in effect, restated with each name it
    /// reads resolved, and the nodes under it; then what they call and read,
    /// the rules about them, and the design's own types they name.
    ///
    /// # Errors
    /// No key names a node of the design.
    pub(crate) fn tile(&self, keys: &[NodeKey], notes: &Notes) -> Result<String, Error> {
        let found: Vec<NodeKey> = (keys.iter().copied())
            .filter(|key| self.node(*key).is_some())
            .collect();
        if found.is_empty() && !keys.is_empty() {
            return Err(Error(crate::error::Failed::NoKeys(keys.to_vec())));
        }
        let mut brief = Brief::new(self);
        let mut heads = Vec::new();
        let mut out = String::new();
        for key in &found {
            let (Some(node), Some((at, _))) = (self.node(*key), self.located(*key)) else {
                continue;
            };
            let name = self.shown(*key).cited();
            heads.push(name.to_string());
            let _ = writeln!(out, "\n## {} {name}  {at}", node.kind.name());
            if let Some(mark) = self.mark(*key, Marked::All) {
                let _ = writeln!(out, "{mark}");
            }
            for line in notes.under(*key) {
                let _ = writeln!(out, "{}", fair_base::Plainly(line));
            }
            for line in self.attributes(*key) {
                let _ = writeln!(out, "attribute: {line}");
            }
            out += &brief.restate(*key, 0);
        }
        let shown: BTreeSet<NodeKey> = found.iter().flat_map(|key| self.under(*key)).collect();
        let uses = self.uses();
        let called: BTreeSet<NodeKey> = (shown.iter())
            .flat_map(|key| uses.reads(*key))
            .filter(|key| !shown.contains(key))
            .filter(|key| self.kind_of(*key).is_some_and(PartKind::is_called))
            .collect();
        if !called.is_empty() {
            out += "\n## what they call and read\n";
            out += &brief.restated(&called);
        }
        let rules: BTreeSet<NodeKey> = (shown.iter())
            .flat_map(|key| uses.readers(*key))
            .filter(|key| !shown.contains(key))
            .filter(|key| self.kind_of(*key).is_some_and(PartKind::is_rule))
            .collect();
        if !rules.is_empty() {
            out += "\n## rules about them\n";
            out += &brief.restated(&rules);
        }
        let mut all = found.clone();
        all.extend(called);
        all.extend(rules);
        let types = self.types_named(&[all]).pop().unwrap_or_default();
        let types: Vec<NodeKey> = types
            .into_iter()
            .filter(|key| !shown.contains(key))
            .collect();
        if !types.is_empty() {
            out += "\n## types they name\n";
            for key in types {
                let head = self.head(key).unwrap_or_default();
                let _ = writeln!(out, "{}: {head}", self.shown(key).cited());
            }
        }
        Ok(format!("# tile brief: {}\n{out}", heads.join(", ")))
    }

    /// The first non-comment line of the node `key` as written, with any trailing `#` comment stripped.
    #[must_use]
    pub fn head(&self, key: NodeKey) -> Option<&str> {
        self.written(key)
            .and_then(|text| strip_fair_comments(text).into_iter().next())
    }

    /// Each attribute in effect on the node `key`: its text, and each node
    /// it comes from with where that is written.
    pub(crate) fn attributes(&self, key: NodeKey) -> Vec<Attribute> {
        let model = self.modelled();
        let Some(node) = self.uses().node(key) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (_, chain) in model.effects_at(node) {
            let mut text = None;
            let mut from = Vec::new();
            for written in &chain {
                let span = model.span(written.at());
                let Some(at) = self.keyed().located(span) else {
                    continue;
                };
                if text.is_none() {
                    text = self.keyed().attribute(written.at());
                }
                let by = self.uses().keyed(written.on());
                from.push(AttributeSource {
                    holder: by.map(|key| self.shown(key)),
                    at,
                });
            }
            if let Some(text) = text {
                out.push(Attribute { text, from });
            }
        }
        out
    }

    /// The reviewer's brief of the whole change from `before`: what changed
    /// by key, the findings of the steps, machines and model checks it adds
    /// and removes, and the nodes it makes provisional.
    #[must_use]
    pub fn review(&self, before: &Design, _notes: &Notes, _before_notes: &Notes) -> ReviewBrief {
        let mut out = String::from("# review brief\n\n## changes by id\n");
        for line in self.changes(before).iter().flat_map(Described::lines) {
            let _ = writeln!(out, "{line}");
        }
        out += "\n## rules and worlds it moves\n";
        let moved = |design: &Design| {
            (design.unjoined().findings())
                .filter(|f| fair_check::is_proved_code(f.key().code) && f.severity().shown())
                .map(|f| (f.key().clone(), f.to_string()))
                .collect::<BTreeMap<FindingKey, String>>()
        };
        let (was, now) = (moved(before), moved(self));
        for (key, shown) in &was {
            if !now.contains_key(key) {
                let _ = writeln!(out, "- {shown}");
            }
        }
        for (key, shown) in &now {
            if !was.contains_key(key) {
                let _ = writeln!(out, "+ {shown}");
            }
        }
        out += "\n## newly provisional\n";
        for (key, _) in self.keyed().fingerprints() {
            let was = before.node(key).is_some() && before.mark(key, Marked::All).is_some();
            if !was && let Some(mark) = self.mark(key, Marked::All) {
                let _ = writeln!(out, "{}: {mark}", self.shown(key).cited());
            }
        }
        ReviewBrief(out)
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
        if let Some(missing) = (covered.parts().iter()).find(|part| self.part(part).is_none()) {
            return Err(Error(crate::error::Failed::NoPart(missing.clone())));
        }
        let parts = self.parts();
        let mut used: BTreeSet<NodeKey> = BTreeSet::new();
        let mut sections = Vec::new();
        // A reader of exported nodes alone sees another folder's exports, each with what is under it.
        let sees = |part: &&&Part| {
            let Some(node) = part.as_node() else {
                return false;
            };
            covered.sees(part.file.folder(), self.keyed().is_top_exported(node.key))
        };
        let is_covered = |part: &&Part| covered.parts().contains(&part.key());
        for cover in parts.iter().filter(is_covered) {
            for run in self.runs(parts, cover) {
                let keys: Vec<NodeKey> = (run.members.iter())
                    .filter(sees)
                    .filter_map(|part| part.as_node().map(|node| node.key))
                    .filter(|key| used.insert(*key))
                    .collect();
                if keys.is_empty() {
                    continue;
                }
                let mut body = self.facts(&run.own, &keys, covered);
                let under: Vec<_> = keys.iter().flat_map(|key| notes.under(*key)).collect();
                if !under.is_empty() {
                    body.push('\n');
                    for line in under {
                        let _ = writeln!(body, "{}", fair_base::Plainly(line));
                    }
                }
                sections.push(Section {
                    lead: run.lead,
                    name: run.name,
                    keys,
                    body,
                });
            }
        }
        Ok(sections)
    }

    /// The lines of the folder `dir`'s own, under no node, in file order.
    fn folder_lines(&self, dir: &fair_base::FolderPath) -> Vec<String> {
        let text = self.keyed().folder_text(dir).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    /// The design facts of a section: the folder's own lines `own`, then
    /// each node of `keys` with its own lines, indented by how deep it sits
    /// among them, then the provisional marks its reader is told: a reader
    /// of exported nodes only the holes, a reader of internals all but
    /// what rules owe.
    fn facts(&self, own: &[String], keys: &[NodeKey], covered: Covered<'_>) -> String {
        let mut out = String::from("```fair\n");
        for line in own {
            let _ = writeln!(out, "{line}");
        }
        let mut marks = String::new();
        for key in keys {
            let depth = self
                .keyed()
                .ancestors(*key)
                .take_while(|up| keys.contains(up))
                .count();
            for line in self.written(*key).unwrap_or_default().lines() {
                let _ = writeln!(out, "{}{line}", "  ".repeat(depth));
            }
            if let Some(mark) = self.mark(*key, Marked::to(covered)) {
                let _ = writeln!(marks, "- `{}`: {mark}", self.shown(*key).cited());
            }
        }
        out += "```\n";
        if !marks.is_empty() {
            out += "\nProvisional:\n";
            out += &marks;
        }
        out
    }
}

/// A tile brief as it is written: each name restated once.
struct Brief<'d> {
    design: &'d Design,
    said: BTreeSet<(String, NodePath)>,
}

impl<'d> Brief<'d> {
    fn new(design: &'d Design) -> Brief<'d> {
        Brief {
            design,
            said: BTreeSet::new(),
        }
    }

    /// Each of `keys` with where it is written and its mark, restated one
    /// level in.
    fn restated(&mut self, keys: &BTreeSet<NodeKey>) -> String {
        let mut out = String::new();
        for key in keys {
            let Some((at, _)) = self.design.located(*key) else {
                continue;
            };
            let mark = self.design.mark(*key, Marked::All);
            let mark = mark.map_or(String::new(), |m| format!("  [{m}]"));
            let _ = writeln!(out, "{} {at}{mark}", self.design.shown(*key).cited());
            out += &self.restate(*key, 1);
        }
        out
    }

    /// The node `key` restated at `depth`: its own lines, each name they
    /// read with what it names, and the nodes under it the same way, a case
    /// with the earlier cases it comes after.
    fn restate(&mut self, key: NodeKey, depth: usize) -> String {
        let design = self.design;
        let pad = "  ".repeat(depth);
        let mut out = String::new();
        for line in strip_fair_comments(design.written(key).unwrap_or_default()) {
            let _ = writeln!(out, "{pad}{line}");
        }
        for (written, definition) in self.names(key) {
            let _ = writeln!(out, "{pad}    {written} = {definition}");
        }
        let mut earlier: Vec<String> = Vec::new();
        for child in design.children(key) {
            let Some(child) = child.as_node().map(|node| node.key) else {
                continue;
            };
            let case = design.kind_of(child).is_some_and(PartKind::is_case);
            let mut text = self.restate(child, depth + 1);
            if case {
                if !earlier.is_empty() {
                    let after = format!("  [and not: {}]", earlier.join("; "));
                    if let Some(end) = text.find('\n') {
                        text.insert_str(end, &after);
                    }
                }
                earlier.push(design.head(child).unwrap_or_default().trim().to_owned());
            }
            out += &text;
        }
        out
    }

    /// Each name the node `key`'s own lines read that the brief has not
    /// restated, with what it names. No name of a type is restated, std's
    /// included. The design's own types are left to the list at the brief's
    /// end.
    fn names(&mut self, key: NodeKey) -> Vec<(String, String)> {
        let design = self.design;
        let model = design.modelled();
        let mut out = Vec::new();
        let above = design.above(key);
        for one in design.uses().within(key).filter(|one| !one.declares) {
            let Some(named) = model.named_at(one.node) else {
                continue;
            };
            let is_type = named.kind().is_type();
            if is_type || one.to.is_some_and(|to| above.contains(&to)) {
                continue;
            }
            let written = one.written.to_string();
            let path = named.path();
            if !self.said.insert((written.clone(), path.clone())) {
                continue;
            }
            let own = named.at().and_then(|node| design.key_at(node));
            let path = path.word();
            let definition = match own.and_then(|own| design.head(own)) {
                Some(head) => format!("{path}: {head}"),
                None => format!("{path}: {}", named.kind().text()),
            };
            out.push((written, definition));
        }
        out
    }
}

/// The runs of parts the part `cover` covers: a folder's loose nodes and
/// then each of its sections, or one node or section and the nodes under it.
impl Design {
    pub(crate) fn runs<'p>(&'p self, parts: &'p [Part], cover: &Part) -> Vec<Run<'p>> {
        let section = |key: NodeKey| -> Run<'p> {
            let path = self.label(key).and_then(NodeLabel::path);
            let name = match path {
                Some(path) => NodeName::from(NodePath::under([], path.last().clone())),
                None => NodeName::from(key),
            };
            Run {
                lead: PartKey::Section(key),
                own: Vec::new(),
                name,
                members: self.keyed().section_members(key),
            }
        };
        if let Some(dir) = cover.as_folder() {
            let nodes: Vec<(&'p Part, &'p NodePart)> = (parts.iter())
                .filter_map(|part| Some((part, part.as_node()?)))
                .collect();
            let group = PartKey::Folder(dir.clone());
            let mine = |node: &&(&'p Part, &'p NodePart)| node.1.in_group(&group);
            let loose: Vec<&Part> = (nodes.iter().filter(mine))
                .filter(|(_, node)| !node.kind.is_section())
                .map(|(part, _)| *part)
                .collect();
            let mut out = vec![Run {
                lead: PartKey::Folder(dir.clone()),
                own: self.folder_lines(dir),
                name: NodeName::from(NodePath::under([], dir.name())),
                members: loose,
            }];
            let sections = (nodes.iter().filter(mine)).filter(|(_, node)| node.kind.is_section());
            for (_, node) in sections {
                out.push(section(node.key));
            }
            return out;
        }
        (cover.as_node()).map_or_default(|node| vec![section(node.key)])
    }
}

/// Strips `#` comments from `.fair` source lines outside string literals (`"..."`),
/// omitting lines that become blank after stripping.
pub(crate) fn strip_fair_comments(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for line in text.lines() {
        let bytes = line.as_bytes();
        let mut i = 0;
        let mut in_string = false;
        let mut comment_at = None;
        while i < bytes.len() {
            if in_string {
                if bytes[i] == b'\\' {
                    i += 2;
                } else {
                    if bytes[i] == b'"' {
                        in_string = false;
                    }
                    i += 1;
                }
            } else if bytes[i] == b'"' {
                in_string = true;
                i += 1;
            } else if bytes[i] == b'#' {
                comment_at = Some(i);
                break;
            } else {
                i += 1;
            }
        }
        match comment_at {
            Some(at) => {
                let kept = line[..at].trim_end();
                if !kept.is_empty() {
                    out.push(kept);
                }
            }
            None => out.push(line),
        }
    }
    out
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
        let src = "\
# leading comment
pub const tag: text = \"# not a comment\" # trailing comment
  # indented comment
pub fn f(x: int) = x + 1 # inline
";
        let stripped = strip_fair_comments(src);
        assert_eq!(
            stripped,
            vec![
                "pub const tag: text = \"# not a comment\"",
                "pub fn f(x: int) = x + 1",
            ]
        );
    }
}
