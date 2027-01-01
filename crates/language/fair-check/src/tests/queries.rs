//! One targeted test per new design-query function, one for `writes_of`
//! returning `model.undecided`, and one for model-rule break placement and
//! wording.

use std::sync::Arc;

use fair_base::Plainly;
use fair_deliver::{Deliverables, DeliveredDesign};

use super::Design;

fn model_findings(text: &str) -> Vec<(String, String)> {
    Design::load(text)
        .checked()
        .findings()
        .filter(|f| f.code().to_string().starts_with("model."))
        .map(|f| (f.code().to_string(), Plainly(&f.message()).to_string()))
        .collect()
}

fn check_files(files: &[(&str, &str)]) -> Vec<(String, String, u32)> {
    let read = fair_deliver::fixture::design(files);
    let delivered = DeliveredDesign::new(&read.interpreted, Arc::new(Deliverables::default()));
    let checked = crate::check(&delivered).expect("std checks");
    checked
        .findings()
        .map(|f| {
            let span = f.span();
            let line = if !span.file().is_std() && files.len() == 1 {
                u32::try_from(
                    files[0].1[..span.start() as usize]
                        .bytes()
                        .filter(|&b| b == b'\n')
                        .count(),
                )
                .expect("line count fits in u32")
                    + 1
            } else {
                0
            };
            (
                f.code().to_string(),
                Plainly(&f.message()).to_string(),
                line,
            )
        })
        .collect()
}

