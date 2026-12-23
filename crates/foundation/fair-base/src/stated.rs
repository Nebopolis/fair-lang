//! A finding a crate states about a design: its declared code, where it
//! sits, what within that place it is about, and its sentence in the stating
//! crate's words. The language places, keys, checks against its declarations,
//! and weighs each stated finding.

use std::fmt;

use crate::{Citation, Cited, DeclaredCode, Located, NodeKey, OwnCrate, Word, WordsOf};

/// Where a crate states a finding about a design: on a design file or a line
/// of one that is no keyed node's, or on a keyed node, whose file and line
/// the design knows.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StatedAt {
    /// A design file, `.fair` or a table, as a whole or at a line, such as
    /// a table's row.
    At(Located),
    /// A keyed node.
    Node(NodeKey),
}

/// A row's key as a stated finding names it: one line of text, which only shows.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RowKey(String);

impl RowKey {
    /// The key of the row a caller's key `key` names, its word with each line break a space.
    #[must_use]
    pub fn of(key: &impl Word) -> RowKey {
        RowKey(key.word().to_string().replace(['\n', '\r'], " "))
    }
}

/// The caller's key's word.
impl Word for RowKey {
    fn word(&self) -> impl fmt::Display + '_ {
        self.0.as_str()
    }
}

/// What within its place a stated finding is about: the place as a whole, or
/// one row by a key unique for its code within its file.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct StatedSubject(Option<RowKey>);

impl StatedSubject {
    /// The place as a whole.
    pub const WHOLE: StatedSubject = StatedSubject(None);

    /// The row `row`, unique for its finding code within its file.
    #[must_use]
    pub const fn row(row: RowKey) -> StatedSubject {
        StatedSubject(Some(row))
    }

    /// The row's key, none when the finding is about the place as a whole.
    #[must_use]
    pub fn into_row(self) -> Option<RowKey> {
        self.0
    }
}

/// A finding a crate states about a design, under a code it declares: its
/// code, where it sits, what there it is about, and its sentence in the
/// stating crate's words. The language checks the code against its loaded
/// declarations, places the finding, and weighs it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StatedFinding<R = Cited> {
    code: &'static DeclaredCode,
    at: StatedAt,
    subject: StatedSubject,
    text: WordsOf<R, OwnCrate>,
}

impl<R> StatedFinding<R> {
    /// A finding of `code`, at `at` and about `subject` there, saying `text`,
    /// the stating crate's words.
    #[must_use]
    pub const fn new(
        code: &'static DeclaredCode,
        at: StatedAt,
        subject: StatedSubject,
        text: WordsOf<R, OwnCrate>,
    ) -> StatedFinding<R> {
        StatedFinding {
            code,
            at,
            subject,
            text,
        }
    }

    /// Its code, place, subject and sentence.
    #[must_use]
    pub fn into_parts(
        self,
    ) -> (
        &'static DeclaredCode,
        StatedAt,
        StatedSubject,
        WordsOf<R, OwnCrate>,
    ) {
        (self.code, self.at, self.subject, self.text)
    }

    /// It with each citation widened into `R2`.
    #[must_use]
    pub fn widen<R2: From<R>>(self) -> StatedFinding<R2>
    where
        R: Citation,
    {
        StatedFinding {
            code: self.code,
            at: self.at,
            subject: self.subject,
            text: self.text.widen(),
        }
    }
}
