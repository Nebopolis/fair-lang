//! What elaboration gives for a body: a typed term, or the diagnostic of
//! the fault.

#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use crate::common::{Design, design as read, std};
use fair_base::{Parts as _, Plainly};
use fair_lang_base::{Diags, Reported};
use fair_names::scope::Named;
use fair_names::symbols::Group;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::term::Contract;
use fair_terms::{Arose, Constructed, Form, Operation, Owed, TermRef, Terms};

/// Loads `text` as the one file of a design, and gives `with` the design.
fn design<T>(text: &str, with: impl FnOnce(&Design) -> T) -> T {
    let text = format!("# fair\n{text}");
    let design = read(std(), &[("a/x.fair", &text)]);

    with(&design)
}

/// The design's diagnostics, each as its code and its text.
fn said(design: &Design) -> Vec<String> {
    let each = design.diags().into_iter();
    each.map(|diag| format!("{} {}", diag.code(), diag.what()))
        .collect()
}

/// The body of the declaration whose name `named` takes.
fn found(design: &Design, named: impl Fn(&str) -> bool) -> &Terms {
    let symbols = design.signed().names().symbols();
    design
        .modelled()
        .written_bodies()
        .find(|body| named(&symbols.show(body.owner())))
        .expect("the declaration has a body")
}

/// The sound body of the declaration whose name `named` takes.
fn sound(design: &Design, named: impl Fn(&str) -> bool) -> &Terms {
    let body = found(design, named);
    assert!(body.error().is_none(), "the body is sound");
    body
}

/// The one term of a sound body of one expression.
fn root(body: &Terms) -> TermRef<'_> {
    let mut roots = body.roots();
    let (Some(root), None) = (roots.next(), roots.next()) else {
        panic!("the body is of one expression");
    };
    root
}

const POOL: &str = "record pool { held: int, most: int }\nrecord job { ...pool, key: text }\n";

#[test]
fn a_spread_asked_as_a_narrower_record_gives_that_records_fields_only() {
    let text = format!("{POOL}fn f(a: job) → pool = _ {{ ...a }}\n");
    design(&text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
        let signed = design.signed();
        let body = sound(design, |name| name == "a.f");
        assert_eq!(
            root(body).shown(signed),
            "record a.pool { held ← spread 0.a.pool.held, most ← spread 0.a.pool.most } : pool\n  local a : job\n"
        );
    });
}

#[test]
fn a_field_two_spreads_give_is_an_error_that_names_both() {
    let text = format!(
        "{POOL}record task {{ ...pool, id: int }}\n\
         fn g(a: job, b: task) → pool = _ {{ ...a, ...b }}\n"
    );
    design(&text, |design| {
        let twice = |field: &str| {
            format!(
                "types.field the field `a.pool.{field}` is given by two spreads, of a `a.job` and \
                 of a `a.task`: write the field out to say which"
            )
        };
        assert_eq!(said(design), [twice("held"), twice("most")]);
    });
}

/// What `with` gives for the root term of the body of `a.f`.
fn root_of_f<T>(text: &str, with: impl FnOnce(&Design, TermRef<'_>) -> T) -> T {
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
        with(design, root(sound(design, |name| name == "a.f")))
    })
}

#[test]
fn a_value_asked_as_a_sum_keeps_the_arm_it_is() {
    let text = format!("{POOL}fn f(j: job) → pool ∪ job = j\n");
    root_of_f(&text, |design, root| {
        let signed = design.signed();
        assert_eq!(
            root.shown(signed),
            "coerce into arm `a.job` (as it is) : pool ∪ job\n  local j : job\n"
        );
    });
}

#[test]
fn a_comparison_asks_no_refinement_of_either_side() {
    let text = "type pos = int where self > 0\nfn f(x: int, y: pos) = x = y\n";
    root_of_f(text, |design, root| {
        let signed = design.signed();
        assert_eq!(
            root.shown(signed),
            "= at int : bool\n  local x : int\n  coerce forget refinement (as it is) : int\n    local y : (int where …)\n"
        );
        assert_eq!(root.body().owed().count(), 0);
    });
}

#[test]
fn a_use_of_a_declaration_of_a_broken_type_reports_nothing_more() {
    let text = "const k: nosuch = 1\nfn f → int = k + 1\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            ["names.unresolved `nosuch` names nothing in scope"]
        );
    });
}

