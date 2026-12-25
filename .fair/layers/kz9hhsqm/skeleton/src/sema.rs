//! The expansions of the derives whose traits are `fair-names`', a group of
//! symbol kinds, and `fair-core-ids`', a layered table.

use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Error, Type};

use crate::run::one_payload;

/// `Group` for an enum whose every variant holds one symbol id or group.
pub(crate) fn group(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// The `Ord` and `PartialOrd` of the group `group`: by the symbol, then by
/// `sames` where two variants hold one, then by the rank of the variant.
fn group_order(group: &syn::Ident, ranks: &[Tokens], sames: &[Tokens]) -> Tokens {
    todo!()
}

/// Parses the optional `#[layers(on)]` attribute on a `Layers` struct.
fn layers_has_on(attrs: &[syn::Attribute]) -> Result<bool, Error> {
    todo!()
}

pub(crate) fn layers(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}
