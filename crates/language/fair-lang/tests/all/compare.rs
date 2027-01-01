//! Soundness regression suite verifying `Design::compared` matches full
//! `Design::check` across semantic machine, refinement, progress, provision,
//! stated-law, attribute-inheritance, `via law`, reflection, ordering, unkeyed,
//! reached-scope, broken-flow, and `ids.tsv` boundaries.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use fair_base::{DesignFile, DesignPath, NodeKey, TextFile};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{
    ComparePath, Compared, Declarations, Design, DesignText, DoubtedTarget, EditRequest, Finding,
    NodeName, Std, Taken, WrittenText, fixture,
};

const UNRELATED_BROKEN: &str = "\
# fair
const bad_val: int = 0
rule r_unrelated_bad must then bad_val > 0
";

const ATTRS_ALLOW_TAG: &str = "\
# fair
pub enum tag = a | b | c
pub record allow { only: set[tag] }
  via attr { on = { folder, `section`, `record` } }
";

const API_DISK_STORE: &str = "\
# fair
use std.clock
pub interface Disk
  op Fetch(int) → int
pub interface Store
  op Peek(int) → int
    via clock.limit { most = 2s }
";

const SRV_DISK_STORE: &str = "\
# fair
use std.observed
use api { Disk, Store }
enum sst = ready
enum sev = tick
record srv { state: sst }
pub component disk
pub component store
  var s: srv
  machine sm over srv.state on sev initial ready
    ready on Store.Peek → stay do Disk.Fetch(input)
    ready on tick → stay
component user
  via observed.outside
flow user → store { tick, Store.Peek }
";

const SHARED_SERVE_OP: &str = "\
# fair
pub enum st = idle | busy
pub enum ev = go
pub record box { state: st }
pub interface S
  op Bump()
pub var total: int
pub effect put(n: int) writes total
  rule r_put must then total' := n
pub rule r_nonneg must then total ≥ 0
pub rule r_serve must when S.Bump then put(-1)
";

fn std_loaded() -> Std {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    Std::load(&declarations).expect("std loads")
}

fn path(text: &str) -> DesignPath {
    text.parse().expect("design path")
}

fn fair_file(text: &str) -> DesignFile {
    DesignFile::fair(path(text))
}

fn design_text(text: &str) -> DesignText {
    DesignText::read_bytes(text.as_bytes()).expect("design text")
}

fn keyed_of(files: &[(&str, &str)]) -> Design {
    let std = std_loaded();
    let mut map: BTreeMap<DesignFile, DesignText> = files
        .iter()
        .map(|(file, text)| (fair_file(file), design_text(text)))
        .collect();
    map.entry(fair_file("other/other.fair"))
        .or_insert_with(|| design_text(UNRELATED_BROKEN));
    Design::load(&std, map.into_iter().collect())
        .keyed_whole(None)
        .expect("fmt")
        .expect("minted keys")
}

fn load_with_ids(std: &Std, ids: &DesignText, files: &[(&str, &str)]) -> Design {
    let mut map: BTreeMap<DesignFile, DesignText> = files
        .iter()
        .map(|(file, text)| (fair_file(file), design_text(text)))
        .collect();
    map.entry(fair_file("other/other.fair"))
        .or_insert_with(|| design_text(UNRELATED_BROKEN));
    map.insert(DesignFile::IDS, ids.clone());
    Design::load(std, map.into_iter().collect())
}

fn with_ids_replaced(base: &Design, new_ids: &str) -> Design {
    let mut files = BTreeMap::new();
    for (file, text) in base.files().texts() {
        if let TextFile::Fair(file_path) = file {
            files.insert(DesignFile::fair(file_path.clone()), text.clone());
        }
    }
    files.insert(DesignFile::IDS, design_text(new_ids));
    Design::load(base.std(), files.into_iter().collect())
}

fn with_ids_without(base: &Design, needle: &str) -> Design {
    let orig_ids = base.files().ids().expect("ids").text().to_owned();
    let mut filtered = orig_ids
        .lines()
        .filter(|line| !line.contains(needle))
        .collect::<Vec<_>>()
        .join("\n");
    filtered.push('\n');
    assert_ne!(
        orig_ids, filtered,
        "expected row matching {needle:?} in ids.tsv"
    );
    with_ids_replaced(base, &filtered)
}

fn apply_written(base: &Design, edits: &[(&str, &str)]) -> Design {
    let mut written = WrittenText::default();
    for &(file, text) in edits {
        written.fair(path(file), Some(design_text(text)));
    }
    match base.taken(&written).expect("taken") {
        Taken::Edit(edit) => edit.after().clone(),
        Taken::Refused(why) => panic!("{edits:?} is not taken: {why:?}"),
    }
}

fn full_compared(before: &Design, after: &Design) -> Compared {
    let was = before.check(Vec::new());
    let now = after.check(Vec::new());
    let had: BTreeMap<_, _> = was
        .findings()
        .iter()
        .map(|f| (f.key(), f.severity()))
        .collect();
    let has: BTreeSet<_> = now.findings().iter().map(Finding::key).collect();
    let added = now.findings().iter().filter(|f| {
        had.get(f.key())
            .is_none_or(|prev| f.severity().fails() && !prev.fails())
    });
    let (refused, notes) = added.cloned().partition(|f| f.severity().is_error());
    let cleared = was
        .findings()
        .iter()
        .filter(|f| !has.contains(f.key()))
        .cloned()
        .collect();
    Compared {
        refused,
        notes,
        cleared,
    }
}

/// Reloads cold `Design` copies so `OnceLock` caches can never short-circuit
/// `Design::compared`, verifies the exact comparison path taken, and checks
/// full parity with `Design::check`.
fn assert_matches_full(before: &Design, after: &Design, expected: ComparePath) -> Compared {
    let cold_before = Design::load(before.std(), before.files().clone());
    let cold_after = Design::load(after.std(), after.files().clone());
    let (fast, actual) = cold_before.compared_with_path(&cold_after);
    assert_eq!(actual, expected, "unexpected Design::compared path");
    let full = full_compared(before, after);
    assert_eq!(fast, full);
    fast
}

fn assert_scoped(before: &Design, after: &Design) -> Compared {
    assert_matches_full(before, after, ComparePath::Impact)
}

fn assert_no_parse_or_name_errors(design: &Design, label: &str, allow_no_row: bool) {
    for f in design.check(Vec::new()).findings() {
        let code = f.key().code.to_string();
        assert!(
            !code.starts_with("parse.")
                && (!code.starts_with("names.") || (allow_no_row && code == "names.no_row")),
            "{label} must have no syntax/name errors, got {code}: {f:?}"
        );
    }
}

fn key_of(design: &Design, path_str: &str) -> NodeKey {
    let target: NodeName = path_str.parse().expect("node name");
    design.resolve(&target).expect("resolve")
}

fn has_file(findings: &[Finding], file: &str) -> bool {
    let want = fair_file(file);
    findings.iter().any(|f| f.design_file() == Some(&want))
}

fn has_code(findings: &[Finding], code: &str) -> bool {
    findings.iter().any(|f| f.key().code.to_string() == code)
}

fn has_file_code(findings: &[Finding], file: &str, code: &str) -> bool {
    let want = fair_file(file);
    findings
        .iter()
        .any(|f| f.design_file() == Some(&want) && f.key().code.to_string() == code)
}

#[test]
fn still_meets_on_machine_write_matches_full() {
    let types_src = "# fair\npub type Pos = int where self > 0\n";
    let machine_ok = "\
# fair
use defs { Pos }
enum st = idle | busy
enum ev = tick
record box { state: st, v: Pos }
machine m over box.state on ev initial idle otherwise stay
  idle on tick → busy do set_ok
effect set_ok writes v
  rule r_ok must then v' := 1
effect set_bad writes v
  rule r_bad must then v' := -1
";
    let machine_bad = machine_ok.replace("do set_ok", "do set_bad");
    let before = keyed_of(&[
        ("defs/defs.fair", types_src),
        ("mach/mach.fair", machine_ok),
    ]);
    let after = apply_written(&before, &[("mach/mach.fair", &machine_bad)]);
    let cmp = assert_scoped(&before, &after);
    assert!(!cmp.refused.is_empty(), "expected StillMeets failure");
}

#[test]
fn coupled_state_rules_and_unheld_rules_match_full() {
    let state_src = "\
# fair
pub enum st = idle | busy
pub enum ev = tick
pub var s: st
pub var a: int
pub var b: int
";
    let r1_strong = "# fair\nuse state { a }\nrule r1 must then a > 0\n";
    let r1_weak = "# fair\nuse state { a }\nrule r1 must then a ≥ -1\n";
    let r2_src = "# fair\nuse state { b }\nrule r2 must then b > 0\n";
    let mach_writes_b = "\
# fair
use state { st, ev, s, a, b }
effect copy_a writes b
  rule r_copy must then b' := a
effect bump_a writes a
  rule r_bump must then a' := a + 1
machine m over s on ev initial idle otherwise stay
  idle on tick → busy do copy_a
  busy on tick → idle do bump_a
";
    let mach_drops_write = "\
# fair
use state { st, ev, s, a }
effect bump_a writes a
  rule r_bump must then a' := a + 1
machine m over s on ev initial idle otherwise stay
  idle on tick → busy
  busy on tick → idle do bump_a
";
    let before = keyed_of(&[
        ("state/state.fair", state_src),
        ("r1/r1.fair", r1_strong),
        ("r2/r2.fair", r2_src),
        ("mach/mach.fair", mach_writes_b),
    ]);
    let weakened = apply_written(&before, &[("r1/r1.fair", r1_weak)]);
    let cmp_weak = assert_scoped(&before, &weakened);
    assert!(has_file(&cmp_weak.refused, "r2/r2.fair"), "{cmp_weak:?}");

    let dropped = apply_written(&weakened, &[("mach/mach.fair", mach_drops_write)]);
    let cmp_drop = assert_scoped(&weakened, &dropped);
    assert!(has_file(&cmp_drop.cleared, "r2/r2.fair"), "{cmp_drop:?}");
}

#[test]
fn server_machine_edit_affects_answers_limit_matches_full() {
    let api_src = "\
# fair
use std.clock
pub interface Store
  op Peek(int) → int
    via clock.limit { most = 2s }
pub interface Disk
  op Fetch(int) → int
    via clock.limit { most = 5s }
";
    let srv_fast = "\
# fair
use std.observed
use api { Store, Disk }
enum sst = ready
enum sev = tick
record srv { state: sst }
component disk
component store
  var s: srv
  machine sm over srv.state on sev initial ready
    ready on Store.Peek → stay
    ready on tick → stay
component user
  via observed.outside
flow user → store { tick, Store.Peek }
flow store → disk { Disk.Fetch }
";
    let srv_slow = srv_fast.replace(
        "ready on Store.Peek → stay",
        "ready on Store.Peek → stay do Disk.Fetch(input)",
    );
    let before = keyed_of(&[("api/api.fair", api_src), ("srv/srv.fair", srv_fast)]);
    let after = apply_written(&before, &[("srv/srv.fair", &srv_slow)]);
    let cmp = assert_scoped(&before, &after);
    assert!(has_file(&cmp.refused, "api/api.fair"), "{cmp:?}");
}

#[test]
fn one_hop_const_to_helper_stated_law_and_provides_match_full() {
    let open_src = "\
# fair
use cfg { k }
pub fn f(x: int) → int
pub fn g(x: int) → int
pub rule r_direct_f must then ∀ x ∈ int · f(x) < k
pub interface Q
  op Get() → int
rule r_q_pos must when Q.Get then answer > 0
";
    let law_src = "\
# fair
use cfg { k }
use open_api { g }
fn shifted(x: int) → int = g(x) + 1
rule r_law_g must then ∀ x ∈ int · shifted(x) > k ∧ g(x) > k - 2
";
    let prov_src = "\
# fair
use cfg { k }
use open_api { Q }
pub record box { n: int }
  provides Q
    op Get = k
";
    let caller_src = "\
# fair
use open_api { f, g }
rule r_caller_g must then ∀ x ∈ int · g(x) < -2
rule r_pos must then ∀ x ∈ int · f(x) > 0
";
    let before = keyed_of(&[
        ("cfg/cfg.fair", "# fair\npub const k: int = 5\n"),
        ("open_api/open_api.fair", open_src),
        ("law/law.fair", law_src),
        ("prov/prov.fair", prov_src),
        ("zcaller/zcaller.fair", caller_src),
    ]);
    // Weakening `k` from 5 to -5 breaks `zcaller.r_pos` (1-hop `const -> stated_law`),
    // clears `law.r_law_g`'s helper-indirect contradiction against `zcaller.r_caller_g`,
    // and breaks `open_api.r_q_pos` (1-hop `const -> provides`).
    let after = apply_written(
        &before,
        &[("cfg/cfg.fair", "# fair\npub const k: int = -5\n")],
    );
    let cmp = assert_scoped(&before, &after);
    assert!(has_file(&cmp.refused, "zcaller/zcaller.fair"), "{cmp:?}");
    assert!(has_file(&cmp.cleared, "law/law.fair"), "{cmp:?}");
    assert!(has_file(&cmp.refused, "open_api/open_api.fair"), "{cmp:?}");
}

