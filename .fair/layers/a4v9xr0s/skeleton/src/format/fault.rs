//! Why an input does not read as a form of this crate, sealed with its
//! facts.

use std::fmt;
use std::io::ErrorKind;
use std::ops::Range;

#[derive(Debug)]
enum Why {
    /// The input is not UTF-8.
    NotText(std::str::Utf8Error),
    /// The text is no such JSON record, as serde says.
    Json(serde_json::Error),
    /// The text is no such TOML table, as serde says.
    Toml(Box<toml::de::Error>),
    /// The text spells no value of the type, in the type's own words.
    Misspelled(Box<dyn std::error::Error + Send + Sync>),
}

/// Why an input does not read as a form of this crate: the input's own fault.
#[derive(Debug)]
pub struct Fault(Why);

impl Fault {
    /// The input is not UTF-8.
    pub(crate) fn not_text(why: std::str::Utf8Error) -> Fault {
        todo!()
    }

    /// The text is no such JSON record, as serde says.
    pub(crate) fn json(why: serde_json::Error) -> Fault {
        todo!()
    }

    /// The text is no such TOML table, as serde says.
    pub(crate) fn toml(why: toml::de::Error) -> Fault {
        todo!()
    }

    /// The text spells no value of the type, in the type's own words: what a
    /// form's owner says when its own read of the text refuses it.
    #[must_use]
    pub fn misspelled(why: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Fault {
        todo!()
    }

    /// Whether the input ended mid-value, as a torn line of a log does.
    #[must_use]
    pub fn torn(&self) -> bool {
        todo!()
    }

    /// The system's kind of error for it: `UnexpectedEof` for an input that
    /// ended mid-value, else `InvalidData`.
    #[must_use]
    pub fn io_kind(&self) -> ErrorKind {
        todo!()
    }

    /// Whether reading the input failed on an I/O error rather than bad syntax or data.
    #[must_use]
    pub fn is_io(&self) -> bool {
        todo!()
    }

    /// The byte range in the input where the fault occurred, when the decoder names one.
    #[must_use]
    pub fn span(&self) -> Option<Range<usize>> {
        todo!()
    }

    /// A short, single-line description of the fault without surrounding source snippets.
    #[must_use]
    pub fn summary(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl std::error::Error for Fault {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        todo!()
    }
}
