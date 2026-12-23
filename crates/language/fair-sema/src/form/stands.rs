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
        match self {
            RuleStands::Function(under) => Some(under.of),
            RuleStands::Writes(under) => Some(Callable::Answer(under.of)),
            RuleStands::Effect(_)
            | RuleStands::MethodFrame(_)
            | RuleStands::Machine(_)
            | RuleStands::Design => None,
        }
    }

    pub(crate) const fn doer(&self) -> Option<Doer> {
        match self {
            RuleStands::Effect(under) => Some(Doer::Effect(under.of)),
            RuleStands::MethodFrame(under) => Some(Doer::Method(under.of)),
            RuleStands::Writes(under) => Some(Doer::Answer(under.of)),
            RuleStands::Function(_) | RuleStands::Machine(_) | RuleStands::Design => None,
        }
    }

    /// The definition whose frame writes state, none otherwise.
    #[must_use]
    pub const fn writes(&self) -> Option<AnswerId> {
        match self {
            RuleStands::Writes(under) => Some(under.of),
            RuleStands::Function(_)
            | RuleStands::Effect(_)
            | RuleStands::MethodFrame(_)
            | RuleStands::Machine(_)
            | RuleStands::Design => None,
        }
    }

    pub(crate) fn callee(&self) -> Option<Callee> {
        match self {
            RuleStands::Function(under) => Some(Callee::from(under.of)),
            RuleStands::Effect(under) => Some(Callee::from(Doer::Effect(under.of))),
            RuleStands::MethodFrame(under) => Some(Callee::from(Doer::Method(under.of))),
            RuleStands::Writes(under) => Some(Callee::from(Doer::Answer(under.of))),
            RuleStands::Machine(_) | RuleStands::Design => None,
        }
    }

    pub(crate) const fn machine(&self) -> Option<MachineId> {
        match self {
            RuleStands::Machine(machine) => Some(*machine),
            RuleStands::Function(_)
            | RuleStands::Effect(_)
            | RuleStands::MethodFrame(_)
            | RuleStands::Writes(_)
            | RuleStands::Design => None,
        }
    }

    pub(crate) const fn in_design(&self) -> bool {
        match self {
            RuleStands::Design => true,
            RuleStands::Function(_)
            | RuleStands::Effect(_)
            | RuleStands::MethodFrame(_)
            | RuleStands::Writes(_)
            | RuleStands::Machine(_) => false,
        }
    }

    pub(crate) fn params(&self) -> &[V::Local] {
        match self {
            RuleStands::Function(under) => &under.params,
            RuleStands::Effect(under) => &under.params,
            RuleStands::MethodFrame(under) => &under.params,
            RuleStands::Writes(under) => &under.params,
            RuleStands::Machine(_) | RuleStands::Design => &[],
        }
    }

    pub(crate) const fn result(&self) -> Option<V::Local> {
        match self {
            RuleStands::Function(under) => under.result.local(),
            RuleStands::Effect(under) => under.result.local(),
            RuleStands::MethodFrame(under) => under.result.local(),
            RuleStands::Writes(under) => under.result.local(),
            RuleStands::Machine(_) | RuleStands::Design => None,
        }
    }
}
