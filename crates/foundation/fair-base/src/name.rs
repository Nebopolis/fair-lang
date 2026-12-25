//! Names, which are any word.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use fair_derive::{Leaf, SavedWord};

use crate::Unparsed;

/// Whether `text` is a name: a letter, then letters, digits and `_`. This
/// is the one rule of a name, and a constant can ask it.
pub(crate) const fn is_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    let mut at = 1;
    while at < bytes.len() {
        if !(bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
            return false;
        }
        at += 1;
    }
    true
}

/// An identifier: a letter, then letters, digits and `_`. It may be a
/// word the language reserves; how a design file spells such a name is the
/// grammar's.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord)]
pub struct Name(#[parts(text)] Cow<'static, str>);

impl Name {
    /// A name the program writes as a literal, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(text: &'static str) -> Name {
        assert!(
            is_word(text),
            "a fixed name is a letter, then letters, digits and `_`"
        );
        Name(Cow::Borrowed(text))
    }

    /// The letters, digits and `_` that `text` starts with. A name is such
    /// a run that starts with a letter.
    #[must_use]
    pub fn run(text: &str) -> &str {
        text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .next()
            .unwrap_or_default()
    }

    /// This name with a number after it.
    #[must_use]
    pub fn numbered(&self, number: usize) -> Name {
        Name(Cow::Owned(format!("{}{number}", self.0)))
    }

    /// The word.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The name that is the word `text`: the word itself, and not a design
/// file's spelling of it.
impl FromStr for Name {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<Name, Unparsed> {
        if is_word(text) {
            Ok(Name(Cow::Owned(text.to_owned())))
        } else {
            Err(Unparsed::new("name", text))
        }
    }
}

/// The word itself. A design file's spelling of it is the grammar's.
impl crate::Word for Name {
    fn word(&self) -> impl fmt::Display + '_ {
        &*self.0
    }
}
