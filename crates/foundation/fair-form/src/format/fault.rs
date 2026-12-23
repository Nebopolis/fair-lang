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
        Fault(Why::NotText(why))
    }

    /// The text is no such JSON record, as serde says.
    pub(crate) fn json(why: serde_json::Error) -> Fault {
        Fault(Why::Json(why))
    }

    /// The text is no such TOML table, as serde says.
    pub(crate) fn toml(why: toml::de::Error) -> Fault {
        Fault(Why::Toml(Box::new(why)))
    }

    /// The text spells no value of the type, in the type's own words: what a
    /// form's owner says when its own read of the text refuses it.
    #[must_use]
    pub fn misspelled(why: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Fault {
        Fault(Why::Misspelled(why.into()))
    }

    /// Whether the input ended mid-value, as a torn line of a log does.
    #[must_use]
    pub fn torn(&self) -> bool {
        match &self.0 {
            Why::Json(why) => why.is_eof(),
            Why::NotText(_) | Why::Toml(_) | Why::Misspelled(_) => false,
        }
    }

    /// The system's kind of error for it: `UnexpectedEof` for an input that
    /// ended mid-value, else `InvalidData`.
    #[must_use]
    pub fn io_kind(&self) -> ErrorKind {
        if self.torn() {
            ErrorKind::UnexpectedEof
        } else {
            ErrorKind::InvalidData
        }
    }

    /// Whether reading the input failed on an I/O error rather than bad syntax or data.
    #[must_use]
    pub fn is_io(&self) -> bool {
        match &self.0 {
            Why::Json(why) => why.is_io(),
            Why::NotText(_) | Why::Toml(_) | Why::Misspelled(_) => false,
        }
    }

    /// The byte range in the input where the fault occurred, when the decoder names one.
    #[must_use]
    pub fn span(&self) -> Option<Range<usize>> {
        match &self.0 {
            Why::Toml(why) => why.span(),
            Why::NotText(_) | Why::Json(_) | Why::Misspelled(_) => None,
        }
    }

    /// A short, single-line description of the fault without surrounding source snippets.
    #[must_use]
    pub fn summary(&self) -> impl fmt::Display + '_ {
        fmt::from_fn(move |f| match &self.0 {
            Why::NotText(why) => fmt::Display::fmt(why, f),
            Why::Json(why) => {
                let how = match why.classify() {
                    serde_json::error::Category::Io => "the stream failed",
                    serde_json::error::Category::Syntax => "it is no JSON",
                    serde_json::error::Category::Data => {
                        "its JSON holds no value of the form asked"
                    }
                    serde_json::error::Category::Eof => "it ends early",
                };
                write!(f, "{how}, at line {} column {}", why.line(), why.column())
            }
            Why::Toml(why) => f.write_str(why.message()),
            Why::Misspelled(why) => fmt::Display::fmt(why, f),
        })
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Why::NotText(why) => why.fmt(f),
            Why::Json(why) => why.fmt(f),
            Why::Toml(why) => why.fmt(f),
            Why::Misspelled(why) => why.fmt(f),
        }
    }
}

impl std::error::Error for Fault {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.0 {
            Why::NotText(why) => Some(why),
            Why::Json(why) => Some(why),
            Why::Toml(why) => Some(why),
            Why::Misspelled(why) => Some(why.as_ref()),
        }
    }
}
