//! Lines a tool makes without text, added to a design, read back as the
//! nodes they declare, leave the design's own text as it was, and check
//! with no error.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{
    DesignFile, DesignHome, DesignPath, FolderPath, Name, NodePath, RepoDir, TextFile,
};
use fair_edit::{DesignTexts as _, TextOfDesign as _};
use fair_form::Format as _;
use fair_lang::{
    BlockerKind, ConstLiteral, Declarations, Design, DesignText, EvidenceKind, FieldValue,
    MadeCall, MadeLine, MadeOp, MadeType, MadeValue, NodeName, PartKind, RowOutcome, Std, fixture,
};

fn design_text(text: &str) -> DesignText {
    DesignText::read_bytes(text.as_bytes()).expect("design text")
}

fn name(text: &str) -> Name {
    text.parse().expect("a name")
}

fn path(words: &[&str]) -> NodePath {
    NodePath::of(words.iter().map(|word| name(word)).collect()).expect("a path")
}

fn named(words: &[&str]) -> MadeType {
    MadeType::named(path(words))
}

fn design_path(text: &str) -> DesignPath {
    text.parse().expect("a design path")
}

#[test]
fn made_lines_read_back_as_their_nodes_after_the_held_text_and_check() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let (held, made) = (design_path("base/base.fair"), design_path("app/app.fair"));
    let held_text = "# fair\npub record note { text: text }\n";
    let files: BTreeMap<DesignFile, DesignText> =
        [(DesignFile::fair(held.clone()), design_text(held_text))].into();
    let design = Design::load(&std, files.into_iter().collect());
    let added: BTreeMap<DesignPath, Vec<MadeLine>> = [
        (held.clone(), lines(&std)),
        (
            made.clone(),
            vec![
                MadeLine::import(FolderPath::of([name("base")])),
                MadeLine::alias(name("notes"), Vec::new(), named(&["base", "note"])).exported(),
            ],
        ),
    ]
    .into();
    let edit = design.add_lines(&added).expect("the lines write");
    let after = edit.after();
    let base = after.files().texts()[&TextFile::Fair(held)].text();
    assert!(base.starts_with(held_text), "{base}");
    assert!(
        base.contains("  rule look_calls must then step\n"),
        "{base}"
    );
    assert!(
        after.files().texts()[&TextFile::Fair(made)]
            .text()
            .starts_with("# fair\nuse base\n")
    );

    let kinds: BTreeMap<Name, PartKind> = (after.parts().iter())
        .filter_map(|part| {
            let node = part.as_node().filter(|node| node.parent.is_none())?;
            Some((node.label.path()?.last().clone(), node.kind))
        })
        .collect();
    for line in added.values().flatten() {
        if let Some(own) = line.name() {
            assert!(kinds.contains_key(own), "{own} reads back: {kinds:?}");
        }
    }
    assert_eq!(
        kinds.get(&name("step")).map(|kind| kind.name()),
        Some("effect")
    );
    assert!(
        kinds
            .get(&name("Store"))
            .is_some_and(|kind| kind.is_interface())
    );
    assert_eq!(after.deliverables().iter().count(), 1);
    let checked = after.check(Vec::new());
    let errors: Vec<String> = (checked.findings().iter())
        .filter(|found| found.severity().is_error())
        .map(|found| format!("{} {}", found.at(), fair_base::Plainly(found.text())))
        .collect();
    assert_eq!(errors, Vec::<String>::new());
}

