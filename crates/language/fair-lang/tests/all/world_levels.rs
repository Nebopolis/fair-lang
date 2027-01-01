//! Integration tests for Phase G: `fair-extra` built-in third-party world models,
//! `std.world` design levels, open model vocabulary (`components`, `machines`,
//! `refined_by`, `world_facts`), piecewise component refinement, world ownership
//! and overlap checks, and end-to-end journeys.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath};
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
        .map(|found| (found.key().code.to_string(), format!("{found:?}")))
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
        findings.iter().any(|(c, _)| c == "levels.form"),
        "expected levels.form for machine/effect in world folder, got: {findings:#?}"
    );
    assert!(
        findings.iter().any(|(c, _)| c == "levels.reach"),
        "expected levels.reach for world flow to detail component, got: {findings:#?}"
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
        !clean.iter().any(|c| c.starts_with("refinement.")),
        "expected clean refinement, got: {clean:?}"
    );

    // 2. Missing ingress, missing egress, and unlisted outside flow.
    let broken = check_codes(&[(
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
        broken.iter().any(|c| c == "refinement.uncovered_ingress"),
        "expected uncovered_ingress, got: {broken:?}"
    );
    assert!(
        broken.iter().any(|c| c == "refinement.uncovered_egress"),
        "expected uncovered_egress, got: {broken:?}"
    );
    assert!(
        broken.iter().any(|c| c == "refinement.unlisted_boundary"),
        "expected unlisted_boundary, got: {broken:?}"
    );

    // 3. Refinement cycle.
    let cyclic = check_codes(&[(
        "project.fair",
        r"# fair 1.0

use std.world

component a
  via world.part_of { of = b }

component b
  via world.part_of { of = a }
",
    )]);
    assert!(
        cyclic.iter().any(|c| c == "refinement.cycle"),
        "expected refinement.cycle, got: {cyclic:?}"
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
fn world_overlap_warns_on_unguarded_must_rules_on_same_occasion() {
    let overlapping = check_codes(&[
        (
            "project.fair",
            r"# fair 1.0
",
        ),
        (
            "world/world.fair",
            r"# fair 1.0
use std.world { level, design_level }
via level { kind = design_level.world }

pub interface Api
  op Launch(int) → int

rule g_one must when Api.Launch then answer ≥ 0
rule g_two must when Api.Launch then answer ≤ 10
",
        ),
    ]);
    assert!(
        overlapping.iter().any(|c| c == "levels.overlap"),
        "expected levels.overlap warning, got: {overlapping:?}"
    );

    let guarded = check_codes(&[
        (
            "project.fair",
            r"# fair 1.0
",
        ),
        (
            "world/world.fair",
            r"# fair 1.0
use std.world { level, design_level }
via level { kind = design_level.world }

pub interface Api
  op Launch(int) → int

rule g_one must when Api.Launch ∧ input > 0 then answer ≥ 0
rule g_two must when Api.Launch ∧ input ≤ 0 then answer ≤ 0
",
        ),
    ]);
    assert!(
        !guarded.iter().any(|c| c == "levels.overlap"),
        "unexpected levels.overlap for guarded rules: {guarded:?}"
    );
}

/// A world folder whose machine is held to the rules `rules`.
fn world_machine(rules: &str) -> Vec<String> {
    let world = format!(
        r"# fair 1.0
use std.world {{ level, design_level }}
via level {{ kind = design_level.world }}

enum state = idle | ready
enum event = load {{ full: bool }} | stop
record bin {{ state: state }}
machine m over bin.state on event initial idle
  idle on load → ready
  idle on stop → stay
  ready on load, stop → idle
{rules}"
    );
    check_codes(&[
        ("project.fair", "# fair 1.0\n"),
        ("world/world.fair", world.as_str()),
    ])
}

#[test]
fn world_overlap_counts_a_field_pattern_as_a_guard_of_its_event_alone() {
    let patterned = world_machine(
        "rule g_one for m must when load { full = true } then state' = ready\n\
         rule g_two for m must when load { full = false } then state' = idle\n",
    );
    assert!(
        !patterned.iter().any(|c| c == "levels.overlap"),
        "unexpected levels.overlap for rules each guarded by a pattern: {patterned:?}"
    );

    let other_event = world_machine(
        "rule g_one for m must when load { full = true } ∨ stop then state' = idle\n\
         rule g_two for m must when stop then state' = idle\n",
    );
    assert!(
        other_event.iter().any(|c| c == "levels.overlap"),
        "expected levels.overlap on the event no pattern guards: {other_event:?}"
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
    assert!(
        findings
            .iter()
            .filter(|(c, _)| c.as_str() == "journeys.broken")
            .count()
            == 1,
        "expected exactly one journeys.broken for dead_journey, got: {findings:#?}"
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
