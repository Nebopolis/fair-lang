//! Design levels (`std.world.level`: `world`, `overview`, `detail`) and the
//! form and cross-level reach constraints each folder level enforces.

use fair_base::{DeclaredCode, NodePath};
use fair_interp::eval::Eval;
use fair_sema::model::declared::{Declared, kind};

use crate::check::Report;
use crate::codes::LevelsCode;
use crate::finding::Found;
use crate::items::DesignLevel;
use crate::layer::Cx;
use crate::within::Subject;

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
        match self {
            LevelGap::Form { .. } => LevelsCode::Form,
            LevelGap::Reach { .. } => LevelsCode::Reach,
        }
        .declared()
    }
}

fn level_word(level: DesignLevel) -> &'static str {
    match level {
        DesignLevel::World => "world",
        DesignLevel::Overview => "overview",
        DesignLevel::Detail => "detail",
    }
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
    let roles = cx.roles();
    let Some(attr) = module
        .attrs()
        .find(|attr| attr.record() == roles.design_level_attr)
    else {
        return DesignLevel::Detail;
    };
    let Ok(val) = Eval::over(cx.within()).given(attr, roles.level_kind) else {
        return DesignLevel::Detail;
    };
    let Ok(cases) = cx.model().cases::<DesignLevel>() else {
        return DesignLevel::Detail;
    };
    cases.case(val.raw()).unwrap_or(DesignLevel::Detail)
}

/// Checks each folder's declared abstraction level (`world`, `overview`, `detail`).
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let outside_mark = cx.outside_mark();
    let is_outside = |component: Declared<'_, kind::Component>| {
        outside_mark.is_some_and(|mark| component.carries(mark))
    };

    // Machines are disallowed inside `world`-level folders.
    for machine in cx.declared::<kind::Machine>() {
        if module_level(cx, machine.module()) != DesignLevel::World {
            continue;
        }
        let Some(at) = machine.at() else { continue };
        out.say(
            (at, Subject::WHOLE),
            &LevelGap::Form {
                level: DesignLevel::World,
                what: "a state machine (put machines in an `overview` or `detail` folder)",
            },
        );
    }

    // Effects are disallowed inside `world` folders.
    for effect in cx.declared::<kind::Effect>() {
        if module_level(cx, effect.module()) != DesignLevel::World {
            continue;
        }
        let Some(at) = effect.at() else { continue };
        out.say(
            (at, Subject::WHOLE),
            &LevelGap::Form {
                level: DesignLevel::World,
                what: "an `effect` (world contracts describe external interfaces and guarantees, not internal effects)",
            },
        );
    }

    // Flows declared in a `world` folder may only name `world`-level or outside components.
    for line in cx.lines() {
        let Some(line_module) = line.module() else {
            continue;
        };
        if module_level(cx, line_module) != DesignLevel::World {
            continue;
        }
        for end in [line.from(), line.to()] {
            if is_outside(end) {
                continue;
            }
            let target_level = module_level(cx, end.module());
            if target_level != DesignLevel::World {
                out.say(
                    (line.at(), Subject::declared(end.any())),
                    &LevelGap::Reach {
                        target: end.path(),
                        target_level,
                    },
                );
            }
        }
    }
}
