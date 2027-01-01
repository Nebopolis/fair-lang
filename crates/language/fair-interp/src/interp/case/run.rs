//! Runs: a start in an initial state of each machine they need, then one of
//! their steps after another, up to the step a rule is asked across. A case is
//! a start, or one step from a state another case reached, the nearest to a
//! start first, so each state is gone on from once and the first run that
//! breaks a rule is a shortest one. Each step is read as every goal across a
//! step reads it. What it leaves is what the rules of its calls say where one
//! of them gives the value alone, and else a value the case gives, which those
//! rules then allow or refuse.
//!
//! A place has a value from where a step or a rule first reads it, so what
//! nothing reads is no choice. A machine takes steps where it writes what the
//! run reads, and a rule of a state is given where a run breaks the goal
//! without it: what the cases so far showed to be needed starts them again.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use fair_base::{Cited, CitedText};
use fair_names::symbols::{RuleId, Sym};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{
    Comes, Graded as _, HeldRule, Kept as KeptBy, MachineRef, MemberRule, State, StepRef, Stepping,
};
use fair_sema::model::machine::Event;
use fair_sema::model::place::{Part, Place, Root};
use fair_sema::term::Contract;
use fair_syntax::NodeRef;
use fair_types::kind::TyId;
use fair_value::{EvalValue, Evaluated, NoValue, ValueOf};

use super::along::{Along, Carried};
use super::mail::{Mail, Sent};
use super::{Case, Cases, Cut, Input, Said};
use crate::eval::{Evaluator, GivenHolds, Vocabulary};
use crate::interp::atom::{Atom, AtomOf};
use crate::interp::handles::{CallAt, Entity};
use crate::interp::recorded::Stood;
use crate::interp::session::{Across, Asker, Interpreting, Session, Trusted};
use crate::moment::Moment;

/// What is asked of the runs of a machine.
#[derive(Clone, Copy, Debug)]
pub enum OfRuns<'q, 'm> {
    /// Whether a step keeps a rule its machine is held to.
    Step(HeldRule<'m>),
    /// Whether a step of one of many instances keeps a rule over them all.
    Member(MemberRule<'m>),
    /// Whether a rule that reads a run beyond one step holds along each run of
    /// the machine it stands on.
    Along(Contract<'m>, MachineRef<'m>),
    /// Whether a run takes this step, as every rule that says what it does has
    /// it, on the event of this number among its own, where one is given.
    Takes(StepRef<'m>, Option<usize>),
    /// Whether each run of this machine can go on from these states to another
    /// or out of the machine, or, where it has no end, out of each of them.
    Ends(MachineRef<'m>, &'q [State<'m>]),
}

impl<'m> OfRuns<'_, 'm> {
    /// Who asks this run goal.
    pub(super) fn asker(&self, model: &Modelled) -> Asker {
        match self {
            OfRuns::Step(goal) => Asker::Folder(goal.rule().module().id()),
            OfRuns::Member(goal) => Asker::Folder(goal.rule().module().id()),
            OfRuns::Along(contract, _) => Asker::of(model, contract.then().body().owner()),
            OfRuns::Takes(step, _) => Asker::Folder(step.machine().declared().module().id()),
            OfRuns::Ends(machine, _) => Asker::Folder(machine.declared().module().id()),
        }
    }

    /// The machine whose runs it is asked of.
    fn machine(&self) -> MachineRef<'m> {
        match self {
            OfRuns::Step(goal) => goal.step().machine(),
            OfRuns::Member(goal) => goal.step().machine(),
            OfRuns::Along(_, machine) | OfRuns::Ends(machine, _) => *machine,
            OfRuns::Takes(step, _) => step.machine(),
        }
    }

    /// The step it is asked of, none where it is asked along a run.
    fn step(&self) -> Option<StepRef<'m>> {
        match self {
            OfRuns::Step(goal) => Some(goal.step()),
            OfRuns::Member(goal) => Some(goal.step()),
            OfRuns::Takes(step, _) => Some(*step),
            OfRuns::Along(..) | OfRuns::Ends(..) => None,
        }
    }

    /// What it asks along a run, none where it is asked of one step, or where
    /// that is not read.
    fn along(&self) -> Option<Along<'m>> {
        // What one of many instances is asked over its own run is not read.
        if self.machine().collection().is_some() {
            return None;
        }
        match self {
            OfRuns::Along(contract, _) => Along::of(*contract),
            OfRuns::Ends(machine, from) => Some(Along::to_end(*machine, from)),
            OfRuns::Step(_) | OfRuns::Member(_) | OfRuns::Takes(..) => None,
        }
    }
}

/// How many steps runs take before the one a rule is asked across.
#[derive(Clone, Copy, Debug)]
pub struct Far {
    /// As many as this, where there are as many.
    pub each: usize,
    /// At most this many, where longer runs are all that is left to ask.
    pub most: usize,
}

/// A place, by its root and the fields read of it.
pub(super) type At = (Root, Box<[Part]>);

/// What each place read or written so far holds: none where no rule says what
/// the last step that wrote it left.
pub(super) type Held = BTreeMap<At, Option<EvalValue>>;

/// What is read of the step a run takes.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    /// What its rules say it leaves: a place of which nothing is said yet has
    /// no value.
    #[default]
    Finding,
    /// What they say it leaves once what a call answers is given a value.
    Answered,
    /// Whether its rules hold: such a place is given a value.
    Giving,
    /// What it leaves for the next: such a place is left with none.
    Leaving,
    /// Whether a rule holds of a state, with no value given to any place.
    Looking,
}

/// One step a run takes: the machine, among those of the design, the step,
/// among its own, and the instance that takes it, where there are many.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Taken {
    machine: usize,
    step: usize,
    member: Option<usize>,
}

/// Where a run stands, and what is known of the step it takes from there.
#[derive(Clone, Default)]
pub(super) struct Running {
    /// How many steps it took.
    taken: u32,
    held: Held,
    /// Which of its events the step takes.
    event: usize,
    /// What each place the step writes is said to hold as it leaves it.
    left: Vec<(Atom, EvalValue)>,
    stage: Stage,
    /// Whether a place with no value was read in this stage.
    wants: bool,
    /// Whether what it does since it stood in the state before rests on what
    /// the design does not say.
    loose: bool,
    /// Whether a rule over each instance is read where there is none.
    absent: bool,
    /// What else it carries on from a state.
    pub(super) kept: Kept,
    /// Each step taken.
    steps: Vec<Taken>,
    /// What each place held at the start, in the order read.
    start: Vec<(Atom, EvalValue)>,
    /// What each place held before each step taken, with each machine that had
    /// exited.
    before: Vec<(Rc<Held>, BTreeSet<usize>)>,
    /// The event of the step it takes, with when that comes.
    comes: Option<(Sym, EvalValue)>,
    /// The event a step sent that the step it takes is taken on.
    brought: Option<EvalValue>,
    /// The place of the state it stood in before among those runs reached.
    pub(super) from: Option<usize>,
    /// Which of the instances the step is of, and what they are after it.
    member: Option<usize>,
    members: Option<EvalValue>,
    /// The root each instance of a machine with many stands at while it is read.
    many: BTreeSet<Root>,
    /// Each `once` of the rule asked along it.
    tracks: Rc<[NodeRef]>,
}

/// What a run may do from the state it stands in.
struct Leaves<'m> {
    /// Each instance whose step is the one a rule is asked across.
    goals: Vec<Option<usize>>,
    /// Each step it may take.
    steps: Vec<(Taken, StepRef<'m>)>,
}

/// What a run carries on from a state, but for what each place holds.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct Kept {
    /// Whether it rests on what the design does not say: a value no rule gives
    /// alone, or an event that may not come then.
    unsure: bool,
    /// What it carries of the rule asked along it.
    pub(super) carried: Carried,
    /// When each event it took came last, where that is read.
    last: BTreeMap<Sym, EvalValue>,
    /// What its steps sent.
    mail: Mail,
    /// Each machine that exited.
    gone: BTreeSet<usize>,
}

