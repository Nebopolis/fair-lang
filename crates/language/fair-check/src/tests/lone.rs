//! The steps no machine takes: what a call that no step makes, or an op served
//! by the rules on it alone, says and leaves is asked as of any step.

use super::Design;
use fair_base::Severity;

/// The code of each error of `text`.
fn errors(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    (checked.findings())
        .filter(|shown| shown.severity() == Severity::Error)
        .map(|shown| shown.code().to_string())
        .collect()
}

/// Each design keeps what it says with the first text in place of `SAYS`, and
/// breaks it with the second.
fn keep_with_the_first_and_break_with_the_second(rows: &[(String, [&str; 2])]) {
    for (design, [keeps, breaks]) in rows {
        let errors = |says: &str| errors(&format!("{}\n", design.replace("SAYS", says)));
        assert_eq!(errors(keeps), Vec::<String>::new(), "{keeps}\n{design}");
        let broken = errors(breaks).into_iter();
        let mut broken: Vec<_> = broken.filter(|code| code.starts_with("steps.")).collect();
        broken.dedup();
        assert_eq!(broken, ["steps.breaks"], "{breaks}\n{design}");
    }
}

/// The type of a place is asked where a rule says a value there that may not be of it.
#[test]
fn a_step_is_asked_the_type_of_a_place_only_where_its_rules_may_break_it() {
    let rows = [
        ("look(top') = 1", 0),
        ("top' = top", 0),
        ("(match top.n | 1 → top' = top | _ → look(top') = 1)", 0),
        ("top.n' = top.n + 1", 1),
        ("(match top.n | 1 → top' = top | _ → top.n' = 2)", 1),
    ];
    for (says, asked) in rows {
        let design = Design::load(&format!(
            "record row {{ n: int }} where n > 0\nfn look(r: row) → int = r.n\nvar top: row\n\
             effect one writes top\n  rule a must then {says}\n"
        ));
        let steps = design.modelled().lone_steps();
        let each: usize = steps.map(|step| step.refinements().count()).sum();
        assert_eq!(each, asked, "{says}");
    }
}

#[test]
fn an_op_that_no_step_makes_is_asked_what_it_says_and_what_it_leaves() {
    const SINK: &str = "interface Sink\n  op Put(int) → bool writes this\n\
        record held { n: int } where n > 0\n  provides Sink\n    op Put writes n\n      ";
    const SERVED: &str = "interface Srv\n  op Put(int) → int\ncomponent shop\n  var top: int\n  ";
    let up_or_down = ["top' = top + 1", "top' = top - 1"];
    keep_with_the_first_and_break_with_the_second(&[
        (
            "record row { n: int }\n  op one(self) writes self.n\n    rule a must then SAYS\n\
             var kept: row\nrule b must then kept.n > 5"
                .into(),
            ["self.n' = self.n + 1", "self.n' = self.n - 1"],
        ),
        (
            format!("{SINK}rule a must then SAYS ∧ answer"),
            ["n' = n + 1", "n' = input"],
        ),
        (
            format!("{SERVED}rule a must when Srv.Put then SAYS\n  rule b must then top > 5"),
            up_or_down,
        ),
        (
            format!(
                "{SERVED}rule a must when Srv.Put then SAYS\n  rule b must when Srv.Put then top' > top"
            ),
            up_or_down,
        ),
        (
            format!(
                "{SERVED}effect put writes top\n    rule a must then SAYS\n  \
                 rule c must when Srv.Put then put ∧ answer = input\n  rule b must then top > 5"
            ),
            up_or_down,
        ),
    ]);
}

