//! Integration tests for Phase G: `fair-extra` built-in third-party world models,
//! `std.world` design levels, open model vocabulary (`components`, `machines`,
//! `refined_by`, `world_facts`), piecewise component refinement, world ownership
//! and overlap checks, and end-to-end journeys.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, Plainly};
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Std, fixture};

fn design_text(text: &str) -> DesignText {
    DesignText::read_bytes(text.as_bytes()).expect("design text")
}

fn load_std() -> Std {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    Std::load(&declarations).expect("std loads")
}

fn check_findings(files: &[(&str, &str)]) -> Vec<(String, String)> {
    let std = load_std();
    let entries = files
        .iter()
        .map(|(path, text)| {
            let path = path.parse::<DesignPath>().expect("design path");
            (DesignFile::fair(path), design_text(text))
        })
        .collect();
    let design = Design::load(&std, entries);
    let checked = design.check(Vec::new());
    checked
        .findings()
        .iter()
        .filter(|found| found.key().code.to_string() != "names.no_row")
        .map(|found| {
            (
                found.key().code.to_string(),
                Plainly(found.text()).to_string(),
            )
        })
        .collect()
}

fn check_codes(files: &[(&str, &str)]) -> Vec<String> {
    check_findings(files).into_iter().map(|(c, _)| c).collect()
}

#[test]
fn extra_modules_import_and_check_cleanly() {
    let findings = check_findings(&[(
        "project.fair",
        r"# fair 1.0

use extra.claude_code { claude_code, ClaudeCode }
use extra.anthropic { anthropic, UsageEndpoint }
use extra.linux { person, Fs }
use extra.systemd { user_manager, Unit }

component app

flow app → person { Fs.Write }
flow user_manager → app { Unit.Start }
flow app → claude_code { ClaudeCode.Run }
flow app → anthropic { UsageEndpoint.GetUsage }
",
    )]);
    assert!(
        !findings.iter().any(|(c, _)| c.starts_with("names.")
            || c.starts_with("types.")
            || c.starts_with("parse.")
            || c.starts_with("world.")),
        "unexpected findings: {findings:#?}"
    );
}

#[test]
fn extra_modules_are_not_in_bare_prelude() {
    let codes = check_codes(&[(
        "project.fair",
        r"# fair 1.0

component app

flow app → claude_code { ClaudeCode.Run }
",
    )]);
    assert!(
        codes.iter().any(|c| c.starts_with("names.")),
        "expected unresolved name without `use extra.claude_code`, got: {codes:?}"
    );
}

#[test]
fn open_model_vocabulary_evaluates_components_machines_refined_by_and_world_facts() {
    let findings = check_findings(&[(
        "project.fair",
        r#"# fair 1.0

use std.world
use std.observed

pub component sys

pub component ext
  via observed.outside

fn ext_port(host: text) → int
rule ext_fact must then ∀ host ∈ text · ext_port(host) > 0
  via observed.fact { of = ext, source = "observed" }

pub component worker
  via world.part_of { of = sys }

pub enum state_k = idle | busy
pub record worker_state { s: state_k }
pub enum worker_ev = tick

pub machine worker_m of worker over worker_state.s on worker_ev initial idle otherwise stay
  idle on worker_ev.tick → busy

rule r_has_parts must then world.refined_by(sys) = { worker }
rule r_has_components must then sys ∈ world.components ∧ worker ∈ world.components
rule r_has_machines must then worker_m ∈ world.machines
rule r_has_facts must then ext_fact ∈ world.world_facts
"#,
    )]);
    assert!(
        !findings.iter().any(|(c, _)| c.starts_with("model.")
            || c.starts_with("names.")
            || c.starts_with("types.")
            || c.starts_with("parse.")),
        "unexpected model/type findings: {findings:#?}"
    );
}

