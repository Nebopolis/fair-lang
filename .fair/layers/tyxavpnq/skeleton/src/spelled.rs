//! A value's one spelling: its `fair_base::Word`, its `FromStr` and its
//! serde form written from one statement of its words, its separator and
//! its payloads, so the word it saves is the word it reads, and its
//! `Display` is that word unless the type writes its own phrase.
//! `#[derive(Spelled)]` spells a struct as its fields apart by a
//! separator; `#[variants(spelled(..))]` spells an enum by its tag's words.

use darling::util::Flag;
use darling::{FromDeriveInput, FromMeta};
use proc_macro2::{Span, TokenStream as Tokens};
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, Generics, Ident, LitStr, Type, parse_quote};

use crate::saved::{Shown, saved_form};
use crate::shared::bindings;

/// The generics of `input` with each type parameter bounded by `bound`, as
/// `serde` bounds them, so a value spells through each parameter's own text.
fn bounded(input: &DeriveInput, bound: &Tokens) -> Generics {
    todo!()
}

/// What `#[spelled(...)]` says on a struct.
#[derive(FromDeriveInput)]
#[darling(attributes(spelled), supports(struct_named, struct_tuple))]
struct SpelledStruct {
    /// What stands between two fields.
    sep: LitStr,
    /// What a refused text was read as.
    what: LitStr,
    /// The first field takes the text the others leave, read from the end; else the last does.
    from_end: Flag,
}

/// What `#[variants(spelled(...))]` says on an enum.
#[derive(FromMeta)]
pub(crate) struct SpelledEnum {
    /// What stands between a variant's word and its payload.
    #[darling(default)]
    sep: Option<LitStr>,
    /// A variant shows as its payload alone, or as its word when it holds none.
    untagged: Flag,
    /// What a refused text was read as.
    what: LitStr,
    /// The type writes its own `Display`, the phrase a person reads, in place of its word.
    phrased: Flag,
}

impl SpelledEnum {
    /// Whether its text reads a tag's word apart from a payload, which only a separator lets it do.
    pub(crate) fn reads_tag(&self) -> bool {
        todo!()
    }
}

/// One variant as its spelling sees it: its path, its word, the span of its word, and its payload's member and type.
pub(crate) struct SpelledVariant<'d> {
    pub(crate) path: Tokens,
    pub(crate) word: String,
    pub(crate) word_span: Span,
    pub(crate) name: &'d Ident,
    pub(crate) payload: Option<(syn::Member, &'d Type)>,
}

pub(crate) fn expand_spelled(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// The word, `FromStr`, serde form and, unless `phrased`, `Display` of the
/// enum `input`, from its tag `tag` and the words of its variants, as
/// `spelled` says.
pub(crate) fn spelled_enum(
    input: &DeriveInput,
    tag: &Ident,
    spelled: &SpelledEnum,
    variants: &[SpelledVariant<'_>],
) -> Result<Tokens, Error> {
    todo!()
}

/// Refuses a word that two of `spelling`, the variants a text names by word, show as.
fn once_each<'v, 'd: 'v>(
    spelling: impl Iterator<Item = &'v SpelledVariant<'d>>,
) -> Result<(), Error> {
    todo!()
}

/// A variant shows as its tag's word, then the separator and its payload when it holds one.
fn tagged(
    tag: &Ident,
    sep: &LitStr,
    variants: &[SpelledVariant<'_>],
) -> Result<(Tokens, Tokens), Error> {
    todo!()
}

/// A variant shows as its payload alone, or as its word when it holds none; a text reads as the first variant, in their order, that reads it. A word is compared whole, so a payload variant's tag, which may share it, plays no part.
fn untagged(variants: &[SpelledVariant<'_>]) -> Result<(Tokens, Tokens), Error> {
    todo!()
}
