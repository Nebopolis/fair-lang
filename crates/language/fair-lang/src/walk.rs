//! A design read from its entrypoints down, one layer at a time.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fair_base::NodeKey;
use fair_edit::NodePart;
use fair_syntax::{PartKind, SaysBy};

use crate::region::Regions;
use crate::{Design, NodeAt, Region};

/// What a design says without computing or showing it, so that a reader has to
/// trust it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Trust {
    /// A fact of the outside world.
    Assumed,
    /// A function, an op or a const whose value the design bounds or only
    /// names.
    Stated,
    /// An op each provider of its interface gives.
    Provided,
    /// A value the design leaves open.
    Open,
}

impl fmt::Display for Trust {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Trust::Assumed => "a fact of the outside world",
            Trust::Stated => "stated, not computed",
            Trust::Provided => "given by each provider",
            Trust::Open => "left open",
        })
    }
}

/// A node with its first line, and why it is to be trusted where it is.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Headed {
    at: NodeAt,
    head: String,
    trust: Option<Trust>,
}

impl fmt::Display for Headed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.at)?;
        if let Some(trust) = self.trust {
            write!(f, " ({trust})")?;
        }
        write!(f, ": {}", self.head)
    }
}

/// One step of a walk through a design.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Walk(Walked);

#[derive(Clone, PartialEq, Eq, Debug)]
enum Walked {
    Layers(Layers),
    Layer(Box<Layer>),
}

/// The nodes of a folder or a section by how far they are from an entrypoint.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Layers {
    /// The entrypoints first: each node, with how many rules hold it.
    layers: Vec<Vec<(Headed, usize)>>,
    /// The rules in it that hold none of these.
    rules: Vec<Headed>,
}

/// What nodes read of one another, each way.
#[derive(Default)]
struct Reads {
    down: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
    up: BTreeMap<NodeKey, BTreeSet<NodeKey>>,
}

impl Reads {
    fn add(&mut self, reader: NodeKey, read: NodeKey) {
        self.down.entry(reader).or_default().insert(read);
        self.up.entry(read).or_default().insert(reader);
    }

    /// The nodes that reach `from`, or a node that reaches it, and that no
    /// others reach: one node, or several that read one another.
    fn above(&self, from: NodeKey) -> BTreeSet<NodeKey> {
        let mut at = from;
        loop {
            let above = reached(&self.up, [at]);
            let below = reached(&self.down, [at]);
            match above.difference(&below).next() {
                Some(higher) => at = *higher,
                None => return above,
            }
        }
    }
}

/// The nodes `from`, and each one there is a way to from them.
fn reached(
    ways: &BTreeMap<NodeKey, BTreeSet<NodeKey>>,
    from: impl IntoIterator<Item = NodeKey>,
) -> BTreeSet<NodeKey> {
    let mut met: BTreeSet<NodeKey> = from.into_iter().collect();
    let mut next: Vec<NodeKey> = met.iter().copied().collect();
    while let Some(at) = next.pop() {
        let ways = ways.get(&at).into_iter().flatten();
        next.extend(ways.filter(|to| met.insert(**to)));
    }
    met
}

/// One node, and what a reader opens from it.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Layer {
    at: NodeAt,
    /// Its lines, without the ops under it.
    text: String,
    /// The rules on it that stand elsewhere.
    held: Vec<Headed>,
    /// What it reads that a reader trusts.
    trusts: Vec<Headed>,
    /// What those it reads trust in turn.
    below: Vec<Headed>,
    /// The machines and effects that read it.
    movers: Vec<Headed>,
    /// What it reads that says more.
    opens: Vec<Headed>,
}

impl Design {
    /// One step of a walk: the layers of a folder with those in it, or of the
    /// whole design where no region is given, or one node with what to open
    /// from it.
    #[must_use]
    pub fn walk_from(&self, region: Option<&Region>) -> Walk {
        Walk(match region.map(|region| &region.0) {
            Some(Regions::Node(key)) if self.is_kind(*key, |kind| kind == PartKind::Section) => {
                let members = self.keyed().section_members(*key).into_iter();
                let members: BTreeSet<NodeKey> = members
                    .filter_map(|part| Some(part.as_node()?.key))
                    .collect();
                Walked::Layers(self.layers(|node| members.contains(&node.key)))
            }
            Some(Regions::Node(key)) => Walked::Layer(Box::new(self.layer(*key))),
            Some(Regions::Folder(folder)) => {
                let files: BTreeSet<NodeKey> = (self.parts().iter())
                    .filter(|part| part.file.folder().names().starts_with(folder.names()))
                    .filter_map(|part| Some(part.as_node()?.key))
                    .collect();
                Walked::Layers(self.layers(|node| files.contains(&node.key)))
            }
            None => Walked::Layers(self.layers(|_| true)),
        })
    }

