//! Machine state ordering and component placement.

use crate::common::design as read;
use fair_names::symbols::{ComponentId, RuleId, Sym};
use fair_sema::model::declared::kind;
use fair_sema::model::handles::State;
use fair_sema::model::machine::Event;
use fair_sema::model::place::Reach;

#[test]
fn out_of_order_subset_orders_finite_sort_values_and_state_nth_by_variant_id() {
    let text = "\
# fair
enum state = first | second | third
  subset picked = third | first
enum event = go
record task { state: state.picked }
machine m over task.state on event initial third terminal first
  third on go → first
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");

    let model = design.modelled();
    let variant = |name: &str| {
        model
            .declared_by_design::<kind::Variant>()
            .find(|v| v.name().as_str() == name)
            .expect("variant is declared")
            .id()
    };
    let (first, second, third) = (variant("first"), variant("second"), variant("third"));
    assert!(first < second && second < third);

    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");

    // `MachineRef::states` reads `FiniteSort::values` and indexes each via `StateNth`.
    let states: Vec<_> = machine.states().collect();
    let ids: Vec<_> = states.iter().map(State::id).collect();
    assert_eq!(ids, vec![first, third]);
    assert!(states[0] < states[1]);
    assert!(states[0].is_terminal());
    assert!(!states[1].is_terminal());

    // `Pair::takers` indexes the machine's pairs table by `StateNth`.
    let go = Event::Variant(variant("go"));
    assert_eq!(states[0].on(go).takers().count(), 0);
    assert_eq!(states[1].on(go).takers().count(), 1);
}

#[test]
fn three_state_machine_enumerates_states_in_sort_order_at_each_index() {
    let text = "\
# fair
enum state = alpha | beta | gamma | extra
  subset active = gamma | alpha | beta
enum event = step
record task { state: state.active }
machine m over task.state on event initial alpha terminal gamma
  alpha on step → beta
  beta on step → gamma
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");

    let model = design.modelled();
    let variant = |name: &str| {
        model
            .declared_by_design::<kind::Variant>()
            .find(|v| v.name().as_str() == name)
            .expect("variant is declared")
            .id()
    };
    let expected = [variant("alpha"), variant("beta"), variant("gamma")];
    assert!(expected[0] < expected[1] && expected[1] < expected[2]);

    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");

    let states: Vec<_> = machine.states().collect();
    let ids: Vec<_> = states.iter().map(State::id).collect();
    assert_eq!(ids, expected);
    assert!(states[0] < states[1] && states[1] < states[2]);
    assert!(!states[0].is_terminal());
    assert!(!states[1].is_terminal());
    assert!(states[2].is_terminal());
    assert!(states.iter().all(|state| state.failure().is_none()));

    // `Per::get` indexes by each state's `StateNth::index()`, verifying each state sits at its sort index.
    machine.branded(|branded| {
        let mut nth = 0usize;
        let indexed = branded.per_state(|_| {
            let slot = nth;
            nth += 1;
            slot
        });
        for (idx, state) in branded.states().enumerate() {
            assert_eq!(state.id(), expected[idx]);
            assert_eq!(*indexed.get(state), idx);
        }
    });
}

