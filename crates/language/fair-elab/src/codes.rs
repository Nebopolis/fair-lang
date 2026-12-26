//! The codes of the findings elaboration states: the coverage of a `match`
//! or a function's cases.

use fair_base::{Codes, DeclaredCode};

/// Every kind of finding this crate declares, in the order the reference
/// lists them.
pub const KINDS: &[&[&DeclaredCode]] = &[MatchesCode::DECLARED];

/// The codes of the `matches` kind: the coverage of a `match` or a
/// function's cases.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "matches")]
pub(crate) enum MatchesCode {
    /// Cases that leave values uncovered.
    #[codes(code = "uncovered", severity = Error)]
    Uncovered,
    /// A case the cases above it cover.
    #[codes(code = "shadowed", severity = Warning)]
    Shadowed,
    /// Cases whose cover rests on a case whose values the checker cannot list.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}
