//! Runs of a machine, as a record of them says them, that together take each
//! of its transitions a run is found to take. A run goes on from where one
//! before it came to, or starts, by what the solver gives a step there. The
//! search over small values is asked only for a step no such run takes.

use std::collections::{BTreeMap, BTreeSet};

use fair_interp::interp::case::Walked;
use fair_interp::interp::recorded::{Around, Filled, Recorded, Written};
use fair_sema::model::handles::{State, StepRef};

use super::{Judge, Judging};
use crate::MachineTransition;

/// What the fields of the record of a machine's state hold.
type Fields = BTreeMap<String, Written<'static>>;

/// One step of a [`RunFound`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RunStep {
    /// The transition it takes, by its place among its machine's.
    pub transition: usize,
    /// What it leaves in each field of the record of the machine's state.
    pub fields: Fields,
    /// What it takes in, each by its path.
    pub inputs: BTreeMap<String, Written<'static>>,
}

/// A run of a machine from a start.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RunFound {
    /// The state it starts in.
    pub start: String,
    /// What each field of the record of the machine's state holds there.
    pub fields: Fields,
    /// Each step it takes.
    pub steps: Vec<RunStep>,
}

/// Runs of a machine.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Runs {
    /// Each run, none of which is how another begins.
    pub found: Vec<RunFound>,
    /// Each transition no run is found to take, by its place among the
    /// machine's.
    pub untaken: Vec<usize>,
}

impl RunFound {
    /// What the fields hold where it ends.
    fn last(&self) -> &Fields {
        self.steps.last().map_or(&self.fields, |step| &step.fields)
    }

    /// `run`, or a new one, with the step that takes the transition `at` out
    /// of the state `from` as `filled` says it.
    fn with(run: Option<RunFound>, (from, at): (&str, usize), filled: Filled) -> RunFound {
        let mut run = run.unwrap_or_else(|| RunFound {
            start: from.to_owned(),
            fields: filled.before,
            steps: Vec::new(),
        });
        run.steps.push(RunStep {
            transition: at,
            fields: filled.after,
            inputs: filled.inputs,
        });
        run
    }

    /// Whether it is how `other` begins.
    fn begins(&self, other: &RunFound) -> bool {
        (&self.start, &self.fields) == (&other.start, &other.fields)
            && other.steps.starts_with(&self.steps)
    }
}

impl<'d> Judge<'d> {
    /// Runs of the `nth` machine that together take each of its transitions
    /// that a run is found to take.
    #[must_use]
    pub fn runs(&self, nth: usize) -> Runs {
        let Some(one) = self.machines.get(nth) else {
            return Runs::default();
        };
        let mut all = Gathering {
            judge: self,
            one,
            found: Vec::new(),
            taken: BTreeSet::new(),
            stood: Vec::new(),
            tried: vec![None; one.spec.transitions.len()],
            searched: BTreeSet::new(),
        };
        while all.goes_on() || all.searches() {}
        Runs {
            untaken: all.left().collect(),
            found: all.found,
        }
    }

    /// All that a record can say of `step` where it goes `way` on `event`, with
    /// what is `known` of the fields before and after it.
    fn filled(
        &self,
        (step, event): (StepRef<'d>, &str),
        way: (State<'d>, State<'d>),
        known: (&Fields, &Fields),
    ) -> Option<Filled> {
        let mut each = step.events();
        let event = each.find(|one| one.path().to_string() == event)?;
        let mut of = Recorded::of(step, event, way)?;
        for (when, fields) in [(Around::Before, known.0), (Around::After, known.1)] {
            for (name, value) in fields {
                of.held(when, name, value).ok()?;
            }
        }
        self.prover.filled(&of)
    }
}

/// The runs of one machine found so far.
struct Gathering<'j, 'd> {
    judge: &'j Judge<'d>,
    one: &'j Judging<'d>,
    found: Vec<RunFound>,
    /// Each transition they take.
    taken: BTreeSet<usize>,
    /// Each place they came to, by its state, with a run that ends there.
    stood: Vec<(String, RunFound)>,
    /// How many of those places each transition was asked from, none where it was
    /// not asked from a start yet.
    tried: Vec<Option<usize>>,
    /// Each step whose runs were searched.
    searched: BTreeSet<StepRef<'d>>,
}

impl<'j, 'd> Gathering<'j, 'd> {
    fn transition(&self, at: usize) -> &'j MachineTransition {
        &self.one.spec.transitions[at]
    }

