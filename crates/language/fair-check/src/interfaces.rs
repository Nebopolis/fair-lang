//! The interfaces check, over two designs: what each folder exports at the
//! base design against what it exports now. An export gone is a removal,
//! an input that does not take each value it took a narrowing, and a result
//! that gives what it did not a widening. Which node of one design is which of the other is the
//! caller's to say, by the ids table that keys both.

use crate::codes::InterfacesCode;
use fair_base::{DeclaredCode, NodePath};
use fair_sema::model::GivesAnew;
use fair_sema::model::declared::{Any, Declared};

use crate::check::{HoldsModel, ModelFindings, Report, ShownFinding};
use crate::finding::{Findings, Found};
use crate::within::Subject;

/// Which declaration of the design now is the base design's, as the ids
/// table that keys both says.
pub trait Paired<'b, 'n> {
    /// The declaration of the design now that the base's `was` is, where
    /// the design keeps it.
    fn now(&self, was: Declared<'b, Any>) -> Option<Declared<'n, Any>>;
}

/// What the interfaces check finds, each side against its own model: on
/// the base's nodes, each export the design no longer has; on the design's
/// own, each export that takes fewer values or gives more than it did.
pub struct Interfaces<'b, 'n, D: ?Sized> {
    /// The removals, at the base design's nodes.
    base: ModelFindings<'b, D>,
    /// The narrowings and widenings, at the design's own nodes.
    now: ModelFindings<'n, D>,
}

impl<'a, D: HoldsModel + ?Sized> Interfaces<'a, 'a, D> {
    /// Every finding of the comparison, base removals followed by now changes.
    pub fn findings(&self) -> impl Iterator<Item = ShownFinding<'a, '_, D>> {
        self.base.iter().chain(self.now.iter())
    }
}

/// What changed of one export, by its path.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Changed {
    /// How it changed.
    how: Change,
    /// The export.
    of: NodePath,
}

/// How an export changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Change {
    /// It is gone.
    Removed,
    /// It does not take each value it took.
    Narrowed,
    /// It gives what it did not give.
    Widened(GivesAnew),
}

impl Found for Changed {
    fn code(&self) -> &'static DeclaredCode {
        match self.how {
            Change::Removed => InterfacesCode::Removed.declared(),
            Change::Narrowed => InterfacesCode::Narrowed.declared(),
            Change::Widened(_) => InterfacesCode::Widened.declared(),
        }
    }
}

fair_base::words!(Changed: fair_deliver::FindingCites {
    Changed { how: Change::Removed, of } => [
        cite(of), " was an export at the base and is no export now",
    ],
    Changed { how: Change::Narrowed, of } => [
        cite(of), " does not take each value it took at the base",
    ],
    Changed { how: Change::Widened(GivesAnew::Values), of } => [
        cite(of), " gives values it did not give at the base",
    ],
    Changed { how: Change::Widened(GivesAnew::Result), of } => [
        cite(of), " gives a result, and gave none at the base",
    ],
    Changed { how: Change::Widened(GivesAnew::Nothing), of } => [
        cite(of), " gives no result, and gave one at the base",
    ],
});

/// The interfaces check of `now` against `base`, its declarations paired by
/// `paired`.
#[must_use]
pub fn interfaces<'b, 'n, D: HoldsModel + ?Sized>(
    base_design: &'b D,
    now_design: &'n D,
    paired: &dyn Paired<'b, 'n>,
) -> Interfaces<'b, 'n, D> {
    let base = base_design.interpreted().model();
    let (mut removed, mut changed) = (Findings::default(), Findings::default());
    let (mut was_out, mut is_out) = (Report::into(&mut removed), Report::into(&mut changed));
    for export in base.declared::<Any>().filter(Declared::exported) {
        let kept = paired.now(export).filter(Declared::exported);
        let Some(kept) = kept else {
            say(&mut was_out, Change::Removed, export);
            continue;
        };
        let Some(change) = kept.changed_from(export, &|was| paired.now(was)) else {
            continue;
        };
        if change.narrowed {
            say(&mut is_out, Change::Narrowed, kept);
        }
        if let Some(gives) = change.gives {
            say(&mut is_out, Change::Widened(gives), kept);
        }
    }
    Interfaces {
        base: ModelFindings::of(base_design, removed),
        now: ModelFindings::of(now_design, changed),
    }
}

/// Reports that `of`, of `model`, changed `how`, at its node.
fn say(out: &mut Report<'_, '_>, how: Change, of: Declared<'_, Any>) {
    if let Some(node) = of.at() {
        out.say((node, Subject::WHOLE), &Changed { how, of: of.path() });
    }
}
