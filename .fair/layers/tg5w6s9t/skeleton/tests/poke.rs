//! What `Design::poke` says of each small change of a design: a change that a
//! rule rests on is noticed, and one that nothing rests on is not.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::{DesignFile, DesignPath};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Met, Pokes, Std, fixture};

const TEXT: &str = "\
# fair
const most: int = 20
fn fits(n: int) → bool = n ≥ 0 ∧ n ≤ most
rule r_fits_is_not_below must then ∀ n ∈ int · fits(n) ⇒ n ≥ 0
fn left(n: int) → int = most - n
fn is_two(n: int?) → bool = match n | none → false | @at → at = 2
rule r_is_two must then ∀ n ∈ int? · is_two(n) ⇔ n = 2
enum st = idle | busy
enum ev = go | stop
record item { state: st }
var it: item
machine m over it.state on ev initial idle otherwise refuse
  idle on go when it.state = idle → busy
  busy on stop → idle
";

fn unkeyed(text: &str) -> Design {
    todo!()
}

/// The design of `text` over the ids table of `since`.
fn over(text: &str, since: Option<&Design>) -> Design {
    todo!()
}

fn design(text: &str) -> Design {
    todo!()
}

fn poke(design: &Design, scope: Option<&str>) -> Pokes {
    todo!()
}

/// What each change meets, by its line, what it changes and what to.
fn met(pokes: &Pokes) -> BTreeMap<(u32, &str, &str), Met> {
    todo!()
}

#[test]
fn a_change_goes_unnoticed_where_no_rule_rests_on_what_it_changes() {
    todo!()
}

#[test]
fn a_design_with_no_ids_table_leaves_the_same_changes_unnoticed() {
    todo!()
}

#[test]
fn a_scope_leaves_the_lines_outside_it_as_they_are() {
    todo!()
}

/// What the change from `before` to `after` left unnoticed, by line and what is changed there.
fn left(before: &str, after: &str) -> Vec<String> {
    todo!()
}

#[test]
fn a_change_that_takes_a_rule_away_leaves_what_the_rule_noticed() {
    todo!()
}

#[test]
fn a_change_is_told_only_what_it_left_unnoticed_itself() {
    todo!()
}

#[test]
fn a_change_is_not_refused_for_a_fault_that_stood_after_it() {
    todo!()
}

#[test]
fn a_rule_the_check_does_not_show_is_named_and_holds_no_change() {
    todo!()
}