#[test]
fn a_match_that_leaves_a_value_out_shows_it() {
    let text = "enum mode = idle | busy | paused { until: int }\n\
                fn label(m: mode) → int = match m | idle → 0 | busy → 1\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            ["matches.uncovered no case takes `a.mode.paused`"]
        );
    });
}

#[test]
fn what_an_is_test_binds_reaches_only_the_conjuncts_after_it() {
    let text = "enum st = up { n: int } | down\n\
                const n: int = 1\n\
                fn f(s: st) = ¬(s is up { @n }) ∧ n = 1\n\
                fn g(s: st) = (s = down ∨ s is up { @n }) ∧ n = 1\n\
                fn h(s: st) = s is up { @n } ∧ n > 0\n";
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });
}

#[test]
fn a_value_of_a_sum_compares_with_a_value_of_an_arm_it_meets() {
    let text = "record box { tag: (int where self ≥ 0) ∪ text, k: int }\n\
                fn same(b: box) = b.tag = b.k\n\
                fn small(b: box) = b.tag ∈ int ∧ b.tag < 3\n";
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });
}

#[test]
fn a_field_of_a_variant_is_read_where_an_is_test_holds() {
    let text = "enum reply = ok { n: int } | bad { why: text }\n\
                fn tally(r: reply) → int = match r | _ when r is ok → r.n | _ → 0\n\
                fn bare(r: reply) → int = r.n\n";
    design(text, |design| {
        let clean = |name: &str| Diags::of(found(design, |owner| owner.ends_with(name))).clean();
        assert!(clean(".tally"));
        assert!(!clean(".bare"));
    });
}

#[test]
fn a_call_solves_a_type_parameter_by_the_join_of_all_that_mention_it() {
    let text = "use std.paths { path }\n\
                enum color = red | green\n\
                fn same[T](a: T, b: T) → T = a\n\
                fn first_wins(p: path, c: color) = same(\"x\", p) = p ∧ same(red, c) = c\n\
                fn with_none → int? = same(none, 5)\n\
                fn no_join(n: int, t: text) = same(n, t) = n\n";
    design(text, |design| {
        let no_join = "types.mismatch `a.same` takes values of one type here, and these are a \
                       int and a text, which no one type holds";
        assert_eq!(said(design), [no_join]);
    });
}

#[test]
fn the_type_asked_of_a_call_gives_a_type_parameter_one_only_where_its_arguments_do_not() {
    for (line, called) in [
        ("f(x: int) → int ∪ text = tagged(x)", "tagged[int]"),
        ("f(x: int) → list[int ∪ text] = both(x, x)", "both[int]"),
        (
            "f(x: int) → (int ∪ text, int ∪ bool) = twice(x)",
            "twice[int]",
        ),
        ("f(x: int) → list[text] = listed(x)", "listed[text]"),
        (
            "f(x: int, y: text) → list[int ∪ text] = both(x, y)",
            "both[int ∪ text]",
        ),
        (
            "f(x: low, y: high) → list[low ∪ high] = both(x, y)",
            "both[(int where …) ∪ (int where …)]",
        ),
    ] {
        let text = format!(
            "type low = int where self ≤ 10\ntype high = int where self ≥ 5\n\
             fn tagged[T](x: T) → T ∪ text\nfn listed[T](x: int) → list[T]\n\
             fn both[T](x: T, y: T) → list[T]\nfn twice[T](x: T) → (T, T)\nfn {line}\n"
        );
        let shown = root_of_f(&text, |design, root| root.shown(design.signed()));
        assert!(shown.contains(called), "{shown}");
    }
}

#[test]
fn a_name_two_events_of_a_transition_bind_has_the_type_that_holds_both_where_it_is_read() {
    let text = "enum st = open | shut\n\
                enum tick = set { v: int, w: int } | add { v: int?, w: text }\n\
                record desk { state: st, n: int? }\n\
                effect put(v: int?) writes n\n\
                effect add(v: int) writes n\n\
                machine both over desk.state on tick initial open terminal shut\n  \
                  open on set { @v, @w }, add { @v, @w } → shut do put(v)\n\
                machine apart over desk.state on tick initial open terminal shut\n  \
                  open on set { @w }, add { @w } → shut do add(w)\n";
    design(text, |design| {
        let no_type = "types.mismatch the events and ops this transition takes give `w` a int \
                       and a text, which no one type holds";
        assert_eq!(said(design), [no_type]);
    });
}

