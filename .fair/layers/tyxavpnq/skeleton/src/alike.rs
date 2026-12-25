//! The `alike` attribute: one item written once for each of several forms.

use proc_macro2::{Group, TokenStream as Tokens, TokenTree};
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Error, Ident, Token, parenthesized};

/// `F in A, B` or `(F, G) in (A, a), (B, b)`: the names that stand in the
/// item, and what stands for them in each copy.
pub(crate) struct Alike {
    names: Vec<Ident>,
    each: Vec<Vec<Tokens>>,
}

/// A type, or failing that an expression, as tokens.
fn value(input: ParseStream<'_>) -> syn::Result<Tokens> {
    todo!()
}

impl Parse for Alike {
    fn parse(input: ParseStream<'_>) -> syn::Result<Alike> {
        todo!()
    }
}

/// `tokens` with each name of `names` replaced by its value.
fn replaced(tokens: Tokens, names: &[Ident], values: &[Tokens]) -> Tokens {
    todo!()
}

pub(crate) fn expand_alike(alike: &Alike, item: &Tokens) -> Result<Tokens, Error> {
    todo!()
}
