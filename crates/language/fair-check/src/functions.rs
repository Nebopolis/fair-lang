//! The rules under functions and definitions: each shown by a check is
//! asked for every input its function takes, with `result` the function's
//! value. One shown another way is recorded as not asked, with that way.
//! A law of the design is asked the same way: its body holds for every
//! input. Each rule on an op is asked of every provider's definition of
//! the op, with `answer` the definition's value.

use crate::codes::StepsCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::Graded as _;

use crate::layer::Cx;
use crate::oblige::{About, Asked, CanGive, ForInputs};
use crate::within::Subject;

/// A law the design states, as a goal of its own. Std's laws are trusted.
fn law<'m>(function: Declared<'m, kind::Fn>, out: &mut Asked<'_, 'm>) {
    let Some(node) = function.at() else { return };
    let callable = Declared::<kind::CallableDecl>::from(function);
    let about = About {
        node,
        subject: Subject::WHOLE,
    };
    if callable.view().is_none() {
        return;
    }
    let goal = ForInputs::of_law(function);
    out.oblige(about, goal, StepsCode::Breaks);
}

/// Each rule under a function that has a body, for the inputs it takes,
/// each law of the design, and each rule on an op for each definition.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    let model = cx.model();
    for function in model
        .declared_by_design::<kind::Fn>()
        .filter(Declared::is_law)
    {
        law(function, out);
    }
    for rule in model.declared::<kind::Rule>() {
        let (Some(under), Some(node)) = (rule.for_inputs(), rule.at()) else {
            continue;
        };
        let about = About {
            node,
            subject: Subject::WHOLE,
        };
        let Some(asked) = out.rule(about.clone(), under) else {
            continue;
        };
        // A rule of what has no body is a contract its callers assume.
        if under.is_contract() {
            out.contract(asked, about);
        } else {
            out.oblige_rule(asked, about, StepsCode::Breaks, ForInputs::from);
        }
    }
    for of in model.declared_by_design::<kind::CallableDecl>() {
        let Some(node) = of.at().filter(|_| of.is_stated_alone()) else {
            continue;
        };
        let about = About {
            node,
            subject: Subject::WHOLE,
        };
        out.oblige(about, CanGive::all(of), StepsCode::Breaks);
    }
    for konst in model.declared_by_design::<kind::Const>() {
        let (Some(node), Some(valued)) = (konst.at(), konst.stated_value()) else {
            continue;
        };
        let about = About {
            node,
            subject: Subject::WHOLE,
        };
        out.oblige(about, CanGive::of_valued(valued), StepsCode::Breaks);
    }
    for field in model.declared_by_design::<kind::Field>() {
        let Some(valued) = field.stated_value() else {
            continue;
        };
        let Some(node) = valued.at() else {
            continue;
        };
        let about = About {
            node,
            subject: Subject::declared(field),
        };
        out.oblige(about, CanGive::of_valued(valued), StepsCode::Breaks);
    }
    for refined in model.declared_refinements() {
        if refined.open_err().is_some() {
            continue;
        }
        let pred = refined.at();
        let node = refined.stated_by().at().unwrap_or(pred);
        let about = About {
            node,
            subject: Subject::node(pred),
        };
        out.oblige(about, CanGive::of_refined(refined), StepsCode::Breaks);
    }
    // Each provider's definition keeps each rule on its op.
    for answer in model.declared_by_design::<kind::Answer>() {
        ask_definition(answer, out);
    }
}

/// Asks each rule of the contract of the op `answer` defines of the
/// definition: of its body, of its frame, or, where it has neither, of
/// what each call of it assumes, given a rule stands under it.
fn ask_definition<'m>(answer: Declared<'m, kind::Answer>, out: &mut Asked<'_, 'm>) {
    let function = Declared::<kind::CallableDecl>::from(answer);
    let viewed = function.view();
    let framed = Declared::<kind::DoerDecl>::from(answer).view();
    // A definition that states nothing of its value is silent, which its own check says.
    if viewed.is_none() && framed.is_none() && !Declared::<kind::RoutineDecl>::from(answer).ruled()
    {
        return;
    }
    for promised in answer.promises() {
        let Some(node) = promised.rule().at() else {
            continue;
        };
        let about = About {
            node,
            subject: Subject::WHOLE,
        };
        let Some(ruled) = out.rule(about.clone(), promised) else {
            continue;
        };
        out.oblige_rule(ruled, about, StepsCode::Breaks, ForInputs::from);
    }
}
