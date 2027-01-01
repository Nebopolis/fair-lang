//! The model check asks each rule over the model once, and each rule over a
//! record's declared values for each value a line declares. The prover decides them by evaluation.

use crate::codes::ModelCode;
use fair_sema::model::declared::kind;

use crate::layer::Cx;
use crate::oblige::{About, Asked, OverDeclared, OverModel};
use crate::within::Subject;

pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    let model = cx.model();
    // Std's rules too, over the values the design declares.
    for rule in model.every::<kind::Rule>() {
        let Some(route) = rule.route() else {
            continue;
        };
        if !route.over_model() {
            continue;
        }
        let about = |node| About {
            node,
            subject: Subject::declared(rule),
        };
        let rule_node = rule.node();
        let Some(range) = rule.ranged() else {
            // Such a rule of an imported project speaks of that project, whose own check asks it.
            if rule.is_imported() {
                continue;
            }
            if let Some(ruled) = out.rule(about(rule_node), rule) {
                out.oblige_rule(ruled, about(rule_node), ModelCode::Breaks, |rule| {
                    OverModel { rule }
                });
            }
            continue;
        };
        let Some(ruled) = out.rule(about(rule_node), range) else {
            continue;
        };
        for (line, ruled) in ruled.at_each(cx.within()) {
            let about = about(line.unwrap_or(rule_node));
            out.oblige_rule(ruled, about, ModelCode::Breaks, |at| OverDeclared { at });
        }
    }
}