#[test]
fn parent_folder_via_inheritance_matches_full() {
    let cfg_wide = "\
# fair
use attrs { tag }
pub const allowed: set[tag] = { tag.a, tag.b }
pub const lim: duration = 10s
";
    let cfg_narrow = "\
# fair
use attrs { tag }
pub const allowed: set[tag] = { tag.a }
pub const lim: duration = 1s
";
    let parent_src = "\
# fair
use std.clock
use attrs { allow }
use cfg { allowed, lim }
via allow { only = allowed }
via clock.limit { most = lim }
";
    let sub_src = "\
# fair
use attrs { tag, allow }
use api { Disk }
use srv { disk, store }
record item { x: int }
  via allow { only = { tag.a, tag.b } }
flow store → disk { Disk.Fetch }
";
    let before = keyed_of(&[
        ("attrs/attrs.fair", ATTRS_ALLOW_TAG),
        ("cfg/cfg.fair", cfg_wide),
        ("api/api.fair", API_DISK_STORE),
        ("srv/srv.fair", SRV_DISK_STORE),
        ("top/pub.fair", parent_src),
        ("top/sub/sub.fair", sub_src),
    ]);
    let after = apply_written(&before, &[("cfg/cfg.fair", cfg_narrow)]);
    let cmp = assert_scoped(&before, &after);
    assert_no_parse_or_name_errors(&before, "before", false);
    assert_no_parse_or_name_errors(&after, "after", false);
    assert!(has_file(&cmp.refused, "top/sub/sub.fair"), "{cmp:?}");
    assert!(has_code(&cmp.cleared, "waits.late"), "{cmp:?}");
}

#[test]
fn section_via_inheritance_matches_full() {
    let sec_before = "\
# fair
use std.clock
use attrs { tag, allow }
use api { Disk }
use srv { disk, store }
section s
  via allow { only = { tag.a, tag.b } }
  via clock.limit { most = 10s }
record r_in { x: int }
  via allow { only = { tag.a, tag.b } }
flow store → disk { Disk.Fetch }
";
    let sec_after = sec_before
        .replacen("{ tag.a, tag.b }", "{ tag.a }", 1)
        .replace("most = 10s", "most = 1s");
    let before = keyed_of(&[
        ("attrs/attrs.fair", ATTRS_ALLOW_TAG),
        ("api/api.fair", API_DISK_STORE),
        ("srv/srv.fair", SRV_DISK_STORE),
        ("sec/sec.fair", sec_before),
    ]);
    let after = apply_written(&before, &[("sec/sec.fair", &sec_after)]);
    let cmp = assert_scoped(&before, &after);
    assert_no_parse_or_name_errors(&before, "before", false);
    assert_no_parse_or_name_errors(&after, "after", false);
    assert!(has_file(&cmp.refused, "sec/sec.fair"), "{cmp:?}");
    assert!(
        has_code(&cmp.cleared, "waits.late"),
        "expected section via clock.limit tightening to clear non-fast-eval waits.late: {cmp:?}"
    );
}

#[test]
fn transitive_via_law_and_non_model_reflection_match_full() {
    let law_src = "\
# fair
use cfg { k }
pub fn op_f(x: int) → int = x + 1
fn helper(x: int) → int = x + k
fn l_op(x: int) = op_f(x) = helper(x)
  via law
";
    let user_src = "\
# fair
use laws { op_f }
fn check_op(x: int) → int = op_f(x)
  rule r_user must then result > x
";
    let before = keyed_of(&[
        ("cfg/cfg.fair", "# fair\npub const k: int = 1\n"),
        ("laws/laws.fair", law_src),
        ("user/user.fair", user_src),
    ]);
    let after = apply_written(
        &before,
        &[("cfg/cfg.fair", "# fair\npub const k: int = -1\n")],
    );
    let cmp_law = assert_matches_full(&before, &after, ComparePath::Full);
    assert!(has_file(&cmp_law.refused, "laws/laws.fair"), "{cmp_law:?}");

    // Non-ModelCode transitive reflection: helper calls `machines`, called by a top-level rule.
    let reflect_src = "\
# fair
use std.world { machines }
fn has_machines → bool = machines ≠ {}
rule r_count must then has_machines
";
    let one_machine = "\
# fair
enum st = idle
enum ev = tick
record box { state: st }
machine m over box.state on ev initial idle
  idle on tick → stay
";
    let r_before = keyed_of(&[
        ("refl/refl.fair", reflect_src),
        ("mach/mach.fair", one_machine),
    ]);
    let r_after = apply_written(&r_before, &[("mach/mach.fair", "# fair\nenum st = idle\n")]);
    let cmp_r = assert_scoped(&r_before, &r_after);
    assert!(has_file(&cmp_r.refused, "refl/refl.fair"), "{cmp_r:?}");
}

#[test]
fn case_reordering_unkeyed_child_and_bad_ids_version_match_full() {
    // Swapping two keyed transition cases flips the `CaseTaken` prover goal (`machines.shadowed`).
    let mach_ok = "\
# fair
enum st = idle | busy | done
enum ev = go
var s: st
var n: int
machine m over s on ev initial idle otherwise stay
  idle on go
    | n > 1 → done
    | n > 0 → busy
";
    let mach_shadowed = mach_ok.replace(
        "    | n > 1 → done\n    | n > 0 → busy",
        "    | n > 0 → busy\n    | n > 1 → done",
    );
    let before_m = keyed_of(&[("m/m.fair", mach_ok)]);
    let after_m = apply_written(&before_m, &[("m/m.fair", &mach_shadowed)]);
    let cmp_m = assert_scoped(&before_m, &after_m);
    assert!(
        has_file_code(&cmp_m.notes, "m/m.fair", "machines.shadowed")
            || has_file_code(&cmp_m.refused, "m/m.fair", "machines.shadowed"),
        "expected swapping keyed transition cases to trigger prover goal machines.shadowed: {cmp_m:?}"
    );
    let cmp_m_rev = assert_scoped(&after_m, &before_m);
    assert!(
        has_file_code(&cmp_m_rev.cleared, "m/m.fair", "machines.shadowed"),
        "expected restoring keyed transition cases to clear machines.shadowed: {cmp_m_rev:?}"
    );

    let base_fn = keyed_of(&[("a/a.fair", "# fair\nfn f(x: int) → int = x + 1\n")]);
    let ids = base_fn.files().ids().expect("ids").clone();
    let u_before = load_with_ids(
        base_fn.std(),
        &ids,
        &[(
            "a/a.fair",
            "# fair\nfn f(x: int) → int = x + 1\n  rule r_child must then result > x\n",
        )],
    );
    let u_after = load_with_ids(
        base_fn.std(),
        &ids,
        &[(
            "a/a.fair",
            "# fair\nfn f(x: int) → int = x + 1\n  rule r_child must then result < x\n",
        )],
    );
    let cmp_u = assert_scoped(&u_before, &u_after);
    assert!(has_file(&cmp_u.refused, "a/a.fair"), "{cmp_u:?}");

    let bad_ids = with_ids_replaced(&base_fn, "# fair-ids 999\n");
    let cmp_ver = assert_matches_full(&bad_ids, &base_fn, ComparePath::Full);
    assert!(
        !cmp_ver.cleared.is_empty(),
        "expected bad ids.tsv version finding to clear, got {cmp_ver:?}"
    );
}

#[test]
fn places_only_handles_pub_multiline_machine_answers_and_meets() {
    let defs_src = "\
# fair
use std.clock
use std.observed
pub type Pos = int where self > 0
pub const bad_pos: Pos = -1
pub rule r_pub_bad must then 1 > 2
pub fn f_multi(x: int) → int = (
  x + 1
)
  rule r_multi_bad must then result < x
pub enum st = idle | busy
pub enum ev = tick
pub record box { state: st, v: Pos }
pub machine m over box.state on ev initial idle otherwise stay
  idle on tick → busy do set_bad
effect set_bad writes v
  rule r_bad must then v' := -1
pub interface Disk
  op Fetch(int) → int
pub interface Store
  op Peek(int) → int
    via clock.limit { most = 2s }
enum sst = ready
enum sev = ping
record srv { state: sst }
component disk
component store
  var s: srv
  machine sm over srv.state on sev initial ready
    ready on Store.Peek → stay do Disk.Fetch(input)
    ready on ping → stay
component user
  via observed.outside
flow user → store { ping, Store.Peek }
flow store → disk { Disk.Fetch }
  via clock.limit { most = 5s }
";
    let std = std_loaded();
    let unkeyed = Design::load(
        &std,
        [
            (fair_file("defs/defs.fair"), design_text(defs_src)),
            (fair_file("other/other.fair"), design_text(UNRELATED_BROKEN)),
        ]
        .into_iter()
        .collect(),
    );
    let keyed = unkeyed
        .keyed_whole(None)
        .expect("fmt")
        .expect("minted keys");

    let cmp_settle = assert_matches_full(&unkeyed, &keyed, ComparePath::PlacesOnly);
    assert_no_parse_or_name_errors(&unkeyed, "unkeyed", true);
    assert_no_parse_or_name_errors(&keyed, "keyed", false);
    for expected_code in ["types.refinement", "steps.breaks", "waits.late"] {
        assert!(
            has_code(&cmp_settle.refused, expected_code)
                && has_code(&cmp_settle.cleared, expected_code),
            "expected PlacesOnly to shift {expected_code}; {cmp_settle:?}"
        );
    }
    assert!(
        cmp_settle
            .refused
            .iter()
            .filter(|f| f.key().code.to_string() == "steps.breaks")
            .count()
            >= 3,
        "expected pub rule, multiline rule, and machine StillMeets to shift: {:?}",
        cmp_settle.refused
    );

    let cmp_same = assert_matches_full(&keyed, &keyed, ComparePath::Unchanged);
    assert!(cmp_same.refused.is_empty() && cmp_same.cleared.is_empty());
}

#[test]
fn unchanged_and_empty_places_only_ids_edit_match_full() {
    let base = keyed_of(&[
        (
            "pkg/pub.fair",
            "# fair\nvia deliver.crate { path = \"../pkg\" }\npub fn f(x: int) → int = x + 1\n",
        ),
        ("extra/extra.fair", "# fair\npub const k: int = 1\n"),
    ]);

    // 1. Cold identical designs take `ComparePath::Unchanged` without modelling either side.
    let cold_a = Design::load(base.std(), base.files().clone());
    let cold_b = Design::load(base.std(), base.files().clone());
    let (cmp_same, path_same) = cold_a.compared_with_path(&cold_b);
    assert_eq!(path_same, ComparePath::Unchanged);
    assert!(cmp_same.refused.is_empty() && cmp_same.cleared.is_empty());
    assert!(
        !cold_a.is_modelled() && !cold_b.is_modelled(),
        "Unchanged comparison must not model either design"
    );

    // 2. Appending a malformed row to `ids.tsv` changes no node's key (`changed_spans` empty),
    // taking `ComparePath::PlacesOnly` without modelling either design.
    let bad_row_ids = format!(
        "{}not_a_valid_row\n",
        base.files().ids().expect("ids").text()
    );
    let with_bad_row = with_ids_replaced(&base, &bad_row_ids);
    let cold_base = Design::load(base.std(), base.files().clone());
    let cold_bad = Design::load(with_bad_row.std(), with_bad_row.files().clone());
    let (cmp_add, path_add) = cold_base.compared_with_path(&cold_bad);
    assert_eq!(path_add, ComparePath::PlacesOnly);
    assert!(
        !cold_base.is_modelled() && !cold_bad.is_modelled(),
        "empty PlacesOnly comparison must not model either design"
    );
    assert_eq!(cmp_add, full_compared(&base, &with_bad_row));
    assert!(
        !cmp_add.refused.is_empty() || !cmp_add.notes.is_empty(),
        "expected ids.tsv malformed-row finding, got {cmp_add:?}"
    );
    let cmp_fix = assert_matches_full(&with_bad_row, &base, ComparePath::PlacesOnly);
    assert!(
        !cmp_fix.cleared.is_empty(),
        "expected fixing malformed ids.tsv row to clear finding, got {cmp_fix:?}"
    );

    // 3. Different `FileId` history (`load_again` via removing then re-adding a file) vs a fresh
    // `Design::load` over identical files with deliverables still takes `Unchanged`, and a
    // non-deliverable key-only `ids.tsv` edit takes `PlacesOnly` (not `Deliverables`).
    let mut rm_written = WrittenText::default();
    rm_written.fair(path("extra/extra.fair"), None);
    let Taken::Edit(removed) = base.taken(&rm_written).expect("remove extra") else {
        panic!("expected remove edit");
    };
    let shifted = apply_written(
        removed.after(),
        &[("extra/extra.fair", "# fair\npub const k: int = 1\n")],
    );
    let fresh = Design::load(shifted.std(), shifted.files().clone());
    let (cmp_shifted_same, path_shifted_same) = shifted.compared_with_path(&fresh);
    assert_eq!(path_shifted_same, ComparePath::Unchanged);
    assert!(cmp_shifted_same.refused.is_empty() && cmp_shifted_same.cleared.is_empty());

    let fresh_no_k = with_ids_without(&fresh, "\tk\t");
    let (cmp_shifted_places, path_shifted_places) = shifted.compared_with_path(&fresh_no_k);
    assert_eq!(
        path_shifted_places,
        ComparePath::PlacesOnly,
        "FileId-independent Deliverables equality must keep key-only non-deliverable edit on PlacesOnly"
    );
    assert_eq!(cmp_shifted_places, full_compared(&shifted, &fresh_no_k));
}

