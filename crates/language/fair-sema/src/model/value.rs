//! Model-bound values, partial values, and evaluation failures: each carries
//! the [`Modelled`] it was evaluated under. [`ModelValue`] provides model-bound
//! operations (`said`, `declared`, `members`, `field`), while
//! [`ModelValue::raw`] exposes `&EvalValue` for model-independent value
//! queries (`as_bool`, `as_num`, `optional_text`, `literals`, `within`).

use fair_base::{Cited, CitedText};
use fair_lang_base::{Rational, Reported};
use fair_names::symbols::{FieldId, Group as _, Holder, Sym};
use fair_types::kind::TyId;
use fair_value::{Culprit, EvalValue, NoValue, Partial, ValueOf};

use crate::model::Modelled;
use crate::model::declared::{Any, Declared, kind};

/// A whole evaluated value bound to the [`Modelled`] it belongs to.
#[derive(Clone, Debug)]
pub struct ModelValue<'m> {
    model: &'m Modelled,
    value: EvalValue,
    /// Its type, where who made it says so. Only its words read it.
    ty: Option<TyId>,
}

impl PartialEq for ModelValue<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for ModelValue<'_> {}

impl<'m> ModelValue<'m> {
    /// Binds `value` to `model`.
    #[must_use]
    pub const fn new(model: &'m Modelled, value: EvalValue) -> ModelValue<'m> {
        ModelValue {
            model,
            value,
            ty: None,
        }
    }

    /// The value as one of the type `ty`, so its words say the unit of a duration.
    #[must_use]
    pub fn of_type(self, ty: TyId) -> ModelValue<'m> {
        ModelValue {
            ty: Some(ty),
            ..self
        }
    }

    /// A text value bound to `model`.
    #[must_use]
    pub fn text(model: &'m Modelled, text: Box<str>) -> ModelValue<'m> {
        ModelValue::new(model, ValueOf::Text(text))
    }

    /// A numeric value bound to `model`.
    #[must_use]
    pub const fn num(model: &'m Modelled, n: Rational) -> ModelValue<'m> {
        ModelValue::new(model, ValueOf::Num(n))
    }

    /// A truth value bound to `model`.
    #[must_use]
    pub const fn truth(model: &'m Modelled, holds: bool) -> ModelValue<'m> {
        ModelValue::new(model, ValueOf::Truth(holds))
    }

    /// The text held by this value, either directly or in the single required text
    /// field of a `via from_text` record.
    #[must_use]
    pub fn text_value(&self) -> Option<&str> {
        match &self.value {
            ValueOf::Text(text) => Some(text),
            ValueOf::Record(rec) => {
                let field = self.model.signed().shapes().from_text_field(rec.of())?;
                self.value.field(field)?.optional_text().flatten()
            }
            _ => None,
        }
    }

    /// The underlying unbound value.
    #[must_use]
    pub const fn raw(&self) -> &EvalValue {
        &self.value
    }

    /// Unwraps the underlying unbound value.
    #[must_use]
    pub fn into_raw(self) -> EvalValue {
        self.value
    }

    /// The value as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        if let EvalValue::Node(holder) = self.value {
            return self.model.format_holder(holder);
        }
        self.value.said_of(self.model.signed(), self.ty)
    }

    /// The declaration this value names, where it is a reflected declaration node.
    #[must_use]
    pub fn declared(&self) -> Option<Declared<'m, Any>> {
        self.value.named().map(|sym| Declared::of(self.model, sym))
    }

    /// The members of a list or set, each bound to the same model.
    #[must_use]
    pub fn members(&self) -> Option<Vec<ModelValue<'m>>> {
        let model = self.model;
        self.value.members().map(|each| {
            each.into_iter()
                .cloned()
                .map(|value| ModelValue::new(model, value))
                .collect()
        })
    }

    /// The value of `field` on this record or variant, bound to the same model.
    #[must_use]
    pub fn field(&self, field: Declared<'m, kind::Field>) -> Option<ModelValue<'m>> {
        self.value
            .field(field.id())
            .cloned()
            .map(|value| ModelValue::new(self.model, value))
    }

    /// The reflected node value for `sym`, bound to `model`.
    #[must_use]
    pub(crate) const fn node(model: &'m Modelled, sym: Sym) -> ModelValue<'m> {
        ModelValue::new(model, EvalValue::Node(Holder::Decl(sym)))
    }
}

/// A whole or partial evaluated value bound to the [`Modelled`] it belongs to.
#[derive(Clone, Debug)]
pub struct ModelPartial<'m> {
    pub(super) model: &'m Modelled,
    value: Partial,
    /// Its type, as [`ModelValue`] has it.
    ty: Option<TyId>,
}

