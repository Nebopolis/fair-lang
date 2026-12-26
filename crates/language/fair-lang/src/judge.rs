//! Holding a step that something outside the design recorded, as a trace of
//! running code does, against the machine it is of. The checker decides
//! whether the step may be one the design allows, as it decides each goal
//! across a step, so a trace and a check never read a design in two ways.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::rc::Rc;

pub use fair_interp::interp::recorded::Written;
use fair_interp::interp::recorded::{self, Around, LeftOut, NotRead, Recorded, Unsaid};
use fair_prove::{MayBe, Prover};
use fair_sema::model::declared::kind;
use fair_sema::model::handles::{MachineRef, StepRef};

use crate::{Design, MachineSpec};

mod runs;

pub use runs::{RunFound, RunStep, Runs};

/// Whether the node at `path` goes by `name` in a record: by its whole path,
/// or by the last name of it.
#[must_use]
pub fn goes_by(path: &str, name: &str) -> bool {
    path == name || path.rsplit_once('.').is_some_and(|(_, last)| last == name)
}

/// A step of a machine as something outside the design recorded it.
#[derive(Clone, Debug, Default)]
pub struct StepRecord<'t> {
    /// The state it left.
    pub state: &'t str,
    /// The event or op it took, by its path or the last name of it.
    pub event: &'t str,
    /// The state it went to.
    pub next: &'t str,
    /// What the machine's step before it left in the fields of the state's
    /// record.
    pub before: BTreeMap<&'t str, Written<'t>>,
    /// What it left in them.
    pub after: BTreeMap<&'t str, Written<'t>>,
    /// What it took in: each value its event brought, by the name the event
    /// gives it, and what each function the design leaves open gave, by its
    /// path.
    pub inputs: BTreeMap<&'t str, Written<'t>>,
}

/// A recorded value that what it is recorded of never has.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WrongValue {
    /// What it is recorded of.
    pub name: String,
    /// The value.
    pub recorded: String,
    /// Each value that may have, none where its type names none.
    pub allowed: Vec<String>,
}

impl WrongValue {
    fn of(name: String, recorded: &Written<'_>, allowed: &[Written<'_>]) -> WrongValue {
        WrongValue {
            name,
            recorded: recorded.to_string(),
            allowed: allowed.iter().map(ToString::to_string).collect(),
        }
    }
}

/// Something of a step that was not held to the design.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum StepGap {
    /// The record leaves out what this field held after it.
    FieldLeft(String),
    /// No step before it records what this field held.
    FieldBefore(String),
    /// Something other than the machine's own steps may have changed this field,
    /// which the step reads, since the step before it.
    FieldChanged(String),
    /// The record leaves out this input.
    InputLeft(String),
    /// No record can say what this held, which the step reads or writes.
    NotWritten(String),
    /// The step takes in nothing by this name.
    NoInput(String),
    /// The checker did not decide whether the step may be it, for this reason.
    Undecided(String),
}

impl StepGap {
    /// The field or input a fuller record would say, none where no record
    /// closes it.
    #[must_use]
    pub fn left(&self) -> Option<&str> {
        match self {
            StepGap::FieldLeft(name) | StepGap::FieldBefore(name) | StepGap::InputLeft(name) => {
                Some(name)
            }
            StepGap::FieldChanged(_)
            | StepGap::NotWritten(_)
            | StepGap::NoInput(_)
            | StepGap::Undecided(_) => None,
        }
    }

    fn of(left: LeftOut) -> StepGap {
        match (left.why, left.when) {
            (Unsaid::Unwritten, _) => StepGap::NotWritten(left.name),
            (Unsaid::Changed, _) => StepGap::FieldChanged(left.name),
            (Unsaid::Left, None) => StepGap::InputLeft(left.name),
            (Unsaid::Left, Some(Around::Before)) => StepGap::FieldBefore(left.name),
            (Unsaid::Left, Some(Around::After)) => StepGap::FieldLeft(left.name),
        }
    }
}

impl fmt::Display for StepGap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StepGap::FieldLeft(name) | StepGap::InputLeft(name) => {
                write!(f, "the trace leaves out `{name}`")
            }
            StepGap::FieldBefore(name) => write!(f, "no step before records `{name}`"),
            StepGap::FieldChanged(name) => {
                write!(f, "something else may change `{name}` before the step")
            }
            StepGap::NotWritten(name) => write!(f, "a trace has no way to record `{name}`"),
            StepGap::NoInput(name) => write!(f, "the step takes in no `{name}`"),
            StepGap::Undecided(why) => {
                write!(
                    f,
                    "the checker does not decide whether the design allows it: {why}"
                )
            }
        }
    }
}

