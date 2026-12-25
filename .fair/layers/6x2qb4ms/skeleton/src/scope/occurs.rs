//! Where a written name stands while the stages read it.

use fair_lang_base::{Diagnosed, Reported};
use fair_syntax::NodeRef;

use super::{Named, Resolution, ScopeId};
use crate::symbols::Sym;

/// What one name or member written in a file is while the stages read it:
/// settled, or left to the stage that knows types, which resolves it in
/// its scope through `NameTables` and stores its answer once. A stage that
/// settles a name writes one.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum Occurrence {
    /// Settled.
    Settled(Named),
    /// A name of an expression, or one that rests on a type, to read in
    /// this scope.
    Later(ScopeId),
    /// A name read of the value the settled names before it in its path
    /// give, which the stage that knows the value's type reads.
    OfValue,
}

impl Occurrence {
    /// What the name names, as a lookup gives it: its symbol, the error
    /// it is shown as (its miss's, or its fault), or else left: for a
    /// later stage, or with no state to read.
    #[must_use]
    pub(crate) const fn found(&self) -> Resolution<Sym, &Reported> {
        todo!()
    }
}

/// One place that names a declaration.
#[derive(Clone, Copy, Debug)]
pub struct NameWritten {
    /// The name or member node.
    pub node: NodeRef,
    /// It is the name where the declaration is declared.
    pub declares: bool,
}

impl NameWritten {
    /// The declaration the name written at `node` names, and the place that
    /// writes it, where `is` names one.
    pub(crate) const fn of(node: NodeRef, is: &Named) -> Option<(Sym, NameWritten)> {
        todo!()
    }
}