#[test]
fn every_mention_of_a_type_parameter_in_one_argument_takes_part_in_the_join() {
    let text = "record pair[A, B] { first: A, second: B }\n\
                fn left[T](p: pair[T, T]) → T = p.first\n\
                fn mixed(p: pair[int, text]) → int = left(p)\n";
    design(text, |design| {
        let no_join = "types.mismatch `a.left` takes values of one type here, and these are a \
                       int and a text, which no one type holds";
        assert_eq!(said(design), [no_join]);
    });
}

#[test]
fn a_name_that_is_a_scope_name_and_a_variant_asked_is_an_error_that_names_both() {
    let text = "enum cause = gap | cap\n\
                record gap { n: int }\n\
                fn spare → int = 1\n\
                enum load = spare | full\n\
                fn f → cause = gap { n = 1 }\n\
                fn g → load = spare\n\
                fn h → cause = cap\n";
    design(text, |design| {
        let both = |name: &str, kind: &str, variant: &str| {
            format!(
                "names.ambiguous `{name}` is both the {kind} `a.{name}` and the variant \
                 `a.{variant}.{name}` asked here: write the variant by its enum's path, or \
                 rename the other"
            )
        };
        let expected = [both("gap", "record", "cause"), both("spare", "fn", "load")];
        assert_eq!(said(design), expected);
    });
}

#[test]
fn nothing_read_by_its_name_alone_takes_a_word_of_the_language() {
    let text = "fn answer → bool = true\n\
                fn takes(result: bool) → bool = result\n  rule r_param must then result\n\
                fn whole(m: int?) → bool = match m | none → true | @result → result = 0\n\
                rule r_binder must then ∃ input ∈ int · input = 0 ∧ input < 1\n\
                record this { n: int }\n";
    design(text, |design| {
        let kept = |name: &str, word: &str, kind: &str| {
            format!(
                "names.clash `{name}` is the word for {word}, so no {kind} takes the name: \
                 rename it"
            )
        };
        let mut found = said(design);
        found.sort();
        let expected = [
            kept("answer", "the op's answer", "fn"),
            kept("input", "the op's input", "bound name"),
            kept("result", "the value given", "binding"),
            kept("result", "the value given", "parameter"),
            kept("this", "the value that answers the op", "record"),
        ];
        assert_eq!(found, expected);
    });
}

#[test]
fn a_word_alone_is_no_variant_no_event_and_no_field() {
    let text = "enum st = idle\nenum ev = answer | go\nvar it: st\n\
                enum returns = result | read\n\
                record page { input: int } where input > 0\n\
                interface Files\n  op Has(int) → bool\n\
                machine m over it on ev initial idle\n\
                \x20 idle on ev.answer, ev.go, Files.Has → stay\n\
                \x20 rule r_event must when answer then it' = idle\n\
                \x20 rule r_answer must when Files.Has ∧ answer then it' = idle\n\
                fn made → returns = result\n  rule r_asked must then returns.read = result\n";
    design(text, |design| {
        let unbound = |name: &str, word: &str| {
            format!(
                "names.unresolved `{name}` is the word for {word}, and nothing here gives one: \
                 a variant, a field or an op of that name is written after what holds it"
            )
        };
        let mut found = said(design);
        found.sort();
        let expected = [
            unbound("answer", "the op's answer"),
            unbound("input", "the op's input"),
            unbound("result", "the value given"),
        ];
        assert_eq!(found, expected);
    });
}

#[test]
fn a_name_the_design_gives_an_ops_input_is_hidden_as_any_local_is() {
    let text = "record task { n: int }\nvar tasks: set[task]\n\
                interface Files\n  op Claim(t: task) → bool\n\
                rule r_claim must when Files.Claim ∧ t.n = 0 then answer ⇒ (∃ t ∈ tasks · t.n > 0)\n";
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });
}

