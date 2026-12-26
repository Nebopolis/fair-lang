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
const FORMS: &str = include_str!("../settles/forms.txt");

/// How the rules that do not settle as written do.
const TABLE: &str = include_str!("../settles/settles.tsv");

/// The solver's work for one goal: less than a check has, so the whole table
/// is asked quickly.
const WORK: NonZeroU64 = NonZeroU64::new(5_000_000).expect("some work");

/// What the check of the design `text` finds.
fn checked(std: &Std, text: &str) -> Checked {
    let file: DesignFile = "a.fair".parse().expect("a design file's path");
    let text = format!("# fair\n{text}");
    let text = DesignText::read_bytes(text.as_bytes()).expect("a design file is text");
    let files = [(file, text)].into_iter();
    let limits = ProverLimits::defaults().with_work_budget(WORK);
    Design::load(std, files.collect()).check_with_limits(None, Vec::new(), limits)
}

/// What a check says of the rule on the 1-based line `at` of its design's text:
/// the code and the words of the first finding of the checks of rules there.
fn said(checked: &Checked, at: usize) -> Option<(String, String)> {
    // The line that says the form of the file is before the text.
    let here = checked.findings().iter().filter(|found| {
        (found.line()).is_some_and(|line| usize::try_from(line.get()) == Ok(at + 1))
    });
    let each = here.map(|found| {
        (
            found.key().code.to_string(),
            Plainly(found.text()).to_string(),
        )
    });
    let families = ["steps.", "composition.", "types.", "checker.", "model."];
    { each }.find(|(code, _)| families.iter().any(|family| code.starts_with(family)))
}

/// Whether what a check says of a rule named `rule` is right.
fn is_right(rule: &str, said: Option<&(String, String)>) -> bool {
    let code = said.map(|(code, _)| code.as_str());
    if rule.starts_with("t_") {
        matches!(code, None | Some("steps.stated"))
    } else {
        matches!(code, Some("steps.breaks" | "composition.breaks"))
    }
}

/// How far `line` is indented.
fn inset(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Each rule of `text`, and each step by the event it is on, with the 1-based
/// lines of its first line and its last. A step on an event named `t_` can
/// always make its calls, and one on an event named `f_` cannot.
fn rules(text: &str) -> Vec<(&str, usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let rule = line.trim_start().strip_prefix("rule ");
        let step = line.split_once(" on ").map(|(_, rest)| rest);
        let Some(rest) = rule.or(step) else {
            continue;
        };
        let name = rest.split_whitespace().next().unwrap_or(rest);
        if !name.starts_with("t_") && !name.starts_with("f_") {
            continue;
        }
        let after = lines.iter().skip(at + 1).take_while(|next| {
            !next.trim().is_empty()
                && (inset(next) > inset(line) || next.trim_start().starts_with(')'))
        });
        found.push((name, at + 1, at + 1 + after.count()));
    }
    found
}

/// `text` with `line` put after its 1-based line `at`.
fn with_line(text: &str, at: usize, line: &str) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    lines.insert(at, line);
    lines.join("\n") + "\n"
}

/// How the rule `rule` of `text`, of which a check says `first`, settles once
/// given the size its finding asks for: none where it asks for none.
fn sized(std: &Std, text: &str, (from, to): (usize, usize), first: &str) -> bool {
    let Some((_, rest)) = first.split_once("`via upto { size = ") else {
        return false;
    };
    let size = rest.split(' ').next().unwrap_or(rest);
    let rule = text.lines().nth(from - 1).unwrap_or(text);
    let inset = " ".repeat(inset(rule) + 2);
    let given = with_line(text, to, &format!("{inset}via upto {{ size = {size} }}"));
    let said = said(&checked(std, &given), from);
    said.is_some_and(|(code, words)| {
        let is_sized = words.contains("as far as `via upto` asks");
        matches!(code.as_str(), "steps.up_to" | "steps.stated") && is_sized
    })
}

