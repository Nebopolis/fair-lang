//! The `Is` derive: each variant of an enum made a type of its own, and
//! with `on` the whole surface of the newtype the enum is sealed in.

use darling::ast::NestedMeta;
use darling::util::Flag;
use darling::{FromAttributes, FromDeriveInput, FromMeta};
use heck::ToShoutySnakeCase;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Attribute, DeriveInput, Error, Fields, Ident};

use crate::saved::{Shown, saved_form};
use crate::shared::{method_of, snake, variants};

/// The module that holds the types of the variants of `ident`'s enum.
pub(crate) fn variants_module(ident: &Ident) -> Ident {
    todo!()
}

/// The module, visible to the crate alone, that holds an enum's reading by
/// a trait of facts.
pub(crate) fn reading_module(ident: &Ident) -> Ident {
    todo!()
}

/// The path of the reading `facts` names from the module beside it: as
/// written where it is absolute, else from the module's parent.
pub(crate) fn from_beside(facts: &syn::Path) -> Tokens {
    todo!()
}

/// The type an enum's items are written for: the newtype `on` names, whose
/// one field the private enum is, or the enum itself. Either takes the
/// enum's parameters in order.
pub(crate) struct Owner<'d> {
    /// The type every item is written for.
    pub(crate) ty: &'d Ident,
    /// Whether the enum sits in the newtype `ty`.
    on: bool,
    /// The enum's parameters, which the newtype takes too.
    generics: &'d syn::Generics,
}

impl<'d> Owner<'d> {
    pub(crate) fn of(input: &'d DeriveInput, on: Option<&'d Ident>) -> Owner<'d> {
        todo!()
    }

    /// The type with its parameters, `N<T>`.
    pub(crate) fn full(&self) -> Tokens {
        todo!()
    }

    /// The enum's value of `self.ty`, from the expression `value`.
    pub(crate) fn wrap(&self, value: &Tokens) -> Tokens {
        todo!()
    }

    /// The enum within `self`, as a match reads it.
    pub(crate) fn inner(&self) -> Tokens {
        todo!()
    }
}

/// The newtype `#[is(on = N)]` seals the enum in, which the other derives
/// write their items on, and its reach where narrower than `pub`.
#[derive(FromDeriveInput)]
#[darling(attributes(is), allow_unknown_fields)]
pub(crate) struct SealedIn {
    pub(crate) on: Option<Ident>,
    #[darling(rename = "vis")]
    pub(crate) reach: Option<syn::Visibility>,
}

/// What `#[is(...)]` says on the enum.
#[derive(FromDeriveInput)]
#[darling(attributes(is), supports(enum_any))]
struct IsEnum {
    /// The newtype the enum is the one field of, for which every item is written.
    on: Option<Ident>,
    /// The trait of facts each variant's type states.
    facts: Option<syn::Path>,
    /// The reading also lists every value, which a trait of facts with a name searches to read a name back.
    named: Flag,
    /// The type also gives `facts<T>`, each variant type's `Has<T>`, and its variants' types reach as far as it does.
    has: Flag,
    /// The unit variants' types reach as far as the type does, for a visitor read outside the crate.
    markers: Flag,
    /// The newtype's reach where narrower than `pub`: with `has` or `markers`, of the variants' types and of `facts<T>`, for rows its own crate alone states.
    #[darling(rename = "vis")]
    reach: Option<syn::Visibility>,
    /// The traits the newtype passes through to the enum.
    #[darling(default)]
    forward: Forward,
    /// With `forward(Word)`, the newtype writes its own `Display`, the phrase a person reads, in place of its word.
    phrased: Flag,
    /// The newtype gets no equality, and the enum need have none.
    no_eq: Flag,
}

/// The traits `#[is(forward(..))]` passes through from the newtype to the enum.
#[derive(Default, FromMeta)]
struct Forward {
    #[darling(rename = "Word")]
    word: Flag,
    #[darling(rename = "Display")]
    display: Flag,
    #[darling(rename = "FromStr")]
    from_str: Option<Parsed>,
    #[darling(rename = "JsonSchema")]
    json_schema: Flag,
}

/// `FromStr(err = E)`: the error the newtype's read names, since the
/// enum's own would name the private enum in a public impl.
#[derive(FromMeta)]
struct Parsed {
    err: syn::Path,
}