#[test]
fn a_step_joined_to_a_step_and_a_step_under_a_function_are_errors() {
    let text = "enum light = lit | dark\n\
                interface Files\n  op Has(int) → bool\n\
                rule r_op must when Files.Has ∧ lit then answer\n\
                fn asks(m: int) → bool\n  rule r_fn must when lit then result\n";
    design(text, |design| {
        let diags = said(design);
        let [joined, under] = &diags[..] else {
            panic!("two errors, not {diags:?}");
        };
        assert!(joined.contains("a `when` names its steps in one conjunct"));
        assert!(under.starts_with("types.mismatch a bool is asked here"));
    });
}

#[test]
fn a_comparison_of_two_types_no_type_holds_is_an_error_and_no_term() {
    let text = "use std.paths { path }\n\
                fn eq(t: text, p: path) = t = p\n\
                fn among(t: text, l: list[path]) = t ∈ l\n\
                fn written(p: path) = p = \"/a\"\n";
    design(text, |design| {
        let eq = "types.mismatch a text and a `std.paths.path` share no value, so the two are \
                  never equal";
        let among = "types.mismatch a text and a `std.paths.path` share no value, so the one is \
                     never among the others";
        assert_eq!(said(design), [eq, among]);
    });
}

/// The obligations of the sound body of `name`, with the body.
fn meets_of<T>(text: &str, name: &str, with: impl FnOnce(&Design, &Terms) -> T) -> T {
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
        with(design, sound(design, |owner| owner.ends_with(name)))
    })
}

#[test]
fn an_argument_against_a_refined_parameter_owes_it_where_the_guard_holds() {
    let text = "fn half(n: (int where self > 0)) → int = n\n\
                fn f(x: int) → int = match x | _ when x > 1 → half(x - 1) | _ → 0\n";
    meets_of(text, ".f", |design, owed| {
        let signed = design.signed();
        let all: Vec<Owed<'_>> = owed.owed().collect();
        let [one] = all[..] else {
            panic!("one obligation, not {}", all.len());
        };
        assert_eq!(
            Plainly(&one.arose.said(signed.names())).to_string(),
            "the parameter `a.half.n` of `a.half`"
        );
        assert!(
            one.held_terms()
                .any(|cond| cond.shown(signed).starts_with("> at int : bool\n"))
        );
    });
}

#[test]
fn a_record_built_owes_its_invariant_with_its_fields_bound() {
    let text = "record pool { held: int, most: int } where 0 ≤ held ∧ held ≤ most\n\
                const p: pool = _ { held = 3, most = 2 }\n";
    meets_of(text, ".p", |design, owed| {
        let signed = design.signed();
        let symbols = signed.names().symbols();
        let all: Vec<Owed<'_>> = owed.owed().collect();
        let [one] = all[..] else {
            panic!("one obligation, not {}", all.len());
        };
        assert_eq!(
            Plainly(&one.arose.said(signed.names())).to_string(),
            "every `a.pool`"
        );
        assert_eq!(one.ask.path, []);
        let value = one.value;
        let Form::Op(Operation::Make {
            of: Constructed::Record(record),
            fields,
            ..
        }) = value.form()
        else {
            panic!("the value is the record built");
        };
        assert!(symbols.show(record.symbol()).ends_with("pool"));
        assert_eq!(fields.len(), 2);
    });
}

#[test]
fn an_arm_a_construction_tried_and_dropped_owes_nothing() {
    let text = "record a { n: int } where n > 0\n\
                record b { m: int } where m > 0\n\
                const k: a ∪ b = _ { n = 1 }\n";
    meets_of(text, ".k", |design, owed| {
        let names = design.signed().names();
        let arose: Vec<&Arose> = owed.owed().map(|owed| owed.arose).collect();
        let [one] = arose[..] else {
            panic!("one obligation, not {arose:?}");
        };
        assert_eq!(Plainly(&one.said(names)).to_string(), "every `a.a`");
    });
}

/// What `with` gives for the rule `name` and its sound body of a design
/// that reads clean.
fn rule_of<T>(
    text: &str,
    name: &str,
    with: impl FnOnce(Declared<'_, kind::Rule>, Contract<'_>) -> T,
) -> T {
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
        let rule = design
            .modelled()
            .declared_by_design::<kind::Rule>()
            .find(|rule| rule.path().to_string().ends_with(name))
            .expect("the rule is declared");
        let opened = rule.sound().expect("the rule is sound");
        with(rule, opened)
    })
}