#[test]
fn const_stated_evaluates_computed_constants() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let text = "\
# fair 1.0
const base: int = 50
const doubled: int = base + base
const labels: list[text] = [\"alpha\", \"beta\"]
const window: duration = 1h + 30m
const waits: list[duration] = [30s, 168h]
const open_val: int = ?
";
    let files: BTreeMap<DesignFile, DesignText> = [(
        DesignFile::fair(design_path("project.fair")),
        design_text(text),
    )]
    .into();
    let design = Design::load(&std, files.into_iter().collect());
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");
    let node_key = |word: &str| {
        let name: NodeName = word.parse().expect("node name");
        minted.resolve(&name).expect("resolved key")
    };
    let doubled = node_key("doubled");
    let doubled_stated = minted.const_stated(doubled).expect("doubled stated");
    assert_eq!(doubled_stated.to_string(), "100");
    let doubled_lits: Vec<String> = doubled_stated
        .literals
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(doubled_lits, ["100"]);
    let labels = node_key("labels");
    let labels_stated = minted.const_stated(labels).expect("labels stated");
    assert_eq!(labels_stated.to_string(), "[\"alpha\", \"beta\"]");
    let labels_lits: Vec<String> = labels_stated
        .literals
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(labels_lits, ["alpha", "beta"]);
    for (name, said, millis) in [
        ("window", "90m", vec![5_400_000]),
        ("waits", "30s, 7d", vec![30_000, 604_800_000]),
    ] {
        let stated = minted.const_stated(node_key(name)).expect("a duration");
        assert_eq!(stated.to_string(), said);
        let millis: Vec<ConstLiteral> = millis.into_iter().map(ConstLiteral::Millis).collect();
        assert_eq!(stated.literals, millis);
    }
    let open_val = node_key("open_val");
    assert_eq!(minted.const_stated(open_val), None);
}

/// One line of each form the language makes for a tool.
fn lines(std: &Std) -> Vec<MadeLine> {
    let krate = (std.kinds().declared(&fixture::CRATE)).expect("the crate kind");
    let line = krate.line(
        &DesignHome::default(),
        &RepoDir::TOP.resolve("crates/base").expect("a folder"),
        &[(&fixture::TIES_ONLY, FieldValue::bool(true))],
    );
    let list_of = |of: MadeType| MadeType::applied(path(&["list"]), vec![of]);
    let mut lines = vec![
        line,
        MadeLine::record(
            name("job"),
            Vec::new(),
            vec![(name("type"), named(&["int"]))],
            true,
        )
        .exported(),
        MadeLine::enumeration(
            name("state"),
            vec![name("T")],
            vec![
                (name("idle"), Vec::new()),
                (name("held"), vec![(name("value"), named(&["T"]))]),
            ],
        )
        .expect("one variant")
        .exported(),
        MadeLine::opaque(name("handle")).exported(),
        MadeLine::constant(
            name("LABEL"),
            named(&["text"]),
            Some(MadeValue::text("a \"b\"\n")),
        )
        .exported(),
        MadeLine::constant(name("least"), named(&["int"]), Some(MadeValue::int(-3))).exported(),
        MadeLine::constant(name("most"), named(&["int"]), None).exported(),
        MadeLine::function(
            name("head_of"),
            Vec::new(),
            vec![(name("of"), list_of(named(&["job"])))],
            Some(named(&["job"]).optional()),
        )
        .exported(),
        MadeLine::effect(
            name("step"),
            Vec::new(),
            vec![(name("held"), named(&["job"]))],
            Some(named(&["bool"])),
            vec![name("held")],
        )
        .exported(),
    ];
    lines.extend(interfaces());
    lines.extend(calling());
    lines
}

/// Interfaces with an include and ops.
fn interfaces() -> Vec<MadeLine> {
    vec![
        MadeLine::interface(
            name("Store"),
            Vec::new(),
            Vec::new(),
            vec![
                MadeOp::new(name("Read"), Some(named(&["job"])), Some(named(&["int"]))),
                MadeOp::new(name("Fill"), Some(named(&["job"])), None),
            ],
        )
        .exported(),
        MadeLine::interface(
            name("Reading"),
            vec![name("Out")],
            Vec::new(),
            vec![MadeOp::new(name("Get"), None, Some(named(&["Out"])))],
        )
        .exported(),
        MadeLine::interface(
            name("Counting"),
            vec![name("E")],
            vec![MadeType::applied(path(&["Reading"]), vec![named(&["int"])])],
            vec![
                MadeOp::new(name("Count"), Some(named(&["E"])), Some(named(&["int"]))),
                MadeOp::new(name("Bump"), Some(named(&["E"])), None),
            ],
        )
        .exported(),
    ]
}

