//! The finding codes names states: `NamesCode` and `CheckCode`.

use std::fmt;

use fair_base::{CodeKind, Codes, DeclaredCode, Name};
use fair_lang_base::{Diagnosed, Leaf};

/// Every kind of finding this crate declares, in the order the reference
/// lists them.
pub const KINDS: &[&[&DeclaredCode]] = &[NamesCode::DECLARED];

/// What an accept or a check field names: every code of a kind, by the word its codes are
/// spelled under, or one code. Only [`CheckCode::read`] builds one from
/// registered codes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct CheckCode(CheckCodeKind);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
enum CheckCodeKind {
    /// Every code spelled under the word.
    Kind(CodeKind),
    /// One code.
    Code(&'static DeclaredCode),
}

impl CheckCode {
    /// What the names of a path spell, `[word]` or `[word, code]`, among
    /// `codes`; or `None`.
    #[must_use]
    pub(crate) fn read(names: &[&Name], codes: &[&'static DeclaredCode]) -> Option<CheckCode> {
        match names {
            [word] => codes
                .iter()
                .find(|each| each.is_word(word))
                .map(|each| CheckCode(CheckCodeKind::Kind(each.kind()))),
            [word, code] => codes
                .iter()
                .find(|each| each.matches(word, code))
                .map(|each| CheckCode(CheckCodeKind::Code(each))),
            _ => None,
        }
    }

    /// Whether it names `code`, or the kind `code` is of.
    #[must_use]
    pub fn takes(self, code: &DeclaredCode) -> bool {
        match self.0 {
            CheckCodeKind::Kind(kind) => code.kind() == kind,
            CheckCodeKind::Code(own) => own == code,
        }
    }
}

impl CheckCode {
    /// Whether it names the code spelled `spelled`, `word.code`, as [`DeclaredCode`]'s display writes it, or the kind that code is spelled under.
    #[must_use]
    pub fn takes_spelled(self, spelled: &str) -> bool {
        match self.0 {
            CheckCodeKind::Kind(kind) => spelled.split_once('.').is_some_and(|(word, rest)| {
                !rest.is_empty() && !rest.contains('.') && word == kind.to_string()
            }),
            CheckCodeKind::Code(own) => own.to_string() == spelled,
        }
    }
}

impl fmt::Display for CheckCode {
    /// `word` or `word.code`, as an accept writes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            CheckCodeKind::Kind(kind) => kind.fmt(f),
            CheckCodeKind::Code(code) => code.fmt(f),
        }
    }
}

/// The codes of the `names` kind: names and ids.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "names")]
pub enum NamesCode {
    /// A name that names nothing in scope.
    #[codes(code = "unresolved", severity = Error)]
    Unresolved,
    /// A name from another folder that is not marked `pub`.
    #[codes(code = "private", severity = Error)]
    Private,
    /// A name declared twice in a folder.
    #[codes(code = "twice", severity = Error)]
    Twice,
    /// Two nodes, folders, states or std modules a file sees under one name, or
    /// a name that is a word of the language.
    #[codes(code = "clash", severity = Error)]
    Clash,
    /// Folders that import each other.
    #[codes(code = "cycle", severity = Error)]
    Cycle,
    /// A node with no row in the ids table.
    #[codes(code = "no_row", severity = Error)]
    NoRow,
    /// A node that could own any of several rows.
    #[codes(code = "row_ambiguous", severity = Warning)]
    RowAmbiguous,
    /// An id on more than one row.
    #[codes(code = "shared_id", severity = Error)]
    SharedId,
    /// A row whose node is gone.
    #[codes(code = "stale_row", severity = Note)]
    StaleRow,
    /// A node renamed, and its row followed.
    #[codes(code = "renamed", severity = Note)]
    Renamed,
    /// A fault of the checker itself: a name it gave two answers, or none.
    #[codes(code = "internal", severity = Error)]
    Internal,
    /// A fault of the checker itself: a name every stage left unresolved.
    #[codes(code = "left", severity = Error)]
    Left,
    /// A `given` mark the checker does not read as written.
    #[codes(code = "mark", severity = Error)]
    Mark,
    /// A value of CHECK that names no check kind or code.
    #[codes(code = "check", severity = Error)]
    Check,
    /// A bare name of more than one declaration in scope, such as a variant
    /// of more than one enum.
    #[codes(code = "ambiguous", severity = Error)]
    Ambiguous,
    /// A function or an effect reached from machines over instances of
    /// different types.
    #[codes(code = "instances", severity = Error)]
    Instances,
    /// A record of no field that another takes, which is a capability an
    /// interface states.
    #[codes(code = "interface", severity = Error)]
    Interface,
}

#[cfg(test)]
mod tests {
    use super::{CheckCode, CheckCodeKind, NamesCode};

    #[test]
    fn takes_spelled_requires_single_non_empty_code_segment() {
        let kind = CheckCode(CheckCodeKind::Kind(NamesCode::DECLARED[0].kind()));
        assert!(kind.takes_spelled("names.unresolved"));
        assert!(!kind.takes_spelled("names."));
        assert!(!kind.takes_spelled("names.a.b"));
        assert!(!kind.takes_spelled("names"));
        assert!(!kind.takes_spelled("other.unresolved"));
    }
}
