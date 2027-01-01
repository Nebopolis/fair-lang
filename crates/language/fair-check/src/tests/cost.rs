//! Checks of `std.model.walks_of` and `std.cost.within_budget`.

use super::Design;
use fair_base::{Plainly, Severity};

fn findings(text: &str) -> Vec<(Severity, String, String)> {
    let design = Design::load(&format!("use std.cost\n{text}"));
    design
        .checked()
        .findings()
        .map(|shown| {
            (
                shown.severity(),
                shown.code().to_string(),
                Plainly(&shown.message()).to_string(),
            )
        })
        .collect()
}

fn model_findings(text: &str) -> Vec<(String, String)> {
    findings(text)
        .into_iter()
        .filter(|(_, code, _)| code.starts_with("model."))
        .map(|(_, code, msg)| (code, msg))
        .collect()
}

#[test]
fn budget_within_record_allows_owned_collections_and_not_parents() {
    let text = "\
record tx { amount: int }
record card { account: account, txs: list[tx] }
record account { cards: list[card] }
record instance { accounts: list[account] }
fn owned(a: account) → set[int] = each c ∈ a.cards · sum t ∈ c.txs · t.amount
  via cost.budget { within = account }
fn climbs_parent(c: card) → int = length(c.account.cards)
  via cost.budget { within = card }
fn too_wide(i: instance) → int = length(i.accounts)
  via cost.budget { within = account }
";
    let found = model_findings(text);
    assert_eq!(found.len(), 2, "expected 2 breaks: {found:?}");
    assert!(
        found.iter().any(|(code, msg)| code == "model.breaks"
            && msg.contains("a.climbs_parent")
            && msg.contains("a.account.cards")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|(code, msg)| code == "model.breaks"
            && msg.contains("a.too_wide")
            && msg.contains("a.instance.accounts")),
        "{found:?}"
    );
}

#[test]
fn budget_within_field_and_plain_budget() {
    let text = "\
record card { txs: list[int] }
record account { cards: list[card], backup: list[card] }
fn ok_field(a: account) → int = length(a.cards)
  via cost.budget { within = account.cards }
fn bad_field(a: account) → int = length(a.backup)
  via cost.budget { within = account.cards }
fn ok_plain(a: account) → int = sum i ∈ 1 .. 10 · i
  via cost.budget
fn bad_plain(a: account) → int = length(a.cards)
  via cost.budget
";
    let found = model_findings(text);
    assert_eq!(found.len(), 2, "expected 2 breaks: {found:?}");
    assert!(
        found.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("a.bad_field")
            && m.contains("a.account.backup")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("a.bad_plain")
            && m.contains("a.account.cards")),
        "{found:?}"
    );
}

#[test]
fn duplicate_collection_in_one_walk_breaks_even_under_all() {
    let text = "\
record card { id: int }
record account { cards: list[card] }
fn scan_cards(a: account) → int = sum c ∈ a.cards · c.id
fn bad_direct(a: account) → set[int] = each c ∈ a.cards · sum d ∈ a.cards · d.id
  via cost.budget { all = true }
fn bad_through_call(a: account) → set[int] = each c ∈ a.cards · scan_cards(a)
  via cost.budget { all = true }
";
    let found = model_findings(text);
    assert_eq!(found.len(), 2, "expected 2 breaks: {found:?}");
    for name in ["a.bad_direct", "a.bad_through_call"] {
        assert!(
            found.iter().any(|(c, m)| c == "model.breaks"
                && m.contains(name)
                && m.contains("a.account.cards")),
            "expected break for {name}: {found:?}"
        );
    }
}

#[test]
fn match_arms_are_separate_walks_and_loop_over_call_result_tracks_growth() {
    let text = "\
enum mode = fast | slow
record card { id: int }
record account { cards: list[card] }
fn get_cards(a: account) → list[card] = each c ∈ a.cards · c
fn arms_ok(a: account, m: mode) → int = (
  match m
  | mode.fast → (sum c ∈ a.cards · c.id)
  | mode.slow → (sum c ∈ a.cards · c.id)
)
  via cost.budget { within = account }
fn loop_result_ok(a: account) → int = sum c ∈ get_cards(a) · c.id
  via cost.budget { within = account }
fn loop_result_dup(a: account) → set[int] = each c ∈ get_cards(a) · sum d ∈ a.cards · d.id
  via cost.budget { all = true }
";
    let found = model_findings(text);
    assert_eq!(
        found.len(),
        1,
        "expected only loop_result_dup to break: {found:?}"
    );
    assert_eq!(found[0].0, "model.breaks");
    assert!(found[0].1.contains("a.loop_result_dup"), "{found:?}");
    assert!(found[0].1.contains("a.account.cards"), "{found:?}");
}

#[test]
fn constant_bounded_collections_and_ranges_do_not_grow() {
    let text = "\
record card { txs: list[int] }
record account {
  small_cards: (list[card] where length(self) ≤ 50),
  limit: (int where self ≤ 100),
  open_limit: int
}
fn bounded_list(a: account) → int = length(a.small_cards)
  via cost.budget
fn bounded_range(a: account) → int = sum i ∈ 1 .. a.limit · i
  via cost.budget
fn unbounded_range(a: account) → int = sum i ∈ 1 .. a.open_limit · i
  via cost.budget
";
    let found = model_findings(text);
    assert_eq!(
        found.len(),
        1,
        "expected only unbounded_range to break: {found:?}"
    );
    assert_eq!(found[0].0, "model.breaks");
    assert!(found[0].1.contains("a.unbounded_range"), "{found:?}");
    assert!(found[0].1.contains("a.account.open_limit"), "{found:?}");
}