#[test]
fn a_rule_under_a_function_reads_its_parameters_and_result() {
    let text = "fn twice(n: int) → int = n + n\n  rule r_twice must then result = n + n\n";
    rule_of(text, "r_twice", |rule, opened| {
        assert!(rule.for_inputs().is_some());
        assert!(!opened.names_steps() && opened.when().is_none());
    });
}

#[test]
fn a_rule_for_a_machine_reads_a_field_of_its_instance_bare_and_after_the_step() {
    let text = "enum st = idle | busy\n\
                enum ev = go\n\
                record job { state: st, tries: int }\n\
                machine m over job.state on ev initial idle otherwise stay\n  \
                idle on go → busy\n\
                rule r_counts for m must when state = busy then tries' ≥ tries\n";
    rule_of(text, "r_counts", |rule, opened| {
        assert!(rule.machine().is_some());
        assert!(opened.when().is_some());
    });
}

#[test]
fn an_instance_field_hides_a_folder_enum_of_its_name_in_a_rule_for_its_machine() {
    let text = "enum st = idle | busy\n\
                enum ev = go\n\
                enum reason = slow | fast\n\
                record job { state: st, reason: reason? }\n\
                var jobs: set[job]\n\
                effect slow_down writes reason\n  \
                rule r_slowed must then reason' = slow\n\
                machine m over job.state on ev initial idle otherwise stay for j ∈ jobs\n  \
                idle on go → busy do slow_down\n\
                rule r_reason for m must when state = busy then reason ≠ none\n";
    rule_of(text, "r_reason", |rule, _| {
        assert!(rule.machine().is_some());
    });
}

#[test]
fn machines_over_different_instances_reaching_one_function_is_one_error() {
    let text = "enum st = idle | busy\n\
                enum ev = go\n\
                record job { state: st, tries: int }\n\
                record task { state: st, tries: int }\n\
                fn tired = tries > 3\n\
                machine m over job.state on ev initial idle otherwise stay\n  \
                idle on go when tired → busy\n\
                machine n over task.state on ev initial idle otherwise stay\n  \
                idle on go when tired → busy\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            [
                "names.instances `a.tired` is reached from machines over different instances: \
                 `a.m` over `a.job`, `a.n` over `a.task`"
            ]
        );
    });
}

#[test]
fn a_value_line_of_a_generic_record_takes_its_type_argument_from_a_type_field() {
    let text = "record box[T] { holds: TYPE[T], size: int = 0 }\n\
                box b { holds = int }\n\
                const k: TYPE[int] = b.holds\n";
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });
    let text = "record box[T] { items: set[T] = {}, size: int = 0 }\nbox b { size = 1 }\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            [
                "types.form no field of this value says the type argument `a.box.T` of `a.box`: \
              give the field that fixes it"
            ]
        );
    });
}

#[test]
fn a_type_written_through_a_value_is_one_error_at_the_name_read_of_it() {
    let text = "record pool { held: int }\nvar p: pool\nvar q: p.held\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            ["types.form a type is meant here, and this is read of a value"]
        );
    });
}

#[test]
fn a_member_of_a_value_makes_no_call_edge_to_a_function_of_no_parameters_of_its_name() {
    // `limit` is a member of `p` in the frame of `bump`, and a function that reads its
    // caller's instance is in scope by that name: a machine reaching it through an
    // edge would give it an instance, and none does, so its `tries` is left unresolved.
    let text = "enum st = idle | busy\n\
                enum ev = go\n\
                record job { state: st, tries: int }\n\
                record pool { limit: int }\n\
                var p: pool\n\
                fn limit = tries > 3\n\
                effect bump writes p.limit\n\
                machine m over job.state on ev initial idle otherwise stay\n  \
                idle on go → busy do bump\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            ["names.unresolved `tries` names nothing in scope"]
        );
    });
}