/// What `#[is(...)]` says on a variant.
#[derive(FromAttributes)]
#[darling(attributes(is))]
struct IsVariant {
    /// The type that stands for the variant, in place of one made for it.
    ty: Option<syn::Type>,
    /// Another crate builds the variant.
    built: Option<Built>,
}

/// How another crate builds a variant: a constant or constructor at a
/// reach, the newtype's where none is given, or `From` its one field.
enum Built {
    At(Option<syn::Visibility>),
    From,
}

impl FromMeta for Built {
    fn from_word() -> darling::Result<Built> {
        todo!()
    }

    fn from_string(value: &str) -> darling::Result<Built> {
        todo!()
    }

    fn from_list(items: &[NestedMeta]) -> darling::Result<Built> {
        todo!()
    }
}

/// What the derive writes, gathered variant by variant.
#[derive(Default)]
struct Written {
    types: Vec<Tokens>,
    kinds: Vec<Tokens>,
    tys: Vec<Tokens>,
    patterns: Vec<Tokens>,
    /// The values another crate may build of each unit variant, for the list of every value.
    listed: Vec<Tokens>,
    /// The constants and constructors on the type.
    built: Vec<Tokens>,
    /// The `From` impls of variants built from their one field.
    froms: Vec<Tokens>,
}

impl IsEnum {
    /// Refuses generic enums without `on`, and `vis` with nothing to narrow.
    fn validate(&self, input: &DeriveInput) -> Result<(), Error> {
        todo!()
    }
}

pub(crate) fn expand_is(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// The newtype's equality, unless `no_eq`, and the traits it forwards,
/// which only an enum sealed in a newtype asks for.
fn sealed(
    owner: &Owner<'_>,
    input: &DeriveInput,
    no_eq: Flag,
    (forward, phrased): (&Forward, Flag),
) -> Result<(Option<Tokens>, Option<Tokens>), Error> {
    todo!()
}

/// What the derive writes for one variant: its type, its seal, its
/// `IsUnit` where another crate may build it, and how it is built.
fn variant_items(
    owner: &Owner<'_>,
    has: bool,
    (path, variant): (&Tokens, &syn::Variant),
    written: &mut Written,
) -> Result<(), Error> {
    todo!()
}

/// The constant, constructor or `From` impl through which another crate
/// builds the variant at `path`.
fn build(
    owner: &Owner<'_>,
    (path, variant): (&Tokens, &syn::Variant),
    built: &Built,
    docs: &[&Attribute],
    written: &mut Written,
) -> Result<(), Error> {
    todo!()
}

/// The generics of the impl of `bound` for the newtype: the enum's own,
/// bounded where the enum takes parameters, since its own impl answers.
fn bounded(owner: &Owner<'_>, input: &DeriveInput, bound: &Tokens) -> syn::Generics {
    todo!()
}

/// `PartialEq` and `Eq` on the newtype, written by hand: a derived
/// equality makes each constant of it a pattern another crate could
/// match, and a hand-written one makes none.
fn equality(owner: &Owner<'_>, input: &DeriveInput) -> Tokens {
    todo!()
}

/// The traits `forward` names, each passed through to the enum's own impl;
/// with `Word`, the newtype's saved form and, unless `phrased`, its `Display`
/// as that word.
fn forwarding(
    owner: &Owner<'_>,
    input: &DeriveInput,
    forward: &Forward,
    phrased: Flag,
) -> Result<Tokens, Error> {
    todo!()
}

/// `facts<T>`, the row of type `T` each variant's type states, which a
/// constant can ask.
fn rows(owner: &Owner<'_>, vis: &Tokens, patterns: &[Tokens], tys: &[Tokens]) -> Tokens {
    todo!()
}

/// The list of every value, which the read of a name searches, of an enum
/// whose every variant is a unit.
fn every(owner: &Owner<'_>, all: &[(Tokens, &syn::Variant)]) -> Result<Tokens, Error> {
    todo!()
}

/// The one dispatch from a value to its variant's type, which a trait of
/// facts asks each fact through, where the enum names one, with the list
/// of every value where the enum is `named`.
fn reading(
    owner: &Owner<'_>,
    (facts, named): (Option<&syn::Path>, Flag),
    (patterns, tys): (&[Tokens], &[Tokens]),
    all: &[(Tokens, &syn::Variant)],
) -> Result<Option<Tokens>, Error> {
    todo!()
}
