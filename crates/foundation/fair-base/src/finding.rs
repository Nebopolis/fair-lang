//! A finding's kind: what sort of finding a row is, which the layers, the
//! targets, the protocol and the project all name, and the part of it a
//! worker may report.

use std::fmt;
use std::str::FromStr;

use fair_derive::{Is, Leaf, facts};

use crate::{SavedWord, Unparsed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Is, Leaf, crate::WordSchema)]
#[is(on = ReportKind, facts = ReportKindFacts, named, forward(JsonSchema))]
pub(crate) enum Report {
    /// The code and the design disagree.
    #[is(built)]
    Disagreement,
    /// A disagreement that contradicts a `must` rule, removes a node with no replacement, or changes a public interface, which a person sees.
    #[is(built)]
    Major,
    /// An edit that cannot be met.
    #[is(built)]
    Unsatisfiable,
    /// A statement that stays though it disagrees.
    KeptStatement,
    /// A concrete layer needs an edit.
    #[is(built)]
    ConcreteEditNeeded,
    /// The code already carries a changed node as it stands, which only a person agrees.
    #[is(built)]
    Unchanged,
}

/// Its word, which the tool's schema lists.
impl crate::Word for Report {
    fn word(&self) -> impl fmt::Display + '_ {
        ReportKind(*self).name()
    }
}

/// The sorts of finding a worker may report, named by its word: every
/// [`FindingKind`] but the one the engine states.
#[derive(Clone, Copy, Debug, PartialOrd, Ord, Hash, Leaf, SavedWord)]
pub struct ReportKind(pub(crate) Report);

impl ReportKind {
    /// The word it is named by.
    pub(crate) const fn name(self) -> &'static str {
        match self.0 {
            Report::Disagreement => "disagreement",
            Report::Major => "major",
            Report::Unsatisfiable => "unsatisfiable",
            Report::KeptStatement => "kept statement",
            Report::ConcreteEditNeeded => "concrete edit needed",
            Report::Unchanged => "unchanged",
        }
    }
}

/// Its word.
impl crate::Word for ReportKind {
    fn word(&self) -> impl fmt::Display + '_ {
        self.name()
    }
}

/// The sort of finding its word names.
impl FromStr for ReportKind {
    type Err = Unparsed;

    fn from_str(word: &str) -> Result<ReportKind, Unparsed> {
        ReportKind::EVERY
            .iter()
            .copied()
            .find(|kind| kind.name() == word)
            .ok_or_else(|| Unparsed::new("report kind", word))
    }
}

/// What each sort of finding a worker reports states.
#[facts(of = ReportKind)]
pub(crate) trait ReportKindFacts: crate::Is<ReportKind> {
    /// Whether a person sees it as major.
    const MAJOR: bool;
    /// Whether it is an edit that cannot be met.
    const UNSATISFIABLE: bool;
    /// Whether a concrete layer needs an edit.
    const CONCRETE_EDIT: bool;
    /// Whether it says the code and the design disagree. Only a major one holds a tip unsettled while it stands on a node the job changed.
    const DISAGREES: bool;
    /// Whether it says the code carries a changed node as it stands, which a person agrees to.
    const UNCHANGED: bool;
}

/// One row per sort of finding: whether it is major, unsatisfiable, a concrete edit, a disagreement or an unchanged answer.
macro_rules! report_kinds {
    ($($kind:ident: $major:literal, $unsatisfiable:literal, $concrete:literal, $disagrees:literal, $unchanged:literal;)*) => {$(
        impl ReportKindFacts for report_kind::$kind {
            const MAJOR: bool = $major;
            const UNSATISFIABLE: bool = $unsatisfiable;
            const CONCRETE_EDIT: bool = $concrete;
            const DISAGREES: bool = $disagrees;
            const UNCHANGED: bool = $unchanged;
        }
    )*};
}

report_kinds! {
    Disagreement: false, false, false, true, false;
    Major: true, false, false, true, false;
    Unsatisfiable: false, true, false, false, false;
    KeptStatement: false, false, false, false, false;
    ConcreteEditNeeded: false, false, true, false, false;
    Unchanged: false, false, false, false, true;
}

/// The word of the one kind a worker does not report.
const NOT_CARRIED: &str = "not carried";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Is, Leaf)]
#[is(on = FindingKind)]
pub(crate) enum FindingSort {
    /// A kind a worker may report.
    #[is(built(from))]
    Reported(ReportKind),
    /// Commits a drop left on the branch that nothing carried.
    #[is(built)]
    NotCarried,
}

/// What sort of finding a row is, saved and named by its word: a kind a
/// worker may report, or commits a drop left that nothing carried.
#[derive(Clone, Copy, Debug, PartialOrd, Ord, Hash, SavedWord, Leaf)]
pub struct FindingKind(pub(crate) FindingSort);

impl FindingKind {
    /// The kind a worker reported, none for the one the engine states.
    #[must_use]
    pub(crate) fn reported(self) -> Option<ReportKind> {
        match self.0 {
            FindingSort::Reported(kind) => Some(kind),
            FindingSort::NotCarried => None,
        }
    }

    /// Whether a person sees it as major.
    #[must_use]
    pub fn major(self) -> bool {
        self.reported().is_some_and(ReportKind::major)
    }

    /// Whether it is an edit that cannot be met.
    #[must_use]
    pub fn unsatisfiable(self) -> bool {
        self.reported().is_some_and(ReportKind::unsatisfiable)
    }

    /// Whether a concrete layer needs an edit.
    #[must_use]
    pub fn concrete_edit(self) -> bool {
        self.reported().is_some_and(ReportKind::concrete_edit)
    }

    /// Whether it says the code and the design disagree.
    #[must_use]
    pub fn disagrees(self) -> bool {
        self.reported().is_some_and(ReportKind::disagrees)
    }

    /// Whether it says the code carries a changed node as it stands.
    #[must_use]
    pub fn unchanged(self) -> bool {
        self.reported().is_some_and(ReportKind::unchanged)
    }
}

/// Its word: the reported kind's, or `not carried`.
impl crate::Word for FindingKind {
    fn word(&self) -> impl fmt::Display + '_ {
        match self.0 {
            FindingSort::Reported(kind) => kind.name(),
            FindingSort::NotCarried => NOT_CARRIED,
        }
    }
}

/// The kind its word names.
impl FromStr for FindingKind {
    type Err = Unparsed;

    fn from_str(word: &str) -> Result<FindingKind, Unparsed> {
        if word == NOT_CARRIED {
            return Ok(FindingKind::NOT_CARRIED);
        }
        word.parse::<ReportKind>()
            .map(FindingKind::from)
            .map_err(|_| Unparsed::new("finding kind", word))
    }
}
