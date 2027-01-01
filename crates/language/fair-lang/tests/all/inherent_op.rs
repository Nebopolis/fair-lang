//! End-to-end tests for unified inherent `op` declarations on `record` and `enum`:
//! solver lowering (proof + counterexample refutation), pattern cases, refinement
//! postconditions, nested rules, `via` attributes, validation rejections, interpreter
//! evaluation, derived obligations, and `ids.tsv` round-tripping.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::{DesignFile, DesignPath, Plainly, TextFile};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{
    Declarations, Design, DesignText, NodeName, ObligationKind, PartKind, Std, fixture,
};

fn load_design(entries: &[(&str, &str)]) -> Design {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    let std = Std::load(&declarations).expect("std loads");
    let files: BTreeMap<DesignFile, DesignText> = entries
        .iter()
        .map(|(path, text)| {
            let dp: DesignPath = path.parse().expect("design path");
            let dt = DesignText::read_bytes(text.as_bytes()).expect("design text");
            (DesignFile::fair(dp), dt)
        })
        .collect();
    Design::load(&std, files.into_iter().collect())
}

fn check_codes(design: &Design) -> Vec<(String, String)> {
    let target = match design.keyed_whole(None) {
        Ok(Some(minted)) => minted,
        Ok(None) | Err(_) => design.clone(),
    };
    let checked = target.check(Vec::new());
    checked
        .findings()
        .iter()
        .map(|f| (f.key().code.to_string(), Plainly(f.text()).to_string()))
        .collect()
}

#[test]
fn inherent_op_proves_quantified_map_law_and_refutes_false_law() {
    let valid = "\
# fair 1.0
pub record Config { entries: map[text, int], fallback: int }
  pub op resolved(self, other: Config, k: text) → int = match lookup(self.entries, k) | none → (match lookup(other.entries, k) | none → self.fallback + other.fallback | @v → v) | @v → v
  pub op combined(self, other: Config, k: text) → int = self.resolved(other, k) + 1
rule resolves_self_override must then ∀ b ∈ Config · ∀ o ∈ Config · ∀ k ∈ text · lookup(b.entries, k) ≠ none ⇒ b.resolved(o, k) = (match lookup(b.entries, k) | none → 0 | @v → v)
rule resolves_fallback_sum must then ∀ b ∈ Config · ∀ o ∈ Config · ∀ k ∈ text · lookup(b.entries, k) = none ∧ lookup(o.entries, k) = none ⇒ b.resolved(o, k) = b.fallback + o.fallback
rule combined_gt_resolved must then ∀ b ∈ Config · ∀ o ∈ Config · ∀ k ∈ text · b.combined(o, k) > b.resolved(o, k)
";
    let design = load_design(&[("project.fair", valid)]);
    let findings = check_codes(&design);
    assert!(
        findings.is_empty(),
        "valid quantified map laws over inherent op must check clean: {findings:?}"
    );

    // False law: claims `b.resolved(o, k)` ignores `other.fallback` when both maps miss `k`.
    // Stated over quantified `b: Config, o: Config, k: text` (`via law`) AND as a nested rule
    // under `Config.resolved`: if the inherent op body were uninterpreted, neither would
    // produce a confirmed `steps.breaks` counterexample.
    let invalid = "\
# fair 1.0
pub record Config { entries: map[text, int], fallback: int }
  pub op resolved(self, other: Config, k: text) → int = match lookup(self.entries, k) | none → (match lookup(other.entries, k) | none → self.fallback + other.fallback | @v → v) | @v → v
    rule bad_nested_law must when lookup(self.entries, k) = none ∧ lookup(other.entries, k) = none then result = self.fallback
fn bad_quantified_law(b: Config, o: Config, k: text) = lookup(b.entries, k) = none ∧ lookup(o.entries, k) = none ⇒ b.resolved(o, k) = b.fallback
  via law
";
    let bad_design = load_design(&[("project.fair", invalid)]);
    let bad_findings = check_codes(&bad_design);
    let breaks_count = bad_findings
        .iter()
        .filter(|(code, _)| code == "steps.breaks")
        .count();
    assert_eq!(
        breaks_count, 2,
        "both false quantified law and false nested rule over inherent op must be refuted with steps.breaks: {bad_findings:?}"
    );
    assert!(
        !bad_findings
            .iter()
            .any(|(code, _)| code == "steps.undecided"),
        "false laws must produce confirmed counterexamples, not undecided: {bad_findings:?}"
    );
}

