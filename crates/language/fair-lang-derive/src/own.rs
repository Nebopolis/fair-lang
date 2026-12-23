//! The expansion of the derive of `fair_names::language::OwnEnum`: an enum
//! whose Rust variants are its only list, and whose declaration its owner
//! writes from them.

use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields};

/// The words of `name`'s camel case, joined by `_` in lower case.
pub(crate) fn snake(name: &str) -> String {
    let mut word = String::new();
    for (at, ch) in name.chars().enumerate() {
        if ch.is_uppercase() {
            if at > 0 {
                word.push('_');
            }
            word.extend(ch.to_lowercase());
        } else {
            word.push(ch);
        }
    }
    word
}

/// Whether `text` is a valid `.fair` identifier: an ASCII letter, then ASCII
/// letters, digits, or `_`. Mirrors `fair_base::name::is_word`.
pub(crate) fn is_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

pub(crate) fn own_enum(input: &DeriveInput) -> Result<Tokens, Error> {
    let ident = &input.ident;
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "`OwnEnum` cannot be derived for a generic enum",
        ));
    }
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(
            ident,
            "`OwnEnum` is derived for an enum",
        ));
    };
    let word = snake(&ident.to_string());
    if !is_name(&word) {
        return Err(Error::new_spanned(
            ident,
            format!("`OwnEnum` `{ident}` spells `{word}`, which is not a valid `.fair` name"),
        ));
    }
    let mut variants = Vec::new();
    let mut words = Vec::new();
    let mut names = Vec::new();
    let mut seen_words = Vec::new();
    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(Error::new_spanned(
                variant,
                "each variant of an `OwnEnum` holds nothing",
            ));
        }
        let name = &variant.ident;
        let spelled = snake(&name.to_string());
        if !is_name(&spelled) {
            return Err(Error::new_spanned(
                name,
                format!(
                    "`OwnEnum` variant `{name}` spells `{spelled}`, which is not a valid `.fair` name"
                ),
            ));
        }
        if seen_words.contains(&spelled) {
            return Err(Error::new_spanned(
                name,
                format!("duplicate `OwnEnum` word `{spelled}` on `{name}`"),
            ));
        }
        seen_words.push(spelled.clone());
        variants.push(quote!(#ident::#name));
        words.push(quote!(#ident::#name => #spelled));
        names.push(quote!(#ident::#name => ::fair_base::fixed!(::fair_base::Name, #spelled)));
    }
    Ok(quote! {
        #[automatically_derived]
        impl ::fair_names::language::OwnEnum for #ident {
            const WORD: &'static str = #word;
            const NAME: ::fair_base::Name = ::fair_base::fixed!(::fair_base::Name, #word);
            const WORDS: ::fair_names::marks::Words = ::fair_names::marks::Words::new(&[
                ::fair_names::marks::Word::new(
                    #word,
                    ::fair_names::symbols::SymbolKind::Enum,
                    false,
                    false,
                ),
            ]);
            const VARIANTS: &'static [#ident] = &[#(#variants),*];

            fn word(self) -> &'static str {
                match self {
                    #(#words,)*
                }
            }

            fn name(self) -> ::fair_base::Name {
                match self {
                    #(#names,)*
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use syn::DeriveInput;

    use super::own_enum;

    #[test]
    fn variant_that_is_no_name_is_refused_with_derive_error() {
        let input: DeriveInput = syn::parse_quote! {
            enum Sample {
                Good,
                _Bad,
            }
        };
        let err = own_enum(&input).expect_err("non-Name variant should fail");
        let text = err.to_string();
        assert!(text.contains("_Bad"), "error should name variant: {text}");
        assert!(text.contains("_bad"), "error should name word: {text}");
    }

    #[test]
    fn enum_name_that_is_no_name_is_refused_with_derive_error() {
        let input: DeriveInput = syn::parse_quote! {
            enum _Hidden {
                One,
            }
        };
        let err = own_enum(&input).expect_err("non-Name enum should fail");
        let text = err.to_string();
        assert!(text.contains("_Hidden"), "error should name enum: {text}");
    }
}
