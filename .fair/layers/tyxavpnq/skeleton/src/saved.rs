//! The saved form of a value saved and sent as its word: serde written by
//! its `fair_base::Word` and read by its `FromStr`, both through the one pair
//! of functions in `fair_base::__derived`, and its `Display` as that word
//! unless the derive is told `phrased`. Every derive that gives a type its
//! word writes them through [`saved_form`], and `SavedWord` does for a word
//! written by hand.

use darling::util::Flag;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{DeriveInput, Generics, WhereClause, parse_quote};

/// `generics`' where clause with `bound` on `ty` added.
fn bounded(ty: &Tokens, generics: &Generics, bound: &Tokens) -> WhereClause {
    todo!()
}

/// What a type's `Display` writes: its word, which the derive writes, or a phrase the type writes itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// The derive writes `Display` as the word.
    Word,
    /// The type writes its own `Display`, the phrase a person reads.
    Phrase,
}

impl Shown {
    /// What the `phrased` flag a derive read says.
    pub(crate) fn of(phrased: Flag) -> Shown {
        todo!()
    }
}

/// The saved form of `ty`: `Serialize` by its word, `Deserialize` by its
/// `FromStr`, and `Display` as its word where `shown` says the derive writes it.
pub(crate) fn saved_form(ty: &Tokens, generics: &Generics, shown: Shown) -> Tokens {
    todo!()
}

pub(crate) fn expand_saved_word(input: &DeriveInput) -> Tokens {
    todo!()
}

/// `Serialize` for a value sent as its phrase, its `Display`, to a reader who never sends it back. It writes no `Deserialize`, so no saved record can hold it.
pub(crate) fn expand_said_phrase(input: &DeriveInput) -> Tokens {
    todo!()
}
