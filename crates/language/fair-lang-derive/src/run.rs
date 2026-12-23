//! What every derive here shares: the run of an expansion over its input,
//! and the reading of the attributes and variants it is given.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::ToTokens;
use syn::{DeriveInput, Error, Fields, Type, Variant, parse_macro_input};

/// The expansion `expand` gives of `input`, or its error as a compile error.
pub(crate) fn run(
    input: TokenStream,
    expand: fn(&DeriveInput) -> Result<Tokens, Error>,
) -> TokenStream {
    expand(&parse_macro_input!(input as DeriveInput))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// The one attribute `name` on `attrs`, as the tokens between its brackets.
pub(crate) fn listed(
    attrs: &[syn::Attribute],
    name: &str,
    on: &impl ToTokens,
) -> Result<Tokens, Error> {
    let mut found = attrs.iter().filter(|a| a.path().is_ident(name));
    match (found.next(), found.next()) {
        (Some(attr), None) => Ok(attr.meta.require_list()?.tokens.clone()),
        (None, _) => Err(Error::new_spanned(
            on,
            format!("this needs `#[{name}(...)]`"),
        )),
        (Some(_), Some(again)) => Err(Error::new_spanned(
            again,
            format!("`#[{name}(...)]` is given once"),
        )),
    }
}

/// The type of the one unnamed value `variant` holds, or the error `what`
/// says.
pub(crate) fn one_payload<'v>(variant: &'v Variant, what: &str) -> Result<&'v Type, Error> {
    match &variant.fields {
        Fields::Unnamed(fields) if fields.unnamed.len() == 1 => Ok(&fields.unnamed[0].ty),
        _ => Err(Error::new_spanned(variant, what)),
    }
}
