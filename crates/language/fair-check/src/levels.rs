//! Design levels (`std.world.level`: `world`, `overview`, `detail`) and the
//! form and cross-level reach constraints each folder level enforces.

use std::collections::BTreeMap;

use fair_base::{CitedText, DeclaredCode, NodePath};
use fair_interp::eval::Eval;
use fair_sema::model::declared::{Any, Declared, kind};

use crate::check::Report;
use crate::codes::LevelsCode;
use crate::finding::Found;
use crate::items::DesignLevel;
use crate::layer::Cx;
use crate::unread::{Looking, Unread, of_on};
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
    /// Two `must` guarantees in a `world` folder sharing an occasion with no `when` guard.
    Overlap {
        rule: NodePath,
        other: NodePath,
        occasion: NodePath,
    },
}

impl Found for LevelGap {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            LevelGap::Form { .. } => LevelsCode::Form,
            LevelGap::Reach { .. } => LevelsCode::Reach,
            LevelGap::Overlap { .. } => LevelsCode::Overlap,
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
    LevelGap::Overlap { rule, other, occasion } => [
        cite(rule), " and ", cite(other), " are both unguarded `must` guarantees on ",
        cite(occasion), " in a `world` folder",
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

    let roles = cx.roles();
    for attr in cx.written() {
        if attr.record() != roles.design_level_attr {
            continue;
        }
        if let Err(why) = Eval::over(cx.within()).given(attr, roles.level_kind) {
            let what = attr.on_declared().map_or_else(
                || CitedText::new().text("the level of a folder"),
                |on| of_on(roles.level_kind, on),
            );
            if let Some(unread) = Unread::of(Looking::Levels, what, &why) {
                out.say((attr.at(), Subject::WHOLE), &unread);
            }
        }
    }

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

    // Two unguarded `must` guarantees in a `world` folder on one occasion warn.
    let mut by_occasion: BTreeMap<Declared<'_, Any>, Vec<Declared<'_, kind::Rule>>> =
        BTreeMap::new();
    for rule in cx.declared::<kind::Rule>() {
        if module_level(cx, rule.module()) != DesignLevel::World || !rule.is_must() {
            continue;
        }
        for occasion in rule.unguarded_events() {
            by_occasion.entry(occasion).or_default().push(rule);
        }
    }
    for (occasion, rules) in by_occasion {
        let Some((&first, rest)) = rules.split_first() else {
            continue;
        };
        for &other in rest {
            let Some(at) = other.at() else { continue };
            out.say(
                (at, Subject::declared(occasion)),
                &LevelGap::Overlap {
                    rule: first.path(),
                    other: other.path(),
                    occasion: occasion.path(),
                },
            );
        }
    }
}
