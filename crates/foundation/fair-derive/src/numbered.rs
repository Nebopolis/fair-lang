//! The `Numbered` derive: an id's word, saved, shown and read from one prefix.

use darling::FromDeriveInput;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields, LitStr};

use crate::saved::{Shown, saved_form};

/// What `#[numbered(...)]` says on the struct: the letters before its
/// digits, and what a refused text was read as.
#[derive(FromDeriveInput)]
#[darling(attributes(numbered), supports(struct_newtype))]
struct NumberedStruct {
    #[darling(default)]
    prefix: Option<LitStr>,
    what: LitStr,
}

pub(crate) fn expand_numbered(input: &DeriveInput) -> Result<Tokens, Error> {
    let NumberedStruct { prefix, what } = NumberedStruct::from_derive_input(input)?;
    let prefix = prefix.map_or_else(String::new, |prefix| prefix.value());
    if !prefix.bytes().all(|byte| byte.is_ascii_lowercase()) {
        return Err(Error::new_spanned(
            &input.ident,
            "a prefix is lower-case letters, so an id is one word and one step of a ref",
        ));
    }
    let Data::Struct(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            "`Numbered` is derived for a struct",
        ));
    };
    let Fields::Unnamed(fields) = &data.fields else {
        return Err(Error::new_spanned(
            &input.ident,
            "`Numbered` takes a struct of one field",
        ));
    };
    let number = fields.unnamed.first().map(|field| &field.ty);
    let ident = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let saved = saved_form(&quote!(#ident #ty_generics), &input.generics, Shown::Word);
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::fair_base::__derived::NumberedSeal for #ident #ty_generics #where_clause {}

        #[automatically_derived]
        impl #impl_generics ::fair_base::Numbered for #ident #ty_generics #where_clause {
            const PREFIX: &'static str = #prefix;

            fn number(&self) -> u64 {
                <#number as ::fair_base::IdNumber>::wide(self.0)
            }
        }

        /// Its prefix and its number's digits.
        #[automatically_derived]
        impl #impl_generics ::fair_base::Word for #ident #ty_generics #where_clause {
            fn word(&self) -> impl ::core::fmt::Display + '_ {
                ::core::fmt::from_fn(move |f| {
                    f.write_str(#prefix)?;
                    ::core::fmt::Display::fmt(&::fair_base::Numbered::number(self), f)
                })
            }
        }

        #saved

        /// The id its word spells.
        #[automatically_derived]
        impl #impl_generics ::core::str::FromStr for #ident #ty_generics #where_clause {
            type Err = ::fair_base::Unparsed;

            fn from_str(text: &str) -> ::core::result::Result<Self, ::fair_base::Unparsed> {
                <Self as ::fair_base::Numbered>::digits(text)
                    .and_then(|digits| digits.parse::<#number>().ok())
                    .map(#ident)
                    .ok_or_else(|| ::fair_base::Unparsed::new(#what, text))
            }
        }
    })
}