#[test]
fn unchanged_file_unkeyed_pub_and_multiline_counterpart_matches_full() {
    let lib_src = "\
# fair
pub fn open_val(x: int) → int
pub fn multi_fn(x: int) → int = (
  open_val(x)
)
  rule r_pos must then result > 0
";
    let law_present = "\
# fair
use lib { open_val }
rule r_law must then ∀ x ∈ int · open_val(x) > 0
";
    let law_removed = "# fair\nuse lib { open_val }\n";
    let base_keyed = keyed_of(&[("laws/laws.fair", law_present)]);
    let ids = base_keyed.files().ids().expect("ids").clone();
    let with_law = load_with_ids(
        base_keyed.std(),
        &ids,
        &[("lib/lib.fair", lib_src), ("laws/laws.fair", law_present)],
    );
    let without_law = load_with_ids(
        base_keyed.std(),
        &ids,
        &[("lib/lib.fair", lib_src), ("laws/laws.fair", law_removed)],
    );

    let cmp_del = assert_scoped(&with_law, &without_law);
    assert!(
        has_file(&cmp_del.notes, "lib/lib.fair") || has_file(&cmp_del.refused, "lib/lib.fair"),
        "{cmp_del:?}"
    );
    let cmp_add = assert_scoped(&without_law, &with_law);
    assert!(has_file(&cmp_add.cleared, "lib/lib.fair"), "{cmp_add:?}");
}

#[test]
fn folder_reaching_clock_limit_and_multiline_flow_match_full() {
    let wiring_pub = "\
# fair
use std.clock
use cfg { lim }
via clock.limit { most = lim }
";
    let wiring_plain = "\
# fair
use api { Disk }
use srv { disk, store }
flow store → disk { Disk.Fetch }
  # multiline flow comment
";
    let wiring_inline_fast = "\
# fair
use std.clock
use api { Disk }
use srv { disk, store }
flow store → disk { Disk.Fetch }
  via clock.limit { most = 1s }
";
    let before = keyed_of(&[
        ("cfg/cfg.fair", "# fair\npub const lim: duration = 10s\n"),
        ("api/api.fair", API_DISK_STORE),
        ("srv/srv.fair", SRV_DISK_STORE),
        ("wiring/pub.fair", wiring_pub),
        ("wiring/flows.fair", wiring_plain),
    ]);
    let after_cfg = apply_written(
        &before,
        &[("cfg/cfg.fair", "# fair\npub const lim: duration = 1s\n")],
    );
    let cmp_cfg = assert_scoped(&before, &after_cfg);
    assert!(has_code(&cmp_cfg.cleared, "waits.late"), "{cmp_cfg:?}");

    let with_inline = apply_written(&before, &[("wiring/flows.fair", wiring_inline_fast)]);
    let cmp_add = assert_scoped(&before, &with_inline);
    assert!(has_code(&cmp_add.cleared, "waits.late"), "{cmp_add:?}");
    let cmp_rem = assert_scoped(&with_inline, &before);
    assert!(has_code(&cmp_rem.refused, "waits.late"), "{cmp_rem:?}");
}

#[test]
fn can_take_answer_peer_collision_matches_full() {
    let shared_src = "\
# fair
pub record ticket { fee: int }
pub const few: list[int] = [0, 0, 0, 0, 0, 0, 0, 0]
pub const many: list[int] = few ++ few ++ few ++ few ++ few ++ few ++ few
pub fn long(xs: list[int]) → int
  | [] → 0
  | [_, ...@rest] → 1 + long(rest)
pub effect set_zero(t: ticket) writes t.fee
  rule r_zero must then t'.fee := 0
pub effect need_zero(t: ticket) reads t.fee
  rule r_need must then t.fee = 0
pub effect inner(t: ticket) writes t.fee
  rule r_inner must then t'.fee := long(many ++ [t.fee])
pub effect outer(t: ticket) writes t.fee do inner(t)
pub interface Desk
  op Take(ticket) writes input.fee
";
    let def_calling = |name: &str| {
        format!(
            "\
# fair
use shared {{ Desk, need_zero, outer, set_zero }}
record {name} {{}}
  provides Desk
    op Take writes input.fee do set_zero(input), outer(input), need_zero(input)
"
        )
    };
    let def_dropped = |name: &str| {
        format!(
            "\
# fair
use shared {{ Desk, need_zero, set_zero }}
record {name} {{}}
  provides Desk
    op Take writes input.fee do set_zero(input), need_zero(input)
"
        )
    };
    let d1_calling = def_calling("D1");
    let d2_calling = def_calling("D2");
    let d1_dropped = def_dropped("D1");
    let d2_dropped = def_dropped("D2");
    let before = keyed_of(&[
        ("shared/shared.fair", shared_src),
        ("d1/d1.fair", &d1_calling),
        ("d2/d2.fair", &d2_calling),
    ]);
    let r_inner_key = key_of(&before, "shared.inner.r_inner");
    let after_d1 = apply_written(&before, &[("d1/d1.fair", &d1_dropped)]);
    let cmp_d1 = assert_scoped(&before, &after_d1);

    let non_other: Vec<_> = before
        .check(Vec::new())
        .findings()
        .iter()
        .filter(|f| f.design_file() != Some(&fair_file("other/other.fair")))
        .cloned()
        .collect();
    assert!(
        non_other
            .iter()
            .any(|f| f.node() == Some(r_inner_key) && f.key().code.to_string() == "steps.undecided"),
        "expected active steps.undecided on r_inner, got {non_other:?}"
    );
    assert!(
        non_other.iter().all(|f| matches!(
            f.key().code.to_string().as_str(),
            "steps.undecided" | "open.silent"
        )),
        "fixture must contain no unrelated errors: {non_other:?}"
    );
    assert!(
        !cmp_d1
            .cleared
            .iter()
            .any(|f| f.node() == Some(r_inner_key) && f.key().code.to_string() == "steps.undecided"),
        "dropping outer in D1 must not falsely clear r_inner while D2 holds it: {:?}",
        cmp_d1.cleared
    );

    let after_both = apply_written(&after_d1, &[("d2/d2.fair", &d2_dropped)]);
    let cmp_both = assert_scoped(&after_d1, &after_both);
    assert!(
        cmp_both
            .cleared
            .iter()
            .any(|f| f.node() == Some(r_inner_key) && f.key().code.to_string() == "steps.undecided"),
        "dropping outer in last peer D2 must clear r_inner: {:?}",
        cmp_both.cleared
    );
}

#[test]
fn interface_includes_multi_provider_matches_full() {
    let ifaces_src = "\
# fair
pub interface Base
  op Get() → int
pub interface Child
  ...Base
  op Extra() → int
rule r_base_get must when Base.Get then answer > 0
";
    let provider = |name: &str, val: i32| {
        format!(
            "\
# fair
use ifaces {{ Base, Child }}
record {name} {{}}
  provides Base
    op Get = {val}
  provides Child
    op Extra = 1
"
        )
    };
    let pa = provider("A", 0);
    let pb_bad = provider("B", 0);
    let pb_good = provider("B", 1);
    let before = keyed_of(&[
        ("ifaces/ifaces.fair", ifaces_src),
        ("pa/pa.fair", &pa),
        ("pb/pb.fair", &pb_bad),
    ]);
    let after = apply_written(&before, &[("pb/pb.fair", &pb_good)]);
    let cmp = assert_scoped(&before, &after);
    assert!(has_file(
        before.check(Vec::new()).findings(),
        "ifaces/ifaces.fair"
    ));
    assert!(!has_file(&cmp.cleared, "ifaces/ifaces.fair"), "{cmp:?}");
}

#[test]
fn forked_transition_const_state_target_matches_full() {
    let mach_src = "\
# fair
use states { st }
use cfg { next_st }
enum ev = tick
var s: st
var flag: bool
machine m over s on ev initial idle otherwise stay
  idle on tick
    | flag → next_st
    | ¬ flag → done
";
    let before = keyed_of(&[
        (
            "states/states.fair",
            "# fair\npub enum st = idle | busy | done\n",
        ),
        (
            "cfg/cfg.fair",
            "# fair\nuse states { st }\npub const next_st: st = st.busy\n",
        ),
        ("mach/mach.fair", mach_src),
    ]);
    let after = apply_written(
        &before,
        &[(
            "cfg/cfg.fair",
            "# fair\nuse states { st }\npub const next_st: st = st.idle\n",
        )],
    );
    let cmp = assert_scoped(&before, &after);
    assert!(
        has_file(&cmp.refused, "mach/mach.fair") || has_file(&cmp.notes, "mach/mach.fair"),
        "{cmp:?}"
    );
}

#[test]
fn reflecting_folder_via_matches_full() {
    let top_pub = "\
# fair
use std.clock
use std.world
via clock.limit { most = match length(world.machines) > 1 | true → 1s | false → 10s }
";
    let api_src = "\
# fair
use std.clock
pub interface Disk
  op Fetch(int) → int
    via clock.limit { most = 5s }
pub interface Store
  op Peek(int) → int
";
    let srv_src = "\
# fair
use std.observed
use top.sub { Disk, Store }
enum sst = ready
enum sev = tick
record srv { state: sst }
component disk
component store
  var s: srv
  machine sm over srv.state on sev initial ready
    ready on Store.Peek → stay do Disk.Fetch(input)
    ready on tick → stay
component user
  via observed.outside
flow user → store { tick, Store.Peek }
flow store → disk { Disk.Fetch }
";
    let extra_mach = "\
# fair
enum s2 = a | b
enum e2 = go
var v2: s2
machine extra over v2 on e2 initial a otherwise stay
  a on go → b
";
    let before_via = keyed_of(&[
        ("top/pub.fair", top_pub),
        ("top/sub/api.fair", api_src),
        ("srv/srv.fair", srv_src),
        ("z/z.fair", extra_mach),
    ]);
    let after_via = apply_written(
        &before_via,
        &[("z/z.fair", "# fair\nconst quiet: int = 1\n")],
    );
    let cmp_via = assert_scoped(&before_via, &after_via);
    assert!(
        has_file(&cmp_via.cleared, "top/sub/api.fair"),
        "{cmp_via:?}"
    );
}

#[test]
fn comment_and_indent_edits_shift_spanned_meets_offset_matching_full() {
    let base_src = "# fair\ntype Pos = int where self > 0\nconst c: Pos = -1\n";
    let spaced_const = "# fair\ntype Pos = int where self > 0\nconst c: Pos =    -1\n";
    let multiline_const = "# fair\ntype Pos = int where self > 0\nconst c: Pos = (\n  -1\n)\n";
    let before = keyed_of(&[("a/a.fair", base_src)]);
    let ids = before.files().ids().expect("ids").clone();

    let after_space = load_with_ids(before.std(), &ids, &[("a/a.fair", spaced_const)]);
    assert!(
        after_space.unread().is_empty(),
        "spaced edit must parse cleanly"
    );
    let cmp_space = assert_scoped(&before, &after_space);
    assert!(
        has_file_code(&cmp_space.refused, "a/a.fair", "types.refinement")
            && has_file_code(&cmp_space.cleared, "a/a.fair", "types.refinement"),
        "expected Spanned column shift inside keyed const: {cmp_space:?}"
    );

    let after_multi = load_with_ids(before.std(), &ids, &[("a/a.fair", multiline_const)]);
    assert!(
        after_multi.unread().is_empty(),
        "multiline edit must parse cleanly"
    );
    let cmp_multi = assert_scoped(&before, &after_multi);
    assert!(
        has_file_code(&cmp_multi.refused, "a/a.fair", "types.refinement")
            && has_file_code(&cmp_multi.cleared, "a/a.fair", "types.refinement"),
        "expected Spanned line shift inside keyed const: {cmp_multi:?}"
    );
}

