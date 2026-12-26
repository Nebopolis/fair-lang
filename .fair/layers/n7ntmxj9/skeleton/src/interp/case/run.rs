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
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{FieldId, RuleId, Sym};
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{
    Comes, HeldRule, Kept as KeptBy, MachineRef, MemberRule, State, StepRef, Stepping,
};
use fair_sema::model::machine::Event;
use fair_sema::model::place::{Place, Root};
use fair_sema::term::Contract;
use fair_syntax::NodeRef;
use fair_types::kind::TyId;
use fair_value::{EvalValue, Evaluated, NoValue, ValueOf};

use super::along::{Along, Carried};
use super::mail::{Mail, Sent};
use super::{Case, Cases, Input, Said};
use crate::eval::{Evaluator, GivenHolds, Vocabulary};
use crate::interp::atom::{Atom, AtomOf};
use crate::interp::handles::{CallAt, Entity};
use crate::interp::session::{Across, Interpreting, Session, Trusted};
use crate::moment::Moment;

/// What is asked of the runs of a machine.
#[derive(Clone, Copy, Debug)]
pub enum OfRuns<'m> {
    /// Whether a step keeps a rule its machine is held to.
    Step(HeldRule<'m>),
    /// Whether a step of one of many instances keeps a rule over them all.
    Member(MemberRule<'m>),
    /// Whether a rule that reads a run beyond one step holds along each run of
    /// the machine it stands on.
    Along(Contract<'m>, MachineRef<'m>),
    /// Whether a run takes this step, as every rule that says what it does has it.
    Takes(StepRef<'m>),
}

impl<'m> OfRuns<'m> {
    /// The machine whose runs it is asked of.
    fn machine(&self) -> MachineRef<'m> {
        todo!()
    }

    /// The step it is asked of, none where a rule is asked along a run.
    fn step(&self) -> Option<StepRef<'m>> {
        todo!()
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
pub(super) type At = (Root, Box<[FieldId]>);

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
        todo!()
    }
}

impl Running {
    /// How many steps it took.
    pub(super) const fn taken(&self) -> u32 {
        todo!()
    }

    /// What each place holds where it stands, and what else it carries on.
    pub(super) const fn stands(&self) -> (&Held, &Kept) {
        todo!()
    }

    /// The state it stood in before, with the step it took from there, and
    /// whether that rests on what the design does not say.
    pub(super) fn came(&self) -> Option<(usize, Taken, bool)> {
        todo!()
    }

    /// Notes that it rests on what the design does not say.
    const fn doubts(&mut self) {
        todo!()
    }

    /// What each place held at its start, and whether it rests on what the
    /// design does not say.
    pub(super) fn started(&self) -> (&[(Atom, EvalValue)], bool) {
        todo!()
    }

    /// What `atom`, a place as the step leaves it, is said to hold.
    fn said(&self, atom: &Atom) -> Option<&EvalValue> {
        todo!()
    }
}

/// The members of a set or a list, none of any other value.
fn members_of(each: &EvalValue) -> Option<Vec<EvalValue>> {
    todo!()
}

/// The atom of what the place `at` holds at `moment`.
fn atom_at((root, path): &At, moment: Moment) -> Atom {
    todo!()
}

/// `place`, by its root and path.
fn at_of(place: &Place) -> At {
    todo!()
}

/// Whether the place `at` holds the place `other`, and is another.
fn is_around(at: &At, other: &At) -> bool {
    todo!()
}

/// The place each instance of `machine` stands in while it is read, none where
/// it runs over one alone.
fn stands_in(machine: MachineRef<'_>) -> Option<At> {
    todo!()
}

/// Whether `step` leaves the instances of its machine, which has many, with
/// the one that takes it changed or gone, and so says what they are.
fn moves_member(step: StepRef<'_>) -> bool {
    todo!()
}

impl Case<'_> {
    /// Which of its events the step a run takes is taken on, none outside one.
    pub(in crate::interp) fn event(&self) -> Option<usize> {
        todo!()
    }

    /// Whether a run still finds what the step it takes leaves.
    pub(in crate::interp) fn finds(&self) -> bool {
        todo!()
    }

    /// When `event` came last, by `is_after` with the step the run takes:
    /// the value `none` where it did not come. None where the run does not say yet.
    pub(in crate::interp) fn last(&self, event: Sym, is_after: bool) -> Option<EvalValue> {
        todo!()
    }

    /// Notes what a rule of a call says each place the step writes holds.
    pub(in crate::interp) fn leaves(&self, said: Vec<(Atom, EvalValue)>) {
        todo!()
    }

    /// What `read` gives of the run the case takes, none where it takes none.
    fn running<T>(&self, read: impl FnOnce(&mut Running) -> T) -> Option<T> {
        todo!()
    }

    /// What the place at `path` of `root` holds where the run stands, given a
    /// value where it is first read: none where it has none.
    fn holds(&self, root: Root, path: &[FieldId]) -> Option<EvalValue> {
        todo!()
    }

    /// What is read at `path` of the instance at `root` where none stands: none
    /// where a rule over each is read, and else any value in the step taken.
    fn holds_no_instance(&self, root: Root, path: &[FieldId]) -> Option<EvalValue> {
        todo!()
    }

    /// Has each field of the place `at`, of which nothing is known, hold what
    /// is not known: false where it has no fields.
    fn splits(&self, at: &At) -> Option<bool> {
        todo!()
    }

    /// Whether the type of the place `at` asks something of its values whole.
    fn asks_whole(&self, (root, path): &At) -> Option<bool> {
        todo!()
    }

    /// What the place `at` holds where the run stands, read as one value.
    fn holds_whole(&self, at: At) -> Option<EvalValue> {
        todo!()
    }

    /// What a run gives `atom`, of the type `ty`, in the step it takes; none
    /// where it gives it nothing.
    fn given_in_run(&self, atom: &Atom, ty: Option<TyId>) -> Option<EvalValue> {
        todo!()
    }
}