#[test]
fn an_effect_that_no_step_calls_is_asked_what_it_says_and_what_it_leaves() {
    const RUN: &str = "enum phase = idle | busy\nenum tick = go\n\
        record task { phase: phase, n: int }\nvar tasks: set[task]\n\
        machine m over task.phase on tick initial idle terminal busy for t ∈ tasks\n  \
        idle on go → busy\n";
    let up_or_down = ["top' = top + 1", "top' = top - 1"];
    let field_up_or_down = ["r.n' = r.n + 1", "r.n' = r.n - 1"];
    keep_with_the_first_and_break_with_the_second(&[
        // A rule of a state, one of every step, and one that names the call.
        (
            "var top: int\neffect one writes top\n  rule a must then SAYS\nrule b must then top > 5"
                .into(),
            up_or_down,
        ),
        (
            "var top: int\neffect one writes top\n  rule a must then SAYS\nrule b must then top' ≥ top"
                .into(),
            up_or_down,
        ),
        (
            "var top: int\neffect one writes top\n  rule a must then SAYS\n\
             rule b must when one then top' > top"
                .into(),
            up_or_down,
        ),
        // What it says cannot all hold.
        (
            "var top: int\neffect one writes top\n  rule a must then SAYS\n  rule b must then top' > top"
                .into(),
            up_or_down,
        ),
        // What the type of a place it writes asks, and of one that holds it.
        (
            "var top: (int where self > 0)\neffect one writes top\n  rule a must then SAYS".into(),
            up_or_down,
        ),
        (
            "record row { n: int } where n > 0\neffect one(r: row) writes r.n\n  rule a must then SAYS"
                .into(),
            field_up_or_down,
        ),
        // A place of the design that it may be given.
        (
            "record row { n: int }\nvar kept: row\neffect one(r: row) writes r.n\n  \
             rule a must then SAYS\nrule b must then kept.n > 5"
                .into(),
            field_up_or_down,
        ),
        (
            format!(
                "{RUN}  rule b must then n > 5\neffect one(r: task) writes r.n\n  rule a must then SAYS"
            ),
            field_up_or_down,
        ),
        // What the type of a collection asks, of a step that changes one member.
        (
            "enum phase = idle | busy\nenum tick = go\nrecord task { phase: phase, n: int, k: int }\n\
             var tasks: (set[task] where ∀ a, b ∈ self · a.n = b.n ⇒ a = b)\n\
             machine m over task.phase on tick initial idle terminal busy for t ∈ tasks\n  \
             idle on go → busy\neffect one(r: task) writes r.n, r.k\n  rule a must then SAYS"
                .into(),
            ["r.n' = r.n ∧ r.k' = r.k + 1", "r.n' = r.n + 1 ∧ r.k' = r.k"],
        ),
        // What the type of an op's result says, which its named rules show.
        (
            "use std.sets\nrecord row { held: list[int] } where sets.distinct(held)\n  \
             op without(self, x: int) → row = row { held = (each y ∈ self.held where y ≠ x · y) }\n    \
             via holds_by {\n      rules = {\n        \
             sets.distinct.is_so_where_no_two_places_are_alike,\n        \
             sets.distinct.holds_unlike_values_at_two_places\n      }\n    }\n\
             effect one(r: row, x: int) writes r.held\n  rule a must then SAYS"
                .into(),
            ["r.held' = r.without(x).held", "r.held' = r.without(x).held ++ [x + 1]"],
        ),
        // What an op it calls answers.
        (
            "interface S\n  op G(int) → int\nvar top: int\neffect one writes top do S.G(1)\n  \
             rule a must then SAYS"
                .into(),
            ["top' = S.G(1).answer", "top' = S.G(1).answer ∧ top' > S.G(1).answer"],
        ),
    ]);
}

