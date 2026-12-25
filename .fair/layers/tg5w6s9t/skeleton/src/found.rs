//! The core's check as the facade's values. Each finding, open item and
//! ledger row is placed once, by the keys of the nodes it is about and the
//! names of what within them, from the one index of where each node of
//! the design is written, and its text is rendered once. Each is placed in
//! the design it was found in, which it carries: no caller hands a design
//! to place it in. Every one has a place: a design file's, or std's item
//! for what std's text holds.

use std::num::NonZeroU32;

use super::{
    Design, Finding, FindingKey, FindingPlace, LedgerRow, Offset, OpenItem, OpenKind, Spanned,
    SubjectKey, Unkeyed, Whereabouts,
};
use fair_base::{DeclaredCode, DesignFile, DesignHome, NodePath};
use fair_check::{AskedGoal, PlacesOf, ShownFinding, ShownOpen, ShownRow, Subject};
use fair_edit::{Followed, FollowedAbout, FollowedFacts as _, Keyed, OutlineAt, Sheet};
use fair_lang_base::Span;
use fair_syntax::NodeRef;

use crate::language::StdPlaces;

/// The facade's finding of the core's `found`, placed in the design it was
/// found in, its text rendered once.
pub(crate) fn finding(found: &ShownFinding<'_, '_, Design>) -> Finding {
    todo!()
}

/// The facade's open item of the core's `item`, placed in its design.
pub(crate) fn open(item: &ShownOpen<'_, '_, Design>) -> OpenItem {
    todo!()
}

/// One profiled prover goal, placed in its design with its verdict and solver telemetry.
#[derive(Clone, Debug)]
pub(crate) struct ProfileRow {
    /// Where the goal is written (`file:line` or `std:...`).
    pub(crate) at: Whereabouts,
    /// Enclosing declaration path when named (`language.ties.r_...`).
    pub(crate) name: Option<NodePath>,
    /// Optional machine step description for step goals.
    pub(crate) step: Option<String>,
    /// Final verdict (`holds`, `breaks`, `undecided`, `faulted`, or `not asked: ...`).
    pub(crate) became: fair_check::Became,
    /// Detailed verdict or blocker message when decided.
    pub(crate) message: Option<String>,
    /// Solver profile when the goal was asked of the prover.
    pub(crate) profile: Option<fair_check::GoalProfile>,
}

/// Checks whether `span` matches `filter` by its file location or enclosing node path.
pub(crate) fn matches_filter(design: &Design, span: Span, filter: &str) -> bool {
    todo!()
}

/// Converts a profiled [`ShownRow`] into a [`ProfileRow`].
pub(crate) fn profile_row(shown: &ShownRow<'_, '_, Design>) -> ProfileRow {
    todo!()
}

/// Where the goal `asked` of `design` stands.
pub(crate) fn goal_place(design: &Design, asked: &AskedGoal<'_, '_>) -> fair_core::Place {
    todo!()
}

/// The facade's row of what the ledger of its design says of one goal.
pub(crate) fn row(row: &ShownRow<'_, '_, Design>) -> LedgerRow {
    todo!()
}

/// The file and line `span` of `design` stands at.
pub(crate) fn whereabouts(design: &Design, span: Span) -> Whereabouts {
    todo!()
}

/// The facade's place of `node` in `design`, whether keyed or unkeyed.
pub(crate) fn place(design: &Design, node: NodeRef) -> FindingPlace {
    todo!()
}

/// The findings of what following `design`'s ids table found, each placed
/// on its node, on its line of the table, or on the table.
pub(crate) fn followed(design: &Design) -> impl Iterator<Item = Finding> + '_ {
    todo!()
}

/// The place of the outline's node `node`: its key where the ids table
/// keys it, else by its kind and count under the node or file above it.
pub(crate) fn spot(keyed: &Keyed, node: OutlineAt<'_>) -> FindingPlace {
    todo!()
}

/// Where the bytes `span` of the design's or std's text are written.
struct Written<'s> {
    span: Span,
    is: WrittenIn<'s>,
}

/// The text bytes are written in.
enum WrittenIn<'s> {
    /// A design file, `sheet`: within the innermost node over their first
    /// byte, `of`, whose first line is `first`, or within the file, with
    /// the path of that node where it is keyed and named.
    Design {
        sheet: Sheet<'s>,
        home: &'s DesignHome,
        of: FindingPlace,
        first: Option<NonZeroU32>,
        name: Option<NodePath>,
    },
    /// Std's text, within std's item of this path.
    Std(NodePath),
}

impl Written<'_> {
    /// Where a reader finds them.
    fn at(&self) -> Whereabouts {
        todo!()
    }

    /// The path of the node they are within, where it is keyed and named.
    fn name(&self) -> Option<NodePath> {
        todo!()
    }

    /// The place of a stage's diagnostic or an unoutlined node over them:
    /// where they start and end within their node or file, or std's item.
    fn spanned(&self) -> FindingPlace {
        todo!()
    }
}

/// The core's check read with the places of a design's nodes and of std's
/// items.
struct Placer<'d> {
    design: &'d Design,
    keyed: &'d Keyed,
    std: &'d StdPlaces,
}

impl<'d> Placer<'d> {
    fn of(design: &'d Design) -> Placer<'d> {
        todo!()
    }

    /// Where `span` is written: in a design file, or else in std's text.
    fn written(&self, span: Span) -> Written<'d> {
        todo!()
    }

    /// The path of the outline's node `node`, where it is keyed and named.
    fn name(&self, node: OutlineAt<'_>) -> Option<NodePath> {
        todo!()
    }

    /// The place of the model's node `node`: its own where the outline
    /// holds it, else its span within the innermost node over it, or std's item.
    fn place(&self, node: NodeRef) -> FindingPlace {
        todo!()
    }

    /// The facade's key of a core finding or open item of `code`, over the
    /// bytes `span`, with where a reader finds it and the name of the node it
    /// is in.
    fn keyed(
        &self,
        code: &'static DeclaredCode,
        (place, subject): (FindingPlace, Subject<FindingPlace>),
        span: Span,
    ) -> (FindingKey, Whereabouts, Option<NodePath>) {
        todo!()
    }

    /// The facade's finding of the core's `found`, its text rendered once.
    fn finding(&mut self, found: &ShownFinding<'_, '_, Design>) -> Finding {
        todo!()
    }

    /// The facade's open item of the core's `item`.
    fn open(&mut self, item: &ShownOpen<'_, '_, Design>) -> OpenItem {
        todo!()
    }

    /// The facade's row of what the ledger says of one goal, at the line of
    /// the node it is about, or at std's item for one of std's rules over
    /// the design.
    fn row(&mut self, shown: &ShownRow<'_, '_, Design>) -> LedgerRow {
        todo!()
    }

    /// The finding of what following the ids table found, placed on its
    /// node, on the line of the table that does not read, or on the table,
    /// at the severity its code's declaration states. A node the outline
    /// does not hold is the table's, which keyed it.
    fn followed(&self, followed: &Followed) -> Finding {
        todo!()
    }
}

/// The core's nodes as the design places them, and the bytes of a stage's
/// diagnostic as it writes them.
impl PlacesOf<FindingPlace> for Placer<'_> {
    fn node(&mut self, node: NodeRef) -> FindingPlace {
        todo!()
    }

    fn bytes(&mut self, span: Span) -> FindingPlace {
        todo!()
    }
}

/// Where byte `at` of `sheet` is within the node whose first line is
/// `first`, or within the file where it is in none.
fn offset(sheet: Sheet<'_>, at: u32, first: Option<NonZeroU32>) -> Offset {
    todo!()
}
