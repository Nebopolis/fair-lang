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
#[test]
fn a_step_that_no_machine_takes_is_asked_what_it_says_and_what_it_leaves() {
    const RUN: &str = "enum phase = idle | busy\nenum tick = go\n\
        record task { phase: phase, n: int }\nvar tasks: set[task]\n\
        machine m over task.phase on tick initial idle terminal busy for t ∈ tasks\n  \
        idle on go → busy\n";
    const SINK: &str = "interface Sink\n  op Put(int) → bool writes this\n\
        record held { n: int } where n > 0\n  provides Sink\n    op Put writes n\n      ";
    const SERVED: &str = "interface Srv\n  op Put(int) → int\ncomponent shop\n  var top: int\n  ";
    let up_or_down = ["top' = top + 1", "top' = top - 1"];
    let field_up_or_down = ["r.n' = r.n + 1", "r.n' = r.n - 1"];
    let rows: [(String, [&str; 2]); 15] = [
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
            ["top' > top", "top' < top"],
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
            "interface Srv\n  op Get(int) → int\nvar top: int\neffect one writes top do Srv.Get(1)\n  \
             rule a must then SAYS"
                .into(),
            [
                "top' = Srv.Get(1).answer",
                "top' = Srv.Get(1).answer ∧ top' > Srv.Get(1).answer",
            ],
        ),
        // An op of a type, a provider's definition, and an op that rules serve.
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
            format!("{SERVED}rule a must when Srv.Put then SAYS\n  rule b must when Srv.Put then top' > top"),
            up_or_down,
        ),
    ];
    for (design, [keeps, breaks]) in rows {
        let errors = |says: &str| errors(&format!("{}\n", design.replace("SAYS", says)));
        assert_eq!(errors(keeps), Vec::<String>::new(), "{keeps}\n{design}");
        assert_eq!(errors(breaks), ["steps.breaks"], "{breaks}\n{design}");
    }
}