#[test]
fn a_hole_that_names_no_field_is_a_names_error_at_the_hole() {
    let text = "record file[T] { path: template[T], holds: TYPE[T] }\nrecord job { key: text }\n\
                file kept { path = \"jobs/{key}.json\", holds = job }\n\
                file lost { path = \"jobs/{name}.json\", holds = job }\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            [
                "names.unresolved `name` names nothing: the record `a.job` has no member of that name"
            ]
        );
        let file = format!("# fair\n{text}");
        let hole = file.find("{name}").expect("the hole is written") + 1;
        let at = design.diags().into_iter().map(|diag| diag.at().start());
        assert_eq!(
            at.collect::<Vec<_>>(),
            [u32::try_from(hole).expect("small")]
        );
    });
}

#[test]
fn a_rule_whose_when_names_an_op_reads_input_and_answer() {
    let text = "interface api\n  op ask(int) → int\n\
                rule r_asked must when api.ask ∧ input > 0 then answer ≥ input\n";
    rule_of(text, "r_asked", |rule, opened| {
        let on = rule.on_events();
        assert_eq!(on.len(), 1);
        assert_eq!(on.iter().filter_map(|o| o.as_kind::<kind::Op>()).count(), 1);
        assert!(opened.when().is_some());
    });
}

#[test]
fn a_refused_variant_of_a_field_carrying_enum_says_kind_variant_takes_it() {
    let text = "enum flag = up | down\n\
                enum carried = go | stop { reason: text }\n\
                fn ok(f: flag) → NAME = f\n\
                fn bad(c: carried) → NAME = c\n";
    design(text, |design| {
        let diags = said(design);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(
            diags[0].starts_with("types.mismatch ") && diags[0].contains("KIND[variant]"),
            "expected types.mismatch mentioning KIND[variant], got {diags:?}"
        );
    });
}

#[test]
fn an_opaque_value_is_a_text_only_through_the_function_that_writes_it() {
    let text = "type id\nfn id_text(v: id) → text\nrecord tile { key: id }\n\
                fn keyed(m: map[id, int], t: tile) = t.key ∈ { t.key } ∧ lookup(m, t.key) ≠ none\n\
                fn written(v: id) → text = id_text(v)\nfn bare(v: id) → text = v\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            ["types.mismatch a text is asked here, and this is a `a.id`"]
        );
    });
}

#[test]
fn a_name_under_a_part_that_failed_rests_on_its_error_and_none_is_left() {
    let text = "record job { tries: int }\n\
                fn f(j: job) → job = nosuch { tries = j.tries + 1 }\n";
    design(text, |design| {
        assert_eq!(
            said(design),
            ["names.unresolved `nosuch` names nothing in scope"]
        );
        let shown = |is: &Named| {
            let found = is.found().missed_as(Reported::clone);
            found
                .symbol_or(|| unreachable!("a name is left where every stage has read it"))
                .err()
        };
        // The name that names nothing, and the field given and the two names
        // of its value, which were not read, are all shown as the one error.
        let settled = design.signed().names().settled_names().map(|(_, is)| is);
        let missed: Vec<Reported> = settled.filter_map(shown).collect();
        assert_eq!(missed.len(), 4);
        assert!(missed.iter().all(|why| *why == missed[0]));
    });
}

#[test]
fn a_call_of_an_op_is_lowered_into_a_computed_term() {
    use fair_sema::std_items::role::CoreNative;
    use fair_terms::Op;
    let text = "fn f(l: list[int]) → int? = first(l)\n\
                fn g → int = length(\"abc\")\n\
                fn h → set[KIND[`op`]] = ops\n";
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
        let model = design.modelled();
        let signed = design.signed();

        let f_root = root(sound(design, |name| name == "a.f"));
        let f_shown = f_root.shown(signed);
        assert!(
            f_shown.starts_with("computed first[int] : int?\n"),
            "{f_shown}"
        );
        let parts: Vec<TermRef<'_>> = f_root.form().all_parts();
        assert_eq!(parts.len(), 1);

        let g_root = root(sound(design, |name| name == "a.g"));
        let g_shown = g_root.shown(signed);
        assert!(
            g_shown.starts_with("computed length[not read] : int\n"),
            "{g_shown}"
        );

        let h_root = root(sound(design, |name| name == "a.h"));
        let ops_call = h_root.as_call().expect("ops stays a Call");

        let ops_roles = model.roles::<Op>().expect("std ops");
        let core_roles = model.roles::<CoreNative>().expect("std core natives");
        let f_decl = model
            .declared_by_design::<kind::Fn>()
            .find(|f| f.name().as_str() == "f")
            .expect("a.f is declared");
        let h_decl = model
            .declared_by_design::<kind::CallableDecl>()
            .find(|c| c.name().as_str() == "h")
            .expect("a.h is declared");
        let ops_decl = h_decl
            .written_calls()
            .into_iter()
            .find(|(_, at)| *at == ops_call.term.at())
            .expect("ops call is recorded on a.h")
            .0
            .declared()
            .as_kind::<kind::Fn>()
            .expect("ops callee is a function");

        assert!(ops_roles.required(Op::Length).is_computed());
        assert!(
            core_roles
                .handle(CoreNative::spell_wire(core_roles.given()))
                .is_computed()
        );
        assert!(!ops_decl.is_computed());
        assert!(!f_decl.is_computed());
    });
}

