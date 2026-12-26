//! The codes of the findings the model states beside fair-names' and
//! fair-elab's own: the shape of a design's machines. The checks that state
//! more of a kind name these.

use fair_base::{Codes, DeclaredCode};

/// Every kind of finding this crate declares, in the order the reference
/// lists them.
pub const KINDS: &[&[&DeclaredCode]] = &[MachinesCode::DECLARED];

/// The codes of the `machines` kind: a machine's pairs, states and
/// refinement.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "machines")]
pub enum MachinesCode {
    /// A machine whose states, events, `over` or target are not of their form.
    #[codes(code = "shape", severity = Error)]
    Shape,
    /// A pair taken only while a guard holds, with nothing said otherwise.
    #[codes(code = "unhandled", severity = Warning)]
    Unhandled,
    /// Two transitions that take one pair.
    #[codes(code = "overlap", severity = Error)]
    Overlap,
    /// A transition that leaves a terminal state.
    #[codes(code = "terminal", severity = Error)]
    Terminal,
    /// A case a case above it covers.
    #[codes(code = "shadowed", severity = Warning)]
    Shadowed,
    /// A state the initial state does not reach.
    #[codes(code = "unreachable", severity = Warning)]
    Unreachable,
    /// A state that is not terminal and that no transition leaves.
    #[codes(code = "dead_end", severity = Warning)]
    DeadEnd,
    /// A machine that can come to where it goes on to no end, or, where it has
    /// none, to no other state.
    #[codes(code = "no_end", severity = Warning)]
    NoEnd,
    /// A machine of which the checker cannot decide whether it can always go on
    /// to an end.
    #[codes(code = "end_undecided", severity = Note)]
    EndUndecided,
    /// A machine that breaks the one it refines.
    #[codes(code = "refines", severity = Error)]
    Refines,
    /// A pair, a state or an overlap the checker cannot decide.
    #[codes(code = "undecided", severity = Warning)]
    Undecided,
}
