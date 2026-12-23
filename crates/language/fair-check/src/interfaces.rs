//! The interfaces check, over two designs: what each folder exports at the
//! base design against what it exports now. An export gone is a removal,
//! an input that takes fewer values a narrowing, and a result that gives
//! more a widening. Which node of one design is which of the other is the
//! caller's to say, by the ids table that keys both.

use crate::codes::InterfacesCode;
use fair_base::{DeclaredCode, NodePath};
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
    how: InterfacesCode,
    /// The export.
    of: NodePath,
}

impl Found for Changed {
    fn code(&self) -> &'static DeclaredCode {
        self.how.declared()
    }
}

fair_base::words!(Changed: fair_deliver::FindingCites {
    Changed { how: InterfacesCode::Removed, of } => [
        cite(of), " was an export at the base and is no export now",
    ],
    Changed { how: InterfacesCode::Narrowed, of } => [
        cite(of), " takes fewer values than it took at the base",
    ],
    Changed { how: InterfacesCode::Widened, of } => [
        cite(of), " gives values it did not give at the base",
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
            say(&mut was_out, InterfacesCode::Removed, export);
            continue;
        };
        let Some(change) = kept.changed_from(export, &|was| paired.now(was)) else {
            continue;
        };
        if change.narrowed {
            say(&mut is_out, InterfacesCode::Narrowed, kept);
        }
        if change.widened {
            say(&mut is_out, InterfacesCode::Widened, kept);
        }
    }
    Interfaces {
        base: ModelFindings::of(base_design, removed),
        now: ModelFindings::of(now_design, changed),
    }
}

/// Reports that `of`, of `model`, changed `how`, at its node.
fn say(out: &mut Report<'_, '_>, how: InterfacesCode, of: Declared<'_, Any>) {
    if let Some(node) = of.at() {
        out.say((node, Subject::WHOLE), &Changed { how, of: of.path() });
    }
}