/// An effect that calls an effect, and calls it where it returns `ok`, with an
/// assumed rule beside it.
fn calling() -> Vec<MadeLine> {
    vec![
        MadeLine::enumeration(
            name("outcome"),
            Vec::new(),
            vec![(name("ok"), Vec::new()), (name("failed"), Vec::new())],
        )
        .expect("two variants")
        .exported(),
        MadeLine::effect(
            name("look"),
            Vec::new(),
            vec![
                (
                    name("c"),
                    MadeType::applied(path(&["Counting"]), vec![named(&["int"])]),
                ),
                (name("e"), named(&["int"])),
                (
                    name("s"),
                    MadeType::meet(vec![
                        named(&["Store"]),
                        MadeType::applied(path(&["Reading"]), vec![named(&["int"])]),
                    ])
                    .expect("two arms"),
                ),
            ],
            Some(named(&["outcome"])),
            Vec::new(),
        )
        .calling(vec![MadeCall::effect(path(&["step"]))])
        .calling_always(name("look_calls"), vec![path(&["step"])])
        .calling_when(
            name("look_calls_when_ok"),
            name("ok"),
            vec![path(&["step"])],
        )
        .calling_if(
            name("look_may_call"),
            path(&["look_may_call_when"]),
            vec![path(&["step"])],
        )
        .exported(),
        MadeLine::bool_hole_fn(name("look_may_call_when"), true),
        MadeLine::constant_fn(
            name("boxed_max"),
            vec![name("T")],
            named(&["int"]),
            Some(MadeValue::int(10)),
        )
        .exported(),
    ]
}

#[test]
fn explain_and_step_findings_name_each_step() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let text = "\
# fair
use std.observed { outside }
enum st = idle | busy
enum ev = go | stop
record task { state: st, n: int }
component c
  var cur: task
  effect bump writes cur.n
    rule r_bump must then cur.n' = cur.n + 1
  effect dec writes cur.n
    rule r_dec must then cur.n' = cur.n - 2
  machine m over cur.state on ev initial idle otherwise stay
    idle on go → busy do bump
    busy on stop → idle do dec
  rule r_pos for m must then cur.n ≥ 0
component client
  via outside
flow client → c { go, stop }
";
    let files: BTreeMap<DesignFile, DesignText> =
        [(DesignFile::fair(design_path("a/x.fair")), design_text(text))].into();
    let design = Design::load(&std, files.into_iter().collect());
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");

    // `design explain` on r_pos yields a row for where a run starts and two that
    // differ in their step name, of which the breaking one explains why.
    let explain = minted
        .ask(
            &fair_lang::Query::Explain {
                rule: path(&["a", "c", "r_pos"]).into(),
                limits: fair_lang::ProverLimits::defaults(),
            },
            &fair_lang::Notes::default(),
        )
        .expect("explain answers")
        .to_string();
    let (starts, rows): (Vec<&str>, Vec<&str>) =
        { explain.lines() }.partition(|row| row.contains("the start of `a.c.m` holds"));
    assert_eq!(starts.len(), 1, "expected one row of the start: {explain}");
    assert_eq!(rows.len(), 2, "expected 2 rows of steps: {explain}");
    assert_ne!(rows[0], rows[1], "rows should differ by step: {explain}");
    assert!(
        rows.iter().any(|row| row.contains("a.st.idle")
            && row.contains("a.ev.go")
            && row.contains("holds")),
        "expected holding idle->busy row: {explain}"
    );
    assert!(
        rows.iter().any(|row| row.contains("a.st.busy")
            && row.contains("a.ev.stop")
            && row.contains("breaks: ")),
        "expected breaking busy->idle row with reason: {explain}"
    );

    // The `steps.breaks` finding sentence names the breaking step.
    let checked = minted.check(Vec::new());
    let breaks: Vec<String> = checked
        .findings()
        .iter()
        .filter(|found| found.key().code.to_string() == "steps.breaks")
        .map(ToString::to_string)
        .collect();
    assert_eq!(breaks.len(), 1, "expected 1 break: {breaks:?}");
    assert!(
        breaks[0].contains("a.st.busy") && breaks[0].contains("a.ev.stop"),
        "break sentence should name breaking step: {}",
        breaks[0]
    );
}

