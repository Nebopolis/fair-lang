//! The schemas of values saved and sent as text: a text, or one word of a
//! closed set, each as its `fair_base::Word` spells it.

use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{DeriveInput, Error, Fields, WherePredicate, parse_quote};

/// Whether `name` in a `#[serde(from = "...")]` or `#[serde(try_from = "...")]`
/// attribute names `String`.
fn is_string_name(name: &str) -> bool {
    matches!(
        name.trim(),
        "String" | "std::string::String" | "::std::string::String"
    )
}

/// The trait bound proving a `TextSchema` type travels on the wire as a string:
/// `From<String>` / `TryFrom<String>` when `#[serde(from/try_from = "String")]`
/// converts it from a string, string-typed field bounds when
/// `#[serde(transparent)]` wraps a single string field, or `fair_base::Word`
/// otherwise.
fn text_wire_bound(input: &DeriveInput, ty: &Tokens) -> WherePredicate {
    let mut from_string = false;
    let mut try_from_string = false;
    let mut transparent = false;
    for attr in &input.attrs {
        if !attr.path().is_ident("serde") {
            continue;
        }
        let _ = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("transparent") {
                transparent = true;
                return Ok(());
            }
            if meta.path.is_ident("from") || meta.path.is_ident("try_from") {
                let lit: syn::LitStr = meta.value()?.parse()?;
                if is_string_name(&lit.value()) {
                    if meta.path.is_ident("from") {
                        from_string = true;
                    } else {
                        try_from_string = true;
                    }
                }
                return Ok(());
            }
            if meta.input.peek(syn::Token![=]) {
                let _: syn::Expr = meta.value()?.parse()?;
            } else if meta.input.peek(syn::token::Paren) {
                let inner;
                syn::parenthesized!(inner in meta.input);
                let _: Tokens = inner.parse()?;
            }
            Ok(())
        });
    }
    if from_string {
        return parse_quote!(#ty: ::core::convert::From<::std::string::String>);
    }
    if try_from_string {
        return parse_quote!(#ty: ::core::convert::TryFrom<::std::string::String>);
    }
    if transparent
        && let syn::Data::Struct(data) = &input.data
        && let [field] = data.fields.iter().collect::<Vec<_>>().as_slice()
    {
        let field_ty = &field.ty;
        return parse_quote!(#field_ty: ::core::convert::From<::std::string::String> + ::core::convert::AsRef<str>);
    }
    parse_quote!(#ty: ::fair_base::Word)
}

pub(crate) fn expand_text_schema(input: &DeriveInput) -> Result<Tokens, Error> {
    if matches!(input.data, syn::Data::Union(_)) {
        return Err(Error::new_spanned(
            input,
            "`TextSchema` is for a struct or an enum",
        ));
    }
    let ident = &input.ident;
    let name = ident.to_string();
    let (_, ty_generics, _) = input.generics.split_for_impl();
    let ty = quote!(#ident #ty_generics);
    let mut generics = input.generics.clone();
    generics
        .make_where_clause()
        .predicates
        .push(text_wire_bound(input, &ty));
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        impl #impl_generics ::schemars::JsonSchema for #ty #where_clause {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> ::std::borrow::Cow<'static, str> {
                ::std::borrow::Cow::Borrowed(#name)
            }

            fn json_schema(generator: &mut ::schemars::SchemaGenerator) -> ::schemars::Schema {
                <::std::string::String as ::schemars::JsonSchema>::json_schema(generator)
            }
        }
    })
}

/// Whether `attr` is one schemars reads: a doc comment, or a `serde` or `schemars` attribute.
fn read_by_schemars(attr: &syn::Attribute) -> bool {
    ["doc", "serde", "schemars"]
        .iter()
        .any(|name| attr.path().is_ident(name))
}

/// The fields `fields`, each with only the attributes schemars reads.
fn schema_fields(fields: &Fields) -> Fields {
    let mut fields = fields.clone();
    for field in &mut fields {
        field.attrs.retain(read_by_schemars);
    }
    fields
}

pub(crate) fn expand_fields_schema(input: &DeriveInput) -> Result<Tokens, Error> {
    let ident = &input.ident;
    let generics = &input.generics;
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();
    let attrs = (input.attrs.iter()).filter(|attr| read_by_schemars(attr));
    let body = match &input.data {
        syn::Data::Struct(data) => {
            let fields = schema_fields(&data.fields);
            match fields {
                Fields::Named(_) => quote! { struct #ident #generics #where_clause #fields },
                Fields::Unnamed(_) => quote! { struct #ident #generics #fields #where_clause; },
                Fields::Unit => quote! { struct #ident #generics #where_clause; },
            }
        }
        syn::Data::Enum(data) => {
            let variants = data.variants.iter().map(|variant| {
                let attrs = (variant.attrs.iter()).filter(|attr| read_by_schemars(attr));
                let (name, fields) = (&variant.ident, schema_fields(&variant.fields));
                quote! { #(#attrs)* #name #fields }
            });
            quote! { enum #ident #generics #where_clause { #(#variants),* } }
        }
        syn::Data::Union(_) => {
            return Err(Error::new_spanned(
                input,
                "`FieldsSchema` is for a struct or an enum",
            ));
        }
    };
    let mut bounds = where_clause.map_or_else(Vec::new, |clause| {
        clause
            .predicates
            .iter()
            .map(|bound| quote!(#bound))
            .collect()
    });
    bounds.push(quote!(#ident #ty_generics: ::schemars::JsonSchema));
    let alias_params = generics.params.iter().map(|param| match param {
        syn::GenericParam::Lifetime(lt) => {
            let lt = &lt.lifetime;
            quote!(#lt)
        }
        syn::GenericParam::Type(ty) => {
            let id = &ty.ident;
            quote!(#id)
        }
        syn::GenericParam::Const(c) => {
            let id = &c.ident;
            let ty = &c.ty;
            quote!(const #id: #ty)
        }
    });
    let alias_generics = (!generics.params.is_empty()).then(|| quote!(<#(#alias_params),*>));
    // The outer alias names the real type (module-level or function-local) before the inner copy shadows `#ident` so schemars names and ids its schema as the type's own.
    Ok(quote! {
        const _: () = {
            type __FieldsSchemaTarget #alias_generics = #ident #ty_generics;

            #[expect(
                clippy::disallowed_macros,
                reason = "schemars builds a schema through serde_json's json!"
            )]
            const _: () = {
                #[derive(::schemars::JsonSchema)]
                #[allow(dead_code, reason = "a copy of the type's shape that only its schema reads")]
                #(#attrs)*
                #body

                #[automatically_derived]
                impl #impl_generics ::schemars::JsonSchema for __FieldsSchemaTarget #ty_generics
                where
                    #(#bounds),*
                {
                    fn inline_schema() -> bool {
                        <#ident #ty_generics as ::schemars::JsonSchema>::inline_schema()
                    }

                    fn schema_name() -> ::std::borrow::Cow<'static, str> {
                        <#ident #ty_generics as ::schemars::JsonSchema>::schema_name()
                    }

                    fn schema_id() -> ::std::borrow::Cow<'static, str> {
                        <#ident #ty_generics as ::schemars::JsonSchema>::schema_id()
                    }

                    fn json_schema(generator: &mut ::schemars::SchemaGenerator) -> ::schemars::Schema {
                        <#ident #ty_generics as ::schemars::JsonSchema>::json_schema(generator)
                    }
                }
            };
        };
    })
}

pub(crate) fn expand_word_schema(input: &DeriveInput) -> Result<Tokens, Error> {
    if !input.generics.params.is_empty() || input.generics.where_clause.is_some() {
        return Err(Error::new_spanned(
            &input.generics,
            "`WordSchema` is for a fieldless enum with no generic parameters",
        ));
    }
    let syn::Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(
            input,
            "`WordSchema` is for a fieldless enum",
        ));
    };
    let ident = &input.ident;
    let name = ident.to_string();
    let mut words = Vec::new();
    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(Error::new_spanned(
                variant,
                "`WordSchema` is for a fieldless enum",
            ));
        }
        let doc: Vec<String> = (variant.attrs.iter())
            .filter_map(|attr| match &attr.meta {
                syn::Meta::NameValue(meta) if meta.path.is_ident("doc") => match &meta.value {
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(text),
                        ..
                    }) => Some(text.value().trim().to_owned()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let (variant, doc) = (&variant.ident, doc.join(" "));
        words.push(quote! {
            ::schemars::json_schema!({
                "const": ::fair_base::Word::word(&#ident::#variant).to_string(),
                "description": #doc,
                "type": "string",
            })
        });
    }
    Ok(quote! {
        #[automatically_derived]
        impl ::schemars::JsonSchema for #ident {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> ::std::borrow::Cow<'static, str> {
                ::std::borrow::Cow::Borrowed(#name)
            }

            #[expect(
                clippy::disallowed_macros,
                reason = "schemars builds a schema through serde_json's json!"
            )]
            fn json_schema(_: &mut ::schemars::SchemaGenerator) -> ::schemars::Schema {
                let words: ::std::vec::Vec<::schemars::Schema> = ::std::vec![#(#words),*];
                ::schemars::json_schema!({ "oneOf": words })
            }
        }
    })
}