/// The first text in place of `SAYS` states what the call leaves, and the second leaves a
/// choice that no rule settles.
#[test]
fn what_a_call_leaves_is_what_its_rules_say_it_is() {
    let number = "var x: int\nvar y: int\neffect one writes x, y\n  rule a must then SAYS";
    let truth = "var x: bool\nvar y: int\neffect one writes x\n  rule a must then SAYS";
    let kind = "enum end = open | done { n: int }\nvar x: end\neffect one writes x\n  \
        rule a must then SAYS";
    let pair = "record row { a: int, b: int }\nvar x: row\neffect one writes x\n  \
        rule a must then SAYS";
    let within = "type pos = int where self > 0\nvar x: list[(pos, pos?)]\neffect one writes x\n  \
        rule a must then SAYS";
    let file = "use std.store\nstore.file f { path = \"a.txt\", holds = text }\n\
        effect one writes f\n  rule a must then SAYS";
    let op = "interface source\n  op get(int) → int\nrule a must when source.get then SAYS";
    let named = "enum side = left | right\nvar x: int\nvar y: bool\n\
        effect mark(s: side) → bool\n  rule m must then result ⇔ s = left\n\
        effect one writes y\n  rule a must then SAYS";
    let positive = "var x: (int where self > 0)\neffect one writes x\n  rule a must then SAYS";
    // The step's target moves a member of the collection that its call leaves empty.
    let member = "enum st = idle | gone\nenum ev = go\nrecord task { state: st, id: int via unique }\n\
        var tasks: set[task]\nmachine m over task.state on ev initial idle terminal gone for t ∈ tasks\n  \
        idle on go → gone do wipe\neffect wipe writes tasks\n  rule a must then SAYS";
    let rows = [
        // What a rule states is of the type of its place, on whichever side of an `∨`.
        (positive, "x' = 2 ∨ x' = 1", "x' = 0 ∨ x' = 1"),
        (member, "tasks' = tasks", "tasks' = {}"),
        (number, "x' = x + 1", "x' > x"),
        (
            number,
            "(y > 0 ⇒ x' = 1) ∧ (y ≤ 0 ⇒ x' = 2)",
            "(y > 0 ⇒ x' = 1) ∧ (y ≤ 0 ⇒ x' > 1)",
        ),
        (number, "x' = y' ∧ y' = 2", "x' = y' ∧ y' = x' ∧ x' > x"),
        (
            number,
            "x' = 1 ∧ (x' > 0 ⇒ y' = 2)",
            "x' = 1 ∧ (x' > 0 ⇒ y' > y)",
        ),
        // Of an `∨`, the first side whose conditions hold is the outcome.
        (
            number,
            "(y > 0 ∧ x' = 1) ∨ x' = 2",
            "(y > 0 ∧ x' > 1) ∨ x' = 2",
        ),
        (number, "x' = 1 ∨ x' = 2", "(x' = 1 ∨ x' = 2) ∧ x' > 1"),
        // Any value of a kind, each of which has to meet the other rules.
        (kind, "x' is done", "x' ≠ x"),
        (kind, "x' is done { n = 2 }", "x' is done { @n } ∧ n > 2"),
        (kind, "x' ∈ end", "x' ∈ end ∧ x' ≠ x"),
        (truth, "x' ⇔ y > 0", "x' ≠ (y > 0)"),
        (truth, "¬ x'", "x' ≠ (y > 0) ∨ ¬ x'"),
        (pair, "x'.a = 1 ∧ x'.b = x.b", "x'.a = 1 ∧ x'.b > x.b"),
        (within, "x' = [(1, none), (2, 3)]", "length(x') = 2"),
        (
            file,
            "store.content(f') = \"x\"",
            "length(store.content(f')) = 1",
        ),
        (op, "answer = input", "answer > input"),
        (
            named,
            "(∀ s ∈ side · mark(s)) ∧ y' = mark(right).result",
            "(∃ s ∈ side · mark(s)) ∧ y' = mark(right).result",
        ),
    ];
    for (design, stated, open) in rows {
        let errors = |says: &str| errors(&format!("{}\n", design.replace("SAYS", says)));
        assert_eq!(errors(stated), Vec::<String>::new(), "{stated}\n{design}");
        let found = errors(open);
        let is_told = found.iter().any(|code| code.starts_with("steps."));
        assert!(is_told, "{open}\n{design}\n{found:?}");
    }
}

/// Where the rules leave a choice, a rule graded `may` states an outcome that they allow in
/// each state it speaks of.
#[test]
fn a_rule_graded_may_states_one_of_several_outcomes() {
    let effect = "var x: int\neffect one writes x\n  rule a must then x' > x\n  rule b may SAYS";
    let op = "interface source\n  op get(int) → int\n\
        rule a must when source.get then answer > input\nrule b may when source.get SAYS";
    let rows = [
        (effect, "then x' = x + 1", true),
        (effect, "then x' = x - 1", false),
        (effect, "then x' ≥ x", false),
        (effect, "when x > 0 then x' = x + 1", false),
        (op, "then answer = input + 1", true),
        (op, "then answer = input", false),
        (op, "∧ input > 0 then answer = input + 1", false),
    ];
    for (design, says, is_right) in rows {
        let found = errors(&format!("{}\n", design.replace("SAYS", says)));
        assert_eq!(found.is_empty(), is_right, "{says}\n{design}\n{found:?}");
    }
}