/// Which step of its machine a recorded one may be.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StepFit {
    /// These.
    Fits {
        /// The transitions, each by its place among its machine's.
        transitions: BTreeSet<usize>,
        /// Whether the machine may have stayed, where no case took the event.
        stays: bool,
    },
    /// None: no step of the machine goes that way, or a case takes the event
    /// where it is recorded to stay.
    NoStep,
    /// None: one goes that way, and never from what is recorded before it.
    NotFrom {
        /// The value of each field it reads and of each recorded input, the
        /// input by its path.
        held: BTreeMap<String, String>,
    },
    /// None: one goes that way, and never leaves this field so. The values
    /// allowed are each it may leave there, or one where they are not named.
    NotLeft(WrongValue),
}

/// What the design says of a recorded step.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Judged {
    /// Which step it may be.
    pub fit: StepFit,
    /// Each input it records that has no such value.
    pub wrong: Vec<WrongValue>,
    /// What of it was not held to the design.
    pub gaps: BTreeSet<StepGap>,
}

/// One machine of a [`Judge`].
struct Judging<'d> {
    spec: MachineSpec,
    /// None where the machine has no model.
    machine: Option<MachineRef<'d>>,
    /// The steps that make each of the transitions of `spec`, in its order.
    made_by: Vec<Vec<StepRef<'d>>>,
}

/// What holds recorded steps against the machines of a design.
pub struct Judge<'d> {
    prover: Prover<'d>,
    machines: Vec<Judging<'d>>,
    /// What each step already judged came to, since a trace takes few steps
    /// many times.
    judged: RefCell<HashMap<String, Rc<Judged>>>,
}

impl fmt::Debug for Judge<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.machines()).finish()
    }
}

impl Design {
    /// What holds recorded steps against each machine of the design `picks`
    /// picks.
    #[must_use]
    pub fn judge(&self, picks: impl Fn(&MachineSpec) -> bool) -> Judge<'_> {
        let mut modelled: BTreeMap<_, _> = (self.modelled().declared_by_design::<kind::Machine>())
            .filter_map(|one| Some((one.path(), one.model()?.ok()?)))
            .collect();
        let machines = (self.machines_of().into_iter())
            .filter(|(_, spec, _)| picks(spec))
            .map(|(_, spec, of)| Judging {
                machine: modelled.remove(&spec.name),
                spec,
                made_by: of.into_iter().map(|(_, steps)| steps).collect(),
            })
            .collect();
        Judge {
            prover: Prover::over(self.bare_interpreted()),
            machines,
            judged: RefCell::default(),
        }
    }
}

impl<'d> Judge<'d> {
    /// Each machine it holds steps against.
    pub fn machines(&self) -> impl ExactSizeIterator<Item = &MachineSpec> {
        self.machines.iter().map(|one| &one.spec)
    }

    /// Why `written` is none of what the field `name` of the record of the
    /// state of the `nth` machine may hold, none where it may.
    #[must_use]
    pub fn wrong_field(&self, nth: usize, name: &str, written: &Written<'_>) -> Option<WrongValue> {
        let machine = self.machines.get(nth)?.machine?;
        let why = recorded::unread(machine, name, written)?;
        (why == NotRead::OfNoValue).then(|| {
            let allowed = recorded::values_of_field(machine, name).unwrap_or_default();
            WrongValue::of(name.to_owned(), written, &allowed)
        })
    }

    /// What the design says of `record`, a step of the `nth` machine.
    #[must_use]
    pub fn judge(&self, nth: usize, record: &StepRecord<'_>) -> Rc<Judged> {
        let key = format!("{nth} {record:?}");
        if let Some(judged) = self.judged.borrow().get(&key) {
            return Rc::clone(judged);
        }
        let judged = Rc::new(self.judge_new(nth, record));
        self.judged.borrow_mut().insert(key, Rc::clone(&judged));
        judged
    }

