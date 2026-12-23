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
        Error::unread(Diags::of(why).into_iter().cloned().collect())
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
        Edit::Add(member.to_owned())
    }

    /// The `pub` mark put, or taken away where `export` is false.
    pub(crate) const fn marked(export: bool) -> Edit {
        if export { Edit::Export } else { Edit::Unexport }
    }

    /// The set of the value written.
    pub(crate) fn set(value: &str) -> Edit {
        Edit::Set(value.to_owned())
    }

    /// The resolve of a hole to the value written.
    pub(crate) fn resolve(value: &str) -> Edit {
        Edit::Resolve(value.to_owned())
    }

    /// The refusal of this edit for the reason `why`.
    pub(crate) const fn refused(self, why: Error) -> EditRefused {
        EditRefused { edit: self, why }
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
        let written = |to: &mut T, text: &str, then: &str| {
            to.text("`")?;
            CitedText::<Cited>::from(text).render(to)?;
            to.text(&format!("` {then} "))?;
            node.render(to)
        };
        let of = |to: &mut T, rest: &str| {
            node.render(to)?;
            to.text(rest)
        };
        match (&self.edit, &self.why.0) {
            (Edit::Add(_), Refusal::Form) => of(to, " is no record or enum, so it takes no member"),
            (Edit::Add(_), Refusal::HeadUnread) => {
                of(to, " takes no member while its head does not read")
            }
            (
                Edit::Add(member),
                Refusal::Unread(_)
                | Refusal::NotOne
                | Refusal::Missing
                | Refusal::Unchanged
                | Refusal::NoHole
                | Refusal::Hole,
            ) => {
                written(to, member, "is no member")?;
                to.text(" takes: ")?;
                self.why.render_into::<Cited, _>(to)
            }
            (Edit::Export, Refusal::Unchanged) => of(to, " is exported already"),
            (Edit::Unexport, Refusal::Unchanged) => of(to, " is not exported"),
            (
                Edit::Export | Edit::Unexport,
                Refusal::Unread(_)
                | Refusal::NotOne
                | Refusal::Missing
                | Refusal::Form
                | Refusal::HeadUnread
                | Refusal::NoHole
                | Refusal::Hole,
            ) => of(to, " stands where no `pub` marks a node"),
            (Edit::Set(_), Refusal::Hole) => of(to, " holds a hole; resolve it with `resolve`"),
            (Edit::Set(_), Refusal::Form) => of(to, " is no const that binds a value with `=`"),
            (Edit::Set(_), Refusal::HeadUnread) => {
                of(to, " takes no value while its head does not read")
            }
            (Edit::Resolve(_), Refusal::NoHole) => of(
                to,
                " holds no hole as a const's value, a function's body or a field's default",
            ),
            (Edit::Resolve(_), Refusal::Missing | Refusal::Form) => {
                of(to, " is named where no value can stand in its place")
            }
            (
                Edit::Set(value),
                Refusal::Unread(_)
                | Refusal::NotOne
                | Refusal::Missing
                | Refusal::Unchanged
                | Refusal::NoHole,
            )
            | (
                Edit::Resolve(value),
                Refusal::Unread(_)
                | Refusal::NotOne
                | Refusal::HeadUnread
                | Refusal::Unchanged
                | Refusal::Hole,
            ) => {
                written(to, value, "is no value of")?;
                to.text(": ")?;
                self.why.render_into::<Cited, _>(to)
            }
        }
    }
}