#[test]
fn machine_component_agrees_between_home_and_call_graph() {
    let text = "\
# fair
enum state = idle | done
enum event = go
record task { state: state }

effect work_in writes tally
effect work_of writes tally
effect work_folder

component worker
  var tally: int
  machine m_in over task.state on event initial idle terminal done
    idle on go → done do work_in

machine m_of of worker over task.state on event initial idle terminal done
  idle on go → done do work_of

machine m_folder over task.state on event initial idle terminal done
  idle on go → done do work_folder
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");

    let model = design.modelled();
    let names = design.signed().names();
    let worker = model
        .declared_by_design::<kind::Component>()
        .find(|c| c.name().as_str() == "worker")
        .expect("worker component is declared");
    let machine = |name: &str| {
        model
            .declared_by_design::<kind::Machine>()
            .find(|m| m.name().as_str() == name)
            .expect("machine is declared")
    };
    let effect_component = |name: &str| {
        let effect = model
            .declared_by_design::<kind::Effect>()
            .find(|e| e.name().as_str() == name)
            .expect("effect is declared");
        let scope = names.scopes().inside(effect.id()).expect("effect scope");
        names.scopes().enclosing::<ComponentId>(scope)
    };

    let (m_in, m_of, m_folder) = (machine("m_in"), machine("m_of"), machine("m_folder"));

    assert_eq!(names.machine_component(m_in.id()), Some(worker.id()));
    assert_eq!(names.machine_component(m_of.id()), Some(worker.id()));
    assert_eq!(names.machine_component(m_folder.id()), None);

    assert_eq!(m_in.home().map(|c| c.id()), Some(worker.id()));
    assert_eq!(m_of.home().map(|c| c.id()), Some(worker.id()));
    assert_eq!(m_folder.home(), None);

    // The call graph links each reached effect's component scope from its callers.
    assert_eq!(effect_component("work_in"), Some(worker.id()));
    assert_eq!(effect_component("work_of"), Some(worker.id()));
    assert_eq!(effect_component("work_folder"), None);
}

#[test]
fn a_staying_step_that_writes_nothing_reads_guard_places_and_writes_none() {
    let text = "\
# fair
enum state = idle | busy
enum event = go
record task { state: state, n: int }
machine m over task.state on event initial idle otherwise stay
  idle on go when n > 0 → stay
  busy on go → idle
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");

    let model = design.modelled();
    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let step = machine.steps().next().expect("the first case");
    assert_eq!(step.writes().raw(), &Reach::NOTHING);
    assert!(!step.moves());
    let Some(read_places) = step.reads().places() else {
        panic!("the guard reads a place: {:?}", step.reads());
    };
    assert_ne!(read_places.len(), 0);
    for place in read_places
        .iter()
        .map(fair_sema::model::place::PlaceAt::raw)
        .chain([machine.state()])
    {
        assert!(step.writes().raw().changes(place).kept(), "{place:?}");
    }
}

