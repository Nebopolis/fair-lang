//! The `Parts` and `Leaf` derives.

use darling::FromDeriveInput;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{DeriveInput, Error, Ident, parse_quote};

use crate::shared::{Bounds, bindings, is_param, is_text, shapes};

/// What `#[parts(...)]` says on a struct or enum deriving `Parts`.
#[derive(FromDeriveInput)]
#[darling(attributes(parts))]
struct PartsItem {
    /// The type parameter that is the type's version: a bare field of it holds no part.
    version: Option<Ident>,
}

pub(crate) fn expand_parts(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

pub(crate) fn expand_leaf(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}
