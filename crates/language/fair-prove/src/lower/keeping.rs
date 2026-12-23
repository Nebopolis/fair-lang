//! Whether a question keeps the rules of the step's calls.

use super::Source;

/// Whether a question keeps the rules of the calls of the step it is
/// asked across among its givens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeepsCalls {
    /// It keeps them.
    Kept,
    /// It leaves them out.
    Left,
}

impl KeepsCalls {
    /// Whether it keeps `given`: every given where it keeps the calls'
    /// rules, else every given but those rules.
    pub(crate) fn keeps_given(self, given: &Source<'_>, defines: bool) -> bool {
        given.is_kept(matches!(self, KeepsCalls::Kept), defines)
    }
}
