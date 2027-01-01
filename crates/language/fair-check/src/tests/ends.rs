//! Whether each run of a machine can go on to its end: a loop with no way out,
//! a state what the machine holds keeps it in, and what is proved of the rest.

use super::Design;
use fair_base::{Plainly, Severity};
use fair_sema::codes::MachinesCode;

/// Each finding about where the machine of `text` can end: its code and words.
fn ends(text: &str) -> Vec<(&'static str, String)> {
    let design = Design::load(text);
    let checked = design.checked();
    let each = checked.findings().filter_map(|shown| {
        let of = if shown.code() == MachinesCode::NoEnd.declared() {
            "no_end"
        } else if shown.code() == MachinesCode::EndUndecided.declared() {
            "undecided"
        } else {
            let severity = shown.severity();
            assert!(severity != Severity::ERROR, "{}", Plainly(&shown.message()));
            return None;
        };
        let words = Plainly(&shown.message()).to_string();
        Some((of, words.replace("`a.", "`")))
    });
    each.collect()
}

/// A desk that starts in `a`, with the machine line's end, its `lines` and the
/// effects they call, beside a function that gives what it takes and one that may
/// give less, neither with a body.
fn desk(end: &str, lines: &str) -> String {
    let effects = [
        (
            "open_it",
            "  effect open_it writes own.open\n    rule open_it_opens must then own.open' := true\n",
        ),
        (
            "hold(",
            "  effect hold(n: int) writes own.n\n    rule hold_holds must then own.n' := n\n",
        ),
    ];
    let called = effects.iter().filter(|(name, _)| lines.contains(name));
    let called: String = called.map(|(_, effect)| *effect).collect();
    format!(
        "use std.observed\nenum st = a | b | c | d\n\
         fn same(n: int) → int\n  rule same_is_same must then result = n\n\
         fn low(n: int) → int\n  rule low_is_no_more must then result ≤ n\n\
         enum ev = go | shut | asked {{ yes: bool }} | told {{ n: int }}\n\
         record box {{ s: st, open: bool, n: int }}\n\
         component user\n  via observed.outside\n\
         flow user → desk {{ go, shut, asked, told }}\ncomponent desk\n  var own: box\n  \
         machine m over own.s on ev initial a{end} otherwise stay\n{lines}{called}"
    )
}

/// The one finding of a desk that ends in `d` and has `lines`, and that it is
/// that the desk may never end.
fn held(lines: &str) -> String {
    let found = ends(&desk(" terminal d", lines));
    let [("no_end", words)] = found.as_slice() else {
        panic!("one run that never ends, not {found:?}");
    };
    words.clone()
}

/// That each run of a desk that ends in `d` and has `lines` can go on to it.
#[track_caller]
fn all_end(lines: &str) {
    assert_eq!(ends(&desk(" terminal d", lines)), []);
}

#[test]
fn a_loop_no_transition_leads_out_of_is_found_at_a_state_of_it() {
    let words = held("    a on go → b\n    a on shut → d\n    b on go → c\n    c on go → b\n");
    assert_eq!(
        words,
        "`desk.m` may never end: it comes to `st.b`, and no transitions lead from there to a \
         terminal state or an exit"
    );
}

#[test]
fn a_state_what_the_machine_holds_keeps_it_in_is_found_with_the_run_there() {
    let words = held("    a on go → b\n    b on go when own.open → d\n");
    assert!(
        words.contains("`box.open` of `desk.own` = false"),
        "{words}"
    );
    assert!(
        words.contains("takes `st.a` on `ev.go` → `st.b`"),
        "{words}"
    );
    assert!(
        words.ends_with("and goes on from there to no terminal state and no exit"),
        "{words}"
    );
}

#[test]
fn a_loop_only_what_the_machine_holds_leads_out_of_is_found() {
    held("    a on go → b\n    b on go when own.open → d\n    b on go when ¬ own.open → a\n");
}

