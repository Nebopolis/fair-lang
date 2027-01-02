//! What one prover asks of the solver across the goals a check asks of a
//! machine, and the passes it makes at one goal.

use std::cell::{Cell, RefCell};
use std::sync::atomic::Ordering;

use fair_deliver::fixture;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::Graded as _;

use crate::lower::tests::{ASKS, PASSES};
use crate::lower::{Holding, Pass};
use crate::{CanTake, CaseTaken, Decision, ForInputs, Goal, Holds, Leaves, Prover, Reached, Taken};

/// A task whose one step's call gives `n'` as `gives` says.
fn bumped(gives: &str) -> String {
    format!(
        "# fair\nenum state = idle | busy\nenum event = go\n\
         record task {{ state: state, n: int }}\n\
         fn twice(x: int) → int = x + x\n\
         machine m over task.state on event initial idle otherwise stay\n\
         \x20 idle on go → busy do bump\n\
         effect bump writes n\n  rule r_bumped must then n' := {gives}\n"
    )
}

/// The passes the prover made at `goal`, each with what it did with the
/// bodies it may hold, and what it decided.
fn passes_at<'m>(prover: &Prover<'m>, goal: Goal<'m>) -> (Vec<(Pass, Holding)>, Decision) {
    PASSES.with(|passes| passes.borrow_mut().clear());
    let decided = prover.decide(goal).expect("the goal rests on no error");
    (PASSES.with(RefCell::take), decided.decision())
}

/// Whether each step of `text`'s one machine can be taken, as the passes
/// the prover made at them and what it decided of each.
fn can_take(text: &str) -> (Vec<(Pass, Holding)>, Vec<Decision>) {
    let design = fixture::design(&[("a/x.fair", text)]);
    let machines = design.model().declared_by_design::<kind::Machine>();
    let models: Vec<_> = machines
        .filter_map(|machine| machine.model()?.ok())
        .collect();
    let [machine] = models.as_slice() else {
        panic!("one machine with a model: {models:?}");
    };
    let prover = Prover::over(&design.interpreted);
    let (mut passes, mut decisions) = (Vec::new(), Vec::new());
    for step in machine.steps() {
        let step = Taken::Machine(step);
        let (made, decision) = passes_at(&prover, Goal::from(CanTake { step }));
        passes.extend(made);
        decisions.push(decision);
    }
    (passes, decisions)
}

#[test]
fn a_goal_whose_ask_with_bodies_held_decides_is_asked_once() {
    let (passes, decisions) = can_take(&bumped("twice(n)"));
    assert!(
        passes.iter().all(|(pass, _)| *pass == Pass::Held),
        "{passes:?}"
    );
    assert!(passes.contains(&(Pass::Held, Holding::Held)), "{passes:?}");
    assert!(
        decisions.iter().all(|one| *one == Decision::Holds),
        "{decisions:?}"
    );
}

#[test]
fn a_goal_that_holds_no_body_is_asked_once() {
    let (passes, decisions) = can_take(&bumped("n + n"));
    assert!(
        passes
            .iter()
            .all(|one| *one == (Pass::Held, Holding::Untried)),
        "{passes:?}"
    );
    assert!(
        decisions.iter().all(|one| *one == Decision::Holds),
        "{decisions:?}"
    );
}

#[test]
fn a_goal_its_ask_with_bodies_held_leaves_undecided_is_asked_again_with_every_body_in_place() {
    let text = "# fair\ntype pos = int where self > 0\n\
        fn label(x: int) → int = match x | ∈ pos → 1\n\
        fn check_open(x: int) → int = label(x)\n  rule r_open_match must then result = 1\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let mut rules = design.model().declared_by_design::<kind::Rule>();
    let under = (rules.find_map(|rule| rule.for_inputs())).expect("a rule under a function");
    let prover = Prover::over(&design.interpreted);
    let (passes, decision) = passes_at(&prover, Goal::from(ForInputs::from(under)));
    let held = (Pass::Held, Holding::Held);
    let after: Vec<_> = (passes.windows(2))
        .filter(|two| two[0] == held)
        .map(|two| two[1])
        .collect();
    assert!(after.len() >= super::IN_FULL.len(), "{passes:?}");
    assert!(
        (after.iter()).all(|next| *next == (Pass::Whole, Holding::Untried)),
        "{passes:?}"
    );
    assert_ne!(passes.last(), Some(&held));
    assert_eq!(decision, Decision::Undecided);
}

/// A desk whose definition of `Take` reads, under a binder over a form's
/// pages, whether `text_at` gives none of what `page` says of each page.
/// `text_at` and `next_of` are stated as `stated` says, and the op's rule
/// `r_count` breaks where `counted` gives 1.
fn desk(stated: &str, page: &str, counted: &str) -> String {
    format!(
        "# fair\nuse std.observed\nenum ev = go | judged\nenum st = idle | busy | closed\n\
         fn text_at(p: text) → text?{stated}\nfn next_of(p: text) → text{stated}\n\
         enum reason = no_title | missing {{ at: text }}\n\
         record form {{ title: text?, pages: list[text] }}\n\
         fn gone(f: form) → list[reason] = each p ∈ f.pages where text_at({page}) = none · missing {{ at = p }}\n\
         fn refusal_of(f: form) → reason? = (\n\
         \x20 match first(gone(f)) | none → (match f.title = none | true → reason.no_title | false → none) | @r → r\n)\n\
         record ticket {{ st: st, chosen: form, refusal: reason?, count: int }}\n\
         interface Desk\n  op Take(ticket) writes input.refusal, input.count\n\
         rule r_settles must when Desk.Take then send(ev.judged)\n\
         rule r_count must when Desk.Take then input'.count = 0\n\
         effect judge(i: ticket) writes i.refusal, i.count\n\
         \x20 rule j_refusal must then i.refusal' = refusal_of(i.chosen)\n\
         \x20 rule j_count must then i.count' = (match i.chosen.pages {counted})\n\
         \x20 rule j_judged must then send(ev.judged)\n\
         record desk {{ n: int }}\n  provides Desk\n    op Take writes input.refusal, input.count do judge(input)\n\
         component outside\n  via observed.outside\n\
         component post\n  var g: Desk\n  var t: ticket\n\
         \x20 machine m over t.st on ev initial idle terminal closed otherwise stay\n\
         \x20   idle on go → busy do g.Take(t)\n    busy on judged → closed\n\
         flow outside → post {{ go }}\nflow post → post {{ judged }}\n"
    )
}

/// `text_at` and `next_of` as values the world gives.
const OBSERVED: &str = "\n  via observed.observed { by = filesystem }";

/// One page or more.
const ANY_PAGE: &str = "| [] → 0 | else → 1";

/// Three distinct pages or more.
const THREE_PAGES: &str = "| [@a, @b, @c, ...@rest] when a ≠ b ∧ a ≠ c ∧ b ≠ c → 1 | else → 0";

/// A desk whose definition of `Take` writes `total'` as `total` reads the
/// sizes of a form's pages, each a non-negative value the world gives:
/// the first of them, or their sum.
fn sized(total: &str) -> String {
    format!(
        "# fair\nuse std.observed\nuse std.paths {{ path }}\nenum ev = go | judged\nenum st = idle | busy | closed\n\
         fn size_at(p: path) → int{OBSERVED}\n  rule s_nonneg must then result ≥ 0\n\
         record form {{ pages: list[path] }}\n\
         fn sizes(f: form) → list[int] = each p ∈ f.pages · size_at(p)\n\
         fn first_size(f: form) → int = match first(sizes(f)) | none → 0 | @n → n\n\
         fn total_of(f: form) → int = sum p ∈ f.pages · size_at(p)\n\
         record ticket {{ st: st, chosen: form, total: int }}\n\
         interface Desk\n  op Take(ticket) writes input.total\n\
         rule r_settles must when Desk.Take then send(ev.judged)\n\
         rule r_total must when Desk.Take then input'.total ≥ 0\n\
         effect judge(i: ticket) writes i.total\n\
         \x20 rule j_total must then i.total' = {total}\n\
         \x20 rule j_judged must then send(ev.judged)\n\
         record desk {{ n: int }}\n  provides Desk\n    op Take writes input.total do judge(input)\n\
         component outside\n  via observed.outside\n\
         component post\n  var g: Desk\n  var t: ticket\n\
         \x20 machine m over t.st on ev initial idle terminal closed otherwise stay\n\
         \x20   idle on go → busy do g.Take(t)\n    busy on judged → closed\n\
         flow outside → post {{ go }}\nflow post → post {{ judged }}\n"
    )
}

/// The passes the prover made at the rule `r_count` of `text`'s one
/// definition, how many asks its questions took, and what it decided.
fn count_kept(text: &str) -> (Vec<(Pass, Holding)>, usize, Decision) {
    kept_by(text, "r_count")
}

/// The passes the prover made at the rule `rule` of `text`'s one
/// definition, how many asks its questions took, and what it decided.
fn kept_by(text: &str, rule: &str) -> (Vec<(Pass, Holding)>, usize, Decision) {
    let design = fixture::design(&[("a/x.fair", text)]);
    let mut answers = design.model().declared_by_design::<kind::Answer>();
    let answer = answers.next().expect("the desk defines Take");
    let promised = (answer.promises())
        .find(|one| one.rule().path().to_string().ends_with(rule))
        .expect("the op holds the rule");
    let prover = Prover::over(&design.interpreted);
    ASKS.with(|asks| asks.set(0));
    let (passes, decision) = passes_at(&prover, Goal::from(ForInputs::from(promised)));
    (passes, ASKS.with(Cell::get), decision)
}

#[test]
fn an_observed_call_under_a_binder_is_stated_once_for_every_page_and_asked_again() {
    let held = vec![(Pass::Held, Holding::Held)];
    for (counted, asks) in [(ANY_PAGE, 2), (THREE_PAGES, 3)] {
        let decided = count_kept(&desk(OBSERVED, "p", counted));
        assert_eq!(decided, (held.clone(), asks, Decision::Breaks), "{counted}");
    }
}

#[test]
fn an_observed_call_of_another_observed_value_is_asked_once_more_for_each() {
    let decided = count_kept(&desk(OBSERVED, "next_of(p)", THREE_PAGES));
    assert_eq!(
        decided,
        (vec![(Pass::Held, Holding::Held)], 3, Decision::Breaks)
    );
}

#[test]
fn an_observed_call_under_a_binder_keeps_its_contract() {
    for total in ["first_size(i.chosen)", "total_of(i.chosen)"] {
        let (_, _, decision) = kept_by(&sized(total), "r_total");
        assert_eq!(decision, Decision::Holds, "{total}");
    }
}

#[test]
fn a_call_of_a_function_with_no_body_and_no_contract_stays_undecided() {
    let (_, _, decision) = count_kept(&desk("", "p", ANY_PAGE));
    assert_eq!(decision, Decision::Undecided);
}

/// A kettle of four states, three of them left, and four guarded cases.
/// The second case of `cold on heat` stands below the first, so the check
/// asks that it is taken.
const KETTLE: &str = "# fair\nenum phase = cold | warming | boiling | done\n\
    enum signal = heat | stop\n\
    record kettle { phase: phase, temp: int }\n\
    machine k over kettle.phase on signal initial cold terminal done otherwise stay\n\
    \x20 cold on heat\n    | temp < 50 → warming\n    | temp < 70 → boiling\n\
    \x20 warming on heat when temp > 90 → boiling\n\
    \x20 boiling on stop when temp > 95 → done\n";

#[test]
fn each_guarded_case_is_asked_once_however_many_goals_read_it() {
    let design = fixture::design(&[("a/x.fair", KETTLE)]);
    let machines = design.model().declared_by_design::<kind::Machine>();
    let models: Vec<_> = machines
        .filter_map(|machine| machine.model()?.ok())
        .collect();
    let [machine] = models.as_slice() else {
        panic!("one machine with a model: {models:?}");
    };
    let mut goals = Vec::new();
    for state in machine.states() {
        goals.push(Goal::from(Reached { state }));
        if !state.is_terminal() {
            goals.push(Goal::from(Leaves { state }));
        }
    }
    goals.extend((machine.owed_cases()).map(|step| Goal::from(CaseTaken { step })));
    let prover = Prover::over(&design.interpreted);
    for goal in goals {
        assert!(prover.decide(goal).is_ok(), "the goal rests on no error");
    }
    let asked = prover.asked.guards_asked.load(Ordering::Relaxed);
    assert_eq!(asked, 4, "one question for each guarded case");
}

