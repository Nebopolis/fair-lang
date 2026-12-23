//! A part of std's language reference, sealed: the reference matches it.

use std::fmt;
use std::str::FromStr;

use fair_base::{Name, SavedWord, TextSchema, Unparsed, Word};

use crate::StdModule;

/// The folder of std's modules, as a `use` line and topic name it.
pub(crate) const STD: &str = "std";

/// A language reference topic: `grammar`, `kinds`, `std`, or `std.<name>`.
#[derive(Clone, Debug, PartialEq, Eq, SavedWord, TextSchema)]
pub struct TopicWord(pub(crate) Box<str>);

impl FromStr for TopicWord {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<TopicWord, Unparsed> {
        let trimmed = text.trim();
        let valid = matches!(trimmed, "grammar" | "kinds" | STD)
            || trimmed
                .strip_prefix("std.")
                .is_some_and(|name| name.parse::<Name>().is_ok());
        valid
            .then(|| TopicWord(trimmed.into()))
            .ok_or_else(|| Unparsed::new("reference topic", text))
    }
}

impl Word for TopicWord {
    fn word(&self) -> impl fmt::Display + '_ {
        &*self.0
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Topics {
    /// The index of the topics.
    Index,
    /// The grammar, every form it reads.
    Grammar,
    /// Every code of a finding, with what each is.
    Kinds,
    /// The names each std module declares.
    Std,
    /// One std module's source.
    Module(StdModule),
}

/// A part of std's language reference: the index, the grammar, every code
/// of a finding, std's names, or one std module's source. Only
/// [`Std::topic`](crate::Std::topic) finds one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Topic(pub(crate) Topics);