impl Kept {
    /// It, had it rested on nothing the design does not say: none where it
    /// does not.
    pub(super) fn as_sure(&self) -> Option<Kept> {
        self.unsure.then(|| Kept {
            unsure: false,
            ..self.clone()
        })
    }
}

impl Running {
    /// How many steps it took.
    pub(super) const fn taken(&self) -> u32 {
        self.taken
    }

    /// What each place holds where it stands, and what else it carries on.
    pub(super) const fn stands(&self) -> (&Held, &Kept) {
        (&self.held, &self.kept)
    }

    /// The state it stood in before, with the step it took from there, and
    /// whether that rests on what the design does not say.
    pub(super) fn came(&self) -> Option<(usize, Taken, bool)> {
        let (from, step) = self.from.zip(self.steps.last().copied())?;
        Some((from, step, self.loose))
    }

    /// Notes that it rests on what the design does not say.
    const fn doubts(&mut self) {
        (self.kept.unsure, self.loose) = (true, true);
    }

    /// What each place held at its start, and whether it rests on what the
    /// design does not say.
    pub(super) fn started(&self) -> (&[(Atom, EvalValue)], bool) {
        (&self.start, self.kept.unsure)
    }

    /// What `atom`, a place as the step leaves it, is said to hold.
    fn said(&self, atom: &Atom) -> Option<&EvalValue> {
        self.left.iter().find_map(|(of, value)| {
            let below = (of.root == atom.root).then(|| atom.parts.strip_prefix(&*of.parts));
            (below.flatten()?.iter()).try_fold(value, |value, part| value.field(part.field()?))
        })
    }
}

/// The members of a set or a list, none of any other value.
fn members_of(each: &EvalValue) -> Option<Vec<EvalValue>> {
    match each {
        ValueOf::Set(items) => Some(items.iter().cloned().collect()),
        ValueOf::List(items) => Some(items.to_vec()),
        _ => None,
    }
}

/// The atom of what the place `at` holds at `moment`.
fn atom_at((root, path): &At, moment: Moment) -> Atom {
    Atom::of(AtomOf::Held(*root, moment)).under(path)
}

/// `place`, by its root and path.
fn at_of(place: &Place) -> At {
    (place.root(), place.path().into())
}

/// Whether the place `at` holds the place `other`, and is another.
fn is_around(at: &At, other: &At) -> bool {
    at.0 == other.0 && at.1.len() < other.1.len() && other.1.starts_with(&at.1)
}

/// The place each instance of `machine` stands in while it is read, none where
/// it runs over one alone.
fn stands_in(machine: MachineRef<'_>) -> Option<At> {
    machine.collection().map(|_| at_of(&machine.doer()))
}

/// Whether `step` leaves the instances of its machine, which has many, with
/// the one that takes it changed or gone, and so says what they are.
fn moves_member(step: StepRef<'_>) -> bool {
    step.machine().collection().is_some() && (step.writes_member() || step.exits())
}

impl Case<'_> {
    /// Which of its events the step a run takes is taken on, none outside one.
    pub(in crate::interp) fn event(&self) -> Option<usize> {
        self.running(|run| run.event)
    }

    /// Whether a run still finds what the step it takes leaves.
    pub(in crate::interp) fn finds(&self) -> bool {
        self.running(|run| matches!(run.stage, Stage::Finding | Stage::Answered)) == Some(true)
    }

    /// When `event` came last, by `is_after` with the step the run takes:
    /// the value `none` where it did not come. None where the run does not say yet.
    pub(in crate::interp) fn last(&self, event: Sym, is_after: bool) -> Option<EvalValue> {
        let mut values = self.values.as_ref()?.borrow_mut();
        if values.times() {
            return None;
        }
        let run = values.now.run.as_ref()?;
        let comes = run
            .comes
            .iter()
            .filter(|(one, _)| is_after && *one == event);
        let last = comes.map(|(_, when)| when).next();
        let last = last.or_else(|| run.kept.last.get(&event));
        Some(last.cloned().unwrap_or(ValueOf::None))
    }

    /// Notes what a rule of a call says each place the step writes holds.
    pub(in crate::interp) fn leaves(&self, said: Vec<(Atom, EvalValue)>) {
        self.running(|run| {
            for (atom, value) in said {
                if run.left.iter().all(|(one, _)| *one != atom) {
                    run.left.push((atom, value));
                }
            }
        });
    }

    /// What `read` gives of the run the case takes, none where it takes none.
    fn running<T>(&self, read: impl FnOnce(&mut Running) -> T) -> Option<T> {
        let mut values = self.values.as_ref()?.borrow_mut();
        values.now.run.as_mut().map(read)
    }

    /// What the place at `path` of `root` holds where the run stands, given a
    /// value where it is first read: none where it has none.
    fn holds(&self, root: Root, path: &[Part]) -> Option<EvalValue> {
        let is_away = |run: &mut Running| {
            run.many.contains(&root) && !run.held.keys().any(|(one, _)| *one == root)
        };
        if self.running(is_away)? {
            return self.holds_no_instance(root, path);
        }
        for cut in 0..=path.len() {
            let at: At = (root, path[..cut].into());
            let known = self.running(|run| run.held.get(&at).map(Option::is_some))?;
            // What a type asks of a value whole is asked of all of it.
            let is_whole = cut == path.len() || self.asks_whole(&at)?;
            // A record nothing is known of is one of whose fields nothing is.
            if known == Some(false) && !is_whole && self.splits(&at)? {
                continue;
            }
            if known.is_some() || is_whole {
                let whole = self.holds_whole(at)?;
                return path[cut..].iter().try_fold(whole, |whole, part| {
                    let field = part.field()?;
                    self.read_field(field);
                    whole.field(field).cloned()
                });
            }
        }
        None
    }

    /// What is read at `path` of the instance at `root` where none stands: none
    /// where a rule over each is read, and else any value in the step taken.
    fn holds_no_instance(&self, root: Root, path: &[Part]) -> Option<EvalValue> {
        let taken = self.running(|run| {
            if run.absent || run.stage == Stage::Looking {
                run.wants = true;
                return None;
            }
            run.doubts();
            Some(run.taken)
        })??;
        let mut values = self.values.as_ref()?.borrow_mut();
        let ty = values.place_ty(root, path)?;
        let atom = atom_at(&(root, path.into()), Moment::Before);
        values.input(Input::At(taken, atom), ty)
    }

    /// Has each field of the place `at`, of which nothing is known, hold what
    /// is not known: false where it has no fields.
    fn splits(&self, at: &At) -> Option<bool> {
        let values = self.values.as_ref()?.borrow();
        let fields = values.fields_of(values.place_ty(at.0, &at.1)?);
        drop(values);
        let Some(fields) = fields else {
            return Some(false);
        };
        self.running(|run| {
            run.held.remove(at);
            let each = fields.into_iter().map(|field| {
                let path = at.1.iter().copied().chain([Part::Field(field)]).collect();
                ((at.0, path), None)
            });
            run.held.extend(each);
        });
        Some(true)
    }

    /// Whether the type of the place `at` asks something of its values whole.
    fn asks_whole(&self, (root, path): &At) -> Option<bool> {
        let mut values = self.values.as_ref()?.borrow_mut();
        let ty = values.place_ty(*root, path)?;
        Some(values.asks(ty))
    }

    /// What the place `at` holds where the run stands, read as one value.
    fn holds_whole(&self, at: At) -> Option<EvalValue> {
        let (held, is_below, stage) = self.running(|run| {
            let is_below = run.held.keys().any(|one| is_around(&at, one));
            (run.held.get(&at).cloned(), is_below, run.stage)
        })?;
        if let Some(Some(value)) = held {
            return Some(value);
        }
        if stage == Stage::Looking {
            return None;
        }
        // What the last step to write it left is not said, nor by this one.
        if held.is_some() && stage == Stage::Leaving {
            self.running(|run| run.wants = true);
            return None;
        }
        let values = self.values.as_ref()?;
        let ty = values.borrow().place_ty(at.0, &at.1)?;
        let value = if is_below {
            // It is made of its fields, each of which may be read alone.
            let fields = values.borrow().fields_of(ty)?;
            let each = fields.into_iter().map(|field| {
                let path = at.1.iter().copied().chain([Part::Field(field)]).collect();
                Some((field, self.holds_whole((at.0, path))?))
            });
            let each = each.collect::<Option<Vec<_>>>()?;
            values.borrow_mut().record(ty, each)?
        } else {
            let atom = atom_at(&at, Moment::Before);
            let mut values = values.borrow_mut();
            let run = values.now.run.as_mut()?;
            let input = if held.is_some() {
                run.doubts();
                Input::At(run.taken, atom.clone())
            } else {
                Input::Atom(atom.clone())
            };
            let value = values.input(input, ty)?;
            if held.is_none() {
                values.now.run.as_mut()?.start.push((atom, value.clone()));
            }
            value
        };
        self.running(|run| {
            run.held.retain(|one, _| !is_around(&at, one));
            run.held.insert(at, Some(value.clone()));
        });
        Some(value)
    }

    /// What a run gives `atom`, of the type `ty`, in the step it takes; none
    /// where it gives it nothing.
    fn given_in_run(&self, atom: &Atom, ty: Option<TyId>) -> Option<EvalValue> {
        if let Some((root, moment)) = atom.held_at()
            && moment.is_before()
        {
            return self.holds(root, &atom.parts);
        }
        let mut values = self.values.as_ref()?.borrow_mut();
        let now = values.now_var();
        let run = values.now.run.as_mut()?;
        if let Some(value) = run.said(atom) {
            return Some(value.clone());
        }
        match atom.root {
            // The laws of every step say what may follow of the time.
            AtomOf::Held(root, _) if root.is_var(now) => {}
            AtomOf::Held(..) if run.stage != Stage::Giving => {
                run.wants = true;
                return None;
            }
            // What the rules say of the places may turn on it.
            AtomOf::Result(_) | AtomOf::Answer(_) if run.stage == Stage::Finding => {
                run.wants = true;
                return None;
            }
            AtomOf::Event(_) if run.brought.is_some() => {
                let brought = run.brought.as_ref()?;
                let read = |value: &EvalValue, part: &Part| value.field(part.field()?).cloned();
                return (atom.parts.iter())
                    .try_fold(brought.clone(), |value, part| read(&value, part));
            }
            // Whether a rule of a call has the step make the call it names.
            AtomOf::Event(_) | AtomOf::OpArg(..) | AtomOf::CallArg(..) | AtomOf::Made(_) => {}
            AtomOf::Temporal(node) if run.tracks.contains(&node) => {
                return Some(EvalValue::Truth(run.kept.carried.past.contains(&node)));
            }
            // What another term reads of the steps before is not followed.
            AtomOf::Held(..) | AtomOf::Result(_) | AtomOf::Answer(_) | AtomOf::Temporal(_) => {
                run.doubts();
            }
            AtomOf::Local(_)
            | AtomOf::Const(_)
            | AtomOf::Undecided(_)
            | AtomOf::Taken
            | AtomOf::Rank(..) => {
                return None;
            }
        }
        let at = run.taken;
        values.input(Input::At(at, atom.clone()), ty?)
    }
}