/// What the run a case takes gives what a step reads.
pub(super) struct InRun<'m>(Case<'m>);

impl<'m> Vocabulary<'m> for InRun<'m> {
    fn fresh(&mut self, of: &Entity<'m>) -> Evaluated {
        todo!()
    }

    fn stated(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        todo!()
    }

    fn made(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Result<bool, NoValue> {
        todo!()
    }

    fn gave(&mut self, at: CallAt<'m>, _: &[EvalValue]) -> Evaluated {
        todo!()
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
    /// Whether what breaks it is that no state it goes on to has what the rule
    /// says one has.
    pub is_stuck: bool,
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
        todo!()
    }

    /// How `event` may come to it.
    fn comes(&self, event: Event) -> Comes<'m> {
        todo!()
    }
}

impl<'m> Cases<'_, 'm> {
    /// What evaluation says of `asked` of the step the case takes, or of the
    /// state it starts in, where runs take as many steps as `far` says.
    pub(super) fn run_to(&self, asked: OfRuns<'m>, far: Far) -> Said {
        todo!()
    }

    /// What `read` gives of the run.
    pub(super) fn running<T: Default>(&self, read: impl FnOnce(&mut Running) -> T) -> T {
        todo!()
    }

    /// Each instance of `machine` where the run stands, one of no place where
    /// it runs over one alone.
    fn instances(&self, machine: MachineRef<'m>) -> Result<Vec<Option<usize>>, Said> {
        todo!()
    }

    /// Has the instance `member` of `machine` stand where one is read, or
    /// none.
    fn seats(&self, machine: MachineRef<'m>, member: Option<usize>) -> Result<(), Said> {
        todo!()
    }

    /// The state the instance `member` of `machine` is in where the run stands.
    fn state_of(&self, machine: MachineRef<'m>, member: Option<usize>) -> Result<State<'m>, Said> {
        todo!()
    }

    /// The state `machine` is in where the run stands.
    fn state(&self, machine: MachineRef<'m>) -> Result<State<'m>, Said> {
        todo!()
    }

    /// Puts `machine` in one of the states it may start in.
    fn starts(&self, machine: MachineRef<'m>) -> Result<(), Said> {
        todo!()
    }

    /// Puts each of `machines` in a state it may start in.
    fn sets_off(
        &self,
        machines: &[(usize, MachineRef<'m>)],
        along: Option<&Along<'m>>,
    ) -> Result<(), Said> {
        todo!()
    }

    /// Takes a step of a run of `asked`, or starts one where it `starts`, and
    /// says what evaluation says where it is taken.
    fn runs(
        &self,
        all: &[Runs<'m>],
        asked: OfRuns<'m>,
        (starts, far): (bool, Far),
    ) -> Result<Said, Said> {
        todo!()
    }

    /// Has cases go on from the state the run comes to, where the rules `given`
    /// hold there and no run came to it before, and says what evaluation says
    /// of a run that ends there.
    fn arrives(
        &self,
        asked: OfRuns<'m>,
        machines: &[(usize, MachineRef<'m>)],
        mut given: BTreeSet<RuleId>,
    ) -> Result<Said, Said> {
        todo!()
    }

    /// What a run may do from the state it stands in.
    fn leaves(
        &self,
        asked: OfRuns<'m>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<Leaves<'m>, Said> {
        todo!()
    }

    /// The time where the run stands.
    fn time(&self) -> Result<EvalValue, Said> {
        todo!()
    }

    /// A session over the state the run stands in, over its evaluation.
    pub(super) fn standing(
        &self,
    ) -> (
        Interpreting<'m, Evaluator<'m, InRun<'m>>>,
        Evaluator<'m, InRun<'m>>,
    ) {
        todo!()
    }

    /// The machine of the design the rule `rule` stands under, with its place,
    /// none where it stands under none.
    fn stands_under(&self, rule: RuleId) -> Option<(usize, MachineRef<'m>)> {
        todo!()
    }

    /// Whether the machine the rule `rule` stands under exited, so the rule says
    /// nothing any more.
    fn is_over(&self, rule: RuleId) -> bool {
        todo!()
    }

    /// Whether `rule`, one of a state, holds where the run stands, of each
    /// instance of its machine.
    fn rule_holds(&self, rule: RuleId) -> Result<bool, Option<NoValue>> {
        todo!()
    }

    /// `holds`, what evaluation says of a state, by what it was `given` of the
    /// calls it read: one given a result the design refuses ends the case.
    pub(super) fn by_given(
        &self,
        holds: Result<bool, Option<NoValue>>,
        given: &GivenHolds,
    ) -> Result<bool, Option<NoValue>> {
        todo!()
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
        todo!()
    }

    /// The instance of `machine` that takes the step, with its place among
    /// those there before it.
    fn stood(&self, machine: MachineRef<'m>) -> Option<(usize, EvalValue)> {
        todo!()
    }

    /// Chooses the event and the state `step` is taken on and goes to.
    fn sets_out(&self, step: StepRef<'m>) -> Result<(), Said> {
        todo!()
    }

    /// The value of `event`, which `machine` is to take, where only a step
    /// sends it: one sent so far, none where it may come at any time.
    fn brings(
        &self,
        machine: MachineRef<'m>,
        event: Option<Event>,
    ) -> Result<Option<EvalValue>, Said> {
        todo!()
    }

    /// Each of `machines` that takes an op `step` calls: it takes a step of its
    /// own at once, which the run does not follow.
    fn calls(
        &self,
        step: StepRef<'m>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<BTreeSet<usize>, Said> {
        todo!()
    }

    /// Notes what `step`, which `s` is across, sends to each of `machines`:
    /// `by` is the place of its machine among those of the design.
    fn sends(
        &self,
        (by, step): (usize, StepRef<'m>),
        s: &mut OverStep<'m, StepRef<'m>>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<(), Said> {
        todo!()
    }

    /// A session across the step `of` is asked of, from where the run stands,
    /// that was given all the step says.
    fn crossing<H: Stepping<'m>>(&self, of: &H) -> Result<Crossing<'m, H>, Said> {
        todo!()
    }

    /// Notes what the instances of the machine of `step`, where it has many,
    /// are once the one that takes it is as `s`, across it, leaves it.
    fn finds_members<H: Stepping<'m>>(
        &self,
        step: StepRef<'m>,
        (s, w): (&mut OverStep<'m, H>, &mut Evaluator<'m, InRun<'m>>),
    ) -> Result<(), Said> {
        todo!()
    }

    /// Whether `member` takes `step` from where the run, whose steps `machines`
    /// take, stands: a state that each rule of a state of theirs allows.
    fn is_taken(
        &self,
        (step, member): (StepRef<'m>, Option<usize>),
        all: &[Runs<'m>],
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<Said, Said> {
        todo!()
    }

    /// Takes `step`, which is `nth`, from where the run stands, and asks of it
    /// what the rule asked along the run says of its steps. `all` are the
    /// machines of the design.
    fn takes(
        &self,
        (nth, step): (Taken, StepRef<'m>),
        all: &[Runs<'m>],
        machines: &[(usize, MachineRef<'m>)],
        along: Option<&Along<'m>>,
    ) -> Result<(), Said> {
        todo!()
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
        todo!()
    }

    /// Has one of the many instances of `machine` there are after `step`, which
    /// `s` is across, stand where a rule of any of them reads one: false where
    /// there is none.
    fn seats_any<H: Stepping<'m>>(
        &self,
        (machine, step): (MachineRef<'m>, StepRef<'m>),
        (s, w): (&mut OverStep<'m, H>, &mut Evaluator<'m, InRun<'m>>),
    ) -> Result<bool, Said> {
        todo!()
    }

    /// What evaluation says of whether the step of `goal` keeps its rule from
    /// where the run, whose steps `machines` take, stands.
    fn asks<H: KeptBy<'m>>(&self, goal: H, machines: &[(usize, MachineRef<'m>)]) -> Said {
        todo!()
    }

    /// Each place and event `s` read since it noted what it reads, with its
    /// value, but for the records whose fields it read.
    pub(super) fn read_of(s: &mut Session<'m, Evaluator<'m, InRun<'m>>>) -> Vec<(Atom, EvalValue)> {
        todo!()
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
        todo!()
    }

    /// A rule of a state of `machines`, not given yet, that is false, or has
    /// no truth, in a state the run stood in: none where each holds in each.
    /// The rule asked, `own`, is given before the step it is asked across.
    fn rule_against(
        &self,
        own: Option<RuleId>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Option<RuleId> {
        todo!()
    }

    /// The run the case asked last took to the step it asked.
    #[must_use]
    pub fn ran(&self) -> Ran<'m> {
        todo!()
    }

    /// The run of `steps` from where places held `start` to a state it is stuck
    /// in, with what the rule reads, `read`, as a message shows it. A field
    /// nothing reads is left out where it holds one value in all it shows.
    pub(super) fn ran_by(
        &self,
        start: &[(Atom, EvalValue)],
        steps: &[Taken],
        read: &[(Atom, EvalValue)],
    ) -> Ran<'m> {
        todo!()
    }
}
