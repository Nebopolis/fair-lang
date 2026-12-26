//! Every form of rule the language has settles: as it is written, or once it
//! is given what its finding asks for. `settles/forms.txt` holds small
//! designs whose rules are known to be true or false, and
//! `settles/settles.tsv` says how each rule that does not settle as written
//! does.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use fair_base::{DesignFile, Plainly};
use fair_form::Format as _;
use fair_lang::{Checked, Declarations, Design, DesignText, ProverLimits, Std, fixture};

/// The designs, each under a line of its name.
const FORMS: &str = include_str!("settles/forms.txt");

/// How the rules that do not settle as written do.
const TABLE: &str = include_str!("settles/settles.tsv");

/// The solver's work for one goal: less than a check has, so the whole table
/// is asked quickly.
const WORK: NonZeroU64 = NonZeroU64::new(5_000_000).expect("some work");

/// What the check of the design `text` finds.
fn checked(std: &Std, text: &str) -> Checked {
    todo!()
}

/// What a check says of the rule on the 1-based line `at` of its design's text:
/// the code and the words of the first finding of the checks of rules there.
fn said(checked: &Checked, at: usize) -> Option<(String, String)> {
    todo!()
}

/// Whether what a check says of a rule named `rule` is right.
fn is_right(rule: &str, said: Option<&(String, String)>) -> bool {
    todo!()
}

/// How far `line` is indented.
fn inset(line: &str) -> usize {
    todo!()
}

/// Each rule of `text`, and each step by the event it is on, with the 1-based
/// lines of its first line and its last. A step on an event named `t_` can
/// always make its calls, and one on an event named `f_` cannot.
fn rules(text: &str) -> Vec<(&str, usize, usize)> {
    todo!()
}

/// `text` with `line` put after its 1-based line `at`.
fn with_line(text: &str, at: usize, line: &str) -> String {
    todo!()
}

/// How the rule `rule` of `text`, of which a check says `first`, settles once
/// given the size its finding asks for: none where it asks for none.
fn sized(std: &Std, text: &str, (from, to): (usize, usize), first: &str) -> bool {
    todo!()
}

/// Asks each design whose name starts with one of `names`, and compares how
/// its rules settle with the table.
fn settle_as_the_table_says(names: &[&str]) {
    todo!()
}

#[test]
fn rules_over_values_and_numbers_settle() {
    todo!()
}

#[test]
fn rules_over_texts_settle() {
    todo!()
}

#[test]
fn rules_over_lists_and_recursion_settle() {
    todo!()
}

#[test]
fn rules_over_collections_settle() {
    todo!()
}

#[test]
fn rules_over_tables_and_links_settle() {
    todo!()
}

#[test]
fn rules_over_what_no_body_gives_settle() {
    todo!()
}

#[test]
fn rules_over_steps_and_runs_settle() {
    todo!()
}

#[test]
fn rules_that_read_much_settle() {
    todo!()
}

#[test]
fn rules_that_rest_on_types_and_facts_settle() {
    todo!()
}

#[test]
fn rules_of_every_value_and_facts_that_clash_settle() {
    todo!()
}

#[test]
fn rules_that_rest_on_what_no_value_meets_settle() {
    todo!()
}

#[test]
fn rules_over_several_machines_and_what_else_changes_settle() {
    todo!()
}

#[test]
fn rules_that_read_a_word_a_declaration_is_named_as_settle() {
    todo!()
}

#[test]
fn rules_over_calls_that_a_rule_names_settle() {
    todo!()
}

#[test]
fn each_row_names_a_rule() {
    todo!()
}