/// What the run a case takes gives what a step reads.
pub(super) struct InRun<'m>(Case<'m>);

impl<'m> Vocabulary<'m> for InRun<'m> {
    fn fresh(&mut self, of: &Entity<'m>) -> Evaluated {
        let given = self.0.given_in_run(of.atom(), of.ty());
        given.ok_or_else(|| of.unread())
    }

    fn stated(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        Err(at.unstated())
    }

    fn made(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Result<bool, NoValue> {
        Err(at.unrun())
    }

    fn gave(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        Err(at.unrun())
    }
}

/// A session across a step of a run.
pub(super) type OverStep<'m, H> = Interpreting<'m, Evaluator<'m, InRun<'m>>, Across<'m, H>>;

/// A session across a step of a run, over its evaluation.
type Crossing<'m, H> = (OverStep<'m, H>, Evaluator<'m, InRun<'m>>);

/// What a run reads, as a message names it, with the words of its value.
type Shown = (CitedText<Cited>, CitedText<Cited>);

/// A run that breaks a rule, as a message shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ran<'m> {
    /// What each place it reads holds at its start.
    pub start: Vec<Shown>,
    /// Each step it takes before the one that breaks the rule.
    pub steps: Vec<StepRef<'m>>,
    /// What the rule reads in that one.
    pub reads: Vec<Shown>,
    /// What each call no body gives gave.
    pub calls: Vec<Shown>,
    /// What no state it goes on to has, where that breaks it.
    pub stuck: Option<Stuck<'m>>,
}

/// A step of a machine that a run took.
#[derive(Clone, Debug)]
pub struct Walked<'m> {
    /// The step.
    pub step: StepRef<'m>,
    /// Where the machine stood before it.
    pub before: Stood<'m>,
    /// Where it stood after it.
    pub after: Stood<'m>,
}

/// What no state a run goes on to has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stuck<'m> {
    /// What the rule says one has.
    Unmet,
    /// That it is terminal.
    Unended,
    /// That it is another than this, which the run is in.
    In(State<'m>),
}

/// A machine whose steps a run may take, with the root of each place they
/// write: none where that may be every place.
#[derive(Debug)]
pub(super) struct Runs<'m> {
    machine: MachineRef<'m>,
    writes: Option<BTreeSet<Root>>,
    /// How each event asked of so far may come to it.
    comes: RefCell<HashMap<Event, Comes<'m>>>,
}

impl<'m> Runs<'m> {
    /// `own`, then each other machine of its design.
    fn all(own: MachineRef<'m>) -> Vec<Runs<'m>> {
        let model = own.model();
        let others = (model.every::<kind::Machine>())
            .filter(|one| one.id() != own.declared().id())
            // One that does not read is an error of its own.
            .filter_map(|one| one.model()?.ok());
        let of = |machine: MachineRef<'m>| {
            let state = machine.state().root();
            let each = machine.collection().map(Place::root);
            let mut writes = Some(each.into_iter().chain([state]).collect::<BTreeSet<_>>());
            // What a step that rests on an error writes is not known, and is no other machine's.
            for step in machine.steps().filter(|step| !step.writes().is_unread()) {
                let places = step.writes().places();
                writes = writes.zip(places).map(|(mut roots, places)| {
                    roots.extend(places.iter().map(|place| place.raw().root()));
                    roots
                });
            }
            Runs {
                machine,
                writes,
                comes: RefCell::default(),
            }
        };
        std::iter::once(own).chain(others).map(of).collect()
    }

    /// How `event` may come to it.
    fn comes(&self, event: Event, waits: &fair_sema::model::WaitSets) -> Comes<'m> {
        let mut known = self.comes.borrow_mut();
        let comes = known
            .entry(event)
            .or_insert_with(|| self.machine.comes(event, waits));
        comes.clone()
    }
}

