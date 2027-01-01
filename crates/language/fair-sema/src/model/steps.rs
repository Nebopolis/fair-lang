//! Steps of a design as one uniform handle (a machine transition, a served op
//! with no machine, or a lifespan end step), with their writes, sends, and
//! machine-reaching arrivals.

use std::collections::BTreeSet;

use fair_lang_base::Reported;
use fair_names::symbols::{Group, RuleId, Sym};
use fair_syntax::NodeRef;

use super::Modelled;
use super::flow::{HasFlows as _, UnmadeSend};
use super::handles::{MachineRef, StepRef};
use super::lifespan::EndStep;
use super::lines::{Arrival, Crossing};
use super::lone::Lone;
use super::machine::Home;
use super::place::{Place, Reach};

/// One step of a design that can change state or send items.
#[derive(Clone, Copy, Debug)]
pub enum DesignStep<'m> {
    /// A machine transition.
    Machine(StepRef<'m>),
    /// An op served by rules with no machine.
    Lone(Lone<'m>),
    /// A lifespan end step (clean end or mid-step cut).
    End(EndStep<'m>),
}

/// One `send` call made by a [`DesignStep`] with its machine-reaching arrivals.
#[derive(Clone, Debug)]
pub struct StepSend<'m> {
    /// The AST node of the `send(...)` call.
    pub at: NodeRef,
    /// Whether the send may be skipped at runtime (written in a rule or multi-event step).
    pub conditional: bool,
    /// Arrivals of this send that reach a modelled machine's event.
    pub arrivals: Vec<Arrival<'m>>,
}

impl<'m> DesignStep<'m> {
    /// The model this step belongs to.
    #[must_use]
    pub fn model(&self) -> &'m Modelled {
        match *self {
            DesignStep::Machine(step) => step.machine().model(),
            DesignStep::Lone(lone) => lone.model(),
            DesignStep::End(end) => end.model(),
        }
    }

    /// The machine whose instance this step changes, if any.
    #[must_use]
    pub fn machine(&self) -> Option<MachineRef<'m>> {
        match *self {
            DesignStep::Machine(step) => Some(step.machine()),
            DesignStep::Lone(lone) => lone.member(),
            DesignStep::End(end) => end.cut_machine(),
        }
    }

    /// The `doer` place for this step's root frame.
    #[must_use]
    pub fn doer(&self) -> Place {
        match *self {
            DesignStep::Machine(step) => step.machine().doer(),
            DesignStep::Lone(_) => Place::doer(),
            DesignStep::End(end) => end
                .cut_machine()
                .map_or_else(Place::doer, |machine| machine.doer()),
        }
    }

    /// State rules held before this step.
    #[must_use]
    pub fn before_rules(&self) -> Vec<RuleId> {
        match *self {
            DesignStep::Machine(step) => step.machine().state_rules().collect(),
            DesignStep::Lone(lone) => lone.before().collect(),
            DesignStep::End(end) => end.before().collect(),
        }
    }

    /// The machine of whose many instances `rule` is given before this step of every one.
    #[must_use]
    pub fn given_of_every(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        match *self {
            DesignStep::Machine(step) => step.given_of_every(rule),
            DesignStep::Lone(lone) => lone.given_of_every(rule),
            DesignStep::End(end) => end.given_of_every(rule),
        }
    }

    /// The machine of whose many instances `rule` is given before this step of any one.
    #[must_use]
    pub fn given_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        match *self {
            DesignStep::Machine(step) => step.given_of_any(rule),
            DesignStep::Lone(lone) => lone.given_of_any(rule),
            DesignStep::End(end) => end.given_of_any(rule),
        }
    }

    /// Places reset to arbitrary values of their type at the end of a lifespan step.
    #[must_use]
    pub fn unset_starts(&self) -> Reach {
        let DesignStep::End(end) = *self else {
            return Reach::NOTHING;
        };
        let stated = end.stated();
        if stated.places().is_some_and(BTreeSet::is_empty) {
            return end.starts().clone();
        }
        let left: BTreeSet<Place> = end
            .starts()
            .places()
            .into_iter()
            .flatten()
            .filter(|place| !stated.touches(|one| one.holds(place)))
            .cloned()
            .collect();
        Reach::from_iter(left)
    }

    /// Whether every event this step takes arrives only via an internal send.
    #[must_use]
    pub fn is_sent_only(&self) -> bool {
        matches!(self, DesignStep::Machine(step) if step.is_sent_only())
    }

    /// Whether any event this step takes arrives only via an internal send.
    #[must_use]
    pub fn has_sent_event(&self) -> bool {
        matches!(self, DesignStep::Machine(step) if step.events().any(|ev| step.machine().is_sent_event(ev.id())))
    }

    /// Whether this step writes any place in `reads`.
    #[must_use]
    pub fn writes_any(&self, reads: &Reach) -> bool {
        match *self {
            DesignStep::Machine(step) => step.writes_any(reads),
            DesignStep::Lone(lone) => lone.writes_any(reads),
            DesignStep::End(end) => end.writes_any(reads),
        }
    }

    /// An unmade quantified `send` this step reaches, if any.
    ///
    /// # Errors
    /// A body of the step holds an error.
    pub fn unmade_sends(&self) -> Result<Option<UnmadeSend>, &'m Reported> {
        match *self {
            DesignStep::Machine(step) => step.unmade_sends(),
            DesignStep::Lone(_) | DesignStep::End(_) => Ok(None),
        }
    }

    /// Each `send` call this step makes with its arrivals.
    ///
    /// # Errors
    /// A body of the step holds an error.
    pub fn sends(&self) -> Result<Vec<StepSend<'m>>, &'m Reported> {
        match *self {
            DesignStep::Machine(step) => {
                let multi_event = step.on_events().is_ok_and(|evs| evs.len() > 1);
                let crossings: Vec<_> = step.crossings()?.map(|(c, _)| c).collect();
                Ok(sends_from_crossings(&crossings, multi_event))
            }
            DesignStep::Lone(lone) => Ok(lone
                .send_landings()
                .into_iter()
                .map(|(at, arrivals)| StepSend {
                    at,
                    conditional: true,
                    arrivals,
                })
                .collect()),
            DesignStep::End(end) => Ok(sends_from_crossings(&end.crossings(), false)),
        }
    }

    /// Whether any `send` of this step reaches a machine in `receivers`.
    fn sends_to(&self, receivers: &[MachineRef<'m>]) -> Result<bool, &'m Reported> {
        Ok(self.sends()?.iter().any(|send| {
            send.arrivals
                .iter()
                .any(|a| receivers.iter().any(|&m| a.reaches_event(m)))
        }))
    }
}

fn sends_from_crossings<'m>(crossings: &[Crossing<'m>], multi_event: bool) -> Vec<StepSend<'m>> {
    crossings
        .iter()
        .filter(|c| c.is_send())
        .map(|c| StepSend {
            at: c.sent().at(),
            conditional: multi_event || c.sent().in_rule(),
            arrivals: c.arrivals().collect(),
        })
        .collect()
}

