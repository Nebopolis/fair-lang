//! The steps no machine takes: a call of an effect, an inherent op or a
//! provider's definition that no step makes, and an op a component serves by
//! the rules on it alone. Nothing says when one is taken, so one may be taken
//! in every state that meets the rules of the design.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText};
use fair_lang_base::Reported;
use fair_names::layout::LaidOut as _;
use fair_names::symbols::{
    AnswerId, ComponentId, ConstId, Doer, FieldOwner, Group as _, MachineId, OpId, RecordId,
    RuleId, Sym, VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{Atom, Callee, Form, LocalBinding, Passed, ReadBy};
use fair_types::asks::{Ask, PartStep, RefineId};
use fair_types::kind::{EnumHeld, TyForm, TyId};

use super::Modelled;
use super::declared::{Any, Declared, kind};
use super::effects::Site;
use super::every::{
    AskedRefinement, AskedRule, Everywhere, Holding, Keeps, StepAsk, Unmachined, asks_written,
    before_rules, every_place, every_rule, keep_every, lone_rule_ask,
};
use super::flow::{HasFlows as _, Served, served_by};
use super::handles::{MachineRef, WrittenRefinement, asked_at, field_ty};
use super::machine::{Event, Home, Within, primed, said_by};
use super::place::{Place, PlaceAt, Reach};
use super::rests::GoalOf;
use crate::elaborated::HasTerms;
use crate::flow::FlowItem;
use crate::form::BodyKey;
use crate::form::stands::RuleStands;

/// What a step no machine takes is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LoneOf {
    /// One call of it.
    Call(Doer),
    /// The op, served by the rules on it.
    Served(OpId),
    /// One call of the op of an interface, by the rules of its contract alone.
    Promised(OpId),
}

/// A step no machine takes, with what the model says of it.
#[derive(Debug)]
pub(crate) struct LoneStep {
    of: LoneOf,
    /// Where the design states it: what is called, or the first rule on the op.
    at: NodeRef,
    /// Whether a machine's step or another such step makes the call too, and
    /// is asked what the call does there.
    is_made: bool,
    /// Whether it is the one step of what it is a step of that is asked whether
    /// its rules can all hold.
    is_first: bool,
    /// What it is given, each with the place it stands for.
    given: Vec<(Passed, Place)>,
    /// The rules that say what it does.
    says: Vec<RuleId>,
    /// Those graded `may`, each of which states an outcome the others allow.
    allows: Vec<RuleId>,
    reads: Reach,
    writes: Reach,
    /// The home serving the op, where this is a served op with no machine.
    home: Option<Home>,
    /// The machine it changes one of the many instances of.
    member: Option<MachineId>,
    /// The rules it is asked to keep.
    keeps: Vec<Keeps>,
    /// The rules of a state given before it, each with the machine it is of
    /// where it reads one of its many instances.
    before: Vec<(RuleId, Option<MachineId>)>,
    /// What the type of a place it writes, or of one that holds it, asks.
    asks: Vec<(Place, TyId, Ask)>,
}

/// What a call over a flow does where it is served.
#[derive(Debug)]
#[non_exhaustive]
pub struct ServedCall {
    /// The rules that say what it does.
    pub rules: Vec<RuleId>,
    /// Each place it may write.
    pub writes: Reach,
    /// The places that one of its rules states in some state.
    pub stated: Reach,
    /// The places that something else of the step may leave at another value: a rule graded
    /// `may`, or a call that the step makes itself.
    pub open: Reach,
}

impl Default for ServedCall {
    fn default() -> Self {
        ServedCall {
            rules: Vec::new(),
            writes: Reach::NOTHING,
            stated: Reach::NOTHING,
            open: Reach::NOTHING,
        }
    }
}

impl ServedCall {
    /// Takes in a step whose rules, read in `doer`, are `says`, with those graded `may` in
    /// `allows`.
    fn take(&mut self, model: &Modelled, doer: &Place, says: &[RuleId], allows: &[RuleId]) {
        let new = says.iter().filter(|rule| !self.rules.contains(rule));
        let new: Vec<RuleId> = new.copied().collect();
        self.stated
            .join(model.stated_by_rules(doer, new.iter().copied()));
        self.open
            .join(model.stated_by_rules(doer, allows.iter().copied()));
        self.rules.extend(new);
    }
}

/// A step no machine takes: one call of an effect, an inherent op or a
/// provider's definition, or an op a component serves by its rules alone.
#[derive(Clone, Copy, Debug)]
pub struct Lone<'m> {
    model: &'m Modelled,
    of: &'m LoneStep,
}

impl PartialEq for Lone<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.of, other.of)
    }
}

impl Eq for Lone<'_> {}

impl<'m> Unmachined<'m> for Lone<'m> {
    fn model(&self) -> &'m Modelled {
        self.model
    }

    fn at(&self) -> NodeRef {
        self.of.at
    }

    fn op(&self) -> Option<OpId> {
        Lone::op(self)
    }

    fn shows_types(&self) -> Option<GoalOf> {
        (self.doer().filter(|_| self.is_of_definition())).map(|of: Doer| GoalOf::Types(of.symbol()))
    }
}

/// A rule of the design, across a step no machine takes.
pub type LoneRule<'m> = AskedRule<'m, Lone<'m>>;

/// A refinement a step no machine takes is asked to leave true: one the type
/// of a place it writes asks, or of a place that holds one.
pub type LoneRefinement<'m> = AskedRefinement<'m, Lone<'m>>;