    /// The node `key` with the nodes a reader reads with it: all under it, but
    /// for a type its own lines alone, since each op of it is opened by itself.
    fn read_with(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        if self.is_kind(key, PartKind::is_type) {
            [key].into()
        } else {
            self.under(key)
        }
    }

    /// What a reader of `key` opens from it.
    fn read_from(&self, key: NodeKey) -> BTreeSet<NodeKey> {
        let own = self.read_with(key);
        (own.iter())
            .flat_map(|node| self.uses().reads(*node))
            .map(|node| self.opened(node))
            .filter(|node| !own.contains(node))
            .collect()
    }

    fn layer(&self, key: NodeKey) -> Layer {
        let is_type = self.is_kind(key, PartKind::is_type);
        let under = self.under(key);
        let mut reads = self.read_from(key);
        if is_type {
            let ops = self.keyed().children(key).into_iter();
            reads.extend(ops.filter_map(|part| Some(part.as_node()?.key)));
        }
        let (trusts, opens): (Vec<NodeKey>, Vec<NodeKey>) =
            (reads.iter()).partition(|node| self.trust(**node).is_some());
        let mut met: BTreeSet<NodeKey> = opens.iter().copied().collect();
        let mut next = opens.clone();
        while let Some(at) = next.pop() {
            next.extend(self.read_from(at).into_iter().filter(|to| met.insert(*to)));
        }
        let below = met.into_iter();
        let below = below
            .filter(|node| *node != key && !reads.contains(node) && self.trust(*node).is_some());
        let readers: BTreeSet<NodeKey> = (under.iter())
            .flat_map(|node| self.uses().readers(*node))
            .map(|node| self.opened(node))
            .filter(|node| !under.contains(node))
            .collect();
        let rules = readers
            .iter()
            .filter(|node| self.is_kind(**node, PartKind::is_rule));
        let movers = (readers.iter()).filter(|node| {
            self.is_kind(**node, |kind| {
                matches!(kind, PartKind::Machine | PartKind::Effect)
            })
        });
        let text = if is_type {
            self.keyed().written(key)
        } else {
            self.keyed().whole(key)
        };
        Layer {
            at: self.node_at(key),
            text: text.unwrap_or_default().trim_end().to_owned(),
            held: self.headed(rules.copied()),
            movers: self.headed(movers.copied()),
            below: self.headed(below),
            trusts: self.headed(trusts),
            opens: self.headed(opens),
        }
    }

    /// The layers of the nodes `within` takes, of those that stand under no
    /// node but a section.
    fn layers(&self, within: impl Fn(&NodePart) -> bool) -> Layers {
        let is_rule = |key: NodeKey| self.is_kind(key, PartKind::is_rule);
        let (stated, nodes): (BTreeSet<NodeKey>, BTreeSet<NodeKey>) = (self.parts().iter())
            .filter_map(|part| part.as_node())
            .filter(|node| within(node))
            .filter(|node| node.kind != PartKind::Section && self.top_of(node.key) == node.key)
            .map(|node| node.key)
            .partition(|key| is_rule(*key));
        let mut rules: BTreeMap<NodeKey, BTreeSet<NodeKey>> = BTreeMap::new();
        let mut apart_rules = Vec::new();
        for rule in stated {
            let reads = self.uses().reads(rule);
            let reads: BTreeSet<NodeKey> = reads.map(|read| self.top_of(read)).collect();
            if reads.is_disjoint(&nodes) {
                apart_rules.push(rule);
            }
            for read in reads {
                rules.entry(read).or_default().insert(rule);
            }
        }
        let mut reads = Reads::default();
        for key in &nodes {
            for under in self.under(*key) {
                if is_rule(under) {
                    rules.entry(*key).or_default().insert(under);
                }
                let read = self.uses().reads(under).map(|read| self.top_of(read));
                for read in read.filter(|read| read != key && nodes.contains(read)) {
                    reads.add(*key, read);
                }
            }
        }
        let mut layer = BTreeSet::new();
        let mut apart = nodes.clone();
        while let Some(first) = apart.first() {
            let entry = reads.above(*first);
            for key in reached(&reads.down, entry.iter().copied()) {
                apart.remove(&key);
            }
            // Of nodes that read one another, a reader starts at what others
            // may read.
            let is_open = |key: &NodeKey| self.keyed().is_top_exported(*key);
            let is_any_open = entry.iter().any(is_open);
            layer.extend(entry.into_iter().filter(|key| !is_any_open || is_open(key)));
        }
        let mut left = nodes;
        let mut layers = Vec::new();
        while !layer.is_empty() {
            left.retain(|key| !layer.contains(key));
            let next = (layer.iter())
                .flat_map(|key| reads.down.get(key).into_iter().flatten().copied())
                .filter(|key| left.contains(key))
                .collect();
            let headed = self.headed(std::mem::replace(&mut layer, next)).into_iter();
            let held = headed.map(|one| {
                let count = rules.get(&one.at.key).map_or(0, BTreeSet::len);
                (one, count)
            });
            layers.push(held.collect());
        }
        Layers {
            layers,
            rules: self.headed(apart_rules),
        }
    }