impl Modelled {
    /// Whether `reads` spans more than one home (component or folder), or reaches every place.
    #[must_use]
    pub fn reads_multiple_homes(&self, reads: &Reach) -> bool {
        let Some(places) = reads.places() else {
            return true;
        };
        let symbols = self.signed().names().symbols();
        let mut first: Option<Sym> = None;
        for place in places {
            let home = if let Some(var) = place.root().held() {
                Some(
                    symbols
                        .component_of(var)
                        .map_or_else(|| symbols.module_of(var.symbol()), Sym::from),
                )
            } else if let Some(machine) = place.root().machine_instance() {
                self.flows().home(machine).map(|home| match home {
                    Home::Component(c) => Sym::from(c),
                    Home::Folder(f) => f,
                })
            } else {
                place.root().store().map(|store| {
                    symbols
                        .component_of(store)
                        .map_or_else(|| symbols.module_of(store.symbol()), Sym::from)
                })
            };
            let Some(home) = home else { continue };
            match first {
                None => first = Some(home),
                Some(prev) if prev != home => return true,
                Some(_) => {}
            }
        }
        false
    }

    /// Receiver machines that write `reads` (or transitively send to one that does)
    /// and every non-sent-only [`DesignStep`] that writes `reads`, has an unmade
    /// send, or sends toward one of those receivers.
    ///
    /// # Errors
    /// A body of a step holds an error.
    pub fn settle_steps(
        &self,
        reads: &Reach,
    ) -> Result<(Vec<MachineRef<'_>>, Vec<DesignStep<'_>>), &Reported> {
        let mut receivers: Vec<MachineRef<'_>> = self
            .modelled_machines()
            .filter(|m| m.steps().any(|s| s.writes_any(reads)))
            .collect();
        loop {
            let before = receivers.len();
            for machine in self.modelled_machines() {
                if receivers.contains(&machine) {
                    continue;
                }
                let mut reaches = false;
                for step in machine.steps() {
                    if DesignStep::Machine(step).sends_to(&receivers)? {
                        reaches = true;
                        break;
                    }
                }
                if reaches {
                    receivers.push(machine);
                }
            }
            if receivers.len() == before {
                break;
            }
        }

        let all = self
            .modelled_machines()
            .flat_map(|m| m.steps())
            .filter(|s| s.first_pair().is_some())
            .map(DesignStep::Machine)
            .chain(
                self.lone_steps()
                    .filter(|l| l.is_served_op() && l.op().is_some())
                    .map(DesignStep::Lone),
            )
            .chain(self.lifespan_ends().map(DesignStep::End));

        let mut roots = Vec::new();
        for step in all {
            if step.is_sent_only() {
                continue;
            }
            if step.writes_any(reads)
                || step.unmade_sends()?.is_some()
                || step.sends_to(&receivers)?
            {
                roots.push(step);
            }
        }
        Ok((receivers, roots))
    }
}
