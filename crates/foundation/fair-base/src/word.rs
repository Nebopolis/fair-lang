//! A value's word: the text it is saved, sent and named by, stated apart
//! from the phrase a person reads, which is its `Display`; and the one
//! writer of text a program saves outside serde.

use std::fmt::{self, Write as _};

/// A value saved, sent or named as one text, its word, which its `FromStr`
/// reads back where it is read at all. Its serde form is its word: the
/// derive that gives it its word (`Numbered`, `Spelled`, `Variants`'
/// spelling, a trait of facts with a name, `Is` with `forward(Word)`)
/// writes it, and a type whose word is written by hand derives
/// [`SavedWord`](crate::SavedWord). Its `Display` is the phrase a person
/// reads, the word itself unless the derive is told `phrased`, so a phrase
/// changes with no saved text changing.
///
/// `#[derive(TextSchema)]` requires `Word` (or a string-converting `serde`
/// representation), so an arbitrary struct fails to compile:
///
/// ```compile_fail
/// use fair_base::TextSchema;
///
/// #[derive(TextSchema)]
/// struct NotText {
///     a: u32,
///     b: u32,
/// }
/// ```
///
/// `#[derive(WordSchema)]` rejects generic enums:
///
/// ```compile_fail
/// use fair_base::WordSchema;
///
/// #[derive(WordSchema)]
/// enum GenericWord<T> {
///     One,
/// }
/// ```
pub trait Word {
    /// Its word.
    fn word(&self) -> impl fmt::Display + '_;
}

/// Text a program saves and reads back outside serde, such as a commit's
/// trailers, a key, or the input a digest is taken of. It is made only of
/// words and of text fixed in the program, so no phrase and no text read at
/// run time enters it. Its text goes out as its word, or as the digest
/// [`Digest::of_saved`](crate::Digest::of_saved) takes of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedText(String);

impl SavedText {
    /// Empty text.
    #[must_use]
    pub fn new() -> SavedText {
        SavedText(String::new())
    }

    /// `value`'s word.
    #[must_use]
    pub fn of(value: &impl Word) -> SavedText {
        let mut text = SavedText::new();
        text.add(value);
        text
    }

    /// It with `value`'s word after.
    pub fn add(&mut self, value: &impl Word) -> &mut SavedText {
        // A `String` takes every write.
        let _ = write!(self.0, "{}", value.word());
        self
    }

    /// It with `text`, fixed in the program, after: a separator, a key or a line break.
    pub fn fixed(&mut self, text: &'static str) -> &mut SavedText {
        self.0.push_str(text);
        self
    }

    /// Its text, for the digest that takes it whole.
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

/// Its text, which is made of words alone, so it goes into other saved text whole.
impl Word for SavedText {
    fn word(&self) -> impl fmt::Display + '_ {
        self.text()
    }
}
