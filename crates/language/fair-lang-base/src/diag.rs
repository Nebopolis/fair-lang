//! Diagnostics: an error that is its own diagnostic, and the fold that reads
//! every diagnostic a value holds.

use std::collections::{BTreeSet, btree_set};
use std::fmt;

use fair_base::{Cited, CitedText, DeclaredCode, KindCode, Plainly, Render, Severity, TypedText};

use crate::error_code::ErrorCode;
use crate::span::Span;
use fair_lang_derive::{Diagnosed, Leaf};

/// What a diagnostic says. It is shown, and nothing decides on it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
pub struct Message(#[parts(text)] CitedText<Cited>);

impl TypedText for Message {
    type Ref = Cited;

    fn render<T: Render<Cited> + ?Sized>(&self, out: &mut T) -> fmt::Result {
        self.0.render(out)
    }
}

/// The message, with each citation shown plainly.
impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Plainly(self).fmt(f)
    }
}

impl<T> From<T> for Message
where
    CitedText<Cited>: From<T>,
{
    fn from(text: T) -> Message {
        Message(CitedText::from(text))
    }
}

/// One diagnostic. Two that say the same of the same place are one
/// diagnostic, and the order is the order of the source.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
pub struct Diag {
    at: Span,
    /// What `code`'s declaration weighs it, kept beside it for the order.
    severity: Severity,
    code: &'static DeclaredCode,
    what: Message,
}

impl Diag {
    /// The diagnostic of `code` at `at`, which weighs what the code's
    /// declaration says where no rule grades it. The value that holds it
    /// shows it.
    #[must_use]
    pub fn new(code: impl KindCode, at: Span, what: Message) -> Diag {
        let code = code.declared();
        Diag {
            at,
            severity: code.weigh(None),
            code,
            what,
        }
    }

    /// How much it matters.
    #[must_use]
    pub const fn severity(&self) -> Severity {
        self.severity
    }

    /// What it is.
    #[must_use]
    pub const fn code(&self) -> &'static DeclaredCode {
        self.code
    }

    /// The source it is about.
    #[must_use]
    pub const fn at(&self) -> Span {
        self.at
    }

    /// What it says.
    #[must_use]
    pub const fn what(&self) -> &Message {
        &self.what
    }
}

/// An error, which is its own diagnostic. A node that could not be read or
/// typed holds one, so the error is shown exactly when the node is kept:
/// there is no list beside the tree for the two to fall out of step with.
/// A copy shows the same diagnostic, once. Two are equal when their
/// diagnostics are.
#[must_use = "an error that is dropped is shown to no one"]
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct Reported(Box<Diag>);

impl Reported {
    /// The error `what` of `code` at `at`, which is an error because its
    /// code is declared one.
    pub fn new(code: ErrorCode, at: Span, what: Message) -> Reported {
        Reported(Box::new(Diag::new(code.code(), at, what)))
    }
}

/// A value that may hold diagnostics. A type of a tree implements it with
/// `#[derive(Diagnosed)]`, which passes `into` to every field, so a part
/// added later is read. A type that holds none has an impl that gives none.
pub trait Diagnosed {
    /// Gives every diagnostic the value holds to `into`.
    fn diags<'a>(&'a self, into: &mut Diags<'a>);
}

/// Every diagnostic one value holds, each once, in the order of the source.
/// It is read from the value and from nothing else.
#[derive(Debug)]
pub struct Diags<'a> {
    set: BTreeSet<&'a Diag>,
}

impl<'a> Diags<'a> {
    /// The diagnostics `held` holds.
    #[must_use]
    pub fn of(held: &'a (impl Diagnosed + ?Sized)) -> Diags<'a> {
        let mut all = Diags {
            set: BTreeSet::new(),
        };
        held.diags(&mut all);
        all
    }

    /// Whether no error is among them.
    #[must_use]
    pub fn clean(&self) -> bool {
        self.set.iter().all(|d| !d.severity.is_error())
    }
}

impl<'a> IntoIterator for Diags<'a> {
    type Item = &'a Diag;
    type IntoIter = btree_set::IntoIter<&'a Diag>;

    fn into_iter(self) -> Self::IntoIter {
        self.set.into_iter()
    }
}

/// A diagnostic gives itself; the walk of every container and leaf is
/// `walk`'s.
impl Diagnosed for Diag {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        into.set.insert(self);
    }
}
