//! The data flow of a layer: each flow with what it carries from one
//! component to another, each component with its machines, each op with
//! who serves it, and each `send` and op call with the components whose
//! steps make it. It is built once from the elaborated bodies, the flow
//! lines and the machine models. The questions other checks ask of it
//! are methods of [`HasFlows`].

use std::collections::{BTreeMap, BTreeSet};

use crate::HasTypes;
use crate::elaborated::{Elaborated, HasTerms};
use crate::flow::{FlowItem, FlowLineId};
use crate::form::stands::RuleStands;
use crate::form::{BodyKey, RuleParts, StepLine};
use crate::model::StageGround;
use fair_base::{Cited, CitedText, Is, Name};
use fair_core_ids::{LayerEntries, Layered};
use fair_lang_base::{Arena, Diagnosed, Id, Reported};
use fair_lang_derive::Layers;
use fair_names::symbols::{
    AnswerId, ComponentId, Doer, EffectId, Group, Holder, MachineId, OpId, RecordId, RuleId, Sym,
    Symbols, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{CallRef, Callee, Provided, StepMade, TermRef};
use fair_types::OpSig;
use fair_types::ways::MayBe;

use super::HasMachines;
use super::applied::Applied;
use super::effects::Effects;
use super::machine::{Event, Home, MachineModels, StepId, Within};
use super::reach::{Reached, Reaching};
use crate::flow::{Extent, FlowLine};
use crate::form::StepOn;

/// A component as the flows read it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Component {
    /// Whether it is the outside.
    pub side: Side,
    /// The folder it is declared in.
    pub(crate) folder: Sym,
    /// The machines whose steps are its.
    pub machines: Vec<MachineId>,
}

/// The id of a send or an op call among its layer's.
pub(super) type SentId = Id<Sent>;

/// A `send` call written under a quantifier over a collection: read and not
/// made per member.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct UnmadeSend {
    arg: Option<Name>,
    collection: Option<(Name, bool)>,
}

impl UnmadeSend {
    /// Records an unmade quantified `send` with its argument and enclosing
    /// collection, read from their written names.
    #[must_use]
    pub fn of(
        arg: Option<TermRef<'_>>,
        collection: Option<TermRef<'_>>,
        symbols: &Symbols,
    ) -> UnmadeSend {
        UnmadeSend {
            arg: arg
                .and_then(|t| t.written_name(symbols))
                .map(|(name, _)| name),
            collection: collection.and_then(|t| t.written_name(symbols)),
        }
    }

    /// Why a rule resting on this write is undecided, naming the call and
    /// pointing to `send(<collection>)`.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let call = match &self.arg {
            Some(arg) => format!("`send({arg})`"),
            None => "`send`".to_owned(),
        };
        let mut out = CitedText::new()
            .text("the call ")
            .text(&call)
            .text(" under a quantifier is read and not made per member");
        if let Some((coll, primed)) = &self.collection {
            let prime = if *primed { "'" } else { "" };
            out = out
                .text("; write `send(")
                .text(coll.as_str())
                .text(prime)
                .text(")` to send each member");
        } else {
            out = out.text("; pass the collection directly to `send` to send each member");
        }
        out
    }
}

/// One entry of the `do` lists of a transition's cases.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct DoEntry {
    /// The case, by its place among the transition's cases.
    pub(crate) case: u32,
    /// The entry, by its place in the case's list.
    pub(crate) call: u32,
}

/// A `send` or a call of an op, with every home whose steps make it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Sent {
    /// The call's term.
    pub at: NodeRef,
    /// What it makes.
    pub makes: Makes,
    /// The body it is written in: a transition's, a rule's or an effect's.
    pub(crate) made_in: BodyKey,
    /// Whether a step makes it: a call a rule only reads is written, not made.
    pub(crate) made: bool,
    /// Set when a `send` is unmade because it sits under a quantifier over a
    /// collection rather than a written set or finite type.
    pub(crate) unmade_send: Option<UnmadeSend>,
    /// The error of a send's value that does not read.
    pub(crate) unread: Option<Reported>,
    /// The entry of its transition's `do` lists it is written in; none where every case
    /// reads it, and in a rule's or an effect's body.
    pub(crate) entry: Option<DoEntry>,
    /// Where it arrives, from each home whose body writes it.
    pub(crate) landings: Vec<Landing>,
    /// Each home whose body writes it, and whose steps make it where `made` holds: the
    /// machine's or the rule's, or each that reaches the effect that writes it. None for a call
    /// no step reaches.
    pub(crate) from: BTreeSet<Home>,
}

/// Where a send or an op call arrives from one home that makes it: the flow line it crosses,
/// the receiver, the item it brings and the steps of the receiver's machines that take it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Landing {
    /// The home whose step makes it.
    pub(crate) from: Home,
    /// The flow line it crosses, none for a send within its folder.
    pub(crate) line: Option<FlowLineId>,
    /// The receiver.
    pub(crate) to: Home,
    /// What it brings.
    pub(crate) item: FlowItem,
    /// The steps of the machines of the receiver that take it.
    pub(crate) takers: Box<[(MachineId, StepId)]>,
}