#[test]
fn a_bounded_progress_rule_reports_every_stalling_state() {
    let text = "# fair\nuse std.clock\n\
        enum phase = idle | first_wait | second_wait | done\n\
        enum ev = go | finish\n\
        record job { phase: phase, flag: bool }\n\
        machine m over job.phase on ev initial idle terminal done otherwise refuse\n\
        \x20\x20idle on go\n\
        \x20\x20\x20\x20| flag → first_wait\n\
        \x20\x20\x20\x20| else → second_wait\n\
        \x20\x20first_wait on finish → done\n\
        \x20\x20second_wait on finish → done\n\
        rule r_ends for m must when go then ◇≤ 5s · phase = done\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Breaks, "{words}");
    assert!(
        words.contains("a.phase.first_wait") && words.contains("a.phase.second_wait"),
        "{words}"
    );
}

#[test]
fn a_bounded_progress_rule_reports_downstream_stalls_loops_and_overruns_once_per_state() {
    let text = "# fair\nuse std.clock\n\
        enum phase = idle | slow | stuck | loop_a | loop_b | dead | done\n\
        enum ev = go | slow_tick via clock.timer { after = 6s } | step_tick via clock.timer { after = 1s } | next\n\
        record job { phase: phase, arm: int }\n\
        machine m over job.phase on ev initial idle terminal done, dead\n\
        \x20\x20idle on go\n\
        \x20\x20\x20\x20| arm = 0 → slow\n\
        \x20\x20\x20\x20| arm = 1 → stuck\n\
        \x20\x20\x20\x20| else → loop_a\n\
        \x20\x20slow on slow_tick → done\n\
        \x20\x20stuck on next → dead\n\
        \x20\x20loop_a on step_tick → loop_b\n\
        \x20\x20loop_b on step_tick → loop_a\n\
        rule r_ends for m must when go then ◇≤ 5s · phase = done\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Breaks, "{words}");
    for expected in [
        "the waits along a run from `a.phase.slow` may add to more than the bound",
        "no transition on a timer's event leaves `a.phase.stuck`",
        "a run comes back to `a.phase.loop_a`",
        "no transition leaves `a.phase.dead`",
    ] {
        assert!(words.contains(expected), "missing `{expected}` in: {words}");
    }
    assert_eq!(words.matches("a.phase.stuck").count(), 1, "{words}");
}