    /// Each transition no run takes yet.
    fn left(&self) -> impl Iterator<Item = usize> + use<'_, 'j, 'd> {
        (0..self.tried.len()).filter(|at| !self.taken.contains(at))
    }

    /// Adds a run for each transition that is taken from a place they came to,
    /// or from a start: whether there is one.
    fn goes_on(&mut self) -> bool {
        let mut has_new = false;
        for at in 0..self.tried.len() {
            if self.taken.contains(&at) {
                continue;
            }
            let from = &self.transition(at).from;
            let new = self.stood.iter().skip(self.tried[at].unwrap_or(0));
            let new = new.filter(|(state, _)| state == from).map(|(_, run)| run);
            let mut found = new
                .map(|run| self.takes(Some(run), at))
                .find(Option::is_some);
            if found.is_none() && self.tried[at].is_none() && self.one.spec.initial.contains(from) {
                found = Some(self.takes(None, at));
            }
            self.tried[at] = Some(self.stood.len());
            if let Some(run) = found.flatten() {
                self.add(run);
                has_new = true;
            }
        }
        has_new
    }

    /// Adds the first run the search over small values finds of a step that
    /// makes a transition none takes: whether it finds one.
    fn searches(&mut self) -> bool {
        let left: Vec<usize> = self.left().collect();
        for step in left.into_iter().flat_map(|at| &self.one.made_by[at]) {
            if self.searched.insert(*step)
                && let Some(run) = self.search(*step)
            {
                self.add(run);
                return true;
            }
        }
        false
    }

    /// `run`, or a start, with the transition `at` taken where it ends: none
    /// where it is not taken there.
    fn takes(&self, run: Option<&RunFound>, at: usize) -> Option<RunFound> {
        let transition = self.transition(at);
        let none = Fields::new();
        let known = (run.map_or(&none, RunFound::last), &none);
        let filled = self.one.made_by[at].iter().find_map(|step| {
            let state = |name: &str| {
                let mut each = step.machine().states();
                each.find(|one| one.name().as_str() == name)
            };
            let way = (state(&transition.from)?, state(&transition.to)?);
            (self.judge).filled((*step, &transition.event), way, known)
        })?;
        Some(RunFound::with(run.cloned(), (&transition.from, at), filled))
    }

    /// A run that ends by taking `step`.
    fn search(&self, step: StepRef<'d>) -> Option<RunFound> {
        let mut run: Option<RunFound> = None;
        for Walked {
            step,
            before,
            after,
        } in self.judge.prover.run_taking(step)?
        {
            let (from, to) = (before.state.name(), after.state.name());
            // What the run read there, over what the steps before it left.
            let mut held = run
                .as_ref()
                .map_or_else(Fields::new, |run| run.last().clone());
            held.extend(before.fields);
            let mut goes = (0..self.tried.len()).filter(|at| {
                let transition = self.transition(*at);
                transition.from == from.as_str()
                    && transition.to == to.as_str()
                    && self.one.made_by[*at].contains(&step)
            });
            let (at, filled) = goes.find_map(|at| {
                let taken = (step, self.transition(at).event.as_str());
                let way = (before.state, after.state);
                Some((at, self.judge.filled(taken, way, (&held, &after.fields))?))
            })?;
            run = Some(RunFound::with(run, (from.as_str(), at), filled));
        }
        run
    }

    /// Adds `run`, with each place it came to, in place of each run it goes on
    /// from.
    fn add(&mut self, run: RunFound) {
        for cut in 0..=run.steps.len() {
            let part = RunFound {
                steps: run.steps[..cut].to_vec(),
                ..run.clone()
            };
            let state = match part.steps.last() {
                Some(step) => &self.transition(step.transition).to,
                None => &part.start,
            };
            let is_same =
                |(one, had): &(String, RunFound)| one == state && had.last() == part.last();
            if !self.stood.iter().any(is_same) {
                self.stood.push((state.clone(), part));
            }
        }
        (self.taken).extend(run.steps.iter().map(|step| step.transition));
        self.found.retain(|had| !had.begins(&run));
        self.found.push(run);
    }
}
