//! Concrete vector synthesis tests for maps, sets, deep nested records, cycles,
//! round-trip parse+eval fidelity, and bounded runtime.

use std::time::Instant;

use fair_base::{NodeKey, Plainly};
use fair_interp::eval::Eval;
use fair_interp::vectors::{SynthesizedVector, VectorHooks, synthesize_vectors};
use fair_sema::model::declared::kind;
use fair_syntax::NodeRef;

use crate::common::{ModelDesign, design as load_design};

struct EmptyHooks;

impl VectorHooks for EmptyHooks {
    fn keyed(&self, _at: NodeRef) -> Option<NodeKey> {
        None
    }

    fn is_trivial_const_fn(&self, _key: NodeKey) -> bool {
        false
    }

    fn whole_source(&self, _key: NodeKey) -> Option<&str> {
        None
    }

    fn reads_under(&self, _key: NodeKey) -> Vec<NodeKey> {
        Vec::new()
    }

    fn expression(&self, _at: NodeRef) -> Option<String> {
        None
    }
}

fn clean_design(src: &str) -> ModelDesign {
    let text = format!("# fair\n{src}");
    let d = load_design(&[("a/x.fair", &text)]);
    let diags: Vec<String> = d
        .diags()
        .into_iter()
        .map(|d| d.what().to_string())
        .collect();
    assert_eq!(diags, Vec::<String>::new(), "test design must be clean");
    d
}

/// Round-trips every synthesized vector by embedding each `vec.call.expr` as a probe `fn`
/// (matching `Design::eval_exprs_in`), parsing + elaborating + evaluating it through
/// `fair-interp`, and asserting exact equality with `vec.expected`.
fn assert_all_vectors_round_trip(base_src: &str, vectors: &[SynthesizedVector]) {
    use fair_base::Parts as _;
    assert!(
        !vectors.is_empty(),
        "expected at least one synthesized vector"
    );
    let mut probe = format!("# fair\n{base_src}\n");
    for (idx, vec) in vectors.iter().enumerate() {
        use std::fmt::Write as _;
        writeln!(
            probe,
            "fn rt_probe_{idx}(rt_unit: bool) = (({}) = ({}))",
            vec.call.expr, vec.call.expr
        )
        .expect("write probe");
    }
    let probed = load_design(&[("a/x.fair", &probe)]);
    let diags: Vec<String> = probed
        .diags()
        .into_iter()
        .map(|d| d.what().to_string())
        .collect();
    assert_eq!(
        diags,
        Vec::<String>::new(),
        "every synthesized vector expr must parse and typecheck cleanly:\n{probe}"
    );
    let mut eval = Eval::over(probed.interpreted());
    for (idx, vec) in vectors.iter().enumerate() {
        let fname = format!("rt_probe_{idx}");
        let func = probed
            .modelled()
            .declared_by_design::<kind::Fn>()
            .find(|f| f.name().as_str() == fname)
            .expect("probe fn declared");
        let sound = probed
            .modelled()
            .bodies()
            .open(func.id())
            .ok()
            .flatten()
            .expect("probe fn sound");
        let target = sound
            .root()
            .form()
            .all_parts()
            .into_iter()
            .next()
            .expect("equality LHS term");
        let val = eval
            .value(target)
            .unwrap_or_else(|e| panic!("round-trip eval failed for `{}`: {e:?}", vec.call.expr));
        let actual = Plainly(&val.said()).to_string();
        assert_eq!(
            actual, vec.expected,
            "round-trip value mismatch for `{}` (vector {})",
            vec.call.expr, vec.call.id
        );
    }
}

