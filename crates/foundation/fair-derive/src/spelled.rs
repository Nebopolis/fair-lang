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
    let mut generics = input.generics.clone();
    let params: Vec<Ident> = generics.type_params().map(|p| p.ident.clone()).collect();
    let clause = generics.make_where_clause();
    for param in params {
        clause.predicates.push(parse_quote!(#param: #bound));
    }
    generics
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
        self.sep.is_some()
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
    let SpelledStruct {
        sep,
        what,
        from_end,
    } = SpelledStruct::from_derive_input(input)?;
    let Data::Struct(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            "`Spelled` is derived for a struct",
        ));
    };
    let fields = &data.fields;
    if fields.len() < 2 || sep.value().is_empty() {
        return Err(Error::new_spanned(
            &input.ident,
            "a spelled struct has two fields or more and a separator that is not empty",
        ));
    }
    let ident = &input.ident;
    let (words_generics, reads_generics) = (
        bounded(input, &quote!(::fair_base::Word)),
        bounded(input, &quote!(::core::str::FromStr)),
    );
    let (params, args, word_bounds) = words_generics.split_for_impl();
    let (_, _, read_bounds) = reads_generics.split_for_impl();
    let members: Vec<syn::Member> = fields.members().collect();
    let parts = bindings(fields);
    let shows = members.iter().enumerate().map(|(at, member)| {
        let before = (at > 0).then(|| quote!(f.write_str(#sep)?;));
        quote!(#before ::core::fmt::Display::fmt(&::fair_base::Word::word(&self.#member), f)?;)
    });
    let last = parts.len() - 1;
    let splits = if from_end.is_present() {
        let cuts = (1..=last).rev().map(|at| {
            let part = &parts[at];
            quote!(let (rest, #part) = rest.rsplit_once(#sep).ok_or_else(unparsed)?;)
        });
        let first = &parts[0];
        quote!(#(#cuts)* let #first = rest;)
    } else {
        let cuts = parts[..last]
            .iter()
            .map(|part| quote!(let (#part, rest) = rest.split_once(#sep).ok_or_else(unparsed)?;));
        let end = &parts[last];
        quote!(#(#cuts)* let #end = rest;)
    };
    let built = match fields {
        Fields::Named(_) => {
            quote!(#ident { #(#members: #parts.parse().map_err(|_| unparsed())?),* })
        }
        Fields::Unnamed(_) | Fields::Unit => {
            quote!(#ident ( #(#parts.parse().map_err(|_| unparsed())?),* ))
        }
    };
    let saved = saved_form(&quote!(#ident #args), &input.generics, Shown::Word);
    Ok(quote! {
        /// Its fields' words, apart by the separator its `FromStr` reads.
        #[automatically_derived]
        impl #params ::fair_base::Word for #ident #args #word_bounds {
            fn word(&self) -> impl ::core::fmt::Display + '_ {
                ::core::fmt::from_fn(move |f| {
                    #(#shows)*
                    Ok(())
                })
            }
        }

        #saved

        /// The value its word spells.
        #[automatically_derived]
        impl #params ::core::str::FromStr for #ident #args #read_bounds {
            type Err = ::fair_base::Unparsed;

            fn from_str(text: &str) -> ::core::result::Result<Self, ::fair_base::Unparsed> {
                let unparsed = || ::fair_base::Unparsed::new(#what, text);
                let rest = text;
                #splits
                Ok(#built)
            }
        }
    })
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
    let ident = &input.ident;
    let what = &spelled.what;
    let words = variants.iter().all(|variant| variant.payload.is_none());
    let (show, read) = match (&spelled.sep, spelled.untagged.is_present()) {
        (Some(sep), false) => tagged(tag, sep, variants)?,
        (None, true) => untagged(variants)?,
        (None, false) if words => untagged(variants)?,
        (Some(_), true) | (None, false) => {
            return Err(Error::new_spanned(
                ident,
                "a spelled enum names either `sep`, which stands between a variant's word and its payload, or `untagged`; an enum of words alone names neither",
            ));
        }
    };
    let (words_generics, reads_generics) = (
        bounded(input, &quote!(::fair_base::Word)),
        bounded(input, &quote!(::core::str::FromStr)),
    );
    let (params, args, word_bounds) = words_generics.split_for_impl();
    let (_, _, read_bounds) = reads_generics.split_for_impl();
    let saved = saved_form(
        &quote!(#ident #args),
        &input.generics,
        Shown::of(spelled.phrased),
    );
    Ok(quote! {
        /// Its variant's word and payload's word, as its `FromStr` reads them.
        #[automatically_derived]
        impl #params ::fair_base::Word for #ident #args #word_bounds {
            fn word(&self) -> impl ::core::fmt::Display + '_ {
                ::core::fmt::from_fn(move |f| {
                    #show
                })
            }
        }

        #saved

        /// The value its word spells.
        #[automatically_derived]
        impl #params ::core::str::FromStr for #ident #args #read_bounds {
            type Err = ::fair_base::Unparsed;

            fn from_str(text: &str) -> ::core::result::Result<Self, ::fair_base::Unparsed> {
                let unparsed = || ::fair_base::Unparsed::new(#what, text);
                #read
            }
        }
    })
}

/// Refuses a word that two of `spelling`, the variants a text names by word, show as.
fn once_each<'v, 'd: 'v>(
    spelling: impl Iterator<Item = &'v SpelledVariant<'d>>,
) -> Result<(), Error> {
    let mut seen: Vec<&str> = Vec::new();
    for variant in spelling {
        if seen.contains(&variant.word.as_str()) {
            return Err(Error::new(
                variant.word_span,
                "two variants show as one word, so the second would not read back",
            ));
        }
        seen.push(&variant.word);
    }
    Ok(())
}

/// A variant shows as its tag's word, then the separator and its payload when it holds one.
fn tagged(
    tag: &Ident,
    sep: &LitStr,
    variants: &[SpelledVariant<'_>],
) -> Result<(Tokens, Tokens), Error> {
    if sep.value().is_empty() {
        return Err(Error::new_spanned(sep, "a separator is not empty"));
    }
    if let Some(variant) = variants.iter().find(|v| v.word.contains(&sep.value())) {
        return Err(Error::new(
            variant.word_span,
            "a variant's word holds the separator, so its text would not read back",
        ));
    }
    once_each(variants.iter())?;
    let shows = variants.iter().map(|variant| {
        let path = &variant.path;
        match &variant.payload {
            None => quote!(#path {} => Ok(())),
            Some((member, _)) => quote!(#path { #member: payload } => {
                f.write_str(#sep)?;
                ::core::fmt::Display::fmt(&::fair_base::Word::word(payload), f)
            }),
        }
    });
    let reads = variants.iter().map(|variant| {
        let (path, name) = (&variant.path, variant.name);
        match &variant.payload {
            None => quote!((#tag::#name, ::core::option::Option::None) => Ok(#path {})),
            Some((member, ty)) => quote! {
                (#tag::#name, ::core::option::Option::Some(payload)) => payload
                    .parse::<#ty>()
                    .map(|payload| #path { #member: payload })
                    .map_err(|_| unparsed())
            },
        }
    });
    let show = quote! {
        ::core::fmt::Display::fmt(&self.tag(), f)?;
        match self {
            #(#shows,)*
        }
    };
    let read = quote! {
        let (word, payload) = match text.split_once(#sep) {
            ::core::option::Option::Some((word, payload)) => (word, ::core::option::Option::Some(payload)),
            ::core::option::Option::None => (text, ::core::option::Option::None),
        };
        match (word.parse::<#tag>().map_err(|_| unparsed())?, payload) {
            #(#reads,)*
            _ => Err(unparsed()),
        }
    };
    Ok((show, read))
}

/// A variant shows as its payload alone, or as its word when it holds none; a text reads as the first variant, in their order, that reads it. A word is compared whole, so a payload variant's tag, which may share it, plays no part.
fn untagged(variants: &[SpelledVariant<'_>]) -> Result<(Tokens, Tokens), Error> {
    once_each(variants.iter().filter(|v| v.payload.is_none()))?;
    let shows = variants.iter().map(|variant| {
        let path = &variant.path;
        match &variant.payload {
            None => {
                let word = &variant.word;
                quote!(#path {} => f.write_str(#word))
            }
            Some((member, _)) => quote!(#path { #member: payload } => {
                ::core::fmt::Display::fmt(&::fair_base::Word::word(payload), f)
            }),
        }
    });
    let reads = variants.iter().map(|variant| {
        let path = &variant.path;
        match &variant.payload {
            None => {
                let word = &variant.word;
                quote! {
                    if text == #word {
                        return Ok(#path {});
                    }
                }
            }
            Some((member, ty)) => quote! {
                if let Ok(payload) = text.parse::<#ty>() {
                    return Ok(#path { #member: payload });
                }
            },
        }
    });
    let show = quote! {
        match self {
            #(#shows,)*
        }
    };
    let read = quote! {
        #(#reads)*
        Err(unparsed())
    };
    Ok((show, read))
}
