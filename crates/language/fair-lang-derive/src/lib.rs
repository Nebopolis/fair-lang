//! The derives of the language crates' own traits, each expanding to paths
//! of the crate that owns its trait, which re-exports it beside the trait.
//!
//! - `Diagnosed`, `MapParts` and `Leaf` fold diagnostics, map versioned
//!   language forms, and mark language leaves that hold no carried parts.
//!   `fair-lang-base` exports them beside its traits.
//! - `Build`, `Choice`, `NamedForm` and `Walk` give a syntax node's two
//!   directions to the pieces a shape reads, a choice of shapes, the name a
//!   line declares, and the node's walk over the nodes and paths it holds.
//!   `fair-syntax` uses them.
//! - `Group`, `OwnEnum`, and `Role` expand to `fair-names`, and `Layers`
//!   expands to `fair-core-ids` for layered tables.
//!
//! A proc-macro crate's derives are declared at its root, so each body here
//! is the one call to its expansion.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod base;
mod own;
mod role;
mod run;
mod sema;
mod syntax;

use proc_macro::TokenStream;

/// Implements `fair_lang_base::Diagnosed` by giving every field of a struct,
/// and every field of every variant of an enum, to the fold.
#[proc_macro_derive(Diagnosed)]
pub fn diagnosed(input: TokenStream) -> TokenStream {
    run::run(input, base::expand_diagnosed)
}

/// Implements `fair_lang_base::MapParts<W, M, E>` for a type whose last type
/// parameter is its version: the value at `W` in place of it.
#[proc_macro_derive(MapParts, attributes(parts))]
pub fn map_parts(input: TokenStream) -> TokenStream {
    run::run(input, base::expand_map_parts)
}

/// Implements `fair_base::Leaf`, `fair_base::Text`, `fair_base::Parts<P>` with
/// no parts, and `fair_lang_base::MapParts` as the value itself.
#[proc_macro_derive(Leaf, attributes(parts))]
pub fn leaf(input: TokenStream) -> TokenStream {
    run::run(input, base::expand_leaf)
}

/// Implements `fair_syntax::Build<S, P>` for a struct, where
/// `#[build(store = S)]` names the store and `P` is its fields' types as a
/// row of shapes reads them in field order: `((a, b), c)` for the fields
/// `a`, `b` and `c`, and the one field's type for one. One list of fields
/// gives both directions, so they cannot differ.
#[proc_macro_derive(Build, attributes(build))]
pub fn build(input: TokenStream) -> TokenStream {
    run::run(input, syntax::build)
}

/// Gives an enum whose every variant holds one value the shape that reads
/// it as one of its variants, chosen by the next token, and writes it.
///
/// `#[choice(store = S, shape = Name)]` on the enum names the store the
/// shape reads into and the unit struct written for the shape, which is
/// `pub(crate)`, and `#[arm(shape)]` on each variant gives the shape that
/// reads its value. Where `on = N` in `#[choice(..)]` seals the enum in the
/// newtype `N`, the shape reads and writes `N`, and a unit variant's arm
/// reads `()`.
/// An arm added is read, written, and compared by the conflict walk.
#[proc_macro_derive(Choice, attributes(choice, arm))]
pub fn choice(input: TokenStream) -> TokenStream {
    run::run(input, syntax::choice)
}

/// Implements `fair_syntax::Walk` for a struct or an enum of a tree: each
/// field, in order, of the value or its variant. A node type that lacks it
/// does not compile where a type that holds it is walked.
#[proc_macro_derive(Walk)]
pub fn walk(input: TokenStream) -> TokenStream {
    run::run(input, syntax::walk)
}

/// Implements `fair_syntax::NamedForm` for a struct as the name its field
/// marked `#[declares]` gives: the name itself, or the name a part of the
/// line declares. The marked field's type is bound by `NamedForm`, so a
/// generic field derives too.
#[proc_macro_derive(NamedForm, attributes(declares))]
pub fn declared(input: TokenStream) -> TokenStream {
    run::run(input, syntax::declared)
}

/// Implements `fair_names::symbols::Group` for an enum whose every variant holds one
/// typed symbol id or one other group: the one narrowing of a symbol to
/// it, which asks each variant's payload in turn. Also gives `From` each
/// payload into the enum, for the readers generic over a group, and the
/// enum into `fair_names::symbols::Sym`, and orders its values as their
/// symbols are ordered, which is the order declared whatever their kinds,
/// and two that name one symbol by their variants.
#[proc_macro_derive(Group)]
pub fn group(input: TokenStream) -> TokenStream {
    run::run(input, sema::group)
}

/// Implements `fair_names::language::OwnEnum` for an enum of unit variants:
/// its word is its Rust name in snake case, and each variant's word likewise.
#[proc_macro_derive(OwnEnum)]
pub fn own_enum(input: TokenStream) -> TokenStream {
    run::run(input, own::own_enum)
}

/// Implements `fair_names::marks::Role` for an enum of unit variants: each
/// variant's word is its Rust name in snake case, and `#[role(kind, many,
/// optional)]` on the enum or a variant gives the kind of declaration that
/// fills it, whether many do, and whether none need.
#[proc_macro_derive(Role, attributes(role))]
pub fn role(input: TokenStream) -> TokenStream {
    run::run(input, role::role)
}

/// Emits crate-private `start` (and `on`, with `#[layers(on)]`) methods for
/// a struct of one `Layered<T>` field.
#[proc_macro_derive(Layers, attributes(layers))]
pub fn layers(input: TokenStream) -> TokenStream {
    run::run(input, sema::layers)
}