#[test]
fn synth_map_generates_empty_distinct_singletons_and_two_key_maps() {
    let src = "\
use std.sets
pub fn map_summary(m: map[text, int]) → list[int] = [length(sets.keys(m)), match lookup(m, \"\") | none → -1 | @v → v]
pub fn id_map(m: map[text, int]) → map[text, int] = m
";
    let d = clean_design(src);
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);
    let id_vecs: Vec<&SynthesizedVector> =
        vecs.iter().filter(|v| v.call.node == "a.id_map").collect();
    assert!(
        id_vecs.len() >= 4,
        "expected >= 4 map vectors for id_map, got {}: {id_vecs:#?}",
        id_vecs.len()
    );
    assert!(
        id_vecs.iter().any(|v| v.expected == "{}"),
        "must synthesize empty map {{}}: {id_vecs:#?}"
    );
    // Two distinct singleton maps under the same key (k0 -> v0 and k0 -> v1).
    let singletons: Vec<&SynthesizedVector> = id_vecs
        .iter()
        .copied()
        .filter(|v| {
            v.expected.starts_with('{') && v.expected.contains(':') && !v.expected.contains(',')
        })
        .collect();
    assert!(
        singletons.len() >= 2,
        "must synthesize >= 2 distinct singleton maps (k0 -> v0 and k0 -> v1): {id_vecs:#?}"
    );
    // Check that two singletons share the same key with different values.
    let same_key_diff_val = singletons.iter().enumerate().any(|(i, a)| {
        let ka = a.expected.split(':').next();
        singletons[i + 1..].iter().any(|b| {
            let kb = b.expected.split(':').next();
            ka == kb && a.expected != b.expected
        })
    });
    assert!(
        same_key_diff_val,
        "must synthesize same-key different-value singletons for 3-way diffs: {singletons:#?}"
    );
    // At least one 2-distinct-key map.
    assert!(
        id_vecs.iter().any(|v| v.expected.contains(", ")),
        "must synthesize a 2-distinct-key map: {id_vecs:#?}"
    );
    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn synth_set_generates_empty_distinct_singletons_and_two_element_sets() {
    let src = "\
use std.sets
pub fn set_diff_kind(a: set[int], b: set[int]) → list[int] = [length(a ∖ b), length(a ∩ b), length(a ∪ b)]
pub fn id_set(s: set[int]) → set[int] = s
";
    let d = clean_design(src);
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);
    let id_vecs: Vec<&SynthesizedVector> =
        vecs.iter().filter(|v| v.call.node == "a.id_set").collect();
    assert!(
        id_vecs.iter().any(|v| v.expected == "{}"),
        "must synthesize empty set: {id_vecs:#?}"
    );
    let singletons: Vec<&SynthesizedVector> = id_vecs
        .iter()
        .copied()
        .filter(|v| v.expected != "{}" && !v.expected.contains(','))
        .collect();
    assert!(
        singletons.len() >= 2,
        "must synthesize >= 2 distinct singleton sets {{x0}} and {{x1}}: {id_vecs:#?}"
    );
    assert!(
        id_vecs.iter().any(|v| v.expected.contains(", ")),
        "must synthesize 2-element set {{x0, x1}}: {id_vecs:#?}"
    );
    // set_diff_kind must observe disjoint non-empty sets ([1, 0, 2]) as well as overlapping sets.
    let diff_vecs: Vec<&SynthesizedVector> = vecs
        .iter()
        .filter(|v| v.call.node == "a.set_diff_kind")
        .collect();
    assert!(
        diff_vecs.iter().any(|v| v.expected == "[1, 0, 2]"),
        "expected disjoint non-empty singleton sets to produce [1, 0, 2]: {diff_vecs:#?}"
    );
    assert!(
        diff_vecs.iter().any(|v| v.expected == "[0, 1, 1]"),
        "expected equal singleton sets to produce [0, 1, 1]: {diff_vecs:#?}"
    );
    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn deeply_nested_table_of_map_of_records_synthesizes_non_trivial_merge_vectors_and_round_trips() {
    // Mirrors TiesTable (depth 6+):
    // Table -> map[TieKey, Row] -> Row -> Tie -> TieHolder -> Link -> LinkShape -> CodeAt -> FileAt -> NodeKey/NonEmpty
    let src = "\
use std.sets
pub type NodeKey = text where length(self) = 8
pub type NonEmpty = text where self ≠ \"\"
pub type Pos = int where self ≥ 1
pub enum CodeRole = carries | places | tests
pub enum TieRole = carries | places | tests | page
pub enum Recorder = host | worker
pub record FileAt { deliverable: NodeKey, path: NonEmpty }
pub record CodeAt { file: FileAt, item: NonEmpty? }
pub enum LinkShape = code { role: CodeRole, at: CodeAt } | no_code
pub record Link { inner: LinkShape }
pub enum TieHolder = node { key: NodeKey, link: Link } | nothing { file: FileAt }
pub record Tie { holder: TieHolder, recorder: Recorder, reason: NonEmpty? }
pub enum KeyTarget = code { file: FileAt } | `none`
pub record TieKey { node: NodeKey?, target: KeyTarget, item: NonEmpty?, role: TieRole }
pub record Row { key: TieKey, tie: Tie, line: Pos? }
pub record Table { rows: map[TieKey, Row] }
pub record MergeOut {
  base_n: int,
  ours_n: int,
  theirs_n: int,
  common_n: int,
  ours_changed: bool,
  theirs_changed: bool,
  conflict: bool
}
pub fn merge_tables(base: Table, ours: Table, theirs: Table) → MergeOut = MergeOut {
  base_n = length(sets.keys(base.rows)),
  ours_n = length(sets.keys(ours.rows)),
  theirs_n = length(sets.keys(theirs.rows)),
  common_n = length(sets.keys(ours.rows) ∩ sets.keys(theirs.rows)),
  ours_changed = ours.rows ≠ base.rows,
  theirs_changed = theirs.rows ≠ base.rows,
  conflict = ours.rows ≠ base.rows ∧ theirs.rows ≠ base.rows ∧ ours.rows ≠ theirs.rows
}
";
    let d = clean_design(src);
    let start = Instant::now();
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs_f64() < 1.0,
        "deep map/record synthesis took too long: {elapsed:?}"
    );

    let merge_vecs: Vec<&SynthesizedVector> = vecs
        .iter()
        .filter(|v| v.call.node == "a.merge_tables")
        .collect();
    let non_trivial: Vec<&SynthesizedVector> = merge_vecs
        .iter()
        .copied()
        .filter(|v| {
            v.call.expr.contains(':')
                && (v.expected.contains("ours_n` = 1")
                    || v.expected.contains("ours_n` = 2")
                    || v.expected.contains("theirs_n` = 1")
                    || v.expected.contains("theirs_n` = 2")
                    || v.expected.contains("base_n` = 1")
                    || v.expected.contains("base_n` = 2"))
        })
        .collect();
    assert!(
        non_trivial.len() >= 4,
        "expected >= 4 non-trivial covering vectors for deep merge_tables, got {} (all {}): {merge_vecs:#?}",
        non_trivial.len(),
        merge_vecs.len()
    );
    // Must synthesize multi-entry (2-key) tables AND 3-way conflict scenarios!
    assert!(
        merge_vecs.iter().any(|v| {
            v.expected.contains("ours_n` = 2")
                || v.expected.contains("theirs_n` = 2")
                || v.expected.contains("base_n` = 2")
        }),
        "must synthesize 2-entry nested tables: {merge_vecs:#?}"
    );
    assert!(
        merge_vecs
            .iter()
            .any(|v| v.expected.contains("conflict` = true")),
        "must synthesize a 3-way conflict scenario (ours != base, theirs != base, ours != theirs): {merge_vecs:#?}"
    );
    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn recursive_types_terminate_cleanly_and_round_trip() {
    let src = "\
pub enum Expr = lit { n: int } | add { l: Expr, r: Expr }
pub record Chain { head: int, tail: Chain? }
pub fn expr_tag(e: Expr) → int
  | Expr.lit { @n } → n
  | Expr.add { etc } → -1
pub fn chain_head(c: Chain) → int = c.head
";
    let d = clean_design(src);
    let start = Instant::now();
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);
    assert!(
        start.elapsed().as_secs_f64() < 1.0,
        "recursive synthesis must terminate immediately"
    );
    assert!(
        vecs.iter().any(|v| v.call.node == "a.expr_tag"),
        "recursive enum with base variant must synthesize vectors: {vecs:#?}"
    );
    assert!(
        vecs.iter().any(|v| v.call.node == "a.chain_head"),
        "recursive optional record must synthesize vectors: {vecs:#?}"
    );
    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn sum_types_with_maps_and_sets_disambiguate_empty_braces_and_round_trip() {
    let src = "\
use std.sets
pub fn map_or_text(x: map[text, int] ∪ text) → text
  | @m ∈ map[text, int] → (match length(sets.keys(m)) | 0 → \"empty_map\" | _ → \"nonempty_map\")
  | @t ∈ text → \"text\"
pub fn map_or_set(x: map[text, int] ∪ set[int]) → text
  | @m ∈ map[text, int] → (match length(sets.keys(m)) | 0 → \"empty_map\" | _ → \"nonempty_map\")
  | @s ∈ set[int] → (match length(s) | 0 → \"empty_set\" | _ → \"nonempty_set\")
";
    let d = clean_design(src);
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);

    let mt: Vec<&SynthesizedVector> = vecs
        .iter()
        .filter(|v| v.call.node == "a.map_or_text")
        .collect();
    assert!(
        mt.iter()
            .any(|v| v.call.expr == "map_or_text({})" && v.expected == "\"empty_map\""),
        "map[text, int] ∪ text must emit {{}} for empty map arm: {mt:#?}"
    );
    assert!(
        mt.iter().any(|v| v.expected == "\"nonempty_map\""),
        "map[text, int] ∪ text must emit non-empty map arm: {mt:#?}"
    );
    assert!(
        mt.iter().any(|v| v.expected == "\"text\""),
        "map[text, int] ∪ text must emit text arm: {mt:#?}"
    );

    let ms: Vec<&SynthesizedVector> = vecs
        .iter()
        .filter(|v| v.call.node == "a.map_or_set")
        .collect();
    assert!(
        ms.iter()
            .any(|v| v.call.expr == "map_or_set({})" && v.expected == "\"empty_set\""),
        "map[text, int] ∪ set[int] must emit {{}} for empty set arm: {ms:#?}"
    );
    assert!(
        ms.iter().any(|v| v.expected == "\"nonempty_map\""),
        "map[text, int] ∪ set[int] must emit non-empty map literal for map arm: {ms:#?}"
    );
    assert!(
        ms.iter().any(|v| v.expected == "\"nonempty_set\""),
        "map[text, int] ∪ set[int] must emit non-empty set arm: {ms:#?}"
    );
    assert!(
        !ms.iter().any(|v| v.expected == "\"empty_map\""),
        "map[text, int] ∪ set[int] must not emit ambiguous {{}} for empty map arm: {ms:#?}"
    );

    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn deeply_nested_table_inherent_op_merged_synthesizes_non_trivial_covering_vectors_and_round_trips()
{
    // Mirrors TiesTable (depth 6+) with a pure instance inherent `pub op merged(self, ours, theirs)`.
    let src = "\
use std.sets
pub type NodeKey = text where length(self) = 8
pub type NonEmpty = text where self ≠ \"\"
pub type Pos = int where self ≥ 1
pub enum CodeRole = carries | places | tests
pub enum TieRole = carries | places | tests | page
pub enum Recorder = host | worker
pub record FileAt { deliverable: NodeKey, path: NonEmpty }
pub record CodeAt { file: FileAt, item: NonEmpty? }
pub enum LinkShape = code { role: CodeRole, at: CodeAt } | no_code
pub record Link { inner: LinkShape }
pub enum TieHolder = node { key: NodeKey, link: Link } | nothing { file: FileAt }
pub record Tie { holder: TieHolder, recorder: Recorder, reason: NonEmpty? }
pub enum KeyTarget = code { file: FileAt } | `none`
pub record TieKey { node: NodeKey?, target: KeyTarget, item: NonEmpty?, role: TieRole }
pub record Row { key: TieKey, tie: Tie, line: Pos? }
pub record MergeOut {
  base_n: int,
  ours_n: int,
  theirs_n: int,
  common_n: int,
  ours_changed: bool,
  theirs_changed: bool,
  conflict: bool
}
pub record Table { rows: map[TieKey, Row] }
  pub op merged(self, ours: Table, theirs: Table) → MergeOut = MergeOut {
    base_n = length(sets.keys(self.rows)),
    ours_n = length(sets.keys(ours.rows)),
    theirs_n = length(sets.keys(theirs.rows)),
    common_n = length(sets.keys(ours.rows) ∩ sets.keys(theirs.rows)),
    ours_changed = ours.rows ≠ self.rows,
    theirs_changed = theirs.rows ≠ self.rows,
    conflict = ours.rows ≠ self.rows ∧ theirs.rows ≠ self.rows ∧ ours.rows ≠ theirs.rows
  }
";
    let d = clean_design(src);
    let start = Instant::now();
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);
    let elapsed = start.elapsed();
    assert!(
        elapsed.as_secs_f64() < 1.0,
        "deep inherent op synthesis took too long: {elapsed:?}"
    );

    let merge_vecs: Vec<&SynthesizedVector> = vecs
        .iter()
        .filter(|v| v.call.node == "a.Table.merged")
        .collect();
    assert!(
        merge_vecs
            .iter()
            .all(|v| v.call.expr.starts_with("Table.merged(")),
        "expected qualified `Table.merged(...)` expressions: {merge_vecs:#?}"
    );
    let non_trivial: Vec<&SynthesizedVector> = merge_vecs
        .iter()
        .copied()
        .filter(|v| {
            v.call.expr.contains(':')
                && (v.expected.contains("ours_n` = 1")
                    || v.expected.contains("ours_n` = 2")
                    || v.expected.contains("theirs_n` = 1")
                    || v.expected.contains("theirs_n` = 2")
                    || v.expected.contains("base_n` = 1")
                    || v.expected.contains("base_n` = 2"))
        })
        .collect();
    assert!(
        non_trivial.len() >= 4,
        "expected >= 4 non-trivial covering vectors for Table.merged, got {} (all {}): {merge_vecs:#?}",
        non_trivial.len(),
        merge_vecs.len()
    );
    assert!(
        merge_vecs.iter().any(|v| {
            v.expected.contains("ours_n` = 2")
                || v.expected.contains("theirs_n` = 2")
                || v.expected.contains("base_n` = 2")
        }),
        "must synthesize 2-entry nested tables for Table.merged: {merge_vecs:#?}"
    );
    assert!(
        merge_vecs
            .iter()
            .any(|v| v.expected.contains("conflict` = true")),
        "must synthesize a 3-way conflict scenario for Table.merged: {merge_vecs:#?}"
    );
    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn inherent_op_associated_and_enum_cases_synthesize_and_round_trip() {
    let src = "\
use std.sets
pub record Bag { items: map[text, int] }
  pub op empty() → Bag = Bag { items = {} }
  pub op single(k: text, v: int) → Bag = Bag { items = { k: v } }
  pub op `count`(self) → int = length(sets.keys(self.items))
pub enum Shape = square { side: int } | rect { w: int, h: int } | point
  pub op unit_square() → Shape = square { side = 1 }
  pub op area(self) → int
    | square { @side } → side × side
    | rect { @w, @h } → w × h
    | point → 0
";
    let d = clean_design(src);
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);

    let empty_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.Bag.empty")
        .collect();
    assert_eq!(
        empty_vecs.len(),
        1,
        "associated 0-arg op Bag.empty must emit 1 vector: {empty_vecs:#?}"
    );
    assert_eq!(empty_vecs[0].call.expr, "Bag.empty()");

    let single_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.Bag.single")
        .collect();
    assert!(
        single_vecs.len() >= 2,
        "associated parameterized op Bag.single must emit >= 2 vectors: {single_vecs:#?}"
    );
    assert!(
        single_vecs
            .iter()
            .all(|v| v.call.expr.starts_with("Bag.single(")),
        "Bag.single vectors must use qualified call syntax: {single_vecs:#?}"
    );

    let count_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.Bag.count")
        .collect();
    assert!(
        count_vecs.len() >= 3,
        "keyword-named op Bag.`count` must emit >= 3 distinct size vectors (0, 1, 2): {count_vecs:#?}"
    );
    assert!(
        count_vecs
            .iter()
            .all(|v| v.call.expr.starts_with("Bag.`count`(")),
        "keyword-named op must escape identifier with backticks: {count_vecs:#?}"
    );

    let unit_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.Shape.unit_square")
        .collect();
    assert_eq!(
        unit_vecs.len(),
        1,
        "associated enum op Shape.unit_square must emit 1 vector: {unit_vecs:#?}"
    );
    assert_eq!(unit_vecs[0].call.expr, "Shape.unit_square()");

    let area_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.Shape.area")
        .collect();
    assert!(
        area_vecs.len() >= 2,
        "enum instance op Shape.area must emit >= 2 distinct vectors (zero and non-zero areas): {area_vecs:#?}"
    );
    assert!(
        area_vecs.iter().any(|v| v.expected == "0") && area_vecs.iter().any(|v| v.expected != "0"),
        "Shape.area must cover both 0 and non-zero areas: {area_vecs:#?}"
    );

    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn inherent_op_skips_private_framed_postcondition_hole_and_generic_ops() {
    let src = "\
var shared_count: int
pub type OpaqueHandle
pub record Counter { value: int }
  pub op doubled(self) → int = self.value + self.value
  op private_double(self) → int = self.value + self.value
  pub op bump(self, delta: int) writes shared_count
  pub op clamped(self, hi: int) → int ∈ int where self ≥ 0 ∧ self ≤ hi
  pub op free_choice(self) → int ∈ int
  pub op unimplemented(self) → int = ?
  pub op with_type_param[T](self, x: T) → int = self.value
  pub op takes_opaque(self, h: OpaqueHandle) → int = self.value
record PrivateBox { n: int }
  pub op hidden_op(self) → int = self.n
pub record GenericBox[T] { inner: T }
  pub op tag(self) → int = 1
";
    let d = clean_design(src);
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);
    let nodes: Vec<&str> = vecs.iter().map(|v| v.call.node.as_str()).collect();

    assert!(
        nodes.iter().all(|&n| n == "a.Counter.doubled"),
        "only pure concrete pub inherent op `a.Counter.doubled` should emit vectors, got: {nodes:?}"
    );
    assert!(
        !vecs.is_empty(),
        "a.Counter.doubled must still synthesize vectors"
    );
    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn skips_outside_code_and_refined_postcondition_ops_while_keeping_refined_and_keyword_ops() {
    let src = "\
use std.observed
use std.world
component ext
  via observed.outside
pub type NonNeg = int where self ≥ 0
pub record Clock { epoch: NonNeg }
  pub op clamped(self, i: NonNeg) → NonNeg = match self.epoch < i | true → i | false → self.epoch
  pub op refined_post(self, hi: NonNeg) → NonNeg ∈ int where self ≥ 0 ∧ self ≤ hi
  pub op obs_body(self) → int = self.epoch + 1
    via observed.observed { of = ext }
  pub op obs_fact_body(self) → int = self.epoch + 2
    via observed.fact { of = ext, source = \"clock\" }
  pub op obs_fact_post(self) → int ∈ int where self ≥ 0
    via observed.fact { of = ext, source = \"clock\" }
  pub op below_op(self) → int = self.epoch + 3
    via world.below
pub record BelowType { n: int }
  via world.below
  pub op inherited_below(self) → int = self.n + 1
pub fn obs_fn(x: int) → int = x + 1
  via observed.observed { of = ext }
pub fn fact_fn(x: int) → int = x + 2
  via observed.fact { of = ext, source = \"clock\" }
pub fn below_fn(x: int) → int = x + 3
  via world.below
pub record `match` { `type`: int }
  pub op `count`(self) → int = self.`type` + 1
pub enum `where` = `none` | `in` { `use`: int }
  pub op `fn`(self) → int
    | `none` → 0
    | `in` { @`use` } → `use` + 10
";
    let d = clean_design(src);
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);
    let nodes: Vec<&str> = vecs.iter().map(|v| v.call.node.as_str()).collect();

    assert!(
        nodes
            .iter()
            .all(|&n| n == "a.Clock.clamped" || n == "a.match.count" || n == "a.where.fn"),
        "outside-code and refined-postcondition declarations must be skipped; got: {nodes:?}"
    );
    let clamped_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.Clock.clamped")
        .collect();
    assert!(
        clamped_vecs.len() >= 2,
        "pure refined-param + refined-return inherent op must synthesize covering vectors: {clamped_vecs:#?}"
    );
    let kw_rec_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.match.count")
        .collect();
    assert!(
        kw_rec_vecs.len() >= 2,
        "keyword-named record owner + keyword-named op must synthesize vectors: {kw_rec_vecs:#?}"
    );
    assert!(
        kw_rec_vecs.iter().all(|v| v
            .call
            .expr
            .starts_with("`match`.`count`(`match` { `type` = ")),
        "keyword-named record owner, op, and field must be backtick-escaped: {kw_rec_vecs:#?}"
    );
    let kw_enum_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.where.fn")
        .collect();
    assert!(
        kw_enum_vecs.len() >= 2,
        "keyword-named enum owner + keyword-named op must synthesize vectors: {kw_enum_vecs:#?}"
    );
    assert!(
        kw_enum_vecs
            .iter()
            .all(|v| v.call.expr.starts_with("`where`.`fn`(`where`.")),
        "keyword-named enum owner, op, and variants must be backtick-escaped: {kw_enum_vecs:#?}"
    );
    assert_all_vectors_round_trip(src, &vecs);
}

#[test]
fn synthesizes_refined_records_with_cross_field_where_and_rejects_invalid_inputs() {
    let src = "\
use std.strings { contains, ends_with }
pub type NonNeg = int where self ≥ 0
pub record Cell {
  text: (text where length(self) > 0 ∧ trim(self) = self ∧ ¬ contains(self, \"\\n\"))
}
pub fn is_plain_steps(raw: text) → bool = (
  length(raw) > 0
  ∧ ¬ starts_with(raw, \"/\")
  ∧ ¬ ends_with(raw, \"/\")
  ∧ ¬ contains(raw, \"//\")
  ∧ ¬ contains(raw, \"..\")
  ∧ ¬ contains(raw, \"\\n\")
  ∧ raw ≠ \".\"
)
pub type PlainSteps = text where is_plain_steps(self)
pub record RepoDir { steps: PlainSteps?, depth: NonNeg } where (
  match steps
  | none → depth = 0
  | @s → (¬ contains(s, \"/\") ⇒ depth = 1) ∧ (contains(s, \"/\") ⇒ depth ≥ 2)
)
pub fn cell_len(c: Cell) → NonNeg = length(c.text)
pub fn dir_depth(d: RepoDir) → NonNeg = d.depth
";
    let d = clean_design(src);
    let vecs = synthesize_vectors(d.interpreted(), &EmptyHooks);

    let cell_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.cell_len")
        .collect();
    assert!(
        !cell_vecs.is_empty(),
        "expected vectors for a.cell_len, got none"
    );
    for v in &cell_vecs {
        assert!(
            !v.call.expr.contains("Cell { text = \"\" }"),
            "must never synthesize empty Cell: {}",
            v.call.expr
        );
    }

    let dir_vecs: Vec<_> = vecs
        .iter()
        .filter(|v| v.call.node == "a.dir_depth")
        .collect();
    assert!(
        dir_vecs.len() >= 2,
        "expected both top (none, 0) and nested (non-empty, >=1) RepoDir vectors, got: {dir_vecs:#?}"
    );
    assert!(
        dir_vecs.iter().any(|v| v.expected == "0"),
        "expected top RepoDir (depth 0): {dir_vecs:#?}"
    );
    assert!(
        dir_vecs.iter().any(|v| v.expected == "1"),
        "expected single-step RepoDir (depth 1): {dir_vecs:#?}"
    );
    for v in &dir_vecs {
        assert!(
            !v.call.expr.contains("steps = none, depth = 1")
                && !v.call.expr.contains("steps = none, depth = 2")
                && !v.call.expr.contains("steps = \"\""),
            "must never synthesize invalid RepoDir: {}",
            v.call.expr
        );
    }
    assert_all_vectors_round_trip(src, &vecs);
}

struct SourceHooks<'a> {
    key: NodeKey,
    src: &'a str,
}

impl VectorHooks for SourceHooks<'_> {
    fn keyed(&self, _at: NodeRef) -> Option<NodeKey> {
        Some(self.key)
    }

    fn is_trivial_const_fn(&self, _key: NodeKey) -> bool {
        false
    }

    fn whole_source(&self, _key: NodeKey) -> Option<&str> {
        Some(self.src)
    }

    fn reads_under(&self, _key: NodeKey) -> Vec<NodeKey> {
        Vec::new()
    }

    fn expression(&self, _at: NodeRef) -> Option<String> {
        None
    }
}

fn assert_no_opaque_or_private_leaks(vecs: &[SynthesizedVector]) {
    let nodes: Vec<&str> = vecs.iter().map(|v| v.call.node.as_str()).collect();
    for forbidden in [
        "a.SecretBox.make",
        "a.SecretBox.internal_size",
        "a.OuterBox.wrap",
        "a.UnconstructibleBox.peek",
        "a.RestrictedBox.internal_make",
        "a.RestrictedBox.peek",
        "a.restricted_helper",
        "a.RESTRICTED_CONST",
        "a.OBSERVED_CONST",
        "a.make_wrapper",
        "a.tag_is_alpha",
        "a.secret_list",
    ] {
        assert!(
            !nodes.contains(&forbidden),
            "opaque-output, unconstructible, restricted, or private op `{forbidden}` must not emit vectors; got: {vecs:#?}"
        );
    }
    for v in vecs {
        assert!(
            !v.call.expr.contains("SecretBox {")
                && !v.call.expr.contains("OuterBox {")
                && !v.call.expr.contains("UnconstructibleBox")
                && !v.call.expr.contains("RestrictedBox")
                && !v.expected.contains("SecretBox")
                && !v.expected.contains("OuterBox")
                && !v.expected.contains("UnconstructibleBox")
                && !v.expected.contains("RestrictedBox")
                && !v.call.expr.contains("HiddenPair")
                && !v.expected.contains("HiddenPair")
                && !v.call.expr.contains("HiddenTag")
                && !v.expected.contains("HiddenTag")
                && !v.expected.contains("OpenWrapper"),
            "vector `{}` leaked opaque or private internals: expr=`{}` expected=`{}`",
            v.call.id,
            v.call.expr,
            v.expected
        );
    }
}

#[test]
fn chains_public_opaque_constructors_skips_unconstructible_and_restricted_and_escapes_tabs() {
    let src = "\
use std.world
enum HiddenTag = alpha | beta
record HiddenPair { a: int, tag: HiddenTag }
pub opaque record SecretBox { inner: HiddenPair, n: int }
  pub op make(n: int) → SecretBox = SecretBox { inner = HiddenPair { a = n, tag = HiddenTag.alpha }, n }
  pub op size(self) → int = self.n
  pub op internal_size(self) → int = self.n
    via restrict { callers = { \"other.mod\" } }
pub fn restricted_helper(n: int) → int = n + 1
  via restrict { callers = { \"other.mod\" } }
pub const RESTRICTED_CONST: int = 42
  via restrict { callers = { \"other.mod\" } }
pub const OBSERVED_CONST: int = 99
  via world.below
pub opaque record OuterBox { inner: SecretBox, bump: int }
  pub op wrap(inner: SecretBox, bump: int) → OuterBox = OuterBox { inner, bump }
  pub op total(self) → int = self.inner.n + self.bump
pub opaque record UnconstructibleBox { inner: HiddenPair }
  pub op peek(self) → int = self.inner.a
pub opaque record RestrictedBox { inner: HiddenPair }
  pub op internal_make(n: int) → RestrictedBox = RestrictedBox { inner = HiddenPair { a = n, tag = HiddenTag.beta } }
    via restrict { callers = { \"other.mod\" } }
  pub op peek(self) → int = self.inner.a
pub record OpenWrapper { secret: SecretBox, n: int }
pub enum Choice = hidden { box: SecretBox } | blocked { box: UnconstructibleBox } | open { n: int }
pub fn pick_choice(c: Choice) → int = match c | Choice.hidden { @box } → box.n | Choice.blocked { @box } → box.inner.a | Choice.open { @n } → n
pub fn unwrap_wrapper(w: OpenWrapper) → int = w.n
pub fn make_wrapper(n: int) → OpenWrapper = OpenWrapper { secret = SecretBox.make(n), n }
fn tag_is_alpha(t: HiddenTag) → bool = t = HiddenTag.alpha
pub fn secret_list(n: int) → list[SecretBox] = [SecretBox.make(n)]
pub fn maybe_secret(flag: bool, n: int) → SecretBox? = match flag | true → SecretBox.make(n) | false → none
pub fn join_tab(left: text, right: text) → text = left ++ \"\\t\" ++ right
";
    let d = clean_design(src);
    let hooks = SourceHooks {
        key: "22222222".parse().expect("node key"),
        src: "let sample = \"k\\tv\"",
    };
    let vecs = synthesize_vectors(d.interpreted(), &hooks);
    assert_no_opaque_or_private_leaks(&vecs);
    let of = |node: &str| -> Vec<&SynthesizedVector> {
        vecs.iter().filter(|v| v.call.node == node).collect()
    };
    let size_vecs = of("a.SecretBox.size");
    assert!(
        size_vecs.len() >= 2
            && size_vecs
                .iter()
                .all(|v| v.call.expr.contains("SecretBox.make(")),
        "expected public-constructor vectors for SecretBox.size: {size_vecs:#?}"
    );
    let outer_vecs = of("a.OuterBox.total");
    assert!(
        outer_vecs.len() >= 2
            && outer_vecs
                .iter()
                .all(|v| v.call.expr.contains("OuterBox.wrap(SecretBox.make(")),
        "expected 2-round chained constructor vectors for OuterBox.total: {outer_vecs:#?}"
    );
    let wrapper_vecs = of("a.unwrap_wrapper");
    assert!(
        !wrapper_vecs.is_empty()
            && wrapper_vecs.iter().all(|v| v
                .call
                .expr
                .contains("OpenWrapper { secret = SecretBox.make(")),
        "expected public-constructor vectors for unwrap_wrapper: {wrapper_vecs:#?}"
    );
    let choice_vecs = of("a.pick_choice");
    assert!(
        choice_vecs
            .iter()
            .any(|v| v.call.expr.contains("Choice.open"))
            && choice_vecs.iter().any(|v| v
                .call
                .expr
                .contains("Choice.hidden { box = SecretBox.make("))
            && choice_vecs
                .iter()
                .all(|v| !v.call.expr.contains("Choice.blocked")),
        "expected constructible Choice.open and Choice.hidden vectors without unconstructible Choice.blocked: {choice_vecs:#?}"
    );
    let maybe_vecs = of("a.maybe_secret");
    assert!(
        !maybe_vecs.is_empty() && maybe_vecs.iter().all(|v| v.expected == "none"),
        "maybe_secret must emit observable `none` outputs and never SecretBox fields: {maybe_vecs:#?}"
    );
    assert!(
        vecs.iter()
            .any(|v| v.call.node == "a.join_tab" && v.call.expr.contains("k\\tv")),
        "extract_source_seeds must parse \\t source literals into tab-escaped vector arguments: {vecs:#?}"
    );
    assert_all_vectors_round_trip(src, &vecs);
}
