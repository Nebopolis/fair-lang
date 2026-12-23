//! The `Codes` derive: a kind of finding codes, declared by the crate that
//! states them.

use darling::util::Flag;
use darling::{FromAttributes, FromDeriveInput, FromMeta};
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{DeriveInput, Error, LitStr};

use crate::shared::variants;

/// What `#[codes(...)]` says on the enum: the word its codes are spelled
/// under.
#[derive(FromDeriveInput)]
#[darling(attributes(codes), supports(enum_unit))]
struct CodesEnum {
    word: LitStr,
}

/// The fixed severity a code weighs, matching `fair_base::Severity`.
struct CodeSeverity(&'static str);

impl FromMeta for CodeSeverity {
    fn from_expr(expr: &syn::Expr) -> darling::Result<CodeSeverity> {
        if let syn::Expr::Path(path) = expr
            && path.qself.is_none()
        {
            if path.path.is_ident("Error") {
                return Ok(CodeSeverity("ERROR"));
            }
            if path.path.is_ident("Warning") {
                return Ok(CodeSeverity("WARNING"));
            }
            if path.path.is_ident("Note") {
                return Ok(CodeSeverity("NOTE"));
            }
            if path.path.is_ident("Gap") {
                return Ok(CodeSeverity("GAP"));
            }
        }
        Err(
            darling::Error::custom("`severity` must be `Error`, `Warning`, `Note`, or `Gap`")
                .with_span(expr),
        )
    }
}

/// What `#[codes(...)]` says on a variant: its code, and how much a
/// finding of it weighs, a severity or graded by the design.
#[derive(FromAttributes)]
#[darling(attributes(codes))]
struct CodesVariant {
    code: LitStr,
    severity: Option<CodeSeverity>,
    graded: Flag,
}

pub(crate) fn expand_codes(input: &DeriveInput) -> Result<Tokens, Error> {
    let CodesEnum { word } = CodesEnum::from_derive_input(input)?;
    let (ident, vis) = (&input.ident, &input.vis);
    let mut arms = Vec::new();
    let mut values = Vec::new();
    let mut spelled = Vec::new();
    for (path, variant) in variants(input, "Codes")? {
        let CodesVariant {
            code,
            severity,
            graded,
        } = CodesVariant::from_attributes(&variant.attrs)?;
        if spelled.contains(&code.value()) {
            return Err(Error::new_spanned(code, "a kind spells each code once"));
        }
        spelled.push(code.value());
        let weight = match (severity, graded.is_present()) {
            (Some(severity), false) => {
                let severity = format_ident!("{}", severity.0);
                quote!(::fair_base::Weight::Fixed(::fair_base::Severity::#severity))
            }
            (None, true) => quote!(::fair_base::Weight::Graded),
            _ => {
                return Err(Error::new_spanned(
                    variant,
                    "a code weighs a `severity` or is `graded`",
                ));
            }
        };
        let spelled = format!("{}.{}", word.value(), code.value());
        let says = (variant.attrs.iter())
            .filter_map(|attr| match &attr.meta {
                syn::Meta::NameValue(doc) if doc.path.is_ident("doc") => match &doc.value {
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(line),
                        ..
                    }) => Some(line.value().trim().to_owned()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" ");
        arms.push(quote! {
            #path => {
                const CODE: ::fair_base::DeclaredCode =
                    ::fair_base::DeclaredCode::new(#spelled, #weight, #says);
                &CODE
            }
        });
        values.push(path);
    }
    Ok(quote! {
        #[automatically_derived]
        impl #ident {
            /// Every code of the kind, in the order the enum states them.
            #vis const DECLARED: &'static [&'static ::fair_base::DeclaredCode] =
                &[#(#values.declared(),)*];

            /// The code's declaration.
            #[must_use]
            #vis const fn declared(self) -> &'static ::fair_base::DeclaredCode {
                match self {
                    #(#arms)*
                }
            }
        }

        #[automatically_derived]
        impl ::fair_base::KindCode for #ident {
            fn declared(self) -> &'static ::fair_base::DeclaredCode {
                #ident::declared(self)
            }
        }
    })
}
