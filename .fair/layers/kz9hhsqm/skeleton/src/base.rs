//! The `Diagnosed`, `MapParts`, and language `Leaf` derives.

use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::visit_mut::{self, VisitMut};
use syn::{
    Data, DeriveInput, Error, Fields, Generics, Ident, Type, WherePredicate, parse_quote,
    parse_quote_spanned,
};

/// A struct as one shape at `T`, or each variant of an enum at `T::V`.
struct Shape<'d> {
    path: Tokens,
    fields: &'d Fields,
}

fn shapes<'d>(input: &'d DeriveInput, derive: &str) -> Result<Vec<Shape<'d>>, Error> {
    todo!()
}

/// The names `__part0`, `__part1`, ... for the fields of a shape.
fn bindings(fields: &Fields) -> Vec<Ident> {
    todo!()
}

/// Whether `ty` is the type `ident` names, as `ident` or `Self`.
fn is_self(ty: &Type, ident: &Ident) -> bool {
    todo!()
}

/// Whether `ty` holds the type `ident` names at any depth.
fn holds_self(ty: &Type, ident: &Ident) -> bool {
    todo!()
}

/// Whether `ty` is the type parameter `param` itself.
fn is_param(ty: &Type, param: &Ident) -> bool {
    todo!()
}

/// Whether `ty` is `Box` of the type parameter `param`.
fn boxes_param(ty: &Type, param: &Ident) -> bool {
    todo!()
}

/// `ty` with each type parameter of `by` made the type beside it,
/// including qualified projections `V::Assoc` where the replacement is an
/// identifier `__W`.
fn renamed(ty: &Type, by: &[(Ident, Type)]) -> Type {
    todo!()
}

/// Bounds each field type once, skipping recursive occurrences of the type
/// being derived and bare occurrences of its version parameter.
struct Bounds<'d> {
    of: &'d Ident,
    version: Option<&'d Ident>,
    generics: Generics,
}

impl<'d> Bounds<'d> {
    fn new(input: &'d DeriveInput, version: Option<&'d Ident>) -> Bounds<'d> {
        todo!()
    }

    fn field(&mut self, ty: &Type, bound: &dyn Fn(&Type) -> Tokens) {
        todo!()
    }

    fn bound(&mut self, ty: &Type, bound: &Tokens) {
        todo!()
    }
}

/// Whether `#[parts(text)]` marks `field` as text.
fn is_text(field: &syn::Field) -> Result<bool, Error> {
    todo!()
}

pub(crate) fn expand_diagnosed(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

fn diagnosed_arm(path: &Tokens, fields: &Fields) -> Tokens {
    todo!()
}

fn map_out_args(generics: &Generics, to: &[(Ident, Type)]) -> Vec<Tokens> {
    todo!()
}

pub(crate) fn expand_map_parts(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

pub(crate) fn expand_leaf(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}