#[test]
fn a_bounded_progress_rule_caps_listed_states_and_counts_omitted_ones() {
    use std::fmt::Write as _;
    let count = 18usize;
    let mut text = String::from("# fair\nuse std.clock\nenum phase = idle");
    for i in 0..count {
        write!(text, " | s{i}").expect("string write");
    }
    text.push_str(
        " | done\nenum ev = go | finish\nrecord job { phase: phase, arm: int }\n\
        machine m over job.phase on ev initial idle terminal done otherwise refuse\n\
        \x20\x20idle on go\n",
    );
    for i in 0..count {
        if i + 1 == count {
            writeln!(text, "    | else → s{i}").expect("string write");
        } else {
            writeln!(text, "    | arm = {i} → s{i}").expect("string write");
        }
    }
    for i in 0..count {
        writeln!(text, "  s{i} on finish → done").expect("string write");
    }
    text.push_str("rule r_ends for m must when go then ◇≤ 5s · phase = done\n");
    let design = fixture::design(&[("a/x.fair", &text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Breaks, "{words}");
    assert!(words.contains("a.phase.s0"), "{words}");
    assert!(words.contains("a.phase.s15"), "{words}");
    assert!(!words.contains("a.phase.s16"), "{words}");
    assert!(words.ends_with("; and 2 more states"), "{words}");
}

#[test]
fn a_reply_walk_reuses_a_memoized_reply_step_before_treating_its_target_as_a_loop() {
    let text = "# fair\nuse std.clock\nuse std.observed\n\
        enum cst = c_idle | waiting | done\n\
        enum cev = start | reply\n\
        enum wst = standby | busy | idle | retrying\n\
        enum wev = request | ack via clock.timer { after = 1s } | cancel via clock.timer { after = 1s } | retry via clock.timer { after = 1s }\n\
        record cli { state: cst }\n\
        record wrk { state: wst }\n\
        component worker\n\
        \x20\x20var w: wrk\n\
        \x20\x20machine wm over wrk.state on wev initial standby\n\
        \x20\x20\x20\x20standby on request → busy\n\
        \x20\x20\x20\x20busy, retrying on ack → idle do send(reply)\n\
        \x20\x20\x20\x20busy on cancel → idle\n\
        \x20\x20\x20\x20idle on retry → retrying\n\
        component client\n\
        \x20\x20var c: cli\n\
        \x20\x20machine cm over cli.state on cev initial c_idle terminal done\n\
        \x20\x20\x20\x20c_idle on start → waiting do send(request)\n\
        \x20\x20\x20\x20waiting on reply → done\n\
        \x20\x20\x20\x20waiting on start → stay\n\
        \x20\x20\x20\x20c_idle on reply → stay\n\
        \x20\x20\x20\x20rule r_replied must when start then ◇≤ 5s · state = done\n\
        component user\n\
        \x20\x20via observed.outside\n\
        flow user → client { start }\n\
        flow client → worker { request }\n\
        flow worker → client { reply }\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Holds, "{words}");
}

/// Builds a progress-rule design whose `heavy_a` state exceeds `MOST_POINTS` (2048)
/// timeline points across two hops without invoking the solver, and returns the
/// rendered verdict words for its breaking rule.
fn budget_break_words(
    extra_states: &str,
    extra_events: &str,
    extra_fields: &str,
    starts_and_stalls: &str,
) -> String {
    use std::fmt::Write as _;
    let fan = 46usize;
    let mut text = format!(
        "# fair\nuse std.clock\nenum phase = idle | {extra_states} | heavy_a | mid | tail | done\n\
         enum ev = go | {extra_events}"
    );
    for i in 0..fan {
        write!(text, " | t{i} via clock.timer {{ after = 1s }}").expect("string write");
    }
    writeln!(
        text,
        "\nrecord job {{ phase: phase{extra_fields} }}\n\
         machine m over job.phase on ev initial idle terminal done otherwise refuse\n\
         {starts_and_stalls}"
    )
    .expect("string write");
    for i in 0..fan {
        writeln!(text, "  heavy_a on t{i} → mid").expect("string write");
    }
    for i in 0..fan {
        writeln!(text, "  mid on t{i} → tail").expect("string write");
    }
    text.push_str(
        "  tail on t0 → done\n\
         rule r_ends for m must when go then ◇≤ 5s · phase = done\n",
    );
    let design = fixture::design(&[("a/x.fair", &text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Breaks, "{words}");
    words
}

#[test]
fn a_bounded_progress_rule_reports_when_the_timeline_budget_stops_checking_early() {
    use std::fmt::Write as _;

    // More than MOST_STALLS (16) stalls plus two unchecked start states.
    let states = (0..17usize)
        .map(|i| format!("s{i}"))
        .chain(["heavy_b".to_string()])
        .collect::<Vec<_>>()
        .join(" | ");
    let mut body = String::from("  idle on go\n");
    for i in 0..17usize {
        writeln!(body, "    | arm = {i} → s{i}").expect("string write");
    }
    body.push_str("    | arm = 17 → heavy_a\n    | else → heavy_b\n");
    for i in 0..17usize {
        writeln!(body, "  s{i} on finish → done").expect("string write");
    }
    body.push_str("  heavy_b on t0 → heavy_a");
    let words = budget_break_words(&states, "finish", ", arm: int", &body);
    assert!(
        words.ends_with(
            "; and 1 more state; 2 more start states not checked within the timeline budget"
        ),
        "{words}"
    );

    // One unchecked start state uses singular "state".
    let words = budget_break_words(
        "stuck",
        "finish",
        ", flag: bool",
        "  idle on go\n    | flag → stuck\n    | else → heavy_a\n  stuck on finish → done",
    );
    assert!(
        words.ends_with("; 1 more start state not checked within the timeline budget"),
        "{words}"
    );

    // Budget hit downstream of an already-stalled start leaves zero unchecked start states.
    let words = budget_break_words(
        "stuck",
        "next",
        "",
        "  idle on go → stuck\n  stuck on next → heavy_a",
    );
    assert!(
        words.ends_with("; further states not checked within the timeline budget"),
        "{words}"
    );
}

#[test]
fn prover_proves_and_refutes_rules_over_non_empty_map_literals() {
    let text = "# fair\n\
        use std.sets\n\
        rule r_concrete_holds must then lookup({ \"a\": 1, \"b\": 2 }, \"a\") = 1 ∧ \"b\" ∈ sets.keys({ \"a\": 1, \"b\": 2 })\n\
        rule r_concrete_breaks must then lookup({ \"a\": 1, \"b\": 2 }, \"a\") = 2\n\
        fn sym_lookup(k: text) → int? = lookup({ k: 7 }, k)\n\
        \x20\x20rule r_sym_holds must then result = 7\n\
        \x20\x20rule r_sym_breaks must then result = 8\n\
        fn sym_shadow(k: text) → int? = lookup({ k: 1, k: 2 }, k)\n\
        \x20\x20rule r_sym_shadow_holds must then result = 2\n\
        fn collide_lookup(k1: text, k2: text) → int? = lookup({ k1: 1, k2: 2 }, k1)\n\
        \x20\x20rule r_distinct_vars_collide_holds must when k1 = k2 then result = 2\n\
        \x20\x20rule r_distinct_vars_collide_breaks must when k1 = k2 then result = 1\n\
        fn map_ext(k1: text, k2: text) → bool = ({ k1: 1, k2: 2 } = { k2: 2, k1: 1 })\n\
        \x20\x20rule r_map_extensionality_holds must when k1 ≠ k2 then result\n\
        \x20\x20rule r_map_extensionality_breaks_on_collision must when k1 = k2 then result\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let decisions: Vec<(String, Decision)> = design
        .model()
        .declared_by_design::<kind::Rule>()
        .map(|rule| {
            let goal = match rule.for_inputs() {
                Some(under) => Goal::from(ForInputs::from(under)),
                None => Goal::from(Holds { rule }),
            };
            let decided = prover
                .decide(goal)
                .expect("map literal rule decides cleanly");
            (rule.name().as_str().to_owned(), decided.decision())
        })
        .collect();
    assert_eq!(
        decisions,
        vec![
            ("r_concrete_holds".to_owned(), Decision::Holds),
            ("r_concrete_breaks".to_owned(), Decision::Breaks),
            ("r_sym_holds".to_owned(), Decision::Holds),
            ("r_sym_breaks".to_owned(), Decision::Breaks),
            ("r_sym_shadow_holds".to_owned(), Decision::Holds),
            ("r_distinct_vars_collide_holds".to_owned(), Decision::Holds),
            (
                "r_distinct_vars_collide_breaks".to_owned(),
                Decision::Breaks
            ),
            ("r_map_extensionality_holds".to_owned(), Decision::Holds),
            (
                "r_map_extensionality_breaks_on_collision".to_owned(),
                Decision::Breaks,
            ),
        ]
    );
}

#[test]
fn a_map_built_over_its_keys_is_read_as_the_pairs_it_is_built_of() {
    let text = "# fair\n\
        use std.paths { path }\n\
        use std.sets\n\
        fn named(held: map[text, path], alias: text, dir: path) → map[text, path] = (each n ∈ sets.keys(held) ∪ { alias } · (n, match n = alias | true → dir | false → lookup(held, n)))\n\
        \x20\x20rule r_there must then lookup(result, alias) = dir\n\
        \x20\x20rule r_others_stay must then ∀ n ∈ text · n ≠ alias ⇒ lookup(result, n) = lookup(held, n)\n\
        \x20\x20rule r_not_as_before must then lookup(result, alias) = lookup(held, alias)\n\
        fn kept(m: map[text, int]) → map[text, int] = each k ∈ sets.keys(m) where k ≠ \"\" · (k, lookup(m, k))\n\
        \x20\x20rule r_filtered must then lookup(result, \"\") = none\n\
        \x20\x20rule r_same must when \"\" ∉ sets.keys(m) then result = m\n\
        \x20\x20rule r_not_same must then result = m\n\
        fn over_two(m: map[text, int]) → map[text, int] = each k ∈ { \"a\", \"b\" } · (k, lookup(m, k))\n\
        \x20\x20rule r_none_is_left_out must then \"a\" ∈ sets.keys(result) ⇔ lookup(m, \"a\") ≠ none\n\
        \x20\x20rule r_not_each_is_there must then \"a\" ∈ sets.keys(result)\n\
        fn doubled(n: int) → map[ratio, ratio] = each i ∈ 1 .. n · (i, i + i)\n\
        \x20\x20rule r_in_the_range must when n ≥ 3 then lookup(result, 3) = 6\n\
        \x20\x20rule r_past_the_range must then lookup(result, n + 1) = none\n\
        const built: map[text, int] = each k ∈ { \"a\", \"bb\", \"ccc\" } where k ≠ \"bb\" · (k, length(k))\n\
        rule r_computed must then sets.keys(built) = { \"a\", \"ccc\" } ∧ lookup(built, \"ccc\") = 3\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let mut breaks = Vec::new();
    for rule in design.model().declared_by_design::<kind::Rule>() {
        let goal = match rule.for_inputs() {
            Some(under) => Goal::from(ForInputs::from(under)),
            None => Goal::from(Holds { rule }),
        };
        let decided = prover.decide(goal).expect("each rule decides cleanly");
        match decided.decision() {
            Decision::Holds => {}
            Decision::Breaks => breaks.push(rule.name().as_str().to_owned()),
            other => panic!("{} is {other:?}", rule.name().as_str()),
        }
    }
    assert_eq!(
        breaks,
        ["r_not_as_before", "r_not_same", "r_not_each_is_there"]
    );
}

#[test]
fn the_one_member_reads_back_what_it_was_written_as_and_two_break_it() {
    use crate::Meets;

    let text = "# fair\n\
        record slot { raw: text }\n\
        \x20\x20op word(self) → text = \"slot:\" ++ self.raw\n\
        fn parse(raw: text) → slot? = the s ∈ slot where s.word() = raw\n\
        rule r_reads_back must then ∀ s ∈ slot · parse(s.word()) = s\n\
        rule r_is_of_the_word must then ∀ raw ∈ text · (match parse(raw) | none → true | @s → s.word() = raw)\n\
        fn beneath(dir: text, whole: text) → text? = the rest ∈ text where dir ++ \"/\" ++ rest = whole\n\
        rule r_splits must then ∀ dir, rest ∈ text · beneath(dir, dir ++ \"/\" ++ rest) = rest\n\
        record row { id: int, name: text }\n\
        fn row_at(rows: set[row], id: int) → row? = the r ∈ rows where r.id = id\n\
        rule r_none_only_where_none_is must then ∀ rows ∈ set[row] · ∀ id ∈ int · row_at(rows, id) = none ⇔ ¬ (∃ r ∈ rows · r.id = id)\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    for rule in design.model().declared_by_design::<kind::Rule>() {
        let decided = prover.decide(Goal::from(Holds { rule }));
        let decided = decided.expect("each rule decides cleanly");
        assert_eq!(
            decided.decision(),
            Decision::Holds,
            "{}",
            rule.name().as_str()
        );
    }
    let mut ones = Vec::new();
    for obligation in design.model().obligations() {
        if obligation.is_of_the_one() {
            let decided = prover.decide(Goal::from(Meets { obligation }));
            let decided = decided.expect("whether one is so decides cleanly");
            let words = fair_base::Plainly(&decided.words()).to_string();
            ones.push((decided.decision(), words));
        }
    }
    let [parse, beneath, (row_at, said)] = &ones[..] else {
        panic!("each `the` asks once whether one is so: {ones:?}");
    };
    assert_eq!((parse.0, beneath.0), (Decision::Holds, Decision::Holds));
    assert_eq!(*row_at, Decision::Breaks);
    assert!(
        said.starts_with("`the` gives one member, and more than one is so: {"),
        "{said}"
    );
}

#[test]
fn each_thing_a_type_says_is_asked_alone_where_all_at_once_do_not_settle() {
    use crate::{Meets, ProverLimits};
    use std::num::NonZeroU64;

    let text = "# fair\n\
        use std.strings { contains, ends_with }\n\
        fn is_steps(raw: text) → bool = (\n\
        \x20\x20length(raw) > 0 ∧ ¬ starts_with(raw, \"/\") ∧ ¬ ends_with(raw, \"/\")\n\
        \x20\x20∧ ¬ contains(raw, \"//\") ∧ ¬ contains(raw, \"\\n\") ∧ raw ≠ \".\"\n\
        \x20\x20∧ ¬ starts_with(raw, \"./\") ∧ ¬ ends_with(raw, \"/.\") ∧ ¬ contains(raw, \"/./\")\n\
        )\n\
        type steps = text where is_steps(self)\n\
        fn joined(a: steps, b: steps) → steps = a ++ \"/\" ++ b\n\
        fn ended(a: steps, b: steps) → steps = a ++ \"/\" ++ b ++ \"/\"\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let work = NonZeroU64::new(5_000_000).expect("some work");
    let limits = ProverLimits::defaults().with_work_budget(work);
    let prover = Prover::over(&design.interpreted).with_limits(limits);
    let decisions: Vec<Decision> = (design.model().obligations())
        .map(|obligation| prover.decide(Goal::from(Meets { obligation })))
        .map(|decided| decided.expect("each decides cleanly").decision())
        .collect();
    assert_eq!(decisions, [Decision::Holds, Decision::Breaks]);
}

#[test]
fn empty_map_in_sum_still_enforces_map_arm_refinement_obligation() {
    use crate::Meets;

    let text = "# fair\n\
        use std.sets\n\
        type NonEmptyMap = map[text, int] where length(sets.keys(self)) ≥ 1\n\
        const bad: NonEmptyMap ∪ text = {}\n\
        const good: NonEmptyMap ∪ text = { \"a\": 1 }\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let obligations: Vec<_> = design.model().obligations().collect();
    assert!(
        obligations.len() >= 2,
        "both `bad` and `good` must emit refinement obligations for NonEmptyMap arm: {obligations:?}"
    );
    let decisions: Vec<Decision> = obligations
        .into_iter()
        .map(|obligation| {
            prover
                .decide(Goal::from(Meets { obligation }))
                .expect("refinement obligation decides cleanly")
                .decision()
        })
        .collect();
    assert!(
        decisions.contains(&Decision::Breaks),
        "`const bad: NonEmptyMap ∪ text = {{}}` must break its refinement obligation: {decisions:?}"
    );
    assert!(
        decisions.contains(&Decision::Holds),
        "`const good: NonEmptyMap ∪ text = {{ \"a\": 1 }}` must hold its refinement obligation: {decisions:?}"
    );
}

#[test]
fn holds_inside_does_not_falsely_prove_broken_stated_refinement() {
    use crate::StillMeets;

    let text = "# fair\n\
        enum state = idle | busy\n\
        enum event = go\n\
        fn double(x: int) → int = x + x\n\
        type ZeroSet = set[int] where ∀ y ∈ self · y = 0\n\
        record Box { state: state, s: ZeroSet }\n\
        machine m over Box.state on event initial idle otherwise stay\n\
        \x20\x20idle on go → busy do fill\n\
        effect fill writes s\n\
        \x20\x20rule r_fill must then s' := (each x ∈ { 1 } · double(x))\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let machines: Vec<_> = design
        .model()
        .declared_by_design::<kind::Machine>()
        .filter_map(|machine| machine.model()?.ok())
        .collect();
    let [machine] = machines.as_slice() else {
        panic!("expected one machine model: {machines:?}");
    };
    let refinements: Vec<_> = machine
        .steps()
        .flat_map(|step| step.refinements())
        .collect();
    assert!(
        !refinements.is_empty(),
        "step writing ZeroSet must emit a StillMeets refinement goal"
    );
    let decisions: Vec<Decision> = refinements
        .into_iter()
        .map(|refinement| {
            prover
                .decide(Goal::from(StillMeets { refinement }))
                .expect("refinement goal decides cleanly")
                .decision()
        })
        .collect();
    assert!(
        decisions.contains(&Decision::Breaks),
        "non-bool pure call inside binder must not falsely pass: {decisions:?}"
    );
}

/// A machine whose step guards read a flattened list and a filtered one.
const REFUSALS: &str = "# fair\nuse std.observed\n\
    enum ev = start | failed\nenum st = reading | usage | going\nenum reason = twice | bad_schedule\n\
    record secret { from_stdin: bool }\nrecord spec { schedule: text?, secrets: list[secret] }\n\
    enum command = create { spec: spec } | show { id: int }\n\
    fn secrets_named(c: command) → list[secret] = match c | create { @spec } → spec.secrets | else → []\n\
    fn piped_count(c: command) → int = length(each r ∈ secrets_named(c) where r.from_stdin · r)\n\
    fn first_of(l: list[reason?]) → reason? = first(flatten(each r ∈ l · match r | none → [] | @v → [v]))\n\
    fn when_refused(refused: bool, r: reason) → reason? = match refused | true → r | false → none\n\
    fn schedule_refusal(s: text?) → reason? = match s | none → none | @v → when_refused(v = \"\", reason.bad_schedule)\n\
    fn refusal_of(c: command) → reason? = first_of([\n\
    \x20 when_refused(piped_count(c) > 1, reason.twice),\n\
    \x20 match c | create { @spec } → schedule_refusal(spec.schedule) | else → none\n])\n\
    record call { st: st, chosen: command } where st = going ⇒ refusal_of(chosen) = none\n\
    component outside\n  via observed.outside\ncomponent cli\n  var inv: call\n\
    \x20 machine m over inv.st on ev initial reading terminal usage, going otherwise stay\n\
    \x20   reading on failed → usage\n    reading on start\n\
    \x20     | refusal_of(inv.chosen) ≠ none → usage\n      | else → going\n\
    flow outside → cli { start, failed }\n";

#[test]
fn flattened_and_filtered_step_guards_decide_cleanly() {
    use crate::{CanTake, Taken};

    let design = fixture::design(&[("a/x.fair", REFUSALS)]);
    let prover = Prover::profiling(&design.interpreted);
    let models: Vec<_> = design
        .model()
        .declared_by_design::<kind::Machine>()
        .filter_map(|machine| machine.model()?.ok())
        .collect();
    let [machine] = models.as_slice() else {
        panic!("one machine with a model: {models:?}");
    };
    let mut steps = 0;
    for step in machine.steps() {
        let decided = prover
            .decide(Goal::from(CanTake {
                step: Taken::Machine(step),
            }))
            .expect("can_take decides");
        let words = fair_base::Plainly(&decided.words()).to_string();
        assert_eq!(
            decided.decision(),
            Decision::Holds,
            "step failed: {words}\nprofile={:?}",
            decided.profile()
        );
        steps += 1;
    }
    assert_eq!(steps, 4, "each step of the machine is decided");
}

#[test]
fn sort_universe_never_causes_false_holds_in_can_take_or_still_meets() {
    use crate::{CanTake, StillMeets, Taken};

    // Counterexample 1a: deferred infinite-sort machine rule forces limit = 0, step requires
    // limit != 0 via effect rule; CanTake must NEVER return Holds.
    let can_take_src = "\
# fair
enum phase = idle | done
enum ev = go
record st { phase: phase, limit: int }
machine m over st.phase on ev initial idle terminal done otherwise refuse
  idle on go when limit ≥ 0 → done do bad
effect bad writes limit
  rule r_bad must then limit ≠ 0 ∧ limit' := limit
rule r_inv for m must then ∀ x ∈ int · limit = 0 ∨ x ≤ limit
";
    let d1 = fixture::design(&[("a/x.fair", can_take_src)]);
    let prover1 = Prover::over(&d1.interpreted);
    let m1 = d1
        .model()
        .declared_by_design::<kind::Machine>()
        .find_map(|m| m.model()?.ok())
        .expect("one machine");
    assert_eq!(m1.state_rules().count(), 1, "expected r_inv state rule");
    let mut checked_steps = 0usize;
    for step in m1.steps() {
        if step.planned_calls().is_none() {
            continue;
        }
        checked_steps += 1;
        let decided = prover1
            .decide(Goal::from(CanTake {
                step: Taken::Machine(step),
            }))
            .expect("can_take decides without error");
        assert_ne!(
            decided.decision(),
            Decision::Holds,
            "deferred infinite-sort rule must not falsely pass CanTake: {} (verdict={:?})",
            fair_base::Plainly(&decided.words()),
            decided.verdict
        );
    }
    assert_eq!(
        checked_steps, 1,
        "expected one transition calling effect bad"
    );

    // Counterexample 1b: open-write effect `x' = -1 ∨ (∀ k ∈ int · k ≤ 0)` forces x' = -1,
    // violating `type NonNeg = int where self ≥ 0`; StillMeets must NEVER return Holds.
    let still_meets_src = "\
# fair
type NonNeg = int where self ≥ 0
enum phase = idle | done
enum ev = go
record st { phase: phase, x: NonNeg }
machine m over st.phase on ev initial idle terminal done otherwise refuse
  idle on go → done do bad
effect bad writes x
  rule r_bad must then ¬ (∀ k ∈ int · k ≤ 0) ⇒ x' := -1
";
    let d2 = fixture::design(&[("a/x.fair", still_meets_src)]);
    let prover2 = Prover::over(&d2.interpreted);
    let m2 = d2
        .model()
        .declared_by_design::<kind::Machine>()
        .find_map(|m| m.model()?.ok())
        .expect("one machine");
    let refs: Vec<_> = m2.steps().flat_map(|s| s.refinements()).collect();
    assert!(!refs.is_empty(), "expected NonNeg refinement goal");
    for refinement in refs {
        let decided = prover2
            .decide(Goal::from(StillMeets { refinement }))
            .expect("still_meets decides without error");
        assert_ne!(
            decided.decision(),
            Decision::Holds,
            "infinite-sort disjunct in open-write effect must not falsely pass StillMeets: {}",
            fair_base::Plainly(&decided.words())
        );
    }
}

#[test]
fn a_rule_over_what_a_folder_states_of_its_own_function_is_given_to_no_other_folders_step() {
    use crate::{CanTake, Taken};

    let lamp = "\
# fair
enum lamp_at = off | lit
enum pressed = on_pressed
record lamp { at: lamp_at, times: int }
effect count_one writes times
  rule r_once_more must then times' := times + 1
machine lamp_switch over lamp.at on pressed initial off terminal lit
  off on on_pressed → lit do count_one
";
    let lines = "\
# fair
record line { n: int }
fn earlier(a: line, b: line) → bool
  rule r_passes_on must then result ⇒ (∀ c ∈ line · earlier(b, c) ⇒ earlier(a, c))
rule r_strict must then ∀ a, b ∈ line · ¬ (earlier(a, b) ∧ earlier(b, a))
";
    let design = fixture::design(&[("a/x.fair", lamp), ("b/y.fair", lines)]);
    let prover = Prover::over(&design.interpreted);
    let machine = (design.model().declared_by_design::<kind::Machine>())
        .find_map(|m| m.model()?.ok())
        .expect("one machine");
    assert_eq!(machine.state_rules().count(), 0, "it reads no other folder");
    let decided: Vec<Decision> = (machine.steps())
        .filter(|step| step.planned_calls().is_some())
        .map(|step| {
            let step = Taken::Machine(step);
            let decided = prover.decide(Goal::from(CanTake { step }));
            decided.expect("it decides without error").decision()
        })
        .collect();
    assert_eq!(decided, [Decision::Holds]);
}

#[test]
fn listed_collection_in_extremum_and_wide_quantifier_does_not_fault() {
    let text = "\
# fair
fn score(n: int) → int = n + 1
rule r_max_list must then ∀ a, b ∈ int · (max x ∈ [a, b] · score(x)) ≥ score(a)
rule r_wide_list must then ∀ a, b, c, d, e ∈ int · (∀ x, y ∈ [a, b, c, d, e] · score(x) + score(y) = x + y + 2)
";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    for rule in design.model().declared_by_design::<kind::Rule>() {
        let decided = prover
            .decide(Goal::from(Holds { rule }))
            .expect("rule decides without error");
        assert_ne!(
            decided.decision(),
            Decision::Faulted,
            "listed collection binder must not fault with unbound Local: {}",
            fair_base::Plainly(&decided.words())
        );
    }
}

#[test]
fn decided_reports_evidence_and_blocker_kinds() {
    use std::collections::BTreeMap;

    use crate::{BlockerKind, EvidenceKind, Meets, Ruling};

    let text = "\
# fair
type pos = int where self > 0
const k: int = 1
fn never(n: int) → pos
  | _ when k = 2 → 0
  | _ → 1
fn add_one(x: int) → int = x + 1
  rule r_gt must then result > x
fn label(x: int) → int = match x | ∈ pos → 1
fn check_open(x: int) → int = label(x)
  rule r_open must then result = 1
fn bad(x: int) → int = x - 1
  rule r_bad must then result > x
";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);

    let meets: Vec<_> = design
        .model()
        .obligations()
        .map(|obligation| {
            prover
                .decide(Goal::from(Meets { obligation }))
                .expect("obligation decides")
                .ruling()
        })
        .collect();
    assert!(
        meets.contains(&Ruling::Holds(EvidenceKind::Vacuous)),
        "contradicted branch must hold vacuously: {meets:?}"
    );
    assert!(
        meets.contains(&Ruling::Holds(EvidenceKind::Computed)),
        "constant branch must hold by computation: {meets:?}"
    );

    let rules: BTreeMap<String, _> = design
        .model()
        .declared_by_design::<kind::Rule>()
        .filter_map(|rule| {
            let name = rule.path().to_string();
            let under = rule.for_inputs()?;
            let decided = prover
                .decide(Goal::from(ForInputs::from(under)))
                .expect("rule decides");
            Some((name, decided))
        })
        .collect();

    let held = &rules["a.add_one.r_gt"];
    assert_eq!(held.decision(), Decision::Holds);
    assert_eq!(held.ruling(), Ruling::Holds(EvidenceKind::Proved));

    let undecided = &rules["a.check_open.r_open"];
    assert_eq!(undecided.decision(), Decision::Undecided);
    assert_eq!(
        undecided.ruling(),
        Ruling::Undecided(BlockerKind::Uncomputed)
    );

    let broken = &rules["a.bad.r_bad"];
    assert_eq!(broken.decision(), Decision::Breaks);
    assert_eq!(broken.ruling(), Ruling::Breaks);

    assert_eq!(EvidenceKind::Computed.to_string(), "computed");
    assert_eq!(EvidenceKind::Vacuous.to_string(), "vacuous");
    assert_eq!(EvidenceKind::Proved.to_string(), "proved");
    assert_eq!(BlockerKind::NoTactic.to_string(), "no_tactic");
    assert_eq!(BlockerKind::Uncomputed.to_string(), "uncomputed");
}

#[test]
fn guarded_timer_transitions_that_may_not_leave_do_not_count_as_progress() {
    let text = "# fair\nuse std.clock\n\
        enum phase = idle | impossible_guard | stay_arm | done\n\
        enum ev = go | tick via clock.timer { after = 1s }\n\
        record job { phase: phase, flag: bool }\n\
        machine m over job.phase on ev initial idle terminal done otherwise refuse\n\
        \x20\x20idle on go\n\
        \x20\x20\x20\x20| flag → impossible_guard\n\
        \x20\x20\x20\x20| else → stay_arm\n\
        \x20\x20impossible_guard on tick\n\
        \x20\x20\x20\x20| flag ∧ ¬ flag → done\n\
        \x20\x20stay_arm on tick\n\
        \x20\x20\x20\x20| flag → done\n\
        \x20\x20\x20\x20| else → stay\n\
        rule r_ends for m must when go then ◇≤ 5s · phase = done\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Breaks, "{words}");
    for expected in [
        "no transition on a timer's event is guaranteed to leave `a.phase.impossible_guard`",
        "no transition on a timer's event is guaranteed to leave `a.phase.stay_arm`",
    ] {
        assert!(words.contains(expected), "missing `{expected}` in: {words}");
    }
}

#[test]
fn exhaustive_guarded_timer_arms_still_count_as_progress() {
    let text = "# fair\nuse std.clock\n\
        enum phase = idle | waiting | done | alt_done\n\
        enum ev = go | tick via clock.timer { after = 1s }\n\
        record job { phase: phase, flag: bool }\n\
        machine m over job.phase on ev initial idle terminal done, alt_done otherwise refuse\n\
        \x20\x20idle on go → waiting\n\
        \x20\x20waiting on tick\n\
        \x20\x20\x20\x20| flag → done\n\
        \x20\x20\x20\x20| else → alt_done\n\
        rule r_ends for m must when go then ◇≤ 5s · phase ∈ { done, alt_done }\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Holds, "{words}");
}

#[test]
fn step_wait_entering_target_state_reports_step_instead_of_target_state() {
    let text = "# fair\nuse std.clock\nuse std.observed\n\
        enum phase = idle | working | done\n\
        enum ev = go | tick via clock.timer { after = 1s }\n\
        record job { phase: phase }\n\
        interface Peer\n\
        \x20\x20op notify()\n\
        component peer\n\
        \x20\x20via observed.outside\n\
        \x20\x20serves Peer\n\
        component node\n\
        \x20\x20var j: job\n\
        \x20\x20effect finish do Peer.notify\n\
        \x20\x20machine m over job.phase on ev initial idle terminal done otherwise refuse\n\
        \x20\x20\x20\x20idle on go → working\n\
        \x20\x20\x20\x20working on tick → done do finish\n\
        \x20\x20\x20\x20rule r_ends must when go then ◇≤ 5s · phase = done\n\
        flow node → peer { Peer.notify }\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");
    let prover = Prover::over(&design.interpreted);
    let decided = prover
        .decide(Goal::from(Holds { rule }))
        .expect("the rule rests on no error");
    let words = fair_base::Plainly(&decided.words()).to_string();
    assert_eq!(decided.decision(), Decision::Breaks, "{words}");
    assert_eq!(
        words,
        "a run of `a.node.m` the rule's occasion starts may not reach its target in time: \
         step `a.phase.working` on `a.ev.tick` → `a.phase.done` waits on `a.peer`, \
         which has no bound, and no limit caps the wait"
    );
}

#[test]
fn work_limit_override_traces_halted_search_and_decides_when_raised() {
    use std::num::NonZeroU64;

    use crate::{BlockerKind, ProverLimits, Ruling};

    let text = "# fair\n\
        fn add_one(x: int) → int = x + 1\n\
        \x20\x20rule r_gt must then result > x\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one rule");
    let under = rule.for_inputs().expect("inputs rule");

    let tight = ProverLimits::defaults().with_work_budget(NonZeroU64::new(1).expect("non-zero"));
    let prover = Prover::over(&design.interpreted).with_limits(tight);
    let undecided = prover
        .decide(Goal::from(ForInputs::from(under)))
        .expect("decides without design error");
    assert_eq!(
        undecided.ruling(),
        Ruling::Undecided(BlockerKind::Solver),
        "{:?}",
        undecided.ruling()
    );
    let explanation = fair_base::Plainly(
        &undecided
            .explanation()
            .expect("undecided goal has an explanation"),
    )
    .to_string();
    for needle in [
        "the limit on work of the boolean search",
        "pass=",
        "owing=",
        "work=",
        "theory eq=",
        "raise with --work-limit",
    ] {
        assert!(
            explanation.contains(needle),
            "missing `{needle}` in: {explanation}"
        );
    }

    let raised = ProverLimits::defaults();
    let decided = Prover::over(&design.interpreted)
        .with_limits(raised)
        .decide(Goal::from(ForInputs::from(under)))
        .expect("decides with default work budget");
    assert_eq!(decided.decision(), Decision::Holds);
}

