//! Machine state ordering and component placement.

use crate::common::design as read;
use fair_names::symbols::ComponentId;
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
    let blocks = step.blocks().expect("the step's bodies read").len();
    let crossings = step.crossings().expect("the step's bodies read").count();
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
    let blocks = step.blocks().expect("the step's bodies read");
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
    let crossings = step.crossings().expect("the step's bodies read");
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
    let crossings: Vec<_> = step.crossings().expect("the step's bodies read").collect();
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
    let crossings: Vec<_> = step.crossings().expect("the step's bodies read").collect();
    // One crossing, made twice, and not two crossings.
    assert_eq!(crossings.len(), 1);
    assert_eq!(crossings[0].1.get(), 2);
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

#[test]
fn finite_context_tracks_var_backed_machine_effect_updates_and_true_and_true() {
    let text = "\
# fair
enum phase = idle | ready
enum event = arm
record State { phase: phase, armed: bool }
var s: State
effect do_arm writes s.armed
  rule r_armed must then s.armed' = true
machine m over s.phase on event initial idle otherwise refuse
  idle on arm when true ∧ true → ready do do_arm
rule r_ready_armed for m must when s.phase = ready then s.armed
";
    let design = read(&[("a/x.fair", text)]);
    let diags: Vec<_> = design.diags().into_iter().collect();
    assert!(diags.is_empty(), "the design is clean: {diags:?}");
    let model = design.modelled();
    let Some(decl) = model.declared_by_design::<kind::Machine>().next() else {
        panic!("machine is declared");
    };
    let Some(Ok(machine)) = decl.model() else {
        panic!("machine has a model");
    };
    let ctx = fair_sema::model::finite::FiniteContext::of(machine);
    let steps: Vec<_> = machine.steps().map(|step| ctx.step(step)).collect();
    assert!(
        steps.iter().any(|step| {
            step.updates.get("armed")
                == Some(&fair_sema::model::finite::FieldNext::Set("true".to_owned()))
        }),
        "expected var-backed effect postcondition update for s.armed, got {steps:?}"
    );
    let finite = ctx.finish(&steps);
    assert_eq!(finite.fields.len(), 1);
    assert_eq!(finite.fields[0].name, "armed");
    assert_eq!(finite.invariants.len(), 1);
}
