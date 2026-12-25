//! How a break is said.

use fair_base::{Cited, CitedText};

/// A break in words: a sentence of its own, or what a goal's own sentence
/// shows of its break.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Phrase {
    /// A whole sentence.
    Sentence(CitedText<Cited>),
    /// What the goal's sentence shows.
    Of(CitedText<Cited>),
}

impl Phrase {
    /// The same phrase with its text carried through `by`.
    pub(crate) fn map(self, mut by: impl FnMut(&str) -> String) -> Phrase {
        todo!()
    }
}