#[test]
fn compared_matches_full_check_on_section_rename_and_cross_folder_rule() {
    let base_ops = "\
# fair
section ops_sec
pub fn f(x: int) → int
pub rule r_pos must then ∀ x ∈ int · f(x) > 0
";
    let caller = "\
# fair
use ops { f }
rule r_gt must then ∀ x ∈ int · f(x) > 0
";
    let design = keyed_of(&[("ops/ops.fair", base_ops), ("caller/caller.fair", caller)]);
    let renamed = design
        .edit(&EditRequest::Rename {
            node: "ops.ops_sec".parse().expect("node name"),
            to: "ops_renamed".parse().expect("name"),
        })
        .expect("rename");
    assert_eq!(
        key_of(renamed.after(), "ops.ops_renamed"),
        key_of(&design, "ops.ops_sec")
    );
    let cmp_rename = assert_scoped(&design, renamed.after());
    assert!(cmp_rename.refused.is_empty() && cmp_rename.cleared.is_empty());

    let weakened_ops = base_ops.replace("f(x) > 0", "f(x) < 0");
    let after = apply_written(&design, &[("ops/ops.fair", &weakened_ops)]);
    let cmp = assert_scoped(&design, &after);
    assert!(has_file(&cmp.refused, "caller/caller.fair"), "{cmp:?}");
}

#[test]
fn compared_matches_full_check_on_settle_with_unrelated_failure() {
    let with_pair = keyed_of(&[(
        "pair/pair.fair",
        "# fair\nrule r_one must then 1 > 2\nrule r_two must then 1 > 2\n",
    )]);
    let table = with_pair.files().ids().expect("ids").clone();
    let one_key = key_of(&with_pair, "pair.r_one");
    let doubted = load_with_ids(
        with_pair.std(),
        &table,
        &[("pair/pair.fair", "# fair\nrule r_uno must then 1 > 2\n")],
    );
    let (file, line) = doubted
        .doubted(&"pair.r_uno".parse::<DoubtedTarget>().expect("target"))
        .expect("doubted");
    let settled = doubted
        .edit(&EditRequest::Settle {
            file,
            line,
            row: Some(one_key),
        })
        .expect("settle");
    let cmp = assert_matches_full(&doubted, settled.after(), ComparePath::PlacesOnly);
    assert!(has_file(&cmp.refused, "pair/pair.fair"), "{cmp:?}");
}

#[test]
fn top_level_op_contract_rule_edit_reaches_callers_and_matches_full() {
    let iface_strong = "\
# fair
pub interface Q
  op Get() → int
pub rule r_q must when Q.Get then answer > 0
";
    let iface_weak = iface_strong.replace("answer > 0", "answer ≥ 0");
    let caller_src = "\
# fair
use iface { Q }
fn caller(q: Q) → (int where self > 0) = q.Get()
";
    let before = keyed_of(&[
        ("iface/iface.fair", iface_strong),
        ("caller/caller.fair", caller_src),
    ]);
    let after = apply_written(&before, &[("iface/iface.fair", &iface_weak)]);
    let cmp = assert_scoped(&before, &after);
    assert!(has_file(&cmp.refused, "caller/caller.fair"), "{cmp:?}");
}

#[test]
fn a_rule_a_definition_comes_to_name_rests_on_no_law_of_the_design_and_matches_full() {
    // A rule that holds by a law, where the definition that names it is all that is edited.
    let lists = "\
# fair
pub fn rev(xs: list[int]) → list[int]
  | [] → []
  | [@x, ...@rest] → rev(rest) ++ [x]
  rule keeps must then length(result) = length(xs)
fn rev_keeps(xs: list[int]) → bool = length(rev(xs)) = length(xs)
  via law
  via holds_by { rules = { rev.keeps } }
pub fn again(xs: list[int]) → list[int] = rev(rev(xs))
  rule keeps must then length(result) = length(xs)
";
    let bare = "\
# fair
use lists { again }
pub interface Sized
  op all() → list[int]
pub rule r_one must when Sized.all then length(answer) ≥ 1
record Full { xs: list[int] } where length(xs) ≥ 1
  provides Sized
    op all = again(this.xs)
";
    let named = format!("{bare}      via holds_by {{ rules = {{ again.keeps }} }}\n");
    let before = keyed_of(&[("lists/lists.fair", lists), ("full/full.fair", bare)]);
    assert!(!has_file(
        before.check(Vec::new()).findings(),
        "lists/lists.fair"
    ));
    let after = apply_written(&before, &[("full/full.fair", &named)]);
    let added = assert_scoped(&before, &after);
    assert!(
        has_file_code(&added.refused, "lists/lists.fair", "steps.undecided"),
        "{added:?}"
    );
    let removed = assert_scoped(&after, &before);
    assert!(
        has_file_code(&removed.cleared, "lists/lists.fair", "steps.undecided"),
        "{removed:?}"
    );
}

#[test]
fn a_call_a_definition_comes_to_make_takes_a_type_from_a_law_it_rests_on_and_matches_full() {
    // The law is found by a call of `same`, and what shows the type of `size` rests on the op.
    let laws = "\
# fair
pub type pos = int where self ≥ 1
pub type nat = int where self ≥ 0
pub interface Src
  op get(n: nat) → int
fn raw(n: nat) → int = match n | 0 → 1 | _ → raw(n - 1) + 1
  rule is_large must then result ≥ 1
fn size(s: Src, n: nat) → pos = raw(n) + abs(s.get(n))
  via holds_by { rules = { raw.is_large } }
pub fn same(n: nat) → int = n
fn is_up(s: Src, n: nat) → bool = size(s, n) + same(n) ≥ 1
  via law
";
    let apart = "\
# fair
use laws { Src, nat, same }
record Full { x: nat }
  provides Src
    op get = n + this.x
";
    let calls = apart.replace("= n + this.x", "= same(n) + this.x");
    let before = keyed_of(&[("laws/laws.fair", laws), ("full/full.fair", apart)]);
    assert!(!has_file(
        before.check(Vec::new()).findings(),
        "laws/laws.fair"
    ));
    let after = apply_written(&before, &[("full/full.fair", &calls)]);
    let added = assert_scoped(&before, &after);
    assert!(
        has_file_code(&added.refused, "laws/laws.fair", "steps.undecided"),
        "{added:?}"
    );
}