/// Whether the system's component `to`, with its `machines`, takes an item.
pub(super) struct TakenIn<'f> {
    pub(super) flows: &'f DataFlow,
    pub(super) to: ComponentId,
    pub(super) machines: &'f [MachineId],
}

impl TakenIn<'_> {
    /// Whether the component takes `item`.
    pub(super) fn takes(&self, item: FlowItem) -> Takes {
        match item {
            // Its steps serve an op.
            FlowItem::Op(op) => {
                let at = Home::Component(self.to);
                let served = self.flows.servers(op).any(|server| server.serves_at(at));
                if served { Takes::YES } else { Takes::NO }
            }
            // A machine of it takes an event its events hold.
            FlowItem::Event(event) => {
                let mut answer = Takes::NO;
                for machine in self.machines {
                    match self.flows.events(*machine) {
                        Ok(events) if events.contains(&event) => return Takes::YES,
                        Ok(_) => {}
                        Err(_) => answer = Takes::UNREAD,
                    }
                }
                answer
            }
            // Data is taken as it is.
            FlowItem::Data(_) => Takes::YES,
        }
    }
}

/// A layer that has the data flow between its components, and the
/// questions other checks ask of it.
pub(crate) trait HasFlows: HasMachines {
    /// The data flow.
    fn flows(&self) -> &DataFlow;
}

/// The data flow of std and of a design: a design's layer over std's.
/// Only the stage that models a layer makes it.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
pub(crate) struct DataFlow(Layered<FlowTable>);

/// The data flow of one layer's own components, machines and steps.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct FlowTable {
    sent: Arena<Sent>,
    components: BTreeMap<ComponentId, Component>,
    homes: BTreeMap<MachineId, Home>,
    events: BTreeMap<MachineId, Result<Box<[VariantId]>, Reported>>,
    servers: BTreeMap<OpId, BTreeSet<Server>>,
    timed: BTreeSet<VariantId>,
    observed: BTreeSet<VariantId>,
    /// The sends and op calls written in each body.
    written: BTreeMap<BodyKey, Vec<SentId>>,
    /// The steps of the own layer's machines that take each item.
    taken: BTreeMap<FlowItem, Vec<(MachineId, StepId)>>,
    /// The sends of each item, by the home whose steps make them.
    senders: BTreeMap<FlowItem, BTreeMap<Home, Vec<SentId>>>,
    /// The sends and calls each writing definition makes that no rule of its op names.
    unnamed: BTreeMap<AnswerId, Vec<NodeRef>>,
    /// The bodies the steps of some home reach through their calls.
    reached: BTreeSet<BodyKey>,
}

impl LayerEntries for FlowTable {
    fn after(below: &FlowTable) -> FlowTable {
        FlowTable {
            sent: Arena::after(below.sent.next()),
            ..FlowTable::default()
        }
    }
}

impl DataFlow {
    /// Each send and op call written in the own layer, with its id, whether a step makes it
    /// or only reads it.
    pub(crate) fn sent(&self) -> impl Iterator<Item = (SentId, &Sent)> {
        let sent = &self.0.own().sent;
        sent.ids().map(|id| (id, sent.get(id)))
    }

    /// The sends and op calls written in the body `body` of the own layer.
    pub(crate) fn written(&self, body: BodyKey) -> impl Iterator<Item = (SentId, &Sent)> {
        let own = self.0.own();
        let rows = own.written.get(&body).into_iter().flatten();
        rows.map(|id| (*id, own.sent.get(*id)))
    }

