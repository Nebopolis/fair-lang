//! The expansions of the derives whose traits are `fair-syntax`'s: a
//! node's pieces, a choice of shapes, and the name a line declares, with
//! the walk of a node over the nodes and paths its fields hold.

use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Error, Ident, Type, parse_quote};

use crate::run::{listed, one_payload};

/// The names `__part0`, `__part1`, ... for the fields of a shape.
fn bindings(fields: &syn::Fields) -> Vec<Ident> {
    (0..fields.len())
        .map(|i| format_ident!("__part{i}"))
        .collect()
}

/// The type parameters of the type `input` declares.
fn type_params(input: &DeriveInput) -> Vec<Ident> {
    input
        .generics
        .type_params()
        .map(|p| p.ident.clone())
        .collect()
}

pub(crate) fn build(input: &DeriveInput) -> Result<Tokens, Error> {
    let Data::Struct(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            "`Build` is derived for a struct",
        ));
    };
    let [Some(store)] = keys(input, "build", ["store"], 1)? else {
        return Err(Error::new_spanned(
            &input.ident,
            "this needs `#[build(store = ...)]`",
        ));
    };
    let ident = &input.ident;
    let members: Vec<_> = data.fields.members().collect();
    let parts = bindings(&data.fields);
    let mut fields = data.fields.iter().zip(&members).zip(&parts);
    let Some(((first, member), part)) = fields.next() else {
        return Err(Error::new_spanned(ident, "`Build` needs a field"));
    };
    let ty = &first.ty;
    let (mut row, mut pattern) = (quote!(#ty), quote!(#part));
    let mut copy = quote!(::core::clone::Clone::clone(&self.#member));
    for ((field, member), part) in fields {
        let ty = &field.ty;
        row = quote!((#row, #ty));
        pattern = quote!((#pattern, #part));
        copy = quote!((#copy, ::core::clone::Clone::clone(&self.#member)));
    }
    let mut generics = input.generics.clone();
    let cloned = &mut generics.make_where_clause().predicates;
    for param in type_params(input) {
        cloned.push(parse_quote!(#param: ::core::clone::Clone));
    }
    let (params, args, bounds) = generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #params ::fair_syntax::Build<#store, #row> for #ident #args #bounds {
            fn build(#pattern: #row, _: ::fair_syntax::Origin, _: &mut #store) -> Self {
                #ident { #(#members: #parts),* }
            }

            fn pieces(&self, _: &#store) -> #row {
                #copy
            }
        }
    })
}

/// The types `#[name(key = T, ...)]` on the type gives each of `keys`, in
/// their order, the first `needed` of them required. Each key is given once.
fn keys<const N: usize>(
    input: &DeriveInput,
    name: &str,
    keys: [&str; N],
    needed: usize,
) -> Result<[Option<Type>; N], Error> {
    let mut given: [Option<Type>; N] = std::array::from_fn(|_| None);
    for attr in input.attrs.iter().filter(|a| a.path().is_ident(name)) {
        attr.parse_nested_meta(|meta| {
            let at = keys.iter().position(|key| meta.path.is_ident(key));
            let Some(slot) = at.and_then(|at| given.get_mut(at)) else {
                return Err(meta.error(format!("`{name}` takes {}", keys.join(", "))));
            };
            if slot.is_some() {
                return Err(meta.error("each key is given once"));
            }
            *slot = Some(meta.value()?.parse::<Type>()?);
            Ok(())
        })?;
    }
    if given[..needed].iter().any(Option::is_none) {
        let wanted: Vec<String> = (keys[..needed].iter())
            .map(|key| format!("{key} = ..."))
            .collect();
        return Err(Error::new_spanned(
            &input.ident,
            format!("this needs `#[{name}({})]`", wanted.join(", ")),
        ));
    }
    Ok(given)
}

pub(crate) fn walk(input: &DeriveInput) -> Result<Tokens, Error> {
    let body = match &input.data {
        Data::Struct(data) => {
            let walked = data
                .fields
                .members()
                .map(|member| quote!(::fair_syntax::Walk::walk(&mut self.#member, visit);));
            quote!(#(#walked)*)
        }
        Data::Enum(data) => {
            let ident = &input.ident;
            let arms = data.variants.iter().map(|variant| {
                let name = &variant.ident;
                let parts = bindings(&variant.fields);
                let walked = parts
                    .iter()
                    .map(|part| quote!(::fair_syntax::Walk::walk(#part, visit);));
                let members = variant.fields.members();
                quote!(#ident::#name { #(#members: #parts),* } => { #(#walked)* })
            });
            quote!(match self { #(#arms)* })
        }
        Data::Union(_) => {
            return Err(Error::new_spanned(
                &input.ident,
                "`Walk` is derived for a struct or an enum",
            ));
        }
    };
    Ok(walk_impl(input, &body))
}

/// `fair_syntax::Walk` for the type `input` declares, by `body`, each type
/// parameter walked too.
fn walk_impl(input: &DeriveInput, body: &Tokens) -> Tokens {
    let ident = &input.ident;
    let mut generics = input.generics.clone();
    let walked = &mut generics.make_where_clause().predicates;
    for param in type_params(input) {
        walked.push(parse_quote!(#param: ::fair_syntax::Walk));
    }
    let (params, args, bounds) = generics.split_for_impl();
    quote! {
        #[automatically_derived]
        impl #params ::fair_syntax::Walk for #ident #args #bounds {
            fn walk<__V: ::fair_syntax::Visit>(&mut self, visit: &mut __V) {
                #body
            }
        }
    }
}

pub(crate) fn declared(input: &DeriveInput) -> Result<Tokens, Error> {
    let Data::Struct(data) = &input.data else {
        return Err(Error::new_spanned(
            &input.ident,
            "`NamedForm` is derived for a struct",
        ));
    };
    let mut marked = data
        .fields
        .members()
        .zip(&data.fields)
        .filter(|(_, field)| field.attrs.iter().any(|a| a.path().is_ident("declares")));
    let (Some((member, field)), None) = (marked.next(), marked.next()) else {
        return Err(Error::new_spanned(
            &input.ident,
            "`NamedForm` needs one field marked `#[declares]`",
        ));
    };
    let ident = &input.ident;
    let ty = &field.ty;
    let mut generics = input.generics.clone();
    let named = quote!(::fair_syntax::forms::seal::Named);
    (generics.make_where_clause().predicates).push(parse_quote!(#ty: #named));
    let (params, args, bounds) = generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #params #named for #ident #args #bounds {
            fn name(
                &self,
                store: &::fair_syntax::Store,
            ) -> ::core::option::Option<::fair_lang_base::Id<::fair_base::Name>> {
                #named::name(&self.#member, store)
            }
        }
    })
}

/// One arm of a choice: the variant's path, whether it is a unit, and the
/// arm that reads its value, `()` for a unit.
struct ChoiceArm {
    path: Tokens,
    unit: bool,
    arm: Tokens,
}

pub(crate) fn choice(input: &DeriveInput) -> Result<Tokens, Error> {
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "`Choice` cannot be derived for a generic enum",
        ));
    }
    let ([store, shape], on) = choice_keys(input)?;
    let ident = &input.ident;
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(ident, "`Choice` is derived for an enum"));
    };
    let mut arms = Vec::new();
    for variant in &data.variants {
        // A unit variant of a sealed enum reads `()`.
        let unit = on.is_some() && matches!(variant.fields, syn::Fields::Unit);
        let ty = if unit {
            parse_quote!(())
        } else {
            one_payload(
                variant,
                "a variant of a `Choice` holds the one value its arm reads",
            )?
            .clone()
        };
        let arm = listed(&variant.attrs, "arm", &variant.ident)?;
        let name = &variant.ident;
        arms.push(ChoiceArm {
            path: quote!(#ident::#name),
            unit,
            arm: quote!(::fair_syntax::arm::<#store, #ty, _>(#arm)),
        });
    }
    let starts = arms
        .iter()
        .map(|ChoiceArm { arm, .. }| quote!(.or(::fair_syntax::Shape::start(&#arm, rules))));
    let grams = arms
        .iter()
        .map(|ChoiceArm { arm, .. }| quote!(::fair_syntax::Part::of(&#arm, rules)));
    // What a read value becomes: the variant, in the newtype `on` names where one does.
    let made = |path: &Tokens, unit: bool| match &on {
        Some(on) if unit => quote!(|()| #on(#path)),
        Some(on) => quote!(|value| #on(#path(value))),
        None => quote!(#path),
    };
    let reads = arms.iter().map(|ChoiceArm { path, unit, arm }| {
        let made = made(path, *unit);
        quote! {
            let arm = #arm;
            if cur.starts(&arm) {
                return ::fair_syntax::ShapeRead::read(&arm, cur).map(#made);
            }
        }
    });
    let writes = arms.iter().map(|ChoiceArm { path, unit, arm }| {
        if *unit {
            quote!(#path => ::fair_syntax::Write::write(&#arm, &(), out),)
        } else {
            quote!(#path(value) => ::fair_syntax::Write::write(&#arm, value, out),)
        }
    });
    let (out_ty, scrutinee) = match &on {
        Some(on) => (quote!(#on), quote!(&value.0)),
        None => (quote!(#ident), quote!(value)),
    };
    // The framework is the crate's own, so the shape is no wider than it.
    let vis = match (&input.vis, &on) {
        (syn::Visibility::Public(_), _) | (_, Some(_)) => quote!(pub(crate)),
        (narrower, None) => quote!(#narrower),
    };
    let doc = format!("The shape that reads [`{ident}`].");
    Ok(quote! {
        #[doc = #doc]
        #[derive(Clone, Copy, Debug)]
        #vis struct #shape;

        #[automatically_derived]
        impl ::fair_syntax::Shape for #shape {
            type Out = #out_ty;

            fn start<R: ::fair_syntax::Starts>(&self, rules: &mut R) -> ::fair_syntax::Start {
                ::fair_syntax::Start::default() #(#starts)*
            }

            fn gram(&self, rules: &mut ::fair_syntax::Rules) -> ::fair_syntax::Gram {
                ::fair_syntax::Gram::Choice(::std::vec![#(#grams),*])
            }
        }

        #[automatically_derived]
        impl ::fair_syntax::ShapeRead<#store> for #shape {
            fn read(
                &self,
                cur: &mut ::fair_syntax::Cursor<'_, #store>,
            ) -> ::core::result::Result<#out_ty, ::fair_lang_base::Reported> {
                #(#reads)*
                ::core::result::Result::Err(cur.miss(cur.first(self)))
            }
        }

        #[automatically_derived]
        impl ::fair_syntax::Write<#store> for #shape {
            fn write(&self, value: &#out_ty, out: &mut ::fair_syntax::Printer<'_, #store>) {
                match #scrutinee {
                    #(#writes)*
                }
            }
        }
    })
}

/// The store and shape `#[choice(..)]` gives, and the newtype `on = N`
/// seals the enum in, where it names one.
fn choice_keys(input: &DeriveInput) -> Result<([Type; 2], Option<Type>), Error> {
    let [Some(store), Some(shape), on] = keys(input, "choice", ["store", "shape", "on"], 2)? else {
        return Err(Error::new_spanned(
            &input.ident,
            "this needs `#[choice(store = ..., shape = ...)]`",
        ));
    };
    Ok(([store, shape], on))
}
