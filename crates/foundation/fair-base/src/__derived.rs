//! What only the derives, the tables of [`words!`](crate::words) and [`error!`](crate::error) and the hand-written walks name: the seals a trait takes, the marker of a walk, the one pair of functions a word's saved form is written and read through, and the kinds a table's parts refuse.

use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;
use std::str::FromStr;

use serde::de::{Deserializer, Error, Visitor};
use serde::ser::Serializer;

use crate::{Citation, TypedText, Word};

/// `strum` for `#[derive(Variants)]` tag enums, hidden from `fair-base`'s public surface.
pub use strum;

/// A value's kinds, as a table's `text(x)` part reads them: every value is [`AnyValue`], and a citation, typed words, an error or a design [`Name`], as it is or through up to three `Deref`s (a reference, a `Box`, an `Rc` or an `Arc`), has a second kind. Two kinds leave `K` ambiguous, so [`text_part`] fails to compile on such a value, which goes in a `cite`, `then`, `source` or `foreign` part; a design name goes in the `cite` of its path.
pub trait TextPart<K> {}

/// A value's kinds, as a table's `then(x)` part reads them: every value is [`AnyValue`], and an error, as it is or through up to three `Deref`s, is also [`AnError`], so [`then_part`] fails to compile on an error, which goes in a `source` part.
pub trait ThenPart<K> {}

/// A value's kinds, as a table's `foreign(x)` part reads them: every value is [`AnyValue`], and typed words, as an error of this repository has, as they are or through up to three `Deref`s, are also [`TypedWords`], so [`foreign_part`] fails to compile on such an error, which goes in a `source` part.
pub trait ForeignPart<K> {}

/// Any value.
pub enum AnyValue {}

/// A citation through `DEREFS` derefs.
pub enum ACitation<const DEREFS: u8> {}

/// Typed words through `DEREFS` derefs.
pub enum TypedWords<const DEREFS: u8> {}

/// An error through `DEREFS` derefs.
pub enum AnError<const DEREFS: u8> {}

/// A design name through `DEREFS` derefs.
pub enum AName<const DEREFS: u8> {}

/// A design name, the one value `AName` is the kind of.
pub trait IsName {}

impl IsName for crate::Name {}

/// The source of words that pass on no error, so a `source` or `foreign` part among them fails to compile: its source is no `Option<PassesOnNoError>`.
pub enum PassesOnNoError {}

impl<T: ?Sized> TextPart<AnyValue> for T {}
impl<T: ?Sized> ThenPart<AnyValue> for T {}
impl<T: ?Sized> ForeignPart<AnyValue> for T {}

/// The kind `$kind` of `$part` for each value that meets `$bound` as it is or through one, two or three derefs.
macro_rules! seen_through {
    ($part:ident, $kind:ident, $bound:path) => {
        impl<T: $bound + ?Sized> $part<$kind<0>> for T {}
        impl<T: Deref + ?Sized> $part<$kind<1>> for T where T::Target: $bound {}
        impl<T: Deref + ?Sized> $part<$kind<2>> for T
        where
            T::Target: Deref,
            <T::Target as Deref>::Target: $bound,
        {
        }
        impl<T: Deref + ?Sized> $part<$kind<3>> for T
        where
            T::Target: Deref,
            <T::Target as Deref>::Target: Deref,
            <<T::Target as Deref>::Target as Deref>::Target: $bound,
        {
        }
    };
}

seen_through!(TextPart, ACitation, Citation);
seen_through!(TextPart, TypedWords, TypedText);
seen_through!(TextPart, AnError, std::error::Error);
seen_through!(TextPart, AName, IsName);
seen_through!(ThenPart, AnError, std::error::Error);
seen_through!(ForeignPart, TypedWords, TypedText);

/// `it`, which compiles only for a value of one kind, [`AnyValue`]: the check of a table's `text(x)` part.
#[must_use]
pub fn text_part<K, T: TextPart<K> + ?Sized>(it: &T) -> &T {
    it
}

/// `it`, which compiles only for a value that is no error: the check of a table's `then(x)` part.
#[must_use]
pub fn then_part<K, T: ThenPart<K> + ?Sized>(it: &T) -> &T {
    it
}

/// `it`, which compiles only for a value that has no typed words, as no error of this repository is: the check of a table's `foreign(x)` part.
#[must_use]
pub fn foreign_part<K, T: ForeignPart<K> + ?Sized>(it: &T) -> &T {
    it
}

/// Implemented by `#[derive(Numbered)]` alone.
pub trait NumberedSeal {}

/// Implemented by `#[derive(Is)]` alone, for each type that stands for a variant of `E`.
pub trait Sealed<E> {}

/// A supertrait of every trait a derive writes for a walk, and
/// of the hand-written walks, so static audits can count walk trait impls
/// in the crate that defines each trait.
/// Every type has it, so it asks nothing of an implementer.
pub trait Walk {}

impl<T: ?Sized> Walk for T {}

/// Writes `value` as its word: the one `Serialize` every word's derive calls.
///
/// # Errors
/// When `into` refuses the text.
pub fn write_word<S: Serializer>(value: &impl Word, into: S) -> Result<S::Ok, S::Error> {
    into.serialize_str(&value.word().to_string())
}

/// Writes `value` as its phrase (`Display`): the one `Serialize` `SaidPhrase` calls.
///
/// # Errors
/// When `into` refuses the text.
pub fn write_phrase<S: Serializer>(value: &impl fmt::Display, into: S) -> Result<S::Ok, S::Error> {
    into.serialize_str(&value.to_string())
}

/// The value a saved word spells, read by `T`'s `FromStr`: the one
/// `Deserialize` every word's derive calls. The JSON and TOML forms give a
/// saved value as text.
///
/// # Errors
/// The saved value is no text, or its text spells no `T`.
pub fn read_word<'de, T, D>(from: D) -> Result<T, D::Error>
where
    T: FromStr<Err: fmt::Display>,
    D: Deserializer<'de>,
{
    from.deserialize_str(SavedWordOf(PhantomData))
}

/// The visitor of [`read_word`].
struct SavedWordOf<T>(PhantomData<T>);

impl<T: FromStr<Err: fmt::Display>> Visitor<'_> for SavedWordOf<T> {
    type Value = T;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a string")
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<T, E> {
        text.parse().map_err(E::custom)
    }
}