    fn headed(&self, nodes: impl IntoIterator<Item = NodeKey>) -> Vec<Headed> {
        let mut headed: Vec<(Option<fair_base::Located>, Headed)> = (nodes.into_iter())
            .map(|key| {
                let one = Headed {
                    at: self.node_at(key),
                    head: self.head(key).unwrap_or_default().trim().to_owned(),
                    trust: self.trust(key),
                };
                (self.located(key).map(|(at, _)| at), one)
            })
            .collect();
        headed.sort_by(|(left, _), (right, _)| left.cmp(right));
        headed.into_iter().map(|(_, one)| one).collect()
    }

    fn is_kind(&self, key: NodeKey, is: impl Fn(PartKind) -> bool) -> bool {
        self.node(key).is_some_and(|node| is(node.kind))
    }

    /// The node a reader opens to read `key`: itself, or what a case or a
    /// transition is of.
    fn opened(&self, key: NodeKey) -> NodeKey {
        let is_line = |kind| matches!(kind, PartKind::Case | PartKind::Transition);
        let mut at = key;
        while self.is_kind(at, is_line)
            && let Some(parent) = self.node(at).and_then(|node| node.parent)
        {
            at = parent;
        }
        at
    }

    /// The node of a file or a section that `key` is or stands under.
    fn top_of(&self, key: NodeKey) -> NodeKey {
        let mut at = key;
        while let Some(parent) = self.node(at).and_then(|node| node.parent)
            && !self.is_kind(parent, |kind| kind == PartKind::Section)
        {
            at = parent;
        }
        at
    }

    fn trust(&self, key: NodeKey) -> Option<Trust> {
        let node = self.node(key)?;
        if self.keyed().holes().any(|(_, hole)| hole.key == key) {
            return Some(Trust::Open);
        }
        let at = self.uses().node(key)?;
        if node.kind.is_rule() {
            let warrant = self.warranted(key)?;
            return warrant.is_fact().then_some(Trust::Assumed);
        }
        let Some(says) = self.keyed().parsed().says(at) else {
            // A provider's own definition of the op says what it gives.
            let of_interface = (node.parent)
                .is_some_and(|of| self.is_kind(of, |kind| kind == PartKind::Interface));
            let is_provided = node.kind == PartKind::Op && of_interface;
            return is_provided.then_some(Trust::Provided);
        };
        match says.by {
            SaysBy::Nothing | SaysBy::Member { .. } => Some(Trust::Stated),
            SaysBy::Value(_) | SaysBy::Cases | SaysBy::Other => None,
        }
    }
}

fn listed(f: &mut fmt::Formatter<'_>, what: &str, nodes: &[Headed]) -> fmt::Result {
    if nodes.is_empty() {
        return Ok(());
    }
    write!(f, "\n\n{what}:")?;
    nodes.iter().try_for_each(|node| write!(f, "\n  {node}"))
}

impl fmt::Display for Walk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Walked::Layer(layer) => {
                write!(f, "{}", layer.at)?;
                for line in layer.text.lines() {
                    write!(f, "\n  {line}")?;
                }
                listed(f, "held to", &layer.held)?;
                listed(f, "machines and effects that read it", &layer.movers)?;
                listed(f, "trusts", &layer.trusts)?;
                listed(f, "and below, trusts", &layer.below)?;
                listed(f, "open next", &layer.opens)
            }
            Walked::Layers(Layers { layers, rules }) => {
                for (nth, layer) in layers.iter().enumerate() {
                    match nth {
                        0 => write!(f, "layer 1, the entrypoints:")?,
                        _ => write!(f, "\n\nlayer {}, what layer {nth} reads:", nth + 1)?,
                    }
                    for (node, rules) in layer {
                        write!(f, "\n  {node}")?;
                        match rules {
                            0 => {}
                            1 => write!(f, " [1 rule]")?,
                            more => write!(f, " [{more} rules]")?,
                        }
                    }
                }
                if layers.is_empty() {
                    write!(f, "nothing here but rules and attributes")?;
                }
                listed(f, "rules on what stands elsewhere", rules)
            }
        }
    }
}
