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
    Placer::of(found.design()).finding(found)
}

/// The facade's open item of the core's `item`, placed in its design.
pub(crate) fn open(item: &ShownOpen<'_, '_, Design>) -> OpenItem {
    Placer::of(item.design()).open(item)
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
    let written = Placer::of(design).written(span);
    let at = written.at().to_string();
    let slash_filter = filter.replace('.', "/");
    at.contains(filter)
        || at.contains(&slash_filter)
        || written
            .name()
            .is_some_and(|name| name.to_string().contains(filter))
}

/// Converts a profiled [`ShownRow`] into a [`ProfileRow`].
pub(crate) fn profile_row(shown: &ShownRow<'_, '_, Design>) -> ProfileRow {
    let placer = Placer::of(shown.design());
    let written = placer.written(shown.span());
    ProfileRow {
        at: written.at(),
        name: written.name(),
        step: shown
            .step()
            .map(|step| fair_base::Plainly(&step).to_string()),
        became: shown.became(),
        message: shown
            .verdict_words()
            .map(|words| fair_base::Plainly(&words).to_string()),
        profile: shown.profile().cloned(),
    }
}

/// Where the goal `asked` of `design` stands.
pub(crate) fn goal_place(design: &Design, asked: &AskedGoal<'_, '_>) -> fair_core::Place {
    let written = Placer::of(design).written(asked.span);
    let [first, second] = asked.goal.direct_decls();
    let about = second.or(first).map(|decl| decl.path());
    fair_core::Place {
        about: about
            .or_else(|| written.name())
            .map_or_else(String::new, |path| path.to_string()),
        at: written.at().to_string(),
        form: asked.goal.form().to_owned(),
        step: (asked.step.as_ref()).map(|step| fair_base::Plainly(step).to_string()),
    }
}

/// The facade's row of what the ledger of its design says of one goal.
pub(crate) fn row(row: &ShownRow<'_, '_, Design>) -> LedgerRow {
    Placer::of(row.design()).row(row)
}

/// Where a reader finds `span` of `design`.
pub(crate) fn whereabouts(design: &Design, span: Span) -> Whereabouts {
    Placer::of(design).written(span).at()
}

/// The facade's place of `node` in `design`, whether keyed or unkeyed.
pub(crate) fn place(design: &Design, node: NodeRef) -> FindingPlace {
    Placer::of(design).place(node)
}

/// The findings of what following `design`'s ids table found, each placed
/// on its node, on its line of the table, or on the table.
pub(crate) fn followed(design: &Design) -> impl Iterator<Item = Finding> + '_ {
    let found = Placer::of(design);
    (design.keyed().followed().iter()).map(move |one| found.followed(one))
}

/// The findings of the deliverables check over `design`, each placed on its node.
pub(crate) fn deliver(design: &Design) -> Vec<Finding> {
    let placer = Placer::of(design);
    let found = fair_deliver::check(design.deliverables(), design.interpreted().folders());
    found
        .into_iter()
        .map(|one| {
            let place = placer.place(one.node);
            let span = design.modelled().span(one.node);
            let (key, at, name) = placer.keyed(one.code, (place, Subject::WHOLE), span);
            Finding::ungraded(key, at, name, one.text)
        })
        .collect()
}