#[test]
fn timeline_limit_override_traces_point_budget_and_decides_when_raised() {
    use std::num::NonZeroUsize;

    use crate::{BlockerKind, ProverLimits, Ruling};

    let text = "# fair\nuse std.clock\n\
        enum phase = idle | step1 | step2 | step3 | done\n\
        enum ev = go | tick via clock.timer { after = 1s }\n\
        record job { phase: phase }\n\
        machine m over job.phase on ev initial idle terminal done otherwise refuse\n\
        \x20\x20idle on go → step1\n\
        \x20\x20step1 on tick → step2\n\
        \x20\x20step2 on tick → step3\n\
        \x20\x20step3 on tick → done\n\
        rule r_ends for m must when go then ◇≤ 5s · phase = done\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = design
        .model()
        .declared_by_design::<kind::Rule>()
        .next()
        .expect("one progress rule");

    let tight =
        ProverLimits::defaults().with_timeline_points(NonZeroUsize::new(4).expect("non-zero"));
    let undecided = Prover::over(&design.interpreted)
        .with_limits(tight)
        .decide(Goal::from(Holds { rule }))
        .expect("decides without design error");
    assert_eq!(
        undecided.ruling(),
        Ruling::Undecided(BlockerKind::Timeline),
        "{:?}",
        undecided.ruling()
    );
    let explanation = fair_base::Plainly(
        &undecided
            .explanation()
            .expect("undecided timeline goal has an explanation"),
    )
    .to_string();
    assert!(
        explanation.contains(
            "the run's timeline passed its size budget (4/4 points; raise with --timeline-limit)"
        ),
        "{explanation}"
    );

    let raised =
        ProverLimits::defaults().with_timeline_points(NonZeroUsize::new(64).expect("non-zero"));
    let decided = Prover::profiling(&design.interpreted)
        .with_limits(raised)
        .decide(Goal::from(Holds { rule }))
        .expect("decides with raised timeline budget");
    assert_eq!(decided.decision(), Decision::Holds);
    assert!(decided.profile().expect("profile recorded").timeline_points > 4);
}