#[test]
fn a_match_whose_witness_search_hits_a_broken_type_still_reports_shadowed_arms() {
    let text = "enum e = up { bad: nosuch, flag: bool } | down\n\
                fn f(v: e) → int = match v \
                | _ when v is down → (match v | down → 1 | down → 2 | up { flag = true, etc } → 3) \
                | _ → 0\n";
    design(text, |design| {
        let diags = said(design);
        assert!(
            diags.iter().any(|d| d.starts_with("matches.shadowed ")),
            "expected matches.shadowed among {diags:?}"
        );
    });
}

#[test]
fn a_broken_do_call_raises_one_error_not_more() {
    // Receiver fails to read (missing field on var).
    let missing_field = "interface Counter\n  op Bump(int) → int writes this\n\
                         record box { n: int }\n\
                         var b: box\n\
                         effect bad do b.missing.Bump(1)\n";
    design(missing_field, |design| {
        let diags = said(design);
        assert_eq!(diags.len(), 1, "missing field receiver: {diags:?}");
        assert!(diags[0].starts_with("names.unresolved "), "{diags:?}");
    });

    // Receiver names a field of a record type directly (non-value receiver).
    let non_value = "interface Counter\n  op Bump(int) → int writes this\n\
                     record box { n: int }\n\
                     effect bad do box.n.Bump(1)\n";
    design(non_value, |design| {
        let diags = said(design);
        assert_eq!(diags.len(), 1, "non-value receiver: {diags:?}");
        assert!(diags[0].starts_with("types.field "), "{diags:?}");
    });

    // Receiver provides another interface, not the op called (exercises call_on_value's no-op path).
    let no_op = "interface Other\n  op Ping() → int\n\
                 record box { n: int }\n  provides Other\n    op Ping = n\n\
                 var b: box\n\
                 effect bad do b.Bump(1)\n";
    design(no_op, |design| {
        let diags = said(design);
        assert_eq!(diags.len(), 1, "no-op receiver: {diags:?}");
        assert!(diags[0].starts_with("types.form "), "{diags:?}");
    });

    // Receiver provides two interfaces with the same op name (ambiguous).
    let ambiguous = "interface A\n  op Bump(int) → int writes this\n\
                     interface B\n  op Bump(int) → int writes this\n\
                     record box { n: int }\n  provides A\n  provides B\n\
                     var b: box\n\
                     effect bad do b.Bump(1)\n";
    design(ambiguous, |design| {
        let diags = said(design);
        assert_eq!(diags.len(), 1, "ambiguous op receiver: {diags:?}");
        assert!(diags[0].starts_with("names.ambiguous "), "{diags:?}");
    });

    // Receiver's type rests on an earlier error.
    let rests_on = "var b: nosuch\n\
                    effect bad do b.Bump(1)\n";
    design(rests_on, |design| {
        let diags = said(design);
        assert_eq!(diags.len(), 1, "rests-on receiver: {diags:?}");
        assert!(diags[0].starts_with("names.unresolved "), "{diags:?}");
    });

    // Qualified var receiver (module.var.Op), nested field receiver, and fixed plain receiver give zero errors.
    let fixed = "interface Counter\n  op Bump(int) → int writes this\n\
                 record box { n: int }\n  provides Counter\n    op Bump writes n\n\
                 record outer { inner: box }\n\
                 var b: box\n\
                 var o: outer\n\
                 effect ok writes b do b.Bump(1)\n\
                 effect qualified writes b do a.b.Bump(1)\n\
                 effect nested writes o do o.inner.Bump(1)\n";
    design(fixed, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });
}