/// A limit on the cards of one account says nothing of another's.
#[test]
fn a_limit_on_one_value_leaves_the_others_growing() {
    let text = "\
record card { id: int }
record account { cards: list[card] }
fn pairs(few: (account where length(self.cards) ≤ 5), a: account) → int = (
  sum c ∈ a.cards · length(a.cards) + length(few.cards)
)
  via cost.budget { all = true }
";
    let found = model_findings(text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "model.breaks");
    assert!(found[0].1.contains("a.pairs"), "{found:?}");
}

#[test]
fn comparing_or_joining_two_growing_collections_reads_both() {
    let text = "\
record card { id: int, tags: list[int] }
record account { cards: list[card] }
fn compares(a: account, b: account) → bool = ∀ c ∈ a.cards · a.cards = b.cards
  via cost.budget { all = true }
fn joins(a: account, b: account) → list[list[card]] = each c ∈ a.cards · a.cards ++ b.cards
  via cost.budget { all = true }
fn is_bare(a: account) → bool = ∀ c ∈ a.cards · c.tags = []
  via cost.budget { within = account.cards }
fn with_one(a: account) → list[list[int]] = each c ∈ a.cards · c.tags ++ [0]
  via cost.budget { within = account.cards }
fn same_id(a: account, n: int) → bool = ∀ c ∈ a.cards · c.id = n
  via cost.budget { within = account.cards }
";
    let found = model_findings(text);
    assert_eq!(found.len(), 2, "{found:?}");
    for name in ["a.compares", "a.joins"] {
        assert!(
            found
                .iter()
                .any(|(c, m)| c == "model.breaks" && m.contains(name)),
            "expected break for {name}: {found:?}"
        );
    }
}

#[test]
fn cost_uses_overrides_body_and_answers_bodyless_functions() {
    let text = "\
record tx { amount: int }
record card { account: account, txs: list[tx] }
record account { cards: list[card] }
fn fixed_rows(k: int) → int ∈ int
  via cost.uses { n = 10 }
  via cost.budget
fn growing_rows(k: int) → int ∈ int
  via cost.uses { n = k }
  via cost.budget
fn db_rows(n: int) → int ∈ int
  via cost.uses { n = n }
fn call_const → int = db_rows(5_000)
  via cost.budget
fn call_param(k: int) → int = db_rows(k)
  via cost.budget
fn spend_ok(c: card) → int = count t ∈ c.txs · t.amount > 0
  via cost.uses { rows = c.txs }
  via cost.budget { within = card }
fn spend_bad(c: card) → int = count t ∈ c.txs · t.amount > 0
  via cost.uses { rows = c.account.cards }
  via cost.budget { within = card }
fn no_body(k: int) → int ∈ int
  via cost.budget { all = true }
";
    let found = model_findings(text);
    assert_eq!(found.len(), 4, "expected 3 breaks + 1 undecided: {found:?}");
    assert!(
        found
            .iter()
            .any(|(c, m)| c == "model.breaks" && m.contains("a.growing_rows")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|(c, m)| c == "model.breaks" && m.contains("a.call_param")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .any(|(c, m)| c == "model.breaks" && m.contains("a.spend_bad")),
        "{found:?}"
    );
    assert!(
        found.iter().any(|(c, _)| c == "model.undecided"),
        "{found:?}"
    );
}

#[test]
fn recursive_function_without_uses_is_undecided() {
    let text = "\
record box { items: list[int] }
fn total(l: list[int]) → int
  | [] → 0
  | [@x, ...@rest] → x + total(rest)
fn one(b: box) → int = total(b.items)
  via cost.budget { all = true }
";
    let found = model_findings(text);
    assert_eq!(found.len(), 1, "expected 1 undecided: {found:?}");
    assert_eq!(found[0].0, "model.undecided");
    assert!(found[0].1.contains("a.total"), "{found:?}");
}

#[test]
fn ties_shaped_design_with_all_budgets_over_sum_of_lengths_uses() {
    let text = "\
record row { key: text, path: text }
record item { path: text, name: text }
fn match_rows(rows: list[row], items: list[item]) → list[row] ∈ list[row]
  via cost.uses { n = length(rows) + length(items) }
  via cost.budget { all = true }
fn index_rows(rows: list[row], extra: list[row]) → list[row] ∈ list[row]
  via cost.uses { n = length(rows) + length(extra) }
  via cost.budget { all = true }
fn quadratic_rows(rows: list[row]) → list[row] ∈ list[row]
  via cost.uses { n = length(rows) × length(rows) }
  via cost.budget { all = true }
";
    let found = model_findings(text);
    assert_eq!(
        found.len(),
        1,
        "only quadratic_rows should break: {found:?}"
    );
    assert_eq!(found[0].0, "model.breaks");
    assert!(found[0].1.contains("a.quadratic_rows"), "{found:?}");
}
