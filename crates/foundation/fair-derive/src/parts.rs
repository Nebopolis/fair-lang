//! The `Parts` and `Leaf` derives.

use darling::FromDeriveInput;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{DeriveInput, Error, Ident, parse_quote};

use crate::shared::{Bounds, bindings, is_param, is_text, shapes};

/// What `#[parts(...)]` says on a struct or enum deriving `Parts`.
#[derive(FromDeriveInput)]
#[darling(attributes(parts))]
struct PartsItem {
    /// The type parameter that is the type's version: a bare field of it holds no part.
    version: Option<Ident>,
}

pub(crate) fn expand_parts(input: &DeriveInput) -> Result<Tokens, Error> {
    let PartsItem { version } = PartsItem::from_derive_input(input)?;
    if let Some(ref param) = version
        && !input.generics.type_params().any(|p| p.ident == *param)
    {
        return Err(Error::new_spanned(
            param,
            "`parts(version = ...)` must name a type parameter of this type",
        ));
    }
    let shapes = shapes(input, "Parts")?;
    let ident = &input.ident;
    let mut bounds = Bounds::new(input, version.as_ref());
    let mut arms = Vec::new();
    for shape in &shapes {
        let mut members = Vec::new();
        let mut walks = Vec::new();
        for (field, (member, bound)) in shape
            .fields
            .iter()
            .zip(shape.fields.members().zip(bindings(shape.fields)))
        {
            let text = is_text(field)?;
            if version
                .as_ref()
                .is_some_and(|param| is_param(&field.ty, param))
            {
                if text {
                    return Err(Error::new_spanned(
                        field,
                        "a bare version field holds no part and cannot also be `#[parts(text)]`",
                    ));
                }
                continue;
            }
            if text {
                bounds.field(&field.ty, &|_| quote!(::fair_base::Text));
                continue;
            }
            bounds.field(&field.ty, &|_| quote!(::fair_base::Parts<__P>));
            members.push(quote!(#member: ref #bound));
            walks.push(quote!(::fair_base::Parts::<__P>::parts(#bound, each);));
        }
        let path = &shape.path;
        arms.push(quote! { #path { #(#members,)* .. } => { #(#walks)* } });
    }
    let mut generics = bounds.generics;
    crate::shared::push_type_param(&mut generics, parse_quote!(__P));
    let (impl_params, _, where_clause) = generics.split_for_impl();
    let (_, args, _) = input.generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #impl_params ::fair_base::Parts<__P> for #ident #args #where_clause {
            fn parts(&self, each: &mut dyn FnMut(__P)) {
                match *self {
                    #(#arms)*
                }
            }
        }
    })
}

pub(crate) fn expand_leaf(input: &DeriveInput) -> Result<Tokens, Error> {
    if let Some(attr) = input
        .attrs
        .iter()
        .find(|attr| attr.path().is_ident("parts"))
    {
        return Err(Error::new_spanned(
            attr,
            "`Leaf` takes `#[parts(text)]` on fields alone",
        ));
    }
    let ident = &input.ident;
    let mut bounds = Bounds::new(input, None);
    for shape in shapes(input, "Leaf")? {
        for field in shape.fields {
            if is_text(field)? {
                bounds.field(&field.ty, &|_| quote!(::fair_base::Text));
            } else {
                bounds.field(&field.ty, &|_| quote!(::fair_base::Leaf));
            }
        }
    }
    let leaf = bounds.generics;
    let (leaf_params, args, leaf_bounds) = leaf.split_for_impl();
    let mut walk = leaf.clone();
    crate::shared::push_type_param(&mut walk, parse_quote!(__P));
    let (walk_params, _, walk_bounds) = walk.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #leaf_params ::fair_base::Text for #ident #args #leaf_bounds {}

        #[automatically_derived]
        impl #leaf_params ::fair_base::Leaf for #ident #args #leaf_bounds {}

        #[automatically_derived]
        impl #walk_params ::fair_base::Parts<__P> for #ident #args #walk_bounds {
            fn parts(&self, _: &mut dyn FnMut(__P)) {}
        }
    })
}
