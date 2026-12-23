//! Why one item written on a flow's line names nothing a flow carries.

use fair_base::{Cited, CitedText};
use fair_names::symbols::{Group as _, OpId, Sym, Symbols};

/// What a flow's line names that no flow carries: an op a step makes, or
/// a declaration that is no op, event or record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NoItem {
    /// An op a step makes on the value that answers it.
    MadeOp(OpId),
    /// A declaration that is no op, event or record.
    Other(Sym),
}

/// Why a step makes `op` on the value that answers it, the lead of each
/// message that says no component or flow takes it.
#[must_use]
pub fn made_clause(symbols: &Symbols, op: OpId) -> CitedText<Cited> {
    CitedText::new()
        .text("a step makes ")
        .cite(symbols.path(op.symbol()))
        .text(" on the value that answers it, since its line reads `this` or writes")
}

impl NoItem {
    /// Why no flow carries it, and what to write instead.
    pub(crate) fn says(self, symbols: &Symbols) -> CitedText<Cited> {
        match self {
            NoItem::MadeOp(op) => made_clause(symbols, op)
                .text(", so a flow carries no call of it: call it on a value, `x.Op(v)`"),
            NoItem::Other(is) => CitedText::new()
                .cite(symbols.path(is))
                .text(" is no op, event or record a flow carries"),
        }
    }
}
