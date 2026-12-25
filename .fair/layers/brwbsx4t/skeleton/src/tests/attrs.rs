//! The attributes in effect on each node of a design, and what the
//! attributes check finds in them.

use super::{Design, Outcome, Read as _};
use crate::codes::AttrsCode;
use fair_base::DeclaredCode;
use fair_sema::model::declared::kind;

/// Loads `text` as the one file of a design and hands it to `read`.
fn with<T>(text: &str, read: impl FnOnce(&Design) -> T) -> T {
    todo!()
}

/// The attributes check's codes on `text`.
fn attrs(text: &str) -> Vec<&'static DeclaredCode> {
    todo!()
}

#[test]
fn an_attribute_on_a_folder_is_in_effect_on_a_flow_in_it() {
    todo!()
}

#[test]
fn an_attribute_on_a_kind_its_type_does_not_list_is_one_finding() {
    todo!()
}

#[test]
fn a_value_that_widens_the_one_it_inherits_breaks_with_both_values() {
    todo!()
}