impl<'m> Lone<'m> {
    /// The model it is of.
    #[must_use]
    pub const fn model(&self) -> &'m Modelled {
        self.model
    }

    /// The call it is one of, with the place each thing it is given stands
    /// for; none where it is an op served.
    #[must_use]
    pub fn site(&self) -> Option<Site> {
        let LoneOf::Call(doer) = self.of.of else {
            return None;
        };
        Some(call_given(doer, self.of.at, &self.of.given))
    }

    /// The effect, the inherent op or the definition it is one call of, none
    /// where it is an op served.
    #[must_use]
    pub const fn doer(&self) -> Option<Doer> {
        match self.of.of {
            LoneOf::Call(doer) => Some(doer),
            LoneOf::Served(_) | LoneOf::Promised(_) => None,
        }
    }

    /// Whether this lone step is an op served by rules with no machine.
    #[must_use]
    pub const fn is_served_op(&self) -> bool {
        matches!(self.of.of, LoneOf::Served(_))
    }

    /// Whether this lone step's home component is outside the design.
    #[must_use]
    pub fn is_outside(&self) -> bool {
        self.of
            .home
            .and_then(Home::component)
            .is_some_and(|c| Declared::<kind::Component>::of(self.model, c.symbol()).is_outside())
    }

    /// Whether this lone step may write any place in `reads`.
    #[must_use]
    pub(super) fn writes_any(&self, reads: &Reach) -> bool {
        self.of.writes.meets(reads)
    }

    /// Each send landing made by the rules serving this op, if any.
    pub(super) fn send_landings(&self) -> Vec<(NodeRef, Vec<super::lines::Arrival<'m>>)> {
        let Some(home) = self.of.home else {
            return Vec::new();
        };
        let model = self.model;
        let mut out = Vec::new();
        for &rule in &self.of.says {
            for (_, sent) in model.flows().written(BodyKey::Rule(rule)) {
                if !sent.made || sent.makes.call().is_some() {
                    continue;
                }
                let arrivals: Vec<_> = sent
                    .landings
                    .iter()
                    .filter(|l| l.from == home && !matches!(l.item, FlowItem::Data(_)))
                    .map(|landing| super::lines::Arrival::of(model, landing))
                    .collect();
                out.push((sent.at, arrivals));
            }
        }
        out
    }

    /// The op it takes: the one a definition is of, the one served, or the one called.
    #[must_use]
    pub fn op(&self) -> Option<OpId> {
        match self.of.of {
            LoneOf::Served(op) | LoneOf::Promised(op) => Some(op),
            LoneOf::Call(Doer::Answer(of)) => self.model.signed().sigs().stepped_op(of),
            LoneOf::Call(Doer::Effect(_) | Doer::Method(_)) => None,
        }
    }

    /// Whether it is a call that a step of a machine makes a part of, whose
    /// own rules may ask something of the state it is made in. Those of an op
    /// may not, as whoever calls it reads its interface alone.
    #[must_use]
    pub const fn asks_its_caller(&self) -> bool {
        matches!(self.of.of, LoneOf::Call(Doer::Effect(_) | Doer::Method(_)))
    }

    /// Whether every type of what this step takes and reads is checked on its
    /// own for a value (by `declared_refinements` or std) and asks nothing that
    /// depends on another parameter, on state, or on a free or hole `const`.
    #[must_use]
    pub fn types_checked_alone(&self) -> bool {
        let model = self.model;
        let signed = model.signed();
        let sigs = signed.sigs();
        let symbols = signed.names().symbols();
        let mut tys = Vec::new();
        match self.of.of {
            LoneOf::Call(Doer::Effect(id)) => {
                let Ok(sig) = sigs.of(id) else {
                    return false;
                };
                for &param in &sig.params {
                    let Ok(&ty) = sigs.of(param) else {
                        return false;
                    };
                    tys.push(ty);
                }
            }
            LoneOf::Call(Doer::Method(id)) => {
                let Ok(sig) = sigs.of(id) else {
                    return false;
                };
                for &param in &sig.params {
                    let Ok(&ty) = sigs.of(param) else {
                        return false;
                    };
                    tys.push(ty);
                }
            }
            LoneOf::Call(Doer::Answer(id)) => {
                let Ok(answer) = sigs.of(id) else {
                    return false;
                };
                let Ok(provision) = sigs.of(symbols.owner(id)) else {
                    return false;
                };
                tys.push(provision.provider);
                let Ok(op) = sigs.of(answer.op) else {
                    return false;
                };
                tys.extend(op.inputs.iter().map(|input| input.value.ty));
            }
            LoneOf::Served(op) | LoneOf::Promised(op) => {
                let Ok(sig) = sigs.of(op) else {
                    return false;
                };
                tys.extend(sig.inputs.iter().map(|input| input.value.ty));
            }
        }
        let Some(places) = self.of.reads.places() else {
            return false;
        };
        for place in places {
            if place.root().passed().is_some() {
                continue;
            }
            let Some(ty) = place.root().ty(sigs, None) else {
                return false;
            };
            tys.push(ty);
        }
        let own = signed.refined_types();
        let checked = model.checked_refinements();
        let mut visited = BTreeSet::new();
        let mut free_consts: std::collections::BTreeMap<ConstId, RefineId> =
            std::collections::BTreeMap::new();
        for ty in tys {
            if has_unchecked_generic_invariant(model, ty, &own, &mut visited) {
                return false;
            }
            for ask in signed.asks(ty) {
                let refine = ask.refine;
                if !own.contains_key(&refine) {
                    continue;
                }
                if !refinement_is_independent(model, refine, &mut free_consts) {
                    return false;
                }
                let under_optional = ask.path.iter().any(|step| {
                    matches!(
                        step,
                        PartStep::Present | PartStep::Element | PartStep::Key | PartStep::Value
                    )
                });
                if !under_optional && !checked.contains(&refine) {
                    return false;
                }
            }
        }
        true
    }

    /// Whether it is one call of an op of which the design states the contract alone, and
    /// not a step.
    #[must_use]
    pub const fn is_promised(&self) -> bool {
        matches!(self.of.of, LoneOf::Promised(_))
    }

    /// Whether it is one call of a provider's definition, and not a step.
    #[must_use]
    pub const fn is_of_definition(&self) -> bool {
        matches!(self.of.of, LoneOf::Call(Doer::Answer(_)))
    }

    /// What it is given, each with the place it stands for.
    pub fn given(&self) -> impl Iterator<Item = (Passed, &'m Place)> + use<'m> {
        self.of.given.iter().map(|(passed, place)| (*passed, place))
    }

    /// The rules that say what it does.
    #[must_use]
    pub fn says(&self) -> &'m [RuleId] {
        &self.of.says
    }

    /// The rules graded `may` that state an outcome of it, each of which those of
    /// [`Self::says`] have to allow.
    #[must_use]
    pub fn allows(&self) -> &'m [RuleId] {
        &self.of.allows
    }

    /// Whether its calls are asked where a step makes them, so that it is asked of the
    /// outcomes [`Self::allows`] states alone.
    #[must_use]
    pub const fn is_asked_in_place(&self) -> bool {
        self.of.is_made && self.asks_its_caller()
    }

    /// The places it reads.
    #[must_use]
    pub(crate) const fn reads(&self) -> &'m Reach {
        &self.of.reads
    }

    /// The home serving the op, where this is a served op with no machine.
    #[must_use]
    pub(crate) const fn home(&self) -> Option<Home> {
        self.of.home
    }

    /// The component this step belongs to, if any.
    #[must_use]
    pub fn component(&self) -> Option<ComponentId> {
        self.of.home.and_then(Home::component).or_else(|| {
            self.model
                .signed()
                .names()
                .symbols()
                .component_of(self.declared().id())
        })
    }

    /// The places it writes.
    #[must_use]
    pub const fn writes(&self) -> &'m Reach {
        &self.of.writes
    }

    /// The rules of a state given before it.
    pub fn before(&self) -> impl Iterator<Item = RuleId> + use<'m> {
        self.of.before.iter().map(|(rule, _)| *rule)
    }

    /// The machine of whose many instances the rule `rule` is given before it
    /// of every one.
    #[must_use]
    pub fn given_of_every(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        let (_, many) = self.of.before.iter().find(|(one, _)| *one == rule)?;
        self.model.machine((*many)?)?.ok()
    }

    /// The machine of whose many instances the rule `rule` is given before it
    /// of any one: it changes none of them.
    #[must_use]
    pub fn given_of_any(&self, rule: RuleId) -> Option<MachineRef<'m>> {
        let of = self.given_of_every(rule)?;
        (self.member() != Some(of)).then_some(of)
    }

    /// The machine it changes one of the many instances of.
    #[must_use]
    pub fn member(&self) -> Option<MachineRef<'m>> {
        self.model.machine(self.of.member?)?.ok()
    }

    /// Whether it is asked whether its rules can all hold: once for what it
    /// is a step of, whatever that is given.
    #[must_use]
    pub const fn is_first(&self) -> bool {
        self.of.is_first
    }

    /// The rules it is asked to keep.
    pub fn rules(&self) -> impl Iterator<Item = LoneRule<'m>> + use<'m> {
        let step = *self;
        (step.of.keeps.iter()).map(move |keeps| LoneRule { step, keeps })
    }

    /// The refinements it is asked to leave true.
    pub fn refinements(&self) -> impl Iterator<Item = LoneRefinement<'m>> + use<'m> {
        let step = *self;
        step.of.asks.iter().map(move |(place, ty, ask)| {
            let stated_by = step.model.stated_by(ask);
            let written = WrittenRefinement::new((place.clone(), *ty), ask.clone(), stated_by);
            LoneRefinement { step, written }
        })
    }

    /// What it is a step of: the effect or the definition called, or the op.
    #[must_use]
    pub fn declared(&self) -> Declared<'m, Any> {
        let of = match self.of.of {
            LoneOf::Call(doer) => doer.symbol(),
            LoneOf::Served(op) | LoneOf::Promised(op) => op.symbol(),
        };
        Declared::of(self.model, of)
    }

    /// Where the design states it: what is called, or the first rule on the op.
    #[must_use]
    pub const fn at(&self) -> NodeRef {
        self.of.at
    }

    /// The error a part it reads holds.
    #[must_use]
    pub fn failure(&self) -> Option<&'m Reported> {
        match self.of.of {
            LoneOf::Call(doer) => self.model.bodies().open(doer).err(),
            LoneOf::Served(_) | LoneOf::Promised(_) => None,
        }
    }

    /// It in words: what it calls, with the places that is given where it is
    /// asked of them, or a step on its op.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let mut said = match self.of.of {
            LoneOf::Call(doer) => {
                Declared::<kind::RoutineDecl>::of(self.model, doer.symbol()).said()
            }
            LoneOf::Served(_) => (CitedText::new().text("a step on ")).cite(self.declared().path()),
            LoneOf::Promised(_) => CitedText::new().cite(self.declared().path()),
        };
        let mut word = " on ";
        for (passed, place) in &self.of.given {
            if *place != Place::passed(*passed) {
                let place = PlaceAt::new(self.model, place.clone());
                said = said.text(word).then(&place.said());
                word = " and ";
            }
        }
        said
    }
}

