//! The expansion of the derive of `fair_names::language::OwnEnum`: an enum
//! whose Rust variants are its only list, and whose declaration its owner
//! writes from them.

use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{Data, DeriveInput, Error, Fields};

/// The words of `name`'s camel case, joined by `_` in lower case.
pub(crate) fn snake(name: &str) -> String {
    todo!()
}

/// Whether `text` is a valid `.fair` identifier: an ASCII letter, then ASCII
/// letters, digits, or `_`. Mirrors `fair_base::name::is_word`.
pub(crate) fn is_name(text: &str) -> bool {
    todo!()
}

pub(crate) fn own_enum(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

#[cfg(test)]
mod tests {
    use syn::DeriveInput;

    use super::own_enum;

    #[test]
    fn variant_that_is_no_name_is_refused_with_derive_error() {
        todo!()
    }

    #[test]
    fn enum_name_that_is_no_name_is_refused_with_derive_error() {
        todo!()
    }
}