#[test]
fn world_level_rejects_machines_effects_and_lower_level_flows() {
    let findings = check_findings(&[
        (
            "project.fair",
            r"# fair 1.0
",
        ),
        (
            "world/world.fair",
            r"# fair 1.0
use std.world { level, design_level }
use detail
via level { kind = design_level.world }

pub component sys

pub enum st = a | b
pub record rec { s: st }
pub enum ev = go

machine bad_m of sys over rec.s on ev initial a otherwise stay
  a on ev.go → b

effect bad_fx(x: int) writes x

flow sys → detail.inner { ev.go }
",
        ),
        (
            "detail/detail.fair",
            r"# fair 1.0
use std.world { level, design_level }
via level { kind = design_level.detail }

pub component inner
",
        ),
    ]);
    assert!(
        findings.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("world_has_no_machine_or_effect")
            && m.contains("bad_m")),
        "expected model.breaks for machine in world folder, got: {findings:#?}"
    );
    assert!(
        findings.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("world_has_no_machine_or_effect")
            && m.contains("bad_fx")),
        "expected model.breaks for effect in world folder, got: {findings:#?}"
    );
    assert!(
        findings.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("world_flow_stays_at_world_or_outside")
            && m.contains("detail.inner")),
        "expected model.breaks for world flow to detail component, got: {findings:#?}"
    );
}

#[test]
fn below_attr_suppresses_open_silent() {
    let codes = check_codes(&[(
        "project.fair",
        r"# fair 1.0

use std.world

fn deferred(x: int) → int
  via world.below
",
    )]);
    assert!(
        !codes.iter().any(|c| c == "open.silent"),
        "expected world.below to suppress open.silent, got: {codes:?}"
    );
}

#[test]
fn piecewise_component_refinement_checks_boundary_conservation() {
    // 1. Clean refinement passes.
    let clean = check_codes(&[(
        "project.fair",
        r"# fair 1.0

use std.world
use std.observed

component ext
  via observed.outside

enum msg = req | resp

component sys

component front
  via world.part_of { of = sys }

component back
  via world.part_of { of = sys }

flow ext → sys { msg.req }
flow sys → ext { msg.resp }

flow ext → front { msg.req }
flow front → back { msg.req }
flow back → ext { msg.resp }
",
    )]);
    assert!(
        !clean.iter().any(|c| c == "model.breaks"),
        "expected clean refinement, got: {clean:?}"
    );

    // 2. Missing ingress, missing egress, and unlisted outside flow.
    let broken = check_findings(&[(
        "project.fair",
        r"# fair 1.0

use std.world
use std.observed

component ext
  via observed.outside

enum msg = req | resp | sneaky

component sys

component part
  via world.part_of { of = sys }

flow ext → sys { msg.req }
flow sys → ext { msg.resp }
flow part → ext { msg.sneaky }
",
    )]);
    assert!(
        broken.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("whole_ingress_taken_by_part")
            && m.contains("sys")
            && m.contains("ext")
            && m.contains("msg.req")),
        "expected uncovered ingress naming whole, other side, and item, got: {broken:#?}"
    );
    assert!(
        broken.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("whole_egress_sent_by_part")
            && m.contains("sys")
            && m.contains("ext")
            && m.contains("msg.resp")),
        "expected uncovered egress naming whole, other side, and item, got: {broken:#?}"
    );
    assert!(
        broken.iter().any(|(c, m)| c == "model.breaks"
            && m.contains("part_sends_no_unlisted_outside_flow")
            && m.contains("sys")
            && m.contains("ext")
            && m.contains("msg.sneaky")),
        "expected unlisted boundary naming whole, other side, and item, got: {broken:#?}"
    );
}

#[test]
fn piecewise_refinement_allows_lower_event_and_rejects_cycles() {
    // 1. Lower-level detail event on a part of a world component is allowed.
    let lower_event = check_codes(&[
        ("project.fair", "# fair 1.0\n"),
        (
            "world/world.fair",
            r"# fair 1.0
use std.world { level, design_level }
use std.observed
via level { kind = design_level.world }

pub component ext
  via observed.outside
pub component sys
pub interface Api
  op Call()
flow sys → ext { Api.Call }
",
        ),
        (
            "detail/detail.fair",
            r"# fair 1.0
use std.world
use world

enum detail_ev = heartbeat
component part
  via world.part_of { of = world.sys }
flow part → world.ext { world.Api.Call }
flow part → world.ext { detail_ev.heartbeat }
",
        ),
    ]);
    assert!(
        !lower_event.iter().any(|c| c == "model.breaks"),
        "expected detail-level event on part of world whole to pass, got: {lower_event:?}"
    );

    // 4. Refinement cycle (direct and transitive).
    let cyclic = check_findings(&[(
        "project.fair",
        r"# fair 1.0

use std.world

component a
  via world.part_of { of = b }

component b
  via world.part_of { of = c }

component c
  via world.part_of { of = a }
",
    )]);
    assert!(
        cyclic
            .iter()
            .any(|(c, m)| c == "model.breaks" && m.contains("parts_form_no_cycle")),
        "expected parts_form_no_cycle model.breaks, got: {cyclic:#?}"
    );
}

