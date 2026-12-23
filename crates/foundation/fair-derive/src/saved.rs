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
    let (_, _, where_clause) = generics.split_for_impl();
    let mut bounds = where_clause.cloned().unwrap_or_else(|| parse_quote!(where));
    (bounds.predicates).push(parse_quote!(#ty: #bound));
    bounds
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
        if phrased.is_present() {
            Shown::Phrase
        } else {
            Shown::Word
        }
    }
}

/// The saved form of `ty`: `Serialize` by its word, `Deserialize` by its
/// `FromStr`, and `Display` as its word where `shown` says the derive writes it.
pub(crate) fn saved_form(ty: &Tokens, generics: &Generics, shown: Shown) -> Tokens {
    let (impl_generics, _, _) = generics.split_for_impl();
    let worded = bounded(ty, generics, &quote!(::fair_base::Word));
    let parsed = bounded(
        ty,
        generics,
        &quote!(::core::str::FromStr<Err: ::core::fmt::Display>),
    );
    let mut reading = generics.clone();
    reading.params.insert(0, parse_quote!('de));
    let (read_generics, _, _) = reading.split_for_impl();
    let shown = (shown == Shown::Word).then(|| {
        quote! {
            /// Its word.
            #[automatically_derived]
            impl #impl_generics ::core::fmt::Display for #ty #worded {
                fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    ::core::fmt::Display::fmt(&::fair_base::Word::word(self), f)
                }
            }
        }
    });
    quote! {
        /// Saved and sent as its word.
        #[automatically_derived]
        impl #impl_generics ::serde::Serialize for #ty #worded {
            fn serialize<S: ::serde::Serializer>(
                &self,
                into: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                ::fair_base::__derived::write_word(self, into)
            }
        }

        /// Read from its word by its `FromStr`.
        #[automatically_derived]
        impl #read_generics ::serde::Deserialize<'de> for #ty #parsed {
            fn deserialize<D: ::serde::Deserializer<'de>>(
                from: D,
            ) -> ::core::result::Result<Self, D::Error> {
                ::fair_base::__derived::read_word(from)
            }
        }

        #shown
    }
}

pub(crate) fn expand_saved_word(input: &DeriveInput) -> Tokens {
    let ident = &input.ident;
    let (_, ty_generics, _) = input.generics.split_for_impl();
    saved_form(&quote!(#ident #ty_generics), &input.generics, Shown::Word)
}

/// `Serialize` for a value sent as its phrase, its `Display`, to a reader who never sends it back. It writes no `Deserialize`, so no saved record can hold it.
pub(crate) fn expand_said_phrase(input: &DeriveInput) -> Tokens {
    let ident = &input.ident;
    let (impl_generics, ty_generics, _) = input.generics.split_for_impl();
    let shown = bounded(
        &quote!(#ident #ty_generics),
        &input.generics,
        &quote!(::core::fmt::Display),
    );
    quote! {
        /// Sent as its phrase, which no one reads back.
        #[automatically_derived]
        impl #impl_generics ::serde::Serialize for #ident #ty_generics #shown {
            fn serialize<S: ::serde::Serializer>(
                &self,
                into: S,
            ) -> ::core::result::Result<S::Ok, S::Error> {
                ::fair_base::__derived::write_phrase(self, into)
            }
        }
    }
}
