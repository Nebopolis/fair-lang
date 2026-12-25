//! The model check asks each rule over the model once, and each rule over a
//! std record's declared values for each value a line declares. The prover decides them by evaluation.

use crate::codes::ModelCode;
use fair_sema::model::declared::kind;

use crate::layer::Cx;
use crate::oblige::{About, Asked, OverDeclared, OverModel};
use crate::within::Subject;

pub(crate) fn ask<'m>(cx: &Cx<'m>, out: &mut Asked<'_, 'm>) {
    todo!()
}