    /// The node of each send and call of an op a flow carries that the writing definition
    /// `answer` of the own layer makes, at any depth, and that no rule of its op names.
    pub(crate) fn unnamed(&self, answer: AnswerId) -> impl Iterator<Item = NodeRef> + '_ {
        (self.0.own().unnamed.get(&answer).into_iter())
            .flatten()
            .copied()
    }

    /// Whether a step of some home of the own layer reaches the body `body` through its calls.
    pub(crate) fn is_reached(&self, body: BodyKey) -> bool {
        self.0.own().reached.contains(&body)
    }

    /// The sends of `item` that a step of `home` makes.
    pub(crate) fn sent_by(
        &self,
        item: FlowItem,
        home: Home,
    ) -> impl Iterator<Item = (SentId, &Sent)> {
        let own = self.0.own();
        let rows = own.senders.get(&item).and_then(|homes| homes.get(&home));
        rows.into_iter()
            .flatten()
            .map(|id| (*id, own.sent.get(*id)))
    }

    /// The steps of the machines of any layer that take `item`.
    pub(crate) fn takers(&self, item: FlowItem) -> impl Iterator<Item = (MachineId, StepId)> + '_ {
        let each = (self.0.layers()).filter_map(move |layer| layer.taken.get(&item));
        each.flatten().copied()
    }

    /// The component `id`, of any layer.
    #[must_use]
    pub(crate) fn component(&self, id: ComponentId) -> Option<&Component> {
        self.0.layers().find_map(|layer| layer.components.get(&id))
    }

    /// Whether `event` is taken by a machine of the own layer that is of a folder.
    #[must_use]
    pub(crate) fn folder_event(&self, event: VariantId) -> bool {
        self.0.own().homes.iter().any(|(machine, home)| {
            let events = self.events(*machine).unwrap_or_default();
            home.folder().is_some() && events.contains(&event)
        })
    }

    /// The home of the machine `machine`, of any layer.
    #[must_use]
    pub(crate) fn home(&self, machine: MachineId) -> Option<Home> {
        self.0
            .layers()
            .find_map(|layer| layer.homes.get(&machine))
            .copied()
    }

    /// The variants of the events a machine takes, as the machine models
    /// read them, or the error that they have no sort.
    ///
    /// # Errors
    /// The machine's events have no sort.
    pub(crate) fn events(&self, machine: MachineId) -> Result<&[VariantId], &Reported> {
        match self.0.layers().find_map(|layer| layer.events.get(&machine)) {
            Some(Ok(events)) => Ok(events),
            Some(Err(why)) => Err(why),
            None => Ok(&[]),
        }
    }

    /// Who serves `op`.
    fn servers(&self, op: OpId) -> impl Iterator<Item = Server> + '_ {
        let servers = self.0.layers().find_map(|layer| layer.servers.get(&op));
        servers.into_iter().flatten().copied()
    }

    /// Whether any machine or rule serves `op`.
    #[must_use]
    pub(crate) fn has_server(&self, op: OpId) -> bool {
        self.servers(op).next().is_some()
    }

    /// Whether its own component's timer raises `event`.
    #[must_use]
    pub(crate) fn timed(&self, event: VariantId) -> bool {
        self.0.layers().any(|layer| layer.timed.contains(&event))
    }

    /// Whether `event` is the world's to raise: it carries `observed`.
    #[must_use]
    pub(crate) fn observed(&self, event: VariantId) -> bool {
        self.0.layers().any(|layer| layer.observed.contains(&event))
    }

    /// Whether a machine or a rule of `component` serves `op`.
    #[must_use]
    pub(crate) fn served_in(&self, op: OpId, component: ComponentId) -> bool {
        (self.servers(op)).any(|server| server.home().and_then(Home::component) == Some(component))
    }

    /// Each component whose machines or rules serve `op`.
    pub(crate) fn serving_components(&self, op: OpId) -> impl Iterator<Item = ComponentId> + '_ {
        self.servers(op)
            .filter_map(|server| server.home().and_then(Home::component))
    }

    /// The flow of the layer `typed`, whose nodes carry `applied` and
    /// whose machines `machines` models, over the flow of what `base`
    /// stands on.
    pub(crate) fn of(
        typed: &Elaborated,
        applied: &Applied,
        effects: &Effects,
        machines: &MachineModels,
        base: &StageGround,
    ) -> DataFlow {
        let mut layers = DataFlow::start(base, |std| std.flows());
        let flow = layers.0.own_mut();
        let (symbols, vocab) = (typed.signed().names().symbols(), typed.vocab());
        let marked = |of: Sym, record: Option<RecordId>| {
            record.is_some_and(|record| applied.carries(Holder::Decl(of), record))
        };
        for (machine, events) in machines.events() {
            flow.homes.insert(machine, home(typed, machine));
            let events = events.map(|sort| sort.map_or_else(Box::default, |s| s.values().into()));
            flow.events.insert(machine, events.map_err(Clone::clone));
        }
        for id in symbols.ids() {
            let Some(component) = ComponentId::of(id) else {
                continue;
            };
            let side = if marked(id, vocab.outside) {
                Side::Outside
            } else {
                Side::System
            };
            let home = Home::Component(component);
            let machines = flow.homes.iter().filter(|(_, at)| **at == home);
            let row = Component {
                side,
                folder: symbols.module_of(id),
                machines: machines.map(|(machine, _)| *machine).collect(),
            };
            flow.components.insert(component, row);
        }
        for event in flow.events.values().flatten().flatten() {
            if marked(event.symbol(), vocab.timer) {
                flow.timed.insert(*event);
            }
            if marked(event.symbol(), vocab.observed) {
                flow.observed.insert(*event);
            }
        }
        flow.taken(machines);
        flow.steps(typed, applied, effects);
        let landed = layers.landings(typed);
        layers.0.own_mut().land(landed);
        layers
    }

    /// Where each send and op call of the own layer arrives, from each home that makes it.
    fn landings(&self, typed: &Elaborated) -> Vec<(SentId, Vec<Landing>)> {
        let mut landed = Vec::new();
        for (id, sent) in self.sent() {
            let mut landings = Vec::new();
            for from in &sent.from {
                self.lands(typed, sent, *from, &mut landings);
            }
            landed.push((id, landings));
        }
        landed
    }

    /// Where `sent` arrives from `from`: over each flow line out of its component that carries
    /// the op or an item of it, and between the machines of one folder.
    fn lands(&self, typed: &Elaborated, sent: &Sent, from: Home, out: &mut Vec<Landing>) {
        let landing = |line, to, item| Landing {
            from,
            line,
            to,
            item,
            takers: self.takers_at(to, item),
        };
        let lines = typed.flow_lines().iter();
        let leaving = lines.filter(|(_, line)| Home::Component(line.from) == from);
        for (id, line) in leaving {
            let to = Home::Component(line.to);
            if let Some(op) = sent.makes.call().map(FlowItem::Op)
                && self.line_carries(line, op)
            {
                out.push(landing(Some(id), to, op));
            }
            for item in sent.makes.items().iter().copied() {
                if line.may_carry(item) {
                    out.push(landing(Some(id), to, item));
                }
            }
        }
        // A send between the machines of one folder crosses no line.
        let within = sent.makes.items().iter().copied();
        for item in within.filter(|item| matches!(item, FlowItem::Event(_))) {
            if from.folder().is_some() && !self.takers_at(from, item).is_empty() {
                out.push(landing(None, from, item));
            }
        }
    }

    /// Whether a call over `line` may be of `op`: it names it, or carries more and its receiver
    /// serves it.
    pub(crate) fn line_carries(&self, line: &FlowLine, op: FlowItem) -> bool {
        let more = matches!(line.extent, Extent::More);
        line.states(op) || (more && self.takes(line.to, op).taken())
    }

    /// Whether the component `to` takes `item`, which a flow carries to it: the outside takes
    /// all, a machine of it takes an event its events hold, its steps serve an op, and data is
    /// taken as it is.
    pub(crate) fn takes(&self, to: ComponentId, item: FlowItem) -> Takes {
        let Some(component) = self.component(to) else {
            return Takes::NO;
        };
        if component.side.is_outside() {
            return Takes::YES;
        }
        let machines = &component.machines;
        TakenIn {
            flows: self,
            to,
            machines,
        }
        .takes(item)
    }

    /// The steps of the machines of `to` that take `item`.
    fn takers_at(&self, to: Home, item: FlowItem) -> Box<[(MachineId, StepId)]> {
        let there = self
            .takers(item)
            .filter(|(machine, _)| self.home(*machine) == Some(to));
        there.collect()
    }
}