impl<'m> Cases<'_, 'm> {
    /// What evaluation says of `asked` of the step the case takes, or of the
    /// state it starts in, where runs take as many steps as `far` says.
    pub(super) fn run_to(&self, asked: OfRuns<'_, 'm>, far: Far) -> Said {
        let all = self.runs.get_or_init(|| Runs::all(asked.machine()));
        let (needs, starts) = {
            let mut values = self.values.borrow_mut();
            let starts = values.now.run.is_none();
            values.now.run.get_or_insert_default();
            (values.needs(), starts)
        };
        let said = self.runs(all, asked, (starts, far));
        let said = said.unwrap_or_else(|said| said);
        let read: BTreeSet<Root> =
            self.running(|run| run.held.keys().map(|(root, _)| *root).collect());
        // Another machine may have written what the run read by then.
        let is_wanted =
            |one: &Runs<'_>| (one.writes.as_ref()).is_none_or(|writes| !writes.is_disjoint(&read));
        let wanted: Vec<usize> = (all.iter().enumerate().skip(1))
            .filter(|(_, one)| is_wanted(one))
            .map(|(nth, _)| nth)
            .collect();
        // What it lacked starts the cases again.
        let mut values = self.values.borrow_mut();
        values.joins(wanted);
        if values.needs() > needs {
            return Said::Refused;
        }
        said
    }

    /// What `read` gives of the run.
    pub(super) fn running<T: Default>(&self, read: impl FnOnce(&mut Running) -> T) -> T {
        self.case.running(read).unwrap_or_default()
    }

    /// Each instance of `machine` where the run stands, one of no place where
    /// it runs over one alone.
    fn instances(&self, machine: MachineRef<'m>) -> Result<Vec<Option<usize>>, Said> {
        let Some(each) = machine.collection() else {
            return Ok(vec![None]);
        };
        let (root, path) = at_of(each);
        let each = self.case.holds(root, &path).ok_or(Said::Refused)?;
        let each = members_of(&each).ok_or_else(|| self.no_answer(None))?;
        Ok((0..each.len()).map(Some).collect())
    }

    /// Has the instance `member` of `machine` stand where one is read, or
    /// none.
    fn seats(&self, machine: MachineRef<'m>, member: Option<usize>) -> Result<(), Said> {
        let (Some(each), Some(at)) = (machine.collection(), stands_in(machine)) else {
            return Ok(());
        };
        let (root, path) = at_of(each);
        let each = self.case.holds(root, &path).ok_or(Said::Refused)?;
        let mut each = members_of(&each).ok_or_else(|| self.no_answer(None))?;
        self.running(|run| {
            run.held.remove(&at);
            run.member = member;
            if let Some(nth) = member.filter(|nth| *nth < each.len()) {
                run.held.insert(at, Some(each.swap_remove(nth)));
            }
        });
        Ok(())
    }

    /// The state the instance `member` of `machine` is in where the run stands.
    fn state_of(&self, machine: MachineRef<'m>, member: Option<usize>) -> Result<State<'m>, Said> {
        self.seats(machine, member)?;
        let state = self.state(machine);
        self.seats(machine, None)?;
        state
    }

    /// Whether the machine at `nth` among those of the design exited.
    pub(super) fn is_out(&self, nth: usize) -> bool {
        self.running(|run| run.kept.gone.contains(&nth))
    }

    /// Has `place` hold a value where the run stands.
    pub(super) fn reads_place(&self, place: &Place) -> Result<(), Said> {
        let (root, path) = at_of(place);
        if self.case.holds(root, &path).is_some() {
            return Ok(());
        }
        Err(if self.refused() {
            Said::Refused
        } else {
            self.no_answer(None)
        })
    }

    /// The state `machine` is in where the run stands.
    pub(super) fn state(&self, machine: MachineRef<'m>) -> Result<State<'m>, Said> {
        let (root, path) = at_of(machine.state());
        let state = self.case.holds(root, &path);
        let of = match &state {
            Some(ValueOf::Variant(fields)) => fields.of(),
            Some(_) => return Err(self.no_answer(None)),
            None => return Err(Said::Refused),
        };
        let state = machine.states().find(|state| state.id() == of);
        state.ok_or(Said::Refused)
    }

    /// Puts `machine` in one of the states it may start in.
    fn starts(&self, machine: MachineRef<'m>) -> Result<(), Said> {
        let first = machine.initial_states();
        if machine.collection().is_some() {
            for member in self.instances(machine)? {
                if !first.contains(&self.state_of(machine, member)?) {
                    return Err(Said::Refused);
                }
            }
            return Ok(());
        }
        // A state that is a part of what is asked of whole is read with it.
        let (root, path) = at_of(machine.state());
        let is_part = (0..path.len()).any(|cut| {
            let at: At = (root, path[..cut].into());
            self.case.asks_whole(&at) != Some(false)
        });
        if is_part {
            let is_first = first.contains(&self.state(machine)?);
            return is_first.then_some(()).ok_or(Said::Refused);
        }
        let mut values = self.values.borrow_mut();
        let nth = values.choose(first.len());
        let layouts = machine.model().signed().names().layouts();
        let state = first.get(nth).ok_or(Said::Refused)?;
        let state = EvalValue::fieldless(state.id(), layouts).map_err(|_| Said::Unread)?;
        if let Some(run) = &mut values.now.run {
            let atom = Atom::held(machine.state(), Moment::Before);
            run.start.push((atom, state.clone()));
            run.held.insert((root, path), Some(state));
        }
        Ok(())
    }

    /// Puts each of `machines` in a state it may start in.
    fn sets_off(
        &self,
        machines: &[(usize, MachineRef<'m>)],
        along: Option<&Along<'m>>,
    ) -> Result<(), Said> {
        let all = self.runs.get().map_or_default(Vec::as_slice);
        let many = all.iter().filter_map(|one| stands_in(one.machine));
        self.running(|run| {
            run.many = many.map(|(root, _)| root).collect();
            run.tracks = along.map_or_default(Along::tracks);
        });
        for (_, machine) in machines {
            self.starts(*machine)?;
        }
        if self.values.borrow().is_timed() {
            self.time()?;
        }
        Ok(())
    }

    /// Takes a step of a run of `asked`, or starts one where it `starts`, and
    /// says what evaluation says where it is taken.
    fn runs(
        &self,
        all: &[Runs<'m>],
        asked: OfRuns<'_, 'm>,
        (starts, far): (bool, Far),
    ) -> Result<Said, Said> {
        let along = self.along.get_or_init(|| asked.along());
        if along.is_none() && asked.step().is_none() {
            return Err(self.no_answer(None));
        }
        let (joined, given) = self.values.borrow().needed();
        let machines: Vec<(usize, MachineRef<'m>)> = (all.iter().enumerate())
            .filter(|(nth, _)| *nth == 0 || joined.contains(nth))
            .map(|(nth, one)| (nth, one.machine))
            .collect();
        if starts {
            self.sets_off(&machines, along.as_ref())?;
            return self.arrives(asked, &machines, given);
        }
        let Leaves { goals, mut steps } = self.leaves(asked, &machines)?;
        let next = {
            let mut values = self.values.borrow_mut();
            let taken = values.now.run.as_ref().map_or(0, Running::taken);
            let goes_on = usize::try_from(taken).is_ok_and(|taken| values.may_go_on(taken, far));
            if !goes_on && !steps.is_empty() {
                values.leaves_off();
                steps.clear();
            }
            if goals.is_empty() && steps.is_empty() {
                return Err(Said::Refused);
            }
            values.choose(goals.len() + steps.len())
        };
        if let Some(member) = goals.get(next) {
            self.seats(asked.machine(), *member)?;
            return Ok(match asked {
                OfRuns::Step(goal) => self.asks(goal, &machines),
                OfRuns::Member(goal) => self.asks(goal, &machines),
                OfRuns::Takes(step, on) => self.is_taken((step, on, *member), all, &machines)?,
                OfRuns::Along(..) | OfRuns::Ends(..) => Said::Refused,
            });
        }
        let (nth, step) = steps[next - goals.len()];
        self.seats(step.machine(), nth.member)?;
        self.takes((nth, step, None), all, &machines, along.as_ref())?;
        self.arrives(asked, &machines, given)
    }

    /// Has cases go on from the state the run comes to, where the rules `given`
    /// hold there and no run came to it before, and says what evaluation says
    /// of a run that ends there.
    fn arrives(
        &self,
        asked: OfRuns<'_, 'm>,
        machines: &[(usize, MachineRef<'m>)],
        mut given: BTreeSet<RuleId>,
    ) -> Result<Said, Said> {
        let along = self.along.get().and_then(Option::as_ref);
        // Where a run cannot end as it is to, each rule of a state it meets
        // may be why.
        if let Some(along) = along.filter(|along| along.waits()) {
            for (_, machine) in machines {
                match along.contract {
                    Some(_) => given.extend(machine.state_rules()),
                    None => given.extend(machine.run_rules()),
                }
            }
        }
        self.running(|run| run.stage = Stage::Giving);
        for rule in &given {
            match self.rule_holds(*rule) {
                _ if self.refused() => return Err(Said::Refused),
                Ok(true) => {}
                Ok(false) => return Err(Said::Refused),
                Err(why) => return Err(self.no_answer(why)),
            }
        }
        let Leaves { goals, steps } = self.leaves(asked, machines)?;
        if let Some(along) = along {
            self.watches(along, machines)?;
        }
        let mut values = self.values.borrow_mut();
        if values.reaches(along) && !(goals.is_empty() && steps.is_empty()) {
            values.goes_on_from();
        }
        // A run that ends here says what it said on the way.
        let is_held = (values.now.run.as_ref()).is_some_and(|run| run.kept.carried.met);
        Ok(if is_held { Said::Held } else { Said::Refused })
    }

    /// What a run may do from the state it stands in.
    fn leaves(
        &self,
        asked: OfRuns<'_, 'm>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<Leaves<'m>, Said> {
        self.running(|run| run.stage = Stage::Giving);
        let mut leaves = Leaves {
            goals: Vec::new(),
            steps: Vec::new(),
        };
        let gone = self.running(|run| run.kept.gone.clone());
        for (nth, machine) in machines.iter().filter(|(nth, _)| !gone.contains(nth)) {
            let mut adds = |member: Option<usize>, takes: &dyn Fn(StepRef<'m>) -> bool| {
                if *nth == 0 && asked.step().is_some_and(takes) {
                    leaves.goals.push(member);
                }
                let from = machine.steps().enumerate();
                leaves
                    .steps
                    .extend(from.filter(|(_, step)| takes(*step)).map(|(step, of)| {
                        let machine = *nth;
                        let taken = Taken {
                            machine,
                            step,
                            member,
                        };
                        (taken, of)
                    }));
            };
            if machine.collection().is_some() {
                adds(None, &|step| step.is_of_none());
            }
            for member in self.instances(*machine)? {
                let state = self.state_of(*machine, member)?;
                adds(member, &|step| step.leaves(state) && !step.is_of_none());
            }
        }
        Ok(leaves)
    }

    /// The time where the run stands.
    fn time(&self) -> Result<EvalValue, Said> {
        let root = self.within.model().root(self.values.borrow().now_var());
        self.case.holds(root, &[]).ok_or(Said::Refused)
    }

    /// A session over the state the run stands in, over its evaluation.
    pub(super) fn standing(
        &self,
    ) -> (
        Interpreting<'m, Evaluator<'m, InRun<'m>>>,
        Evaluator<'m, InRun<'m>>,
    ) {
        let s = Interpreting::over(self.within, self.asker(), Trusted::All);
        let w = Evaluator::new(InRun(self.case.clone()));
        (s.at_case(Some(self.case.clone())), w)
    }

    /// The machine of the design the rule `rule` stands under, with its place,
    /// none where it stands under none.
    fn stands_under(&self, rule: RuleId) -> Option<(usize, MachineRef<'m>)> {
        let model = self.within.model();
        let under = model.rule_machine(model.bodies().sound(rule)?)?;
        let all = self.runs.get().map_or_default(Vec::as_slice);
        let mut each = all.iter().map(|one| one.machine).enumerate();
        each.find(|(_, machine)| machine.declared().id() == under)
    }

    /// Whether the machine the rule `rule` stands under exited, so the rule says
    /// nothing any more.
    fn is_over(&self, rule: RuleId) -> bool {
        let of = self.stands_under(rule);
        of.is_some_and(|(nth, _)| self.running(|run| run.kept.gone.contains(&nth)))
    }

    /// Whether `rule`, one of a state, holds where the run stands, of each
    /// instance of its machine.
    fn rule_holds(&self, rule: RuleId) -> Result<bool, Option<NoValue>> {
        let holds = || {
            let (mut s, mut w) = self.standing();
            let holds = s.state_rule(rule, &mut w);
            self.by_given(holds, w.given_holds())
        };
        if self.is_over(rule) {
            return Ok(true);
        }
        let of = self.stands_under(rule);
        let many = of.filter(|(_, machine)| machine.collection().is_some());
        let Some((_, machine)) = many else {
            return holds();
        };
        let instances = self.instances(machine).map_err(|_| None)?;
        if instances.is_empty() {
            // One that reads an instance says nothing where there is none.
            if machine.rule_reads_one(rule) {
                return Ok(true);
            }
            self.running(|run| (run.absent, run.wants) = (true, false));
            let holds = holds();
            let is_away = self.running(|run| {
                run.absent = false;
                run.wants
            });
            return if is_away { Ok(true) } else { holds };
        }
        for member in instances {
            self.seats(machine, member).map_err(|_| None)?;
            let holds = holds();
            self.seats(machine, None).map_err(|_| None)?;
            if holds != Ok(true) {
                return holds;
            }
        }
        Ok(true)
    }

    /// `holds`, what evaluation says of a state, by what it was `given` of the
    /// calls it read: one given a result the design refuses ends the case.
    pub(super) fn by_given(
        &self,
        holds: Result<bool, Option<NoValue>>,
        given: &GivenHolds,
    ) -> Result<bool, Option<NoValue>> {
        match given {
            GivenHolds::Refused => {
                self.values.borrow_mut().now.refused = true;
                Err(None)
            }
            GivenHolds::Unread(why) if holds == Ok(false) => Err(why.clone()),
            GivenHolds::Unread(_) | GivenHolds::Holds => holds,
        }
    }

    /// What the instances of `machine`, which the calls of its step left as
    /// `each`, are once the one that takes it is `is`, or is none of them. The
    /// step is none where it moves one the calls did not leave as it was.
    fn moved(
        &self,
        machine: MachineRef<'m>,
        mut each: EvalValue,
        is: Option<&EvalValue>,
    ) -> Result<Option<EvalValue>, Said> {
        let Some((nth, was)) = self.stood(machine) else {
            return Ok(None);
        };
        let is_there = match &mut each {
            ValueOf::Set(items) => {
                let is_there = items.remove(&was);
                items.extend(is.cloned());
                is_there
            }
            ValueOf::List(items) => {
                let mut all = items.to_vec();
                let is_there = |at: &usize| all.get(*at) == Some(&was);
                let at = [nth].into_iter().chain(0..all.len()).find(is_there);
                if let Some(at) = at {
                    all.splice(at..=at, is.cloned());
                    *items = all.into();
                }
                at.is_some()
            }
            _ => return Ok(None),
        };
        if is.is_some() && !is_there {
            return Err(Said::Refused);
        }
        Ok(Some(each))
    }

    /// The instance of `machine` that takes the step, with its place among
    /// those there before it.
    fn stood(&self, machine: MachineRef<'m>) -> Option<(usize, EvalValue)> {
        let (root, path) = at_of(machine.collection()?);
        let nth = self.running(|run| run.member)?;
        let was = members_of(&self.case.holds(root, &path)?)?;
        Some((nth, was.into_iter().nth(nth)?))
    }

    /// Chooses the event and the state `step` is taken on and goes to: the
    /// `on`th of its events, where one is given.
    fn sets_out(&self, step: StepRef<'m>, on: Option<usize>) -> Result<(), Said> {
        let unread = || self.no_answer(None);
        let events = step.on_events().map_err(|_| unread())?;
        let targets = step.target_states().map_err(|_| unread())?;
        let targets: Vec<_> = targets.into_iter().flat_map(|set| set.members()).collect();
        let machine = step.machine();
        let is_timed = self.values.borrow().is_timed();
        let when = is_timed.then(|| self.time()).transpose()?;
        let event = self.values.borrow_mut().choose(events.len());
        if on.is_some_and(|on| on != event) {
            return Err(Said::Refused);
        }
        let brought = self.brings(machine, events.get(event).map(|on| on.guard))?;
        let mut values = self.values.borrow_mut();
        let target = values.choose(targets.len());
        let Some(run) = &mut values.now.run else {
            return Err(Said::Unread);
        };
        (run.event, run.stage, run.members) = (event, Stage::Finding, None);
        run.brought = brought;
        run.left.clear();
        let taken = events.get(event).map(|on| Sym::from(on.taken));
        run.comes = taken.zip(when);
        if let Some(state) = targets.get(target) {
            let layouts = machine.model().signed().names().layouts();
            let state = EvalValue::fieldless(state.id(), layouts).map_err(|_| Said::Unread)?;
            run.left
                .push((Atom::held(machine.state(), Moment::After), state));
        }
        Ok(())
    }

    /// The value of `event`, which `machine` is to take, where only a step
    /// sends it: one sent so far, none where it may come at any time.
    fn brings(
        &self,
        machine: MachineRef<'m>,
        event: Option<Event>,
    ) -> Result<Option<EvalValue>, Said> {
        let all = self.runs.get().map_or_default(Vec::as_slice);
        let place = |id| (all.iter()).position(|one| one.machine.declared().id() == id);
        let to = place(machine.declared().id());
        let comes = event.zip(to.and_then(|to| all.get(to)));
        let by = match comes.map(|(event, to)| to.comes(event, self.within.waits())) {
            Some(Comes::Freely) => return Ok(None),
            Some(Comes::Unsaid) | None => {
                self.running(Running::doubts);
                return Ok(None);
            }
            Some(Comes::Sent(by)) => by,
        };
        // Each machine that sends it takes steps too.
        let mut values = self.values.borrow_mut();
        let (joined, _) = values.needed();
        let senders = by.iter().filter_map(|one| place(one.id()));
        let lacks: Vec<usize> = senders
            .filter(|one| *one != 0 && !joined.contains(one))
            .collect();
        if !lacks.is_empty() {
            values.joins(lacks);
            return Err(Said::Refused);
        }
        let (Some(to), Some(Event::Variant(event))) = (to, event) else {
            return Err(Said::Refused);
        };
        let is_ordered = values.is_ordered();
        let run = values.now.run.as_ref().ok_or(Said::Unread)?;
        let mut sent = run.kept.mail.sent_to(to, event);
        if sent.is_empty() {
            return Err(Said::Refused);
        }
        let value = sent.swap_remove(values.choose(sent.len()));
        if let Some(run) = &mut values.now.run {
            run.kept.mail.takes(to, &value);
            // One that may come again or out of turn may not, and neither may
            // one to any of many instances.
            if !is_ordered || machine.collection().is_some() {
                run.doubts();
            }
        }
        Ok(Some(value))
    }

    /// Each of `machines` that takes an op `step` calls: it takes a step of its
    /// own at once, which the run does not follow.
    fn calls(
        &self,
        step: StepRef<'m>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<BTreeSet<usize>, Said> {
        let mut called = BTreeSet::new();
        for (one, _) in step.all_crossings().map_err(|_| self.no_answer(None))? {
            if !one.is_send() {
                let each = machines.iter();
                let each = each.filter(|(_, machine)| one.reaches(*machine));
                called.extend(each.map(|(nth, _)| *nth));
            }
        }
        if !called.is_empty() {
            self.running(Running::doubts);
        }
        Ok(called)
    }

    /// Notes what `step`, which `s` is across, sends to each of `machines`:
    /// `by` is the place of its machine among those of the design.
    fn sends(
        &self,
        (by, step): (usize, StepRef<'m>),
        s: &mut OverStep<'m, StepRef<'m>>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<(), Said> {
        let crossings = step.all_crossings().map_err(|_| self.no_answer(None))?;
        let mut lands: BTreeMap<NodeRef, Vec<usize>> = BTreeMap::new();
        for (crossing, _) in crossings {
            let to = machines
                .iter()
                .filter(|(_, machine)| crossing.reaches(*machine));
            let to = to.map(|(nth, _)| *nth);
            if crossing.is_send() {
                lands.entry(crossing.sent().at()).or_default().extend(to);
            }
        }
        let is_ordered = self.values.borrow().is_ordered();
        for (at, value) in s.sent() {
            let to = lands.get(&at).map_or_default(Vec::as_slice);
            if to.is_empty() {
                continue;
            }
            // What is to hold in the end may rest on one that comes but once.
            if self.waits() && !is_ordered {
                self.values.borrow_mut().orders();
                return Err(Said::Refused);
            }
            let (ty, value) = value.ok_or_else(|| self.no_answer(None))?;
            let each = match (
                members_of(&value),
                s.shape(ty).ok().and_then(|ty| ty.element()),
            ) {
                (Some(each), Some(ty)) => each.into_iter().map(|one| (ty, one)).collect(),
                _ => vec![(ty, value)],
            };
            for (ty, value) in each {
                for to in to {
                    let (to, value) = (*to, value.clone());
                    let sent = Sent { by, to, ty, value };
                    if !self.running(|run| run.kept.mail.adds(sent, is_ordered)) {
                        self.values.borrow_mut().leaves_off();
                        return Err(Said::Refused);
                    }
                }
            }
        }
        Ok(())
    }

    /// A session across the step `of` is asked of, from where the run stands,
    /// that was given all the step says: on the `on`th of its events, where one
    /// is given.
    fn crossing<H: Stepping<'m>>(
        &self,
        of: &H,
        on: Option<usize>,
    ) -> Result<Crossing<'m, H>, Said> {
        self.sets_out(of.step(), on)?;
        loop {
            let found = self.running(|run| {
                run.wants = false;
                run.left.len()
            });
            let mut w = Evaluator::new(InRun(self.case.clone()));
            let across = Interpreting::across(self.within, of.clone(), Trusted::All);
            let mut s = (across.map_err(|_| Said::Unread)?).at_case(Some(self.case.clone()));
            s.ensure_taking(&mut w);
            if self.refused() || matches!(w.given_holds(), GivenHolds::Refused) {
                return Err(Said::Refused);
            }
            self.finds_members(of.step(), (&mut s, &mut w))?;
            let is_done = self.running(|run| {
                let is_done = run.stage == Stage::Giving || !run.wants;
                if is_done {
                    run.stage = Stage::Giving;
                } else if run.left.len() == found {
                    run.stage = match run.stage {
                        Stage::Finding => Stage::Answered,
                        _ => Stage::Giving,
                    };
                }
                is_done
            });
            if is_done {
                return Ok((s, w));
            }
        }
    }

    /// Notes what the instances of the machine of `step`, where it has many,
    /// are once the one that takes it is as `s`, across it, leaves it.
    fn finds_members<H: Stepping<'m>>(
        &self,
        step: StepRef<'m>,
        (s, w): (&mut OverStep<'m, H>, &mut Evaluator<'m, InRun<'m>>),
    ) -> Result<(), Said> {
        let machine = step.machine();
        let (Some(each), Some(at)) = (machine.collection(), stands_in(machine)) else {
            return Ok(());
        };
        let is_known = self.running(|run| run.members.is_some());
        if is_known || !moves_member(step) {
            return Ok(());
        }
        let called = (s.plan()).map_or(Moment::Before, |plan| plan.before(Moment::After));
        let mut read = |atom: Atom, ty: Option<TyId>| {
            let value = s.atom(&atom, ty?, step.at(), w);
            Session::whole_of(value).ok()
        };
        let Some(left) = read(Atom::held(each, called), machine.place_ty(each)) else {
            return Ok(());
        };
        let is = if step.exits() {
            None
        } else {
            let is = read(atom_at(&at, Moment::After), machine.instance_ty());
            let Some(is) = is else { return Ok(()) };
            Some(is)
        };
        if let Some(moved) = self.moved(machine, left, is.as_ref())? {
            self.running(|run| {
                (run.left).push((Atom::held(each, Moment::After), moved.clone()));
                run.members = Some(moved);
            });
        }
        Ok(())
    }

    /// Whether `member` takes `step` from where the run, whose steps `machines`
    /// take, stands: a state that each rule of a state of theirs allows.
    fn is_taken(
        &self,
        (step, on, member): (StepRef<'m>, Option<usize>, Option<usize>),
        all: &[Runs<'m>],
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<Said, Said> {
        let rules = machines.iter().flat_map(|(_, one)| one.run_rules());
        if let Some(rule) = self.rule_against(None, rules) {
            self.values.borrow_mut().gives(rule);
            return Err(Said::Refused);
        }
        let mut each = step.machine().steps();
        let nth = Taken {
            machine: 0,
            step: (each.position(|one| one.at() == step.at() && one.named() == step.named()))
                .ok_or_else(|| self.no_answer(None))?,
            member,
        };
        self.takes((nth, step, on), all, machines, None)?;
        Ok(Said::Held)
    }

    /// Takes `step`, which is `nth`, from where the run stands, on the `on`th
    /// of its events where one is given, and asks of it what the rule asked
    /// along the run says of its steps. `all` are the machines of the design.
    fn takes(
        &self,
        (nth, step, on): (Taken, StepRef<'m>, Option<usize>),
        all: &[Runs<'m>],
        machines: &[(usize, MachineRef<'m>)],
        along: Option<&Along<'m>>,
    ) -> Result<(), Said> {
        let Some(written) = step.writes().places() else {
            return Err(self.no_answer(None));
        };
        self.running(|run| run.loose = false);
        let (mut s, mut w) = self.crossing(&step, on)?;
        s.give_laws(&mut w);
        match w.given_holds() {
            _ if self.refused() => return Err(Said::Refused),
            GivenHolds::Refused => return Err(Said::Refused),
            GivenHolds::Unread(why) => return Err(self.no_answer(why.clone())),
            GivenHolds::Holds => {}
        }
        // A step of another machine is none the rule names.
        if let Some(along) = along
            && let Some(rule) = along.contract.filter(Contract::names_steps)
            && nth.machine == 0
        {
            self.crosses((along, rule), (&mut s, &mut w), machines)?;
        }
        let called = self.calls(step, machines)?;
        self.sends((nth.machine, step), &mut s, machines)?;
        let mut each: BTreeSet<At> = written.iter().map(|place| at_of(place.raw())).collect();
        self.running(|run| {
            each.extend(run.held.keys().cloned());
            run.stage = Stage::Leaving;
        });
        // A place within another of them is read with it, and the instance that
        // takes the step with the rest of them.
        let every = each.clone();
        each.retain(|at| !every.iter().any(|one| is_around(one, at)));
        let mut held = Held::new();
        let machine = step.machine();
        if let Some((root, _)) = stands_in(machine) {
            each.retain(|one| one.0 != root);
        }
        if let Some(members) = machine.collection().filter(|_| moves_member(step)) {
            let moved = self.running(|run| run.members.take());
            let moved = moved.ok_or_else(|| self.no_answer(None))?;
            let members = at_of(members);
            each.remove(&members);
            held.insert(members, Some(moved));
        }
        for at in each {
            self.left_at(at, step, (&mut s, &mut w), &mut held)?;
        }
        s.assume_step_laws_read(&mut w);
        if self.refused() || matches!(w.given_holds(), GivenHolds::Refused) {
            return Err(Said::Refused);
        }
        // What an op may change between two steps is any value there. Nothing says
        // that a call no step makes comes, so a run without it is one of the design's.
        let model = self.within.model();
        for ((root, path), value) in &mut held {
            let place = Place::at(*root, path);
            if model.changes_by_an_op(&place) {
                *value = None;
            } else if model.changes_by_a_call(&place) {
                self.values.borrow_mut().cut.insert(Cut::Alone);
            }
        }
        let mut lost = BTreeSet::new();
        // What a machine does at once on an op the step calls is not followed.
        for called in called.into_iter().filter_map(|nth| all.get(nth)) {
            let writes = called.writes.as_ref();
            lost.extend(writes.ok_or_else(|| self.no_answer(None))?);
        }
        // One that exits holds nothing after.
        let is_gone = step.exits() && machine.collection().is_none();
        if is_gone {
            lost.extend([machine.state().root(), machine.doer().root()]);
        }
        let mail = self.running(|run| {
            for root in lost.iter().filter(|root| !run.many.contains(root)) {
                held.retain(|(one, _), _| one != root);
                held.insert((*root, Box::default()), None);
            }
            run.brought = None;
            run.kept.mail.clone()
        });
        self.values.borrow_mut().forget(&held, &mail);
        self.running(|run| {
            let before = std::mem::replace(&mut run.held, held);
            let gone = run.kept.gone.clone();
            run.before.push((Rc::new(before), gone));
            run.kept.gone.extend(is_gone.then_some(nth.machine));
            run.steps.push(nth);
            run.taken += 1;
            run.member = None;
            run.kept.last.extend(run.comes.take());
        });
        Ok(())
    }

    /// Adds to `held` what the place `at` holds as `step`, which `s` is across,
    /// leaves it.
    fn left_at(
        &self,
        at: At,
        step: StepRef<'m>,
        (s, w): (
            &mut OverStep<'m, StepRef<'m>>,
            &mut Evaluator<'m, InRun<'m>>,
        ),
        held: &mut Held,
    ) -> Result<(), Said> {
        let ty = self.values.borrow().place_ty(at.0, &at.1);
        let ty = ty.ok_or_else(|| self.no_answer(None))?;
        self.running(|run| run.wants = false);
        let value = s.atom(&atom_at(&at, Moment::After), ty, step.at(), w);
        let value = Session::whole_of(value);
        if self.refused() {
            return Err(Said::Refused);
        }
        match value {
            // One its type refuses is a fault of the step's own.
            Ok(value) if !self.values.borrow_mut().allows(ty, &value) => Err(Said::Refused),
            Ok(value) => {
                held.insert(at, Some(value));
                Ok(())
            }
            Err(why) if !self.running(|run| run.wants) => Err(self.no_answer(Some(why))),
            Err(_) => {
                // A field no rule says anything of is no loss of the others.
                let fields = {
                    let mut values = self.values.borrow_mut();
                    let is_whole = values.asks(ty);
                    values.fields_of(ty).filter(|_| !is_whole)
                };
                let Some(fields) = fields else {
                    held.insert(at, None);
                    return Ok(());
                };
                for field in fields {
                    let path = at.1.iter().copied().chain([Part::Field(field)]).collect();
                    self.left_at((at.0, path), step, (&mut *s, &mut *w), held)?;
                }
                Ok(())
            }
        }
    }

    /// Has one of the many instances of `machine` there are after `step`, which
    /// `s` is across, stand where a rule of any of them reads one: false where
    /// there is none.
    fn seats_any<H: Stepping<'m>>(
        &self,
        (machine, step): (MachineRef<'m>, StepRef<'m>),
        (s, w): (&mut OverStep<'m, H>, &mut Evaluator<'m, InRun<'m>>),
    ) -> Result<bool, Said> {
        let each = (machine.collection()).and_then(|each| Some((each, machine.place_ty(each)?)));
        let (each, ty) = each.ok_or(Said::Unread)?;
        let each = s.atom(&Atom::held(each, Moment::After), ty, step.at(), w);
        let each = Session::whole_of(each);
        if self.refused() {
            return Err(Said::Refused);
        }
        let each = each.map_err(|why| self.no_answer(Some(why)))?;
        let mut each = members_of(&each).ok_or_else(|| self.no_answer(None))?;
        if each.is_empty() {
            return Ok(false);
        }
        let nth = self.values.borrow_mut().choose(each.len());
        let one = each.swap_remove(nth);
        self.running(|run| run.held.insert(at_of(&machine.any_member()), Some(one)));
        Ok(true)
    }

    /// What evaluation says of whether the step of `goal` keeps its rule from
    /// where the run, whose steps `machines` take, stands.
    fn asks<H: KeptBy<'m>>(&self, goal: H, machines: &[(usize, MachineRef<'m>)]) -> Said {
        let (mut s, mut w) = match self.crossing(&goal, None) {
            Ok(crossing) => crossing,
            Err(said) => return said,
        };
        if let Err(said) = self.calls(goal.step(), machines) {
            return said;
        }
        self.running(|run| run.stage = Stage::Giving);
        if self.is_over(goal.rule().id()) {
            return Said::Held;
        }
        if let Some(of) = goal.step().asked_of_any(goal.rule().id()) {
            match self.seats_any((of, goal.step()), (&mut s, &mut w)) {
                Ok(true) => {}
                Ok(false) => return Said::Held,
                Err(said) => return said,
            }
        }
        s.recording = true;
        let holds = s.keeps(&mut w);
        s.recording = false;
        s.assume_step_laws_read(&mut w);
        let was_read = !matches!(w.given_holds(), GivenHolds::Unread(_));
        s.give_laws(&mut w);
        let said = self.concluded(holds, (was_read, w.given_holds()), Trusted::All);
        if said != Said::Broke {
            return said;
        }
        let read = Self::read_of(&mut s);
        // A rule of each of many instances was given of the one asked alone.
        let rule = goal.rule().id();
        let own = (goal.step().given_of_every(rule).is_none()).then_some(rule);
        self.broke(own, machines, read)
    }

    /// Each place and event `s` read since it noted what it reads, with its
    /// value, but for the records whose fields it read.
    pub(super) fn read_of(s: &mut Session<'m, Evaluator<'m, InRun<'m>>>) -> Vec<(Atom, EvalValue)> {
        let mut read = std::mem::take(&mut s.touched);
        // What was true before is said by the steps.
        read.retain(|atom| !matches!(atom.root, AtomOf::Temporal(_)));
        let is_around = |atom: &Atom, one: &Atom| {
            let is_below = one.parts.len() > atom.parts.len();
            one.root == atom.root && is_below && one.parts.starts_with(&atom.parts)
        };
        let whole = read
            .iter()
            .filter(|atom| !read.iter().any(|one| is_around(atom, one)));
        let known = whole.filter_map(|atom| Some((atom.clone(), s.found_atom(atom)?.0.ok()?)));
        known.collect()
    }

    /// What the case says where the run breaks what is asked, which read
    /// `read`: that it does, unless a rule of a state of `machines` may rule
    /// the run out, or it rests on what the design does not say. The rule
    /// asked of a step, `own`, is given before it.
    pub(super) fn broke(
        &self,
        own: Option<RuleId>,
        machines: &[(usize, MachineRef<'m>)],
        read: Vec<(Atom, EvalValue)>,
    ) -> Said {
        let rules = machines.iter().flat_map(|(_, one)| one.state_rules());
        if let Some(rule) = self.rule_against(own, rules) {
            self.values.borrow_mut().gives(rule);
            return Said::Refused;
        }
        let (is_unsure, is_loose) = self.running(|run| (run.kept.unsure, run.kept.mail.is_loose()));
        if is_unsure && is_loose {
            // One where each event comes once and in turn may break it too.
            self.values.borrow_mut().orders();
            return Said::Refused;
        }
        if is_unsure {
            return self.no_answer(None);
        }
        *self.read.borrow_mut() = read;
        Said::Broke
    }

    /// One of `rules`, each of a state, not given yet, that is false, or has
    /// no truth, in a state the run stood in: none where each holds in each.
    /// The rule asked, `own`, is given before the step it is asked across.
    fn rule_against(
        &self,
        own: Option<RuleId>,
        rules: impl Iterator<Item = RuleId>,
    ) -> Option<RuleId> {
        let (_, given) = self.values.borrow().needed();
        let rules: BTreeSet<RuleId> = rules.filter(|rule| !given.contains(rule)).collect();
        let (before, now) = self.running(|run| {
            run.stage = Stage::Looking;
            let now = (Rc::new(run.held.clone()), run.kept.gone.clone());
            (run.before.clone(), now)
        });
        let last = before.len();
        let mut stood = before.into_iter().chain([now.clone()]).enumerate();
        let found = stood.find_map(|(at, (held, gone))| {
            self.running(|run| (run.held, run.kept.gone) = (Held::clone(&held), gone));
            let mut asked = rules.iter().filter(|rule| at < last || Some(**rule) != own);
            asked
                .find(|rule| self.rule_holds(**rule) != Ok(true))
                .copied()
        });
        self.running(|run| {
            let (held, gone) = now;
            (run.held, run.kept.gone) = (Rc::unwrap_or_clone(held), gone);
            run.stage = Stage::Giving;
        });
        found
    }

    /// The run the case asked last took to the step it asked.
    #[must_use]
    pub fn ran(&self) -> Ran<'m> {
        let values = self.values.borrow();
        let run = values.now.run.as_ref();
        let (start, steps) = run.map_or((&[][..], &[][..]), |run| (&run.start, &run.steps));
        let calls = self.named_calls().into_iter();
        Ran {
            calls: calls.map(|(call, gave)| (call, gave.said())).collect(),
            ..self.ran_by(start, steps, (&self.read.borrow(), None))
        }
    }

    /// Each step of the first of its machines that the run the case asked last
    /// took, with what it read or wrote of the record of the machine's state
    /// around it: none where the state of one of them is not known, as where
    /// the machine has many instances.
    #[must_use]
    pub fn walked(&self) -> Option<Vec<Walked<'m>>> {
        let values = self.values.borrow();
        let run = values.now.run.as_ref()?;
        let all = self.runs.get()?;
        let now = std::iter::once(&run.held);
        let stood: Vec<&Held> = (run.before.iter().map(|(held, _)| &**held))
            .chain(now)
            .collect();
        let holds = |nth: usize, place: &Place| {
            let of = at_of(place);
            let within = |at: &At, value: &EvalValue| {
                let path = of.1.strip_prefix(&*at.1).filter(|_| at.0 == of.0)?;
                (path.iter()).try_fold(value.clone(), |whole, part| {
                    whole.field(part.field()?).cloned()
                })
            };
            let is_it = |at: &At| *at == of || is_around(at, &of);
            match stood.get(nth)?.iter().find(|(at, _)| is_it(at)) {
                Some((at, value)) => within(at, value.as_ref()?),
                // What was first read later has held the same since the start.
                None => (run.start.iter()).find_map(|(atom, value)| {
                    let (root, _) = atom.held_at()?;
                    within(&(root, atom.parts.clone()), value)
                }),
            }
        };
        let mut walked = Vec::new();
        for (nth, taken) in run.steps.iter().enumerate() {
            if taken.machine != 0 {
                continue;
            }
            let machine = all.first()?.machine;
            let around = |nth| Stood::of(machine, |place| holds(nth, place));
            walked.push(Walked {
                step: machine.steps().nth(taken.step)?,
                before: around(nth)?,
                after: around(nth + 1)?,
            });
        }
        Some(walked)
    }

    /// The run of `steps` from where places held `start`, with what the rule
    /// reads, `read`, or where it is `stuck`, as a message shows it. A field
    /// nothing reads is left out where it holds one value in all it shows.
    pub(super) fn ran_by(
        &self,
        start: &[(Atom, EvalValue)],
        steps: &[Taken],
        (read, stuck): (&[(Atom, EvalValue)], Option<Stuck<'m>>),
    ) -> Ran<'m> {
        let signed = self.within.model().signed();
        let held = start.iter().chain(read).map(|(_, value)| value);
        let left = self.values.borrow().unread_in(held);
        let shown = |(atom, value): &(Atom, EvalValue)| {
            (
                atom.shown(signed.names().symbols()),
                value.said_but(signed, &left),
            )
        };
        let all = self.runs.get().map_or_default(Vec::as_slice);
        let step = |taken: &Taken| all.get(taken.machine)?.machine.steps().nth(taken.step);
        Ran {
            start: start.iter().map(shown).collect(),
            steps: steps.iter().filter_map(step).collect(),
            reads: read.iter().map(shown).collect(),
            calls: Vec::new(),
            stuck,
        }
    }
}
