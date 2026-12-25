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
        todo!()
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
    todo!()
}
