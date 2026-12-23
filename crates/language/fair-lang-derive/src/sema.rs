//! The expansions of the derives whose traits are `fair-names`', a group of
//! symbol kinds, and `fair-core-ids`', a layered table.

use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Error, Type};

use crate::run::one_payload;

/// `Group` for an enum whose every variant holds one symbol id or group.
pub(crate) fn group(input: &DeriveInput) -> Result<Tokens, Error> {
    let ident = &input.ident;
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "`Group` cannot be derived for a generic enum",
        ));
    }
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(ident, "`Group` is derived for an enum"));
    };
    let mut narrow = Vec::new();
    let mut symbol = Vec::new();
    let mut ranks = Vec::new();
    let mut sames = Vec::new();
    let mut froms = Vec::new();
    for (rank, variant) in data.variants.iter().enumerate() {
        let name = &variant.ident;
        ranks.push(quote!(#ident::#name(_) => #rank));
        sames.push(quote! {
            (#ident::#name(one), #ident::#name(other)) => ::core::cmp::Ord::cmp(one, other)
        });
        let ty = one_payload(
            variant,
            "each variant of a group holds one symbol id or group",
        )?;
        narrow.push(quote! {
            if let ::core::option::Option::Some(id) = <#ty as ::fair_names::symbols::Group>::of(sym) {
                return ::core::option::Option::Some(#ident::#name(id));
            }
        });
        symbol.push(quote!(#ident::#name(id) => ::fair_names::symbols::Group::symbol(id)));
        froms.push(quote! {
            #[automatically_derived]
            impl ::core::convert::From<#ty> for #ident {
                fn from(id: #ty) -> #ident {
                    #ident::#name(id)
                }
            }
        });
    }
    let order = group_order(ident, &ranks, &sames);
    Ok(quote! {
        #[automatically_derived]
        impl ::fair_names::symbols::Group for #ident {
            fn of(sym: ::fair_names::symbols::Sym) -> ::core::option::Option<#ident> {
                #(#narrow)*
                ::core::option::Option::None
            }
        }

        #[automatically_derived]
        impl ::core::convert::From<#ident> for ::fair_names::symbols::Sym {
            fn from(of: #ident) -> ::fair_names::symbols::Sym {
                match of {
                    #(#symbol,)*
                }
            }
        }

        #(#froms)*

        #order
    })
}

/// The `Ord` and `PartialOrd` of the group `group`: by the symbol, then by
/// `sames` where two variants hold one, then by the rank of the variant.
fn group_order(group: &syn::Ident, ranks: &[Tokens], sames: &[Tokens]) -> Tokens {
    quote! {
        #[automatically_derived]
        impl ::core::cmp::Ord for #group {
            fn cmp(&self, other: &#group) -> ::core::cmp::Ordering {
                let rank = |of: &#group| -> usize {
                    match of {
                        #(#ranks,)*
                    }
                };
                let symbols =
                    ::fair_names::symbols::Group::symbol(*self).cmp(&::fair_names::symbols::Group::symbol(*other));
                // Two variants that name one symbol, as a call of an op served and one on a value do, are two values.
                symbols.then_with(|| match (self, other) {
                    #(#sames,)*
                    _ => rank(self).cmp(&rank(other)),
                })
            }
        }

        #[automatically_derived]
        impl ::core::cmp::PartialOrd for #group {
            fn partial_cmp(&self, other: &#group) -> ::core::option::Option<::core::cmp::Ordering> {
                ::core::option::Option::Some(::core::cmp::Ord::cmp(self, other))
            }
        }
    }
}

/// Parses the optional `#[layers(on)]` attribute on a `Layers` struct.
fn layers_has_on(attrs: &[syn::Attribute]) -> Result<bool, Error> {
    let mut found = attrs.iter().filter(|a| a.path().is_ident("layers"));
    let Some(attr) = found.next() else {
        return Ok(false);
    };
    if let Some(second) = found.next() {
        return Err(Error::new_spanned(
            second,
            "at most one `#[layers(..)]` attribute is allowed",
        ));
    }
    let mut has_on = false;
    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("on") {
            if !meta.input.is_empty() && !meta.input.peek(syn::Token![,]) {
                return Err(meta.error("`on` takes no arguments"));
            }
            if has_on {
                return Err(meta.error("duplicate `on` in `#[layers(..)]`"));
            }
            has_on = true;
            Ok(())
        } else {
            Err(meta.error("`#[layers(..)]` only accepts `on`"))
        }
    })?;
    Ok(has_on)
}

pub(crate) fn layers(input: &DeriveInput) -> Result<Tokens, Error> {
    let ident = &input.ident;
    let wrong = || Error::new(input.span(), "`Layers` takes a struct of one `Layered<T>`");
    let Data::Struct(data) = &input.data else {
        return Err(wrong());
    };
    let mut fields = data.fields.iter();
    let (Some(field), None) = (fields.next(), fields.next()) else {
        return Err(wrong());
    };
    let Type::Path(path) = &field.ty else {
        return Err(wrong());
    };
    let last = path.path.segments.last().ok_or_else(wrong)?;
    if last.ident != "Layered" {
        return Err(wrong());
    }
    let syn::PathArguments::AngleBracketed(args) = &last.arguments else {
        return Err(wrong());
    };
    let mut args = args.args.iter();
    let (Some(syn::GenericArgument::Type(own)), None) = (args.next(), args.next()) else {
        return Err(wrong());
    };
    let has_on = layers_has_on(&input.attrs)?;
    let member = field.ident.as_ref().map_or_else(
        || syn::Member::Unnamed(0.into()),
        |name| syn::Member::Named(name.clone()),
    );
    let (params, ty_args, bounds) = input.generics.split_for_impl();
    let on_method = if has_on {
        quote! {
            #[must_use]
            pub(crate) fn on(self) -> Self
            where
                #own: ::fair_core_ids::LayerEntries,
            {
                #ident {
                    #member: self.#member.on(),
                }
            }
        }
    } else {
        Tokens::new()
    };
    Ok(quote! {
        #[automatically_derived]
        impl #params #ident #ty_args #bounds {
            #[must_use]
            pub(crate) fn start<R>(
                base: &::fair_core_ids::TableBase<R>,
                at: fn(&R) -> &Self,
            ) -> Self
            where
                R: ?::core::marker::Sized + ::core::marker::Send + ::core::marker::Sync + 'static,
                Self: 'static,
                #own: ::fair_core_ids::LayerEntries + 'static,
            {
                #ident {
                    #member: ::fair_core_ids::Layered::start(
                        base,
                        at,
                        |table: &Self| &table.#member,
                    ),
                }
            }

            #on_method
        }
    })
}