#[test]
fn process_event_rule_and_served_op_rule_edits_reach_machine_and_match_full() {
    let crash_before = "\
# fair
use std.process
use std.process { process_event }
use std.store
via process.runs
enum state = idle | done
enum event = go
store.file saved { path = \"s.json\", holds = task }
record task {
  state: state,
  staged: bool via store.kept { in = saved },
  done_flag: bool via store.kept { in = saved }
}
machine m over task.state on event initial idle terminal done
  idle on go → done do finish, stage
effect stage writes staged
  rule r_staged must then staged' := true
effect finish writes done_flag
  rule r_finished must then done_flag' := true
rule r_inv for m must then done_flag' ⇒ staged'
";
    let crash_after = format!(
        "{crash_before}rule r_watch_crash for m must when process_event.crashed then true\n"
    );
    let before_crash = keyed_of(&[("m/m.fair", crash_before)]);
    let after_crash = apply_written(&before_crash, &[("m/m.fair", &crash_after)]);
    let cmp_crash = assert_scoped(&before_crash, &after_crash);
    assert!(has_file(&cmp_crash.refused, "m/m.fair"), "{cmp_crash:?}");

    let serve_before = "\
# fair
enum st = idle | busy
enum ev = go
record req { k: int }
record ok { done: bool }
record srv { state: st }
interface S
  op Bump(req) → ok
var total: int
effect put(k: int) writes total
  rule r_put must then total' := k
component server
  var s: srv
  machine m over s.state on ev initial idle
    idle on go → busy
    busy on go → idle
component client
flow client → server { go, S.Bump }
rule r_nonneg must then total ≥ 0
rule r_serve must when S.Bump then put(1)
";
    let serve_after = serve_before.replace("put(1)", "put(-1)");
    let before_serve = keyed_of(&[("s/s.fair", serve_before)]);
    let after_serve = apply_written(&before_serve, &[("s/s.fair", &serve_after)]);
    let cmp_serve = assert_scoped(&before_serve, &after_serve);
    assert!(has_file(&cmp_serve.refused, "s/s.fair"), "{cmp_serve:?}");
}

#[test]
fn instance_machine_edit_and_addition_reach_catches_up_rule_and_match_full() {
    let base_ok = "\
# fair
use std.copies
use std.process
use std.process { process_event }
via process.runs
pub enum state = idle | busy
pub enum recv_state = ready
pub enum event = go | stop
pub enum msg = put { v: int }
pub var current: int
pub record cell { state: state }
pub component server
  pub var c: cell
pub component sink
  var rs: recv_state
  var copy: int
  machine rm over rs on msg initial ready
    ready on put { @v } → stay do copies.replace(copy, v)
flow server → sink { msg }
  via delivers
pub effect bump writes current
  rule r_bumped must then current' := current + 1
pub effect tell
  rule r_told must then send(msg.put { v = current })
rule r_start must when process_event.restarted then current' := 0 ∧ sink.copy' := 0
rule r_caught_up must then ◇ (sink.copy = current)
";
    let mach_sends = "\
# fair
use base { state, event, server, bump, tell }
machine m of server over server.c.state on event initial idle
  idle on go → busy do bump, tell
  busy on stop → idle do bump, tell
  idle on stop → stay
  busy on go → stay
";
    let mach_drops = mach_sends.replacen("→ busy do bump, tell", "→ busy do bump", 1);
    let before = keyed_of(&[("base/base.fair", base_ok), ("mach/mach.fair", mach_sends)]);
    let after_edit = apply_written(&before, &[("mach/mach.fair", &mach_drops)]);
    let cmp_edit = assert_scoped(&before, &after_edit);
    assert!(
        has_file(&cmp_edit.refused, "base/base.fair"),
        "{cmp_edit:?}"
    );

    let before_none = keyed_of(&[("base/base.fair", base_ok)]);
    let after_add = apply_written(&before_none, &[("mach/mach.fair", &mach_drops)]);
    let cmp_add = assert_scoped(&before_none, &after_add);
    assert!(has_file(&cmp_add.refused, "base/base.fair"), "{cmp_add:?}");
}

#[test]
fn a_rule_that_leaves_no_start_through_another_is_reached_and_matches_full() {
    let flags = "# fair\npub record flags { x: bool, y: bool }\npub var f: flags\n";
    let machine = |rule: &str| {
        format!(
            "# fair\nuse base {{ f }}\nenum st = idle | busy\nenum ev = go\nvar v: st\n\
             machine m over v on ev initial idle otherwise stay\n  idle on go → busy\n\
             rule r for m must then {rule}\n"
        )
    };
    let (is_unset, is_set) = (machine("¬ f.x"), machine("f.x"));
    let (through, last) = (machine("f.x ⇒ f.y"), machine("¬ f.y"));
    let before = keyed_of(&[
        ("base/base.fair", flags),
        ("a/a.fair", &is_unset),
        ("b/b.fair", &through),
        ("c/c.fair", &last),
    ]);
    // The rule edited shares no place with the one it leaves no start.
    let after = apply_written(&before, &[("a/a.fair", &is_set)]);
    let cmp = assert_scoped(&before, &after);
    assert!(
        has_file_code(&cmp.refused, "c/c.fair", "steps.breaks"),
        "{cmp:?}"
    );
    let cmp = assert_scoped(&after, &before);
    assert!(
        has_file_code(&cmp.cleared, "c/c.fair", "steps.breaks"),
        "{cmp:?}"
    );
}

#[test]
fn a_dir_that_comes_to_be_kept_reaches_the_steps_that_remove_it_and_matches_full() {
    let dirs = |removed: &str| {
        format!("# fair\nuse std.store\npub store.dir cache {{ path = \"~/cache\"{removed} }}\n")
    };
    let machine = "# fair\nuse base { cache }\nuse std.store\nenum st = idle | busy\nenum ev = go\n\
                   var v: st\nmachine m over v on ev initial idle otherwise stay\n\
                   \x20 idle on go → busy do store.remove(cache)\n";
    let before = keyed_of(&[
        ("base/base.fair", &dirs(", removed = swept")),
        ("a/a.fair", machine),
    ]);
    let after = apply_written(&before, &[("base/base.fair", &dirs(""))]);
    // No rule of the design names the dir or the call: std's does.
    let cmp = assert_scoped(&before, &after);
    assert!(
        has_file_code(&cmp.refused, "a/a.fair", "steps.breaks"),
        "{cmp:?}"
    );
    let cmp = assert_scoped(&after, &before);
    assert!(
        has_file_code(&cmp.cleared, "a/a.fair", "steps.breaks"),
        "{cmp:?}"
    );
}

#[test]
fn a_rule_that_leaves_no_start_with_or_without_the_one_edited_matches_full() {
    let flags = "# fair\npub record flags { x: bool, z: bool }\npub var f: flags\n";
    let machine = |rule: &str| {
        format!(
            "# fair\nuse base {{ f }}\nenum st = idle | busy\nenum ev = go\nvar v: st\n\
             machine m over v on ev initial idle otherwise stay\n  idle on go → busy\n\
             rule r for m must then {rule}\n"
        )
    };
    let (is_set, is_unset, other) = (machine("f.x"), machine("¬ f.x"), machine("f.z"));
    let with = |first: &str| {
        keyed_of(&[
            ("base/base.fair", flags),
            ("a/a.fair", first),
            ("b/b.fair", &is_set),
            ("c/c.fair", &is_unset),
        ])
    };
    let before = with(&is_set);
    // The rule edited reads what the last does on one side alone.
    let after = apply_written(&before, &[("a/a.fair", &other)]);
    for (was, now) in [(&before, &after), (&after, &before)] {
        let cmp = assert_scoped(was, now);
        assert!(cmp.refused.is_empty() && cmp.cleared.is_empty(), "{cmp:?}");
    }
}

#[test]
fn a_rule_broken_alone_that_another_comes_to_bear_on_matches_full() {
    let base = "# fair\npub record conf { z: bool, n: (int where 0 ≤ self ∧ self ≤ 3) }\npub var c: conf\n";
    let rule = |then: &str| format!("# fair\nuse base {{ c }}\nrule r must then {then}\n");
    let before = keyed_of(&[
        ("base/base.fair", base),
        ("a/a.fair", &rule("c.z")),
        ("b/b.fair", &rule("c.n > 5")),
    ]);
    let after = apply_written(&before, &[("a/a.fair", &rule("c.n > 1"))]);
    for (was, now) in [(&before, &after), (&after, &before)] {
        let cmp = assert_scoped(was, now);
        assert!(!has_file(&cmp.refused, "b/b.fair"), "{cmp:?}");
        assert!(!has_file(&cmp.cleared, "b/b.fair"), "{cmp:?}");
    }
}

#[test]
fn a_place_a_step_comes_to_write_is_no_longer_one_nothing_changes_and_matches_full() {
    let base = |field: &str| {
        format!(
            "# fair\npub record flags {{ x: bool, y: bool }}\npub var f: flags\n\
             pub effect set writes f.{field}\n  rule r_set must then f.{field}'\n"
        )
    };
    let machine = "# fair\nuse base { set }\nenum st = idle | busy\nenum ev = go\nvar v: st\n\
                   machine m over v on ev initial idle otherwise stay\n  idle on go → busy do set\n";
    let rule = |then: &str| format!("# fair\nuse base {{ f }}\nrule r must then {then}\n");
    let before = keyed_of(&[
        ("base/base.fair", &base("y")),
        ("a/a.fair", machine),
        ("b/b.fair", &rule("f.x")),
        ("c/c.fair", &rule("¬ f.x")),
    ]);
    let after = apply_written(&before, &[("base/base.fair", &base("x"))]);
    assert_scoped(&before, &after);
    assert_scoped(&after, &before);
}

#[test]
fn machine_transitive_callee_rule_can_take_ids_and_layout_edits_match_full() {
    let effs_src = "\
# fair
use std.observed
pub enum stage = idle | sending | done
pub enum signal = go | sent
pub record parcel { stage: stage, weight: int }
pub interface Courier
  op Ship(int) → bool
pub component carrier
  via observed.outside
pub const few: list[int] = [0, 0, 0, 0, 0, 0, 0, 0]
pub const many: list[int] = few ++ few ++ few ++ few ++ few ++ few ++ few
pub fn long(xs: list[int]) → int
  | [] → 0
  | [_, ...@rest] → 1 + long(rest)
pub var p: parcel
pub effect inner reads p writes p.weight
  rule r_inner must then p.weight' := long(many ++ [p.weight]) ∧ p.weight' > 0
pub effect outer reads p writes p.weight do inner
";
    let effs_shifted = effs_src.replace(
        "  rule r_inner",
        "  rule r_first must then true\n  rule r_inner",
    );
    let m1_src = "\
# fair
use std.observed
use effs { Courier, carrier, outer, p, signal, stage }
component desk1
  machine m1 over p.stage on signal initial idle terminal done otherwise stay
    idle on go → sending do outer
    sending on sent → done
component user
  via observed.outside
flow user → desk1 { signal.go, signal.sent }
flow desk1 → carrier { Courier.Ship }
";
    let before = keyed_of(&[("effs/effs.fair", effs_src), ("m1/m1.fair", m1_src)]);
    let r_inner_key = key_of(&before, "effs.inner.r_inner");
    let after_ids = with_ids_without(&before, "\tr_inner\t");
    let cmp_ids = assert_matches_full(&before, &after_ids, ComparePath::PlacesOnly);

    let non_other: Vec<_> = before
        .check(Vec::new())
        .findings()
        .iter()
        .filter(|f| f.design_file() != Some(&fair_file("other/other.fair")))
        .cloned()
        .collect();
    assert!(
        non_other
            .iter()
            .any(|f| f.node() == Some(r_inner_key) && f.key().code.to_string() == "steps.undecided"),
        "expected transitive CanTake steps.undecided on r_inner, got {non_other:?}"
    );
    assert!(
        non_other.iter().all(|f| matches!(
            f.key().code.to_string().as_str(),
            "steps.undecided" | "open.silent"
        )),
        "fixture must have no unrelated findings: {non_other:?}"
    );
    assert!(
        (has_file_code(&cmp_ids.refused, "effs/effs.fair", "steps.undecided")
            || has_file_code(&cmp_ids.notes, "effs/effs.fair", "steps.undecided"))
            && cmp_ids
                .cleared
                .iter()
                .any(|f| f.node() == Some(r_inner_key)
                    && f.key().code.to_string() == "steps.undecided"),
        "expected unkeying r_inner to shift steps.undecided: {cmp_ids:?}"
    );

    // Inserting a sibling rule before unkeyed `r_inner` shifts its `FindingPlace::Unkeyed`
    // position (`0 -> 1`), moving the redirected `steps.undecided` finding on `m1`'s `CanTake` goal.
    let ids_no_r = after_ids.files().ids().expect("ids").clone();
    let after_shift = load_with_ids(
        after_ids.std(),
        &ids_no_r,
        &[("effs/effs.fair", &effs_shifted), ("m1/m1.fair", m1_src)],
    );
    let cmp_shift = assert_scoped(&after_ids, &after_shift);
    assert!(
        (has_file_code(&cmp_shift.refused, "effs/effs.fair", "steps.undecided")
            || has_file_code(&cmp_shift.notes, "effs/effs.fair", "steps.undecided"))
            && has_file_code(&cmp_shift.cleared, "effs/effs.fair", "steps.undecided"),
        "expected shifting unkeyed callee rule r_inner position to move steps.undecided: {cmp_shift:?}"
    );
}

#[test]
fn ids_only_deliverables_edit_rechecks_d_public_members_and_reflecting_rule() {
    let before = keyed_of(&[
        (
            "ws/pub.fair",
            "# fair\nvia deliver.workspace { path = \"../ws\", public = {} }\n",
        ),
        (
            "ws/priv_crate/pub.fair",
            "# fair\nvia deliver.crate { path = \"../ws/priv_crate\" }\npub const v: int = 1\n",
        ),
        (
            "caller/caller.fair",
            "# fair\nuse ws.priv_crate { v }\npub const c: int = v\n",
        ),
        (
            "refl/refl.fair",
            "# fair\nuse std.deliver\nuse ws.priv_crate\nrule r_grouped must then deliver.group_of(ws.priv_crate) ≠ none\n",
        ),
    ]);
    let after = with_ids_without(&before, "\tvia\tws\t");
    assert_ne!(before.deliverables(), after.deliverables());

    let cmp_drop = assert_matches_full(&before, &after, ComparePath::Deliverables);
    assert!(!before.check(Vec::new()).findings().iter().any(|f| {
        f.at().to_string().contains("refl/refl.fair")
            && fair_base::Plainly(f.text())
                .to_string()
                .contains("r_grouped")
    }));
    assert!(!cmp_drop.cleared.is_empty(), "{cmp_drop:?}");
    assert!(
        has_file(&cmp_drop.refused, "refl/refl.fair"),
        "{cmp_drop:?}"
    );

    let cmp_restore = assert_matches_full(&after, &before, ComparePath::Deliverables);
    assert!(
        has_file(&cmp_restore.cleared, "refl/refl.fair"),
        "{cmp_restore:?}"
    );
    assert!(!cmp_restore.refused.is_empty(), "{cmp_restore:?}");
}

#[test]
fn direct_answer_call_op_contract_rule_can_take_and_ids_edit_match_full() {
    let shared_src = "\
# fair
pub enum stage = idle | done
pub enum signal = go
pub record ticket { stage: stage, fee: int }
pub const few: list[int] = [0, 0, 0, 0, 0, 0, 0, 0]
pub const many: list[int] = few ++ few ++ few ++ few ++ few ++ few ++ few
pub fn long(xs: list[int]) → int
  | [] → 0
  | [_, ...@rest] → 1 + long(rest)
pub interface Worker
  op Work(ticket) → int reads this
pub rule r_work_unk must when Worker.Work then answer := long(many ++ [input.fee])
pub record Impl { n: int }
  provides Worker
    op Work reads this
pub effect need_zero(x: int)
  rule r_need must then x = 0
pub interface Desk
  op Take(ticket) writes input.fee
";
    let d1_calling = "\
# fair
use shared { Desk, Impl, need_zero }
record D1 { w: Impl }
  provides Desk
    op Take writes input.fee do w.Work(input), need_zero(w.Work(input).answer)
";
    let d1_dropped = "\
# fair
use shared { Desk, Impl }
record D1 { w: Impl }
  provides Desk
    op Take writes input.fee
";
    let m1_src = "\
# fair
use std.observed
use shared { Impl, need_zero, signal, stage, ticket }
component desk1
  var t: ticket
  var w: Impl
  machine m1 over t.stage on signal initial idle terminal done otherwise stay
    idle on go → done do w.Work(t), need_zero(w.Work(t).answer)
component user
  via observed.outside
flow user → desk1 { signal.go }
";
    let before = keyed_of(&[
        ("shared/shared.fair", shared_src),
        ("d1/d1.fair", d1_calling),
        ("m1/m1.fair", m1_src),
    ]);
    let r_work_key = key_of(&before, "shared.r_work_unk");
    let is_here =
        |f: &Finding| f.node() == Some(r_work_key) && f.key().code.to_string() == "steps.undecided";
    let after_drop = apply_written(&before, &[("d1/d1.fair", d1_dropped)]);
    let cmp_drop = assert_scoped(&before, &after_drop);

    let non_other: Vec<_> = before
        .check(Vec::new())
        .findings()
        .iter()
        .filter(|f| f.design_file() != Some(&fair_file("other/other.fair")))
        .cloned()
        .collect();
    assert!(
        non_other.iter().filter(|f| is_here(f)).count() >= 2,
        "{non_other:?}"
    );
    assert!(
        non_other.iter().all(|f| matches!(
            f.key().code.to_string().as_str(),
            "steps.undecided" | "open.silent"
        )),
        "{non_other:?}"
    );
    assert!(!cmp_drop.cleared.iter().any(is_here), "{cmp_drop:?}");

    let after_ids = with_ids_without(&before, "\tr_work_unk\t");
    let cmp_ids = assert_matches_full(&before, &after_ids, ComparePath::PlacesOnly);
    let cleared = cmp_ids.cleared.iter().filter(|f| is_here(f)).count();
    let added = cmp_ids
        .refused
        .iter()
        .chain(cmp_ids.notes.iter())
        .filter(|f| {
            f.design_file() == Some(&fair_file("shared/shared.fair"))
                && f.key().code.to_string() == "steps.undecided"
        })
        .count();
    assert!(cleared >= 2 && added >= 2, "{cmp_ids:?}");
}

#[test]
fn flow_via_meets_and_reflecting_attr_match_full() {
    let attrs_src = "\
# fair
pub type Pos = int where self > 0
pub record flow_cap { n: Pos }
  via attr { on = { `flow` } }
";
    let actors_src = "\
# fair
use std.observed
pub enum ev = tick
pub component a
  via observed.outside
pub component b
";
    let wiring_const = "\
# fair
use attrs { flow_cap }
use cfg { cap }
use actors { a, b, ev }
flow a → b { ev.tick }
  via flow_cap { n = cap }
";
    let before = keyed_of(&[
        ("attrs/attrs.fair", attrs_src),
        ("cfg/cfg.fair", "# fair\npub const cap: int = 1\n"),
        ("actors/actors.fair", actors_src),
        ("wiring/wiring.fair", wiring_const),
    ]);
    let after_bad = apply_written(
        &before,
        &[("cfg/cfg.fair", "# fair\npub const cap: int = -1\n")],
    );
    let cmp_bad = assert_scoped(&before, &after_bad);
    assert!(has_file_code(
        &cmp_bad.refused,
        "wiring/wiring.fair",
        "types.refinement"
    ));
    let cmp_fix = assert_scoped(&after_bad, &before);
    assert!(has_file_code(
        &cmp_fix.cleared,
        "wiring/wiring.fair",
        "types.refinement"
    ));

    let wiring_refl = "\
# fair
use std.world { machines }
use attrs { flow_cap }
use actors { a, b, ev }
fn cap_from_world → int = length(machines)
flow a → b { ev.tick }
  via flow_cap { n = cap_from_world }
";
    let mach_present = "\
# fair
enum st = idle
enum mev = go
record box { state: st }
machine m over box.state on mev initial idle
  idle on go → stay
";
    let r_before = keyed_of(&[
        ("attrs/attrs.fair", attrs_src),
        ("actors/actors.fair", actors_src),
        ("wiring/wiring.fair", wiring_refl),
        ("mach/mach.fair", mach_present),
    ]);
    let r_after = apply_written(&r_before, &[("mach/mach.fair", "# fair\nenum st = idle\n")]);
    let cmp_r = assert_scoped(&r_before, &r_after);
    assert!(has_file_code(
        &cmp_r.refused,
        "wiring/wiring.fair",
        "types.refinement"
    ));
}

/// An interface with a rule of its op, which `plain` breaks and `whole` breaks
/// where the design it reads says so.
fn two_providers<'a>(whole: &'a str, beside: &[(&'a str, &'a str)]) -> Design {
    let tally = (
        "tally/tally.fair",
        "# fair\npub interface Tally\n  op told() → int\n\
         pub rule r_none must when Tally.told then answer := 0\n",
    );
    let plain = (
        "plain/plain.fair",
        "# fair\nuse tally { Tally }\nrecord Plain { n: int }\n  provides Tally\n    \
         op told = 1\n",
    );
    let files = [tally, plain, ("whole/whole.fair", whole)];
    keyed_of(&files.iter().chain(beside).copied().collect::<Vec<_>>())
}