/// Asks each design whose name starts with one of `names`, and compares how
/// its rules settle with the table.
fn settle_as_the_table_says(names: &[&str]) {
    let rows: BTreeMap<&str, Vec<&str>> = (TABLE.lines())
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .map(|(rule, rest)| (rule, rest.split('\t').collect()))
        .collect();
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let mut wrong = Vec::new();
    let mut asked = 0;
    for form in FORMS.split("=== ").skip(1) {
        let (name, text) = form.split_once('\n').expect("a form has a name");
        if !names.iter().any(|one| name.starts_with(one)) {
            continue;
        }
        let first = checked(&std, text);
        for (rule, from, to) in rules(text) {
            asked += 1;
            let found = said(&first, from);
            let words = found.as_ref().map_or("", |(_, words)| words);
            let key = format!("{name}.{rule}");
            let holds = match rows.get(key.as_str()).map(Vec::as_slice) {
                None => is_right(rule, found.as_ref()),
                Some(["size"]) => sized(&std, text, (from, to), words),
                Some(["given", asks, old, new]) => {
                    let all = first
                        .findings()
                        .iter()
                        .map(|found| Plainly(found.text()).to_string());
                    let given = match *old {
                        "" => format!("{text}{new}\n"),
                        old => text.replace(old, new),
                    };
                    let given = checked(&std, &given);
                    { all }.any(|said| said.contains(asks))
                        && is_right(rule, said(&given, from).as_ref())
                }
                // Never silent. Once it settles, its row says how, or goes.
                Some(["open", _]) => {
                    found.is_some()
                        && !is_right(rule, found.as_ref())
                        && !sized(&std, text, (from, to), words)
                }
                Some(row) => panic!("malformed row: {key} {row:?}"),
            };
            if !holds {
                wrong.push(format!("{key}: {found:?}"));
            }
        }
    }
    assert!(asked > 0, "no form is named so");
    assert!(wrong.is_empty(), "not as the table says: {wrong:#?}");
}

#[test]
fn rules_over_values_and_numbers_settle() {
    settle_as_the_table_says(&["a", "b"]);
}

#[test]
fn rules_over_texts_settle() {
    settle_as_the_table_says(&["c"]);
}

#[test]
fn rules_over_lists_and_recursion_settle() {
    settle_as_the_table_says(&["d", "e"]);
}

#[test]
fn rules_over_collections_settle() {
    settle_as_the_table_says(&["f"]);
}

#[test]
fn rules_over_tables_and_links_settle() {
    settle_as_the_table_says(&["g", "h"]);
}

#[test]
fn rules_over_what_no_body_gives_settle() {
    settle_as_the_table_says(&["i", "m", "o", "p"]);
}

#[test]
fn rules_over_steps_and_runs_settle() {
    settle_as_the_table_says(&["j", "k", "l", "n"]);
}

#[test]
fn rules_that_read_much_settle() {
    settle_as_the_table_says(&["q", "r", "s", "t"]);
}

#[test]
fn rules_that_rest_on_types_and_facts_settle() {
    settle_as_the_table_says(&["u"]);
}

#[test]
fn rules_of_every_value_and_facts_that_clash_settle() {
    settle_as_the_table_says(&["v"]);
}

#[test]
fn rules_that_rest_on_what_no_value_meets_settle() {
    settle_as_the_table_says(&["w"]);
}

#[test]
fn rules_over_several_machines_and_what_else_changes_settle() {
    settle_as_the_table_says(&["x"]);
}

#[test]
fn rules_that_read_a_word_a_declaration_is_named_as_settle() {
    settle_as_the_table_says(&["y"]);
}

#[test]
fn rules_over_calls_that_a_rule_names_settle() {
    settle_as_the_table_says(&["z"]);
}

#[test]
fn each_row_names_a_rule() {
    let every: Vec<String> = (FORMS.split("=== ").skip(1))
        .filter_map(|form| form.split_once('\n'))
        .flat_map(|(name, text)| {
            let each = rules(text).into_iter();
            each.map(move |(rule, ..)| format!("{name}.{rule}"))
        })
        .collect();
    let rows = TABLE.lines().filter(|line| !line.starts_with('#'));
    let stale: Vec<&str> = (rows.filter_map(|line| line.split('\t').next()))
        .filter(|rule| !every.iter().any(|one| one == rule))
        .collect();
    assert!(stale.is_empty(), "rows of no rule: {stale:#?}");
}
