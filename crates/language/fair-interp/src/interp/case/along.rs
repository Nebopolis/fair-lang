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
        let mut claims = Vec::new();
        for claim in contract.then().conjuncts() {
            claims.push(match claim.form() {
                Form::Temporal(TemporalOp::Modal(Modal::Always, of)) => Claim::Always(of),
                Form::Temporal(TemporalOp::Modal(Modal::Eventually, of)) => Claim::Eventually(of),
                Form::Temporal(TemporalOp::Time(Timed::Until, of, end)) => Claim::Until(of, end),
                _ => Claim::Now(claim),
            });
        }
        let mut read: Vec<TermRef<'m>> = contract.when().into_iter().collect();
        for claim in &claims {
            match *claim {
                Claim::Now(of) | Claim::Always(of) | Claim::Eventually(of) => read.push(of),
                Claim::Until(of, end) => read.extend([of, end]),
            }
        }
        let mut past = Vec::new();
        for term in read.into_iter().flat_map(TermRef::descendants) {
            match term.form() {
                Form::Temporal(TemporalOp::Modal(Modal::Once, of)) => past.push((term.at(), of)),
                Form::Temporal(_) => return None,
                _ => {}
            }
        }
        past.reverse();
        Some(Along {
            contract,
            claims,
            past,
        })
    }

    /// Each `once` of it, by the node of its term.
    pub(super) fn tracks(&self) -> Rc<[NodeRef]> {
        self.past.iter().map(|(at, _)| *at).collect()
    }

    /// Whether one of its claims is that something holds in the end.
    pub(super) fn waits(&self) -> bool {
        (self.claims.iter()).any(|claim| matches!(claim, Claim::Eventually(_) | Claim::Until(..)))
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
        self.nodes.push(Node {
            came: None,
            start: Vec::new(),
            unsure: false,
            waits: BTreeSet::new(),
            goes_on: false,
        });
        self.nodes.len() - 1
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
        if let Some((from, _, loose)) = by {
            *self.next.entry((from, at)).or_default() |= !loose;
        }
        let Some(node) = self.nodes.get_mut(at) else {
            return;
        };
        if node.came.is_none() && node.start.is_empty() {
            let came = by.map(|(from, step, _)| (from, step));
            (node.came, node.start, node.unsure) = (came, start.to_vec(), unsure);
        }
        node.waits = waits;
    }

    /// Notes that the runs that go on from `at` were not followed.
    pub(super) fn leaves_off(&mut self, at: usize) {
        if let Some(node) = self.nodes.get_mut(at) {
            node.goes_on = true;
        }
    }

    /// The first state from which `claim` is carried on in each state that
    /// follows, however far runs go, by steps that rest on nothing the design
    /// leaves unsaid where these are to be `sure`.
    fn stuck(&self, claim: usize, sure: bool) -> Option<usize> {
        let mut before: Vec<Vec<usize>> = vec![Vec::new(); self.nodes.len()];
        for ((from, to), _) in self.next.iter().filter(|(_, is_sure)| **is_sure || !sure) {
            before[*to].push(*from);
        }
        let ends = |node: &Node| node.goes_on || !node.waits.contains(&claim);
        let mut open: Vec<usize> = (self.nodes.iter().enumerate())
            .filter(|(_, node)| ends(node))
            .map(|(at, _)| at)
            .collect();
        let mut ends = vec![false; self.nodes.len()];
        while let Some(at) = open.pop() {
            if !std::mem::replace(&mut ends[at], true) {
                open.extend(&before[at]);
            }
        }
        ends.iter().position(|ends| !ends)
    }

    /// Whether the run that first reached `at` is sure, with its steps and
    /// what places held at its start.
    fn run_to(&self, at: usize) -> (bool, Vec<Taken>, &[(Atom, EvalValue)]) {
        let (unsure, start) = (self.nodes[at].unsure, &self.nodes[at].start);
        let mut steps = Vec::new();
        let mut at = Some(at);
        while let Some((before, step)) = at.and_then(|at| self.nodes[at].came) {
            steps.push(step);
            at = Some(before);
        }
        steps.reverse();
        (!unsure, steps, start)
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
        let Some(along) = self.along.get().and_then(Option::as_ref) else {
            return Waited::Ends;
        };
        let values = self.values.borrow();
        let waits = (along.claims.iter().enumerate())
            .filter(|(_, claim)| matches!(claim, Claim::Eventually(_) | Claim::Until(..)));
        let mut waited = Waited::Ends;
        for (claim, _) in waits {
            let Some(at) = values.graph.stuck(claim, false) else {
                // Where each way there rests on what the design leaves unsaid,
                // there may be none.
                if values.graph.stuck(claim, true).is_some() {
                    waited = Waited::Unseen;
                }
                continue;
            };
            let (is_sure, steps, start) = values.graph.run_to(at);
            if is_sure && !values.cut.iter().any(|cut| cut.grows()) {
                return Waited::Stuck(self.ran_by(start, &steps, &[]));
            }
            waited = Waited::Unseen;
        }
        waited
    }

    /// Notes what the state the run stands in says of `along`: that it is
    /// broken there, where it is.
    pub(super) fn watches(
        &self,
        along: &Along<'m>,
        machines: &[(usize, MachineRef<'m>)],
    ) -> Result<(), Said> {
        for (at, of) in &along.past {
            let known = self.running(|run| run.kept.carried.past.contains(at));
            if !known && self.holds_there(along, *of, None)? {
                self.running(|run| run.kept.carried.past.push(*at));
            }
        }
        if !along.contract.names_steps() {
            let is_on = match along.contract.when() {
                Some(when) => self.holds_there(along, when, None)?,
                None => true,
            };
            if is_on {
                self.running(|run| {
                    run.kept.carried.met = true;
                    run.kept.carried.owes.extend(0..along.claims.len());
                });
            }
        }
        let owes = self.running(|run| run.kept.carried.owes.clone());
        for nth in owes {
            let is_kept = match along.claims[nth] {
                Claim::Always(of) => {
                    self.holds_there(along, of, Some(machines))?;
                    false
                }
                Claim::Now(of) => {
                    self.holds_there(along, of, Some(machines))?;
                    true
                }
                Claim::Eventually(of) => self.holds_there(along, of, None)?,
                Claim::Until(of, end) => {
                    let is_kept = self.holds_there(along, end, None)?;
                    if !is_kept {
                        self.holds_there(along, of, Some(machines))?;
                    }
                    is_kept
                }
            };
            if is_kept {
                self.running(|run| run.kept.carried.owes.remove(&nth));
            }
        }
        Ok(())
    }

    /// Whether `term` of `along` holds in the state the run stands in, whose
    /// steps `asked` take, where it is asked to: false breaks the rule.
    fn holds_there(
        &self,
        along: &Along<'m>,
        term: TermRef<'m>,
        asked: Option<&[(usize, MachineRef<'m>)]>,
    ) -> Result<bool, Said> {
        let (mut s, mut w) = self.standing();
        s.recording = asked.is_some();
        let holds = s.state_term(along.contract, term, &mut w);
        let Some(machines) = asked else {
            return match self.by_given(holds, w.given_holds()) {
                _ if self.refused() => Err(Said::Refused),
                Ok(holds) => Ok(holds),
                Err(why) => Err(self.no_answer(why)),
            };
        };
        match self.concluded(holds, (true, w.given_holds()), Trusted::All) {
            Said::Held => Ok(true),
            Said::Broke => {
                let read = Self::read_of(&mut s);
                Err(self.broke(None, machines, read))
            }
            said @ (Said::Refused | Said::Unread) => Err(said),
        }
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
        let now = along.claims.iter().filter_map(|claim| match claim {
            Claim::Now(of) => Some(*of),
            _ => None,
        });
        let now: Vec<_> = now.collect();
        s.recording = true;
        let (is_on, holds) = s.occasion(along.contract, &now, w);
        s.recording = false;
        s.give_laws(w);
        let is_on = self.by_given(is_on, w.given_holds());
        if self.refused() {
            return Err(Said::Refused);
        }
        if !is_on.map_err(|why| self.no_answer(why))? {
            return Ok(());
        }
        match self.concluded(holds, (true, w.given_holds()), Trusted::All) {
            Said::Held => {}
            Said::Broke => {
                let read = Self::read_of(s);
                return Err(self.broke(None, machines, read));
            }
            said @ (Said::Refused | Said::Unread) => return Err(said),
        }
        let later = (along.claims.iter().enumerate())
            .filter(|(_, claim)| !matches!(claim, Claim::Now(_)))
            .map(|(nth, _)| nth);
        self.running(|run| {
            run.kept.carried.met = true;
            run.kept.carried.owes.extend(later);
        });
        Ok(())
    }
}