#[test]
fn explain_of_a_call_rule_shows_the_step_goal_undecided_and_not_holds() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let text = "\
# fair
enum stage = idle | sending | done
enum signal = go | sent
record parcel { stage: stage, weight: int }
pub interface Courier
  op Ship(int) → bool
const few: list[int] = [0, 0, 0, 0, 0, 0, 0, 0]
const many: list[int] = few ++ few ++ few ++ few ++ few ++ few ++ few
fn long(xs: list[int]) → int
  | [] → 0
  | [_, ...@rest] → 1 + long(rest)
component desk
  var p: parcel
  machine shipping over p.stage on signal initial idle terminal done otherwise stay
    idle on go → sending do dispatch
    sending on sent → done
effect dispatch writes p
  rule d_heavy must then p.weight' = long(many ++ [p.weight])
";
    let files: BTreeMap<DesignFile, DesignText> =
        [(DesignFile::fair(design_path("a/x.fair")), design_text(text))].into();
    let design = Design::load(&std, files.into_iter().collect());
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");

    let explain = minted
        .ask(
            &fair_lang::Query::Explain {
                rule: path(&["a", "dispatch", "d_heavy"]).into(),
                limits: fair_lang::ProverLimits::defaults(),
            },
            &fair_lang::Notes::default(),
        )
        .expect("explain answers")
        .to_string();
    assert!(
        explain
            .lines()
            .any(|row| row.contains("a.signal.go") && row.contains("undecided: ")),
        "the goal of the step that calls it is undecided with a reason: {explain}"
    );
    assert!(
        !explain
            .lines()
            .any(|row| row.trim_end().ends_with(" undecided")),
        "explain must never print bare `undecided`: {explain}"
    );
    assert!(
        !explain
            .lines()
            .any(|row| row.contains("a.signal.go") && row.contains("holds")),
        "the undecided goal is not shown as holding: {explain}"
    );
}

#[test]
fn a_rule_the_design_only_states_is_not_proved() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let text = "\
# fair
fn weigh(n: int) → int
fn twice(n: int) → int = n + n
rule r_shown must then ∀ n ∈ int · twice(n) = n + n
rule r_stated must then ∀ n ∈ int · weigh(n) ≥ 0
rule r_sized must then ∀ n ∈ int · weigh(n) ≥ 0
  via upto { size = 1 }
rule r_broken must then ∀ n ∈ int · twice(n) = n
";
    let files: BTreeMap<DesignFile, DesignText> =
        [(DesignFile::fair(design_path("a/x.fair")), design_text(text))].into();
    let design = Design::load(&std, files.into_iter().collect());
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");

    let audit = minted.audit(&minted.check(Vec::new()));
    let names = |rules: &[fair_base::NodePath]| -> Vec<String> {
        rules.iter().map(ToString::to_string).collect()
    };
    assert_eq!(names(&audit.failed_rules), ["a.r_broken"]);
    assert_eq!(names(&audit.open_rules), ["a.r_sized"]);
    assert_eq!(names(&audit.call_rules), ["a.r_stated"]);
    assert_eq!(audit.proved_rules, 1);

    let explain = |rule: &str| {
        let asked = fair_lang::Query::Explain {
            rule: path(&["a", rule]).into(),
            limits: fair_lang::ProverLimits::defaults(),
        };
        (minted.ask(&asked, &fair_lang::Notes::default()))
            .expect("explain answers")
            .to_string()
    };
    assert!(explain("r_shown").contains(" holds"));
    let given = explain("r_stated");
    assert!(
        given.contains(" given") && !given.contains("not shown"),
        "a rule that is part of a function with no body is no gap: {given}"
    );
}

