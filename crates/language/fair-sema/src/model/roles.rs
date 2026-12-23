//! The roles of std as a model hands them out: the declarations that fill
//! each role of a vocabulary as handles, and the case a value of one of the
//! language's own enums is.

use fair_lang_base::Reported;
use fair_names::language::{Cases, LibraryEnum, OwnEnum};
use fair_names::marks::{Given, Role, UniformRole, Words};
use fair_names::standard::StdError;
use fair_names::symbols::{Group as _, VariantId};

use fair_value::EvalValue;

use super::declared::{Declared, Held, IdKind};
use super::{Modelled, StdModel};

/// The declarations that fill each role of `R`, as handles of the model.
pub struct Roles<'m, R: Role> {
    model: &'m Modelled,
    given: Given<R>,
}

/// The declarations of std that fill each role of `R`, returned only from a [`StdModel`].
pub struct StdRoles<'m, R: Role>(Roles<'m, R>);

impl<'m, R: Role> Roles<'m, R> {
    /// The underlying symbol table for this vocabulary, for generated typed role reads.
    #[must_use]
    pub const fn given(&self) -> &Given<R> {
        &self.given
    }

    /// A typed declaration handle of this model for `id`.
    #[must_use]
    pub fn handle<I: IdKind>(&self, id: I) -> Declared<'m, I::Kind> {
        self.model.handle(id)
    }
}

impl<'m, R: UniformRole> Roles<'m, R>
where
    R::Id: IdKind,
{
    /// The first declaration that fills the required role `role`, of the
    /// kind its vocabulary names: `Marks::given` refused roles that lack it.
    #[must_use]
    pub fn required(&self, role: R) -> Declared<'m, <R::Id as IdKind>::Kind> {
        self.model.handle(self.given.required(role))
    }

    /// Each declaration that fills `role`, of the kind its vocabulary names.
    pub fn each(
        &self,
        role: R,
    ) -> impl Iterator<Item = Declared<'m, <R::Id as IdKind>::Kind>> + '_ {
        let model = self.model;
        self.given.each(role).map(move |id| model.handle(id))
    }
}

impl<R: UniformRole> StdRoles<'_, R>
where
    R::Id: IdKind,
{
    /// The first declaration of std that fills the required role `role`, of
    /// the kind its vocabulary names, held past this borrow.
    #[must_use]
    pub fn required_held(&self, role: R) -> Held<<R::Id as IdKind>::Kind> {
        self.0
            .each(role)
            .find_map(Declared::held)
            .unwrap_or_else(|| {
                unreachable!("`Marks::given` on std holds each required role of its word's kind")
            })
    }
}

/// A value passed to [`EnumCases::case`] was not a variant of that enum.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotEnumCase;

/// The cases of one of the language's own enums, as the model's enum has them.
#[derive(Debug)]
pub struct EnumCases<E: OwnEnum> {
    cases: Cases<E>,
}

impl<E: OwnEnum> EnumCases<E> {
    /// The case the variant value `value` is.
    ///
    /// # Errors
    /// `value` is not a variant of this enum.
    pub fn case(&self, value: &EvalValue) -> Result<E, NotEnumCase> {
        let sym = value.named().ok_or(NotEnumCase)?;
        let variant = VariantId::of(sym).ok_or(NotEnumCase)?;
        self.cases.case(variant).ok_or(NotEnumCase)
    }

    /// The case the model-bound variant value `value` is.
    ///
    /// # Errors
    /// `value` is not a variant of this enum.
    pub fn case_of(&self, value: &super::value::ModelValue<'_>) -> Result<E, NotEnumCase> {
        self.case(value.raw())
    }
}

impl<V> StdModel<V> {
    /// The declarations of std that fill each role of `R`, as std-bound handles.
    ///
    /// # Errors
    /// A required role of `R` is filled by no declaration of std.
    pub fn roles<R: Role>(&self) -> Result<StdRoles<'_, R>, StdError> {
        Ok(StdRoles(self.0.roles::<R>()?))
    }
}

impl Modelled {
    /// The declarations of std and of this layer that fill each role of
    /// `R`, as handles.
    ///
    /// # Errors
    /// A required role of `R` is filled by no declaration.
    pub fn roles<R: Role>(&self) -> Result<Roles<'_, R>, StdError> {
        let given = self.signed().names().given::<R>()?;
        Ok(Roles { model: self, given })
    }

    /// The cases of a library module's [`LibraryEnum`] `E`.
    ///
    /// # Errors
    /// No declaration of std is marked as `E`, or it has other variants.
    pub fn cases<E: LibraryEnum>(&self) -> Result<EnumCases<E>, StdError> {
        let cases = self.signed().names().library_cases()?;
        Ok(EnumCases { cases })
    }

    /// The faults of this layer's own marks against every vocabulary in
    /// `all`: a word none claims or two claim, a declaration of the wrong
    /// kind, a role filled twice. A design's are its findings, and std's
    /// are the load's.
    pub fn mark_faults(&self, all: &[Words]) -> impl Iterator<Item = Reported> + '_ {
        self.signed().names().mark_faults(all)
    }
}
