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
    let attrs = VisitEnum::from_derive_input(input)?;
    let SealedIn { on, .. } = SealedIn::from_derive_input(input)?;
    let (reading, all, each, vis) = match attrs {
        VisitEnum {
            reading: Some(reading),
            all: Some(all),
            each: Some(each),
            facts: None,
            reach,
        } => (reading, all, each, reach),
        VisitEnum {
            reading: None,
            all: None,
            each: None,
            facts: Some(facts),
            reach: None,
        } => return expand_facts_reading(input, on.as_ref(), &facts),
        _ => {
            return Err(Error::new_spanned(
                &input.ident,
                "`Visit` needs `#[visit(reading = ..., all = ..., each = ...)]` or `#[visit(facts = ...)]`",
            ));
        }
    };
    let ident = Owner::of(input, on.as_ref()).ty;
    let vis = match (vis, &on) {
        (Some(vis), _) => quote!(#vis),
        (None, Some(_)) => quote!(pub),
        (None, None) => {
            let vis = &input.vis;
            quote!(#vis)
        }
    };
    let scrutinee = if on.is_some() {
        quote!(&self.0)
    } else {
        quote!(self)
    };
    let method = crate::shared::method_of(&each);
    let (payloads, arms, once) = dispatch(input, ident, (&each, &method))?;
    let traits = readings(
        ident,
        &vis,
        (&reading, &each),
        &quote!(#method(&mut self, form: &F)),
    );
    let generics = &input.generics;
    let (params, args, bounds) = generics.split_for_impl();
    let mut blanket = generics.clone();
    crate::shared::push_type_param(
        &mut blanket,
        parse_quote!(__I: ?Sized #(+ #each<#payloads>)*),
    );
    let (blanket_params, _, blanket_bounds) = blanket.split_for_impl();
    let doc = format!("A reading of every variant of `{ident}`: one that reads each payload.");
    Ok(quote! {
        #traits

        #once

        #[doc = #doc]
        #vis trait #all #generics: #(#each<#payloads>)+* #bounds {}

        #[automatically_derived]
        impl #blanket_params #all #args for __I #blanket_bounds {}

        #[automatically_derived]
        impl #params #ident #args #bounds {
            /// What `with` reads the value as.
            #vis fn visit<__I: #all #args + ?Sized>(&self, with: &mut __I) -> __I::Out {
                match #scrutinee {
                    #(#arms)*
                }
            }
        }
    })
}

/// Each variant's payload, a unit variant's the type `Is` made for it, the
/// arm of `visit` that hands it to `each`'s `method`, and the
/// refusal of a payload type two variants hold.
fn dispatch(
    input: &DeriveInput,
    ident: &Ident,
    (each, method): (&Ident, &Ident),
) -> Result<(Vec<Type>, Vec<Tokens>, Tokens), Error> {
    let module = variants_module(ident);
    let mut payloads = Vec::new();
    let mut held = Vec::new();
    let mut arms = Vec::new();
    for Case {
        path,
        variant,
        held: holds,
    } in cases(input, "Visit")?
    {
        match holds {
            Held::Unit => {
                let name = &variant.ident;
                let marker: Type = parse_quote!(#module::#name);
                arms.push(quote!(#path => #each::<#marker>::#method(with, &#marker),));
                payloads.push(marker);
            }
            Held::One(ty) => {
                arms.push(quote!(#path(form) => #each::<#ty>::#method(with, form),));
                held.push(ty.clone());
                payloads.push(ty.clone());
            }
        }
    }
    Ok((payloads, arms, once(&input.generics, &held)))
}

/// A trait of the enum's own with one impl per payload type, so coherence
/// refuses a type two variants hold (E0119), whatever path or alias names
/// it: a walk reads each variant by its payload's type. The trait takes the
/// enum's type parameters, so each impl constrains them.
fn once(generics: &syn::Generics, held: &[Type]) -> Tokens {
    let (params, _, bounds) = generics.split_for_impl();
    let decls: Vec<Tokens> = generics
        .params
        .iter()
        .map(|param| match param {
            syn::GenericParam::Lifetime(lt) => {
                let life = &lt.lifetime;
                quote!(#life)
            }
            syn::GenericParam::Type(ty) => {
                let id = &ty.ident;
                quote!(#id: ?Sized)
            }
            syn::GenericParam::Const(c) => {
                let id = &c.ident;
                let ty = &c.ty;
                quote!(const #id: #ty)
            }
        })
        .collect();
    let arg_list: Vec<Tokens> = generics
        .params
        .iter()
        .map(|param| match param {
            syn::GenericParam::Lifetime(lt) => {
                let life = &lt.lifetime;
                quote!(#life)
            }
            syn::GenericParam::Type(ty) => {
                let id = &ty.ident;
                quote!(#id)
            }
            syn::GenericParam::Const(c) => {
                let id = &c.ident;
                quote!(#id)
            }
        })
        .collect();
    let args = quote!(<#(#arg_list),*>);
    quote! {
        const _: () = {
            trait HeldOnce<#(#decls),*> {}
            #(impl #params HeldOnce #args for #held #bounds {})*
        };
    }
}

/// The reading `reading`, which holds a walk's answer, and the trait `each`
/// whose one method, `signature`, answers for the form `F` of `ident`.
fn readings(
    ident: &Ident,
    vis: &Tokens,
    (reading, each): (&Ident, &Ident),
    signature: &Tokens,
) -> Tokens {
    let doc = format!("What a walk of `{ident}` answers.");
    let each_doc = format!("What a walk says of the `{ident}` form `F`.");
    quote! {
        #[doc = #doc]
        #vis trait #reading: ::fair_base::__derived::Walk {
            /// The answer.
            type Out;
        }

        #[doc = #each_doc]
        #vis trait #each<F>: #reading {
            /// The answer for `form`.
            fn #signature -> Self::Out;
        }
    }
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
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "an enum read by a trait of facts takes no parameter",
        ));
    }
    let owner = Owner::of(input, on);
    let ident = owner.ty;
    let scrutinee = if on.is_some() {
        quote!(&self.0)
    } else {
        quote!(self)
    };
    let module = reading_module(ident);
    let facts_in = from_beside(facts);
    let mut arms = Vec::new();
    for Case {
        path,
        variant,
        held,
    } in cases(input, "Visit")?
    {
        if let Held::Unit = held {
            return Err(Error::new_spanned(
                variant,
                "a reading of payload facts reads a variant that holds one payload",
            ));
        }
        arms.push(quote!(#path(value) => reading.read(value),));
    }
    let doc = format!("The reading of each `{ident}` by its payload's own type.");
    Ok(quote! {
        #[doc = #doc]
        pub(crate) mod #module {
            /// A question asked of each variant's payload.
            #[allow(private_bounds, reason = "the reading is the crate's, whatever its trait of facts reaches")]
            pub(crate) trait PayloadFacts {
                /// The answer.
                type Out;

                /// The answer of the payload `value`.
                fn read<K: #facts_in>(self, value: &K) -> Self::Out;
            }
        }

        #[automatically_derived]
        impl #ident {
            /// What `reading` answers of the value's payload.
            pub(crate) fn visit<R: #module::PayloadFacts>(&self, reading: R) -> R::Out {
                match #scrutinee {
                    #(#arms)*
                }
            }
        }
    })
}