impl FlowTable {
    /// Reads who serves each op, and each send and op call with the homes
    /// whose steps make it.
    fn steps(&mut self, typed: &Elaborated, applied: &Applied, effects: &Effects) {
        let bodies = typed.bodies();
        let mut made: Vec<BodyCalls<'_>> = Vec::new();
        // Every form in one pass, so the sends keep the order their bodies are elaborated in.
        for (key, viewed) in bodies.each::<BodyKey>() {
            let owner = viewed.built().owner();
            let Some(makers) = self.makers(typed, owner, key) else {
                continue;
            };
            let (built, signed) = (viewed.built(), typed.signed());
            let calls = match key {
                BodyKey::Transition(line) => calls_of_line(typed, line),
                BodyKey::Rule(rule) => calls_of_rule(typed, effects, rule),
                _ => None,
            };
            let calls = calls.unwrap_or_else(|| {
                // An effect's body, and a definition's frame, is its `do` list, read as a
                // transition's is.
                let is_list = matches!(key, BodyKey::Effect(_) | BodyKey::Frame(_));
                let calls = (built.roots()).flat_map(|root| {
                    if is_list {
                        root.calls_in_do(signed)
                    } else {
                        root.calls_made(signed)
                    }
                });
                calls
                    .map(|(call, made, quant)| Written::of(call, made, quant, None))
                    .collect()
            });
            made.push((key, makers, calls));
        }
        let mut reaching = Reaching::new(typed, applied, effects);
        let reached = reach(&made, &mut reaching);
        let send = typed.vocab().send;
        let symbols = typed.signed().names().symbols();
        let mut crossings: BTreeMap<BodyKey, Vec<(NodeRef, Makes)>> = BTreeMap::new();
        for (made_in, makers, calls) in &made {
            let from = match makers {
                Makers::Homes(homes) => homes.clone(),
                Makers::Reached => reached.get(made_in).cloned().unwrap_or_default(),
                Makers::None => continue,
            };
            for written in calls {
                let Some((makes, unread)) = crossing(typed, send, written.call) else {
                    continue;
                };
                let (at, entry, is_made) = (written.call.term.at(), written.entry, &written.made);
                if *is_made {
                    let crossed = crossings.entry(*made_in).or_default();
                    crossed.push((at, makes.clone()));
                }
                let unmade_send = if !*is_made
                    && matches!(makes, Makes::Send(_))
                    && let Some(collection) = written.quantified
                {
                    Some(UnmadeSend::of(
                        written.call.args().next(),
                        Some(collection),
                        symbols,
                    ))
                } else {
                    None
                };
                let items = makes.items().to_vec();
                let id = self.sent.alloc(Sent {
                    at,
                    makes,
                    made_in: *made_in,
                    made: *is_made,
                    unmade_send,
                    unread,
                    entry,
                    landings: Vec::new(),
                    from: from.clone(),
                });
                self.written.entry(*made_in).or_default().push(id);
                // A send a rule only reads is no one's.
                for item in items.into_iter().filter(|_| *is_made) {
                    let senders = self.senders.entry(item).or_default();
                    for home in &from {
                        senders.entry(*home).or_default().push(id);
                    }
                }
            }
        }
        self.unnamed(typed, &mut reaching, &crossings);
        self.reached = reached.into_keys().collect();
    }