const VERIFIED_RETURN_FIXTURE: &str = "\
# fair
enum role = searching | mastering
enum source = internal | www
enum cmd_state = ready | done
enum ev = open_cmd

record req {
  source: source,
  priority: int?,
  throttled: bool,
  slave_ok: bool,
  calls_out: bool,
  needs_file: bool
}

record command {
  state: cmd_state,
  priority: (int where self ∈ 0 .. 1000),
  source: source,
  due: time,
  slave_ok: bool,
  calls_out: bool,
  opened_on_master: bool,
  needs_local_file: bool,
  throttled: bool,
  f10: int,
  f11: int,
  f12: int,
  f13: bool,
  f14: bool,
  f15: bool
} where (calls_out ∧ slave_ok ⇒ opened_on_master) ∧ (needs_local_file ⇒ calls_out)

record command_queue {
  commands: list[command],
  throttled_count: (int where self ≥ 0 ∧ self ≤ 100)
} where length(commands) ≥ throttled_count

fn pick_priority(r: req) → (int where self ∈ 0 .. 1000) = (
  match r.priority
    | @p when p ≠ none ∧ p ≥ 0 ∧ p ≤ 1000 → p
    | _ → (match r.throttled | true → 900 | false → 750)
)

fn eff_slave_ok(r: req, is_master: bool) → bool = (
  match r.calls_out ∧ ¬ is_master | true → false | false → r.slave_ok
)

fn eff_needs_file(r: req) → bool = r.needs_file ∧ r.calls_out

fn open_command(r: req, at: time, is_master: bool) → command = command {
  state = cmd_state.ready,
  priority = pick_priority(r),
  source = r.source,
  due = at,
  slave_ok = eff_slave_ok(r, is_master),
  calls_out = r.calls_out,
  opened_on_master = is_master,
  needs_local_file = eff_needs_file(r),
  throttled = r.throttled,
  f10 = pick_priority(r),
  f11 = 0,
  f12 = 1,
  f13 = r.throttled,
  f14 = is_master,
  f15 = r.calls_out
}

fn appended(q: command_queue, c: command) → command_queue = (
  match c.throttled
    | true → (
      match q.throttled_count < 100
        | true → command_queue {
          commands = q.commands ++ [c],
          throttled_count = q.throttled_count + 1
        }
        | false → q
    )
    | false → command_queue {
      commands = q.commands ++ [c],
      throttled_count = q.throttled_count
    }
)

component node
  var role_now: role
  var queue: command_queue
  var cur_req: req
  var stage: cmd_state

  effect enqueue writes queue
    rule r_enq must when stage = ready then queue' = appended(queue, open_command(cur_req, now, role_now = role.mastering))

  machine m over stage on ev initial ready terminal done otherwise stay
    ready on open_cmd → stay do enqueue
";

#[test]
fn verified_pure_function_return_refinements_prove_still_meets_in_little_work() {
    use crate::StillMeets;

    let design = fixture::design(&[("a/x.fair", VERIFIED_RETURN_FIXTURE)]);
    let machine = design
        .model()
        .declared_by_design::<kind::Machine>()
        .find_map(|m| m.model()?.ok())
        .expect("one machine");
    let step = machine
        .steps()
        .find(|s| !s.refinements().is_empty())
        .expect("enqueue step writes refined queue");
    let prover = Prover::profiling(&design.interpreted);
    let mut checked = 0;
    for refinement in step.refinements() {
        let decided = prover
            .decide(Goal::from(StillMeets { refinement }))
            .expect("decides without design error");
        assert_eq!(decided.decision(), Decision::Holds);
        let profile = decided.profile().expect("profile recorded");
        assert!(
            profile.total_work < 200_000,
            "expected tiny work with verified return refinements, got {}",
            profile.total_work
        );
        checked += 1;
    }
    assert!(
        checked >= 3,
        "expected queue and nested command StillMeets goals, checked {checked}"
    );
}

#[test]
fn stated_law_search_limit_reports_undecided_and_respects_the_budget_of_each_asking() {
    use std::num::NonZeroU64;

    use crate::{BlockerKind, ProverLimits, Ruling};

    let text = "# fair\n\
        pub fn probe(x: int) → int\n\
        \x20\x20rule r_probe must then result ≥ 0\n\
        rule r_law must then ∀ x ∈ int · probe(x) ≤ 10\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let law = design
        .model()
        .declared_by_design::<kind::Rule>()
        .find(|r| r.name().as_str() == "r_law")
        .expect("r_law");

    // The first share comes before the turns of `IN_FULL`.
    let turns = u64::try_from(super::IN_FULL.len()).expect("few turns") + 1;
    // The first is too small for the question to be built in the first share of it.
    for cap in [16_u64, 150_u64] {
        let tight =
            ProverLimits::defaults().with_work_budget(NonZeroU64::new(cap).expect("non-zero"));
        let decided = Prover::profiling(&design.interpreted)
            .with_limits(tight)
            .decide(Goal::from(Holds { rule: law }))
            .expect("decides without design error");
        assert_eq!(
            decided.ruling(),
            Ruling::Undecided(BlockerKind::Solver),
            "cap={cap}: exhausting work budget on a stated law must report Undecided, not silently Hold: {:?}",
            decided.ruling()
        );
        let profile = decided.profile().expect("profile recorded");
        assert!(
            profile.total_work > 0 && profile.total_work <= turns * cap,
            "cap={cap}: stated law must record non-zero work within the budget of each turn, spent {}",
            profile.total_work
        );
    }

    let full = Prover::over(&design.interpreted)
        .decide(Goal::from(Holds { rule: law }))
        .expect("decides with default work budget");
    assert_eq!(full.decision(), Decision::Holds);
}

#[test]
fn a_stated_law_whose_one_witness_breaks_a_contract_fits_up_to_a_size_alone() {
    use crate::verdict::{Concluded, Evidence, Fits, Verdict};
    use crate::{BlockerKind, EvidenceKind, Ruling};

    // Law not implied by `r_step` (since `x` may be negative), satisfied for all `x`
    // by a constant witness `step(x) = c ≥ 0`, whose constant witness violates `result ≥ x`.
    let text = "# fair\n\
        pub fn step(x: int) → int\n\
        \x20\x20rule r_step must then result ≥ x\n\
        rule r_nonneg must then ∀ x ∈ int · step(x) ≥ 0\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let law = design
        .model()
        .declared_by_design::<kind::Rule>()
        .find(|r| r.name().as_str() == "r_nonneg")
        .expect("r_nonneg");
    let decided = Prover::over(&design.interpreted)
        .decide(Goal::from(Holds { rule: law }))
        .expect("decides");
    assert_eq!(
        decided.ruling(),
        Ruling::Holds(EvidenceKind::StatedUndecided),
        "expected StatedUndecided, got {:?}",
        decided.ruling()
    );
    let Verdict::Concluded(Concluded::Holds(Evidence::Stated {
        fits: Fits::Undecided(blocker),
        ..
    })) = &decided.verdict
    else {
        panic!(
            "expected Evidence::Stated with blocker, got {:?}",
            decided.verdict
        );
    };
    assert_eq!(
        blocker.kind(),
        BlockerKind::UpTo,
        "other results meet both up to a size, not {:?}",
        blocker.kind()
    );
    let why = fair_base::Plainly(&blocker.reason()).to_string();
    assert!(
        why.contains("up to size 8") && why.contains("are not shown to meet together"),
        "{why}"
    );
}

#[test]
fn inconsistent_sibling_law_never_enters_said_by_even_under_tight_budget() {
    use std::num::NonZeroU64;

    use crate::ProverLimits;
    use crate::verdict::{Concluded, Evidence, Verdict};

    let text = "# fair\n\
        pub fn probe(x: int) → int\n\
        \x20\x20rule r_probe must then result ≥ 0\n\
        rule r_bad must then ∀ x ∈ int · probe(x) < 0\n\
        rule r_new must then ∀ x ∈ int · probe(x) ≤ 10\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let law = design
        .model()
        .declared_by_design::<kind::Rule>()
        .find(|r| r.name().as_str() == "r_new")
        .expect("r_new");

    for cap in [200_u64, 1_000, 5_000, 50_000] {
        let limits =
            ProverLimits::defaults().with_work_budget(NonZeroU64::new(cap).expect("non-zero"));
        let decided = Prover::over(&design.interpreted)
            .with_limits(limits)
            .decide(Goal::from(Holds { rule: law }))
            .expect("decides");
        if let Verdict::Concluded(Concluded::Holds(Evidence::Stated { said_by, .. })) =
            &decided.verdict
        {
            assert!(
                said_by.is_empty(),
                "cap={cap}: inconsistent sibling law r_bad must never enter said_by: {said_by:?}"
            );
        }
    }
}

#[test]
fn a_size_whose_values_pass_the_work_limit_is_not_taken_as_checked() {
    use std::num::NonZeroU64;

    use crate::{BlockerKind, ProverLimits, Ruling};

    let text = "# fair\n\
        rule r_longer must then ∀ xs, ys ∈ list[int] · length(xs ++ ys) ≥ length(ys)\n\
        \x20\x20via upto { size = 12 }\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = (design.model().declared_by_design::<kind::Rule>())
        .find(|rule| rule.name().as_str() == "r_longer")
        .expect("r_longer");
    let limits = ProverLimits::defaults().with_work_budget(NonZeroU64::new(40_000).expect("some"));
    let decided = Prover::over(&design.interpreted)
        .with_limits(limits)
        .decide(Goal::from(Holds { rule }))
        .expect("decides");
    assert_eq!(decided.ruling(), Ruling::Undecided(BlockerKind::UpTo));
}

/// A set of what a part reads, and of what its readers read, which one rule
/// relates: by `rule`, which stands under it, where `named` names that.
fn related_parts(rule: &str, named: &str) -> String {
    format!(
        "# fair\n\
        use std.graph\n\
        use std.sets\n\
        type node_id = text where length(self) = 8\n\
        record part {{ id: node_id }}\n\
        fn through(at: node_id, refs: set[graph.edge[node_id]]) → set[node_id] = graph.reach(refs, {{ at }})\n\
        fn readers(at: node_id, refs: set[graph.edge[node_id]]) → set[node_id] = graph.reach(\n\
        \x20\x20each e ∈ refs · graph.edge {{ from = e.to, to = e.from }},\n\
        \x20\x20{{ at }}\n\
        )\n\
        fn related(parts: set[part], at: node_id, refs: set[graph.edge[node_id]]) → set[node_id] = sets.union_all(\n\
        \x20\x20each p ∈ parts where p.id ∈ readers(at, refs) · through(p.id, refs)\n\
        )\n{rule}\
        rule r_reads must then (\n\
        \x20\x20∀ parts ∈ set[part] · ∀ p ∈ parts · ∀ at ∈ node_id · ∀ refs ∈ set[graph.edge[node_id]]\n\
        \x20\x20· p.id ∈ readers(at, refs) ⇒ through(p.id, refs) ⊆ related(parts, at, refs)\n\
        )\n{named}"
    )
}

#[test]
fn a_rule_is_decided_by_the_rules_it_names_in_less_work_than_by_each_body() {
    use std::num::NonZeroU64;

    use crate::ProverLimits;

    let decided = |rule: &str, named: &str| {
        let text = related_parts(rule, named);
        let design = fixture::design(&[("a/x.fair", text.as_str())]);
        let rule = (design.model().declared_by_design::<kind::Rule>())
            .find(|rule| rule.path().to_string().ends_with("r_reads"))
            .expect("the rule that relates them");
        let work = NonZeroU64::new(12_000).expect("some");
        let decided = Prover::over(&design.interpreted)
            .with_limits(ProverLimits::defaults().with_work_budget(work))
            .decide(Goal::from(Holds { rule }))
            .expect("decides");
        decided.decision()
    };
    let holds_each = "  rule holds_each must then (\n\
        \x20   ∀ p ∈ parts · p.id ∈ readers(at, refs) ⇒ through(p.id, refs) ⊆ result\n  )\n";
    assert_eq!(decided(holds_each, ""), Decision::Undecided);
    let named = "  via holds_by { rules = { related.holds_each } }\n";
    assert_eq!(decided(holds_each, named), Decision::Holds);
}

