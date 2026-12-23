//! The names output targets give their kinds of deliverable and their
//! layers: each a plain lowercase word, a lowercase letter, then lowercase
//! letters, digits and `_`.

use std::fmt;

use fair_base::Name;

/// Whether `text` is a plain lowercase word, which a constant can ask.
const fn plain_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_lowercase() {
        return false;
    }
    let mut at = 1;
    while at < bytes.len() {
        let byte = bytes[at];
        if !(byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_') {
            return false;
        }
        at += 1;
    }
    true
}

/// The name `text` spells when it is a plain lowercase word.
fn plain(text: &str) -> Option<Name> {
    plain_word(text).then(|| text.parse::<Name>().ok())?
}

macro_rules! plain_names {
    ($( $(#[doc = $doc:literal])* $name_vis:vis $name:ident, $what:literal; )*) => {$(
        $(#[doc = $doc])*
        /// Saved and sent as its text.
        #[derive(
            Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, fair_base::Leaf,
            fair_base::SavedWord, fair_base::TextSchema,
        )]
        pub struct $name(Name);

        /// The name `text` spells, refused when it is no plain lowercase word.
        impl std::str::FromStr for $name {
            type Err = fair_base::Unparsed;

            fn from_str(text: &str) -> Result<$name, fair_base::Unparsed> {
                plain(text)
                    .map($name)
                    .ok_or_else(|| fair_base::Unparsed::new(concat!($what, "'s name"), text))
            }
        }

        impl $name {
            /// The name `text` spells, built at compile time through [`fair_base::fixed!`].
            #[doc(hidden)]
            #[must_use]
            pub const fn __fixed(text: &'static str) -> $name {
                assert!(plain_word(text), "a fixed name is a plain lowercase word");
                $name(Name::__fixed(text))
            }

            /// The name as the language reads it.
            #[must_use]
            $name_vis const fn name(&self) -> &Name {
                &self.0
            }
        }

        impl fair_base::Word for $name {
            fn word(&self) -> impl fmt::Display + '_ {
                self.0.as_str()
            }
        }
    )*};
}

plain_names! {
    /// A layer's name: a stage of a kind of deliverable, unique among the
    /// targets in use.
    pub LayerName, "layer";
    /// A kind of deliverable's name, as `deliver.code` writes it, unique
    /// among the targets in use.
    pub(crate) KindName, "kind";
}

/// A layer a text names, or one whose words they are; it opens nothing.
impl fair_base::Citation for LayerName {
    fn kind(&self) -> fair_base::CiteKind {
        LAYER
    }

    fn link(&self) -> Option<fair_base::Cited> {
        None
    }
}

/// The kind of a layer a text names.
const LAYER: fair_base::CiteKind = fair_base::fixed!(fair_base::CiteKind, "layer");

/// Whether `text` is a valid file extension: non-empty ASCII letters, digits, `-`, or `_`.
const fn plain_extension(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if !(byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-') {
            return false;
        }
        at += 1;
    }
    true
}

/// A file extension a [`crate::HeadedFile`] accepts, built at compile time through [`fair_base::fixed!`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Extension(pub(crate) &'static str);

impl Extension {
    /// The extension `text` spells, built at compile time through [`fair_base::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(text: &'static str) -> Extension {
        assert!(
            plain_extension(text),
            "a fixed extension is non-empty ASCII"
        );
        Extension(text)
    }
}

impl fmt::Display for Extension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A mark `⟦layer code⟧` reads back as the layer's name.
impl fair_base::CitationMark for LayerName {
    fn unmark(kind: &str, word: &str) -> Result<LayerName, fair_base::Unparsed> {
        if LAYER.to_string() == kind {
            word.parse()
        } else {
            Err(fair_base::Unparsed::new("layer's mark", kind))
        }
    }
}
