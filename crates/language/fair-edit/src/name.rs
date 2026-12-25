//! How a person or a worker names a node, sealed.

use std::fmt;
use std::num::NonZeroU32;

use fair_base::{Cited, DesignPath, Is, Name, NodeKey, NodePath};

#[derive(Clone, PartialEq, Eq, Debug, fair_base::Leaf, Is)]
#[is(on = NodeName)]
enum Naming {
    /// By its key.
    Key(NodeKey),
    /// By its path from the design folder.
    Path(NodePath),
    /// By its own name, which only one node may end in.
    Last(Name),
    /// By eight letters that spell a key and a name both, which only the
    /// design's parts tell apart: the key where one holds it, else the name.
    KeyOrLast(NodeKey, Name),
}

/// How a person or a worker names a node. Words become one only through
/// the language's one reader, and a caller outside the crate makes one
/// only from a key or a path it holds typed.
#[derive(Clone, Debug, fair_base::Leaf, fair_base::SavedWord, fair_base::TextSchema)]
pub struct NodeName(Naming);

impl NodeName {
    /// How `path`, as a person wrote it, names a node: a path of one step by its own name, or by the key its eight letters spell where one holds it, and a longer path by the path. The one rule of the words that name a node, which `FromStr` reads through.
    #[must_use]
    pub fn written(path: &NodePath) -> NodeName {
        if let [only] = path.steps() {
            return NodeName(match only.as_str().parse::<NodeKey>().ok() {
                Some(key) => Naming::KeyOrLast(key, only.clone()),
                None => Naming::Last(only.clone()),
            });
        }
        NodeName(Naming::Path(path.clone()))
    }

    /// How a person reads this name: a key bare, as [`Cited`] writes one, a path, or a name.
    #[must_use]
    pub fn cited(&self) -> Cited {
        match &self.0 {
            Naming::Key(key) | Naming::KeyOrLast(key, _) => Cited::from(*key),
            Naming::Path(path) => Cited::from(path.clone()),
            Naming::Last(name) => Cited::from(NodePath::under([], name.clone())),
        }
    }

    /// The path it names, none for a key or a name.
    #[must_use]
    pub(crate) fn as_path(&self) -> Option<&NodePath> {
        match &self.0 {
            Naming::Path(path) => Some(path),
            Naming::Key(_) | Naming::Last(_) | Naming::KeyOrLast(..) => None,
        }
    }

    /// The node it names: by its key through `keyed`, else among `nodes`,
    /// each given as its path where it has one and what the caller wants
    /// of it, by its path, or by its own name, the node whose path is that
    /// name alone, else the one path that ends in it. None where it names
    /// none or several. The one rule by which a name names a node.
    pub fn pick<'p, T>(
        &self,
        keyed: impl Fn(NodeKey) -> Option<T>,
        nodes: &(impl Iterator<Item = (&'p NodePath, T)> + Clone),
    ) -> Option<T> {
        let one = |want: &dyn Fn(&NodePath) -> bool| {
            let mut found = (nodes.clone())
                .filter(|(path, _)| want(path))
                .map(|(_, node)| node);
            match (found.next(), found.next()) {
                (Some(node), None) => Some(node),
                _ => None,
            }
        };
        let last = |name: &Name| {
            one(&|path| path.steps() == std::slice::from_ref(name))
                .or_else(|| one(&|path| path.last() == name))
        };
        match &self.0 {
            Naming::Key(key) => keyed(*key),
            Naming::KeyOrLast(key, name) => keyed(*key).or_else(|| last(name)),
            Naming::Last(name) => last(name),
            Naming::Path(path) => one(&|at| at == path),
        }
    }
}

/// Words a person or a worker writes for a node, read where they are given, before any design names them: a key behind [`NodeKey::MARK`], a key, a path, or a name.
impl std::str::FromStr for NodeName {
    type Err = fair_base::Unparsed;

