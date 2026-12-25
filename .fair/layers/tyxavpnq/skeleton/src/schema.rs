//! The schemas of values saved and sent as text: a text, or one word of a
//! closed set, each as its `fair_base::Word` spells it.

use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{DeriveInput, Error, Fields, WherePredicate, parse_quote};

/// Whether `name` in a `#[serde(from = "...")]` or `#[serde(try_from = "...")]`
/// attribute names `String`.
fn is_string_name(name: &str) -> bool {
    todo!()
}

/// The trait bound proving a `TextSchema` type travels on the wire as a string:
/// `From<String>` / `TryFrom<String>` when `#[serde(from/try_from = "String")]`
/// converts it from a string, string-typed field bounds when
/// `#[serde(transparent)]` wraps a single string field, or `fair_base::Word`
/// otherwise.
fn text_wire_bound(input: &DeriveInput, ty: &Tokens) -> WherePredicate {
    todo!()
}

pub(crate) fn expand_text_schema(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// Whether `attr` is one schemars reads: a doc comment, or a `serde` or `schemars` attribute.
fn read_by_schemars(attr: &syn::Attribute) -> bool {
    todo!()
}

/// The fields `fields`, each with only the attributes schemars reads.
fn schema_fields(fields: &Fields) -> Fields {
    todo!()
}

pub(crate) fn expand_fields_schema(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

pub(crate) fn expand_word_schema(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}
