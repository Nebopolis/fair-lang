//! Why a draft refuses an edit or does not write, sealed: the draft words
//! each refusal itself.

use std::fmt;

use fair_base::{Cited, CitedText, Is, Render, TypedText};
use fair_lang_base::{Diag, Diags, Reported};

#[derive(Clone, PartialEq, Eq, Debug, Is)]
#[is(on = Error)]
pub(crate) enum Refusal {
    /// A line of the file, or of a text the edit reads, does not read.
    /// These are its errors.
    #[is(built = "pub(crate)")]
    Unread(Vec<Diag>),
    /// The text the edit reads is not one line.
    #[is(built = "pub(crate)")]
    NotOne,
    /// The file holds no node or line the edit names.
    #[is(built = "pub(crate)")]
    Missing,
    /// The node is of a form the edit does not change.
    #[is(built = "pub(crate)")]
    Form,
    /// The node's head did not read, so the edit cannot change it.
    #[is(built = "pub(crate)")]
    HeadUnread,
    /// The node is as the edit would leave it already.
    #[is(built = "pub(crate)")]
    Unchanged,
    /// The node binds no hole.
    #[is(built = "pub(crate)")]
    NoHole,
    /// The node binds a hole where the edit changes a value.
    #[is(built = "pub(crate)")]
    Hole,
}

/// Why a [`Draft`](crate::Draft) refuses an edit or does not write, shown
/// as the draft's own words.
#[derive(Clone, Debug)]
pub struct Error(pub(crate) Refusal);

// Why a draft refuses, each fault of a text that does not read in its own words.
fair_base::error!(Error(Refusal): fair_base::Cited {
    Refusal::Unread(faults) => [
        "it does not read", each(faults, "", |fault| [": ", then(fault.what())]),
    ],
    Refusal::NotOne => ["it is not one line"],
    Refusal::Missing => ["the file holds no such node"],
    Refusal::Form => ["the node takes no such edit"],
    Refusal::HeadUnread => ["the node's head does not read"],
    Refusal::Unchanged => ["the node is so already"],
    Refusal::NoHole => ["the node binds no hole"],
    Refusal::Hole => ["the node binds a hole"],
});

impl Error {
    /// The text did not read, for the reason `why` holds.
    pub(crate) fn reported(why: &Reported) -> Error {
        todo!()
    }
}

/// An edit of one node a [`Draft`](crate::Draft) refused, and why. The
/// draft words the refusal itself, about the node as its caller names it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EditRefused {
    pub(crate) edit: Edit,
    pub(crate) why: Error,
}

/// The edit of a node a draft may refuse, with the text it writes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Edit {
    /// Adds the member written.
    Add(String),
    /// Marks the node `pub`.
    Export,
    /// Takes the node's `pub` mark away.
    Unexport,
    /// Writes the value for a const.
    Set(String),
    /// Puts the value into a hole.
    Resolve(String),
}

impl Edit {
    /// The add of the member written.
    pub(crate) fn add(member: &str) -> Edit {
        todo!()
    }

    /// The `pub` mark put, or taken away where `export` is false.
    pub(crate) const fn marked(export: bool) -> Edit {
        todo!()
    }

    /// The set of the value written.
    pub(crate) fn set(value: &str) -> Edit {
        todo!()
    }

    /// The resolve of a hole to the value written.
    pub(crate) fn resolve(value: &str) -> Edit {
        todo!()
    }

    /// The refusal of this edit for the reason `why`.
    pub(crate) const fn refused(self, why: Error) -> EditRefused {
        todo!()
    }
}

impl EditRefused {
    /// Hands the refusal's words to `to`, naming the node refused `node`,
    /// which cites itself where it can.
    ///
    /// # Errors
    /// `to` fails.
    pub fn render<N: TypedText<Ref = Cited> + ?Sized, T: Render<Cited> + ?Sized>(
        &self,
        node: &N,
        to: &mut T,
    ) -> fmt::Result {
        todo!()
    }
}
