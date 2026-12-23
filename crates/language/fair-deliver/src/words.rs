//! A finding's words: what they name, the foundation's values or a layer or
//! a check, and the crate whose code states them.

use fair_base::{
    Cited, CommitId, NodeKey, NodePath, OwnCrate, RepoDir, RepoPath, Uncited, WordsOf,
};

use crate::{CheckName, LayerName};

/// A finding's words, by the crate whose code states it: the language's, a target's for its layers' checks, or the project's. The language sits below the layer contract, so it names no layer as an author; the layer a finding is of is its code's kind and its place.
pub type FindingWords = WordsOf<FindingCites, OwnCrate>;

/// Each kind a finding names, which only [`FindingCites`]' own answers match.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Cites {
    /// A foundation value: a file, a node, a key or a commit.
    Base(Cited),
    /// A layer.
    Layer(LayerName),
    /// A check a design declares.
    Check(CheckName),
}

/// What a finding's words name: the foundation's values, a layer or a check. Made by `From` of each. A reader asks it, through [`fair_base::Citation`] and [`fair_base::Word`], its phrase, its kind, what it opens and its mark's word, and none reads its kind's value.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct FindingCites(Cites);

/// A finding that names a foundation value cites it.
impl From<Cited> for FindingCites {
    fn from(base: Cited) -> FindingCites {
        FindingCites(Cites::Base(base))
    }
}

/// A finding that names a foundation value cites it: a file, a node by its path or its key, or a commit.
macro_rules! base_cites {
    ($($value:ty),+) => {$(
        impl From<$value> for FindingCites {
            fn from(value: $value) -> FindingCites {
                FindingCites(Cites::Base(Cited::from(value)))
            }
        }
    )+};
}

base_cites!(RepoPath, RepoDir, NodePath, NodeKey, CommitId);

/// A finding that names a layer cites it.
impl From<LayerName> for FindingCites {
    fn from(layer: LayerName) -> FindingCites {
        FindingCites(Cites::Layer(layer))
    }
}

/// A finding that names a check cites it.
impl From<CheckName> for FindingCites {
    fn from(check: CheckName) -> FindingCites {
        FindingCites(Cites::Check(check))
    }
}

/// A text that names nothing names none of these.
impl From<Uncited> for FindingCites {
    fn from(none: Uncited) -> FindingCites {
        match none {}
    }
}

fair_base::citation_sum!(FindingCites(Cites) {
    Layer(LayerName),
    Check(CheckName),
    Base(Cited),
});
