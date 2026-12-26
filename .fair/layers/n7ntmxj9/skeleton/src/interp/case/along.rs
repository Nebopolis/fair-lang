//! What a rule that reads a run beyond one step asks along it: `□`, `◇`,
//! `until` and `once` of what holds in its states. From where its occasion
//! holds, `□ P` and `P until Q` are carried from state to state until one
//! breaks them or `Q` holds. `◇ P` is carried until `P` holds, and breaks
//! where no state that runs go on to from there has it.

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use fair_sema::model::handles::MachineRef;
use fair_sema::term::Contract;
use fair_syntax::NodeRef;
use fair_terms::{Form, Modal, TemporalOp, TermRef, Timed};
use fair_value::EvalValue;

use super::run::{Ran, Taken};
use super::{Cases, Said};
use crate::eval::Evaluator;
use crate::interp::atom::Atom;
use crate::interp::session::Trusted;

/// One thing a rule states where its occasion holds.
#[derive(Clone, Copy, Debug)]
pub(super) enum Claim<'m> {
    /// This holds there.
    Now(TermRef<'m>),
    /// `□ P`.
    Always(TermRef<'m>),
    /// `◇ P`.
    Eventually(TermRef<'m>),
    /// `P until Q`.
    Until(TermRef<'m>, TermRef<'m>),
}

/// A rule that reads a run beyond one step.
#[derive(Debug)]
pub(super) struct Along<'m> {
    pub(super) contract: Contract<'m>,
    pub(super) claims: Vec<Claim<'m>>,
    /// What each `once` of it reads, by the node of its term, one within
    /// another first.
    past: Vec<(NodeRef, TermRef<'m>)>,
}

impl<'m> Along<'m> {
    /// What `contract` asks along a run: none where an operator over the
    /// states to come stands within another term.
    pub(super) fn of(contract: Contract<'m>) -> Option<Along<'m>> {
        todo!()
    }

    /// Each `once` of it, by the node of its term.
    pub(super) fn tracks(&self) -> Rc<[NodeRef]> {
        todo!()
    }

    /// Whether one of its claims is that something holds in the end.
    pub(super) fn waits(&self) -> bool {
        todo!()
    }
}

/// What a run carries of such a rule from one state to the next.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct Carried {
    /// The node of each `once` whose condition held in a state so far.
    pub(super) past: Vec<NodeRef>,
    /// The place of each claim that is still to be kept.
    pub(super) owes: BTreeSet<usize>,
    /// Whether its occasion held.
    pub(super) met: bool,
}

/// The states runs reached, and which follows which.
#[derive(Default)]
pub(super) struct Graph {
    nodes: Vec<Node>,
    /// Whether some step from the one to the other rests on nothing the design
    /// leaves unsaid.
    next: HashMap<(usize, usize), bool>,
}

/// One state runs reached.
struct Node {
    /// The state before it in the first run to reach it, with the step taken.
    came: Option<(usize, Taken)>,
    /// What each place held at the start of that run.
    start: Vec<(Atom, EvalValue)>,
    /// Whether that run rests on what the design does not say.
    unsure: bool,
    /// The claims carried there that something holds in the end.
    waits: BTreeSet<usize>,
    /// Whether runs go on from there that were not followed.
    goes_on: bool,
}

impl Graph {
    /// Notes a state, reached for the first time, and gives its place.
    pub(super) fn adds(&mut self) -> usize {
        todo!()
    }

    /// Notes that a run that stands in `at` came there by `by`, from a start
    /// where places held `start`, and carries `waits`.
    pub(super) fn stands(
        &mut self,
        at: usize,
        by: Option<(usize, Taken, bool)>,
        (start, unsure): (&[(Atom, EvalValue)], bool),
        waits: BTreeSet<usize>,
    ) {
        todo!()
    }

    /// Notes that the runs that go on from `at` were not followed.
    pub(super) fn leaves_off(&mut self, at: usize) {
        todo!()
    }

    /// The first state from which `claim` is carried on in each state that
    /// follows, however far runs go, by steps that rest on nothing the design
    /// leaves unsaid where these are to be `sure`.
    fn stuck(&self, claim: usize, sure: bool) -> Option<usize> {
        todo!()
    }

    /// Whether the run that first reached `at` is sure, with its steps and
    /// what places held at its start.
    fn run_to(&self, at: usize) -> (bool, Vec<Taken>, &[(Atom, EvalValue)]) {
        todo!()
    }
}

/// How a claim that something holds in the end stands once every run was
/// followed.
pub enum Waited<'m> {
    /// Each run that carries it can go on to where it holds.
    Ends,
    /// This run goes on to no such state.
    Stuck(Ran<'m>),
    /// A run is not seen to, among the values of the size.
    Unseen,
}

impl<'m> Cases<'_, 'm> {
    /// How each claim that something holds in the end stands, once the last
    /// case of the size was asked.
    #[must_use]
    pub fn waited(&self) -> Waited<'m> {
        todo!()
    }

    /// Notes what the state the run stands in says of `along`: that it is
    /// broken there, where it is.
    pub(super) fn watches(
        &self,
        along: &Along<'m>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<(), Said> {
        todo!()
    }

    /// Whether `term` of `along` holds in the state the run stands in, whose
    /// steps `asked` take, where it is asked to: false breaks the rule.
    fn holds_there(
        &self,
        along: &Along<'m>,
        term: TermRef<'m>,
        asked: Option<&[(usize, MachineRef<'m>)]>,
    ) -> Result<bool, Said> {
        todo!()
    }

    /// Notes what `step`, given to `s`, says of `along`, whose occasion names
    /// steps.
    pub(super) fn crosses<H: fair_sema::model::handles::Stepping<'m>>(
        &self,
        along: &Along<'m>,
        (s, w): (
            &mut super::run::OverStep<'m, H>,
            &mut Evaluator<'m, super::run::InRun<'m>>,
        ),
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<(), Said> {
        todo!()
    }
}