#[test]
fn inherent_op_supports_cases_postconditions_nested_rules_via_and_associated_calls() {
    let src = "\
# fair 1.0
use std.cost
pub record Counter { value: int }
  pub op zero() → Counter = Counter { value = 0 }
  pub op added(self, delta: int) → Counter = Counter { value = self.value + delta }
    via must_use
    via restrict { callers = { \"api\" } }
    via cost.budget { all = true }
    rule delta_matches must then result.value = self.value + delta
  pub op clamped(self, hi: int) → int ∈ int where hi ≥ 0 ⇒ self ≥ 0 ∧ self ≤ hi
pub enum Action = inc { step: int } | noop
  pub op delta(self) → int
    | inc { @step } → step
    | noop → 0
  pub op default_action() → Action = noop
rule zero_is_zero must then Counter.zero().value = 0
rule receiver_and_qualified_agree must then ∀ c ∈ Counter · ∀ d ∈ int · c.added(d).value = c.value + d ∧ Counter.added(c, d).value = c.value + d
rule clamped_non_negative must then ∀ c ∈ Counter · ∀ hi ∈ int · hi ≥ 0 ⇒ c.clamped(hi) ≥ 0
rule noop_delta_zero must then Action.default_action().delta() = 0
rule inc_delta_matches must then ∀ n ∈ int · (inc { step = n }).delta() = n
";
    let design = load_design(&[("project.fair", src)]);
    let findings = check_codes(&design);
    assert!(
        findings.is_empty(),
        "cases, postconditions, nested rules, via, and associated calls must check clean: {findings:?}"
    );

    // Nested rule that is false must fire `steps.breaks`.
    let bad_nested = "\
# fair 1.0
pub record Counter { value: int }
  pub op added(self, delta: int) → Counter = Counter { value = self.value + delta }
    rule wrong_sum must then result.value = self.value
";
    let bad_findings = check_codes(&load_design(&[("project.fair", bad_nested)]));
    assert!(
        bad_findings.iter().any(|(code, _)| code == "steps.breaks"),
        "false nested rule under inherent op must fire steps.breaks: {bad_findings:?}"
    );
}

#[test]
fn inherent_op_rejects_collisions_bad_writes_and_private_leaks() {
    // 1. Field vs inherent op name collision (own field).
    let own_field_collision = "\
# fair 1.0
record Item { size: int }
  op size(self) → int = self.size
";
    let f1 = check_codes(&load_design(&[("project.fair", own_field_collision)]));
    assert!(
        f1.iter().any(|(code, _)| code == "names.twice"),
        "expected names.twice for field/op collision: {f1:?}"
    );

    // 2. Spread field vs inherent op name collision.
    let spread_field_collision = "\
# fair 1.0
record Base { id: int }
record Derived { ...Base, tag: text }
  op id(self) → int = self.id
";
    let f2 = check_codes(&load_design(&[("project.fair", spread_field_collision)]));
    assert!(
        f2.iter().any(|(code, _)| code == "names.twice"),
        "expected names.twice for spread-field/op collision: {f2:?}"
    );

    // 3. Inherent op vs `provides` interface op name collision.
    let provides_collision = "\
# fair 1.0
interface Metric
  op score() → int
record Widget { n: int }
  op score(self) → int = self.n
  provides Metric
    op score = this.n
";
    let f3 = check_codes(&load_design(&[("project.fair", provides_collision)]));
    assert!(
        f3.iter().any(|(code, _)| code == "types.provides"),
        "expected types.provides for provides/inherent op collision: {f3:?}"
    );

    // 4. Bad `writes` field path on stateful inherent op (both `self.nonexistent` and bare `nonexistent`).
    let bad_writes = "\
# fair 1.0
record Account { balance: int }
  op deposit(self, amt: int) writes self.nonexistent
";
    let f4 = check_codes(&load_design(&[("project.fair", bad_writes)]));
    assert!(
        f4.iter().any(|(code, _)| code == "names.unresolved"),
        "expected names.unresolved for bad writes field path: {f4:?}"
    );

    let bad_bare_writes = "\
# fair 1.0
record Account { balance: int }
  op deposit(self, amt: int) writes nonexistent
";
    let f4b = check_codes(&load_design(&[("project.fair", bad_bare_writes)]));
    assert!(
        f4b.iter().any(|(code, _)| code == "names.unresolved"),
        "expected names.unresolved for bad bare writes field path: {f4b:?}"
    );

    // 5. Private type leaked in `pub op` signature on a `pub record`.
    let private_leak = "\
# fair 1.0
record Secret { token: text }
pub record PublicApi { id: int }
  pub op leak(self) → Secret = Secret { token = \"x\" }
";
    let f5 = check_codes(&load_design(&[("project.fair", private_leak)]));
    assert!(
        f5.iter().any(|(code, _)| code == "names.private"),
        "expected names.private for private type in pub op signature: {f5:?}"
    );

    // 6. Private inherent op on a `pub record` MAY mention a private type.
    let private_ok = "\
# fair 1.0
record Secret { token: text }
pub record PublicApi { id: int }
  op internal_secret(self) → Secret = Secret { token = \"x\" }
";
    let f6 = check_codes(&load_design(&[("project.fair", private_ok)]));
    assert!(
        !f6.iter().any(|(code, _)| code == "names.private"),
        "private inherent op may use private types: {f6:?}"
    );
}

#[test]
fn inherent_op_evaluates_in_fair_interp_on_record_and_enum() {
    let src = "\
# fair 1.0
pub record Pair { a: int, b: int }
  pub op make(x: int, y: int) → Pair = Pair { a = x, b = y }
  pub op total(self) → int = self.a + self.b
  pub op scaled(self, k: int) → int = (self.a + self.b) × k
pub enum Shape = square { side: int } | rect { w: int, h: int }
  pub op unit_square() → Shape = square { side = 1 }
  pub op area(self) → int
    | square { @side } → side × side
    | rect { @w, @h } → w × h
const c_pair_dot: int = Pair.make(3, 4).total()
const c_pair_qual: int = Pair.scaled(Pair.make(2, 5), 3)
const c_enum_dot: int = (rect { w = 4, h = 6 }).area()
const c_enum_assoc: int = Shape.unit_square().area()
const c_enum_qual: int = Shape.area(square { side = 5 })
";
    let design = load_design(&[("project.fair", src)]);
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");
    let stated = |name: &str| {
        let nn: NodeName = name.parse().expect("node name");
        let key = minted.resolve(&nn).expect("resolved key");
        minted
            .const_stated(key)
            .expect("const evaluates")
            .to_string()
    };
    assert_eq!(stated("c_pair_dot"), "7");
    assert_eq!(stated("c_pair_qual"), "21");
    assert_eq!(stated("c_enum_dot"), "24");
    assert_eq!(stated("c_enum_assoc"), "1");
    assert_eq!(stated("c_enum_qual"), "25");
}

#[test]
fn inherent_op_emits_typed_obligations_and_round_trips_ids_tsv() {
    let root = "# fair 1.0\n";
    let store = "\
# fair
pub record Ledger { balance: int }
  pub op credit(self, amt: int) → Ledger = Ledger { balance = self.balance + amt }
  op internal_check(self) → bool = self.balance ≥ 0
pub enum Status = open | closed
  pub op is_open(self) → bool
    | open → true
    | closed → false
record PrivateBox { n: int }
  pub op hidden_op(self) → int = self.n
";
    let design = load_design(&[("project.fair", root), ("store/ledger.fair", store)]);
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");

    // Verify the code is asked for pub ops on pub types, while private ops and ops on private
    // types are not.
    let obligations = minted.asked_obligations(&std::collections::BTreeSet::new());
    let asked: std::collections::BTreeSet<&str> = obligations
        .iter()
        .filter(|o| o.kind == ObligationKind::Branch)
        .map(|o| o.node.as_str())
        .collect();
    assert_eq!(
        asked,
        ["store.Ledger.credit", "store.Status.is_open"].into(),
        "unexpected ops asked of the code: {obligations:?}"
    );

    // Verify ids.tsv round-trip preserves exact NodeKey, PartKind::Op, parent, and Type.op path.
    let credit_name: NodeName = "store.Ledger.credit".parse().expect("node name");
    let ledger_name: NodeName = "store.Ledger".parse().expect("node name");
    let credit_key = minted.resolve(&credit_name).expect("credit key");
    let ledger_key = minted.resolve(&ledger_name).expect("ledger key");
    let credit_node = minted.node(credit_key).expect("credit node");
    assert_eq!(credit_node.kind, PartKind::Op);
    assert_eq!(credit_node.parent, Some(ledger_key));

    let texts = minted.files().texts();
    let reloaded_files: BTreeMap<DesignFile, DesignText> = texts
        .iter()
        .map(|(tf, text)| {
            let df = match tf {
                TextFile::Fair(p) => DesignFile::fair(p.clone()),
                TextFile::Ids => DesignFile::IDS,
            };
            (df, text.clone())
        })
        .collect();
    assert!(
        reloaded_files.contains_key(&DesignFile::IDS),
        "ids.tsv should be present in minted design"
    );
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    let std = Std::load(&declarations).expect("std loads");
    let reloaded = Design::load(&std, reloaded_files.into_iter().collect());
    assert_eq!(
        reloaded.resolve(&credit_name).ok(),
        Some(credit_key),
        "ids.tsv round-trip must preserve stable inherent op NodeKey"
    );
    let reloaded_node = reloaded.node(credit_key).expect("reloaded credit node");
    assert_eq!(reloaded_node.kind, PartKind::Op);
    assert_eq!(reloaded_node.parent, Some(ledger_key));
}

#[test]
fn inherent_op_state_reading_is_moment_indexed_across_steps() {
    // A contract/postcondition state-reading inherent op (`Probe.floor`) and a top-level fn
    // wrapping it (`wrapped_floor`) MUST be moment-indexed (`CallingOf::ReadsAt`) across a
    // step that mutates `shared`. If they were lowered as moment-independent `CallingOf::By`,
    // assuming the invariant in the pre-state would unsoundly prove it in the post-state!
    let direct_and_wrapped = "\
# fair 1.0
enum phase = idle | done
enum ev = tick
record holder { state: phase }
var h: holder
var shared: int
record Probe { bias: int }
  op total(self) → int = self.bias + shared
  op floor(self) → int ∈ int where self ≥ shared
fn wrapped_floor(p: Probe) → int = p.floor()
var probe: Probe
effect bump writes shared
  rule adds_one must then shared' := shared + 1
machine m over h.state on ev initial idle
  idle on tick → done do bump
  done on tick → idle
rule direct_total_bounded for m must then probe.total() ≤ 5
rule direct_floor_bounded for m must then probe.floor() ≤ 5
rule wrapped_floor_bounded for m must then wrapped_floor(probe) ≤ 5
";
    let findings = check_codes(&load_design(&[("project.fair", direct_and_wrapped)]));
    let broken: Vec<&str> = findings
        .iter()
        .filter(|(code, _)| code == "steps.breaks")
        .map(|(_, msg)| msg.as_str())
        .collect();
    assert_eq!(
        broken.len(),
        3,
        "all three state-reading invariants (direct body op, direct contract op, wrapped fn) must break across a mutating step, not falsely prove: {findings:?}"
    );
}

#[test]
fn inherent_op_cyclic_framed_ops_report_recursion_error() {
    // 1. Direct self-cycle on a framed inherent op.
    let self_cycle = "\
# fair 1.0
record Acc { n: int }
  op spin(self) writes self.n do self.spin()
";
    let f1 = check_codes(&load_design(&[("project.fair", self_cycle)]));
    assert!(
        f1.iter().any(|(code, _)| code == "types.recursion"),
        "self-cyclic framed inherent op must report types.recursion: {f1:?}"
    );

    // 2. Mutual cycle between an effect and a framed inherent op called from a machine rule
    //    (exercising both EffectCalls cycle detection and step.rs::named_calls recursion guard).
    let mutual_cycle = "\
# fair 1.0
enum phase = idle | done
enum ev = go
record Acc { state: phase, n: int }
  op ping(self) writes self.n do pong(self)
    rule calls_pong must then pong(self)
var acc: Acc
effect pong(a: Acc) writes a.n do a.ping()
  rule calls_ping must then a.ping()
machine m over acc.state on ev initial idle
  idle on go → done do acc.ping()
  done on go → stay
rule keeps_n for m must then acc.n' ≥ 0
";
    let f2 = check_codes(&load_design(&[("project.fair", mutual_cycle)]));
    assert!(
        f2.iter().any(|(code, _)| code == "types.recursion"),
        "mutual cycle between effect and framed inherent op must report types.recursion: {f2:?}"
    );
}

#[test]
fn inherent_op_degenerate_bodies_trigger_shapes_degenerate_fn() {
    let const_bool = "\
# fair 1.0
pub record Flag { n: int }
  pub op always_true(self) → bool = true
";
    let f1 = check_codes(&load_design(&[("project.fair", const_bool)]));
    assert!(
        f1.iter().any(|(code, _)| code == "shapes.degenerate_fn"),
        "constant-bool inherent op must trigger shapes.degenerate_fn: {f1:?}"
    );

    let unused_param = "\
# fair 1.0
pub record Flag { n: int }
  pub op ignores_arg(self, extra: int) → int = self.n
";
    let f2 = check_codes(&load_design(&[("project.fair", unused_param)]));
    assert!(
        f2.iter().any(|(code, _)| code == "shapes.degenerate_fn"),
        "inherent op with unused parameter must trigger shapes.degenerate_fn: {f2:?}"
    );
}

#[test]
fn inherent_op_accepts_via_observed_and_observed_fact() {
    let src = "\
# fair 1.0
use std.observed
component ext
  via observed.outside
pub record Clock { epoch: int }
  pub op now(self) → int
    via observed.observed { of = ext }
  pub op drift(self) → int ∈ int where self ≥ 0
    via observed.fact { of = ext, source = \"clock contract\" }
";
    let findings = check_codes(&load_design(&[("project.fair", src)]));
    assert!(
        findings.is_empty(),
        "via observed and via observed.fact on inherent ops must check clean: {findings:?}"
    );
}

#[test]
fn inherent_op_generics_collisions_frame_violations_aliases_and_opaque_leaks() {
    // 1. Generic record, generic enum, and generic inherent op.
    let generics = "\
# fair 1.0
pub record Wrapper[T] { val: T }
  pub op get(self) → T = self.val
  pub op pick[U](self, fallback: U) → U = fallback
pub enum Maybe[T] = some { item: T } | empty
  pub op unwrap_or(self, fallback: T) → T
    | some { @item } → item
    | empty → fallback
rule wrapper_get must then ∀ x ∈ int · (Wrapper { val = x }).get() = x
rule maybe_some must then ∀ x ∈ int · ∀ y ∈ int · (some { item = x }).unwrap_or(y) = x
rule maybe_empty must then ∀ y ∈ int · (empty: Maybe[int]).unwrap_or(y) = y
const picked: text = (Wrapper { val = 1 }).pick(\"ok\")
";
    let g_design = load_design(&[("project.fair", generics)]);
    let g_findings = check_codes(&g_design);
    assert!(
        !g_findings.iter().any(|(c, _)| c.starts_with("types.")
            || c.starts_with("names.")
            || c.starts_with("steps.")),
        "generic records/enums and generic inherent ops must check cleanly: {g_findings:?}"
    );

    // 2. Transparent type alias rejects inherent op; opaque type accepts inherent op.
    let transparent_alias = "\
# fair 1.0
record Base { n: int }
type Alias = Base
  op val(self) → int = self.n
";
    let f_alias = check_codes(&load_design(&[("project.fair", transparent_alias)]));
    assert!(
        f_alias.iter().any(|(code, _)| code == "types.form"),
        "inherent op on transparent type alias must fail with types.form: {f_alias:?}"
    );

    let opaque_type = "\
# fair 1.0
use std.observed
component ext
  via observed.outside
pub type Token
  pub op score(self) → int
    via observed.observed { of = ext }
";
    let f_opaque = check_codes(&load_design(&[("project.fair", opaque_type)]));
    assert!(
        f_opaque.is_empty(),
        "inherent op on opaque type must check cleanly: {f_opaque:?}"
    );

    // 3. Enum variant vs inherent op name collision -> names.twice.
    let variant_collision = "\
# fair 1.0
enum Kind = active | idle
  op active(self) → bool = self is active
";
    let f_var = check_codes(&load_design(&[("project.fair", variant_collision)]));
    assert!(
        f_var.iter().any(|(code, _)| code == "names.twice"),
        "enum variant vs inherent op collision must fail with names.twice: {f_var:?}"
    );

    // 4. Stateful inherent op nested rule writing an unframed field -> types.writes.
    let unframed_write = "\
# fair 1.0
record Bank { balance: int, fee: int }
  op charge(self, amt: int) writes self.balance
    rule sets_both must then self.balance' := self.balance - amt ∧ self.fee' := amt
";
    let f_write = check_codes(&load_design(&[("project.fair", unframed_write)]));
    assert!(
        f_write.iter().any(|(code, _)| code == "types.writes"),
        "nested rule priming field omitted from inherent op writes must fail with types.writes: {f_write:?}"
    );

    // 5. Private-type leak in pub op parameter AND on pub opaque record -> names.private.
    let param_leak = "\
# fair 1.0
record Secret { token: text }
pub opaque record Vault { secret_id: int }
  pub op accept(self, s: Secret) → int = self.secret_id + length(s.token)
";
    let f_leak = check_codes(&load_design(&[("project.fair", param_leak)]));
    assert!(
        f_leak.iter().any(|(code, _)| code == "names.private"),
        "private type in pub op parameter on pub opaque record must fail with names.private: {f_leak:?}"
    );
}