fn std_loaded() -> Std {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    Std::load(&declarations).expect("std loads")
}

#[test]
fn each_rule_has_an_outcome_and_one_nothing_is_asked_of_says_so() {
    let std = std_loaded();
    let text = "\
# fair
use std.observed
enum st = idle | busy
enum ev = go | stop
enum other = halt
record task { state: st, count: int }
var t: task
interface Desk
  op Take(task) → int
component heat
  via observed.outside
  var degrees: int
component desk
  rule r_op must when Desk.Take then answer = input.count
effect add(n: int) writes t.count
  rule r_effect must then t'.count = t.count + n
machine m over t.state on ev initial idle
  idle on go → busy do add(1)
rule r_held for m must then t.state = st.idle ∨ t.state = st.busy
rule r_taken_never for m must when stop then t.state' = idle
rule r_of_another for m must when other.halt then t.state' = busy
rule r_given must then heat.degrees ≥ 0
  via observed.fact { of = heat, source = \"its data sheet\" }
rule r_allowed may when go then t.state' = busy
";
    let files: BTreeMap<DesignFile, DesignText> =
        [(DesignFile::fair(design_path("a/x.fair")), design_text(text))].into();
    let design = Design::load(&std, files.into_iter().collect());
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");
    let checked = minted.check(Vec::new());
    let standings: Vec<String> = (minted.obligations(&checked).iter())
        .map(|one| format!("{} {}", one.rule, one.status))
        .collect();
    assert_eq!(
        standings,
        [
            "a.desk.r_op of a call",
            "a.add.r_effect of a call",
            "a.r_held discharged",
            "a.r_taken_never open",
            "a.r_of_another open",
            "a.r_given assumption",
            "a.r_allowed open",
        ]
    );
    let unasked: Vec<String> = (checked.findings().iter())
        .filter(|found| found.key().code.to_string() == "steps.unasked")
        .map(|found| fair_base::Plainly(found.text()).to_string())
        .collect();
    assert_eq!(
        unasked,
        [
            "nothing is asked of this rule: no step of `a.m` takes `a.ev.stop`",
            "nothing is asked of this rule: no step of `a.m` takes `a.other.halt`",
        ]
    );
}

#[test]
fn a_machine_that_takes_events_names_their_type() {
    let std = std_loaded();
    let of = |on: &str| {
        let text = format!(
            "# fair\nenum st = idle | busy\nenum ev = go | stop\nrecord task {{ state: st }}\n\
             var t: task\nmachine m over t.state{on} initial idle\n  idle on go → busy\n  \
             busy on stop → idle\nrule r_state for m must then t.state = idle\n"
        );
        let files: BTreeMap<DesignFile, DesignText> = [(
            DesignFile::fair(design_path("a/x.fair")),
            design_text(&text),
        )]
        .into();
        let design = Design::load(&std, files.into_iter().collect());
        let checked = design.check(Vec::new());
        let codes = checked.findings().iter();
        codes
            .map(|one| one.key().code.to_string())
            .collect::<BTreeSet<_>>()
    };
    assert!(of(" on ev").contains("steps.breaks"));
    let unnamed = of("");
    assert!(
        unnamed.contains("types.form") && unnamed.contains("steps.undecided"),
        "{unnamed:?}"
    );
}

#[test]
fn explain_and_profile_respect_limit_overrides_and_trace_halted_searches() {
    use std::num::NonZeroU64;

    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let text = "\
# fair
pub fn add_one(x: int) → int = x + 1
  rule r_gt must then result > x
";
    let files: BTreeMap<DesignFile, DesignText> =
        [(DesignFile::fair(design_path("a/x.fair")), design_text(text))].into();
    let design = Design::load(&std, files.into_iter().collect());
    let minted = design.keyed_whole(None).expect("keyed").expect("minted");

    let tight =
        fair_lang::ProverLimits::defaults().with_work_budget(NonZeroU64::new(1).expect("non-zero"));
    let explained_tight = minted
        .ask(
            &fair_lang::Query::Explain {
                rule: path(&["a", "add_one", "r_gt"]).into(),
                limits: tight,
            },
            &fair_lang::Notes::default(),
        )
        .expect("explain answers")
        .to_string();
    assert!(
        explained_tight.contains("undecided: the limit on work of the boolean search")
            && explained_tight.contains("work=")
            && explained_tight.contains("--work-limit"),
        "expected halted search trace on tight explain: {explained_tight}"
    );

    let explained_default = minted
        .ask(
            &fair_lang::Query::Explain {
                rule: path(&["a", "add_one", "r_gt"]).into(),
                limits: fair_lang::ProverLimits::defaults(),
            },
            &fair_lang::Notes::default(),
        )
        .expect("explain answers")
        .to_string();
    assert!(
        explained_default.contains(" holds"),
        "expected holds with default limits: {explained_default}"
    );

    let profiled = minted
        .ask(
            &fair_lang::Query::Profile {
                filter: Some("r_gt".to_owned()),
                top: 20,
                all: false,
                undecided: false,
                min_ms: 250,
                limits: tight,
            },
            &fair_lang::Notes::default(),
        )
        .expect("profile answers")
        .to_string();
    assert!(
        profiled.contains("limits: work_limit=1")
            && profiled.contains("[undecided]")
            && profiled.contains("verdict: "),
        "expected profile header with limits and undecided verdict: {profiled}"
    );

    let matches_nothing = minted.ask(
        &fair_lang::Query::Profile {
            filter: Some("no_such_node".to_owned()),
            top: 20,
            all: false,
            undecided: false,
            min_ms: 250,
            limits: fair_lang::ProverLimits::defaults(),
        },
        &fair_lang::Notes::default(),
    );
    assert!(matches_nothing.is_err());
}

#[test]
fn forall_send_is_undecided_naming_call_and_send_collection_checks_clean() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let base = "\
# fair
use std.observed { outside }
enum st = idle | busy
enum ev = go
record item { n: int }
record att { state: st }
component c
  var cur: att
  var items: list[item]
  effect add writes items
    rule r_add must then items' = items ++ [_ { n = 1 }]
    rule r_told must then RULE_BODY
  machine m over cur.state on ev initial idle
    idle on go → busy do add
    busy on go → idle do add
  rule r_copy must then ◇ (sink.items = items)
component sink
  var items: list[item]
component client
  via outside
flow client → c { go }
flow c → sink { item }
  via latest
";
    let check_form = |body: &str| {
        let files: BTreeMap<DesignFile, DesignText> = [(
            DesignFile::fair(design_path("a/x.fair")),
            design_text(&base.replace("RULE_BODY", body)),
        )]
        .into();
        let design = Design::load(&std, files.into_iter().collect());
        let minted = design.keyed_whole(None).expect("keyed").expect("minted");
        minted.check(Vec::new())
    };

    let clean = check_form("send(items')");
    let clean_step: Vec<String> = clean
        .findings()
        .iter()
        .filter(|f| {
            f.key()
                .code
                .is_word(&fair_base::fixed!(fair_base::Name, "steps"))
        })
        .map(ToString::to_string)
        .collect();
    assert!(
        clean_step.is_empty(),
        "send(items') should check clean: {clean_step:?}"
    );

    let forall = check_form("∀ x ∈ items' · send(x)");
    let breaks: Vec<String> = forall
        .findings()
        .iter()
        .filter(|f| f.key().code.to_string() == "steps.breaks")
        .map(ToString::to_string)
        .collect();
    assert!(
        breaks.is_empty(),
        "forall send must not report steps.breaks: {breaks:?}"
    );
    let undecided: Vec<String> = forall
        .findings()
        .iter()
        .filter(|f| f.key().code.to_string() == "steps.undecided")
        .map(ToString::to_string)
        .collect();
    assert!(!undecided.is_empty(), "expected steps.undecided findings");
    for line in &undecided {
        assert!(
            line.contains("send(x)") && line.contains("send(items')"),
            "undecided finding should name send(x) and point to send(items'): {line}"
        );
    }
    assert!(
        undecided
            .iter()
            .any(|line| line.contains("a.st.idle") && line.contains("a.ev.go")),
        "step undecided finding should name the step: {undecided:?}"
    );
}

