//! The form a body is of, sealed.

use fair_lang_base::Diagnosed;
use fair_terms::Kept;

use super::{
    AttrParts, AttrSite, BodyKey, Carrier, CondParts, EffectParts, FnParts, KeptRule, StepLine,
    StepParts, ValueParts,
};

/// The form a body is of. Its expressions are its parts, in the order written.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Form {
    Function(FnParts<Kept>),
    Refinement(CondParts<Kept>),
    Value(ValueParts<Kept>),
    Rule(KeptRule),
    Effect(EffectParts<Kept>),
    Transition(StepParts<Kept>),
    Attribute(AttrSite, Carrier<Kept>, AttrParts<Kept>),
}

impl Form {
    pub(crate) fn key(&self) -> BodyKey {
        todo!()
    }

    pub(crate) const fn as_function(&self) -> Option<&FnParts<Kept>> {
        todo!()
    }

    pub(crate) const fn as_refinement(&self) -> Option<&CondParts<Kept>> {
        todo!()
    }

    pub(crate) const fn as_value(&self) -> Option<&ValueParts<Kept>> {
        todo!()
    }

    pub(crate) const fn as_rule(&self) -> Option<&KeptRule> {
        todo!()
    }

    pub(crate) const fn as_effect(&self) -> Option<&EffectParts<Kept>> {
        todo!()
    }

    pub(crate) const fn as_transition(&self) -> Option<&StepParts<Kept>> {
        todo!()
    }

    pub(crate) const fn attribute(&self) -> Option<(AttrSite, &AttrParts<Kept>)> {
        todo!()
    }
}