#[test]
fn a_recursive_call_that_matches_on_other_calls_is_read_at_built_values() {
    let text = "# fair\n\
        enum tree = leaf { n: int } | open | node { left: tree }\n\
        enum said = yes | no | waits\n\
        fn fits(a: tree, b: tree) → said\n\
        \x20\x20| open, _ → waits\n\
        \x20\x20| _, open → waits\n\
        \x20\x20| leaf { n = @x }, leaf { n = @y } → (match x = y | true → yes | false → no)\n\
        \x20\x20| node { left = @x }, node { left = @y } → fits(x, y)\n\
        \x20\x20| _, _ → no\n\
        fn apart(a: tree, b: tree) → said = (\n\
        \x20\x20match (fits(a, b), fits(b, a))\n\
        \x20\x20| (yes, _) → no\n\
        \x20\x20| (_, yes) → no\n\
        \x20\x20| _ → apart_by_form(a, b)\n\
        )\n\
        fn apart_by_form(a: tree, b: tree) → said\n\
        \x20\x20| open, _ → waits\n\
        \x20\x20| _, open → waits\n\
        \x20\x20| node { left = @x }, node { left = @y } → apart(x, y)\n\
        \x20\x20| _, _ → yes\n\
        rule r_apart must then (\n\
        \x20\x20∀ n, more ∈ int · more > 0 ⇒ (\n\
        \x20\x20\x20\x20apart(node { left = leaf { n } }, node { left = leaf { n = n + more } }) = yes\n\
        \x20\x20)\n\
        )\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let rule = (design.model().declared_by_design::<kind::Rule>())
        .find(|rule| rule.name().as_str() == "r_apart")
        .expect("r_apart");
    let decided = Prover::over(&design.interpreted)
        .decide(Goal::from(Holds { rule }))
        .expect("decides");
    assert_eq!(decided.decision(), Decision::Holds);
}

/// The named rule speaks of a recursive function, which each of these calls only through
/// a plain one that has a rule about its own other calls.
#[test]
fn a_named_rule_over_a_type_shows_what_is_said_through_a_plain_function() {
    let text = "# fair\n\
        use std.cost\n\
        fn split_at(chars: list[text], sep: text, held: text) → list[text]\n\
        \x20\x20| [], _, _ → [held]\n\
        \x20\x20| [@c, ...@rest], _, _ when c = sep → [held] ++ split_at(rest, sep, \"\")\n\
        \x20\x20| [@c, ...@rest], _, _ → split_at(rest, sep, held ++ c)\n\
        \x20\x20via cost.uses { n = 1 }\n\
        \x20\x20rule parts_two must then (\n\
        \x20\x20\x20\x20∀ more ∈ list[text]\n\
        \x20\x20\x20\x20· split_at(chars ++ [sep] ++ more, sep, held) = result ++ split_at(more, sep, \"\")\n\
        \x20\x20)\n\
        fn parts(raw: list[text], sep: text) → list[text] = split_at(raw, sep, \"\")\n\
        \x20\x20rule under_it must then (\n\
        \x20\x20\x20\x20∀ more ∈ list[text] · parts(raw ++ [sep] ++ more, sep) = result ++ parts(more, sep)\n\
        \x20\x20)\n\
        \x20\x20\x20\x20via holds_by { rules = { split_at.parts_two } }\n\
        rule alone must then (\n\
        \x20\x20∀ raw, more ∈ list[text]\n\
        \x20\x20· parts(raw ++ [\"/\"] ++ more, \"/\") = parts(raw, \"/\") ++ parts(more, \"/\")\n\
        )\n\
        \x20\x20via holds_by { rules = { split_at.parts_two } }\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let asked = (design.model().declared_by_design::<kind::Rule>())
        .filter(|rule| rule.name().as_str() != "parts_two");
    for rule in asked {
        let goal = match rule.for_inputs() {
            Some(under) => Goal::from(ForInputs::from(under)),
            None => Goal::from(Holds { rule }),
        };
        let decision = prover
            .decide(goal)
            .expect("each decides cleanly")
            .decision();
        assert_eq!(decision, Decision::Holds, "{}", rule.name().as_str());
    }
}

#[test]
fn counts_filters_and_images_of_one_set_compare_by_size() {
    let text = "# fair\n\
        record Item { file: text, kind: int }\n\
        rule r_filter must then (\n\
        \x20\x20∀ s ∈ set[Item] · length(each i ∈ s where i.kind > 3 · i) ≤ (count i ∈ s · i.kind > 0)\n)\n\
        rule r_image must then (\n\
        \x20\x20∀ s ∈ set[Item] · length(each i ∈ s where i.kind > 3 · i.file) ≤ (count i ∈ s · i.kind > 0)\n)\n\
        rule r_wide must then (\n\
        \x20\x20∀ s ∈ set[Item] · (count i ∈ s · i.kind > 0) ≤ length(each i ∈ s where i.kind > 3 · i)\n)\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let decisions: Vec<Decision> = (design.model().declared_by_design::<kind::Rule>())
        .map(|rule| prover.decide(Goal::from(Holds { rule })))
        .map(|decided| decided.expect("each decides cleanly").decision())
        .collect();
    assert_eq!(
        decisions,
        [Decision::Holds, Decision::Holds, Decision::Breaks]
    );
}

#[test]
fn what_holds_of_each_element_of_a_list_holds_of_the_list_made_of_it() {
    let text = "# fair\n\
        record Named { name: text, words: list[text] }\n\
        fn longer(held: list[list[text]]) → list[list[text]] = each one ∈ held · one ++ [\"x\"]\n\
        \x20\x20rule r_none_is_empty must then ∀ one ∈ result · one ≠ []\n\
        \x20\x20rule r_each_has_two must then ∀ one ∈ result · length(one) ≥ 2\n\
        fn worded(held: list[Named], name: text, word: text) → list[Named] = (\n\
        \x20\x20each one ∈ held\n\
        \x20\x20· match one.name = name | true → Named { ...one, words = one.words ++ [word] } | false → one\n\
        )\n\
        \x20\x20rule r_none_is_wordless must when (∀ one ∈ held · one.words ≠ []) then ∀ one ∈ result · one.words ≠ []\n\
        \x20\x20rule r_names_stay must then names(result) = names(held)\n\
        fn names(held: list[Named]) → list[text] = each one ∈ held · one.name\n\
        fn added(held: list[Named], name: text, word: text) → list[Named] = (\n\
        \x20\x20match name ∈ (each one ∈ held · one.name)\n\
        \x20\x20| false → held ++ [Named { name, words = [word] }]\n\
        \x20\x20| true → worded(held, name, word)\n\
        )\n\
        \x20\x20rule r_still_none_is_wordless must when (∀ one ∈ held · one.words ≠ []) then ∀ one ∈ result · one.words ≠ []\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let decided: Vec<(&str, Decision)> = (design.model().declared_by_design::<kind::Rule>())
        .map(|rule| {
            let under = rule.for_inputs().expect("each stands under a function");
            let decided = prover.decide(Goal::from(ForInputs::from(under)));
            let decision = decided.expect("each decides cleanly").decision();
            (rule.name().as_str(), decision)
        })
        .collect();
    assert_eq!(
        decided,
        [
            ("r_none_is_empty", Decision::Holds),
            ("r_each_has_two", Decision::Breaks),
            ("r_none_is_wordless", Decision::Holds),
            ("r_names_stay", Decision::Holds),
            ("r_still_none_is_wordless", Decision::Holds),
        ]
    );
}

#[test]
fn a_list_behind_written_elements_keeps_the_places_a_match_reads_it_at() {
    let text = "# fair\n\
        fn put(one: int, rest: list[int]) → list[int]\n\
        \x20\x20| @a, [@b, ...@more] when a > 0 ∧ b > 0 → [a + b] ++ more\n\
        \x20\x20| _, _ → [one] ++ rest\n\
        rule r_picked must then (\n\
        \x20\x20∀ b ∈ bool · ∀ r, more ∈ list[int]\n\
        \x20\x20· (match b | true → [2] ++ more | false → [1] ++ r) = [1] ++ more ⇒ r = more\n\
        )\n\
        rule r_put must then (\n\
        \x20\x20∀ one ∈ int · ∀ rest, more ∈ list[int] · put(one, rest) = [one] ++ more ⇒ rest = more\n\
        )\n\
        rule r_put_two must then (\n\
        \x20\x20∀ one ∈ int · ∀ rest, more ∈ list[int] · put(one, rest) = [one + 1] ++ more ⇒ rest = more\n\
        )\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let decisions: Vec<Decision> = (design.model().declared_by_design::<kind::Rule>())
        .map(|rule| prover.decide(Goal::from(Holds { rule })))
        .map(|decided| decided.expect("each decides cleanly").decision())
        .collect();
    assert_eq!(
        decisions,
        [Decision::Holds, Decision::Holds, Decision::Breaks]
    );
}

#[test]
fn a_function_is_read_by_name_for_its_own_calls_and_not_for_a_rule_that_calls_its_caller() {
    let text = "# fair\n\
        record File { nodes: list[int] }\n\
        fn put(one: int, rest: list[int]) → list[int]\n\
        \x20\x20| @a, [@b, ...@more] when a > 0 ∧ b > 0 → [a + b] ++ more\n\
        \x20\x20| _, _ → [one] ++ rest\n\
        \x20\x20rule r_stays_joined must when joined(rest) = rest then joined(result) = result\n\
        fn joined(all: list[int]) → list[int]\n\
        \x20\x20| [] → []\n\
        \x20\x20| [@one, ...@rest] → put(one, joined(rest))\n\
        fn lists_of(files: list[File]) → list[list[int]] = each one ∈ files · one.nodes\n\
        \x20\x20rule r_adds_its_list must then ∀ next ∈ File · lists_of(files ++ [next]) = result ++ [next.nodes]\n\
        fn nodes_of(files: list[File]) → list[int] = flatten(lists_of(files))\n\
        \x20\x20rule r_adds_its_nodes must then (\n\
        \x20\x20\x20\x20∀ next ∈ File · nodes_of(files ++ [next]) = result ++ next.nodes\n\
        \x20\x20)\n\
        \x20\x20\x20\x20via holds_by { rules = { lists_of.r_adds_its_list } }\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    for rule in design.model().declared_by_design::<kind::Rule>() {
        let under = rule.for_inputs().expect("each stands under a function");
        let decided = prover.decide(Goal::from(ForInputs::from(under)));
        let decision = decided.expect("each decides cleanly").decision();
        assert_eq!(decision, Decision::Holds, "{}", rule.name().as_str());
    }
}

#[test]
fn the_calls_a_body_makes_of_itself_are_the_calls_of_the_rule_under_it() {
    let text = "# fair\n\
        fn put(one: text, rest: list[text]) → list[text] = [one] ++ rest\n\
        fn joined(all: list[text]) → list[text]\n\
        \x20\x20| [] → []\n\
        \x20\x20| [@one, ...@rest] → put(one, joined(rest))\n\
        \x20\x20rule r_one_more_is_put must when result = all then (\n\
        \x20\x20\x20\x20∀ a ∈ text · joined([a] ++ all) = put(a, all)\n\
        \x20\x20)\n\
        fn merged(one: int, rest: list[int]) → list[int]\n\
        \x20\x20| @a, [@b, ...@more] when a > 0 ∧ b > 0 → [a + b] ++ more\n\
        \x20\x20| _, _ → [one] ++ rest\n\
        fn merges(all: list[int]) → list[int]\n\
        \x20\x20| [] → []\n\
        \x20\x20| [@one, ...@rest] → merged(one, merges(rest))\n\
        \x20\x20rule r_rest_is_merged must when result = all then (\n\
        \x20\x20\x20\x20match all | [] → true | [_, ...@more] → merges(more) = more\n\
        \x20\x20)\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    for rule in design.model().declared_by_design::<kind::Rule>() {
        let under = rule.for_inputs().expect("each stands under a function");
        let decided = prover.decide(Goal::from(ForInputs::from(under)));
        let decision = decided.expect("each decides cleanly").decision();
        assert_eq!(decision, Decision::Holds, "{}", rule.name().as_str());
    }
}

#[test]
fn a_part_of_a_joined_list_is_a_joined_list() {
    let text = "# fair\n\
        fn merged(one: int, rest: list[int]) → list[int]\n\
        \x20\x20| @a, [@b, ...@more] when a > 0 ∧ b > 0 → [a + b] ++ more\n\
        \x20\x20| _, _ → [one] ++ rest\n\
        fn merges(all: list[int]) → list[int]\n\
        \x20\x20| [] → []\n\
        \x20\x20| [@one, ...@rest] → merged(one, merges(rest))\n\
        rule r_one_more must then (\n\
        \x20\x20∀ a ∈ int · ∀ all ∈ list[int] · merges([a] ++ all) = merged(a, merges(all))\n\
        )\n\
        rule r_one_more_is_kept must then (\n\
        \x20\x20∀ a ∈ int · ∀ all ∈ list[int] · merges(all) = all ⇒ merges([a] ++ all) = [a] ++ all\n\
        )\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let decisions: Vec<Decision> = (design.model().declared_by_design::<kind::Rule>())
        .map(|rule| prover.decide(Goal::from(Holds { rule })))
        .map(|decided| decided.expect("each decides cleanly").decision())
        .collect();
    assert_eq!(decisions, [Decision::Holds, Decision::Breaks]);
}

