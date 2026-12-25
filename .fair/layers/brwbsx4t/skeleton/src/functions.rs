//! The rules under functions and definitions: each shown by a check is
//! asked for every input its function takes, with `result` the function's
//! value. One shown another way is recorded as not asked, with that way.
//! A law of the design is asked the same way: its body holds for every
//! input. Each rule on an op is asked of every provider's definition of
//! the op, with `answer` the definition's value, and each writing
//! definition is asked once whether the rules of its calls can all hold,
//! and to leave each place it writes within its type.

use crate::codes::StepsCode;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::handles::Graded as _;

use crate::layer::Cx;
use crate::oblige::{About, Asked, CanTake, ForInputs, LeftWithin, Taken};
use crate::within::Subject;

/// A law the design states, as a goal of its own. Std's laws are trusted.
fn law<'m>(function: Declared<'m, kind::Fn>, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// Each rule under a function that has a body, for the inputs it takes,
/// each law of the design, and each rule on an op for each definition.
pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}

/// Asks each rule of the contract of the op `answer` defines of the
/// definition: of its body, of its frame, or, where it has neither, of
/// what each call of it assumes, given a rule stands under it.
fn ask_definition<'m>(answer: Declared<'m, kind::Answer>, out: &mut Asked<'_, 'm>) {
    todo!()
}