impl PartialEq for ModelPartial<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for ModelPartial<'_> {}

impl<'m> ModelPartial<'m> {
    /// Binds `value` to `model`.
    #[must_use]
    pub const fn new(model: &'m Modelled, value: Partial) -> ModelPartial<'m> {
        ModelPartial {
            model,
            value,
            ty: None,
        }
    }

    /// The value as one of the type `ty`, as [`ModelValue::of_type`] has it.
    #[must_use]
    pub fn of_type(self, ty: TyId) -> ModelPartial<'m> {
        ModelPartial {
            ty: Some(ty),
            ..self
        }
    }

    /// A whole bound value as a partial value.
    #[must_use]
    pub fn whole(value: ModelValue<'m>) -> ModelPartial<'m> {
        ModelPartial {
            model: value.model,
            value: Partial::Whole(value.value),
            ty: value.ty,
        }
    }

    /// Consumes the binding and returns the underlying partial value.
    #[must_use]
    pub fn into_raw(self) -> Partial {
        self.value
    }

    /// The value as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        if let Partial::Whole(EvalValue::Node(holder)) = self.value {
            return self.model.format_holder(holder);
        }
        self.value.said_of(self.model.signed(), self.ty)
    }

    /// Unwraps the whole value if every part computed whole, else returns `self`.
    ///
    /// # Errors
    /// Returns `self` when at least one part has no value.
    pub fn into_value(self) -> Result<ModelValue<'m>, ModelPartial<'m>> {
        let model = self.model;
        self.value
            .into_value()
            .map(|value| ModelValue::new(model, value))
            .map_err(|value| ModelPartial::new(model, value))
    }

    /// The whole value of `field`, where this record holds `field` whole.
    #[must_use]
    pub fn field(&self, field: Declared<'m, kind::Field>) -> Option<ModelValue<'m>> {
        self.value
            .whole_field(|one| one == field.id())
            .cloned()
            .map(|value| ModelValue::new(self.model, value))
    }

    /// The first field `pick` takes of this record that it holds no whole
    /// value of, with why.
    #[must_use]
    pub fn lacking(
        &self,
        pick: impl Fn(Declared<'m, kind::Field>) -> bool,
    ) -> Option<(Declared<'m, kind::Field>, ModelNoValue<'m>)> {
        let declared = |field: FieldId| Declared::of(self.model, field.symbol());
        let (field, why) = self.value.lacking(|field| pick(declared(field)))?;
        Some((declared(field), ModelNoValue::new(self.model, why)))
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
        self.why == other.why
    }
}

impl Eq for ModelNoValue<'_> {}

impl<'m> ModelNoValue<'m> {
    /// Binds `why` to `model`.
    #[must_use]
    pub const fn new(model: &'m Modelled, why: NoValue) -> ModelNoValue<'m> {
        ModelNoValue { model, why }
    }

    /// The underlying unbound failure.
    #[must_use]
    pub const fn raw(&self) -> &NoValue {
        &self.why
    }

    /// Unwraps the underlying unbound failure.
    #[must_use]
    pub fn into_raw(self) -> NoValue {
        self.why
    }

    /// The reason as a message says it, each design name cited.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        self.why.said(self.model.signed())
    }

    /// The diagnostic error this failure rests on, if any.
    #[must_use]
    pub fn error(&self) -> Option<&Reported> {
        self.why.error()
    }

    /// Who owes a missing value: an error, a checker fault, a range limit, or an open value.
    #[must_use]
    pub fn culprit(&self) -> Culprit<'_> {
        self.why.culprit()
    }
}