#[test]
fn a_correction_of_a_computed_value_stated_before_does_not_count_again() {
    let text = "# fair\n\
        fn put(one: text, rest: list[text]) → list[text]\n\
        \x20\x20| @a, [@b, ...@more] when a ≠ \"\" ∧ b ≠ \"\" → [a ++ b] ++ more\n\
        \x20\x20| _, _ → [one] ++ rest\n\
        \x20\x20rule r_stays_joined must when joined(rest) = rest then joined(result) = result\n\
        fn joined(all: list[text]) → list[text]\n\
        \x20\x20| [] → []\n\
        \x20\x20| [@one, ...@rest] → put(one, joined(rest))\n";
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let mut rules = design.model().declared_by_design::<kind::Rule>();
    let under = rules.next().and_then(|rule| rule.for_inputs());
    let goal = ForInputs::from(under.expect("the rule stands under `put`"));
    let decided = prover.decide(Goal::from(goal));
    let decision = decided.expect("it decides cleanly").decision();
    assert_eq!(decision, Decision::Holds);
}

#[test]
fn a_function_gives_of_two_joined_lists_what_it_gives_of_each() {
    let text = "# fair\n\
        fn twice(all: list[int]) → list[int]\n\
        \x20\x20| [] → []\n\
        \x20\x20| [@one, ...@rest] → [one, one] ++ twice(rest)\n\
        \x20\x20rule r_each_part must then ∀ more ∈ list[int] · twice(all ++ more) = result ++ twice(more)\n";
    assert_each_holds(text);
}

#[test]
fn an_element_put_at_the_end_is_followed_through_a_function_that_calls_itself() {
    let text = "# fair\n\
        fn total(all: list[int], held: int) → int\n\
        \x20\x20| [], _ → held\n\
        \x20\x20| [@one, ...@rest], _ → total(rest, held + one)\n\
        \x20\x20rule r_one_more must then ∀ m ∈ int · total(all ++ [m], held) = result + m\n\
        fn kept(all: list[int]) → list[int]\n\
        \x20\x20| [] → []\n\
        \x20\x20| [@one, ...@rest] → [one] ++ kept(rest)\n\
        \x20\x20rule r_last_is_kept must then ∀ m ∈ int · kept(all ++ [m]) = result ++ [m]\n";
    assert_each_holds(text);
}

/// Whether the rule `named` of `text`, which stands under a function, holds as its
/// parts tell in short turns. None where they do not.
fn told_by_parts(text: &str, named: &str) -> Option<bool> {
    use super::{Turns, Way};
    use crate::verdict::Concluded;

    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let mut rules = design.model().declared_by_design::<kind::Rule>();
    let rule = rules.find(|rule| rule.name().as_str() == named);
    let under = rule.and_then(|rule| rule.for_inputs()).expect("one rule");
    let goal = Goal::from(ForInputs::from(under));
    let work = prover.limits.work_budget();
    let mut parts = prover.parts(&goal);
    let said = prover.by_parts((&goal, work), &mut parts, Way::Read(Turns::Short));
    let said = said.expect("the goal rests on no error")?;
    Some(matches!(said, Concluded::Holds(_)))
}

#[test]
fn a_rule_holds_by_parts_only_where_no_case_and_no_input_beside_them_breaks_it() {
    // What the last case gives is no 0 only because the first case is not taken there.
    let marked = |given: [&str; 4]| {
        let [none, up, large, down] = given;
        let text = format!(
            "# fair\n\
            fn mark(n: int, up: bool) → int\n\
            \x20\x20| 0, _ → {none}\n\
            \x20\x20| _, true → {up}\n\
            \x20\x20| _, _ when n > 9 → {large}\n\
            \x20\x20| _, false → {down}\n\
            \x20\x20rule r_some must then result ≠ 0\n"
        );
        told_by_parts(&text, "r_some")
    };
    let each = ["1", "2", "3", "n"];
    assert_eq!(marked(each), Some(true));
    for breaks in 0..4 {
        let mut given = each;
        given[breaks] = "0";
        assert_eq!(marked(given), Some(false), "the case at {breaks}");
    }
    // No case takes a full box of green, so what it gives is any value.
    let text = "# fair\n\
        enum hue = red | green | blue\n\
        \x20\x20subset warm = red | blue\n\
        enum box[T] = empty | full { v: T }\n\
        fn f(x: box[hue]) → int = (match x | ∈ box[hue.warm] → 1 | empty → 2)\n\
        \x20\x20rule r_above must then result > 0\n";
    assert_eq!(told_by_parts(text, "r_above"), None);
}

#[test]
fn a_part_is_asked_by_the_rules_the_rule_names_and_by_induction() {
    let text = "# fair\n\
        fn tally(xs: list[int]) → int\n\
        \x20\x20| [] → 0\n\
        \x20\x20| [_, ...@rest] → tally(rest) + 1\n\
        \x20\x20rule never_below must then result ≥ 0\n\
        fn tallied(xs: list[int], all: bool) → int\n\
        \x20\x20| _, true → tally(xs)\n\
        \x20\x20| _, false → 1\n\
        \x20\x20rule still_never_below must then result ≥ 0\n";
    let named = format!("{text}    via holds_by {{ rules = {{ tally.never_below }} }}\n");
    assert_eq!(told_by_parts(text, "never_below"), Some(true));
    assert_eq!(told_by_parts(text, "still_never_below"), None);
    assert_eq!(told_by_parts(&named, "still_never_below"), Some(true));
}

#[test]
fn custom_ends_within_function_bounds_a_wait_and_takes_least_with_clock_limit() {
    let base = "# fair\nuse std.clock\n\
        record sla { cap: duration }\n\
        \x20\x20via attr { on = { `op`, `effect`, `flow` } }\n\
        fn sla_cap(n: KIND[`op` ∪ `effect`], f: KIND[`flow`]?) → duration? = (\n\
        \x20\x20match attr_of(n, sla) | none → none | @s → s.cap\n\
        )\n\
        \x20\x20via ends_within\n\
        enum phase = idle | done\n\
        enum ev = go\n\
        record job { phase: phase }\n\
        interface Backend\n\
        \x20\x20op Fetch(int) → int\n\
        \x20\x20\x20\x20via sla { cap = 2s }\n";
    let rest = "component backend\n\
        component client\n\
        \x20\x20var j: job\n\
        \x20\x20machine m over j.phase on ev initial idle terminal done otherwise refuse\n\
        \x20\x20\x20\x20idle on go → done do Backend.Fetch(1)\n\
        flow client → backend { Backend.Fetch }\n";

    let check = |extra_attr: &str, bound: &str| {
        let text = format!(
            "{base}{extra_attr}{rest}rule r_wait for client.m must when go then ◇≤ {bound} · j.phase = done\n"
        );
        let design = fixture::design(&[("a/x.fair", &text)]);
        let rule = design
            .model()
            .declared_by_design::<kind::Rule>()
            .next()
            .expect("one progress rule");
        Prover::over(&design.interpreted)
            .decide(Goal::from(Holds { rule }))
            .expect("decides cleanly")
            .decision()
    };

    assert_eq!(check("", "3s"), Decision::Holds);
    assert_eq!(check("", "1s"), Decision::Breaks);
    assert_eq!(
        check("    via clock.limit { most = 5s }\n", "3s"),
        Decision::Holds
    );
}

/// That each rule of the design `text`, all of which stand under functions, holds.
fn assert_each_holds(text: &str) {
    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    for rule in design.model().declared_by_design::<kind::Rule>() {
        let under = rule.for_inputs().expect("each stands under a function");
        let decided = prover.decide(Goal::from(ForInputs::from(under)));
        let decision = decided.expect("each decides cleanly").decision();
        assert_eq!(decision, Decision::Holds, "{}", rule.name().as_str());
    }
}

fn decide_first_lone_can_take(text: &str) -> (crate::Ruling, String) {
    use crate::{CanTake, Taken};

    let design = fixture::design(&[("a/x.fair", text)]);
    let prover = Prover::over(&design.interpreted);
    let step = design
        .model()
        .lone_steps()
        .find(fair_sema::model::lone::Lone::is_first)
        .expect("one lone step");
    let decided = prover
        .decide(Goal::from(CanTake {
            step: Taken::Lone(step),
        }))
        .expect("can_take decides");
    let words = fair_base::Plainly(&decided.words()).to_string();
    (decided.ruling(), words)
}

#[test]
fn lone_call_skips_state_search_only_when_only_types_are_asked() {
    use crate::{CanGive, EvidenceKind, Ruling};

    // Plain writing op: skips can_be_called and as_a_whole, holds as Proved (not Unstated).
    let (ruling, words) = decide_first_lone_can_take(
        "# fair\n\
         type pos = int where self > 0\n\
         record box { n: pos }\n\
         \x20\x20op set(self, x: pos) writes self\n\
         \x20\x20\x20\x20rule r_set must then self.n' := x\n",
    );
    assert_eq!(
        ruling,
        Ruling::Holds(EvidenceKind::Proved),
        "expected Proved (not Unstated), got {ruling:?}: {words}"
    );

    // 1. Named empty type and inline empty parameter type break on CanGive::of_refined.
    for (label, text) in [
        (
            "named empty type",
            "# fair\n\
             type empty = int where self > 0 ∧ self < 0\n\
             record box { n: int }\n\
             \x20\x20op set(self, x: empty) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := x\n",
        ),
        (
            "inline empty param",
            "# fair\n\
             record box { n: int }\n\
             \x20\x20op set(self, x: (int where self > 0 ∧ self < 0)) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := x\n",
        ),
    ] {
        let design = fixture::design(&[("a/x.fair", text)]);
        let prover = Prover::over(&design.interpreted);
        let breaks = design.model().declared_refinements().any(|refined| {
            prover
                .decide(Goal::from(CanGive::of_refined(refined)))
                .is_ok_and(|d| d.decision() == Decision::Breaks)
        });
        assert!(breaks, "{label}: expected CanGive::of_refined to break");
    }

    // 3. An op whose condition no state meets.
    let (ruling, words) = decide_first_lone_can_take(
        "# fair\n\
         record box { n: int }\n\
         \x20\x20op bump(self) writes self\n\
         \x20\x20\x20\x20rule r_bump must then self.n > 0 ∧ self.n < 0 ∧ self.n' := self.n + 1\n",
    );
    assert_eq!(ruling, Ruling::Breaks, "unmet condition: {words}");

    // 4. An op whose rules contradict each other: still told of by both rule names.
    let (ruling, words) = decide_first_lone_can_take(
        "# fair\n\
         record box { n: int }\n\
         \x20\x20op set(self) writes self\n\
         \x20\x20\x20\x20rule r_one must then self.n' := 1\n\
         \x20\x20\x20\x20rule r_neg must then self.n' < 0\n",
    );
    assert_eq!(ruling, Ruling::Breaks, "contradicting rules: {words}");
    assert!(
        words.contains("r_one") && words.contains("r_neg"),
        "contradicting rules must be named: {words}"
    );

    // 5. An effect on a var whose state rules leave no state.
    let (ruling, words) = decide_first_lone_can_take(
        "# fair\n\
         var n: int\n\
         rule r_pos must then n > 0\n\
         rule r_neg must then n < 0\n\
         effect bump writes n\n\
         \x20\x20rule r_bump must then n' := n + 1\n",
    );
    assert_eq!(ruling, Ruling::Breaks, "clashing var rules: {words}");
    assert!(
        words.contains("r_pos") && words.contains("r_neg"),
        "clashing var rules must be named: {words}"
    );
}