#[test]
fn a_rule_a_definition_that_reads_the_design_shares_with_another_matches_full() {
    let whole = "# fair\nuse std.world { machines }\nuse tally { Tally }\n\
                 record Whole { n: int }\n  provides Tally\n    op told = length(machines)\n";
    let machine = "# fair\nenum st = idle\nenum ev = go\nrecord box { state: st }\n\
                   machine m over box.state on ev initial idle\n  idle on go → stay\n";
    let before = two_providers(whole, &[("mach/mach.fair", machine)]);
    let after = apply_written(&before, &[("mach/mach.fair", "# fair\nenum st = idle\n")]);
    for (was, now) in [(&before, &after), (&after, &before)] {
        assert!(has_file(
            was.check(Vec::new()).findings(),
            "tally/tally.fair"
        ));
        let compared = assert_scoped(was, now);
        assert!(!has_file(&compared.cleared, "tally/tally.fair"));
        assert!(!has_file(&compared.refused, "tally/tally.fair"));
    }
}

#[test]
fn a_rule_a_definition_that_reads_the_deliverables_shares_with_another_matches_full() {
    let whole = "# fair\nuse std.deliver\nuse ws.priv_crate\nuse tally { Tally }\n\
                 record Whole { n: int }\n  provides Tally\n    \
                 op told = match deliver.group_of(ws.priv_crate) | none → 1 | _ → 0\n";
    let before = two_providers(
        whole,
        &[
            (
                "ws/pub.fair",
                "# fair\nvia deliver.workspace { path = \"../ws\", public = {} }\n",
            ),
            (
                "ws/priv_crate/pub.fair",
                "# fair\nvia deliver.crate { path = \"../ws/priv_crate\" }\n",
            ),
        ],
    );
    let after = with_ids_without(&before, "\tvia\tws\t");
    assert_ne!(before.deliverables(), after.deliverables());
    for (was, now) in [(&before, &after), (&after, &before)] {
        assert!(has_file(
            was.check(Vec::new()).findings(),
            "tally/tally.fair"
        ));
        let compared = assert_matches_full(was, now, ComparePath::Deliverables);
        assert!(!has_file(&compared.cleared, "tally/tally.fair"));
        assert!(!has_file(&compared.refused, "tally/tally.fair"));
    }
}

#[test]
fn a_provider_given_where_its_interface_is_asked_for_matches_full() {
    let word = "# fair\npub interface Word\n  op word() → text\n\
                pub fn said(w: Word) → text = w.word()\n";
    let provider = |says: &str| {
        format!(
            "# fair\nuse words {{ Word }}\npub record P {{ n: int }}\n  provides Word\n    \
             op word = {says}\npub const one: P = P {{ n = 1 }}\n"
        )
    };
    let before = keyed_of(&[
        ("words/words.fair", word),
        ("p/p.fair", &provider("\"a\"")),
        (
            "say/say.fair",
            "# fair\nuse words { said }\nuse p { one }\nrule r_said must then said(one) = \"a\"\n",
        ),
    ]);
    let after = apply_written(&before, &[("p/p.fair", &provider("\"b\""))]);
    let refused = assert_scoped(&before, &after).refused;
    assert!(has_file(&refused, "say/say.fair"), "{refused:?}");
    let cleared = assert_scoped(&after, &before).cleared;
    assert!(has_file(&cleared, "say/say.fair"), "{cleared:?}");
}

#[test]
fn what_a_step_s_call_of_a_provider_leaves_is_reached_and_matches_full() {
    let stack = |says: &str| {
        format!(
            "# fair\npub interface Stack\n  op Push(int) → bool writes this\n\
             pub rule r_says must when Stack.Push then {says}\n"
        )
    };
    let pile = |adds: &str, puts: &str| {
        format!(
            "# fair\nuse stack {{ Stack }}\npub record pile {{ items: list[int], total: int }}\n  \
             provides Stack\n    op Push writes items, total do bump(this, input)\n      \
             rule r_put must then items' = {puts} ∧ answer\n\
             pub effect bump(p: pile, n: int) writes p.total\n  \
             rule r_bump must then p.total' = p.total + {adds}\n"
        )
    };
    let step = "# fair\nuse pile { pile }\nenum st = idle | busy\nenum ev = go\n\
                record box { s: st, p: pile }\n\
                machine m over box.s on ev initial idle otherwise stay\n  \
                idle on go → busy do p.Push(3)\n\
                rule r_total for m must when s = idle ∧ s' = busy then p'.total = p.total + 3\n\
                rule r_items for m must when s = idle ∧ s' = busy then p'.items = p.items ++ [3]\n";
    let before = keyed_of(&[
        ("stack/stack.fair", &stack("answer")),
        ("pile/pile.fair", &pile("n", "items ++ [input]")),
        ("step/step.fair", step),
    ]);
    for (file, text) in [
        ("pile/pile.fair", pile("n + 1", "items ++ [input]")),
        ("pile/pile.fair", pile("n", "[input] ++ items ++ [input]")),
        ("stack/stack.fair", stack("answer := false")),
    ] {
        let after = apply_written(&before, &[(file, &text)]);
        let refused = assert_scoped(&before, &after).refused;
        let cleared = assert_scoped(&after, &before).cleared;
        assert!(has_file(&refused, "step/step.fair"), "{text}: {refused:?}");
        assert!(has_file(&cleared, "step/step.fair"), "{text}: {cleared:?}");
    }
}

#[test]
fn broken_flow_via_attr_matches_full() {
    let app_src = "\
# fair
use cfg { lim }
type Pos = int where self > 0
record Tag { n: Pos }
  via attr { on = { `flow` } }
component worker
flow Missing → worker { Ping }
  via Tag { n = lim }
";
    let before = keyed_of(&[
        ("cfg/cfg.fair", "# fair\npub const lim: int = 1\n"),
        ("app/app.fair", app_src),
    ]);
    let after = apply_written(
        &before,
        &[("cfg/cfg.fair", "# fair\npub const lim: int = -1\n")],
    );
    let cmp_bad = assert_scoped(&before, &after);
    assert!(
        has_file_code(&cmp_bad.refused, "app/app.fair", "types.refinement"),
        "expected broken flow via Tag Meets failure, got {cmp_bad:?}"
    );
    let cmp_fix = assert_scoped(&after, &before);
    assert!(
        has_file_code(&cmp_fix.cleared, "app/app.fair", "types.refinement"),
        "expected broken flow via Tag Meets failure to clear, got {cmp_fix:?}"
    );
}

#[test]
fn fn_reading_reached_instance_and_component_scope_matches_full() {
    let defs_src = "\
# fair
pub type Pos = int where self > 0
pub enum st = idle | busy
pub enum ev = tick
pub record Box1 { state: st, v: Pos }
pub record Box2 { state: st, v: int }
";
    let helper_src = "\
# fair
use defs { Pos }
pub fn read_v → Pos = v
";
    let mach_ok = "\
# fair
use defs { Box1, ev }
use helper { read_v }
machine m over Box1.state on ev initial idle otherwise stay
  idle on tick when read_v > 0 → busy
";
    let mach_bad = "\
# fair
use defs { Box2, ev }
use helper { read_v }
machine m over Box2.state on ev initial idle otherwise stay
  idle on tick when read_v > 0 → busy
";
    let mach_mixed = "\
# fair
use defs { Box1, Box2, ev }
use helper { read_v }
machine m over Box1.state on ev initial idle otherwise stay
  idle on tick when read_v > 0 → busy
machine m2 over Box2.state on ev initial idle otherwise stay
  idle on tick when read_v > 0 → busy
";
    let before = keyed_of(&[
        ("defs/defs.fair", defs_src),
        ("helper/helper.fair", helper_src),
        ("mach/mach.fair", mach_ok),
    ]);

    // 1. Switching calling machine from Box1 (v: Pos) to Box2 (v: int) breaks `read_v` Meets.
    let after_bad = apply_written(&before, &[("mach/mach.fair", mach_bad)]);
    let cmp_bad = assert_scoped(&before, &after_bad);
    assert_no_parse_or_name_errors(&before, "before", false);
    assert_no_parse_or_name_errors(&after_bad, "after_bad", false);
    assert!(
        has_file_code(&cmp_bad.refused, "helper/helper.fair", "types.refinement"),
        "expected read_v Meets failure when caller switches to Box2, got {cmp_bad:?}"
    );
    let cmp_fix = assert_scoped(&after_bad, &before);
    assert!(
        has_file_code(&cmp_fix.cleared, "helper/helper.fair", "types.refinement"),
        "expected read_v Meets failure to clear when caller restores Box1, got {cmp_fix:?}"
    );

    // 2. Adding a second calling machine over Box2 makes `read_v` Instance::Mixed.
    let after_mixed = apply_written(&before, &[("mach/mach.fair", mach_mixed)]);
    let cmp_mixed = assert_scoped(&before, &after_mixed);
    assert!(
        has_file(&cmp_mixed.refused, "helper/helper.fair"),
        "expected Instance::Mixed error on read_v when second machine over Box2 calls it: {cmp_mixed:?}"
    );
    let cmp_unmix = assert_scoped(&after_mixed, &before);
    assert!(
        has_file(&cmp_unmix.cleared, "helper/helper.fair"),
        "expected Instance::Mixed error on read_v to clear: {cmp_unmix:?}"
    );

    // 3. Component-scope helper `fn` reading bare component `var`: adding a second component
    // calling it drops the single-component scope and errors on `read_c`.
    let comp_helper = "# fair\npub type Pos = int where self > 0\npub fn read_c → Pos = lim\n";
    let comp_one = "\
# fair
use helper { Pos, read_c }
component c1
  var lim: Pos
  rule r1 must then read_c > 0
";
    let comp_two =
        format!("{comp_one}component c2\n  var lim: Pos\n  rule r2 must then read_c > 0\n");
    let c_before = keyed_of(&[("helper/helper.fair", comp_helper), ("c/c.fair", comp_one)]);
    let c_after = apply_written(&c_before, &[("c/c.fair", &comp_two)]);
    let cmp_c = assert_scoped(&c_before, &c_after);
    assert!(
        has_file(&cmp_c.refused, "helper/helper.fair"),
        "expected component-scope error on read_c when second component calls it: {cmp_c:?}"
    );
    let cmp_c_rev = assert_scoped(&c_after, &c_before);
    assert!(
        has_file(&cmp_c_rev.cleared, "helper/helper.fair"),
        "expected component-scope error on read_c to clear: {cmp_c_rev:?}"
    );
}

#[test]
fn flow_endpoint_outside_toggle_matches_full() {
    let disk_outside = "# fair\nuse std.observed\npub component disk\n  via observed.outside\n";
    let disk_inside = "# fair\npub component disk\n";
    let store_src = "\
# fair
use std.observed
use api { Disk, Store }
enum sst = ready
enum sev = ping
record srv { state: sst }
pub component store
  var s: srv
  machine sm over srv.state on sev initial ready
    ready on Store.Peek → stay do Disk.Fetch(input)
    ready on ping → stay
component user
  via observed.outside
flow user → store { ping, Store.Peek }
";
    let wiring_etc = "\
# fair
use std.clock
use disk { disk }
use store { store }
flow store → disk { etc }
  via clock.limit { most = 5s }
";
    let before = keyed_of(&[
        ("api/api.fair", API_DISK_STORE),
        ("disk/disk.fair", disk_outside),
        ("store/store.fair", store_src),
        ("wiring/wiring.fair", wiring_etc),
    ]);
    let after = apply_written(&before, &[("disk/disk.fair", disk_inside)]);
    let cmp_in = assert_scoped(&before, &after);
    assert!(has_code(&cmp_in.cleared, "waits.late"), "{cmp_in:?}");
    let cmp_out = assert_scoped(&after, &before);
    assert!(has_code(&cmp_out.refused, "waits.late"), "{cmp_out:?}");
}

