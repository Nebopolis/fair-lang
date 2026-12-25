//! Design levels (`std.world.level`: `world`, `overview`, `detail`) and the
//! form and cross-level reach constraints each folder level enforces.

use fair_base::{CitedText, DeclaredCode, NodePath};
use fair_interp::eval::Eval;
use fair_sema::model::declared::{Declared, kind};

use crate::check::Report;
use crate::codes::LevelsCode;
use crate::finding::Found;
use crate::items::DesignLevel;
use crate::layer::Cx;
use crate::unread::{Looking, Unread};
use crate::within::Subject;
use crate::world::of_on;

/// What the design-level check finds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum LevelGap {
    /// A form disallowed at this folder's declared abstraction level.
    Form {
        level: DesignLevel,
        what: &'static str,
    },
    /// A `world`-level flow referencing a non-outside component declared at `overview` or `detail`.
    Reach {
        target: NodePath,
        target_level: DesignLevel,
    },
}

impl Found for LevelGap {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fn level_word(level: DesignLevel) -> &'static str {
    todo!()
}

fair_base::words!(LevelGap: fair_deliver::FindingCites {
    LevelGap::Form { level, what } => [
        "a `", text(level_word(*level)), "` folder cannot declare ", text(*what),
    ],
    LevelGap::Reach { target, target_level } => [
        "a `world` folder cannot reference ", cite(target), " from a `",
        text(level_word(*target_level)), "` folder",
    ],
});

/// The declared abstraction level of `module` (`std.world.level`), defaulting to `DesignLevel::Detail`.
#[must_use]
pub(crate) fn module_level(cx: &Cx<'_>, module: Declared<'_, kind::Module>) -> DesignLevel {
    todo!()
}

/// Checks each folder's declared abstraction level (`world`, `overview`, `detail`).
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}
