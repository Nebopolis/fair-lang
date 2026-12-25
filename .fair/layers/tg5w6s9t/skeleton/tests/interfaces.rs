//! What the check says of an export whose signature changed against the
//! design at the base.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, TextFile};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

const TYPES: &str = "use std.clock
pub interface Named
  op label(text) → text
pub record base { n: int }
pub record job { ...base, title: text }
  provides Named
    op label = this.title
pub record other { n: int }
pub enum color = red | green | blue
  subset warm = red
";

fn std_loaded() -> Std {
    todo!()
}

fn design(std: &Std, line: &str, since: Option<&Design>) -> Design {
    todo!()
}

/// The codes of the interface findings of the change of an export's line from `was` to `now`.
fn changed(std: &Std, was: &str, now: &str) -> Vec<String> {
    todo!()
}

/// Each type `had` and the type `asked`, where every value of `had` is one of `asked`.
const WIDER: &[(&str, &str)] = &[
    ("int", "int"),
    ("duration", "duration"),
    ("clock.limit", "clock.limit"),
    ("other", "other"),
    ("int", "ratio"),
    ("int", "int?"),
    ("int?", "int? ∪ text"),
    ("int", "int ∪ text"),
    ("int ∪ text", "int ∪ text ∪ bool"),
    ("list[int]", "list[ratio]"),
    ("list[int]", "list[int?]"),
    ("map[text, int]", "map[text, int?]"),
    ("(int, text)", "(int?, text)"),
    ("color.warm", "color"),
    ("list[color.warm]", "list[color]"),
    ("job", "base"),
    ("job", "Named"),
];

/// Two types of which neither holds each value of the other.
const APART: &[(&str, &str)] = &[
    ("int", "text"),
    ("int", "bool"),
    ("path", "text"),
    ("int", "list[int]"),
    ("list[int]", "set[int]"),
    ("list[int]", "list[text]"),
    ("map[text, int]", "map[text, bool]"),
    ("(int, text)", "(text, int)"),
    ("job", "other"),
    ("job", "color"),
    ("int?", "text?"),
    ("other", "Named"),
];

fn takes(ty: &str) -> String {
    todo!()
}

fn gives(ty: &str) -> String {
    todo!()
}

#[test]
fn an_export_that_takes_or_gives_another_type_is_told() {
    todo!()
}

#[test]
fn a_function_made_generic_still_takes_what_it_took() {
    todo!()
}

#[test]
fn an_export_that_gains_or_loses_its_result_is_told() {
    todo!()
}
