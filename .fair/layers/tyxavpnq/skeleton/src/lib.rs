//! The foundation's derives: the walks that follow a type's fields, and the
//! derives that follow an enum's variants. `fair-base` exports each beside
//! the trait it implements, so a type names both with one `use`. Each does
//! one job, and writes only what its callers read: no generated projection,
//! accessor, or fact is under an allowance of dead code, so an unused one is
//! a warning in the crate that derives it. The only generated allowances are
//! `#[allow(dead_code)]` on `FieldsSchema`'s schema-only copy,
//! `#[allow(unreachable_pub)]` on `facts` accessors, `#[allow(private_bounds)]`
//! on crate-private reading traits, and `#[expect(clippy::disallowed_macros)]`
//! where `schemars` expands `serde_json::json!`.
//!
//! - `Parts` walks the parts of one kind a value holds, in field order.
//! - `Leaf` says a type holds no part, where each field holds none.
//! - `Numbered` saves, shows and reads an id as its prefix and its number.
//! - `Spelled` saves, shows and reads a struct as its fields' words apart
//!   by a separator.
//! - `Variants` gives an enum its tag, and a projection of each variant
//!   that asks for one.
//! - `Visit` gives an enum of one-payload variants the one dispatch to a
//!   reading of each payload.
//! - `Is` makes each variant of an enum a type of its own, which states the
//!   variant's facts, and with `on` writes the surface of the newtype the
//!   enum is sealed in.
//! - `facts` gives an enum each fact its variants' types or payloads state.
//! - `alike` repeats an item across matching placeholder lists.
//! - `Codes` declares a kind of finding codes, in the crate that states it.
//! - `SavedWord` saves a value as the word its hand-written
//!   `fair_base::Word` gives, and reads it back by its `FromStr`.
//! - `SaidPhrase` sends a value as its phrase, its `Display`, and reads
//!   nothing back.
//! - `TextSchema`, `WordSchema` and `FieldsSchema` give a tool's schema of
//!   a value sent as its text, as one word of a closed set, or by its fields.
//!
//! A value's word is the text it is saved, sent and named by. Its
//! `Display` is the phrase a person reads. A derive that gives a type its
//! word (`Numbered`, `Spelled`, `Variants`' spelling, a trait of facts with a
//! name, `Is` with `forward(Word)`, `SavedWord`) writes its serde form from
//! that word, and its `Display` as the word unless the derive is told
//! `phrased`, the one flag by which a type writes its own phrase. A message
//! sent once to a reader who never sends it back derives `SaidPhrase`. The serde
//! form names `::serde`, so a crate that gives a type its word depends on it.
//!
//! `Parts` and `Leaf` bound each field's type by the trait, as
//! `serde` does, so each field takes part through its own type's impl and a
//! field whose type has none fails to compile. The derives of the language
//! crates' own traits are `fair-lang-derive`'s.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

mod alike;
mod codes;
mod facts;
mod is;
mod numbered;
mod parts;
mod saved;
mod schema;
mod shared;
mod spelled;
mod variants;
mod visit;

use proc_macro::TokenStream;
use syn::{Error, parse_macro_input};

use alike::{Alike, expand_alike};
use codes::expand_codes;
use facts::{expand_facts, facts_of};
use is::expand_is;
use numbered::expand_numbered;
use parts::{expand_leaf, expand_parts};
use saved::{expand_said_phrase, expand_saved_word};
use schema::{expand_fields_schema, expand_text_schema, expand_word_schema};
use shared::run;
use spelled::expand_spelled;
use variants::expand_variants;
use visit::expand_visit;

