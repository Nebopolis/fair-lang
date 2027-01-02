//! Steps of a design as one uniform handle (a machine transition, a served op
//! with no machine, or a lifespan end step), with their writes, sends, and
//! machine-reaching arrivals.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText};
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
use super::place::{Place, Reach, ReachesAll};
use super::reach::WaitSets;

/// One step of a design that can change state or send items.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

    /// Where the design writes this step.
    #[must_use]
    pub fn at(&self) -> NodeRef {
        match *self {
            DesignStep::Machine(step) => step.at(),
            DesignStep::Lone(lone) => lone.at(),
            DesignStep::End(end) => end.at(),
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
        let mut out = if stated.places().is_some_and(BTreeSet::is_empty) {
            end.starts().clone()
        } else {
            let left: BTreeSet<Place> = end
                .starts()
                .places()
                .into_iter()
                .flatten()
                .filter(|place| !stated.touches(|one| one.holds(place)))
                .cloned()
                .collect();
            Reach::from_iter(left)
        };
        for col in end.kept_collections() {
            out.add(col.place.clone());
        }
        out
    }

    /// Whether every event this step takes arrives only via an internal send.
    #[must_use]
    pub fn is_sent_only(&self, waits: &WaitSets) -> bool {
        match *self {
            DesignStep::Machine(step) => step.is_sent_only(waits),
            DesignStep::End(end) => matches!(
                end.cut(),
                Some((super::lifespan::CutStep::Machine(step), _)) if step.is_sent_only(waits)
            ),
            DesignStep::Lone(_) => false,
        }
    }

    /// Whether any event this step takes arrives only via an internal send.
    #[must_use]
    pub fn has_sent_event(&self, waits: &WaitSets) -> bool {
        matches!(self, DesignStep::Machine(step) if step.events().any(|ev| step.machine().is_sent_event(ev.id(), waits)))
    }

    /// This step in words, citing its machine/op/lifespan.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        match *self {
            DesignStep::Machine(step) => step.said_of_machine(),
            DesignStep::Lone(lone) => lone.said(),
            DesignStep::End(end) => end.said(),
        }
    }

    /// The failure this step rests on, if any.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        match *self {
            DesignStep::Machine(step) => step.failure(),
            DesignStep::Lone(lone) => lone.failure(),
            DesignStep::End(end) => end.failure(),
        }
    }

    /// The places this step reads (guards, calls including their rules' reads,
    /// and its machine's state).
    #[must_use]
    pub fn reads(&self) -> Reach {
        match *self {
            DesignStep::Machine(step) => {
                let model = step.machine().model();
                let mut r = step.reads().raw().clone();
                r.add(step.machine().state().clone());
                let doer = step.machine().doer();
                let ours = (step.machine().declared().sym(), &doer);
                for entry in step.planned_calls().into_iter().flatten() {
                    match entry {
                        Ok((_, call)) => add_call_reads(model, ours, call, &mut r),
                        Err(why) => {
                            r.everything(why);
                        }
                    }
                }
                r
            }
            DesignStep::Lone(lone) => {
                let model = lone.model();
                let mut r = lone.reads().clone();
                let doer = Place::doer();
                for &rule in lone.says() {
                    let Some(opened) = model.bodies().sound(rule) else {
                        continue;
                    };
                    let ours = (opened.terms.owner(), &doer);
                    for call in opened
                        .terms
                        .term(opened.parts.parts.then)
                        .step_effects(model.signed())
                        .0
                    {
                        add_call_reads(model, ours, call, &mut r);
                    }
                }
                r
            }
            DesignStep::End(end) => end.reads(),
        }
    }

    /// The places this step actually writes (for non-root steps running between
    /// a send and its take: machine state only when the transition moves).
    fn between_writes(&self) -> Reach {
        match *self {
            DesignStep::Machine(step) => {
                let mut w = step.writes().raw().clone();
                if step.moves() {
                    w.add(step.machine().state().clone());
                }
                if step.writes_member()
                    && let Some(each) = step.machine().collection()
                {
                    w.add(each.clone());
                }
                w
            }
            DesignStep::Lone(lone) => lone.writes().clone(),
            DesignStep::End(end) => {
                let mut w = end.writes_before().clone();
                w.join(end.starts().clone());
                for col in end.kept_collections() {
                    w.add(col.place.clone());
                }
                w
            }
        }
    }

    /// The places this step writes (calls, its machine's state, or lifespan resets).
    #[must_use]
    pub fn writes(&self) -> Reach {
        match *self {
            DesignStep::Machine(step) => {
                let mut w = step.writes().raw().clone();
                w.add(step.machine().state().clone());
                if step.writes_member()
                    && let Some(each) = step.machine().collection()
                {
                    w.add(each.clone());
                }
                w
            }
            DesignStep::Lone(lone) => lone.writes().clone(),
            DesignStep::End(end) => {
                let mut w = end.writes_before().clone();
                w.join(end.starts().clone());
                for col in end.kept_collections() {
                    w.add(col.place.clone());
                }
                w
            }
        }
    }

    /// If this step and receiver step `recv` can interfere (either writes what the
    /// other reads, or both write a place in common), returns `Some(place)`.
    /// A lifespan end enclosing `recv`'s machine is the end of `recv`'s own run,
    /// not a concurrent step of another side.
    #[must_use]
    pub fn meets_receiver(&self, recv: StepRef<'m>) -> Option<Option<Place>> {
        if let DesignStep::End(end) = *self
            && end.machines().any(|m| m == recv.machine())
        {
            return None;
        }
        let recv_step = DesignStep::Machine(recv);
        let (root_r, root_w) = (self.reads(), self.writes());
        let (recv_r, recv_w) = (recv_step.reads(), recv_step.writes());
        root_w
            .meeting(&recv_r)
            .or_else(|| recv_w.meeting(&root_r))
            .or_else(|| root_w.meeting(&recv_w))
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
                let crossings: Vec<_> = step.all_crossings()?.map(|(c, _)| c).collect();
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
            DesignStep::End(end) => Ok(sends_from_crossings(&end.crossings(), false)
                .into_iter()
                .map(|mut send| {
                    send.arrivals
                        .retain(|a| !end.machines().any(|m| a.reaches_event(m)));
                    send
                })
                .filter(|send| !send.arrivals.is_empty())
                .collect()),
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

fn add_call_reads(
    model: &Modelled,
    ours: (Sym, &Place),
    call: fair_terms::CallRef<'_>,
    out: &mut Reach,
) {
    let (arg_reads, nested, own) = super::effects::named_call(model, ours, call);
    out.join(arg_reads);
    for site in nested.into_iter().chain(own) {
        match model.named_reads(site.callee()) {
            Some(reach) => {
                out.join(site.carry(reach, false));
            }
            None => {
                out.everything(ReachesAll::failed(site.callee().symbol()));
            }
        }
    }
}

/// Partition of a design's steps for deciding one `◇ P` rule.
pub struct SettleSteps<'m> {
    /// Machines that write `P` or transitively send to one that does.
    pub receivers: Vec<MachineRef<'m>>,
    /// Non-sent-only steps that write `P`, have an unmade send, or send toward `receivers`.
    pub roots: Vec<DesignStep<'m>>,
    /// Places written by non-sent-only steps outside `roots` that may run between a send and its take.
    pub between: Reach,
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

    /// State rules touching `reads` (or transitively what they read), each with the
    /// machine of whose many instances it is asked, if any.
    #[must_use]
    pub fn state_rules_for(&self, reads: &Reach) -> Vec<(RuleId, Option<MachineRef<'_>>)> {
        let everywhere = super::every::every_rule(self);
        let mut read = reads.clone();
        super::every::before_rules(&everywhere, &[], &mut read)
            .into_iter()
            .map(|(rule, many)| (rule, many.and_then(|id| self.machine(id)?.ok())))
            .collect()
    }

    /// Receiver machines that write `reads` (or transitively send to one that does),
    /// every non-sent-only [`DesignStep`] that writes `reads`, has an unmade send,
    /// or sends toward those receivers, and the union of places written by all
    /// other non-sent-only steps.
    ///
    /// # Errors
    /// A body of a step holds an error.
    pub fn settle_steps(
        &self,
        reads: &Reach,
        waits: &WaitSets,
    ) -> Result<SettleSteps<'_>, &Reported> {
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
            .map(DesignStep::Machine)
            .chain(
                self.lone_steps()
                    .filter(Lone::is_served_op)
                    .map(DesignStep::Lone),
            )
            .chain(self.lifespan_ends().map(DesignStep::End));

        let mut roots = Vec::new();
        let mut between = Reach::NOTHING;
        for step in all {
            match step {
                DesignStep::Machine(m) if m.is_sent_only(waits) => {
                    if !receivers.contains(&m.machine()) {
                        between.join(step.between_writes());
                    }
                    continue;
                }
                DesignStep::End(_) if step.is_sent_only(waits) => continue,
                _ => {}
            }
            if step.writes_any(reads)
                || step.unmade_sends()?.is_some()
                || step.sends_to(&receivers)?
            {
                roots.push(step);
            } else {
                between.join(step.between_writes());
            }
        }
        Ok(SettleSteps {
            receivers,
            roots,
            between,
        })
    }
}