    /// Gives each send and call of an op a flow carries that a writing definition makes, at
    /// any depth, and that no rule of its op names, so a call through the op's interface,
    /// which makes what the rules name, would hide it from its caller's component.
    fn unnamed(
        &mut self,
        typed: &Elaborated,
        reaching: &mut Reaching<'_>,
        crossings: &BTreeMap<BodyKey, Vec<(NodeRef, Makes)>>,
    ) {
        let sigs = typed.signed().sigs();
        let crossed = |reached: &Reached| {
            (reached.bodies.keys())
                .filter_map(|body| crossings.get(body))
                .flatten()
                .cloned()
                .collect::<Vec<_>>()
        };
        for sym in typed.signed().names().symbols().ids() {
            let Some(answer) = AnswerId::of(sym) else {
                continue;
            };
            let Some(op) = sigs.stepped_op(answer) else {
                continue;
            };
            let named = crossed(&reaching.of(Provided::Contract(op).callee(true)));
            let made = crossed(&reaching.of(Callee::from(Doer::Answer(answer))));
            let unnamed = made.into_iter().filter(|(_, makes)| !makes.among(&named));
            let unnamed: Vec<NodeRef> = unnamed.map(|(at, _)| at).collect();
            if !unnamed.is_empty() {
                self.unnamed.insert(answer, unnamed);
            }
        }
    }

    /// Reads the steps of the own layer's machines that take each item.
    fn taken(&mut self, machines: &MachineModels) {
        for (machine, model) in machines.modelled(Within::Own) {
            for id in model.steps.ids() {
                let step = model.steps.get(id);
                let served = step.by.served().map(FlowItem::Op);
                let items: BTreeSet<FlowItem> =
                    (step.events().map(Event::item).chain(served)).collect();
                for item in items {
                    self.taken.entry(item).or_default().push((machine, id));
                }
            }
        }
    }

    /// Gives each send and op call the places it arrives at.
    fn land(&mut self, landed: Vec<(SentId, Vec<Landing>)>) {
        for (id, landings) in landed {
            self.sent.get_mut(id).landings = landings;
        }
    }

    /// Reads who serves each op the rule `rule`, whose body's declaration
    /// is `owner`, is on, and gives whose steps make its calls.
    fn rule(&mut self, typed: &Elaborated, rule: &RuleParts, owner: Sym) -> Makers {
        // Who serves the ops a rule is on, and whose steps make its calls,
        // by where the rule stands.
        let (server, makers) = match rule.stands() {
            RuleStands::Function(_) => (Server::Carried, Makers::None),
            RuleStands::Effect(_) | RuleStands::MethodFrame(_) | RuleStands::Writes(_) => {
                (Server::Carried, Makers::Reached)
            }
            RuleStands::Machine(machine) => {
                let home = home(typed, *machine);
                (Server::Home(home), Makers::Homes(BTreeSet::from([home])))
            }
            RuleStands::Design => match served_by(typed, rule, owner) {
                Served::Component(home) => {
                    (Server::Home(home), Makers::Homes(BTreeSet::from([home])))
                }
                Served::OnValues => (Server::Carried, Makers::Reached),
                Served::Carried(homes) => (Server::Carried, Makers::Homes(homes)),
            },
        };
        for op in rule.ops() {
            self.serve(op, server);
        }
        makers
    }

    fn serve(&mut self, op: OpId, server: Server) {
        self.servers.entry(op).or_default().insert(server);
    }
}

