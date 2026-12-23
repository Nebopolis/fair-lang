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
    let fork = input.fork();
    if fork.parse::<syn::Type>().is_ok() && (fork.is_empty() || fork.peek(Token![,])) {
        Ok(quote::ToTokens::into_token_stream(
            input.parse::<syn::Type>()?,
        ))
    } else {
        Ok(quote::ToTokens::into_token_stream(
            input.parse::<syn::Expr>()?,
        ))
    }
}

impl Parse for Alike {
    fn parse(input: ParseStream<'_>) -> syn::Result<Alike> {
        let names: Vec<Ident> = if input.peek(syn::token::Paren) {
            let inner;
            parenthesized!(inner in input);
            let names: Vec<Ident> = Punctuated::<Ident, Token![,]>::parse_terminated(&inner)?
                .into_iter()
                .collect();
            if names.is_empty() {
                return Err(inner.error("`alike` names at least one placeholder"));
            }
            names
        } else {
            vec![input.parse()?]
        };
        input.parse::<Token![in]>()?;
        let mut each = Vec::new();
        while !input.is_empty() {
            let values = if names.len() == 1 {
                vec![value(input)?]
            } else {
                let inner;
                parenthesized!(inner in input);
                let values: Vec<Tokens> =
                    Punctuated::<Tokens, Token![,]>::parse_terminated_with(&inner, value)?
                        .into_iter()
                        .collect();
                if values.len() != names.len() {
                    return Err(inner.error("each form gives a value for every name"));
                }
                values
            };
            each.push(values);
            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }
        Ok(Alike { names, each })
    }
}

/// `tokens` with each name of `names` replaced by its value.
fn replaced(tokens: Tokens, names: &[Ident], values: &[Tokens]) -> Tokens {
    tokens
        .into_iter()
        .flat_map(|tree| match tree {
            TokenTree::Ident(ident) => match names.iter().position(|name| *name == ident) {
                Some(at) => values[at].clone(),
                None => TokenTree::Ident(ident).into(),
            },
            TokenTree::Group(group) => {
                let mut made =
                    Group::new(group.delimiter(), replaced(group.stream(), names, values));
                made.set_span(group.span());
                TokenTree::Group(made).into()
            }
            other => other.into(),
        })
        .collect()
}

pub(crate) fn expand_alike(alike: &Alike, item: &Tokens) -> Result<Tokens, Error> {
    if alike.each.is_empty() {
        return Err(Error::new(
            proc_macro2::Span::call_site(),
            "`alike` names at least one form",
        ));
    }
    Ok((alike.each.iter())
        .map(|values| replaced(item.clone(), &alike.names, values))
        .collect())
}