#[test]
fn a_run_kept_by_a_number_that_never_changes_is_found_whatever_other_numbers_say() {
    let words = held("    a on go → b\n    b on go when own.n > 3 → d\n");
    assert!(words.contains("`box.n` of `desk.own` = "), "{words}");
}

#[test]
fn a_step_that_lets_the_machine_go_on_leaves_nothing_to_find() {
    all_end("    a on go → b\n    b on go when own.open → d\n    b on shut → stay do open_it\n");
}

#[test]
fn a_guard_on_the_event_alone_is_a_way_on() {
    all_end("    a on asked { @yes }\n      | yes → d\n      | else → stay\n");
    let by_an_op = desk(
        " terminal d",
        "    a on told { @n }\n      | coin { of = n }.twice() ≥ 4 → d\n      | else → stay\n",
    );
    let coin = "record coin { of: int }\n  op twice(self) → int = self.of + self.of\n";
    assert_eq!(ends(&format!("{by_an_op}{coin}")), []);
}

#[test]
fn a_guard_on_the_event_and_on_what_the_machine_holds_is_none() {
    held(
        "    a on go → b\n    b on asked { @yes }\n      | yes ∧ own.open → d\n      | else → stay\n",
    );
}

#[test]
fn a_guard_that_asks_an_op_of_the_event_alone_is_a_way_on() {
    let steps = "    a on asked { @yes }\n      | note { said = yes }.is_yes() → d\n      \
                 | else → stay\n";
    // No value of `known` can be shown, so no event can be written out to run the guard on.
    let desk =
        desk(" terminal d", steps).replace("asked { yes: bool }", "asked { yes: bool, by: known }");
    let found = ends(&format!(
        "{desk}fn good(n: int) → bool\ntype known = int where good(self)\n\
         record note {{ said: bool }}\n  op is_yes(self) → bool = self.said\n"
    ));
    assert_eq!(found, []);
}

#[test]
fn guards_that_between_them_take_every_value_are_a_way_on() {
    all_end(
        "    a on go → b\n    b on go when own.n > 3 → d\n    b on shut when own.n ≤ 3 → c\n    \
         c on go → d\n",
    );
}

#[test]
fn an_exit_is_an_end() {
    assert_eq!(ends(&desk("", "    a on go → b\n    b on go → exit\n")), []);
    let found = ends(&desk(
        "",
        "    a on go → b\n    a on shut → exit\n    b on go → c\n    c on go → b\n",
    ));
    assert_eq!(found.len(), 1, "{found:?}");
}

#[test]
fn a_machine_with_no_end_is_asked_to_leave_each_state() {
    let turns = "    a on go → b\n    b on go → a\n";
    assert_eq!(ends(&desk("", turns)), []);
    let found = ends(&desk(
        "",
        "    a on go → b\n    b on go when own.open → a\n",
    ));
    let [("no_end", words)] = found.as_slice() else {
        panic!("one state it is held in, not {found:?}");
    };
    assert!(
        words.starts_with("`desk.m` may be held in one state"),
        "{words}"
    );
    assert!(
        words.ends_with("and never leaves `st.b` from there"),
        "{words}"
    );
}

#[test]
fn a_run_in_which_nothing_ever_changes_never_began() {
    all_end("    a on go when own.open → b\n    b on go → d\n");
}

#[test]
fn an_effect_that_no_step_calls_may_change_what_a_run_goes_on_by() {
    let shuts =
        "  effect shut_it writes own.open\n    rule shut_it_shuts must then own.open' := false\n";
    let lines = format!("    a on go when own.open → b\n    b on go → d\n{shuts}");
    let found = ends(&desk(" terminal d", &lines));
    assert!(matches!(&found[..], [("undecided", _)]), "{found:?}");
}

#[test]
fn a_state_no_transition_leaves_is_no_second_finding() {
    all_end("    a on go → b\n    a on shut → d\n");
}