#[test]
fn ledger_rows_expose_evidence_blocker_assumed_and_node() {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let text = "\
# fair
use std.observed
type pos = int where self > 0
component scales
  via observed.outside
const k: int = 1
fn needs_pos(n: pos) → int = n
const taken: int = match k | 1 → needs_pos(1) | _ → needs_pos(0)
fn size(n: int) → int
  rule r_size must then result > 0
    via observed.fact { of = scales, source = \"their manual\" }
fn bumped(n: int) → pos = size(n) + 1
fn pos_prod(a: int, b: int) = 0 < a × b
  via law
fn scale(x: int, y: int) → pos = x × y
fn label(x: int) → int = match x | ∈ pos → 1
fn check_open(x: int) → int = label(x)
  rule r_open must then result = 1
";
    let files: BTreeMap<DesignFile, DesignText> =
        [(DesignFile::fair(design_path("a/x.fair")), design_text(text))].into();
    let minted = Design::load(&std, files.into_iter().collect())
        .keyed_whole(None)
        .expect("keyed")
        .expect("minted");

    let rows = minted.ledger().rows();
    let rows_for = |parts: &[&str]| {
        let key = minted
            .resolve(&path(parts).into())
            .expect("node resolves to key");
        rows.iter()
            .filter(|row| row.node() == Some(key))
            .collect::<Vec<_>>()
    };
    let sole_row = |parts: &[&str]| {
        let found = rows_for(parts);
        assert_eq!(found.len(), 1, "expected one row for {parts:?}: {found:?}");
        found[0]
    };

    let taken_rows = rows_for(&["a", "taken"]);
    assert!(
        taken_rows
            .iter()
            .any(|row| row.outcome() == RowOutcome::Holds(EvidenceKind::Vacuous)),
        "taken should have a vacuous row: {taken_rows:?}"
    );
    assert!(
        taken_rows
            .iter()
            .any(|row| row.outcome() == RowOutcome::Holds(EvidenceKind::Computed)),
        "taken should have a computed row: {taken_rows:?}"
    );

    let r_size = sole_row(&["a", "size", "r_size"]);
    assert_eq!(
        r_size.became().to_string(),
        "not asked: a fact of the outside world"
    );
    assert_eq!(r_size.outcome(), RowOutcome::Assumed);
    assert_eq!(r_size.assumed(), []);

    let r_size_path = path(&["a", "size", "r_size"]);
    let bumped = sole_row(&["a", "bumped"]);
    assert_eq!(bumped.outcome(), RowOutcome::Holds(EvidenceKind::Proved));
    assert_eq!(bumped.assumed(), std::slice::from_ref(&r_size_path));
    assert!(bumped.laws.contains(&r_size_path));
    assert!(
        bumped.to_string().contains("holds; by a.size.r_size"),
        "Display format must stay unchanged: {bumped}"
    );

    let scale = sole_row(&["a", "scale"]);
    assert_eq!(scale.outcome(), RowOutcome::Holds(EvidenceKind::Proved));
    assert!(scale.laws.contains(&path(&["a", "pos_prod"])));
    assert_eq!(scale.assumed(), []);

    let open = sole_row(&["a", "check_open", "r_open"]);
    assert_eq!(
        open.outcome(),
        RowOutcome::Undecided(BlockerKind::Uncomputed)
    );
}
