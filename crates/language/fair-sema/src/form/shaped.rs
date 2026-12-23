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
        match self {
            Form::Function(parts) => BodyKey::from(parts.of),
            Form::Refinement(parts) => BodyKey::Refinement(parts.of),
            Form::Value(parts) => BodyKey::Value(parts.of),
            Form::Rule(rule) => BodyKey::Rule(rule.parts.rule),
            Form::Effect(parts) => BodyKey::from(parts.effect),
            Form::Transition(parts) => BodyKey::Transition(StepLine(parts.at)),
            Form::Attribute(site, ..) => BodyKey::Attribute(*site),
        }
    }

    pub(crate) const fn as_function(&self) -> Option<&FnParts<Kept>> {
        match self {
            Form::Function(parts) => Some(parts),
            Form::Refinement(_)
            | Form::Value(_)
            | Form::Rule(_)
            | Form::Effect(_)
            | Form::Transition(_)
            | Form::Attribute(..) => None,
        }
    }

    pub(crate) const fn as_refinement(&self) -> Option<&CondParts<Kept>> {
        match self {
            Form::Refinement(parts) => Some(parts),
            Form::Function(_)
            | Form::Value(_)
            | Form::Rule(_)
            | Form::Effect(_)
            | Form::Transition(_)
            | Form::Attribute(..) => None,
        }
    }

    pub(crate) const fn as_value(&self) -> Option<&ValueParts<Kept>> {
        match self {
            Form::Value(parts) => Some(parts),
            Form::Function(_)
            | Form::Refinement(_)
            | Form::Rule(_)
            | Form::Effect(_)
            | Form::Transition(_)
            | Form::Attribute(..) => None,
        }
    }

    pub(crate) const fn as_rule(&self) -> Option<&KeptRule> {
        match self {
            Form::Rule(rule) => Some(rule),
            Form::Function(_)
            | Form::Refinement(_)
            | Form::Value(_)
            | Form::Effect(_)
            | Form::Transition(_)
            | Form::Attribute(..) => None,
        }
    }

    pub(crate) const fn as_effect(&self) -> Option<&EffectParts<Kept>> {
        match self {
            Form::Effect(parts) => Some(parts),
            Form::Function(_)
            | Form::Refinement(_)
            | Form::Value(_)
            | Form::Rule(_)
            | Form::Transition(_)
            | Form::Attribute(..) => None,
        }
    }

    pub(crate) const fn as_transition(&self) -> Option<&StepParts<Kept>> {
        match self {
            Form::Transition(parts) => Some(parts),
            Form::Function(_)
            | Form::Refinement(_)
            | Form::Value(_)
            | Form::Rule(_)
            | Form::Effect(_)
            | Form::Attribute(..) => None,
        }
    }

    pub(crate) const fn attribute(&self) -> Option<(AttrSite, &AttrParts<Kept>)> {
        match self {
            Form::Attribute(site, _, parts) => Some((*site, parts)),
            Form::Function(_)
            | Form::Refinement(_)
            | Form::Value(_)
            | Form::Rule(_)
            | Form::Effect(_)
            | Form::Transition(_) => None,
        }
    }
}