#[test]
fn what_runs_do_not_settle_is_an_error_that_names_the_states_and_what_settles_them() {
    let lines = "    a on told { @n } → b do hold(n)\n    b on told { @n }\n      \
                 | low(n) > own.n → d\n      | else → stay\n";
    let found = ends(&desk(" terminal d", lines));
    let [("undecided", words)] = found.as_slice() else {
        panic!("one that is not decided, not {found:?}");
    };
    assert!(
        words.starts_with("not decided whether each run of `desk.m` can go on to an end: from `st.a`, `st.b` it goes on only"),
        "{words}"
    );
    assert!(
        words.ends_with(
            "state by `via rests` where a run may stay, or a case that leaves it whatever it holds"
        ),
        "{words}"
    );
    all_end(&format!("    via rests {{ at = {{ st.b }} }}\n{lines}"));
}

#[test]
fn a_state_a_run_may_rest_in_is_an_end_a_case_may_leave() {
    let turns = "    a on go → b\n    b on go when own.open → a\n";
    assert_eq!(ends(&desk("", turns)).len(), 1);
    let rests = |at: &str| format!("    via rests {{ at = {{ {at} }} }}\n{turns}");
    assert_eq!(ends(&desk("", &rests("st.b"))), []);
    assert_eq!(ends(&desk("", &rests("st.a, st.b"))), []);
    assert_eq!(ends(&desk("", &rests("st.a"))).len(), 1);
}

#[test]
fn a_loop_that_never_comes_back_to_where_it_may_rest_is_found() {
    let found = ends(&desk(
        "",
        "    via rests { at = { st.a } }\n    a on go → b\n    b on go → c\n    c on go → b\n",
    ));
    let [("no_end", words)] = found.as_slice() else {
        panic!("one run that never rests again, not {found:?}");
    };
    assert!(words.starts_with("`desk.m` may never end"), "{words}");
}

#[test]
fn an_event_that_brings_what_a_guard_asks_of_it_is_a_way_on() {
    let told = |guard: &str| {
        format!(
            "    a on told {{ @n }} → b do hold(n)\n    b on told {{ @n }}\n      \
             | {guard} → d\n      | else → stay\n"
        )
    };
    all_end(&told("n = own.n"));
    all_end(&told("own.n = n"));
    all_end(&told("n = own.n + 1"));
    all_end(&told("n > own.n"));
    all_end(&told("n ≥ 0 ∧ same(n) ≥ 0"));
    all_end(&told("same(n) > own.n"));
    // One event leads on from some states, and another from the rest.
    all_end(&told("n > 3 ∧ own.open → d\n      | n < 3 ∧ ¬ own.open"));
    held(&told("n = own.n ∧ own.open"));
    // What the event brings beside that is of its type, whatever that asks.
    let brings = |guard: &str, brought: &str, declared: &str| {
        let desk = desk(" terminal d", &told(guard));
        let desk = desk.replace("told { n: int }", &format!("told {{ {brought} }}"));
        ends(&desk.replace("enum ev", &format!("{declared}enum ev")))
    };
    let opened = "fn opens(n: int) → bool\ntype opened = int where self ≥ 0 ∧ opens(self)\n";
    assert_eq!(brings("n = own.n", "n: int, by: opened", opened), []);
    // A value that is not of the field's type is none it brings, though a contract speaks
    // of a call of it.
    assert_ne!(brings("n = own.n", "n: (int where self > 0)", ""), []);
    let few = "type few = int where self > 0\nfn same_few(n: few) → few\n  \
               rule few_is_same must then result = n\n\
               fn by_body(n: few) → int = same_few(n)\n\
               fn is_past(n: few, m: int) → bool = same_few(n) > m\n";
    assert_ne!(brings("same_few(n) = own.n", "n: few", few), []);
    assert_ne!(brings("by_body(n) = own.n", "n: few", few), []);
    // What a body says of a call it makes is known of the event too.
    assert_eq!(brings("by_body(n) > own.n", "n: few", few), []);
    assert_eq!(brings("is_past(n, own.n)", "n: few", few), []);
}