/// The calls written in the transition `line`. Its guards make none.
fn calls_of_line(typed: &Elaborated, line: StepLine) -> Option<Vec<Written<'_>>> {
    let kept = typed.bodies().view(line)?;
    let (parts, built) = (kept.parts(), kept.built());
    let signed = typed.signed();
    let case_guards = parts.cases.iter().filter_map(|case| case.guard.as_ref());
    let guards = parts.when.iter().chain(case_guards);
    let read = guards
        .flat_map(|term| built.term(*term).calls_made(signed))
        .map(|(call, _, _)| Written::of(call, false, None, None));
    // A call a case's `do` list makes is that case's alone.
    let does = parts.cases.iter().zip(0u32..).flat_map(|(does, case)| {
        let entries = does.does.iter().zip(0u32..);
        entries.filter_map(move |(one, call)| Some((one.call()?, DoEntry { case, call })))
    });
    // Only the call a `do` entry names is made: a call in its argument is read, as the
    // machine model's `do` list has it.
    let made = does.flat_map(|(term, entry)| {
        let calls = built.term(term).calls_in_do(signed);
        calls
            .into_iter()
            .map(move |(call, made, quant)| Written::of(call, made, quant, Some(entry)))
    });
    Some(read.chain(made).collect())
}

/// The calls written in the rule `rule`. Its `when` names the calls it is
/// about, and makes none, as it makes none that it only reads, such as one
/// under a negation.
fn calls_of_rule<'a>(
    typed: &'a Elaborated,
    effects: &Effects,
    rule: RuleId,
) -> Option<Vec<Written<'a>>> {
    let kept = typed.bodies().view(rule)?;
    let (parts, built) = (&kept.parts().parts, kept.built());
    let signed = typed.signed();
    let is_listed = parts.doer().is_some_and(|doer| effects.lists_calls(doer));
    let named = parts.when.into_iter();
    let named = named.flat_map(|when| built.term(when).calls_made(signed));
    let named = named.map(|(call, _, _)| Written::of(call, false, None, None));
    let said = built.term(parts.then).calls_made(signed).into_iter();
    let said = said.map(|(call, made, quant)| Written::of(call, made && !is_listed, quant, None));
    Some(named.chain(said).collect())
}

/// Whose steps serve the ops a rule of no machine is on.
pub(crate) enum Served {
    /// Its component's.
    Component(Home),
    /// None: a step makes each on a value, and the step that calls one
    /// through its interface makes the rule's calls.
    OnValues,
    /// Each home's a flow carries one of them to, else its folder's.
    Carried(BTreeSet<Home>),
}

impl Served {
    /// Each home whose steps serve the ops.
    pub(crate) fn homes(self) -> BTreeSet<Home> {
        match self {
            Served::Component(home) => BTreeSet::from([home]),
            Served::OnValues => BTreeSet::new(),
            Served::Carried(homes) => homes,
        }
    }
}

/// Whose steps serve the ops the rule `rule` of no machine is on, whose
/// body's declaration is `owner`.
pub(crate) fn served_by<L: HasTerms + ?Sized>(layer: &L, rule: &RuleParts, owner: Sym) -> Served {
    let symbols = layer.signed().names().symbols();
    if let Some(component) = symbols.component_of(rule.rule) {
        return Served::Component(Home::Component(component));
    }
    let ops: Vec<OpId> = rule.ops().collect();
    let sigs = layer.signed().sigs();
    if !ops.is_empty() && (ops.iter()).all(|op| sigs.of(*op).is_ok_and(OpSig::made)) {
        return Served::OnValues;
    }
    let folder = Home::Folder(symbols.module_of(owner));
    Served::Carried(carried_to(layer, &ops, folder))
}

/// The components a flow of `typed` carries one of `ops` to. Where it carries none, those
/// that take one all the same, or `otherwise` where none does.
fn carried_to<L: HasTerms + ?Sized>(typed: &L, ops: &[OpId], otherwise: Home) -> BTreeSet<Home> {
    let to = typed.flow_lines().iter().filter_map(|(_, flow)| {
        let carries = ops.iter().any(|op| flow.states(FlowItem::Op(*op)));
        carries.then_some(Home::Component(flow.to))
    });
    let mut to: BTreeSet<Home> = to.collect();
    if to.is_empty() && !ops.is_empty() {
        let symbols = typed.signed().names().symbols();
        for (rule, viewed) in typed.bodies().each::<RuleId>() {
            if viewed.parts().parts.ops().any(|op| ops.contains(&op)) {
                to.extend(symbols.component_of(rule).map(Home::Component));
            }
        }
        for (_, viewed) in typed.bodies().each::<StepLine>() {
            let step = viewed.parts();
            if (step.on.iter().filter_map(StepOn::op)).any(|op| ops.contains(&op)) {
                let home = home(typed, step.machine);
                to.extend(home.component().is_some().then_some(home));
            }
        }
    }
    if to.is_empty() {
        BTreeSet::from([otherwise])
    } else {
        to
    }
}

