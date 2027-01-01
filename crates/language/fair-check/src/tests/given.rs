//! What is known where a type asks a condition of a value: each rule of a state
//! holds there, but for one that rests on such a condition itself.

use super::Design;
use fair_base::Plainly;

/// What `text` says of the conditions that types ask of its values.
fn broken(text: &str) -> Vec<String> {
    let design = Design::load(text);
    assert_eq!(design.diags().into_iter().count(), 0, "{text}");
    let checked = design.checked();
    let found = checked.findings().filter(|one| {
        let code = one.code().to_string();
        code.starts_with("types.") || code.starts_with("checker.")
    });
    let words = found.map(|one| Plainly(&one.message()).to_string());
    words.collect()
}

/// A machine over the place `over`, with the effect `set_to` that takes a level
/// of which `asks` holds, and `rests` after it.
fn lamp(over: &str, (asks, steps): (&str, &str), rests: &str) -> String {
    format!(
        "enum phase = off | lit\nenum event = start | halt\n\
         record lamp {{ phase: phase, level: int }}\nvar cap: int\nvar lamps: list[lamp]\n\
         effect set_to(n: (int where {asks})) writes level\n  rule r_set must then level' := n\n\
         machine m over lamp.phase on event initial off otherwise stay{over}\n{steps}{rests}"
    )
}

/// The steps of a lamp that is at level 4 while it is lit.
fn lit_at_four(on_halt: &str) -> String {
    format!("  off on start → lit do set_to(4)\n  lit on halt → off do set_to({on_halt})\n")
}

/// A machine that makes `calls` in one step, between two states with a level of 1 or more, and
/// `rests` after it.
fn between(calls: &str, rests: &str) -> String {
    format!(
        "enum phase = off | lit\nenum event = start | halt\nrecord lamp {{ phase: phase }}\n\
         var level: int\nvar out: int\n\
         effect set_level(n: int) writes level\n  rule r_set must then level' := n\n\
         effect give(n: (int where self ≥ 1)) writes out\n  rule r_give must then out' := n\n\
         machine m over lamp.phase on event initial off otherwise stay\n\
         \x20 off on start → lit do {calls}\n  lit on halt → off do set_level(5)\n\
         rule r_level must then level ≥ 1\n{rests}"
    )
}

const LIT: &str = "  rule r_level must when phase = lit then level ≥ 1\n";
/// A machine whose step answers with the level that the step leaves.
const ANSWERS: &str = "\
use std.observed
interface Api
  op take(key: text) → (int where self ≥ 1)
component user
  via observed.outside
component srv
enum phase = off | lit
record lamp { phase: phase, level: int }
effect set_to(n: int) writes level
  rule r_set must then level' := n
flow user → srv { Api.take }
machine m of srv over lamp.phase initial off otherwise refuse
  off on Api.take → lit do set_to(5) gives level
  lit on Api.take → off
";
const EACH: &str = " for l ∈ lamps";
const NONE_DARK: &str = "1 - (count l ∈ lamps · l.phase = lit ∧ l.level < 1)";

#[test]
fn a_value_is_given_each_rule_that_holds_of_the_state_it_reads() {
    let start = "  off on start → lit do set_to(3)\n  lit on halt → off\n";
    let half = "var cap: int\nrule r_cap must then cap ≥ 5\n\
        fn half(n: (int where self ≥ 5)) → int = n - 1\n";
    let known = [
        // A rule over what no step changes, where a step gives the value, a rule and a function.
        lamp("", ("self ≤ cap", start), "rule r_cap must then cap ≥ 5\n"),
        format!("{half}rule r_half must then half(cap) ≥ 4\n"),
        format!("{half}fn mine → int = half(cap)\nrule r_mine must then mine ≥ 4\n"),
        // A rule of the machine, in the state that the step leaves.
        lamp("", ("self ≥ 1", &lit_at_four("level")), LIT),
        // The same of the instance that takes the step, and of every other.
        lamp(EACH, ("self ≥ 1", &lit_at_four("level")), LIT),
        lamp(EACH, ("self ≥ 1", &lit_at_four(NONE_DARK)), LIT),
        // No call before it wrote what the rule reads.
        between("give(4), give(level)", ""),
        // An answer is read before the calls of its step.
        format!("{ANSWERS}  rule r_level must then level ≥ 1\n"),
    ];
    for text in known {
        assert_eq!(broken(&text), Vec::<String>::new(), "{text}");
    }
}

#[test]
fn a_value_is_given_no_rule_that_leaves_it_free_or_rests_on_it() {
    let start = "  off on start → lit do set_to(3)\n  lit on halt → off\n";
    let early = "  off on start → lit do set_to(level)\n  lit on halt → off\n";
    let pick = "var cap: int\nfn pick(n: (int where self ≥ 1)) → int\n\
        \x20 rule r_pick must then 1 ≤ result ∧ result ≤ n\n";
    let free = [
        // The rule says too little.
        lamp("", ("self ≤ cap", start), "rule r_cap must then cap ≥ 2\n"),
        lamp("", ("self ≥ 1", &lit_at_four("level - 1")), LIT),
        lamp(EACH, ("self ≥ 1", &lit_at_four("level - 1")), LIT),
        ANSWERS.to_owned(),
        // The rule is of a state that the step does not leave.
        lamp("", ("self ≥ 1", early), LIT),
        // What a call gives says that it was given what it takes, in the rule and in what that calls.
        format!("{pick}rule r_own must then pick(cap) ≥ 1\n"),
        format!("{pick}fn mine → int = pick(cap)\nrule r_mine must then mine ≥ 1\n"),
        format!("{pick}rule r_one must then pick(cap) ≥ 1\nrule r_two must then pick(cap) ≤ cap\n"),
        // Nor in the condition of a type that the rule reads.
        format!(
            "{pick}type big = int where self ≥ pick(cap)\nrule r_big must then ∀ x ∈ big · x ≥ 1\n"
        ),
        // A call before it wrote what the rule reads.
        between("set_level(0), give(level), set_level(4)", ""),
        // An effect and a function may be called after one that does.
        between(
            "set_level(0), pass_on, set_level(4)",
            "effect pass_on writes out do give(level)\n",
        ),
        between(
            "set_level(0), set_level(mine), set_level(4)",
            "fn half(n: (int where self ≥ 1)) → int = n - 1\nfn mine → int = half(level)\n",
        ),
    ];
    for text in free {
        let found = broken(&text);
        assert!(!found.is_empty(), "{text}");
        assert!(
            found
                .iter()
                .all(|one| one.contains("breaks the refinement")),
            "{text}: {found:?}"
        );
    }
}
