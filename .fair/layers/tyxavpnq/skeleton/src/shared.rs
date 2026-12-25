//! What every derive here shares: the run of an expansion, a type's
//! shapes, what a type names, and the bounds its fields take.

use darling::FromAttributes;
use darling::util::Flag;
use heck::ToSnakeCase;
use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Data, DeriveInput, Error, Fields, GenericParam, Generics, Ident, Type, WherePredicate,
    parse_macro_input, parse_quote_spanned,
};

/// Inserts a synthetic type parameter before any const generic parameters so generated `impl` headers stay valid Rust syntax.
pub(crate) fn push_type_param(generics: &mut Generics, param: GenericParam) {
    todo!()
}

pub(crate) fn run(
    input: TokenStream,
    expand: fn(&DeriveInput) -> Result<Tokens, Error>,
) -> TokenStream {
    todo!()
}

/// A struct as one shape at `T`, or each variant of an enum at `T::V`. The
/// path names the type and not `Self`, so it builds the type at another
/// version too, and no associated type of a trait can shadow a variant.
pub(crate) struct Shape<'d> {
    pub(crate) path: Tokens,
    pub(crate) fields: &'d Fields,
}

pub(crate) fn shapes<'d>(input: &'d DeriveInput, derive: &str) -> Result<Vec<Shape<'d>>, Error> {
    todo!()
}

/// Each variant of an enum, with its path `T::V`, or the error that `derive`
/// is derived for an enum alone.
pub(crate) fn variants<'d>(
    input: &'d DeriveInput,
    derive: &str,
) -> Result<Vec<(Tokens, &'d syn::Variant)>, Error> {
    todo!()
}

/// What a variant read one by one holds: nothing, or one payload.
pub(crate) enum Held<'d> {
    Unit,
    One(&'d Type),
}

/// A variant of an enum read one by one by a walk.
pub(crate) struct Case<'d> {
    /// The variant's path, `T::V`.
    pub(crate) path: Tokens,
    pub(crate) variant: &'d syn::Variant,
    pub(crate) held: Held<'d>,
}

/// The table of an enum's variants and what each holds for `Visit`,
/// or the error that a variant holds more than one payload.
pub(crate) fn cases<'d>(input: &'d DeriveInput, derive: &str) -> Result<Vec<Case<'d>>, Error> {
    todo!()
}

/// The names `__part0`, `__part1`, ... for the fields of a shape.
pub(crate) fn bindings(fields: &Fields) -> Vec<Ident> {
    todo!()
}

/// Whether `ty` is the type `ident` names, as `ident` or `Self`. A path of
/// more than one segment, such as `std::io::Error`, names another type,
/// whatever its last segment is.
fn is_self(ty: &Type, ident: &Ident) -> bool {
    todo!()
}

/// Whether `ty` holds the type `ident` names at any depth.
fn holds_self(ty: &Type, ident: &Ident) -> bool {
    todo!()
}

/// Whether `ty` is the type parameter `param` itself.
pub(crate) fn is_param(ty: &Type, param: &Ident) -> bool {
    todo!()
}

/// Bounds each field type once. A field whose type names the type being
/// derived holds it, so the impl being written is its bound already, and
/// bounding it would ask the solver the question it is answering.
pub(crate) struct Bounds<'d> {
    of: &'d Ident,
    /// The type parameter that is the derived type's version, where it has one.
    version: Option<&'d Ident>,
    pub(crate) generics: Generics,
}

impl<'d> Bounds<'d> {
    pub(crate) fn new(input: &'d DeriveInput, version: Option<&'d Ident>) -> Bounds<'d> {
        todo!()
    }

    /// Bounds `ty` by the bound `bound` gives it. A type that holds the
    /// type derived for is not bounded itself, which would ask the impl
    /// being written, but each type beside it is: `T` of `Box<[(T, Self)]>`.
    /// The version bare holds nothing to bound.
    pub(crate) fn field(&mut self, ty: &Type, bound: &dyn Fn(&Type) -> Tokens) {
        todo!()
    }

    /// Puts `ty: bound` in the where clause, once.
    fn bound(&mut self, ty: &Type, bound: &Tokens) {
        todo!()
    }
}

/// What `#[parts(...)]` says on a field.
#[derive(FromAttributes)]
#[darling(attributes(parts))]
struct FieldParts {
    /// The field is text, which holds no part though it may spell an id.
    text: Flag,
}

/// Whether `#[parts(text)]` marks `field` as text.
pub(crate) fn is_text(field: &syn::Field) -> Result<bool, Error> {
    todo!()
}

/// The name in snake case, as strum names a tag.
pub(crate) fn snake(name: &Ident) -> String {
    todo!()
}

/// The method named for the variant or fact `name`, by the rule the code
/// reader reads it back by.
pub(crate) fn method_of(name: &Ident) -> Ident {
    todo!()
}