impl FlowTable {
    /// Whose steps the calls of the body `key` names are made in, with who
    /// serves the ops its transition or rule takes; none where its view is
    /// gone. `owner` is the body's declaration.
    fn makers(&mut self, typed: &Elaborated, owner: Sym, key: BodyKey) -> Option<Makers> {
        match key {
            BodyKey::Transition(line) => {
                let step = typed.bodies().view(line)?;
                let parts = step.parts();
                let home = home(typed, parts.machine);
                for op in parts.on.iter().filter_map(StepOn::op) {
                    self.serve(op, Server::Home(home));
                }
                Some(Makers::Homes(BTreeSet::from([home])))
            }
            BodyKey::Rule(rule) => {
                let rule = typed.bodies().view(rule)?;
                Some(self.rule(typed, &rule.parts().parts, owner))
            }
            // A provider's definition or framed inherent op is no component's step: a step's call makes it.
            BodyKey::Effect(_) | BodyKey::MethodFrame(_) | BodyKey::Frame(_) => {
                Some(Makers::Reached)
            }
            BodyKey::Fn(_)
            | BodyKey::Method(_)
            | BodyKey::Definition(_)
            | BodyKey::Refinement(_)
            | BodyKey::Value(_)
            | BodyKey::Attribute(_) => Some(Makers::None),
        }
    }
}

/// Whose steps a body's calls are made in.
enum Makers {
    /// These homes'.
    Homes(BTreeSet<Home>),
    /// Each home's whose steps reach the body through their calls.
    Reached,
    /// No step's: a function's body or a value.
    None,
}

/// A body, whose steps make its calls, and each call written in it with whether it is made.
type BodyCalls<'a> = (BodyKey, Makers, Vec<Written<'a>>);

/// A call written in a body: whether a step makes it, and the entry of its transition's `do`
/// lists it is written in, none for any other call.
#[derive(Clone, Copy)]
struct Written<'a> {
    call: CallRef<'a>,
    made: bool,
    quantified: Option<TermRef<'a>>,
    entry: Option<DoEntry>,
}

impl<'a> Written<'a> {
    const fn of(
        call: CallRef<'a>,
        made: bool,
        quantified: Option<TermRef<'a>>,
        entry: Option<DoEntry>,
    ) -> Written<'a> {
        Written {
            call,
            made,
            quantified,
            entry,
        }
    }
}

/// The homes that reach each body: through the calls of a machine's, a component's or a
/// folder's steps, the effects and definitions those call, and the rules of the ops they call
/// on a value.
fn reach(made: &[BodyCalls<'_>], reaching: &mut Reaching<'_>) -> BTreeMap<BodyKey, BTreeSet<Home>> {
    let mut reached: BTreeMap<BodyKey, BTreeSet<Home>> = BTreeMap::new();
    for (_, makers, own) in made {
        let Makers::Homes(homes) = makers else {
            continue;
        };
        // Only a call a step makes reaches a body, at every hop: the walk reads the same.
        for written in own.iter().filter(|written| written.made) {
            let bodies = reaching.of(written.call.callee);
            for body in bodies.bodies.keys() {
                reached.entry(*body).or_default().extend(homes);
            }
        }
    }
    reached
}

/// What a call a step makes carries across a flow: a call of an op the
/// component serves, or what a `send` sends, with the error of a send's
/// value that does not read. Any other call crosses none.
fn crossing(
    typed: &Elaborated,
    send: EffectId,
    call: CallRef<'_>,
) -> Option<(Makes, Option<Reported>)> {
    match call.callee {
        Callee::Made(StepMade::Op(op)) => Some((Makes::Call(op), None)),
        Callee::Made(StepMade::Effect(effect)) if effect == send => {
            let value = call.args().next()?;
            let unread = value.first_error().cloned();
            Some((Makes::Send(sent(typed, value).into()), unread))
        }
        Callee::Made(StepMade::Effect(_) | StepMade::Method(_) | StepMade::Provided(_))
        | Callee::Fn(_)
        | Callee::Method(_)
        | Callee::Provided(_) => None,
    }
}

/// The home of `machine`: the component it is `of` or stands in, else
/// its folder's implicit component.
pub(crate) fn home<L: HasTerms + ?Sized>(typed: &L, machine: MachineId) -> Home {
    let names = typed.signed().names();
    names.machine_component(machine).map_or_else(
        || Home::Folder(names.symbols().module_of(machine.symbol())),
        Home::Component,
    )
}

/// What the value `value` of a `send` may be: the variant or record it
/// builds, or each its type holds. A send of a list or a set sends each
/// of its members.
pub(crate) fn sent(typed: &Elaborated, value: TermRef<'_>) -> Vec<FlowItem> {
    value
        .sent_items(typed.signed())
        .into_iter()
        .map(|may| match may {
            MayBe::Variant(variant) => FlowItem::Event(variant),
            MayBe::Record(record) => FlowItem::Data(record),
        })
        .collect()
}

/// What a step makes that leaves its component: a `send` of what its
/// value may be, or a call of an op.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Makes {
    /// `send(v)`: what the value may be. Every variant of an enum whose
    /// value is known only by its type.
    Send(Box<[FlowItem]>),
    /// A call of an op.
    Call(OpId),
}

