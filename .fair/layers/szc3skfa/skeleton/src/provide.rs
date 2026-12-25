//! Provisions: the one table of the interfaces each type provides, keyed by
//! the type's constructor, its one writer, and what a value of an interface
//! carries of the provisions it was made from. Which provision a value
//! reads is decided by [`Relation::provisions_of`](super::fit::Relation)
//! and [`one`], and which definition answers an op on it by
//! [`Provisions::answers`].

use std::collections::BTreeMap;

use fair_lang_base::{Diagnosed, Leaf};

use super::asks::Shapes;
use crate::kind::{TyForm, TyId, Types, kinds};
use crate::{ProvisionSig, Signatures, Sigs};
use fair_names::symbols::{AnswerId, InterfaceId, OpId, ProvisionId, Symbols};

pub(crate) mod heads;

use heads::ProviderHead;

/// The provisions one layer's types state, by the constructor of the type
/// and by the interface. Only [`Shapes::provide`] writes it.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct ProvisionTable {
    by_head: BTreeMap<ProviderHead, Vec<ProvisionId>>,
    by_interface: BTreeMap<InterfaceId, Vec<ProvisionId>>,
}

impl ProvisionTable {
    /// Each provision a type built by `head` states.
    pub(super) fn of_head(&self, head: ProviderHead) -> &[ProvisionId] {
        todo!()
    }

    /// Each provision of `interface`.
    pub(super) fn of_interface(&self, interface: InterfaceId) -> &[ProvisionId] {
        todo!()
    }
}

impl Shapes {
    /// Says the type `sig` names states `provision` of its interface,
    /// unless an earlier provision of the same constructor and interface
    /// has an instance in common with it: then that one, which one value
    /// would read beside it. A provision of no provider's type or no
    /// interface states nothing.
    ///
    /// # Errors
    /// The earlier provision it overlaps.
    pub(super) fn provide(
        &mut self,
        provision: ProvisionId,
        (sig, types): (&ProvisionSig, &Types),
        sigs: &Sigs,
    ) -> Result<(), ProvisionId> {
        todo!()
    }
}

/// Whether some type is both a value of `a` and of `b`, where a type
/// parameter stands for any type.
fn overlap(types: &Types, a: TyId, b: TyId) -> bool {
    todo!()
}

/// The one of `found`, none where it is empty, or the first two where two
/// would both answer, which the reader refuses naming both.
///
/// # Errors
/// The first two of `found`.
pub fn one<T>(found: impl IntoIterator<Item = T>) -> Result<Option<T>, (T, T)> {
    todo!()
}

/// The provisions a value of an interface was made from: for each
/// interface it is read as, and each one those include, the one provision
/// its provider states of it. Only the relation between types makes one,
/// as it reads a provider's value as an interface's.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct Provisions(Box<[(InterfaceId, ProvisionId)]>);

impl Provisions {
    /// `each`, one provision for each interface.
    pub(super) fn new(mut each: Vec<(InterfaceId, ProvisionId)>) -> Provisions {
        todo!()
    }

    /// Each definition the provisions state, in the order of its provisions.
    pub fn answers<'s>(&'s self, symbols: &'s Symbols) -> impl Iterator<Item = AnswerId> + 's {
        todo!()
    }
}

impl Signatures<'_> {
    /// The definition `provision` states of `op`, where it states one.
    #[must_use]
    pub fn answer(self, provision: ProvisionId, op: OpId) -> Option<AnswerId> {
        todo!()
    }
}