#[test]
fn flow_carried_subset_edit_matches_full() {
    let evs_reply = "\
# fair
pub enum sev = start | reply | other
  subset allowed = reply
pub enum wev = req
";
    let evs_other = "\
# fair
pub enum sev = start | reply | other
  subset allowed = other
pub enum wev = req
";
    let actors_outside = "# fair\nuse std.observed\npub component client\n  via observed.outside\n";
    let srv_src = "\
# fair
use std.clock
use evs { sev, wev }
enum st = idle | waiting | done
enum wst = ready
record box { state: st }
record wbox { state: wst }
pub component srv
  var b: box
  machine m over b.state on sev initial idle terminal done
    idle on start → waiting do send(wev.req)
    waiting on reply → done
  rule r_ends for m must when start then ◇≤ 5s · b.state = st.done
pub component worker
  var wb: wbox
  machine wm over wb.state on wev initial ready
    ready on req → stay do send(sev.reply)
";
    let wiring_subset = "\
# fair
use std.clock
use evs { sev, wev }
flow client → srv { sev.start }
flow srv → worker { wev.req }
  via clock.limit { most = 1s }
flow worker → srv { sev.allowed }
  via clock.limit { most = 1s }
";
    let before = keyed_of(&[
        ("evs/evs.fair", evs_reply),
        ("app/actors.fair", actors_outside),
        ("app/srv.fair", srv_src),
        ("app/wiring.fair", wiring_subset),
    ]);
    let after = apply_written(&before, &[("evs/evs.fair", evs_other)]);
    let cmp = assert_scoped(&before, &after);
    assert_no_parse_or_name_errors(&before, "before", false);
    assert_no_parse_or_name_errors(&after, "after", false);
    assert!(
        has_file_code(&cmp.refused, "app/srv.fair", "steps.breaks")
            || has_file_code(&cmp.refused, "app/srv.fair", "waits.stalls"),
        "expected narrowing subset on unchanged reply flow to break bounded progress prover goal: {cmp:?}"
    );
    let cmp_rev = assert_scoped(&after, &before);
    assert!(
        has_file_code(&cmp_rev.cleared, "app/srv.fair", "steps.breaks")
            || has_file_code(&cmp_rev.cleared, "app/srv.fair", "waits.stalls"),
        "expected restoring subset on unchanged reply flow to clear bounded progress prover goal: {cmp_rev:?}"
    );
}

#[test]
fn sibling_machine_addition_and_removal_served_op_ambiguity_matches_full() {
    let srv_one = "\
# fair
use shared { S, box, ev, st }
component server
  var s1: box
  machine m1 over s1.state on ev initial idle
    idle on go → busy
    busy on go → idle
component client
flow client → server { go, S.Bump }
";
    let srv_ambiguous = srv_one.replace(
        "component client",
        "  var s2: box\n  machine m2 over s2.state on ev initial idle\n    idle on go → busy\n    busy on go → idle\ncomponent client",
    );
    let srv_taken = srv_ambiguous.replace(
        "component client",
        "    idle on S.Bump → stay\n    busy on S.Bump → stay\ncomponent client",
    );
    let before = keyed_of(&[
        ("shared/shared.fair", SHARED_SERVE_OP),
        ("srv/srv.fair", srv_one),
    ]);
    for variant in [&srv_ambiguous, &srv_taken] {
        let after = apply_written(&before, &[("srv/srv.fair", variant)]);
        let cmp_add = assert_scoped(&before, &after);
        assert!(
            has_file(&cmp_add.cleared, "shared/shared.fair"),
            "{cmp_add:?}"
        );
        let cmp_rem = assert_scoped(&after, &before);
        assert!(
            has_file(&cmp_rem.refused, "shared/shared.fair"),
            "{cmp_rem:?}"
        );
    }
    assert!(has_file(
        before.check(Vec::new()).findings(),
        "shared/shared.fair"
    ));
}

#[test]
fn multi_home_ambiguous_served_op_and_unmodelled_sibling_match_full() {
    let c1_ambig = "\
# fair
use shared { S, box, ev, st }
component c1
  var s1a: box
  machine m1a over s1a.state on ev initial idle otherwise stay
    idle on go → busy
  var s1b: box
  machine m1b over s1b.state on ev initial idle otherwise stay
    idle on go → busy
component client1
flow client1 → c1 { go, S.Bump }
";
    let c2_one = "\
# fair
use shared { S, box, ev, st }
component c2
  var s2a: box
  machine m2a over s2a.state on ev initial idle otherwise stay
    idle on go → busy
component client2
flow client2 → c2 { go, S.Bump }
";
    let c2_two = c2_one.replace(
        "component client2",
        "  var s2b: box\n  machine m2b over s2b.state on ev initial idle otherwise stay\n    idle on go → busy\ncomponent client2",
    );
    let c2_unmodelled = c2_one.replace(
        "component client2",
        "  var bad_state: int\n  machine m2bad over bad_state on ev initial idle\n    idle on go → stay\ncomponent client2",
    );
    let one = keyed_of(&[
        ("shared/shared.fair", SHARED_SERVE_OP),
        ("c1/c1.fair", c1_ambig),
        ("c2/c2.fair", c2_one),
    ]);
    for peer_src in [&c2_two, &c2_unmodelled] {
        let two = apply_written(&one, &[("c2/c2.fair", peer_src)]);
        let cmp_add = assert_scoped(&one, &two);
        assert!(has_file_code(
            &cmp_add.cleared,
            "shared/shared.fair",
            "steps.breaks"
        ));
        let cmp_del = assert_scoped(&two, &one);
        assert!(has_file_code(
            &cmp_del.refused,
            "shared/shared.fair",
            "steps.breaks"
        ));
    }
}

#[test]
fn top_level_reordering_served_rules_matches_full() {
    let served_r1_first = "\
# fair
use std.store
enum st = idle | busy
enum ev = go
record box { state: st }
interface S
  op Bump()
var c: store.cursor
effect set_bad writes c
  rule r_put must then c'.at := -1
component server
  var s: box
  machine m over s.state on ev initial idle otherwise stay
    idle on go → busy
component client
flow client → server { go, S.Bump }
rule r1 must when S.Bump then set_bad
rule r2 must when S.Bump then true
";
    let served_r2_first = served_r1_first.replace(
        "rule r1 must when S.Bump then set_bad\nrule r2 must when S.Bump then true",
        "rule r2 must when S.Bump then true\nrule r1 must when S.Bump then set_bad",
    );
    let before = keyed_of(&[("s/s.fair", served_r1_first)]);
    let r1_key = key_of(&before, "s.r1");
    let r2_key = key_of(&before, "s.r2");
    let after = apply_written(&before, &[("s/s.fair", &served_r2_first)]);
    let cmp = assert_scoped(&before, &after);
    assert!(
        cmp.cleared.iter().any(|f| f.node() == Some(r1_key))
            && cmp.refused.iter().any(|f| f.node() == Some(r2_key)),
        "{cmp:?}"
    );
}

#[test]
fn top_level_reordering_folder_via_matches_full() {
    let pub_fast_first = "\
# fair
use std.clock
via clock.limit { most = 1s }
via clock.limit { most = 5s }
";
    let pub_slow_first = "\
# fair
use std.clock
via clock.limit { most = 5s }
via clock.limit { most = 1s }
";
    let wiring_src = "\
# fair
use api { Disk }
use srv { disk, store }
flow store → disk { Disk.Fetch }
";
    let before = keyed_of(&[
        ("api/api.fair", API_DISK_STORE),
        ("srv/srv.fair", SRV_DISK_STORE),
        ("wiring/pub.fair", pub_fast_first),
        ("wiring/flows.fair", wiring_src),
    ]);
    let after = apply_written(&before, &[("wiring/pub.fair", pub_slow_first)]);
    let cmp = assert_scoped(&before, &after);
    assert!(has_code(&cmp.refused, "waits.late"), "{cmp:?}");
}

#[test]
fn use_form_edit_for_unkeyed_target_matches_full() {
    let b_folder = "# fair\nuse a.x\nrule r_check must then x = 1\n";
    let b_const = "# fair\nuse a { x }\nrule r_check must then x = 1\n";
    let base = keyed_of(&[("b/b.fair", b_folder)]);
    let ids = base.files().ids().expect("ids").clone();
    let files = |b_src| {
        load_with_ids(
            base.std(),
            &ids,
            &[
                ("a/a.fair", "# fair\npub const x: int = 1\n"),
                ("a/x/x.fair", "# fair\npub const y: int = 2\n"),
                ("b/b.fair", b_src),
            ],
        )
    };
    let before = files(b_folder);
    let after = files(b_const);
    let cmp = assert_scoped(&before, &after);
    assert!(has_file(&cmp.cleared, "b/b.fair"), "{cmp:?}");
}

#[test]
fn unit_scale_edit_in_flow_section_flow_and_folder_via_matches_full() {
    let units_fast = "# fair\npub unit tick = 100ms\n";
    let units_slow = "# fair\npub unit tick = 2s\n";
    let top_flow = "\
# fair
use std.clock
use api { Disk }
use srv { disk, store }
use units { tick }
flow store → disk { Disk.Fetch }
  via clock.limit { most = 5tick }
";
    let section_flow = "\
# fair
use std.clock
use api { Disk }
use srv { disk, store }
use units { tick }
section s
flow store → disk { Disk.Fetch }
  via clock.limit { most = 5tick }
";
    let folder_pub = "\
# fair
use std.clock
use units { tick }
via clock.limit { most = 5tick }
";
    let folder_flow = "\
# fair
use api { Disk }
use srv { disk, store }
flow store → disk { Disk.Fetch }
";
    let cases: [(&str, Vec<(&str, &str)>); 3] = [
        ("top-level flow via", vec![("wiring/flows.fair", top_flow)]),
        (
            "section flow via",
            vec![("wiring/flows.fair", section_flow)],
        ),
        (
            "folder via",
            vec![
                ("wiring/pub.fair", folder_pub),
                ("wiring/flows.fair", folder_flow),
            ],
        ),
    ];
    for (label, extra) in cases {
        let mut files = vec![
            ("units/units.fair", units_fast),
            ("api/api.fair", API_DISK_STORE),
            ("srv/srv.fair", SRV_DISK_STORE),
        ];
        files.extend(extra);
        let before = keyed_of(&files);
        let after = apply_written(&before, &[("units/units.fair", units_slow)]);
        assert_no_parse_or_name_errors(&before, label, false);
        assert_no_parse_or_name_errors(&after, label, false);
        let cmp = assert_scoped(&before, &after);
        assert!(
            has_code(&cmp.refused, "waits.late"),
            "expected {label} unit scale edit to add waits.late: {cmp:?}"
        );
        let cmp_rev = assert_scoped(&after, &before);
        assert!(
            has_code(&cmp_rev.cleared, "waits.late"),
            "expected {label} unit scale restore to clear waits.late: {cmp_rev:?}"
        );
    }
}

#[test]
fn default_field_record_in_flow_and_folder_via_matches_full() {
    let cfg_ok = "# fair\npub record Cfg { n: int = 1 }\n";
    let cfg_bad = "# fair\npub record Cfg { n: int = -1 }\n";
    let attrs_src = "\
# fair
pub type Pos = int where self > 0
pub record cap { n: Pos }
  via attr { on = { `flow`, folder } }
";
    let flow_via = "\
# fair
use api { Disk }
use srv { disk, store }
use attrs { cap }
use cfg { Cfg }
flow store → disk { Disk.Fetch }
  via cap { n = Cfg {}.n }
";
    let folder_pub = "\
# fair
use attrs { cap }
use cfg { Cfg }
via cap { n = Cfg {}.n }
";
    let folder_flow = "\
# fair
use api { Disk }
use srv { disk, store }
flow store → disk { Disk.Fetch }
";
    let cases: [(&str, Vec<(&str, &str)>); 2] = [
        ("flow via", vec![("wiring/flows.fair", flow_via)]),
        (
            "folder via",
            vec![
                ("wiring/pub.fair", folder_pub),
                ("wiring/flows.fair", folder_flow),
            ],
        ),
    ];
    for (label, extra) in cases {
        let mut files = vec![
            ("cfg/cfg.fair", cfg_ok),
            ("attrs/attrs.fair", attrs_src),
            ("api/api.fair", API_DISK_STORE),
            ("srv/srv.fair", SRV_DISK_STORE),
        ];
        files.extend(extra);
        let before = keyed_of(&files);
        let after = apply_written(&before, &[("cfg/cfg.fair", cfg_bad)]);
        assert_no_parse_or_name_errors(&before, label, false);
        assert_no_parse_or_name_errors(&after, label, false);
        let cmp = assert_scoped(&before, &after);
        assert!(
            has_code(&cmp.refused, "types.refinement"),
            "expected {label} default field edit to add types.refinement: {cmp:?}"
        );
        let cmp_rev = assert_scoped(&after, &before);
        assert!(
            has_code(&cmp_rev.cleared, "types.refinement"),
            "expected {label} default field restore to clear types.refinement: {cmp_rev:?}"
        );
    }
}

