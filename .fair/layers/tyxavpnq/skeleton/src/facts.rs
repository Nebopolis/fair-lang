//! The `facts` attribute: a trait of facts asked of each variant through
//! the dispatch `Is` or `Visit` writes.

use darling::FromMeta;
use darling::ast::NestedMeta;
use darling::util::Flag;
use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::visit_mut::{self, VisitMut};
use syn::{Error, Ident, Type};

use crate::is::reading_module;
use crate::saved::{Shown, saved_form};
use crate::shared::{method_of, snake};

/// Whose facts the trait states.
#[derive(FromMeta)]
pub(crate) enum FactsOf {
    /// Each variant's own type states them, of an enum that derives `Is`.
    Of(syn::Path),
    /// Each variant's payload states them, of an enum that derives `Visit`.
    PayloadOf(syn::Path),
}

/// What `#[facts(...)]` says: whose facts the trait states, and, for a
/// trait with a name, whether the enum writes its own phrase.
pub(crate) struct Facts {
    of: FactsOf,
    phrased: Flag,
}

pub(crate) fn facts_of(attr: Tokens) -> Result<Facts, Error> {
    todo!()
}

/// `ty` with each elided lifetime of a reference, and each `'_`, made `'__a`.
fn lifetimed(ty: &Type) -> Type {
    todo!()
}

/// The path of the enum's reading `trait_name` in the module beside it:
/// `VariantFacts` where `Is` writes it, `PayloadFacts` where `Visit` does.
fn reading_of(of: &syn::Path, trait_name: &str) -> Result<Tokens, Error> {
    todo!()
}

pub(crate) fn expand_facts(facts: &Facts, item: &syn::ItemTrait) -> Result<Tokens, Error> {
    todo!()
}

/// What the fact `NAME` gives an enum of facts: its word is its name, which
/// it is saved as and which reads back as its variant, through `E::EVERY`,
/// the list of every value `Is` writes where the enum is `named`. It shows
/// as its name, unless `phrased`.
fn named(of: &syn::Path, phrased: Flag) -> Tokens {
    todo!()
}

/// The facts of an enum whose variants hold payloads: the enum implements
/// the trait, each fact asked of the variant's payload. Every fact is a fn
/// of `&self`, since an enum states no fact apart from its value.
fn expand_value_facts(
    of: &syn::Path,
    item: &syn::ItemTrait,
    reading: &Tokens,
) -> Result<Tokens, Error> {
    todo!()
}

/// A fact's arguments carried to the type that states it, in a struct
/// `Fact` over one lifetime, `'__a`, with what the fact gives there.
struct Carried<'s> {
    lifetimes: Vec<&'s syn::Lifetime>,
    args: Vec<&'s Ident>,
    types: Vec<&'s Type>,
    out: Tokens,
    out_held: Tokens,
    holder: Tokens,
}

impl<'s> Carried<'s> {
    fn of(sig: &'s syn::Signature) -> Result<Carried<'s>, Error> {
        todo!()
    }

    /// The fields that hold the arguments.
    fn index(&self) -> impl Iterator<Item = syn::Index> + use<> {
        todo!()
    }
}

/// The accessor of a fact asked through a fn: its arguments are carried to
/// the variant's type.
fn fact_fn(fact: &syn::TraitItemFn, facts: &Ident, reading: &Tokens) -> Result<Tokens, Error> {
    todo!()
}
