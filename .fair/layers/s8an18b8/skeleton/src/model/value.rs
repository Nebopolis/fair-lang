//! Model-bound values, partial values, and evaluation failures: each carries
//! the [`Modelled`] it was evaluated under. [`ModelValue`] provides model-bound
//! operations (`said`, `declared`, `members`, `field`), while
//! [`ModelValue::raw`] exposes `&EvalValue` for model-independent value
//! queries (`as_bool`, `as_num`, `optional_text`, `literals`, `within`).

use fair_base::{Cited, CitedText};
use fair_lang_base::{Rational, Reported};
use fair_names::symbols::{FieldId, Group as _, Holder, Sym};
use fair_value::{Culprit, EvalValue, NoValue, Partial, ValueOf};

use crate::model::Modelled;
use crate::model::declared::{Any, Declared, kind};

/// A whole evaluated value bound to the [`Modelled`] it belongs to.
#[derive(Clone, Debug)]
pub struct ModelValue<'m> {
    model: &'m Modelled,
    value: EvalValue,
}

impl PartialEq for ModelValue<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for ModelValue<'_> {}

impl<'m> ModelValue<'m> {
    /// Binds `value` to `model`.
    #[must_use]
    pub const fn new(model: &'m Modelled, value: EvalValue) -> ModelValue<'m> {
        todo!()
    }

    /// A text value bound to `model`.
    #[must_use]
    pub fn text(model: &'m Modelled, text: Box<str>) -> ModelValue<'m> {
        todo!()
    }

    /// A numeric value bound to `model`.
    #[must_use]
    pub const fn num(model: &'m Modelled, n: Rational) -> ModelValue<'m> {
        todo!()
    }

    /// A truth value bound to `model`.
    #[must_use]
    pub const fn truth(model: &'m Modelled, holds: bool) -> ModelValue<'m> {
        todo!()
    }

    /// The underlying unbound value.
    #[must_use]
    pub const fn raw(&self) -> &EvalValue {
        todo!()
    }

    /// Unwraps the underlying unbound value.
    #[must_use]
    pub fn into_raw(self) -> EvalValue {
        todo!()
    }

    /// The value as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The declaration this value names, where it is a reflected declaration node.
    #[must_use]
    pub fn declared(&self) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// The members of a list or set, each bound to the same model.
    #[must_use]
    pub fn members(&self) -> Option<Vec<ModelValue<'m>>> {
        todo!()
    }

    /// The value of `field` on this record or variant, bound to the same model.
    #[must_use]
    pub fn field(&self, field: Declared<'m, kind::Field>) -> Option<ModelValue<'m>> {
        todo!()
    }

    /// The reflected node value for `sym`, bound to `model`.
    #[must_use]
    pub(crate) const fn node(model: &'m Modelled, sym: Sym) -> ModelValue<'m> {
        todo!()
    }
}

/// A whole or partial evaluated value bound to the [`Modelled`] it belongs to.
#[derive(Clone, Debug)]
pub struct ModelPartial<'m> {
    pub(super) model: &'m Modelled,
    value: Partial,
}

impl PartialEq for ModelPartial<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for ModelPartial<'_> {}

impl<'m> ModelPartial<'m> {
    /// Binds `value` to `model`.
    #[must_use]
    pub const fn new(model: &'m Modelled, value: Partial) -> ModelPartial<'m> {
        todo!()
    }

    /// A whole bound value as a partial value.
    #[must_use]
    pub fn whole(value: ModelValue<'m>) -> ModelPartial<'m> {
        todo!()
    }

    /// Consumes the binding and returns the underlying partial value.
    #[must_use]
    pub fn into_raw(self) -> Partial {
        todo!()
    }

    /// The value as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// Unwraps the whole value if every part computed whole, else returns `self`.
    ///
    /// # Errors
    /// Returns `self` when at least one part has no value.
    pub fn into_value(self) -> Result<ModelValue<'m>, ModelPartial<'m>> {
        todo!()
    }

    /// The whole value of `field`, where this record holds `field` whole.
    #[must_use]
    pub fn field(&self, field: Declared<'m, kind::Field>) -> Option<ModelValue<'m>> {
        todo!()
    }

    /// The first field `pick` takes of this record that it holds no whole
    /// value of, with why.
    #[must_use]
    pub fn lacking(
        &self,
        pick: impl Fn(Declared<'m, kind::Field>) -> bool,
    ) -> Option<(Declared<'m, kind::Field>, ModelNoValue<'m>)> {
        todo!()
    }
}

/// An evaluation failure bound to the [`Modelled`] it occurred in.
#[derive(Clone, Debug)]
pub struct ModelNoValue<'m> {
    model: &'m Modelled,
    why: NoValue,
}

impl PartialEq for ModelNoValue<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for ModelNoValue<'_> {}

impl<'m> ModelNoValue<'m> {
    /// Binds `why` to `model`.
    #[must_use]
    pub const fn new(model: &'m Modelled, why: NoValue) -> ModelNoValue<'m> {
        todo!()
    }

    /// The underlying unbound failure.
    #[must_use]
    pub const fn raw(&self) -> &NoValue {
        todo!()
    }

    /// Unwraps the underlying unbound failure.
    #[must_use]
    pub fn into_raw(self) -> NoValue {
        todo!()
    }

    /// The reason as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The diagnostic error this failure rests on, if any.
    #[must_use]
    pub fn error(&self) -> Option<&Reported> {
        todo!()
    }

    /// Who owes a missing value: an error, a checker fault, a range limit, or an open value.
    #[must_use]
    pub fn culprit(&self) -> Culprit<'_> {
        todo!()
    }
}
