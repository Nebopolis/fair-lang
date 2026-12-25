//! Where a rule stands.

use fair_base::Parts;
use fair_lang_base::{Diagnosed, MapParts};
use fair_names::symbols::{AnswerId, Callable, Doer, EffectId, MachineId, MethodId};
use fair_terms::{Callee, Kept, Version};

use super::Under;

/// Where a rule stands, which says what its names read.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Parts, MapParts)]
pub enum RuleStands<V: Version = Kept> {
    /// Under a function, pure inherent op, or a definition without a frame.
    Function(Under<Callable, V>),
    /// Under an effect.
    Effect(Under<EffectId, V>),
    /// Under a framed inherent op.
    MethodFrame(Under<MethodId, V>),
    /// Under a definition whose frame writes state.
    Writes(Under<AnswerId, V>),
    /// For one machine.
    Machine(MachineId),
    /// Across the whole design.
    Design,
}

impl<V: Version> RuleStands<V> {
    pub(crate) fn callable(&self) -> Option<Callable> {
        todo!()
    }

    pub(crate) const fn doer(&self) -> Option<Doer> {
        todo!()
    }

    /// The definition whose frame writes state, none otherwise.
    #[must_use]
    pub const fn writes(&self) -> Option<AnswerId> {
        todo!()
    }

    pub(crate) fn callee(&self) -> Option<Callee> {
        todo!()
    }

    pub(crate) const fn machine(&self) -> Option<MachineId> {
        todo!()
    }

    pub(crate) const fn in_design(&self) -> bool {
        todo!()
    }

    pub(crate) fn params(&self) -> &[V::Local] {
        todo!()
    }

    pub(crate) const fn result(&self) -> Option<V::Local> {
        todo!()
    }
}