#[test]
fn world_ownership_catches_clobber_of_claude_json() {
    let clobber = check_codes(&[(
        "project.fair",
        r#"# fair 1.0

use std.world
use extra.claude_code

component builder
  via world.touches { paths = { ".claude.json" } }
"#,
    )]);
    assert!(
        clobber.iter().any(|c| c == "model.breaks"),
        "expected model.breaks for .claude.json, got: {clobber:?}"
    );

    let clean = check_codes(&[(
        "project.fair",
        r#"# fair 1.0

use std.world
use extra.claude_code

component builder
  via world.touches { paths = { "tool.toml" } }
"#,
    )]);
    assert!(
        !clean.iter().any(|c| c == "model.breaks"),
        "unexpected model.breaks for safe path: {clean:?}"
    );
}

#[test]
fn journeys_check_reachability() {
    let findings = check_findings(&[(
        "project.fair",
        r"# fair 1.0

use std.world { journey }
use std.observed

component person
  via observed.outside

component worker

component target
  via observed.outside

interface Entry
  op Go(int) → int

interface Downstream
  op Run(int) → int

interface Unreachable
  op Dead(int) → int

flow person → worker { Entry.Go }
flow worker → target { Downstream.Run }

const ok_journey: journey = journey { from = Entry.Go, to = Downstream.Run }
const dead_journey: journey = journey { from = Entry.Go, to = Unreachable.Dead }
",
    )]);
    let broken: Vec<_> = findings
        .iter()
        .filter(|(c, _)| c.as_str() == "model.breaks")
        .collect();
    assert_eq!(
        broken.len(),
        1,
        "expected exactly one model.breaks for dead_journey, got: {findings:#?}"
    );
    assert!(
        broken[0].1.contains("Entry.Go") && broken[0].1.contains("Unreachable.Dead"),
        "expected journey break to name both ends, got: {}",
        broken[0].1
    );

    // Journey reaching through a machine step's send, effect call, and state record.
    let through_step = check_codes(&[(
        "project.fair",
        r"# fair 1.0

use std.world { journey }
use std.observed

enum phase = idle | done
enum ev = kicked | finished
record job { state: phase }

component client
  via observed.outside
component sink
  via observed.outside
interface Api
  op Start()
  op Report()

component worker
  var j: job
  effect notify writes j.state
    rule r_n must then send(ev.finished) ∧ Api.Report() ∧ j.state' := phase.done
  machine m over j.state on ev initial idle terminal done otherwise stay
    idle on Api.Start → done do notify

flow client → worker { Api.Start }
flow worker → sink { ev.finished, Api.Report }

world.journey to_record { from = Api.Start, to = job }
world.journey to_sent { from = Api.Start, to = ev.finished }
world.journey to_called { from = Api.Start, to = Api.Report }
",
    )]);
    assert!(
        !through_step.iter().any(|c| c == "model.breaks"),
        "expected journeys through machine step, effect, send, and record to pass, got: {through_step:?}"
    );
}

#[test]
fn project_surface_is_deterministic_and_strips_bodies() {
    let std = load_std();
    let src = r"# fair 1.0

component worker

interface Api
  op Run(int) → int

fn helper(x: int) → int = x + 1

enum st = idle | busy
record r { s: st }
enum ev = go

machine m of worker over r.s on ev initial idle otherwise stay
  idle on ev.go → busy
";
    let entries = [(
        DesignFile::fair("project.fair".parse::<DesignPath>().expect("path")),
        design_text(src),
    )];
    let design = Design::load(&std, entries.into_iter().collect());
    let first = design.project_surface();
    let second = design.project_surface();
    assert_eq!(first, second, "surface projection must be deterministic");
    assert!(first.contains("component worker"), "{first}");
    assert!(first.contains("interface Api"), "{first}");
    assert!(first.contains("op Run(int) → int"), "{first}");
    assert!(first.contains("fn helper(x: int) → int"), "{first}");
    assert!(!first.contains("= x + 1"), "fn body leaked:\n{first}");
    assert!(first.contains("idle on ev.go → busy"), "{first}");
}