#[test]
fn kind_as_set_and_inside() {
    let text = "\
use std.model { inside }
enum st = idle | busy | done
enum ev = go
record box { s: st, ok: bool }
component worker
  var b: box
  machine m over b.s on ev initial idle terminal done otherwise stay
    idle on go
      | b.ok → busy
      | else → done
rule r_kind must then (
  length(each c ∈ KIND[`component`] · c) = 1
  ∧ length(inside(worker, KIND[`machine`])) = 1
  ∧ length(inside(worker.m, KIND[transition])) = 2
  ∧ (each t ∈ KIND[transition] · t) = inside(worker.m, KIND[transition])
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn owner_of_machine_and_children() {
    let text = "\
use std.model { inside, owner_of }
enum st = idle | done
enum ev = go
record box { s: st }
component worker
var b: box
machine m of worker over b.s on ev initial idle terminal done otherwise stay
  idle on go → done
rule r_owner must then (
  owner_of(m) = worker
  ∧ (∀ t ∈ inside(m, KIND[transition]) · owner_of(t) = m)
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn imports_of_folders_and_extra() {
    let findings = check_files(&[
        ("dep/pub.fair", "# fair\npub const k: int = 1\n"),
        (
            "app/x.fair",
            "# fair\nuse std.model { imports_of }\nuse dep\nuse extra.claude_code\n\
             rule r_imp must then dep ∈ imports_of(app) ∧ claude_code ∈ imports_of(app)\n",
        ),
    ]);
    let model: Vec<_> = findings
        .into_iter()
        .filter(|(c, ..)| c.starts_with("model."))
        .collect();
    assert_eq!(model, Vec::new());
}

#[test]
fn steps_of_machine_and_component() {
    let text = "\
use std.model { steps_of }
enum st = idle | done
enum ev = go
record box { s: st }
interface Work
  op Save(int) → int
component caller
component worker
  var b: box
  machine m over b.s on ev initial idle terminal done otherwise stay
    idle on go → done
flow caller → worker { Work.Save }
rule r_save must when Work.Save then answer := input
rule r_steps must then (
  length(steps_of(worker.m)) = 1
  ∧ r_save ∈ steps_of(worker)
  ∧ length(steps_of(worker)) = 2
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn calls_of_step_and_effect() {
    let text = "\
use std.model { calls_of, inside }
enum st = idle | done
enum ev = go
record box { s: st }
var x: int
effect step_a writes x
  rule r_a must then x' := 1
effect step_b writes x
  rule r_b must then x' := 2
effect both writes x do step_a, step_b
component worker
  var b: box
  machine m over b.s on ev initial idle terminal done otherwise stay
    idle on go → done do step_a, both
rule r_calls must then (
  calls_of(both) = [step_a, step_b]
  ∧ (∀ s ∈ inside(worker.m, KIND[transition]) · calls_of(s) = [step_a, both])
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn folder_of_takes_of_sends_of_and_runs_over() {
    let findings = check_files(&[(
        "app/x.fair",
        "\
# fair
use std.model { folder_of, runs_over, sends_of, steps_of, takes_of }
enum st = idle | done
enum ev = go | ping | pong
  subset triggers = go | ping
record box { s: st }
interface Api
  op Kick(int) → int
component caller
component worker
  var b: box
  var bare: st
  effect notify writes bare
    rule r_n must then send(ev.pong) ∧ bare' := st.done
  machine m over b.s on ev initial idle terminal done otherwise stay
    idle on go → done do send(ev.ping), notify
  machine bare_m over bare on ev initial idle terminal done otherwise stay
    idle on ping → done
flow caller → worker { Api.Kick }
rule r_kick must when Api.Kick then answer := input
rule r_subset must when ev.triggers then worker.bare' = worker.bare
rule r_queries must then (
  folder_of(worker) = app
  ∧ folder_of(app) = app
  ∧ (∀ f ∈ flows · folder_of(f) = app)
  ∧ runs_over(worker.m) = box
  ∧ runs_over(worker.bare_m) = none
  ∧ (∀ s ∈ steps_of(worker.m) · takes_of(s) = { ev.go } ∧ sends_of(s) = { ev.ping })
  ∧ sends_of(worker.notify) = { ev.pong }
  ∧ takes_of(r_kick) = { Api.Kick }
  ∧ takes_of(r_subset) = { ev.go, ev.ping }
)
",
    )]);
    let model: Vec<_> = findings
        .into_iter()
        .filter(|(c, ..)| c.starts_with("model."))
        .collect();
    assert_eq!(model, Vec::new());
}

#[test]
fn reads_of_and_writes_of_places() {
    let text = "\
use std.model { inside, reads_of, writes_of }
use std.process
use std.store
via process.runs
store.file dst_f { path = \"b.json\", holds = text }
enum st = idle | done
enum ev = go
record box { s: st }
var total: int
rule r_check must then total ≥ 0
effect copy_over reads total writes dst_f
  rule r_copy must then total > 0 ⇒ store.write(dst_f)
component worker
  var b: box
  machine m over b.s on ev initial idle terminal done otherwise stay
    idle on go → done do copy_over
rule r_rw must then (
  (∃ v ∈ reads_of(r_check) · v ∈ KIND[`var`])
  ∧ (∃ v ∈ reads_of(copy_over) · v ∈ KIND[`var`])
  ∧ dst_f ∈ writes_of(copy_over)
  ∧ (∀ s ∈ inside(worker.m, KIND[transition]) · dst_f ∈ writes_of(s))
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn writes_of_unknown_or_param_is_model_undecided() {
    // Unknown writes: a step calling `unwind` has open writes (`Reach::Everything`).
    let open = "\
use std.model { inside, writes_of }
enum st = idle | done
enum ev = go
record box { s: st }
var x: int
effect step_a writes x
  rule r_a must then x' := 1
var b: box
machine m over b.s on ev initial idle terminal done otherwise stay
  idle on go → done do step_a, unwind
rule r_open must then ∀ s ∈ inside(m, KIND[transition]) · writes_of(s) = {}
";
    let open_found = model_findings(open);
    assert_eq!(open_found.len(), 1, "{open_found:?}");
    assert_eq!(open_found[0].0, "model.undecided", "{open_found:?}");

    // Parameter write gives no smaller set: comes out undecided naming the parameter.
    let param = "\
use std.model { writes_of }
use std.store
effect touch(f: store.file[int]) writes f
  rule r_touch must then store.write(f)
rule r_param must then writes_of(touch) = {}
";
    let findings = check_files(&[("a/x.fair", &format!("# fair\n{param}"))]);
    let undecided: Vec<_> = findings
        .into_iter()
        .filter(|(c, ..)| c == "model.undecided")
        .collect();
    assert_eq!(undecided.len(), 1, "{undecided:?}");
    assert!(
        undecided[0].1.contains("touch.f"),
        "expected parameter name in message, got: {}",
        undecided[0].1
    );
}

#[test]
fn ends_machine_terminal_and_exit() {
    let text = "\
use std.model { ends_machine, inside }
enum st = idle | busy | done
enum ev = go | stop
record box { s: st }
var b: box
machine m over b.s on ev initial idle terminal done otherwise stay
  idle on go → busy
  busy on go → done
  busy on stop → exit
rule r_ends must then (
  length(each s ∈ inside(m, KIND[transition]) where ends_machine(s) · s) = 2
  ∧ length(each s ∈ inside(m, KIND[transition]) where ¬ ends_machine(s) · s) = 1
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn served_by_component() {
    let text = "\
use std.model { served_by }
interface Api
  op Ping(int) → int
component srv
  rule r_ping must when Api.Ping then answer := input
rule r_served must then served_by(Api.Ping) = { srv }
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn open_in_fn_const_and_rule() {
    let text = "\
use std.model { open_in }
const open_c: int = ?
fn open_f(n: int) → int ∈ int
fn closed_f(n: int) → int = n + 1
fn uses_open(n: int) → int = open_f(n) + open_c
rule r_uses must then ∀ n ∈ int · uses_open(n) ≥ 0
rule r_closed must then ∀ n ∈ int · closed_f(n) = n + 1
rule r_open_in must then (
  open_in(closed_f) = {}
  ∧ open_in(r_closed) = {}
  ∧ open_in(open_f) ≠ {}
  ∧ (∃ f ∈ open_in(r_uses) · f ∈ KIND[`fn`])
  ∧ (∃ c ∈ open_in(r_uses) · c ∈ KIND[`const`])
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn carried_to_carried_back() {
    let text = "\
use std.model { carried_back, carried_to }
record tok { raw: text }
record req { t: tok }
record resp { out: tok }
interface Api
  op Call(req) → resp
component a
component b
flow a → b { Api.Call }
rule r_flow must then (
  (∀ fl ∈ KIND[`flow`] · tok ∈ carried_to(fl) ∧ tok ∈ carried_back(fl) ∧ (∀ f ∈ fields(req) · f ∈ carried_to(fl)) ∧ (∀ f ∈ fields(resp) · f ∈ carried_back(fl)))
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn carries_takes_of_and_sends_of() {
    let text = "\
use std.model { carries, inside, sends_of, steps_of, takes_of }
enum st = idle | busy
enum ev = req | ack | note
record box { s: st }
interface Api
  op Fast(int) → int
  op Slow(int) → int
component client
component worker
  var b: box
  effect emit_ack do send(ack)
  machine m over b.s on ev initial idle otherwise stay
    idle on req → busy do emit_ack
    busy on Api.Fast → idle do send(note)
  rule r_slow must when Api.Slow then answer := input
flow client → worker { Api.Fast, etc }
rule r_queries must then (
  (∀ f ∈ flows · carries(f) = { Api.Fast, Api.Slow, ev.req, ev.ack, ev.note })
  ∧ (∀ t ∈ inside(worker.m, KIND[transition]) · takes_of(t) ⊆ { ev.req, Api.Fast })
  ∧ (∃ t ∈ inside(worker.m, KIND[transition]) · takes_of(t) = { ev.req } ∧ sends_of(t) = {})
  ∧ (∃ t ∈ inside(worker.m, KIND[transition]) · takes_of(t) = { Api.Fast } ∧ sends_of(t) = { ev.note })
  ∧ sends_of(worker.emit_ack) = { ev.ack }
  ∧ takes_of(worker.r_slow) = { Api.Slow }
  ∧ worker.r_slow ∈ steps_of(worker)
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn version_after_and_path_overlaps() {
    let text = "\
use std.observed { version_after }
use std.world { path_overlaps }
rule r_helpers must then (
  version_after(\"2.10\", \"2.9\")
  ∧ ¬ version_after(\"2.5\", \"2.40\")
  ∧ path_overlaps(\"src/lib.rs\", \"/\")
  ∧ path_overlaps(\"/etc/hosts\", \"/\")
  ∧ path_overlaps(\"src/lib.rs\", \"./\")
  ∧ path_overlaps(\"./\", \"src/lib.rs\")
  ∧ path_overlaps(\".\", \"src/lib.rs\")
  ∧ path_overlaps(\"src/x\", \"./src\")
  ∧ ¬ path_overlaps(\"/etc/hosts\", \"./\")
  ∧ ¬ path_overlaps(\"~/.config\", \"./\")
  ∧ ¬ path_overlaps(\"../other/lib.rs\", \"./\")
  ∧ ¬ path_overlaps(\"src/lib.rs\", \"\")
  ∧ path_overlaps(\".git/\", \".git/HEAD\")
  ∧ path_overlaps(\".git/HEAD\", \".git/\")
  ∧ path_overlaps(\".git/\", \"a/.git/HEAD\")
  ∧ ¬ path_overlaps(\"a/.git/\", \".git/HEAD\")
  ∧ ¬ path_overlaps(\"docs/\", \"src/lib.rs\")
  ∧ path_overlaps(\"/etc/hosts\", \"/etc/\")
  ∧ path_overlaps(\"/home/u/.claude.json\", \".claude.json\")
  ∧ ¬ path_overlaps(\"/etc/hosts\", \"/var/log\")
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn model_rule_break_places_at_innermost_design_node_and_names_nodes() {
    let src = "\
# fair
use std.process
use std.store
use std.secret { secret }
use std.observed
via process.runs
store.file kept { path = \"a.json\", holds = int }
store.file extra { path = \"b.json\", holds = int }
enum st = idle | busy | done
enum ev = go
record box { s: st, ok: bool }
record tok { raw: text }
record msg { token: tok }
  via secret { stays = worker, to = {} }
interface Api
  op Send(msg) → int
component worker
  via store.frame { writes = { kept } }
  var b: box
  machine m over b.s on ev initial idle terminal done otherwise stay
    idle on go
      | b.ok → busy do store.write(kept)
      | else → done do store.write(extra)
component ext
  via observed.outside
flow worker → ext { Api.Send }
";
    let findings = check_files(&[("a/x.fair", src)]);
    let breaks: Vec<_> = findings
        .into_iter()
        .filter(|(code, ..)| code == "model.breaks")
        .collect();
    // 1) frame_writes stands at the failing transition (line 21) and prints the case line text.
    let frame_break = breaks
        .iter()
        .find(|(_, msg, _)| msg.contains("frame_writes"))
        .unwrap_or_else(|| panic!("expected frame_writes break in {breaks:?}"));
    assert_eq!(frame_break.2, 21, "wrong line: {frame_break:?}");
    assert!(
        frame_break
            .1
            .contains("idle on go | else → done do store.write(extra)"),
        "expected transition case text in: {}",
        frame_break.1
    );
    // 2) secret_not_carried_outside stands at the flow line (line 26) and cites full path `a.msg`.
    let secret_break = breaks
        .iter()
        .find(|(_, msg, _)| msg.contains("secret_not_carried_outside"))
        .unwrap_or_else(|| panic!("expected secret_not_carried_outside break in {breaks:?}"));
    assert_eq!(secret_break.2, 26, "wrong line: {secret_break:?}");
    assert!(
        secret_break.1.contains("flow worker → ext { Api.Send }")
            && secret_break.1.contains("a.msg"),
        "expected flow line and secret path in: {}",
        secret_break.1
    );
}

#[test]
fn model_rule_reports_undecided_beside_breaks_each_at_its_node() {
    let src = "\
# fair
use std.clock
use std.load
interface Api
  op Work(int) → int
    via clock.limit { most = 1s }
component caller
component broken
  via load.capacity { most = 10 }
component open
  via load.capacity { most = 10 }
flow caller → broken { Api.Work }
  via load.rate { most = 100, per = 1s }
flow caller → open { Api.Work }
";
    let findings = check_files(&[("a/x.fair", src)]);
    let breaks: Vec<_> = findings
        .iter()
        .filter(|(code, ..)| code == "model.breaks")
        .collect();
    let undecided: Vec<_> = findings
        .iter()
        .filter(|(code, ..)| code == "model.undecided")
        .collect();
    assert_eq!(breaks.len(), 1, "expected one break: {findings:?}");
    assert_eq!(
        breaks[0].2, 8,
        "break should be placed at broken (line 8): {breaks:?}"
    );
    assert!(
        breaks[0].1.contains("a.broken"),
        "break should name broken: {:?}",
        breaks[0]
    );
    assert_eq!(undecided.len(), 1, "expected one undecided: {findings:?}");
    assert_eq!(
        undecided[0].2, 10,
        "undecided should be placed at open (line 10): {undecided:?}"
    );
}

#[test]
fn fields_of_defaults_holes_types_names_and_pairs() {
    let text = "\
use std.model {
  fields_of,
  has_default,
  holes_of,
  inside,
  is_collection,
  is_map,
  is_optional,
  precedes,
  record_of,
  written_name
}
use std.sets { pairs_of }
use std.wire { wire }
record inner { x: int }
record sample {
  first: text,
  opt: int? = 1,
  tags: list[text],
  meta: map[text, int]?,
  sub: inner?
}
  via wire { case = camel }
enum choice = a { p: int, q: text } | b
const path_tpl: template[sample] = \"/items/{first}/{opt}\"
rule r_queries must then (
  length(fields_of(sample)) = 5
  ∧ (∃ v ∈ inside(choice, KIND[variant]) · length(fields_of(v)) = 2)
  ∧ holes_of(path_tpl) = { \"first\", \"opt\" }
  ∧ pairs_of([1, 2, 3]) = [(1, 2), (1, 3), (2, 3)]
  ∧ (
    match (nth(fields_of(sample), 0), nth(fields_of(sample), 1))
    | (@f0 ∈ KIND[field], @f1 ∈ KIND[field]) → (
      ¬ has_default(f0)
      ∧ has_default(f1)
      ∧ written_name(f0) = \"first\"
      ∧ precedes(f0, f1)
      ∧ ¬ precedes(f1, f0)
      ∧ ¬ is_optional(f0.type)
      ∧ is_optional(f1.type)
      ∧ ¬ is_collection(f0.type)
      ∧ record_of(f0.type) = none
    )
    | _ → false
  )
  ∧ (
    match (nth(fields_of(sample), 2), nth(fields_of(sample), 3), nth(fields_of(sample), 4))
    | (@f2 ∈ KIND[field], @f3 ∈ KIND[field], @f4 ∈ KIND[field]) → (
      is_collection(f2.type)
      ∧ ¬ is_map(f2.type)
      ∧ is_map(f3.type)
      ∧ record_of(f4.type) = inner
    )
    | _ → false
  )
)
";
    assert_eq!(model_findings(text), Vec::new());
}

#[test]
fn design_node_functions_and_wire_name_of_decide_symbolic_enum_values() {
    let text = "\
use std.model { owner_of, written_name }
use std.observed
use std.wire { name_of, wire, wire_name }
record label { text: text }
  via attr { on = { variant } }
enum phase =
  | idle via label { text = \"waiting\" }
  | in_progress via wire_name { name = \"running\" }
  | done_now
  via wire { case = camel }
enum ev = start | finish | reset
record job { state: phase }
component caller
  via observed.outside
component worker
  var j: job
  machine m over j.state on ev initial idle otherwise stay
    idle on start → in_progress
    in_progress on finish → done_now
    done_now on reset → idle
  rule r_wire_holds must then name_of(j.state) ∈ { \"idle\", \"running\", \"doneNow\" }
  rule r_wire_breaks must then name_of(j.state) ≠ \"running\"
  rule r_written_holds must then written_name(j.state) ∈ { \"idle\", \"in_progress\", \"done_now\" }
  rule r_owner_holds must then owner_of(j.state) = phase
  rule r_attr_holds must then (
    match attr_of(j.state, label)
    | none → j.state ≠ phase.idle
    | @l → l.text = \"waiting\"
  )
flow caller → worker { start, finish, reset }
";
    let design = crate::tests::Design::load(text);
    let checked = design.checked();
    let all: Vec<String> = checked
        .findings()
        .map(|shown| format!("{}: {}", shown.code(), fair_base::Plainly(&shown.message())))
        .collect();
    let breaks: Vec<String> = checked
        .findings()
        .filter(|shown| shown.code().to_string().ends_with(".breaks"))
        .map(|shown| fair_base::Plainly(&shown.message()).to_string())
        .collect();
    assert_eq!(
        breaks.len(),
        1,
        "only r_wire_breaks should break; breaks={breaks:?}, all={all:#?}"
    );
    assert!(breaks[0].contains("r_wire_breaks"), "{breaks:?}");
}
