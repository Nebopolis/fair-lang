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
    todo!()
}