/// Gives an enum `E` a projection of each variant that asks for one, and
/// where it asks for a tag by `#[variants(tag)]`, `tag = T`, `const_str`,
/// or `spelled(sep = "...")`, a fieldless `Copy` tag `ETag` with one variant
/// for each of its own, and `fn tag(&self) -> ETag`. A tag shows by `Display`
/// as its name,
/// the variant's in snake case unless `#[variants(name = "...")]` gives one,
/// is read back by `FromStr` with `fair_base::Unparsed` as its error, and
/// lists every tag as `strum::VariantArray::VARIANTS`.
///
/// `#[variants(project)]` on a variant gives `as_v(&self)` for a single-field
/// variant, by reference, and `is_v(&self)` for a unit variant.
/// `#[variants(project(copied))]` gives the one field by value, `Copy`.
/// `project(vis = "pub(crate)")`, alone or beside `copied`, gives the one
/// projection a narrower reach. A variant with no such mark has no
/// projection.
///
/// Where `#[is(on = N)]` seals the enum in the newtype `N`, the projections
/// are written on `N`.
///
/// `#[variants(tag = T)]` names the tag `T`, and
/// `#[variants(derive(..))]` adds those derives to it. `#[variants(crate_tag)]`
/// makes the tag and `tag()` the crate's alone, for a public enum whose words
/// only its own `Display` and `FromStr` read. `#[variants(const_str)]` gives
/// the tag strum's `const fn into_str`, so a constant reads its word.
///
/// `#[variants(spelled(sep = "/", what = "..."))]` writes the enum's
/// `fair_base::Word`, `FromStr`, serde form and `Display`, with
/// `fair_base::Unparsed` naming `what`: a variant's word is its tag's word,
/// then the separator and its one payload's word when it holds one, and
/// only that text reads back. No word may hold the separator.
/// `#[variants(spelled(untagged, what = "..."))]` gives a variant its
/// payload's word alone, or its tag's word when it holds none, and reads a
/// text as the first variant, in their order, whose payload reads it. An
/// enum of words alone, `#[variants(spelled(what = "..."))]`, saves, shows
/// and reads each variant as its word. `Display` is the word, unless
/// `phrased` says the type writes its own. A type parameter is bounded by
/// `Word` and `FromStr` in the impl of each.
#[proc_macro_derive(Variants, attributes(variants))]
pub fn variants(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `fair_base::Parts<P>` for every `P` the type of each field
/// gives parts of, through that type's own impl: every field gives its
/// parts in field order. An opt-in `#[parts(version = V)]` on the type
/// names a generic version parameter whose bare fields hold no part. A
/// field marked `#[parts(text)]` gives none, and its type must be
/// `fair_base::Text`.
#[proc_macro_derive(Parts, attributes(parts))]
pub fn parts(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `fair_base::Leaf` and `fair_base::Text` where each field is
/// a `Leaf`, or `Text` where it is marked `#[parts(text)]`, with
/// `fair_base::Parts<P>` for every `P` with no part: the type holds no part of
/// any value that holds it. Every type parameter is bounded as a field's type
/// is; none is a version.
#[proc_macro_derive(Leaf, attributes(parts))]
pub fn leaf(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `fair_base::Numbered`, `fair_base::Word`, `Display`, `FromStr`
/// and its serde form for a struct of one unsigned number, from
/// `#[numbered(prefix = "c", what = "change")]`: its word is the prefix and
/// the number's digits, which it is saved and shown as, and only that text
/// reads back, with `fair_base::Unparsed` naming `what`. The prefix is lower-case
/// letters or none, so an id is one word. The field's type must be
/// `fair_base::IdNumber`, so a signed field fails to compile.
#[proc_macro_derive(Numbered, attributes(numbered))]
pub fn numbered(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `fair_base::Word`, `Display`, `FromStr` and its serde form for
/// a struct of two fields or more, from `#[spelled(sep = "/", what =
/// "stage")]`: its word is each field's word, apart by the separator, which
/// it is saved and shown as, and only that text reads back, each field
/// through its own `FromStr`, with `fair_base::Unparsed` naming `what`. Every field but the last holds no separator in its text, which
/// the last reads whole; with `from_end`, every field but the first, which
/// reads what the others leave.
#[proc_macro_derive(Spelled, attributes(spelled))]
pub fn spelled(input: TokenStream) -> TokenStream {
    todo!()
}

/// Gives an enum whose every variant holds one payload the one dispatch to
/// a reading of each payload's type. Its reading is one of two forms.
///
/// `#[visit(reading = Reading, all = All, each = Each)]` writes
/// the trait `Reading`, which holds the answer `Out` and has
/// `fair_base::__derived::Walk` as a supertrait, the trait
/// `Each<F>: Reading`, whose one method, named as `Each` is in snake case,
/// answers for a payload `F`, the trait `All`, whose supertraits are
/// `Each<P>` for each payload `P`, with an impl for every type that
/// implements them all, and
/// `fn visit<I: All>(&self, with: &mut I) -> I::Out`, which calls
/// `Each::<P>::each(with, payload)`. No two variants hold one
/// payload type, since a walk could not tell them apart: coherence refuses
/// the repeat (E0119) by the type's identity.
///
/// `#[visit(facts = Facts)]` writes a reading that asks one trait of every
/// payload, `read<K: Facts>(self, value: &K)`, which `#[facts(payload_of =
/// E)]` on `Facts` reads through, on the newtype `#[is(on = N)]` names where
/// the enum is sealed. The dispatch is visible to the crate alone.
///
/// Either way, a variant added fails to compile until its payload answers
/// the reading.
///
/// In the first form a unit variant's payload is the type `Is` made for
/// it, so the enum derives `Is` too. Where `#[is(on = N)]` seals the enum
/// in the newtype `N`, `visit` is written on `N`, `pub` unless
/// `#[visit(vis = "pub(crate)")]` gives a narrower reach, which also bounds `All`.
#[proc_macro_derive(Visit, attributes(visit))]
pub fn visit(input: TokenStream) -> TokenStream {
    todo!()
}

/// Makes each variant of an enum `E` a type of its own: a unit struct of
/// the variant's name in a module named for `E` in snake case, or the type
/// `#[is(ty = T)]` on the variant names. It implements `fair_base::Is<E>`
/// for each, `fair_base::IsUnit<E>` for a unit variant's,
/// `fair_base::All` for `E` where every variant is a unit, and with
/// `#[is(facts = Facts)]` the one dispatch from a value to its variant's
/// type, through which `#[facts(of = E)]` on `Facts` asks each fact; the
/// dispatch is visible to the crate alone. `named` beside `facts` also
/// lists every value of an enum of unit variants as `E::EVERY`, at the
/// crate's reach, which a trait of facts with a name reads a name back
/// through. With `has`, `E` also gets
/// `fn facts<T>(&self) -> T`, the `fair_base::Has<T>` of each variant's
/// type, so another crate states facts of `E` as a row type `T`; the module
/// of the variants' types then reaches as far as `E` does, as it does with
/// `markers` alone, for a visitor another crate reads.
///
/// `#[is(on = N)]` writes every item for the newtype `N` in place of the
/// enum, which is `N`'s one field, both at `pub(crate)`, so the crate
/// matches it and no other crate does. `N` takes the enum's parameters in
/// order. The variants' types then reach as far as `pub` with `has`, and
/// the unit variants' with `markers`, for a visitor another crate reads. It
/// also writes `PartialEq` and `Eq` for `N` by hand, over the enum's own, so
/// no constant of `N` is a pattern; `N` derives neither. `#[is(no_eq)]`
/// writes no equality, for an enum that has none.
/// `#[is(vis = "pub(crate)")]` with `has` or `markers` gives the variants'
/// types and `facts<T>` a narrower reach, for rows the enum's own crate
/// alone states; when combined with `#[derive(Variants)]`, it also sets the
/// default reach of `#[variants(project)]` methods unless overridden on the
/// variant.
///
/// With `on`, another crate builds only a variant marked `#[is(built)]`:
/// a unit variant by a constant, its name in shouting snake case, and one
/// with fields by a `const fn` named for it in snake case, taking its
/// fields in order, each with the variant's doc. `#[is(built = "pub(crate)")]`
/// gives a narrower reach, and `#[is(built(from))]` on a variant of one field
/// writes `From` that field in place of the constructor. `IsUnit` is written
/// only for a unit variant built at `N`'s reach, and `fair_base::All`
/// only where every variant is one, so nothing outside the crate builds a
/// variant it does not mark. `#[is(forward(Word, Display, FromStr(err = E),
/// JsonSchema))]` passes each trait through `N` to the enum's own impl; `E`
/// names the read's error, since the enum's would name the private enum.
/// With `Word`, `N` is also saved as that word and shown as it, unless
/// `#[is(phrased)]` says `N` writes its own `Display`.
///
/// A variant added fails to compile until its type states every fact.
#[proc_macro_derive(Is, attributes(is))]
pub fn is(input: TokenStream) -> TokenStream {
    todo!()
}

/// On a trait of facts, gives the enum `E` each fact its variants state,
/// through the dispatch `Is` or `Visit` writes on `E`. Each accessor is
/// written `pub` and so reaches as far as `E` does: the trait's own
/// visibility does not bound it, and a fact no caller reads is dead code.
///
/// `#[facts(of = E)]`, where `E` derives `Is`: `E` gets a method for each
/// item, `fn name(self)` for `const NAME`, and `fn f(self, args)` for
/// `fn f(args)`. An associated type has no method. Where the name is a
/// fact, as `const NAME` or `fn name()`, it is `E`'s `fair_base::Word`,
/// which `E` is saved as and read back from by `FromStr`, with
/// `fair_base::Unparsed` as its error; `E` then derives `Is` with
/// `#[is(named)]`. `E` shows by `Display` as its name, unless
/// `#[facts(of = E, phrased)]` says `E` writes its own.
///
/// `#[facts(payload_of = E)]`, where `E` derives `Visit` with `facts`:
/// the trait's facts, each a fn of `&self`, are facts of a value, and `E`
/// implements the trait by asking each of its payload. A sum of such sums
/// implements it the same way, so a fact is stated once, on the type of
/// the payload that has it. The attribute may be given once for each enum
/// whose payloads state the trait.
#[proc_macro_attribute]
pub fn facts(attr: TokenStream, item: TokenStream) -> TokenStream {
    todo!()
}

/// Writes the item it marks once for each form listed, the name standing
/// in the item replaced by that form: one answer a walk gives several
/// forms, stated once. `#[alike(F in A, B)]` writes it with `A` for `F`, then
/// with `B`. `#[alike((F, W) in (A, "a"), (B, "b"))]` replaces each name by
/// the value at its place in the form's list. A value is a type or an
/// expression.
#[proc_macro_attribute]
pub fn alike(attr: TokenStream, item: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `serde::Serialize`, `serde::Deserialize` and `Display` for a
/// type saved and sent as a `fair_base::Word` written by hand: it is written
/// as its word and read by its `FromStr`, through the one pair of functions
/// in `fair_base::__derived`, and shown as its word. A derive that gives a
/// type its word writes the same impls itself.
#[proc_macro_derive(SavedWord)]
pub fn saved_word(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `serde::Serialize` for a value sent as its phrase, its
/// `Display`, to a reader who never sends it back, such as a message the
/// design tool prints. It writes no `Deserialize`, so a saved record that
/// holds such a value fails to compile.
#[proc_macro_derive(SaidPhrase)]
pub fn said_phrase(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `schemars::JsonSchema` as a string, named for the type, for a
/// value a tool's arguments give as its text (implementing `fair_base::Word`,
/// or converted from a string via `#[serde(from = "String")]`,
/// `#[serde(try_from = "String")]`, or `#[serde(transparent)]` over a string
/// field). Its crate names `schemars`.
#[proc_macro_derive(TextSchema)]
pub fn text_schema(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `schemars::JsonSchema` for a struct or an enum from its shape,
/// docs, and `serde` and `schemars` attributes, keeping the macro switch-off
/// inside the generated code. Its crate names `schemars`.
#[proc_macro_derive(FieldsSchema, attributes(schemars))]
pub fn fields_schema(input: TokenStream) -> TokenStream {
    todo!()
}

/// Implements `schemars::JsonSchema` for a fieldless enum with a
/// `fair_base::Word`: one of each variant's word, with the variant's doc as
/// its description, so the words are spelled once, by the type. Its crate
/// names `schemars`.
#[proc_macro_derive(WordSchema)]
pub fn word_schema(input: TokenStream) -> TokenStream {
    todo!()
}

/// Declares a kind of finding codes: on a fieldless enum,
/// `#[codes(word = "ties")]`, and on each variant `#[codes(code = "gone",
/// severity = Error)]`, or `graded` in place of `severity` for a code whose
/// findings weigh as the grade of the rule they break, with the variant's
/// doc as what a finding of it is. Each variant's `fair_base::DeclaredCode`,
/// spelled `word.code`, is a constant built by `DeclaredCode::new`, so a
/// spelling it refuses fails to compile, and a code two variants spell is
/// refused. The enum gets `const fn declared(self)`, the
/// variant's declaration, and `E::DECLARED`, every code of the kind in
/// order, which the language reads an `accept` against, and implements
/// `fair_base::KindCode`.
#[proc_macro_derive(Codes, attributes(codes))]
pub fn codes(input: TokenStream) -> TokenStream {
    todo!()
}

#[cfg(test)]
mod tests {
    use quote::quote;
    use syn::{DeriveInput, ItemTrait, parse_quote, parse2};

    use super::*;

    #[test]
    fn parts_walks_last_type_param_by_default_and_skips_only_explicit_version() {
        todo!()
    }

    #[test]
    fn fields_schema_preserves_where_clauses_and_avoids_self_prefix() {
        todo!()
    }

    #[test]
    fn word_schema_rejects_generic_enums() {
        todo!()
    }

    #[test]
    fn text_schema_bounds_word_or_serde_string_wire() {
        todo!()
    }

    #[test]
    fn is_variants_visit_facts_codes_and_alike_reject_invalid_combinations() {
        todo!()
    }

    #[test]
    fn empty_non_unit_variants_const_generics_and_visit_lifetimes_expand_validly() {
        todo!()
    }
}