/// How many blocking reads and op crossings the op-serving step of a design makes.
fn served_step_makes(rule: &str) -> (usize, usize) {
    let text = format!(
        "\
# fair
use std.store
use std.clock
use std.observed
enum state = idle | busy
enum event = go
record task {{ state: state }}
record rec {{ n: int }}
store.file layout {{ path = \"~/layout.json\", holds = rec }}
effect save writes layout
  via clock.blocking
interface Disk
  op Fetch(int) → int
interface Server
  op Read(int) → int
component disk
component server
  var t: task
  machine m over task.state on event initial idle
    idle on go → idle
rule r_read for server.m must when Server.Read then t.state = idle ∧ {rule}
component user
  via observed.outside
flow user → server {{ go, Server.Read }}
flow server → disk {{ Disk.Fetch }}
"
    );
    let design = read(&[("a/x.fair", &text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");
    let model = design.modelled();
    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let step = (machine.steps())
        .find(|step| step.serves().next().is_some())
        .expect("a step serves the op");
    let mut waits = fair_sema::model::WaitSets::default();
    for effect in model.declared_by_design::<kind::Effect>() {
        if effect.name().as_str() == "save" {
            waits.waits_outside.insert(effect.sym());
        }
    }
    let blocks = step.blocks(&waits).expect("the step's bodies read").len();
    let crossings = step
        .all_crossings()
        .expect("the step's bodies read")
        .count();
    (blocks, crossings)
}

#[test]
fn a_call_a_rule_only_reads_is_not_one_its_serving_step_makes() {
    assert_eq!(served_step_makes("save ∧ Disk.Fetch(1)"), (1, 1));
    assert_eq!(served_step_makes("¬ save ∧ ¬ Disk.Fetch(1)"), (0, 0));
}

/// What each blocking effect a step of the design waits on is reached through, per `do` list.
fn blocks_through(does: &str) -> Vec<(Option<String>, u32)> {
    let text = format!(
        "\
# fair
use std.store
use std.clock
enum state = idle | busy
enum event = go
record task {{ state: state }}
record rec {{ n: int }}
store.file layout {{ path = \"~/layout.json\", holds = rec }}
effect persist writes layout
  via clock.blocking
effect save writes layout
  rule r_persists must then persist
component server
  var t: task
  machine m over task.state on event initial idle
    idle on go → idle do {does}
"
    );
    let design = read(&[("a/x.fair", &text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");
    let model = design.modelled();
    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let step = machine.steps().next().expect("the step");
    let mut waits = fair_sema::model::WaitSets::default();
    for effect in model.declared_by_design::<kind::Effect>() {
        if effect.name().as_str() == "persist" {
            waits.waits_outside.insert(effect.sym());
        }
    }
    let blocks = step.blocks(&waits).expect("the step's bodies read");
    blocks
        .into_iter()
        .map(|(_, through, times)| (through.map(|path| format!("{path:?}")), times.get()))
        .collect()
}

#[test]
fn a_blocking_effect_names_the_effect_the_step_calls_and_each_call_waits() {
    let through = blocks_through("save");
    assert_eq!(through.len(), 1);
    assert_eq!(through[0].1, 1);
    assert!(
        through[0]
            .0
            .as_deref()
            .is_some_and(|path| path.contains("save")),
        "{through:?}"
    );
    assert_eq!(blocks_through("persist"), [(None, 1)]);
    // One entry, counted twice, not two entries.
    let twice = blocks_through("save, save");
    assert_eq!(twice.len(), 1);
    assert_eq!(twice[0].1, 2);
}

#[test]
fn a_call_in_a_transitions_guard_is_read_and_one_it_does_is_made() {
    // The guard's call is no step's: only the `do` call crosses.
    let text = "\
# fair
enum state = idle | busy
enum event = go
record task { state: state }
interface Disk
  op Fetch(int) → int
  op Store(int) → int
component disk
component server
  var t: task
  machine m over task.state on event initial idle
    idle on go when Disk.Fetch(1) → idle do Disk.Store(2)
flow server → disk { Disk.Fetch, Disk.Store }
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");
    let model = design.modelled();
    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let step = machine.steps().next().expect("the step");
    let crossings = step.all_crossings().expect("the step's bodies read");
    assert_eq!(crossings.count(), 1);
    let sent: Vec<_> = (model.sends())
        .filter_map(|sent| sent.called())
        .map(|op| op.name().to_string())
        .collect();
    // Every call written has its row, so the flows check sees the guard's call too.
    assert_eq!(sent, ["Fetch", "Store"]);
}

#[test]
fn a_call_in_a_do_calls_argument_is_read_and_the_do_call_is_made() {
    let text = "\
# fair
enum state = idle | busy
enum event = go
record task { state: state }
interface Disk
  op Fetch(int) → int
  op Store(bool) → int
component disk
component server
  var t: task
  machine m over task.state on event initial idle
    idle on go → idle do Disk.Store(Disk.Fetch(1))
flow server → disk { Disk.Fetch, Disk.Store }
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");
    let model = design.modelled();
    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let step = machine.steps().next().expect("the step");
    let crossings: Vec<_> = step
        .all_crossings()
        .expect("the step's bodies read")
        .collect();
    assert_eq!(crossings.len(), 1);
    let receivers: Vec<_> = (crossings[0].0.arrivals())
        .map(|arrival| arrival.receiver().name().to_string())
        .collect();
    assert_eq!(
        receivers,
        ["disk"],
        "the one call made arrives once, at disk"
    );
    assert_eq!(model.sends().count(), 2);
}

#[test]
fn an_op_call_in_an_effect_a_step_calls_twice_is_made_twice() {
    let text = "\
# fair
enum state = idle | busy
enum event = go
record task { state: state }
interface Disk
  op Fetch(int) → int
effect save
  rule r_fetches must then Disk.Fetch(1)
component disk
component server
  var t: task
  machine m over task.state on event initial idle
    idle on go → idle do save, save
flow server → disk { Disk.Fetch }
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");
    let model = design.modelled();
    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let step = machine.steps().next().expect("the step");
    let crossings: Vec<_> = step
        .all_crossings()
        .expect("the step's bodies read")
        .collect();
    // One crossing, made twice, and not two crossings.
    assert_eq!(crossings.len(), 1);
    assert_eq!(crossings[0].1.get(), 2);
}

#[test]
fn a_rule_over_what_nothing_changes_is_given_to_a_machine_that_says_something_of_it() {
    // What the step does, a rule of the design, the rules of a state given before the step, and
    // whether they may rule out a run too.
    let cases: [(&str, &str, &[&str], bool); 7] = [
        ("set_to(0)", "true", &[], true),
        ("set_to(capped(0))", "true", &["r_spare"], true),
        ("set_to(0)", "¬ note(0)", &[], true),
        ("set_to(liked(0))", "level_of(0) = liked(0)", &[], true),
        ("note(0)", "¬ note(draft)", &["r_draft"], false),
        ("pass_on", "¬ note(0)", &["r_draft"], true),
        ("set_to(least(0))", "true", &["r_spare"], true),
    ];
    for (does, then, given, in_runs) in cases {
        let text = format!(
            "\
# fair
enum phase = off | lit
enum event = start
record lamp {{ phase: phase, level: int }}
var l: lamp
var draft: int
var spare: int
rule r_draft must then draft ≥ 1
rule r_spare must then spare ≥ 1
fn liked(n: int) → int
fn level_of(n: int) → int
fn capped(n: int) → (int where self ≤ spare)
fn least(n: int) → int
  rule r_least must then result ≥ spare
effect note(n: int)
effect set_to(n: int) writes l.level
  rule r_set must then l.level' = n
effect pass_on writes l.level do set_to(draft)
rule r_said must then {then}
machine m over l.phase on event initial off otherwise stay
  off on start → lit do {does}
"
        );
        let design = read(&[("a/x.fair", &text)]);
        let diags: Vec<_> = design.diags().into_iter().collect();
        assert!(diags.is_empty(), "the design is clean: {diags:?}");
        let (model, symbols) = (design.modelled(), design.signed().names().symbols());
        let machine = (model.declared_by_design::<kind::Machine>())
            .find_map(|machine| machine.model()?.ok())
            .expect("machine has a model");
        let named = |rules: Vec<RuleId>| -> Vec<String> {
            let names = rules
                .into_iter()
                .map(|rule| symbols.get(Sym::from(rule)).name());
            let names = names.map(ToString::to_string);
            names.filter(|name| name != "r_said").collect()
        };
        let rests = named(machine.state_rules().collect());
        assert_eq!(rests, given, "{does}, {then}");
        let rests = named(machine.run_rules().collect());
        let given = if in_runs { given } else { &[] };
        assert_eq!(rests, given, "in a run: {does}, {then}");
    }
}

#[test]
fn step_failure_includes_on_events_error() {
    let text = "\
# fair
enum state = idle | busy
enum event = go
enum other = wrong
record task { state: state, n: int }
machine m over task.state on event initial idle otherwise stay
  idle on wrong → busy
rule r_every for m must then n' = n + 1
";
    let design = read(&[("a/x.fair", text)]);
    let model = design.modelled();
    let machine = model
        .declared_by_design::<kind::Machine>()
        .next()
        .expect("machine is declared")
        .model()
        .expect("machine is modelled")
        .expect("machine has a model");
    let step = machine.steps().next().expect("the step");
    assert!(step.on_events().is_err(), "expected on_events error");
    assert_eq!(
        step.failure(),
        step.on_events().err(),
        "step failure should report on_events error"
    );
}
