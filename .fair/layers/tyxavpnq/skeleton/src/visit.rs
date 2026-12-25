//! The `Visit` derive: the one dispatch of an enum of one-payload variants
//! to a reading of each payload's type.

use darling::FromDeriveInput;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{DeriveInput, Error, Ident, Type, parse_quote};

use crate::is::{Owner, SealedIn, from_beside, reading_module, variants_module};
use crate::shared::{Case, Held, cases};

/// What `#[visit(...)]` says on the enum: the reading of each payload by a
/// trait of its own, `reading`, `all`, `each` and `vis`, or of
/// every payload by one trait of facts, `facts`.
#[derive(FromDeriveInput)]
#[darling(attributes(visit), supports(enum_newtype, enum_unit))]
struct VisitEnum {
    /// The reading trait to write beside `each`.
    reading: Option<Ident>,
    all: Option<Ident>,
    each: Option<Ident>,
    facts: Option<syn::Path>,
    /// The reach of the reading and of `visit`, the enum's or, in a newtype, `pub` where none is given.
    #[darling(rename = "vis")]
    reach: Option<syn::Visibility>,
}

pub(crate) fn expand_visit(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// Each variant's payload, a unit variant's the type `Is` made for it, the
/// arm of `visit` that hands it to `each`'s `method`, and the
/// refusal of a payload type two variants hold.
fn dispatch(
    input: &DeriveInput,
    ident: &Ident,
    (each, method): (&Ident, &Ident),
) -> Result<(Vec<Type>, Vec<Tokens>, Tokens), Error> {
    todo!()
}

/// A trait of the enum's own with one impl per payload type, so coherence
/// refuses a type two variants hold (E0119), whatever path or alias names
/// it: a walk reads each variant by its payload's type. The trait takes the
/// enum's type parameters, so each impl constrains them.
fn once(generics: &syn::Generics, held: &[Type]) -> Tokens {
    todo!()
}

/// The reading `reading`, which holds a walk's answer, and the trait `each`
/// whose one method, `signature`, answers for the form `F` of `ident`.
fn readings(
    ident: &Ident,
    vis: &Tokens,
    (reading, each): (&Ident, &Ident),
    signature: &Tokens,
) -> Tokens {
    todo!()
}

/// The reading of every payload by one trait of facts, which
/// `#[facts(payload_of = E)]` asks through, on the newtype `on` where the
/// enum is sealed in one. Only the crate that writes the facts dispatches
/// through it.
fn expand_facts_reading(
    input: &DeriveInput,
    on: Option<&Ident>,
    facts: &syn::Path,
) -> Result<Tokens, Error> {
    todo!()
}