impl Modelled {
    /// Each step no machine takes, and each call of a provider's definition
    /// that writes, which is asked what its op promises wherever it is made.
    pub fn lone_steps(&self) -> impl Iterator<Item = Lone<'_>> {
        let each = self.lone.get_or_init(|| Building::of(self).each());
        each.iter().map(|of| Lone { model: self, of })
    }

    /// The lone step at `index`, where one exists.
    #[must_use]
    pub(crate) fn lone_at(&self, index: usize) -> Option<Lone<'_>> {
        let each = self.lone.get_or_init(|| Building::of(self).each());
        Some(Lone {
            model: self,
            of: each.get(index)?,
        })
    }

    /// What a call of `op` over a flow from `from` does where it is served. It
    /// writes what each component that such a flow carries `op` to writes, by
    /// its rules alone or in a step of its machines that takes `op`. What it
    /// states is known only where there is one such component.
    #[must_use]
    pub fn served_call(&self, from: Option<ComponentId>, op: OpId) -> ServedCall {
        let mut dests: BTreeSet<ComponentId> = BTreeSet::new();
        for (_, flow) in self.flow_lines().iter() {
            if from.is_none_or(|caller| flow.from == caller) && flow.may_carry(FlowItem::Op(op)) {
                dests.insert(flow.to);
            }
        }
        let one_dest = dests.len() == 1;
        let mut call = ServedCall::default();
        for server in dests {
            let home = Home::Component(server);
            for lone in self.lone_steps() {
                if matches!(lone.of.of, LoneOf::Served(one) if one == op)
                    && lone.of.home == Some(home)
                {
                    call.writes.join(lone.of.writes.clone());
                    if one_dest {
                        call.take(self, &Place::doer(), lone.says(), lone.allows());
                    }
                }
            }
            let machines = self.model().flows.component(server);
            for &machine in machines.iter().flat_map(|one| &one.machines) {
                let Some(Ok(model)) = self.machine(machine) else {
                    continue;
                };
                for step in model.steps().filter(|step| step.event_op() == Some(op)) {
                    call.writes.join(step.writes().raw().clone());
                    for (_, _, writes) in step.calls() {
                        call.open.join(writes.raw().clone());
                    }
                    if one_dest && step.serves_op() {
                        let says: Vec<RuleId> = step.serves().map(|rule| rule.id()).collect();
                        let allows: Vec<RuleId> = step.allows().map(|rule| rule.id()).collect();
                        call.take(self, &model.doer(), &says, &allows);
                    }
                }
            }
        }
        call
    }

    /// The call of the definition `answer`, given any values its types admit;
    /// none where its op writes nothing.
    #[must_use]
    pub fn lone_call(&self, answer: AnswerId) -> Option<Lone<'_>> {
        let is_it = |lone: &Lone<'_>| lone.doer() == Some(Doer::Answer(answer)) && lone.is_first();
        self.lone_steps().find(is_it)
    }

    /// The rules that a step no machine takes is asked to keep.
    pub(super) fn kept_alone(&self) -> impl Iterator<Item = RuleId> {
        self.lone_steps()
            .flat_map(|lone| lone.of.keeps.iter().map(|keeps| keeps.rule))
    }

    /// What the steps no machine takes write.
    pub(super) fn written_alone(&self) -> WrittenAlone {
        let mut written = WrittenAlone {
            by_ops: Reach::NOTHING,
            by_calls: Reach::NOTHING,
        };
        for lone in self.lone_steps().filter(|lone| !lone.of.is_made) {
            let by = match lone.of.of {
                LoneOf::Served(_) => &mut written.by_ops,
                LoneOf::Call(_) | LoneOf::Promised(_) => &mut written.by_calls,
            };
            by.join(lone.of.writes.clone());
        }
        written
    }
}

