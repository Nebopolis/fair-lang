//! The `Variants` derive: each variant's tag, and the projection of a
//! variant that asks for one.

use darling::ast::NestedMeta;
use darling::util::{Flag, Override, PathList};
use darling::{FromAttributes, FromDeriveInput, FromMeta};
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{DeriveInput, Error, Ident, LitStr, Type};

use crate::is::SealedIn;
use crate::shared::{bindings, snake, variants};
use crate::spelled::{SpelledEnum, SpelledVariant, spelled_enum};

/// What `#[variants(...)]` says on the enum.
#[derive(FromDeriveInput)]
#[darling(attributes(variants), supports(enum_any))]
struct VariantsEnum {
    /// The tag, `ETag` or the name given.
    tag: Option<Override<Ident>>,
    /// More derives of the tag.
    #[darling(default)]
    derive: PathList,
    /// The tag and `tag()` are the crate's alone, whatever the enum's visibility.
    crate_tag: Flag,
    /// The tag's word as a `const fn into_str`, which a constant can read.
    const_str: Flag,
    /// The enum's word, `FromStr` and serde form, from its variants' words.
    spelled: Option<SpelledEnum>,
}

/// What `#[variants(...)]` says on a variant.
#[derive(FromAttributes)]
#[darling(attributes(variants))]
struct VariantsVariant {
    /// The tag's name, in place of the variant's in snake case.
    name: Option<LitStr>,
    /// The variant has a projection, `as_v` or `is_v`, by reference or copied.
    project: Option<Project>,
}

/// How `as_v` gives the payload, by reference or copied with
/// `project(copied)`, and its reach, narrower with `project(vis = "...")`.
struct Project {
    given: Given,
    reach: Option<syn::Visibility>,
}

/// How `as_v` gives the payload.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Given {
    ByRef,
    Copied,
}

impl FromMeta for Project {
    fn from_word() -> darling::Result<Project> {
        todo!()
    }

    fn from_list(items: &[NestedMeta]) -> darling::Result<Project> {
        todo!()
    }
}

impl VariantsEnum {
    /// Whether the enum has a tag: only where it asks for one, by `tag` or
    /// `const_str`, or for a spelling that reads its tag's word. `crate_tag`
    /// and `derive` on an enum with none are refused.
    fn tagged(&self, ident: &Ident) -> Result<bool, Error> {
        todo!()
    }
}

pub(crate) fn expand_variants(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// The variant at `path` as its enum's spelling shows it: its word, `name`
/// or its own in snake case, and its one payload where it holds one.
fn spelled_variant<'d>(
    path: &Tokens,
    variant: &'d syn::Variant,
    name: Option<&LitStr>,
) -> Result<SpelledVariant<'d>, Error> {
    todo!()
}

/// Where the projections are written: on the newtype the enum is
/// sealed in, at its reach, or on the enum itself.
struct Sealed<'d> {
    on: Option<&'d Ident>,
    vis: Tokens,
}

impl Sealed<'_> {
    /// The enum within `self`, by reference.
    fn inner(&self) -> Tokens {
        todo!()
    }
}

/// The tag enum and `tag()`, which gives a value's tag.
fn tagging(
    input: &DeriveInput,
    (tag, tag_vis): (&Ident, &Tokens),
    tag_derives: (&[syn::Path], bool),
    names: &[(&Ident, Option<LitStr>)],
) -> Tokens {
    todo!()
}

/// The enum `tag` of a variant for each of the enum's. Its names, the
/// variant's in snake case unless `#[variants(name = "...")]` gives one,
/// its read back from them, its list in the order of the variants and,
/// where `const_str` asks, its `const fn into_str` are strum's.
fn tag_enum(
    input: &DeriveInput,
    (tag, vis): (&Ident, &Tokens),
    (derives, const_str): (&[syn::Path], bool),
    names: &[(&Ident, Option<LitStr>)],
) -> Tokens {
    todo!()
}

/// `as_v` for a single-field variant at `path`, or `is_v` for a unit variant.
/// Copied, `as_v` gives the one payload by value.
fn projection(
    sealed: &Sealed<'_>,
    (path, variant): (&Tokens, &syn::Variant),
    project: &Project,
) -> Result<Tokens, Error> {
    todo!()
}