impl Makes {
    /// The items sent, empty for a call.
    #[must_use]
    pub(crate) fn items(&self) -> &[FlowItem] {
        match self {
            Makes::Send(items) => items,
            Makes::Call(_) => &[],
        }
    }

    /// The op called, none for a send.
    #[must_use]
    pub(crate) const fn call(&self) -> Option<OpId> {
        match self {
            Makes::Call(op) => Some(*op),
            Makes::Send(_) => None,
        }
    }

    /// Whether `named` makes it: calls its op, or sends each item it may send.
    fn among(&self, named: &[(NodeRef, Makes)]) -> bool {
        let mut named = named.iter().map(|(_, one)| one);
        match self {
            Makes::Call(op) => named.any(|one| one.call() == Some(*op)),
            Makes::Send(items) => {
                let sent: BTreeSet<&FlowItem> = named.flat_map(Makes::items).collect();
                items.iter().all(|item| sent.contains(item))
            }
        }
    }
}

/// Who serves an op: a home's steps, or a rule of no component wherever
/// a flow carries the op.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
enum Server {
    /// The steps of this home: a transition that takes the op, or a rule
    /// of the machine or the component with the op as its occasion.
    Home(Home),
    /// A rule of no component with the op as its occasion: it serves the
    /// op wherever a flow carries it.
    Carried,
}

impl Server {
    /// The home that serves it, none where a flow carries it.
    #[must_use]
    const fn home(self) -> Option<Home> {
        match self {
            Server::Home(home) => Some(home),
            Server::Carried => None,
        }
    }

    /// Whether it serves the op at `at`: its own home, or anywhere a flow
    /// carries the op.
    fn serves_at(self, at: Home) -> bool {
        match self {
            Server::Home(home) => home == at,
            Server::Carried => true,
        }
    }
}

/// Whether a component is a part of the system or the outside.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Side {
    /// A part of the system.
    System,
    /// It carries `observed.outside`: it raises what its flows carry and
    /// serves what they carry to it.
    Outside,
}

impl Side {
    /// Whether it is the outside, decided for each.
    #[must_use]
    pub(crate) const fn is_outside(self) -> bool {
        match self {
            Side::Outside => true,
            Side::System => false,
        }
    }
}

/// Where an event a machine takes may come from: its timer, the world, a
/// send, or a flow to its component.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EventSource {
    /// Its own component's timer.
    Timer,
    /// The world: it carries `observed`.
    Observed,
    /// A send whose value may be it.
    Send(SentId),
    /// A flow that carries it to the machine's component.
    Flow(FlowLineId),
}

impl EventSource {
    /// The flow line, none for another source.
    #[must_use]
    pub(crate) const fn flow(self) -> Option<FlowLineId> {
        match self {
            EventSource::Flow(flow) => Some(flow),
            EventSource::Timer | EventSource::Observed | EventSource::Send(_) => None,
        }
    }

    /// Whether it delivers the event: a timer, the world and a send each
    /// raise it, and a flow where `through` says so.
    pub(crate) fn delivers(self, through: impl FnOnce(FlowLineId) -> bool) -> bool {
        match self {
            EventSource::Timer | EventSource::Observed | EventSource::Send(_) => true,
            EventSource::Flow(flow) => through(flow),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Is)]
#[is(on = Takes)]
enum TakesOf {
    /// It takes it.
    #[is(built = "pub(crate)")]
    Yes,
    /// It takes it nowhere.
    #[is(built = "pub(crate)")]
    No,
    /// No machine of it that reads takes it, and a machine of it has
    /// events of no sort, whose error its line holds.
    #[is(built = "pub(crate)")]
    Unread,
}

/// Why a component refuses an item a flow carries to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotTaken {
    /// An op no step of it serves.
    Unserved,
    /// An event no machine of it takes, or data.
    Untaken,
}

impl FlowItem {
    /// Why a component that takes it nowhere refuses it.
    pub(crate) const fn refusal(self) -> NotTaken {
        match self {
            FlowItem::Op(_) => NotTaken::Unserved,
            FlowItem::Event(_) | FlowItem::Data(_) => NotTaken::Untaken,
        }
    }
}

/// Whether a component takes an item a flow carries to it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Takes(TakesOf);

impl Takes {
    /// Whether it takes it, unread counting as not.
    #[must_use]
    pub(crate) const fn taken(self) -> bool {
        match self.0 {
            TakesOf::Yes => true,
            TakesOf::No | TakesOf::Unread => false,
        }
    }

    /// Whether it takes it nowhere, unread counting as not refused.
    pub(crate) const fn refused(self) -> bool {
        match self.0 {
            TakesOf::No => true,
            TakesOf::Yes | TakesOf::Unread => false,
        }
    }
}
