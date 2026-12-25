//! The expansions of the derives whose traits are `fair-syntax`'s: a
//! node's pieces, a choice of shapes, and the name a line declares, with
//! the walk of a node over the nodes and paths its fields hold.

use proc_macro2::TokenStream as Tokens;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Error, Ident, Type, parse_quote};

use crate::run::{listed, one_payload};

/// The names `__part0`, `__part1`, ... for the fields of a shape.
fn bindings(fields: &syn::Fields) -> Vec<Ident> {
    todo!()
}

/// The type parameters of the type `input` declares.
fn type_params(input: &DeriveInput) -> Vec<Ident> {
    todo!()
}

pub(crate) fn build(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// The types `#[name(key = T, ...)]` on the type gives each of `keys`, in
/// their order, the first `needed` of them required. Each key is given once.
fn keys<const N: usize>(
    input: &DeriveInput,
    name: &str,
    keys: [&str; N],
    needed: usize,
) -> Result<[Option<Type>; N], Error> {
    todo!()
}

pub(crate) fn walk(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// `fair_syntax::Walk` for the type `input` declares, by `body`, each type
/// parameter walked too.
fn walk_impl(input: &DeriveInput, body: &Tokens) -> Tokens {
    todo!()
}

pub(crate) fn declared(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// One arm of a choice: the variant's path, whether it is a unit, and the
/// arm that reads its value, `()` for a unit.
struct ChoiceArm {
    path: Tokens,
    unit: bool,
    arm: Tokens,
}

pub(crate) fn choice(input: &DeriveInput) -> Result<Tokens, Error> {
    todo!()
}

/// The store and shape `#[choice(..)]` gives, and the newtype `on = N`
/// seals the enum in, where it names one.
fn choice_keys(input: &DeriveInput) -> Result<([Type; 2], Option<Type>), Error> {
    todo!()
}