#[test]
fn a_pattern_after_an_error_leftover_fails_with_that_error_and_binds_no_name() {
    let text = "record good { n: int }\n\
                fn f(x: good ∪ nosuch) → int\n  \
                  | good → 0\n  \
                  | @v → v\n";
    design(text, |design| {
        let diags = said(design);
        assert_eq!(diags, ["names.unresolved `nosuch` names nothing in scope"]);
        let files = design.signed().names().files();
        let declared_v = design.signed().names().settled_names().any(|(node, is)| {
            files.name_at(node).is_some_and(|n| n.as_str() == "v")
                && matches!(is, Named::Declares(_))
        });
        assert!(
            !declared_v,
            "`@v` must not bind a local when `left` is an error"
        );
    });
}

#[test]
fn a_field_of_a_shared_base_is_tested_on_each_record_that_has_it() {
    let bases = "record base { a: int }\n\
                 record one { ...base, c: bool }\n\
                 record two { ...base, c: bool }\n";
    let short = format!(
        "{bases}fn f(x: one ∪ two) → int = (\n  match x\n  \
           | base {{ c = true }} → 1\n  | one {{ c = false }} → 3\n)\n"
    );
    design(&short, |design| {
        assert_eq!(
            said(design),
            ["matches.uncovered no case takes _ { `a.two.c` = false, etc }"]
        );
    });
    let whole = format!(
        "{bases}fn f(x: one ∪ two) → int = (\n  match x\n  \
           | base {{ c = true }} → 1\n  | base {{ c = false }} → 3\n)\n"
    );
    design(&whole, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });
}

#[test]
fn a_case_binds_what_every_case_above_it_leaves() {
    let text = "enum hue = red { n: int } | green { t: text } | blue { b: bool }\n\
                fn arms(x: int ∪ text ∪ bool) → bool = (\n  match x\n  \
                  | ∈ int → true\n  | ∈ text → false\n  | @y → y\n)\n\
                fn variants(h: hue) → bool = (\n  match h\n  \
                  | red → true\n  | green → false\n  | @rest → rest.b\n)\n\
                fn within(x: hue ∪ text ∪ bool) → bool = (\n  match x\n  \
                  | red → true\n  | ∈ text → false\n  | green → true\n  | ∈ bool → false\n  \
                  | @rest → rest.b\n)\n";
    design(text, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });
}

#[test]
fn a_bare_name_where_a_reference_is_asked_reads_place_node_or_ambiguity() {
    let clean = "\
enum phase = idle | busy
enum event = go
record slot { n: int }
slot s1 { n = 1 }
record job { state: phase, p: NAME[slot], k: KIND[field] }
fn asks_slot(x: NAME[slot]) → bool = x = s1
fn asks_field(x: KIND[field]) → bool = x = job.p
fn asks_var(x: KIND[`var`]) → bool = x = worker.v
component worker
  var work: job
  var v: NAME[slot]
  machine turning over work.state on event initial idle
    idle on go → busy
    rule r_slot must then p' ∈ { s1, p } ∧ asks_slot(p)
    rule r_node must then asks_field(p)
    rule r_var_val must then asks_slot(v)
    rule r_var_node must then asks_var(v)
    rule r_explicit must then k' = work.k ∧ k' = job.k
";
    design(clean, |design| {
        assert_eq!(said(design), Vec::<String>::new());
    });

    let both = "\
enum phase = idle | busy
enum event = go
record job { state: phase, k: KIND[field] }
component worker
  var work: job
  var kv: KIND[`var`]
  machine turning over work.state on event initial idle
    idle on go → busy
    rule r_field must then k' = k
    rule r_var must then kv' = kv
";
    design(both, |design| {
        assert_eq!(
            said(design),
            [
                "names.ambiguous `k` fits here as both the field `a.job.k` and its value of type KIND[field]: write `work.k` for its value, or `a.job.k` for the field",
                "names.ambiguous `kv` fits here as both the var `a.worker.kv` and its value of type KIND[var]: bind its value with `match kv | @x → …` for its value, or narrow the reference type asked for the var",
            ]
        );
    });
}