    fn from_str(words: &str) -> Result<NodeName, Self::Err> {
        let text = words.trim();
        let bad = || fair_base::Unparsed::new("key, path or name of a node", text);
        if let Some(key) = text.strip_prefix(NodeKey::MARK) {
            return key
                .parse()
                .map(Naming::Key)
                .map(NodeName)
                .map_err(|_| bad());
        }
        if let Ok(path) = text.parse::<NodePath>() {
            return Ok(NodeName::written(&path));
        }
        text.parse()
            .map(Naming::Key)
            .map(NodeName)
            .map_err(|_| bad())
    }
}

impl From<NodeKey> for NodeName {
    fn from(key: NodeKey) -> NodeName {
        NodeName(Naming::Key(key))
    }
}

impl From<NodePath> for NodeName {
    fn from(path: NodePath) -> NodeName {
        NodeName(Naming::Path(path))
    }
}

impl From<NodeName> for Cited {
    fn from(name: NodeName) -> Cited {
        name.cited()
    }
}

/// The name as the language's reader reads it back: a key behind its mark,
/// eight letters as written, a path, or a name. Where a person reads it,
/// write [`NodeName::cited`] instead.
impl fair_base::Word for NodeName {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match &self.0 {
            Naming::Key(key) => write!(f, "{}{key}", NodeKey::MARK),
            Naming::KeyOrLast(key, _) => write!(f, "{key}"),
            Naming::Path(path) => write!(f, "{path}"),
            Naming::Last(name) => write!(f, "{name}"),
        })
    }
}

/// How a person or a worker names a doubted node: `FILE:LINE` under the design folder,
/// or the path or name of a doubted named node.
#[derive(Clone, PartialEq, Eq, Debug, fair_base::SavedWord, fair_base::TextSchema)]
pub struct DoubtedTarget(pub(crate) DoubtedPick);

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum DoubtedPick {
    /// A file and first line under the design folder.
    At(DesignPath, NonZeroU32),
    /// A node name or path.
    Named(NodeName),
}

impl std::str::FromStr for DoubtedTarget {
    type Err = fair_base::Unparsed;

    fn from_str(words: &str) -> Result<DoubtedTarget, Self::Err> {
        let text = words.trim();
        if let Some((file, line)) = text.rsplit_once(':')
            && let Ok(file) = file.parse::<DesignPath>()
            && let Ok(line) = line.parse::<NonZeroU32>()
        {
            return Ok(DoubtedTarget(DoubtedPick::At(file, line)));
        }
        let path: NodePath = text
            .parse()
            .map_err(|_| fair_base::Unparsed::new("FILE:LINE or node path", text))?;
        Ok(DoubtedTarget(DoubtedPick::Named(NodeName::written(&path))))
    }
}

impl fair_base::Word for DoubtedTarget {
    fn word(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match &self.0 {
            DoubtedPick::At(file, line) => write!(f, "{file}:{line}"),
            DoubtedPick::Named(name) => fmt::Display::fmt(&name.word(), f),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_name_round_trips_and_rejects_invalid_text() {
        let key: NodeKey = "q7k2m9xa".parse().unwrap();
        let path: NodePath = "jobs.job".parse().unwrap();
        let cases = [
            NodeName::from(key),
            NodeName::from(path),
            "jobs".parse().unwrap(),
            "ab23cd45".parse().unwrap(),
            "abcdefgh".parse().unwrap(),
        ];
        for name in cases {
            let shown = name.to_string();
            let back: NodeName = shown.parse().expect("displayed NodeName parses back");
            assert_eq!(back, name, "{shown}");
        }

        let err: fair_base::Unparsed = "not a node!".parse::<NodeName>().unwrap_err();
        assert_eq!(
            err,
            fair_base::Unparsed::new("key, path or name of a node", "not a node!")
        );
        assert!("".parse::<NodeName>().is_err());
        assert!("@notakey".parse::<NodeName>().is_err());
    }
}
