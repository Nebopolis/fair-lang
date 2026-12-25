//! The questions of each case design of the language, as a prover outside the
//! checker reads them: that each is written whole, and that Z3 finds of each
//! what the checker decides.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

mod random;
mod small;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use fair_base::{DesignFile, Spelt};
use fair_core::question::{Asked, Fact, Goal, Question, Questions, Term};
use fair_core::smt::Aim;
use fair_form::{Format as _, Json, JsonLine, Printout};
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Std, fixture};
use fair_model::{Found, Stands, Z3};
use fair_os::{Disk, Processes, Run, Runner as _, Scratch, WholeFile as _};

/// Each goal Z3 answers otherwise than the checker, with why: its case, and
/// the words it is reported by.
const OTHERWISE: &[(&str, &str, &str)] = &[(
    "rules__set_laws_compose_contracts__01",
    "a/x.fair:15 a.take_a.j (meets)",
    "The contract of `any_of` promises a member of any set, the empty one too, so it cannot be \
     kept and anything follows from it. The checker does not find that (ML-6386).",
)];

/// Each question no script is written of, with why: its case and the reason.
const NOT_WRITTEN: &[(&str, &str)] = &[];

fn std() -> Std {
    todo!()
}

/// The folder of each case design, in order.
fn cases() -> Vec<PathBuf> {
    todo!()
}

fn name(case: &Path) -> String {
    todo!()
}

/// The design of `case`.
fn design(std: &Std, case: &Path) -> Design {
    todo!()
}

/// What `read` gives of each case, by its name, several at a time.
fn each_case<R: Send>(read: impl Fn(&Design) -> R + Sync) -> BTreeMap<String, R> {
    todo!()
}

/// Each question of `questions`: of its goals, and of its machines' cases.
fn asked(questions: &Questions) -> impl Iterator<Item = &Question> {
    todo!()
}

#[test]
fn each_question_a_case_asks_is_written_whole() {
    todo!()
}

#[test]
#[ignore = "it asks Z3, which has to be on PATH: CI installs it and runs the ignored tests"]
fn z3_finds_of_each_goal_of_a_case_what_the_checker_decides() {
    todo!()
}

#[test]
#[ignore = "it asks Z3, which has to be on PATH: CI installs it and runs the ignored tests"]
fn z3_gives_each_call_the_value_evaluation_does() {
    todo!()
}

/// The steps a comparing takes at most here: enough for each case.
const STEPS: usize = 40_000;

fn is_shown(questions: &Questions, question: &Question) -> bool {
    todo!()
}

/// The questions of each goal of `questions` that asks some.
fn goals(questions: &Questions) -> impl Iterator<Item = (&Goal, &[Question])> {
    todo!()
}

#[test]
#[ignore = "it decides every goal of every case again: CI runs the ignored tests"]
fn comparing_shows_goals_of_the_cases_and_none_the_checker_breaks() {
    todo!()
}

#[test]
fn comparing_never_shows_that_a_call_does_not_give_what_evaluation_does() {
    todo!()
}

/// The questions of the design `text`, the folder `zz`.
fn questions_of(text: &str) -> Questions {
    todo!()
}

/// A rule of an order, beside a contract whose terms call a body that reads a
/// value nothing states.
const BESIDE_AN_UNWRITTEN_BODY: &str = r"# fair
use std.sets

section orders

fn ahead(a: text, b: text) → bool ∈ bool where (
  (self ⇒ a ≠ b ∧ ¬ ahead(b, a)) ∧ (∀ c ∈ text · self ∧ ahead(b, c) ⇒ ahead(a, c))
)

rule r_follows_on must then ∀ a, b, c ∈ text · ahead(a, b) ∧ ahead(b, c) ⇒ ahead(a, c)

fn in_order(all: set[text]) → list[text] ∈ list[text] where (
  ∀ a, b ∈ all · sets.precedes(self, a, b) ⇔ ahead(a, b)
)

fn told(held: map[text, text], from: text?) → list[text] = (
  match (from, lookup(held, from))
  | (@key, @own) when key ≠ none ∧ own ≠ none → in_order({ key, own })
  | (_, _) → []
)