#[test]
fn lone_call_checks_generic_instantiations_for_empty_invariants() {
    use crate::Ruling;

    for (label, text) in [
        (
            "generic wrapper of empty inline type",
            "# fair\n\
             record wrap[T] { val: T }\n\
             record box { n: int }\n\
             \x20\x20op set(self, w: wrap[(int where self > 0 ∧ self < 0)]) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := self.n\n",
        ),
        (
            "generic record invariant depending on type param",
            "# fair\n\
             record pair[T] { a: T, b: T } where a ≠ b\n\
             record box { n: int }\n\
             \x20\x20op set(self, p: pair[(int where self = 0)]) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := self.n\n",
        ),
        (
            "enum variant holding generic record with T-dependent invariant",
            "# fair\n\
             record pair[T] { a: T, b: T } where a ≠ b\n\
             enum only = one { p: pair[(int where self = 0)] }\n\
             record box { n: int }\n\
             \x20\x20op set(self, e: only) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := self.n\n",
        ),
        (
            "opaque record holding generic record with T-dependent invariant",
            "# fair\n\
             record pair[T] { a: T, b: T } where a ≠ b\n\
             opaque record hidden { p: pair[(int where self = 0)] }\n\
             record box { n: int }\n\
             \x20\x20op set(self, h: hidden) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := self.n\n",
        ),
        (
            "union arms each holding generic record with T-dependent invariant",
            "# fair\n\
             record pair[T] { a: T, b: T } where a ≠ b\n\
             record box { n: int }\n\
             \x20\x20op set(self, u: pair[(int where self = 0)] ∪ pair[(int where self = 1)]) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := self.n\n",
        ),
        (
            "record spreading generic record with T-dependent invariant",
            "# fair\n\
             record pair[T] { a: T, b: T } where a ≠ b\n\
             record child { ...pair[(int where self = 0)] }\n\
             record box { n: int }\n\
             \x20\x20op set(self, c: child) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := self.n\n",
        ),
        (
            "generic refined type alias instantiated with empty element type",
            "# fair\n\
             type non_empty[T] = list[T] where self ≠ []\n\
             record box { n: int }\n\
             \x20\x20op set(self, xs: non_empty[(int where self > 0 ∧ self < 0)]) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := self.n\n",
        ),
    ] {
        let (ruling, words) = decide_first_lone_can_take(text);
        assert_eq!(ruling, Ruling::Breaks, "{label}: {words}");
    }
}

#[test]
fn lone_call_checks_shared_state_and_free_const_refinements() {
    use crate::{CanGive, CanTake, EvidenceKind, Ruling, Taken};

    // Two distinct refinements reading state or a shared free const stay checked in CanTake.
    for (label, text) in [
        (
            "two params clashing through state var",
            "# fair\n\
             var v: int\n\
             effect set(a: (int where v > 0), b: (int where v < 0)) writes v\n\
             \x20\x20rule r_set must then v' := a + b\n",
        ),
        (
            "two params clashing through free const",
            "# fair\n\
             const c: int ∈ int\n\
             record box { n: int }\n\
             \x20\x20op set(self, a: (int where c > 0), b: (int where c < 0)) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := a + b\n",
        ),
    ] {
        let (ruling, words) = decide_first_lone_can_take(text);
        assert_eq!(ruling, Ruling::Breaks, "{label}: {words}");
    }

    // Two parameters of one refined type reading a free const are let through
    // (one refinement cannot conflict with itself).
    {
        let design = fixture::design(&[(
            "a/x.fair",
            "# fair\n\
             const c: int ∈ int\n\
             type above_c = int where self > c\n\
             record box { n: int }\n\
             \x20\x20op set(self, a: above_c, b: above_c) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := a + b\n",
        )]);
        let step = design
            .model()
            .lone_steps()
            .find(fair_sema::model::lone::Lone::is_first)
            .expect("one lone step");
        assert!(
            step.types_checked_alone(),
            "two params of one refined type reading a free const should skip can_be_called"
        );
        let prover = Prover::over(&design.interpreted);
        let decided = prover
            .decide(Goal::from(CanTake {
                step: Taken::Lone(step),
            }))
            .expect("can_take decides");
        assert_eq!(
            decided.ruling(),
            Ruling::Holds(EvidenceKind::Proved),
            "two params of one refined type reading a free const should hold"
        );
    }

    // A single parameter whose refinement over a free const has no value breaks on CanGive::of_refined.
    {
        let design = fixture::design(&[(
            "a/x.fair",
            "# fair\n\
             const c: int ∈ int\n\
             record box { n: int }\n\
             \x20\x20op set(self, x: (int where self > c ∧ self < c)) writes self\n\
             \x20\x20\x20\x20rule r_set must then self.n' := x\n",
        )]);
        let prover = Prover::over(&design.interpreted);
        let breaks = design.model().declared_refinements().any(|refined| {
            prover
                .decide(Goal::from(CanGive::of_refined(refined)))
                .is_ok_and(|d| d.decision() == Decision::Breaks)
        });
        assert!(
            breaks,
            "empty inline param reading a free const must break on CanGive::of_refined"
        );
    }
}

fn decide_callable_contract(src: &str, name: &str) -> (crate::Ruling, String) {
    use crate::CanGive;
    use fair_sema::model::declared::kind;
    let design = fixture::design(&[("a/x.fair", src)]);
    let prover = Prover::over(&design.interpreted);
    let of = design
        .model()
        .declared_by_design::<kind::CallableDecl>()
        .find(|c| c.name().as_str() == name)
        .unwrap_or_else(|| panic!("callable {name} not found"));
    let decided = prover
        .decide(Goal::from(CanGive::all(of)))
        .expect("decides");
    let words = fair_base::Plainly(&decided.words()).to_string();
    (decided.ruling(), words)
}

#[test]
fn read_off_forms_settle_contracts_without_guessing() {
    use crate::{EvidenceKind, Ruling};
    let holds_cases = [
        (
            "t_law_term",
            "# fair\n\
             record Term { id: int, is_a_law: bool, states_a_law: bool } where is_a_law ⇒ states_a_law\n\
             fn t_law_term(body: Term, n: int) → Term ∈ Term where (match n = 0 | true → self = body | false → self.is_a_law ∧ self.states_a_law)\n",
        ),
        (
            "up_to",
            "# fair\n\
             type Count32 = int where self ≥ 0 ∧ self ≤ 4294967295\n\
             enum FileSet = std_set | design_set\n\
             record FileId { set: FileSet, index: Count32 }\n\
             record Span { file: FileId, start: Count32, end: Count32 } where start ≤ end\n\
             fn up_to(line: Span, said: Span) → Span ∈ Span where (self.file = line.file ∧ self.start = line.start ∧ self.end = (match (said.start < line.start, said.start > line.end) | (true, _) → line.start | (_, true) → line.end | _ → said.start))\n",
        ),
        (
            "codes_refused",
            "# fair\n\
             use std.sets\n\
             enum Refused = r0 | r1 | r2 | r3 | r4 | r5 | r6 | r7 | r8 | r9 | r10 | r11 | r12 | r13 | r14 | r15 | r16 | r17 | r18 | r19 | r20 | r21 | r22 | r23 | r24\n\
             record CodesVariant { code: text, severity: int?, graded: bool }\n\
             fn at_fault(variants: list[CodesVariant], why: Refused) → bool = (match why | Refused.r21 → (∃ v ∈ variants · v.severity ≠ none ⇔ v.graded) | Refused.r22 → ¬ sets.distinct(each v ∈ variants · v.code) | _ → false)\n\
             fn taken(variants: list[CodesVariant]) → bool = ∀ why ∈ Refused · ¬ at_fault(variants, why)\n\
             fn codes_refused(variants: list[CodesVariant]) → Refused? ∈ Refused? where (match self | none → taken(variants) | @why → at_fault(variants, why))\n",
        ),
        (
            "choice_refused",
            "# fair\n\
             enum Refused = r0 | r1 | r2 | r3 | r4 | r5 | r6 | r7 | r8 | r9 | r10 | r11 | r12 | r13\n\
             record ChoiceAsked { store: bool, shape: bool, sealed: bool, generic: bool }\n\
             enum Holds = nothing | one_value | other\n\
             record ChoiceVariant { name: text, holds: Holds, arm: bool }\n\
             fn choice_at_fault(asked: ChoiceAsked, variants: list[ChoiceVariant], why: Refused) → bool = (match why | Refused.r5 → asked.generic | Refused.r2 → ¬ asked.store ∨ ¬ asked.shape ∨ (∃ v ∈ variants · ¬ v.arm) | Refused.r6 → (∃ v ∈ variants · v.holds ≠ Holds.one_value ∧ ¬ (asked.sealed ∧ v.holds = Holds.nothing)) | _ → false)\n\
             fn choice_is_taken(asked: ChoiceAsked, variants: list[ChoiceVariant]) → bool = ∀ why ∈ Refused · ¬ choice_at_fault(asked, variants, why)\n\
             fn choice_refused(asked: ChoiceAsked, variants: list[ChoiceVariant]) → Refused? ∈ Refused? where (match self | none → choice_is_taken(asked, variants) | @why → choice_at_fault(asked, variants, why))\n",
        ),
        (
            "value_in",
            "# fair\n\
             enum Sort = bool_sort | int_sort | rational_sort | time_sort | char_sort | finite { size: (int where self ≥ 1) } | opaque_values | set_of | seq_of | map_of\n\
             enum Value = truth { holds: bool } | number { n: ratio } | finite { place: int } | opaque_token { token: int } | char { written: text } | members { each_once: set[Value] } | elements { in_order: list[Value] } | entries { held: list[(Value, Value)] } | data { variant: int, fields: list[Value] }\n\
             fn takes(sort: Sort, value: Value) → bool = (match (sort, value) | (Sort.bool_sort, Value.truth) → true | (Sort.int_sort, Value.number { @n }) → n ∈ int | (Sort.rational_sort, Value.number) → true | (Sort.time_sort, Value.number) → true | (Sort.char_sort, Value.char) → true | (Sort.finite { @size }, Value.finite { @place }) → place ∈ 0 .. size - 1 | (Sort.opaque_values, { Value.opaque_token, Value.data }) → true | (Sort.set_of, Value.members) → true | (Sort.seq_of, Value.elements) → true | (Sort.map_of, Value.entries) → true | _ → false)\n\
             record Term { id: int, sort: Sort }\n\
             fn value_in(t: Term) → Value ∈ Value where takes(t.sort, self)\n",
        ),
        (
            "codes_in_turn",
            "# fair\n\
             fn codes_in_turn(lines: list[text]) → list[text] ∈ list[text] where (length(self) = length(lines) ∧ (∀ line ∈ text · line ∈ self ⇔ line ∈ lines))\n",
        ),
        (
            "opened_at",
            "# fair\n\
             type OpaqueId\n\
             type NonEmpty = text where self ≠ \"\"\n\
             record OpenedAt { head: OpaqueId, tracked: set[NonEmpty] }\n\
             fn opened_at(x: int) → OpenedAt ∈ OpenedAt\n",
        ),
    ];
    for (name, src) in holds_cases {
        let (ruling, words) = decide_callable_contract(src, name);
        assert_eq!(
            ruling,
            Ruling::Holds(EvidenceKind::Proved),
            "{name}: expected Proved, got {ruling:?}: {words}"
        );
    }
}

#[test]
fn unsatisfiable_read_off_forms_break_and_open_asks_met_by() {
    use crate::{BlockerKind, Ruling};
    let breaks_cases = [
        (
            "one_of_two",
            "# fair\n\
             fn f(a: int, b: int) → int ∈ int where (self = a ∨ self = b) ∧ self > a ∧ self > b\n",
        ),
        (
            "variant_iff_cond",
            "# fair\n\
             fn f(c: bool, x: int) → int? ∈ int? where (match self | none → c | @w → w > x ∧ w < x)\n",
        ),
        (
            "member_of_empty_set",
            "# fair\n\
             fn f(s: set[int]) → int ∈ int where self ∈ s\n",
        ),
        (
            "nonempty_subset",
            "# fair\n\
             fn f(s: set[int]) → set[int] ∈ set[int] where self ⊆ s ∧ self ≠ {}\n",
        ),
        (
            "text_contains_impossible",
            "# fair\n\
             use std.strings\n\
             fn f(t: text) → text ∈ text where strings.contains(self, t) ∧ self = \"\"\n",
        ),
        (
            "differs_from_empty_with_zero_len",
            "# fair\n\
             fn f(x: int) → text ∈ text where self ≠ \"\" ∧ length(self) = 0\n",
        ),
        (
            "comparison_with_inverted_ends",
            "# fair\n\
             fn f(n: int, m: int) → int ∈ int where self ≥ n ∧ self ≤ m\n",
        ),
    ];
    for (label, src) in breaks_cases {
        let (ruling, words) = decide_callable_contract(src, "f");
        assert_eq!(
            ruling,
            Ruling::Breaks,
            "{label}: expected Breaks, got {ruling:?}: {words}"
        );
    }

    // A satisfiable contract whose answer is not stated is undecided and asks for `via met_by`.
    let (ruling, words) = decide_callable_contract(
        "# fair\n\
         fn f(x: ratio, y: ratio) → ratio ∈ ratio where x < y ⇒ (x < self ∧ self < y)\n",
        "f",
    );
    assert_eq!(
        ruling,
        Ruling::Undecided(BlockerKind::NoAnswer),
        "midpoint: got {ruling:?}: {words}"
    );
    assert!(
        words.contains("the contract does not say its answer"),
        "midpoint: {words}"
    );
    assert!(
        words.contains("via met_by { answer = … }"),
        "midpoint: {words}"
    );
}