thread_local! {
    /// How many goals this test's comparisons decided.
    static ASKED: Cell<usize> = const { Cell::new(0) };
}

fn counted(count: usize, one: &(dyn Fn(usize) + Sync)) {
    ASKED.set(ASKED.get() + count);
    (0..count).for_each(one);
}

/// How many goals the comparison of `before` with its `edits` decides, held to
/// the full check first.
fn goals_asked(before: &Design, edits: &[(&str, &str)]) -> usize {
    let after = apply_written(before, edits);
    assert_scoped(before, &after);
    let std = std_loaded().deciding_by(counted);
    let [cold_before, cold_after] =
        [before, &after].map(|design| Design::load(&std, design.files().clone()));
    ASKED.set(0);
    let _ = cold_before.compared_with_path(&cold_after);
    ASKED.get()
}

#[test]
fn a_case_given_by_name_is_reached_through_each_wire_over_it_and_matches_full() {
    let kinds = |over: &str, on: &str| {
        format!(
            "# fair\nuse std.wire {{ wire, wire_name }}\nsection tones{over}\npub enum tone = dark_red | light{on}\n"
        )
    };
    let wire = |indent: &str| format!("\n{indent}via wire {{ case = kebab }}");
    let plain = kinds("", "");
    let before = keyed_of(&[
        ("kinds/kinds.fair", &plain),
        (
            "say/say.fair",
            "# fair\nuse kinds { tone }\nuse std.wire { name_of }\nfn said(t: tone) → text = name_of(t)\n\
             rule r_said must then said(tone.dark_red) = \"dark_red\"\n",
        ),
    ]);
    let moved = [
        ("kinds/kinds.fair", kinds(&wire("  "), "")),
        ("kinds/kinds.fair", kinds("", &wire("  "))),
        (
            "kinds/kinds.fair",
            plain.replace("dark_red", "dark_red via wire_name { name = \"red\" }"),
        ),
        (
            "kinds/pub.fair",
            format!("# fair\nuse std.wire {{ wire }}{}\n", wire("")),
        ),
    ];
    for (file, text) in moved {
        let after = apply_written(&before, &[(file, &text)]);
        let refused = assert_scoped(&before, &after).refused;
        assert!(has_file(&refused, "say/say.fair"), "{text}: {refused:?}");
        let cleared = assert_scoped(&after, &before).cleared;
        assert!(has_file(&cleared, "say/say.fair"), "{text}: {cleared:?}");
    }
}

#[test]
fn a_listed_value_that_comes_changes_or_goes_is_reached_and_matches_full() {
    let values = |more: &str| format!("# fair\nuse std.clock\nconst quiet: int = 1\n{more}");
    let (none, long, short) = (
        values(""),
        values("const tick: clock.limit = _ { most = 9s }\n"),
        values("const tick: clock.limit = _ { most = 1s }\n"),
    );
    let with = |text: &str| {
        keyed_of(&[
            (
                "refl/refl.fair",
                "# fair\nuse std.clock\nuse std.model\n\
                 rule r_short must then ∀ x ∈ model.declared(clock.limit) · x.most < 5s\n",
            ),
            ("vals/vals.fair", text),
        ])
    };
    let before = with(&none);
    for (was, now) in [(&none, &long), (&short, &long)] {
        let was = apply_written(&before, &[("vals/vals.fair", was)]);
        let now = apply_written(&was, &[("vals/vals.fair", now)]);
        let refused = assert_scoped(&was, &now).refused;
        assert!(has_code(&refused, "model.breaks"), "{refused:?}");
        let cleared = assert_scoped(&now, &was).cleared;
        assert!(has_code(&cleared, "model.breaks"), "{cleared:?}");
    }
}

/// `count` folders with `machine` in each, over a design with a rule of `f.x`.
fn beside_a_rule_at_rest(count: usize, machine: &str) -> Design {
    let base = "# fair\npub record flags { x: bool, y: bool }\npub var f: flags\n\
                pub rule r_rest must then f.x\n\
                pub effect set_y writes f.y\n  rule r_y must then f.y' := true\n\
                pub effect set_x writes f.x\n  rule r_x must then f.x' := false\n";
    let machines: Vec<(String, String)> = (0..count)
        .map(|nth| (format!("m{nth}/m{nth}.fair"), machine.to_owned()))
        .collect();
    let files = (machines.iter()).map(|(file, text)| (file.as_str(), text.as_str()));
    keyed_of(&files.chain([("base/base.fair", base)]).collect::<Vec<_>>())
}

fn machine_beside(does: &str) -> String {
    format!(
        "# fair\nuse base {{ f, set_x, set_y }}\nenum st = idle | busy\nenum ev = go\nvar v: st\n\
         machine m over v on ev initial idle otherwise stay\n  idle on go → busy{does}\n\
         rule r_own for m must then v = st.busy ⇒ f.x\n"
    )
}

#[test]
fn a_step_that_comes_to_change_what_was_at_rest_is_reached_everywhere_and_matches_full() {
    let before = beside_a_rule_at_rest(3, &machine_beside(" do set_y"));
    let after = apply_written(&before, &[("m0/m0.fair", &machine_beside(" do set_x"))]);
    for (was, now) in [(&before, &after), (&after, &before)] {
        let _ = assert_scoped(was, now);
    }
    let compared = assert_scoped(&before, &after);
    assert!(
        has_file(&compared.refused, "m1/m1.fair") || has_file(&compared.notes, "m1/m1.fair"),
        "the rule the others rest on is no longer at rest: {compared:?}"
    );
}

#[test]
fn a_value_is_asked_of_again_where_a_rule_that_it_is_given_changes() {
    let base = |rule: &str| format!("# fair\npub var cap: int\n{rule}");
    let user = "# fair\nuse base { cap }\nfn half(n: (int where self ≥ 5)) → int = n - 1\n\
        rule r_half must then half(cap) ≥ 4\n";
    let before = keyed_of(&[
        (
            "base/base.fair",
            &base("pub rule r_cap must then cap ≥ 5\n"),
        ),
        ("use/use.fair", user),
    ]);
    for rule in ["pub rule r_cap must then cap ≥ 2\n", ""] {
        let text = base(rule);
        let after = apply_written(&before, &[("base/base.fair", &text)]);
        let refused = assert_scoped(&before, &after).refused;
        let is_reached = has_file_code(&refused, "use/use.fair", "types.refinement");
        assert!(is_reached, "{text}: {refused:?}");
        let cleared = assert_scoped(&after, &before).cleared;
        let is_reached = has_file_code(&cleared, "use/use.fair", "types.refinement");
        assert!(is_reached, "{text}: {cleared:?}");
    }
}

#[test]
fn an_optional_that_a_provider_comes_to_be_given_is_reached_through_its_interface() {
    let using = |given: &str| {
        format!(
            "# fair\nuse kinds {{ claims, box }}\nfn used(b: box[{given}]) → bool = claims(b)\n"
        )
    };
    let kinds = "# fair\npub interface known\n  op is_known() → bool\n\
        rule always must when known.is_known then answer := true\n\
        pub record box[T] { v: T }\n  provides known\n    op is_known = this.v ≠ none\n\
        pub fn claims(b: known) → bool = b.is_known()\n  rule r_known must then result\n";
    let before = keyed_of(&[("kinds/kinds.fair", kinds), ("use/use.fair", &using("int"))]);
    let after = apply_written(&before, &[("use/use.fair", &using("int?"))]);
    let refused = assert_scoped(&before, &after).refused;
    assert!(has_file(&refused, "kinds/kinds.fair"), "{refused:?}");
    let cleared = assert_scoped(&after, &before).cleared;
    assert!(has_file(&cleared, "kinds/kinds.fair"), "{cleared:?}");
}

/// Each type parameter of `both` is given such a type before the edit too, and never both.
#[test]
fn types_that_a_function_comes_to_be_given_together_are_asked_of_its_body() {
    for (tested, ty) in [("x = none", "int?"), ("tagged(x) = \"a\"", "text")] {
        let using = |given: &str| {
            format!(
                "# fair\nuse kinds {{ both }}\n\
                fn used(x: {ty}, y: int, z: {given}) → int = both(x, y) + both(y, x) + both(x, z)\n"
            )
        };
        let kinds = format!(
            "# fair\ntype plus = int where self > 0\nfn half(n: plus) → int = n\n\
            fn tagged[T](x: T) → T ∪ text = x\n\
            fn weight[T](x: T) → int = (match {tested} | true → 0 | false → 1)\n\
            pub fn both[T, U](x: T, y: U) → int = half(weight(x) + weight(y))\n"
        );
        let before = keyed_of(&[
            ("kinds/kinds.fair", &kinds),
            ("use/use.fair", &using("int")),
        ]);
        let after = apply_written(&before, &[("use/use.fair", &using(ty))]);
        let refused = assert_scoped(&before, &after).refused;
        assert!(has_file(&refused, "kinds/kinds.fair"), "{refused:?}");
        let cleared = assert_scoped(&after, &before).cleared;
        assert!(has_file(&cleared, "kinds/kinds.fair"), "{cleared:?}");
    }
}

/// `used` takes no rule of a call that gives an optional, so it rests on the body alone.
#[test]
fn a_call_at_an_optional_is_asked_again_where_its_callee_loses_its_body() {
    let kinds = |body: &str| {
        format!(
            "# fair\npub type plus = int where self > 0\npub fn half(n: plus) → int = n\n\
             pub fn weight[T](x: T) → int{body}\n  rule is_one must when x = none then result = 1\n"
        )
    };
    let using = "# fair\nuse kinds { half, weight }\nfn used(x: int?) → int = half(weight(x))\n";
    let whole = kinds(" = (match x = none | true → 1 | false → 2)");
    let before = keyed_of(&[("kinds/kinds.fair", &whole), ("use/use.fair", using)]);
    for open in ["", " = ?"] {
        let after = apply_written(&before, &[("kinds/kinds.fair", &kinds(open))]);
        let refused = assert_scoped(&before, &after).refused;
        assert!(has_file(&refused, "use/use.fair"), "{open}{refused:?}");
        let cleared = assert_scoped(&after, &before).cleared;
        assert!(has_file(&cleared, "use/use.fair"), "{open}{cleared:?}");
    }
}

#[test]
fn an_edit_of_one_machine_asks_nothing_more_of_a_design_with_more_beside_it() {
    // Each reads `f.x` where it steps and in no rule of its own.
    let machine = (machine_beside(""))
        .replace("go → busy", "go\n    | f.x → busy\n    | ¬ f.x → stay")
        .replace("⇒ f.x", "⇒ v ≠ st.idle");
    let edit = machine.replace("| ¬ f.x → stay", "| ¬ f.x → busy");
    let asked = |count| {
        goals_asked(
            &beside_a_rule_at_rest(count, &machine),
            &[("m0/m0.fair", &edit)],
        )
    };
    assert_eq!(asked(2), asked(9));
}

#[test]
fn an_edit_of_one_provider_asks_nothing_more_of_a_design_with_more_beside_it() {
    let provider = |name: &str, says: &str| {
        format!(
            "# fair\nuse words {{ Word }}\npub record {name} {{ n: int }}\n  provides Word\n    \
             op word = {says}\nfn of_{name}(x: {name}) → text = x.word()\n\
             rule r_{name} must then ∀ x ∈ {name} · of_{name}(x) ≠ \"\"\n"
        )
    };
    let design = |count: usize| {
        let each: Vec<(String, String)> = (0..count)
            .map(|nth| {
                (
                    format!("p{nth}/p{nth}.fair"),
                    provider(&format!("P{nth}"), "\"a\""),
                )
            })
            .collect();
        let files = (each.iter()).map(|(file, text)| (file.as_str(), text.as_str()));
        let word = (
            "words/words.fair",
            "# fair\npub interface Word\n  op word() → text\n",
        );
        keyed_of(&files.chain([word]).collect::<Vec<_>>())
    };
    let edit = provider("P0", "\"\"");
    let asked = |count| goals_asked(&design(count), &[("p0/p0.fair", &edit)]);
    assert_eq!(asked(2), asked(9));
}

#[test]
fn the_answer_is_the_same_however_the_goals_are_run() {
    fn backwards_and_not_all(count: usize, one: &(dyn Fn(usize) + Sync)) {
        (0..count).rev().step_by(2).for_each(one);
    }
    let std = std_loaded().deciding_by(backwards_and_not_all);
    let before = beside_a_rule_at_rest(3, &machine_beside(" do set_y"));
    let after = apply_written(&before, &[("m0/m0.fair", &machine_beside(" do set_x"))]);
    let [was, now] = [&before, &after].map(|design| Design::load(&std, design.files().clone()));
    let (compared, _) = was.compared_with_path(&now);
    assert_eq!(compared, full_compared(&before, &after));
    assert_eq!(
        now.check(Vec::new()).findings(),
        after.check(Vec::new()).findings()
    );
}
