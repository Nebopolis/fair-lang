use fair_base::Severity;
use fair_deliver::Deliverables;

use crate::check;

fn check_files(files: &[(&str, &str)]) -> Vec<(String, Severity, String)> {
    let owned: Vec<(String, String)> = files
        .iter()
        .map(|(path, body)| ((*path).to_owned(), format!("# fair\n{body}")))
        .collect();
    let pairs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_str()))
        .collect();
    let read = fair_deliver::fixture::design(&pairs);
    let deliverables = std::sync::Arc::new(Deliverables::default());
    let delivered = fair_deliver::DeliveredDesign::new(&read.interpreted, deliverables);
    let checked = check(&delivered).expect("check runs");
    checked
        .findings()
        .filter(|f| f.code().to_string().starts_with("shapes."))
        .map(|f| {
            (
                f.code().to_string(),
                f.severity(),
                fair_base::Plainly(&f.message()).to_string(),
            )
        })
        .collect()
}

#[test]
fn duplicate_record_across_folders_with_same_name_is_flagged() {
    let found = check_files(&[
        ("a/a.fair", "pub record Usage { input: int, output: int }\n"),
        ("b/b.fair", "pub record Usage { output: int, input: int }\n"),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "shapes.duplicate");
    assert!(found[0].2.contains("a.Usage"), "{}", found[0].2);
}

#[test]
fn duplicate_three_variant_enum_across_folders_is_flagged_even_with_different_names() {
    let found = check_files(&[
        (
            "a/a.fair",
            "pub enum CheckEnd = passed | failed | no_verdict\n",
        ),
        (
            "b/b.fair",
            "pub enum Outcome = failed | no_verdict | passed\n",
        ),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "shapes.duplicate");
    assert!(found[0].2.contains("a.CheckEnd"), "{}", found[0].2);
}

#[test]
fn duplicate_two_variant_enum_is_flagged_when_folder_imports_the_other() {
    let found = check_files(&[
        (
            "a/a.fair",
            "pub enum Speaker = person | supervisor\npub const tag: int = 1\n",
        ),
        (
            "b/b.fair",
            "use a { tag }\npub enum Role = person | supervisor\npub fn x() = tag\n",
        ),
    ]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "shapes.duplicate");
    assert!(found[0].2.contains("a.Speaker"), "{}", found[0].2);
}

#[test]
fn unrelated_small_two_variant_enums_with_different_names_are_not_flagged() {
    let found = check_files(&[
        ("doors/doors.fair", "pub enum Door = open | closed\n"),
        ("tickets/tickets.fair", "pub enum Ticket = open | closed\n"),
    ]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn importing_shared_type_with_use_produces_no_duplicate_finding() {
    let found = check_files(&[
        ("a/a.fair", "pub record Usage { input: int, output: int }\n"),
        (
            "b/b.fair",
            "use a { Usage }\npub fn total(u: Usage) = u.input + u.output\n",
        ),
    ]);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn constant_output_match_functions_and_callables_emit_error() {
    let body = "\
enum Absent = node | broken | file
enum Status = ok | err
fn fallen_names_target(a: Absent) → bool = (
  match a
  | Absent.node → true
  | Absent.broken → true
  | Absent.file → true
)
fn always_zero(a: Absent) → int
  | Absent.node → 0
  | Absent.broken → 0
  | Absent.file → 0
fn always_variant(a: Absent) → Status
  | Absent.node → Status.ok
  | Absent.broken → Status.ok
  | Absent.file → Status.ok
interface Checker
  op check(a: Absent) → bool
record Impl { x: int }
  provides Checker
    op check = (
      match a
      | Absent.node → true
      | Absent.broken → true
      | Absent.file → true
    )
";
    let found = check_files(&[("a/a.fair", body)]);
    let degen: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.degenerate_fn")
        .collect();
    assert_eq!(degen.len(), 4, "{degen:?}");
    for (_, sev, _) in &degen {
        assert_eq!(*sev, Severity::ERROR);
    }
    for name in [
        "fallen_names_target",
        "always_zero",
        "always_variant",
        "check",
    ] {
        assert!(
            degen.iter().any(|(_, _, msg)| msg.contains(name)),
            "missing {name} in {degen:?}"
        );
    }
}

#[test]
fn tautological_subexpressions_and_constant_branches_emit_error() {
    let body = "\
fn em_basic(a: bool) → bool = a ∨ ¬ a
fn em_flipped(a: bool) → bool = ¬ a ∨ a
fn em_three(a: bool, b: bool) → bool = a ∨ b ∨ ¬ a
fn em_pair(a: bool, b: bool) → bool = (a ∨ ¬ a) ∧ (b ∨ ¬ b)
fn eq_and_true(x: int) → bool = true ∧ (x = x)
fn const_branch(x: int) → int = match x | @n when true → n | _ → 0
fn const_subject(x: int) → int = match true | true → x | false → 0
rule r_taut_or must then ∀ a ∈ bool · ∀ b ∈ bool · a ∨ b ∨ ¬ a
interface Probe
  op check(a: bool, b: bool) → bool
record Impl { k: int }
  provides Probe
    op check = a ∨ b ∨ ¬ a
";
    let found = check_files(&[("a/a.fair", body)]);
    let tauts: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.tautology")
        .collect();
    assert_eq!(tauts.len(), 9, "{tauts:?}");
    for (_, sev, _) in &tauts {
        assert_eq!(*sev, Severity::ERROR);
    }
    for name in [
        "em_basic",
        "em_flipped",
        "em_three",
        "em_pair",
        "eq_and_true",
        "const_branch",
        "const_subject",
        "r_taut_or",
        "check",
    ] {
        assert!(
            tauts.iter().any(|(_, _, msg)| msg.contains(name)),
            "missing {name} in {tauts:?}"
        );
    }
}

#[test]
fn detached_bool_tables_emit_error_even_with_extra_scalar_params() {
    let body = "\
type NonNeg = int where self ≥ 0
fn pure_flags(a: bool, b: bool, c: bool) → bool = a ∧ (b ∨ ¬ c)
fn with_scalar_nonneg(a: bool, b: bool, c: bool, n: NonNeg) → bool = a ∧ b ∧ c ∧ n > 0
fn with_scalar_text(a: bool, b: bool, c: bool, s: text) = a ∧ b ∧ c ∧ s ≠ \"\"
";
    let found = check_files(&[("a/a.fair", body)]);
    let tables: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.bool_table")
        .collect();
    assert_eq!(tables.len(), 3, "{tables:?}");
    for (_, sev, _) in &tables {
        assert_eq!(*sev, Severity::ERROR);
    }
    for name in ["pure_flags", "with_scalar_nonneg", "with_scalar_text"] {
        assert!(
            tables.iter().any(|(_, _, msg)| msg.contains(name)),
            "missing {name} in {tables:?}"
        );
    }
}

#[test]
fn literal_only_must_rules_and_unused_quantifier_bypasses_emit_error() {
    let body = "\
pub fn gate(a: bool, b: bool, c: bool) → bool = a ∧ ¬ b ∧ ¬ c
enum Mode = fast | slow
fn is_fast(m: Mode) → bool
  | Mode.fast → true
  | Mode.slow → false
rule r_ground_calls must then gate(true, false, false) ∧ ¬ gate(false, true, false)
rule r_enum_literals must then is_fast(Mode.fast) ∧ ¬ is_fast(Mode.slow)
rule r_unused_forall must then ∀ x ∈ int · gate(true, false, false)
rule r_unused_filtered_forall must then ∀ x ∈ int where x > 0 · gate(true, false, false)
";
    let found = check_files(&[("a/a.fair", body)]);
    let lit_rules: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.literal_rule")
        .collect();
    assert_eq!(lit_rules.len(), 4, "{lit_rules:?}");
    for (_, sev, _) in &lit_rules {
        assert_eq!(*sev, Severity::ERROR);
    }
    for name in [
        "r_ground_calls",
        "r_enum_literals",
        "r_unused_forall",
        "r_unused_filtered_forall",
    ] {
        assert!(
            lit_rules.iter().any(|(_, _, msg)| msg.contains(name)),
            "missing {name} in {lit_rules:?}"
        );
    }
}

#[test]
fn legitimate_functions_and_rules_produce_zero_anti_theatre_findings() {
    let body = "\
pub const max_retries: int = 3
pub enum Role = reader | writer
pub record Job { role: Role, retries: int, active: bool }
enum St = idle | running
enum Ev = start | stop
record State { st: St, count: int }

fn two_bool_helper(a: bool, b: bool) → bool = a ∧ ¬ b
pub fn pub_three_bool_api(a: bool, b: bool, c: bool) → bool = a ∧ b ∧ c
fn with_record(j: Job, a: bool, b: bool, c: bool) → bool = j.active ∧ a ∧ (b ∨ c)
fn with_enum(r: Role, a: bool, b: bool, c: bool) → bool = r = Role.writer ∧ a ∧ (b ∨ c)
fn with_list(xs: list[int], a: bool, b: bool, c: bool) → bool = length(xs) > 0 ∧ a ∧ (b ∨ c)
fn with_set(xs: set[int], a: bool, b: bool, c: bool) → bool = count(xs) > 0 ∧ a ∧ (b ∨ c)
fn with_map(m: map[text, int], a: bool, b: bool, c: bool) → bool = lookup(m, \"k\") ≠ none ∧ a ∧ (b ∨ c)
fn is_writer(r: Role) → bool
  | Role.writer → true
  | Role.reader → false
fn retries_ok(n: int) → bool = n > 0 ∧ n ≤ 10

rule r_pub_const_bounds must then max_retries > 0
rule r_pub_const_call must then retries_ok(max_retries)
rule r_quantified_domain must then ∀ j ∈ Job · with_record(j, true, true, false) ⇒ j.active
rule r_quantified_enum must then ∀ r ∈ Role · is_writer(r) ⇔ r = Role.writer

machine m over State.st on Ev initial idle
  idle on start → running
  running on stop → idle
  idle on stop → stay
  running on start → stay
  rule r_machine_inv must then state = St.idle ∨ state = St.running
";
    let found = check_files(&[("a/a.fair", body)]);
    assert!(
        found.is_empty(),
        "expected zero anti-theatre findings on legitimate design, got: {found:?}"
    );
}

#[test]
fn literal_rule_catches_trivial_when_and_ground_set_membership_bypasses() {
    let body = "\
pub const allowed: set[int] = { 1, 2 }
pub fn gate(a: bool, b: bool, c: bool) → bool = a ∧ ¬ b ∧ ¬ c
rule r_when_lt must when 1 < 2 then gate(true, false, false)
rule r_when_neq must when 0 ≠ 1 then gate(true, false, false)
rule r_member_bypass must then 1 ∈ { 1, 2 } ∧ gate(true, false, false)
rule r_subset_bypass must then { 1 } ⊆ { 1, 2 } ∧ gate(true, false, false)
rule r_setop_bypass must then ({ 1 } ∪ { 2 }) = { 1, 2 } ∧ gate(true, false, false)
rule r_legit_const_member must then 1 ∈ allowed
";
    let found = check_files(&[("a/a.fair", body)]);
    let lit_rules: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.literal_rule")
        .collect();
    assert_eq!(lit_rules.len(), 5, "{lit_rules:?}");
    for (_, sev, _) in &lit_rules {
        assert_eq!(*sev, Severity::ERROR);
    }
    for name in [
        "r_when_lt",
        "r_when_neq",
        "r_member_bypass",
        "r_subset_bypass",
        "r_setop_bypass",
    ] {
        assert!(
            lit_rules.iter().any(|(_, _, msg)| msg.contains(name)),
            "missing {name} in {lit_rules:?}"
        );
    }
    assert!(
        !found
            .iter()
            .any(|(_, _, msg)| msg.contains("r_legit_const_member")),
        "const set membership must not be flagged: {found:?}"
    );
}

#[test]
fn constant_output_match_catches_folded_wrapped_and_payload_make_bypasses() {
    let body = "\
enum Kind = a | b
enum Res = ok { code: int } | err { code: int }
record Rec { k: int }
fn fold_not_true(x: Kind) → bool = match x | Kind.a → false | Kind.b → ¬ true
fn fold_or_false(x: Kind) → bool = match x | Kind.a → false | Kind.b → false ∨ false
fn fold_imp_false(x: Kind) → bool = match x | Kind.a → false | Kind.b → true ⇒ false
fn fold_add_zero(x: Kind) → int = match x | Kind.a → 1 | Kind.b → 1 + 0
fn fold_sub_one(x: Kind) → int = match x | Kind.a → 1 | Kind.b → 2 - 1
fn fold_neg_zero(x: Kind) → int = match x | Kind.a → 0 | Kind.b → -0
fn fold_concat(x: Kind) → text = match x | Kind.a → \"\" | Kind.b → \"\" ++ \"\"
fn wrap_not(x: Kind) → bool = ¬ (match x | Kind.a → true | Kind.b → true)
fn wrap_eq(x: Kind) → bool = (match x | Kind.a → true | Kind.b → true) = true
fn wrap_add(x: Kind) → int = (match x | Kind.a → 1 | Kind.b → 1) + 0
fn wrap_and(x: Kind, b: bool) → bool = b ∧ (match x | Kind.a → true | Kind.b → true)
fn wrap_list(x: Kind) → list[int] = [match x | Kind.a → 1 | Kind.b → 1]
fn payload_variant(x: Kind) → Res = match x | Kind.a → Res.ok { code = 0 } | Kind.b → Res.ok { code = 0 }
fn payload_record(x: Kind) → Rec = match x | Kind.a → Rec { k = 0 } | Kind.b → Rec { k = 0 }
fn legit_diff_records(x: Kind) → Rec = match x | Kind.a → Rec { k = 0 } | Kind.b → Rec { k = 1 }
fn legit_single_destructure(r: Rec) → int = match r | Rec { @k } → k + 1
interface Checker
  op check(x: Kind) → int
record Impl { v: int }
  provides Checker
    op check = (match x | Kind.a → 1 | Kind.b → 1) + 0
";
    let found = check_files(&[("a/a.fair", body)]);
    let degen: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.degenerate_fn")
        .collect();
    let expected = [
        "fold_not_true",
        "fold_or_false",
        "fold_imp_false",
        "fold_add_zero",
        "fold_sub_one",
        "fold_neg_zero",
        "fold_concat",
        "wrap_not",
        "wrap_eq",
        "wrap_add",
        "wrap_and",
        "wrap_list",
        "payload_variant",
        "payload_record",
        "check",
    ];
    assert_eq!(degen.len(), expected.len(), "{degen:?}");
    for (_, sev, _) in &degen {
        assert_eq!(*sev, Severity::ERROR);
    }
    for name in expected {
        assert!(
            degen.iter().any(|(_, _, msg)| msg.contains(name)),
            "missing {name} in {degen:?}"
        );
    }
    for legit in ["legit_diff_records", "legit_single_destructure"] {
        assert!(
            !found.iter().any(|(_, _, msg)| msg.contains(legit)),
            "legitimate match {legit} was falsely flagged: {found:?}"
        );
    }
}

#[test]
fn tautology_check_catches_contradictions_iff_and_reflexive_neq() {
    let body = "\
fn f_not_true(a: bool) → bool = a ∧ ¬ true
fn f_or_false(a: bool) → bool = a ∧ (false ∨ false)
fn f_imp_false(a: bool) → bool = a ∧ (true ⇒ false)
fn f_neq_self(x: int) → bool = x ≠ x
fn f_iff_contra(a: bool) → bool = a ⇔ ¬ a
fn f_iff_const(a: bool) → bool = a ∧ (true ⇔ false)
fn f_neg_iff_contra(a: bool) → bool = ¬ (a ⇔ ¬ a)
";
    let found = check_files(&[("a/a.fair", body)]);
    let tauts: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.tautology")
        .collect();
    let expected = [
        "f_not_true",
        "f_or_false",
        "f_imp_false",
        "f_neq_self",
        "f_iff_contra",
        "f_iff_const",
        "f_neg_iff_contra",
    ];
    assert_eq!(tauts.len(), expected.len(), "{tauts:?}");
    for (_, sev, _) in &tauts {
        assert_eq!(*sev, Severity::ERROR);
    }
    for name in expected {
        assert!(
            tauts.iter().any(|(_, _, msg)| msg.contains(name)),
            "missing {name} in {tauts:?}"
        );
    }
}

#[test]
fn tautological_child_rule_does_not_mask_unused_parameter_degenerate_fn() {
    let body = "\
fn hollow(a: int, b: int) → int = a
  rule r_child must then (a = a) ∧ result = a
";
    let found = check_files(&[("a/a.fair", body)]);
    assert!(
        found
            .iter()
            .any(|(code, sev, msg)| code == "shapes.tautology"
                && *sev == Severity::ERROR
                && msg.contains("r_child")),
        "expected tautology on r_child: {found:?}"
    );
    assert!(
        found
            .iter()
            .any(|(code, sev, msg)| code == "shapes.degenerate_fn"
                && *sev == Severity::ERROR
                && msg.contains("hollow")),
        "tautological child rule must not silence unused-param degenerate_fn: {found:?}"
    );
}

#[test]
fn deep_nested_and_symmetric_terms_check_without_stack_overflow_or_blowup() {
    use std::fmt::Write as _;

    fn balanced_tree(depth: usize, leaf: &str, diff_last: bool) -> String {
        if depth == 0 {
            return leaf.to_owned();
        }
        let left = balanced_tree(depth - 1, leaf, false);
        let right = balanced_tree(depth - 1, if diff_last { "b" } else { leaf }, diff_last);
        format!("({left} ∧ {right})")
    }

    // 1) Deep chain of 250 `¬` around a variable (non-tautological).
    let deep_not = format!("{}a", "¬ ".repeat(250));

    // 2) Deep chain of 250 `∨` ending with `¬ a` (tautological).
    let mut deep_or = String::from("a");
    for i in 0..250 {
        let _ = write!(deep_or, " ∨ (x = {i})");
    }
    deep_or.push_str(" ∨ ¬ a");

    // 3) Deep chain of 250 `∧` (non-tautological).
    let mut deep_and = String::from("a");
    for i in 0..250 {
        let _ = write!(deep_and, " ∧ (x ≠ {i})");
    }

    // 4) Symmetric balanced `∧` tree of depth 6 (64 leaves) differing at one leaf
    //    (would take O(2^63) with naive commutative backtracking).
    let sym_left = balanced_tree(6, "a", false);
    let sym_right = balanced_tree(6, "a", true);

    let body = format!(
        "fn deep_not_fn(a: bool) → bool = {deep_not}\n\
         fn deep_or_fn(a: bool, x: int) → bool = {deep_or}\n\
         fn deep_and_fn(a: bool, x: int) → bool = {deep_and}\n\
         fn sym_eq_fn(a: bool, b: bool) → bool = {sym_left} = {sym_right}\n"
    );
    let found = check_files(&[("a/a.fair", &body)]);
    let tauts: Vec<_> = found
        .iter()
        .filter(|(code, _, _)| code == "shapes.tautology")
        .collect();
    assert_eq!(tauts.len(), 1, "only deep_or_fn is a tautology: {tauts:?}");
    assert!(tauts[0].2.contains("deep_or_fn"), "{tauts:?}");
    assert_eq!(tauts[0].1, Severity::ERROR);
}
