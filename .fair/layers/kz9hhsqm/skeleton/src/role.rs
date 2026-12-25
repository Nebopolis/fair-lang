//! The expansion of the derive of `fair_names::marks::Role`: a closed list
//! of roles, each a word, read from the declarations of std that carry
//! `given <word>`.

use proc_macro2::{Ident, Span, TokenStream as Tokens};
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Error, Fields};

use crate::own::{is_name, snake};

/// Known declaration kinds accepted in `#[role(<kind>, ...)]`, matching
/// `fair_names::symbols::SymbolKind`.
const ROLE_KINDS: &[(&str, &str)] = &[
    ("module", "Module"),
    ("section", "Section"),
    ("record", "Record"),
    ("enum", "Enum"),
    ("variant", "Variant"),
    ("subset", "Subset"),
    ("field", "Field"),
    ("alias", "Alias"),
    ("unit", "Unit"),
    ("const", "Const"),
    ("var", "Var"),
    ("fn", "Fn"),
    ("effect", "Effect"),
    ("machine", "Machine"),
    ("rule", "Rule"),
    ("interface", "Interface"),
    ("op", "Op"),
    ("provision", "Provision"),
    ("answer", "Answer"),
    ("component", "Component"),
    ("value", "Value"),
    ("type_param", "TypeParam"),
    ("param", "Param"),
    ("each", "Each"),
    ("ranged", "Ranged"),
    ("bind", "Bind"),
    ("form_name", "FormName"),
];

/// A validated declaration kind from `#[role(<kind>, ...)]`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct RoleKind {
    pascal: &'static str,
}

impl RoleKind {
    fn from_ident(ident: &Ident) -> Option<RoleKind> {
        todo!()
    }

    fn id_ty(self, span: Span) -> Ident {
        todo!()
    }
}

/// Role options shared between enum defaults and variant overrides.
#[derive(Clone, Copy)]
struct RoleSpec {
    kind: Option<(RoleKind, Span)>,
    many: bool,
    optional: bool,
}

/// Enum-level `#[role(...)]` options, including whether to generate the
/// `<Ident>s<'m>` lookup struct.
struct EnumSpec {
    defaults: RoleSpec,
    find: bool,
}

/// Finds the single `#[role(..)]` attribute on `attrs`, if any.
fn role_attr(attrs: &[Attribute]) -> Result<Option<&Attribute>, Error> {
    todo!()
}

/// Parses enum-level `#[role(..)]` options.
fn parse_enum_spec(attrs: &[Attribute]) -> Result<EnumSpec, Error> {
    todo!()
}

/// Parses variant-level `#[role(..)]` options over `defaults`, returning the
/// resolved spec and any explicit `word = "..."` override.
fn parse_variant_spec(
    attrs: &[Attribute],
    defaults: RoleSpec,
) -> Result<(RoleSpec, Option<(String, Span)>), Error> {
    todo!()
}

/// One role of a vocabulary, for generated typed readers and `#[role(find)]`:
/// its field/method ident and parsed variant metadata.
struct RoleField<'a> {
    field: Ident,
    variant: ParsedVariant<'a>,
}

/// The struct of the declarations of a model that fill each role of
/// `ident`, one handle a field, and the one `find` that builds it: a
/// required role is a handle, an optional one an `Option`, and one many fill
/// a `Vec`.
fn found(ident: &Ident, vis: &syn::Visibility, held: &[RoleField<'_>]) -> Result<Tokens, Error> {
    todo!()
}

/// Typed per-variant readers on `ident`, generated from each variant's kind,
/// `many`, and `optional` flags so callers never state a role's kind twice.
fn readers(ident: &Ident, vis: &syn::Visibility, held: &[RoleField<'_>]) -> Tokens {
    todo!()
}

/// Parsed metadata for one variant of a `Role` enum.
struct ParsedVariant<'a> {
    name: &'a Ident,
    word: String,
    role_kind: RoleKind,
    kind: Ident,
    id_ty: Ident,
    many: bool,
    optional: bool,
}

/// Parses every variant of `data` against the enum-level `defaults`.
fn parse_variants(
    data: &syn::DataEnum,
    defaults: RoleSpec,
) -> Result<Vec<ParsedVariant<'_>>, Error> {
    todo!()
}

/// Validates and converts each parsed variant into a `RoleField` entry whose field
/// and method ident is checked not to be a Rust keyword.
fn to_held(parsed: Vec<ParsedVariant<'_>>) -> Result<Vec<RoleField<'_>>, Error> {
    todo!()
}

pub(crate) fn role(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

#[cfg(test)]
mod tests {
    use syn::DeriveInput;

    use super::role;

    #[test]
    fn keyword_role_word_is_refused_with_compile_error_naming_the_role() {
        todo!()
    }

    #[test]
    fn keyword_role_word_on_optional_role_is_refused_with_compile_error() {
        todo!()
    }

    #[test]
    fn unknown_role_flag_is_refused() {
        todo!()
    }

    #[test]
    fn duplicate_role_kind_is_refused() {
        todo!()
    }

    #[test]
    fn find_on_variant_is_refused() {
        todo!()
    }

    #[test]
    fn duplicate_role_word_and_empty_find_are_refused_and_visibility_preserved() {
        todo!()
    }
}
