use std::fmt;

/// An input that does not read as its form, in its reader's words. It has no [`crate::OwnWords`]: fair-form cannot name this crate, so the crate whose read failed authors them, by [`crate::said!`].
impl crate::TypedText for fair_form::Fault {
    type Ref = crate::Uncited;

    fn render<T: crate::Render<crate::Uncited> + ?Sized>(&self, to: &mut T) -> fmt::Result {
        todo!()
    }
}

/// Words a worker or a person sent: a summary, a row's text, a reason, a note, or an answer written in a commit's trailer. Only deserialization of what was sent (or its empty default) constructs one. It reaches a reader only as words whose author is a sender, through `From<SentWords>` for [`crate::WordsOf`].
#[derive(
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    crate::TextSchema,
)]
#[serde(transparent)]
pub struct SentWords(String);

impl SentWords {
    /// The words, for [`crate::WordsOf`]'s conversion alone.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        todo!()
    }

    /// Whether it says nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// Whether it holds only whitespace.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        todo!()
    }

    /// Words a test constructs as though a worker or person sent them.
    #[cfg(feature = "fixtures")]
    #[must_use]
    pub fn for_test(words: impl Into<String>) -> SentWords {
        todo!()
    }
}

impl fmt::Display for SentWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
