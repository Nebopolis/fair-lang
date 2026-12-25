//! The names output targets give their kinds of deliverable and their
//! layers: each a plain lowercase word, a lowercase letter, then lowercase
//! letters, digits and `_`.

use std::fmt;

use fair_base::Name;

/// Whether `text` is a plain lowercase word, which a constant can ask.
const fn plain_word(text: &str) -> bool {
    todo!()
}

/// The name `text` spells when it is a plain lowercase word.
fn plain(text: &str) -> Option<Name> {
    todo!()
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
        todo!()
    }

    fn link(&self) -> Option<fair_base::Cited> {
        todo!()
    }
}

/// The kind of a layer a text names.
const LAYER: fair_base::CiteKind = fair_base::fixed!(fair_base::CiteKind, "layer");

/// Whether `text` is a valid file extension: non-empty ASCII letters, digits, `-`, or `_`.
const fn plain_extension(text: &str) -> bool {
    todo!()
}

/// A file extension a [`crate::HeadedFile`] accepts, built at compile time through [`fair_base::fixed!`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Extension(pub(crate) &'static str);

impl Extension {
    /// The extension `text` spells, built at compile time through [`fair_base::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(text: &'static str) -> Extension {
        todo!()
    }
}

impl fmt::Display for Extension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A mark `⟦layer code⟧` reads back as the layer's name.
impl fair_base::CitationMark for LayerName {
    fn unmark(kind: &str, word: &str) -> Result<LayerName, fair_base::Unparsed> {
        todo!()
    }
}
