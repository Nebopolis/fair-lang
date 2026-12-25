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
    todo!()
}

/// The one attribute `name` on `attrs`, as the tokens between its brackets.
pub(crate) fn listed(
    attrs: &[syn::Attribute],
    name: &str,
    on: &impl ToTokens,
) -> Result<Tokens, Error> {
    todo!()
}

/// The type of the one unnamed value `variant` holds, or the error `what`
/// says.
pub(crate) fn one_payload<'v>(variant: &'v Variant, what: &str) -> Result<&'v Type, Error> {
    todo!()
}