/// The place of the outline's node `node`: its key where the ids table
/// keys it, else by its kind and count under the node or file above it.
pub(crate) fn spot(keyed: &Keyed, node: OutlineAt<'_>) -> FindingPlace {
    if let Some(key) = keyed.key_at(node.at()) {
        return FindingPlace::Node(key);
    }
    let under = match node.above() {
        Some(above) => spot(keyed, above),
        None => FindingPlace::File(DesignFile::fair(node.file().clone())),
    };
    FindingPlace::Unkeyed(Box::new(Unkeyed {
        under,
        kind: node.node().kind,
        position: node.node().position,
    }))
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
        match &self.is {
            WrittenIn::Design { sheet, home, .. } => {
                Whereabouts::design(sheet.located(self.span.start() as usize), (*home).clone())
            }
            WrittenIn::Std(path) => Whereabouts::std(path.clone()),
        }
    }

    /// The path of the node they are within, where it is keyed and named.
    fn name(&self) -> Option<NodePath> {
        match &self.is {
            WrittenIn::Design { name, .. } => name.clone(),
            WrittenIn::Std(_) => None,
        }
    }

    /// The place of a stage's diagnostic or an unoutlined node over them:
    /// where they start and end within their node or file, or std's item.
    fn spanned(&self) -> FindingPlace {
        match &self.is {
            WrittenIn::Design {
                sheet, of, first, ..
            } => FindingPlace::Spanned(Box::new(Spanned {
                of: of.clone(),
                from: offset(*sheet, self.span.start(), *first),
                to: offset(*sheet, self.span.end(), *first),
            })),
            WrittenIn::Std(path) => FindingPlace::Std(path.clone()),
        }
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
        Placer {
            design,
            keyed: design.keyed(),
            std: design.std().places(),
        }
    }

    /// Where `span` is written: in a design file, or else in std's text.
    fn written(&self, span: Span) -> Written<'d> {
        let Some(sheet) = self.keyed.sheet(span.file()) else {
            let path = self.std.over(span);
            return Written {
                span,
                is: WrittenIn::Std(path),
            };
        };
        let home = self.keyed.files().home();
        let is = match self.keyed.outline().innermost(span) {
            Some((node, over)) => WrittenIn::Design {
                sheet,
                home,
                of: spot(self.keyed, node),
                first: Some(sheet.line(over.start() as usize)),
                name: self.name(node),
            },
            None => WrittenIn::Design {
                sheet,
                home,
                of: FindingPlace::File(DesignFile::fair(sheet.path.clone())),
                first: None,
                name: None,
            },
        };
        Written { span, is }
    }

    /// The path of the outline's node `node`, where it is keyed and named.
    fn name(&self, node: OutlineAt<'_>) -> Option<NodePath> {
        self.design
            .label(self.keyed.key_at(node.at())?)?
            .path()
            .cloned()
    }

    /// The place of the model's node `node`: its own where the outline
    /// holds it, else its span within the innermost node over it, or std's item.
    fn place(&self, node: NodeRef) -> FindingPlace {
        let outlined = node
            .outline()
            .and_then(|spotted| self.keyed.outline().get(spotted));
        match outlined {
            Some(node) => spot(self.keyed, node),
            None => self.written(self.design.modelled().span(node)).spanned(),
        }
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
        let written = self.written(span);
        let key = FindingKey {
            code,
            place,
            subject: SubjectKey::found(subject),
        };
        (key, written.at(), written.name())
    }

    /// The facade's finding of the core's `found`, its text rendered once.
    fn finding(&mut self, found: &ShownFinding<'_, '_, Design>) -> Finding {
        let placed = found.placed(self);
        let (key, at, name) = self.keyed(found.code(), placed, found.span());
        Finding::core(key, found, at, name)
    }

    /// The facade's open item of the core's `item`.
    fn open(&mut self, item: &ShownOpen<'_, '_, Design>) -> OpenItem {
        let placed = item.placed(self);
        let (found, at, _) = self.keyed(item.code(), placed, item.span());
        let key = found.place.node();
        let name = key.map(|key| self.design.shown(key));
        let (nodes, must_rules) = key.map_or((0, 0), |key| self.design.resting(key));
        OpenItem {
            kind: OpenKind::awaits(item.awaits()),
            at,
            name,
            place: found.place,
            text: item.message().widen(),
            nodes,
            must_rules,
        }
    }

    /// The facade's row of what the ledger says of one goal, at the line of
    /// the node it is about, or at std's item for one of std's rules over
    /// the design.
    fn row(&mut self, shown: &ShownRow<'_, '_, Design>) -> LedgerRow {
        let span = shown.span();
        let (laws, assumed, stated, unproved) =
            (shown.holds_by()).map_or_default(|by| (by.laws, by.assumed, by.stated, by.unproved));
        LedgerRow {
            at: self.written(span).at(),
            place: shown.placed(self),
            step: shown.step(),
            node: self.keyed.keyed_around(span),
            became: shown.became(),
            reason: shown.explanation(),
            laws,
            assumed,
            stated,
            unproved,
        }
    }

    /// The finding of what following the ids table found, placed on its
    /// node, on the line of the table that does not read, or on the table,
    /// at the severity its code's declaration states. A node the outline
    /// does not hold is the table's, which keyed it.
    fn followed(&self, followed: &Followed) -> Finding {
        let at = self.keyed.followed_at(followed);
        // A finding about the table stands on its file, or the line that does not read.
        let (place, name) = match self.keyed.followed_outline(followed) {
            Some(node) => (spot(self.keyed, node), self.name(node)),
            None => (FindingPlace::line(&at), None),
        };
        let subject = match followed.about() {
            FollowedAbout::Whole => SubjectKey::WHOLE,
            FollowedAbout::Row => SubjectKey::ROW,
            FollowedAbout::Node(key) => SubjectKey::found(Subject::node(FindingPlace::Node(key))),
        };
        let key = FindingKey {
            code: followed.code(),
            place,
            subject,
        };
        let text = followed.sentence().widen();
        let home = self.keyed.files().home().clone();
        Finding::ungraded(key, Whereabouts::design(at, home), name, text)
    }
}

/// The core's nodes as the design places them, and the bytes of a stage's
/// diagnostic as it writes them.
impl PlacesOf<FindingPlace> for Placer<'_> {
    fn node(&mut self, node: NodeRef) -> FindingPlace {
        self.place(node)
    }

    fn bytes(&mut self, span: Span) -> FindingPlace {
        self.written(span).spanned()
    }
}

/// Where byte `at` of `sheet` is within the node whose first line is
/// `first`, or within the file where it is in none.
fn offset(sheet: Sheet<'_>, at: u32, first: Option<NonZeroU32>) -> Offset {
    let line = sheet.line(at as usize).get();
    Offset {
        line: line.saturating_sub(first.map_or(1, NonZeroU32::get)),
        column: sheet.column(at as usize),
    }
}