    fn judge_new(&self, nth: usize, record: &StepRecord<'_>) -> Judged {
        let mut judged = Judged {
            fit: StepFit::NoStep,
            wrong: Vec::new(),
            gaps: BTreeSet::new(),
        };
        let Some(one) = self.machines.get(nth) else {
            return judged;
        };
        let mut each = one.goes(record);
        judged.take_inputs(&mut each, record);
        let phase = one.spec.phase_field.as_deref();
        let after = (record.after.iter()).filter(|(name, _)| Some(**name) != phase);
        let after: Vec<(&str, &Written<'_>)> = after.map(|(name, value)| (*name, value)).collect();
        for step in &mut each {
            // A value that is none of its field's is told apart from the step.
            for (name, written) in &record.before {
                let _ = step.held(Around::Before, name, written);
            }
            for (name, written) in &after {
                let _ = step.held(Around::After, name, written);
            }
        }

        let mut fewest: Option<BTreeSet<StepGap>> = None;
        let (mut transitions, mut stays) = (BTreeSet::new(), false);
        for step in &each {
            let gaps: BTreeSet<StepGap> = match self.prover.may_be(step) {
                MayBe::Never => continue,
                MayBe::Can(left) => left.into_iter().map(StepGap::of).collect(),
                MayBe::Undecided(why) => {
                    let why = fair_base::Plainly(&why).to_string();
                    [StepGap::Undecided(why)].into()
                }
            };
            stays |= !step.step().is_case();
            transitions.extend(one.transitions(step.step(), record));
            if fewest.as_ref().is_none_or(|had| gaps.len() < had.len()) {
                fewest = Some(gaps);
            }
        }
        judged.fit = match fewest {
            Some(gaps) => {
                judged.gaps.extend(gaps);
                StepFit::Fits { transitions, stays }
            }
            None => self.refused(&each, &after),
        };
        judged
    }

    /// Why none of `each`, the steps that go the way of a record of `after`, may
    /// be it.
    fn refused(&self, each: &[Recorded<'d>], after: &[(&str, &Written<'_>)]) -> StepFit {
        let mut refused = StepFit::NoStep;
        for step in each {
            let bare = step.without_after();
            if self.prover.may_be(&bare) != MayBe::Never {
                if let Some(wrong) = self.not_left(bare, after) {
                    return StepFit::NotLeft(wrong);
                }
            } else if step.step().is_case() && refused == StepFit::NoStep {
                refused = StepFit::NotFrom {
                    held: step.taken_from(),
                };
            }
        }
        refused
    }

    /// The first of the values of `after` that `step`, which records none after
    /// it and never leaves them all, never leaves with those before it.
    fn not_left(
        &self,
        mut step: Recorded<'d>,
        after: &[(&str, &Written<'_>)],
    ) -> Option<WrongValue> {
        let mut each = (after.iter())
            .filter(|(name, written)| (step.clone().held(Around::After, name, written)).is_ok())
            .collect::<Vec<_>>()
            .into_iter()
            .peekable();
        while let Some((name, written)) = each.next() {
            let before = step.clone();
            let _ = step.held(Around::After, name, written);
            if each.peek().is_some() && self.prover.may_be(&step) != MayBe::Never {
                continue;
            }
            let machine = step.step().machine();
            let may_leave = |value: &Written<'_>| {
                let mut other = before.clone();
                other.held(Around::After, name, value).is_ok()
                    && matches!(self.prover.may_be(&other), MayBe::Can(_))
            };
            let allowed: Vec<Written<'_>> = match recorded::values_of_field(machine, name) {
                Some(values) => values.into_iter().filter(may_leave).collect(),
                None => (self.prover.filled(&before).into_iter())
                    .filter_map(|mut filled| filled.after.remove(*name))
                    .collect(),
            };
            return Some(WrongValue::of((*name).to_owned(), written, &allowed));
        }
        None
    }
}

impl Judged {
    /// Tells each of `each`, the steps that go the way of `record`, what it
    /// took in.
    fn take_inputs(&mut self, each: &mut [Recorded<'_>], record: &StepRecord<'_>) {
        for (name, written) in &record.inputs {
            let read: Vec<_> = (each.iter_mut())
                .map(|step| step.took(name, written))
                .collect();
            let is_all = |why| !read.is_empty() && read.iter().all(|one| *one == Err(why));
            if is_all(NotRead::OfNothing) {
                self.gaps.insert(StepGap::NoInput((*name).to_owned()));
            } else if read.contains(&Err(NotRead::OfNoValue)) {
                let of = (each.iter()).find_map(|step| Some((step, step.input_name(name)?)));
                self.wrong.extend(of.map(|(step, path)| {
                    let allowed = step.values_of_input(name).unwrap_or_default();
                    WrongValue::of(path, written, &allowed)
                }));
            }
        }
    }
}

impl<'d> Judging<'d> {
    /// Each step of the machine that goes the way of `record`.
    fn goes(&self, record: &StepRecord<'_>) -> Vec<Recorded<'d>> {
        let Some(machine) = self.machine else {
            return Vec::new();
        };
        let state = |name: &str| machine.states().find(|one| one.name().as_str() == name);
        let (Some(from), Some(to)) = (state(record.state), state(record.next)) else {
            return Vec::new();
        };
        let mut each = Vec::new();
        for step in machine.steps() {
            let events = step.events();
            each.extend(
                events
                    .filter(|event| goes_by(&event.path().to_string(), record.event))
                    .filter_map(|event| Recorded::of(step, event, (from, to))),
            );
        }
        each
    }

    /// The transitions `step` makes the way of `record`.
    fn transitions(&self, step: StepRef<'_>, record: &StepRecord<'_>) -> Vec<usize> {
        (self.spec.transitions.iter().zip(&self.made_by).enumerate())
            .filter(|(_, (one, made_by))| {
                one.from == record.state
                    && one.to == record.next
                    && goes_by(&one.event, record.event)
                    && made_by.contains(&step)
            })
            .map(|(nth, _)| nth)
            .collect()
    }
}
