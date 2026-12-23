//! One item a holder is written with, before its paths are resolved,
//! sealed.

use fair_lang_base::{Reported, Span};
use fair_syntax::NodeRef;

use super::TypePath;
use crate::layout::ItemSlot;
use crate::symbols::Sym;

/// One item a holder is written with, before its paths are resolved.
#[derive(Clone, Debug)]
pub(crate) enum Slotted<M> {
    /// A member of its own, with where it is written.
    Own(M, Span),
    /// A spread or an include: its path, or why it is no path, with the
    /// node written after `...` and where that is.
    Takes(Result<TypePath, Reported>, NodeRef, Span),
}

impl<M> Slotted<M> {
    /// The item the name tables keep, with the path of a spread or an
    /// include resolved by `head`.
    pub(crate) fn into_slot(
        self,
        head: impl FnOnce(TypePath) -> Result<Sym, Reported>,
    ) -> ItemSlot<M> {
        match self {
            Slotted::Own(member, at) => ItemSlot::own(member, at),
            Slotted::Takes(named, node, at) => ItemSlot::takes(named.and_then(head), node, at),
        }
    }
}