/// What the steps no machine takes write.
#[derive(Debug)]
pub(super) struct WrittenAlone {
    /// By an op that rules serve, which whoever holds its interface may call.
    pub(super) by_ops: Reach,
    /// By a call that no step makes, which nothing says is ever made.
    pub(super) by_calls: Reach,
}

/// The call of `doer`, stated at `at`, that is given `given`.
fn call_given(doer: Doer, at: NodeRef, given: &[(Passed, Place)]) -> Site {
    let args = given
        .iter()
        .map(|(passed, place)| (*passed, Some(place.clone())));
    Site::given((Callee::from(doer), at), Place::doer(), args.collect())
}

/// What one call is given, each with the place it stands for, and the machine
/// of whose many instances one of the places is.
type Way = (Vec<(Passed, Place)>, Option<MachineId>);

/// The rules on an op that a home serves by them alone: those that say what it does, and
/// those that state an outcome it may have.
#[derive(Default)]
struct Serving {
    says: Vec<RuleId>,
    allows: Vec<RuleId>,
}

/// What the steps no machine takes are built from.
struct Building<'m> {
    model: &'m Modelled,
    everywhere: Vec<Everywhere>,
    holding: Vec<Holding>,
}

impl<'m> Building<'m> {
    fn of(model: &'m Modelled) -> Building<'m> {
        Building {
            model,
            everywhere: every_rule(model),
            holding: every_place(model),
        }
    }

    fn each(&self) -> Vec<LoneStep> {
        let model = self.model;
        let mut each = Vec::new();
        let symbols = model.signed().names().symbols();
        for doer in symbols.design_ids().filter_map(Doer::of) {
            each.extend(self.calls(doer));
        }
        each.extend(self.served());
        each
    }

    /// The type of what a call of `doer` gives as `passed`.
    fn ty_given(&self, doer: Doer, passed: Passed) -> Option<TyId> {
        let each = Callee::from(doer).passes(self.model.signed().sigs()).ok()?;
        let nth = each.iter().position(|one| *one == passed)?;
        let body = self.model.bodies().sound(doer)?;
        Some(body.params().get(nth)?.ty())
    }

    /// A call of `doer` given any values, and one for each way it may be given
    /// places of the design whose rules or types say something of what it writes.
    fn calls(&self, doer: Doer) -> Vec<LoneStep> {
        let model = self.model;
        let callee = Callee::from(doer);
        let is_definition = matches!(doer, Doer::Answer(_));
        let is_made = model.model().flows.is_reached(BodyKey::from(doer));
        let writes_op = match doer {
            Doer::Answer(of) => model.signed().sigs().stepped_op(of).is_some(),
            Doer::Effect(_) | Doer::Method(_) => true,
        };
        let Some(footprint) = model.model().effects.try_signature(callee) else {
            return Vec::new();
        };
        // A step of a machine that an effect takes is asked as that step, and a call that a
        // step makes is asked there, but for the outcomes it is allowed.
        let is_in_place = footprint.step().is_some() || is_made && !is_definition;
        if !writes_op || is_in_place && footprint.allows().is_empty() {
            return Vec::new();
        }
        let Ok(passes) = callee.passes(model.signed().sigs()) else {
            return Vec::new();
        };
        let written = |passed: &Passed| {
            (footprint.writes()).touches(|place| place.root() == Place::passed(*passed).root())
        };
        let mut ways: Vec<Way> = vec![(Vec::new(), None)];
        for passed in &passes {
            let ty = self.ty_given(doer, *passed);
            let ty = ty.map(|ty| model.signed().types().unrefined(ty));
            let is_given = !is_made && written(passed);
            let among = self.holding.iter();
            let among = among.filter(|one| is_given && ty == Some(one.ty));
            let any = (Place::passed(*passed), None);
            let each: Vec<_> = std::iter::once(any)
                .chain(among.map(|one| (one.place.clone(), one.member)))
                .collect();
            let mut more = Vec::new();
            for (given, member) in &ways {
                for (place, of) in &each {
                    // One call gives each place it writes once.
                    let is_apart = !given.iter().any(|(_, one)| one.meets(place));
                    if is_apart && (member.is_none() || of.is_none()) {
                        let mut given = given.clone();
                        given.push((*passed, place.clone()));
                        more.push((given, member.or(*of)));
                    }
                }
            }
            ways = more;
        }
        // The first is given any value for each.
        let mut ways = ways.into_iter();
        let Some(any) = (ways.next()).and_then(|(given, _)| self.call(doer, given, None)) else {
            return Vec::new();
        };
        if is_in_place {
            return vec![LoneStep {
                is_first: true,
                is_made: true,
                asks: Vec::new(),
                ..any
            }];
        }
        let asked: BTreeSet<RefineId> = any.asks.iter().map(|(.., ask)| ask.refine).collect();
        let mut each = vec![LoneStep {
            is_first: true,
            is_made,
            ..any
        }];
        if is_made {
            return each;
        }
        // One that is called through its op's interface may be made amid a step, where the
        // rules of a state say nothing, so what its op promises is asked without them.
        if is_definition {
            let given = passes
                .iter()
                .map(|passed| (*passed, Place::passed(*passed)));
            let apart = self.call(doer, given.collect(), None);
            each.extend(apart.map(|step| LoneStep {
                asks: Vec::new(),
                ..step
            }));
        }
        for (given, member) in ways {
            let Some(mut step) = self.call(doer, given, member) else {
                continue;
            };
            // What the type of a thing it is given asks is asked where that is any value.
            let given = &step.given;
            (step.asks).retain(|(place, _, ask)| {
                !asked.contains(&ask.refine) || !given.iter().any(|(_, one)| one.holds(place))
            });
            each.push(step);
        }
        let from = usize::from(is_definition);
        for step in each.iter_mut().skip(from) {
            let reads = step.reads.clone();
            self.holds(step, reads, (None, doer.symbol()));
        }
        let says =
            |step: &LoneStep| step.is_first || !step.keeps.is_empty() || !step.asks.is_empty();
        each.retain(says);
        each
    }

    /// The call of `doer` given `given`, of which `member` is one of the many
    /// instances of a machine, before it is told what it is asked to keep.
    fn call(
        &self,
        doer: Doer,
        given: Vec<(Passed, Place)>,
        member: Option<MachineId>,
    ) -> Option<LoneStep> {
        let model = self.model;
        let footprint = model.model().effects.try_signature(Callee::from(doer))?;
        let at = Declared::<Any>::of(model, doer.symbol()).at()?;
        let site = call_given(doer, at, &given);
        let reads = site.carry(footprint.reads(), false);
        let writes = site.carry(footprint.writes(), true);
        let of_one = member.and_then(|of| model.machine(of)?.ok());
        let instance = of_one.and_then(|of| of.instance_ty());
        let ty_of = |place: &Place| {
            let root = place.root();
            let ty = match root.passed() {
                Some(passed) => self.ty_given(doer, passed)?,
                None => root.ty(model.signed().sigs(), instance)?,
            };
            field_ty(model, ty, place.path())
        };
        let among = of_one.and_then(|of| Some((of.collection()?, instance)));
        let mut asks = asks_written(model, &writes, among, ty_of);
        let left = model.left_by_type(&site);
        let said = model.said_after(&site);
        asks.retain(|(place, _, ask)| {
            // What is said of one member may break what is asked of its collection.
            let is_of_all = among.is_some_and(|(each, _)| each.meets(place));
            let may_break =
                is_of_all || (said.as_ref()).is_none_or(|said| said.may_break(place, ask));
            may_break && !left.contains(&asked_at(place, ask))
        });
        Some(LoneStep {
            of: LoneOf::Call(doer),
            at,
            is_made: false,
            is_first: false,
            given,
            says: footprint.rules().to_vec(),
            allows: footprint.allows().to_vec(),
            reads,
            writes,
            home: None,
            member,
            keeps: Vec::new(),
            before: Vec::new(),
            asks,
        })
    }

    /// Gives `step`, which reads `reads` and stands at `near`, the rules it is
    /// asked to keep and those given before it.
    fn holds(&self, step: &mut LoneStep, reads: Reach, near: (Option<ComponentId>, Sym)) {
        let clock = self.model.clock();
        let mut written = step.writes.clone();
        let each = (step.member)
            .and_then(|of| self.model.machine(of)?.ok()?.collection().cloned())
            .map(|each| Reach::of_places(BTreeSet::from([each])));
        if let Some(each) = &each {
            written.join(each.clone());
        }
        let mut read = reads;
        read.join(written.clone());
        for held in &self.everywhere {
            match lone_rule_ask(self.model, held, &written, &clock, near) {
                StepAsk::Asked => {
                    keep_every(held, step.member, each.as_ref(), &mut step.keeps, &mut read);
                }
                StepAsk::Elsewhere(_) | StepAsk::Cannot(_) => {}
            }
        }
        step.before = before_rules(&self.everywhere, &step.keeps, &mut read);
    }

    /// One call of each op of the design of which its contract rules say
    /// all, by no definition and no step in `others`: nothing else shows that some outcome
    /// meets the contract.
    fn promised(&self, others: &BTreeSet<OpId>) -> Vec<LoneStep> {
        let model = self.model;
        let symbols = model.signed().names().symbols();
        let given = model.declared_by_design::<kind::Answer>();
        let given: BTreeSet<OpId> = given.filter_map(|by| Some(by.op()?.id())).collect();
        let alone = (symbols.design_ids().filter_map(OpId::of))
            .filter(|op| !given.contains(op) && !others.contains(op));
        let mut each = Vec::new();
        for op in alone {
            let says = model.promised(ReadBy::Op(op)).map(|(rule, _)| rule);
            let says: Vec<RuleId> = says.collect();
            let allows = model.allowed_on_op(op).to_vec();
            let first = says.first().or(allows.first());
            let at = first.and_then(|rule| Declared::<kind::Rule>::of(model, rule.symbol()).at());
            let (Some(at), Ok(sig)) = (at, model.signed().sigs().of(op)) else {
                continue;
            };
            let passes = (sig.made().then_some(Passed::Answering).into_iter())
                .chain((0..sig.inputs.len()).map(Passed::Input));
            each.push(LoneStep {
                of: LoneOf::Promised(op),
                at,
                is_made: false,
                is_first: true,
                given: passes
                    .map(|passed| (passed, Place::passed(passed)))
                    .collect(),
                says,
                allows,
                reads: Reach::NOTHING,
                writes: sig.writes.iter().map(Place::of_op).collect(),
                home: None,
                member: None,
                keeps: Vec::new(),
                before: Vec::new(),
                asks: Vec::new(),
            });
        }
        each
    }

    /// Each op of a home that no machine there takes and that rules say what
    /// the home does on, and each op that its contract alone says all of.
    fn served(&self) -> Vec<LoneStep> {
        let model = self.model;
        let machines = &model.model().machines;
        let mut taken: BTreeSet<(Home, OpId)> = BTreeSet::new();
        for (id, machine) in machines.modelled(Within::Every) {
            let Some(home) = model.model().flows.home(id) else {
                continue;
            };
            let steps = MachineRef::of(model, machine).steps();
            let steps = steps.filter(|step| !step.is_of_a_contract_alone());
            for event in steps.flat_map(|step| step.events()) {
                if let Event::Op(op) = event.id() {
                    taken.insert((home, op));
                }
            }
        }
        let mut serving: Vec<((Home, OpId), Serving)> = Vec::new();
        for (rule, viewed) in model.bodies().each::<RuleId>() {
            let parts = &viewed.parts().parts;
            let route = model.bodies().route(viewed);
            let is_allowed = route.asked().is_err_and(|not| not.allowed());
            let is_of_design = matches!(parts.stands(), RuleStands::Design);
            if !is_of_design || viewed.opened().is_err() {
                continue;
            }
            let homes = match served_by(model, parts, viewed.built().owner()) {
                Served::OnValues => continue,
                served @ (Served::Component(_) | Served::Carried(_)) => served.homes(),
            };
            for op in parts.ops() {
                for home in &homes {
                    let of = (*home, op);
                    // Several machines that could each serve it are an error of their own.
                    if taken.contains(&of) || machines.is_ambiguous(op) {
                        continue;
                    }
                    let nth = (serving.iter()).position(|(one, _)| *one == of);
                    let nth = nth.unwrap_or_else(|| {
                        serving.push((of, Serving::default()));
                        serving.len() - 1
                    });
                    let Some((_, by)) = serving.get_mut(nth) else {
                        continue;
                    };
                    let by = if is_allowed {
                        &mut by.allows
                    } else {
                        &mut by.says
                    };
                    by.push(rule);
                }
            }
        }
        // Rules that are all of its contract say what a call of it does, and no home's step.
        serving.retain(|((_, op), by)| {
            let mut each = by.says.iter().chain(&by.allows);
            !each.all(|rule| model.handle::<kind::Rule>(*rule).is_of_contract(*op))
        });
        let served = serving.iter().map(|((_, op), _)| *op);
        let others = taken.iter().map(|(_, op)| *op).chain(served).collect();
        let promised = self.promised(&others);
        (serving.into_iter())
            .filter_map(|(of, by)| self.serves(of, by))
            .chain(promised)
            .collect()
    }

    /// The step of `home` on `op` that `by` says all of.
    fn serves(&self, (home, op): (Home, OpId), by: Serving) -> Option<LoneStep> {
        let Serving { says, allows } = by;
        let model = self.model;
        let first = says.first().or(allows.first())?;
        let at = Declared::<kind::Rule>::of(model, first.symbol()).at()?;
        let (effects, held) = (&model.model().effects, &model.model().held);
        let (mut reads, mut writes) = (Reach::NOTHING, Reach::NOTHING);
        let doer = Place::doer();
        let each = says.iter().chain(&allows);
        for viewed in each.filter_map(|rule| model.bodies().view(*rule)) {
            let parts = &viewed.parts().parts;
            let owner = viewed.built().owner();
            reads.join(effects.reads(model, held, viewed, (owner, &doer), &said_by(parts)));
            // What its `when` names is read, and what its `then` names is made.
            writes.join(effects.writes(model, held, viewed, (owner, &doer), &[parts.then]));
            writes.join(primed(viewed, &doer, &said_by(parts)));
        }
        let ty_of = |place: &Place| {
            let root = place.root().ty(model.signed().sigs(), None)?;
            field_ty(model, root, place.path())
        };
        let asks = asks_written(model, &writes, None, ty_of);
        let mut step = LoneStep {
            of: LoneOf::Served(op),
            at,
            is_made: false,
            is_first: true,
            given: Vec::new(),
            says,
            allows,
            reads: reads.clone(),
            writes,
            home: Some(home),
            member: None,
            keeps: Vec::new(),
            before: Vec::new(),
            asks,
        };
        let near = match home {
            Home::Component(component) => (Some(component), component.symbol()),
            Home::Folder(folder) => (None, folder),
        };
        self.holds(&mut step, reads, near);
        Some(step)
    }
}

/// Whether `refine`'s predicate depends on nothing outside `self`: no other
/// parameter or outer local, no state place, and no free or hole `const` shared
/// with another distinct refinement of the step.
fn refinement_is_independent(
    model: &Modelled,
    refine: RefineId,
    free_consts: &mut std::collections::BTreeMap<ConstId, RefineId>,
) -> bool {
    let Ok(Some(cond)) = model.bodies().open(refine) else {
        return false;
    };
    let root = cond.root();
    let itself = cond.itself();
    for term in root.descendants() {
        if let Form::Local(local) = term.form()
            && Some(local) != itself
            && !matches!(
                local.bound_by(),
                LocalBinding::Declared(declared) if declared.form().is_none()
            )
        {
            return false;
        }
    }
    for term in super::declared::terms_read_by(model, root) {
        match term.form() {
            Form::Held(_) | Form::Primed(_) | Form::Call(Callee::Made(_), ..) => return false,
            Form::Atom(Atom::Const(konst))
                if model.handle::<kind::Const>(konst).stated_value().is_some()
                    && *free_consts.entry(konst).or_insert(refine) != refine =>
            {
                return false;
            }
            _ => {}
        }
    }
    true
}

/// Whether `ty` holds an error or reaches an instantiated generic record whose
/// invariant depends on a type parameter (so checking the generic record once
/// does not prove this instantiation is inhabited), across records (plain or
/// opaque), spreads, enum variants, inline op variants, unions, tuples, and
/// interface providers.
fn has_unchecked_generic_invariant(
    model: &Modelled,
    ty: TyId,
    own: &std::collections::BTreeMap<RefineId, TyId>,
    visited: &mut BTreeSet<TyId>,
) -> bool {
    if !visited.insert(ty) {
        return false;
    }
    let signed = model.signed();
    let types = signed.types();
    let shapes = signed.shapes();
    let sigs = signed.sigs();
    let symbols = signed.names().symbols();
    match types.kind(ty) {
        TyForm::Error(_) => true,
        TyForm::Refined(refined) => {
            (own.contains_key(&refined.by) && ty_has_param(types, shapes.refine_over(refined.by)))
                || has_unchecked_generic_invariant(model, refined.of, own, visited)
        }
        TyForm::Tuple(tuple) => tuple
            .0
            .iter()
            .any(|&item| has_unchecked_generic_invariant(model, item, own, visited)),
        TyForm::Sum(sum) => sum
            .0
            .iter()
            .any(|&arm| has_unchecked_generic_invariant(model, arm, own, visited)),
        TyForm::Record(rec) => {
            record_has_unchecked_generic(model, ty, rec.of, &rec.args, own, visited)
        }
        TyForm::Enum(enm) => {
            let variants = match &enm.held {
                EnumHeld::All => symbols.variants(enm.of),
                EnumHeld::Only(only) => only,
            };
            enm.args
                .iter()
                .any(|&arg| has_unchecked_generic_invariant(model, arg, own, visited))
                || variants
                    .iter()
                    .any(|&variant| variant_has_unchecked_generic(model, ty, variant, own, visited))
        }
        TyForm::Arm(arm) => variant_has_unchecked_generic(model, ty, arm.0, own, visited),
        TyForm::Met(met) => met.0.iter().any(|(interface, args)| {
            args.iter()
                .any(|&arg| has_unchecked_generic_invariant(model, arg, own, visited))
                || shapes.provisions_of(*interface).into_iter().any(|prov| {
                    sigs.of(prov).is_ok_and(|sig| {
                        has_unchecked_generic_invariant(model, sig.provider, own, visited)
                    })
                })
        }),
        TyForm::Base(_)
        | TyForm::Quantity(_)
        | TyForm::Opaque(_)
        | TyForm::None(_)
        | TyForm::Optional(_)
        | TyForm::Listed(_)
        | TyForm::Map(_)
        | TyForm::Param(_)
        | TyForm::Ref(_)
        | TyForm::Var(_) => false,
    }
}

/// Whether `record` (instantiated as `ty` with `args`) has an unchecked generic
/// invariant on itself, its arguments, its fields, or any record it spreads.
fn record_has_unchecked_generic(
    model: &Modelled,
    ty: TyId,
    record: RecordId,
    args: &[TyId],
    own: &std::collections::BTreeMap<RefineId, TyId>,
    visited: &mut BTreeSet<TyId>,
) -> bool {
    let signed = model.signed();
    let types = signed.types();
    let shapes = signed.shapes();
    let layouts = signed.names().layouts();
    if !args.is_empty()
        && let Some(inv) = shapes.invariant(record)
        && own.contains_key(&inv)
    {
        let Ok(Some(cond)) = model.bodies().open(inv) else {
            return true;
        };
        if cond
            .root()
            .descendants()
            .into_iter()
            .any(|term| ty_has_param(types, term.ty()))
        {
            return true;
        }
    }
    if args
        .iter()
        .any(|&arg| has_unchecked_generic_invariant(model, arg, own, visited))
    {
        return true;
    }
    if let Some(fields) = signed.fields(record) {
        let Ok(fields) = fields else {
            return true;
        };
        if fields
            .iter()
            .any(|&(_, field_ty)| has_unchecked_generic_invariant(model, field_ty, own, visited))
        {
            return true;
        }
    }
    if let Some(laid) = RecordId::found(layouts, record) {
        let Ok(laid) = laid else {
            return true;
        };
        for taken in laid.takes() {
            if let Some(spread_ty) = signed.spread_record_ty(ty, None, taken.holder)
                && has_unchecked_generic_invariant(model, spread_ty, own, visited)
            {
                return true;
            }
        }
    }
    false
}

/// Whether `variant` (of `ty`) has a field or spread record with an unchecked
/// generic invariant.
fn variant_has_unchecked_generic(
    model: &Modelled,
    ty: TyId,
    variant: VariantId,
    own: &std::collections::BTreeMap<RefineId, TyId>,
    visited: &mut BTreeSet<TyId>,
) -> bool {
    let signed = model.signed();
    let sigs = signed.sigs();
    let layouts = signed.names().layouts();
    let Ok(fields) = sigs.payload(variant) else {
        return true;
    };
    if fields
        .iter()
        .any(|&(_, field_ty)| has_unchecked_generic_invariant(model, field_ty, own, visited))
    {
        return true;
    }
    if let Some(laid) = layouts.payload(variant) {
        let Ok(laid) = laid else {
            return true;
        };
        for taken in laid.takes() {
            if let FieldOwner::Record(target) = taken.holder
                && let Some(spread_ty) = signed.spread_record_ty(ty, Some(variant), target)
                && has_unchecked_generic_invariant(model, spread_ty, own, visited)
            {
                return true;
            }
        }
    }
    false
}

/// Whether `ty` mentions a type parameter anywhere inside it.
fn ty_has_param(types: &fair_types::kind::Types, ty: TyId) -> bool {
    match types.kind(ty) {
        TyForm::Param(_) => true,
        TyForm::Refined(r) => ty_has_param(types, r.of),
        TyForm::Optional(o) => ty_has_param(types, o.0),
        TyForm::Listed(l) => ty_has_param(types, l.of),
        TyForm::Map(m) => ty_has_param(types, m.key) || ty_has_param(types, m.value),
        TyForm::Tuple(t) => t.0.iter().any(|&item| ty_has_param(types, item)),
        TyForm::Sum(s) => s.0.iter().any(|&arm| ty_has_param(types, arm)),
        TyForm::Record(r) => r.args.iter().any(|&arg| ty_has_param(types, arg)),
        TyForm::Enum(e) => e.args.iter().any(|&arg| ty_has_param(types, arg)),
        TyForm::Met(m) => {
            m.0.iter()
                .any(|(_, args)| args.iter().any(|&arg| ty_has_param(types, arg)))
        }
        TyForm::Base(_)
        | TyForm::Quantity(_)
        | TyForm::Opaque(_)
        | TyForm::Arm(_)
        | TyForm::None(_)
        | TyForm::Ref(_)
        | TyForm::Var(_)
        | TyForm::Error(_) => false,
    }
}