fn each_told(held: map[text, text]) → map[text, list[text]] ∈ map[text, list[text]] where (
  ∀ key ∈ sets.keys(held) · lookup(self, key) = told(held, key)
)
";

#[test]
fn a_body_no_question_writes_is_left_out_and_the_rest_is_asked() {
    todo!()
}

/// Claims of any values: what they are of, one that holds, and one much like
/// it that does not.
const CLAIMS: &[(&str, &str, &str)] = &[
    (
        "a, b, c ∈ int",
        "a ≤ b ∧ b ≤ c ∧ c ≤ a ⇒ a = c",
        "a ≤ b ∧ b ≤ c ∧ c ≤ a + 1 ⇒ a = c",
    ),
    (
        "a, b, c, d ∈ int",
        "a < b ∧ b < c ∧ c < d ⇒ a + 3 ≤ d",
        "a < b ∧ b < c ∧ c < d ⇒ a + 4 ≤ d",
    ),
    (
        "a, b, c, d ∈ ratio",
        "a < b ∧ b < c ∧ c < d ⇒ a < d",
        "a < b ∧ b < c ∧ c < d ⇒ a + 3 ≤ d",
    ),
    (
        "a, b, c, d ∈ ratio",
        "a < b ∧ b ≤ c ∧ c ≤ d ⇒ a ≠ d",
        "a ≤ b ∧ b ≤ c ∧ c ≤ d ⇒ a ≠ d",
    ),
    (
        "x, y ∈ ratio",
        "(match y > 3 | true → 1 | false → x) = 0.5 ⇒ y ≤ 3",
        "(match y > 3 | true → 1 | false → x) ≠ 0.5",
    ),
    (
        "xs ∈ set[int] · ∀ ys ∈ set[ratio]",
        "xs = {} ∧ (∀ y ∈ ys · y = 0.5) ∧ ys = {} ⇒ length(xs ∪ ys) = 0",
        "xs = {} ∧ (∀ y ∈ ys · y = 0.5) ⇒ length(xs ∪ ys) = 0",
    ),
    ("xs ∈ list[text]", "length(xs) ≥ 0", "length(xs) ≥ 1"),
    (
        "xs ∈ set[text]",
        "length(xs) = 0 ⇔ xs = {}",
        "length(xs) = 1 ⇔ xs = {}",
    ),
    (
        "a ∈ text",
        "length(sets.dedupe([a, a])) = 1",
        "length(sets.dedupe([a, a])) = 2",
    ),
    (
        "a, b ∈ map[text, int]",
        "(∀ k ∈ text · lookup(a, k) = lookup(b, k)) ⇒ a = b",
        "(∀ k ∈ sets.keys(a) · lookup(a, k) = lookup(b, k)) ⇒ a = b",
    ),
    (
        "a, b ∈ text",
        "{ { a, b }, { b } } = { { b }, { b, a } }",
        "{ { a, b }, { b } } = { { b }, { a } }",
    ),
    (
        "xs, ys ∈ set[text]",
        "(∀ x ∈ xs · x ∈ ys) ∧ (∀ y ∈ ys · y ∈ xs) ⇒ xs = ys",
        "(∀ x ∈ xs · x ∈ ys) ⇒ xs = ys",
    ),
    (
        "xs ∈ set[text]",
        "(each x ∈ xs where x ≠ \"\" · x) ∪ (each x ∈ xs where x = \"\" · x) = xs",
        "(each x ∈ xs where x ≠ \"\" · x) = xs",
    ),
];

#[test]
fn comparing_shows_what_holds_at_any_size_and_no_false_twin() {
    todo!()
}

#[test]
fn comparing_names_each_fact_a_claim_rests_on() {
    todo!()
}

#[test]
fn no_small_values_break_a_random_claim_comparing_shows() {
    todo!()
}

#[test]
fn lean_is_given_the_laws_std_states() {
    todo!()
}

#[test]
#[ignore = "it runs the Lean model in `lean/`: CI builds that and runs the ignored tests"]
fn lean_gives_each_call_the_value_evaluation_does() {
    todo!()
}
