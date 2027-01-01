//! The signature of every function, effect and op: the places it reads,
//! the places it writes, the rules under it and the calls of its `do`
//! list. They are computed once for a layer, as the least fixpoint over
//! the call graph: a call reads and writes what its callee does, with
//! the caller's arguments put in for the callee's parameters. What the
//! design does not describe reads every place.

use std::collections::{BTreeMap, BTreeSet};

use crate::elaborated::HasTerms;
use crate::form::{Does, EffectParts, KeptRule, stands::RuleStands};
use crate::std_items::GivenFn;
use crate::term::{Viewed, Viewing};
use fair_base::NodePath;
use fair_lang_base::{Diagnosed, Diags};
use fair_names::layout::LaidOut;
use fair_names::symbols::{
    Callable, Doer, FnId, Group, Holder, MachineId, OpId, ParamId, RecordId, RuleId, Sym, ValueId,
    VariantId,
};
use fair_syntax::NodeRef;
use fair_terms::{
    Becomes, CallRef, Callee, Form, Operation, Passed, Provided, ReadsAll, StepMade, TermId,
    TermRef, Terms,
};
use fair_types::OpPlace;
use fair_types::kind::TyId;

use super::applied::Applied;
use super::called_at::Called;
use super::place::{Part, Place, Reach, ReachesAll, Root};
use crate::model::{EffectCalls, Modelled, StageGround};
use fair_core_ids::{Layered, NoIds, Owns};
use fair_lang_derive::Layers;

/// One call of a `do` list, with what it reads and writes: its callee's
/// signature with the call's arguments put in for the parameters, and
/// what its arguments read. Only [`Effects`] makes one.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct CallReach {
    site: CallSite,
    reads: Reach,
    writes: Reach,
}

impl CallReach {
    /// The call.
    #[must_use]
    pub(crate) const fn site(&self) -> CallSite {
        self.site
    }

    /// The places it reads.
    #[must_use]
    pub(crate) const fn reads(&self) -> &Reach {
        &self.reads
    }

    /// The places it writes.
    #[must_use]
    pub(crate) const fn writes(&self) -> &Reach {
        &self.writes
    }
}

/// A point at which a crash may stop a call: after a call that ends within
/// it, or at its own end.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Stop {
    /// How many calls ended by then, at any depth.
    pub(crate) ended: u32,
    /// The places those wrote.
    pub(crate) writes: Reach,
    /// Each call that had not, outermost first.
    pub(crate) within: Vec<StopsIn>,
}

/// An effect or a writing definition that a crash stops in the middle of,
/// with how many calls of its `do` list ended.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub(crate) struct StopsIn {
    /// What is called.
    pub(crate) doer: Doer,
    /// How many calls of its list ended.
    pub(crate) ended: usize,
}

/// What a function, an effect or an op reads and writes, through every
/// call it makes. Only [`Effects`] makes one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Footprint {
    reads: Reach,
    writes: Reach,
    stated: Reach,
    declared_writes: Reach,
    rules: Vec<RuleId>,
    allows: Vec<RuleId>,
    does: Vec<CallSite>,
    step: Option<StepOf>,
}

/// An effect marked `step_of`: a call of it is a step of the machine on
/// the event, over the instance its first parameter names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StepOf {
    /// The machine.
    pub machine: MachineId,
    /// The event.
    pub on: VariantId,
}

/// The step an effect `callee` marked `step_of` is, where it is one.
fn step_of<L: HasTerms>(layer: &L, applied: &Applied, callee: Callee) -> Option<StepOf> {
    let effect = callee.effect()?;
    let step_of = layer.vocab().step_of;
    let marks = applied.own(Holder::Decl(effect.symbol())).iter();
    let written = marks
        .map(|id| applied.get(*id))
        .find(|one| one.record == step_of.record)?;
    let opened = layer.bodies().sound(written.site)?;
    let value = |field| {
        let term = opened.terms.term(written.gives(field)?);
        term.written(layer.signed().names(), layer.signed())?
            .into_whole()
            .ok()?
            .named()
    };
    Some(StepOf {
        machine: MachineId::of(value(step_of.machine)?)?,
        on: VariantId::of(value(step_of.on)?)?,
    })
}

impl Footprint {
    /// The machine step a call of it is, where it is marked `step_of`.
    #[must_use]
    pub const fn step(&self) -> Option<StepOf> {
        self.step
    }

    /// The places it reads.
    #[must_use]
    pub(crate) const fn reads(&self) -> &Reach {
        &self.reads
    }

    /// The places it writes: those its line names, and those each call
    /// of its `do` list writes. A function writes nothing.
    #[must_use]
    pub const fn writes(&self) -> &Reach {
        &self.writes
    }

    /// The places that some rule of it (`must`, `should` or `may`), or a call it
    /// makes, states in some state.
    #[must_use]
    pub const fn stated(&self) -> &Reach {
        &self.stated
    }

    /// The places its own `writes` line declares, before its `do` list's calls
    /// are joined and without splitting record places into fields.
    #[must_use]
    pub(crate) const fn declared_writes(&self) -> &Reach {
        &self.declared_writes
    }

    /// The rules under it that each call of it keeps.
    #[must_use]
    pub fn rules(&self) -> &[RuleId] {
        &self.rules
    }

    /// The rules under it graded `may`, each of which states an outcome that
    /// the others allow.
    #[must_use]
    pub fn allows(&self) -> &[RuleId] {
        &self.allows
    }

    /// The calls of its `do` list, in order.
    #[must_use]
    pub(crate) fn does(&self) -> &[CallSite] {
        &self.does
    }

    /// Whether it has a `do`, which alone makes its calls: a rule beside one
    /// only reads them.
    #[must_use]
    pub(crate) fn lists_calls(&self) -> bool {
        !self.does.is_empty()
    }
}

/// What a call waits on without bound.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Waiting {
    through: Option<NodePath>,
}

impl Waiting {
    pub(super) const fn through_path(through: Option<NodePath>) -> Waiting {
        Waiting { through }
    }

    /// What the call reaches that waits, none where what it calls waits
    /// itself.
    #[must_use]
    pub const fn through(&self) -> Option<&NodePath> {
        self.through.as_ref()
    }
}

/// The signature of every function, effect and op of a layer, and of
/// std's under it.
#[derive(Debug, Default, Layers)]
pub(crate) struct Effects(pub(super) Layered<EffectTable>);

/// The signatures of one layer's own functions, effects and ops.
#[derive(Debug, Default)]
pub(crate) struct EffectTable {
    own: BTreeMap<Callee, Footprint>,
    pub(super) held_records: BTreeSet<RecordId>,
    pub(super) reads_held_fns: BTreeSet<FnId>,
    pub(super) canonical_held: BTreeMap<ValueId, ValueId>,
    pub(super) shared_held_paths: Vec<(String, Vec<ValueId>)>,
}

impl NoIds for EffectTable {}

// A signature holds no diagnostic: one that rests on an error names the
// declaration whose body holds it.
impl Diagnosed for Effects {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl Owns<Callee> for EffectTable {
    fn holds(&self, id: Callee) -> bool {
        self.own.contains_key(&id)
    }
}

impl Effects {
    /// The signature of `of`, of the layer that declares it.
    ///
    /// # Panics
    /// `of` is of no layer under this one: it is of another design.
    #[must_use]
    pub(crate) fn signature(&self, of: Callee) -> &Footprint {
        &self.0.holding(of).own[&of]
    }

    /// The signature of `of`, if `of` is a modelled callee of a layer under this one.
    #[must_use]
    pub(crate) fn try_signature(&self, of: Callee) -> Option<&Footprint> {
        self.0.layers().find_map(|layer| layer.own.get(&of))
    }

    /// Whether `doer` has a `do`, whose calls its rules only read. One that
    /// gives a value makes no step, so it has no signature of one and no `do`.
    pub(crate) fn lists_calls(&self, doer: Doer) -> bool {
        let signature = self.try_signature(Callee::from(doer));
        signature.is_some_and(Footprint::lists_calls)
    }

    /// Each call of the `do` list `list` of `body`, whose declaration is
    /// `owner` and whose instance is `doer`, with what it reads and writes.
    pub(crate) fn calls<L: HasTerms + ?Sized, P: ?Sized>(
        &self,
        layer: &L,
        body: Viewed<'_, P>,
        (owner, doer): (Sym, &Place),
        list: &[Does],
    ) -> Vec<CallReach> {
        let failed = Reach::all(ReachesAll::failed(owner));
        let Viewing::Sound(opened) = body.0 else {
            let each = does(body.built(), list).into_iter().map(|site| CallReach {
                site,
                reads: failed.clone(),
                writes: failed.clone(),
            });
            return each.collect();
        };
        let sound = opened.terms;
        let each = does(sound, list)
            .into_iter()
            .map(|site| match site.reach(owner) {
                Ok((_, term)) => {
                    let term = sound.term(term);
                    let mut walker = Walker::new(layer, self, owner, doer);
                    if let Some(call_ref) = term.as_call() {
                        walker.call(call_ref);
                    }
                    let (reads, writes) = self.settle(walker.out);
                    CallReach {
                        site,
                        reads,
                        writes,
                    }
                }
                Err(why) => CallReach {
                    site,
                    reads: Reach::all(why),
                    writes: Reach::all(why),
                },
            });
        each.collect()
    }

    /// The calls of the `do` list of `of`, an effect or a writing definition,
    /// as its body reads them.
    pub(crate) fn list_of<'l, L: HasTerms + ?Sized>(
        &self,
        layer: &'l L,
        of: Doer,
    ) -> EffectCalls<'l> {
        let list = self.signature(Callee::from(of)).does();
        if list.is_empty() {
            return EffectCalls::None;
        }
        let owner = of.symbol();
        match layer.bodies().open(of) {
            Ok(Some(opened)) => {
                let body = opened.terms();
                EffectCalls::Calls(list.iter().map(|one| one.view(body, owner)).collect())
            }
            Ok(None) => EffectCalls::None,
            Err(_) => EffectCalls::Open(ReachesAll::failed(owner)),
        }
    }

    /// Each point at which a crash may stop the call `call` of `body`, whose
    /// declaration is `owner` and whose instance is `doer`, in order.
    pub(crate) fn stops<L: HasTerms + ?Sized, P: ?Sized>(
        &self,
        layer: &L,
        body: Viewed<'_, P>,
        ours: (Sym, &Place),
        call: &CallReach,
    ) -> Vec<Stop> {
        let site = match body.0 {
            Viewing::Sound(opened) => (call.site.call())
                .and_then(|one| opened.terms.term(one.term).as_call())
                .and_then(|one| Site::read(layer, self, ours, one)),
            Viewing::Unsound(_) => None,
        };
        let Some(site) = site else {
            return vec![Stop {
                ended: 1,
                writes: call.writes.clone(),
                within: Vec::new(),
            }];
        };
        self.stops_of(layer, &site, &[])
    }

    /// Each point at which a cut may stop the call `site`, in order.
    pub(crate) fn stops_of_site<L: HasTerms + ?Sized>(&self, layer: &L, site: &Site) -> Vec<Stop> {
        self.stops_of(layer, site, &[])
    }

    /// As [`Self::stops`], of the call `site`, made within calls of `above`.
    fn stops_of<L: HasTerms + ?Sized>(
        &self,
        layer: &L,
        site: &Site,
        above: &[Callee],
    ) -> Vec<Stop> {
        let callee = site.callee;
        let writes = site.carry(self.signature(callee).writes(), true);
        // Effects that call each other are an error of their own.
        let doer = callee.doer().filter(|_| !above.contains(&callee));
        let list = doer.map(|doer| (doer, self.list_of(layer, doer)));
        let mut stops: Vec<Stop> = Vec::new();
        let (mut ended, mut wrote) = (0, Reach::NOTHING);
        if let Some((doer, EffectCalls::Calls(list))) = list {
            let above: Vec<Callee> = above.iter().copied().chain([callee]).collect();
            for (nth, call) in list.into_iter().enumerate() {
                let within = call.and_then(|(_, call)| {
                    let here = Site::read(layer, self, (doer.symbol(), &Place::doer()), call);
                    here.ok_or_else(|| ReachesAll::failed(doer.symbol()))
                });
                let each = match within {
                    Ok(here) => self.stops_of(layer, &here.through(site), &above),
                    Err(why) => vec![Stop {
                        ended: 1,
                        writes: Reach::all(why),
                        within: Vec::new(),
                    }],
                };
                let (had, before) = (ended, wrote.clone());
                for stop in each {
                    ended = had + stop.ended;
                    wrote = before.clone();
                    wrote.join(stop.writes);
                    let is_whole = stop.within.is_empty();
                    let here = StopsIn {
                        doer,
                        ended: nth + usize::from(is_whole),
                    };
                    stops.push(Stop {
                        ended,
                        writes: wrote.clone(),
                        within: std::iter::once(here).chain(stop.within).collect(),
                    });
                }
            }
            // Where it writes nothing of its own, the last call it makes leaves what it does.
            let is_left = |place: &Place| !wrote.touches(|one| one.holds(place));
            if !writes.touches(is_left) {
                stops.pop();
            }
        }
        stops.push(Stop {
            ended: ended + 1,
            writes,
            within: Vec::new(),
        });
        stops
    }

    /// What the terms `terms` of `body`, whose declaration is `owner` and
    /// whose instance is `doer`, read, through each call they make.
    /// A body that holds an error says nothing of any place: its error is the finding.
    pub(crate) fn reads<L: HasTerms + ?Sized, P: ?Sized>(
        &self,
        layer: &L,
        body: Viewed<'_, P>,
        (owner, doer): (Sym, &Place),
        terms: &[TermId],
    ) -> Reach {
        let Viewing::Sound(opened) = body.0 else {
            return Reach::NOTHING;
        };
        let terms = terms.iter().map(|term| opened.terms.term(*term));
        self.reads_of(layer, (owner, doer), terms)
    }

    /// What `terms`, each of a sound body, read, through each call they make.
    pub(crate) fn reads_of<'t, L: HasTerms + ?Sized>(
        &self,
        layer: &L,
        (owner, doer): (Sym, &Place),
        terms: impl IntoIterator<Item = TermRef<'t>>,
    ) -> Reach {
        let mut walker = Walker::new(layer, self, owner, doer);
        for term in terms {
            walker.value(term);
        }
        self.settle(walker.out).0
    }

    /// Whether `terms`, each of a sound body, name no place that a step may change, at any depth.
    /// A function of the design with no body names those that the rules under it do.
    pub(crate) fn name_no_place<'l, L: HasTerms + ?Sized>(
        &self,
        layer: &'l L,
        mut terms: Vec<TermRef<'l>>,
    ) -> bool {
        let (vocab, symbols) = (layer.vocab(), layer.signed().names().symbols());
        let is_fixed =
            |of: FnId| symbols.is_design(of) || vocab.computes(of) || vocab.reads_model(of);
        let (mut types, mut seen) = (BTreeSet::new(), BTreeSet::new());
        while let Some(term) = terms.pop() {
            if term.reads_state() || !term.extent().one_state() {
                return false;
            }
            terms.extend(layer.conditions_named(term, &mut types));
            for call in term.calls() {
                let callee = call.callee;
                if callee.fn_id().is_some_and(|of| self.reads_held(of))
                    && call.args().any(|arg| self.is_held_ty(layer, arg.ty()))
                {
                    return false;
                }
                if !seen.insert(callee) {
                    continue;
                }
                match callee.callable().map(|of| layer.bodies().open(of)) {
                    Some(Err(_)) => return false,
                    Some(Ok(Some(body))) => terms.extend(body.roots()),
                    Some(Ok(None)) | None => {
                        if !callee.fn_id().is_none_or(is_fixed) {
                            return false;
                        }
                        let under = self.try_signature(callee).into_iter();
                        let rules = under.flat_map(Footprint::rules);
                        for rule in rules.filter_map(|rule| layer.bodies().sound(*rule)) {
                            terms.extend(rule.when().into_iter().chain([rule.then()]));
                        }
                    }
                }
            }
        }
        true
    }

    /// What the calls of effects and ops the terms `terms` of `body` make
    /// write: a rule on an op served makes each it states.
    pub(crate) fn writes<L: HasTerms + ?Sized, P: ?Sized>(
        &self,
        layer: &L,
        body: Viewed<'_, P>,
        (owner, doer): (Sym, &Place),
        terms: &[TermId],
    ) -> Reach {
        let Viewing::Sound(opened) = body.0 else {
            return Reach::all(ReachesAll::failed(owner));
        };
        let sound = opened.terms;
        let mut walker = Walker::new(layer, self, owner, doer);
        for term in terms {
            for call in sound.term(*term).step_effects(layer.signed()).0 {
                walker.call(call);
            }
        }
        self.settle(walker.out).1
    }

    /// What a draft reads and writes once each call it makes is carried
    /// through its callee's signature.
    fn settle(&self, drafted: Drafted) -> (Reach, Reach) {
        let (mut reads, mut writes) = (drafted.reads, drafted.writes);
        reads.join(drafted.after);
        for site in &drafted.sites {
            let callee = self.signature(site.callee);
            reads.join(site.carry(&callee.reads, false));
            writes.join(site.carry(&callee.writes, true));
        }
        (reads, writes)
    }

    /// The places stated in some state by a call of `callee`: its own stated
    /// places, and for a provider's definition, those of its op's contract too.
    pub(crate) fn call_stated(&self, sigs: fair_types::Signatures<'_>, callee: Callee) -> Reach {
        let mut stated = self.signature(callee).stated.clone();
        if let Some((op, Some(_))) = callee.stepped_on_value(sigs)
            && let Some(contract) = self.try_signature(Provided::Contract(op).callee(true))
        {
            stated.join(contract.stated.clone());
        }
        stated
    }

    /// The places stated in some state by `rules`, read in `doer`, including
    /// calls those rules make.
    pub(crate) fn stated_by_rules<L: HasTerms + ?Sized>(
        &self,
        layer: &L,
        doer: &Place,
        rules: impl IntoIterator<Item = RuleId>,
    ) -> Reach {
        let mut stated = Reach::NOTHING;
        let mut sites = Vec::new();
        for rule in rules {
            stated_in_rule(
                layer,
                self,
                rule.symbol(),
                doer,
                rule,
                true,
                &mut stated,
                &mut sites,
            );
        }
        let sigs = layer.signed().sigs();
        for site in &sites {
            let callee_stated = self.call_stated(sigs, site.callee);
            stated.join(site.carry(&callee_stated, true));
        }
        stated
    }

    /// The signatures of `layer`'s own functions, effects and ops, whose
    /// calls of std's read those of what `base` stands on.
    pub(crate) fn of<L: HasTerms>(layer: &L, applied: &Applied, base: &StageGround) -> Self {
        let mut effects = Effects::start(base, |std| &std.model().effects);
        {
            let own = effects.0.own_mut();
            let vocab = layer.vocab();
            own.held_records = super::held::marked_decls(layer, applied, vocab.held, RecordId::of);
            own.reads_held_fns =
                super::held::marked_decls(layer, applied, vocab.reads_held, FnId::of);
        }
        let (aliases, shared) = effects.canonical_held_map(layer, applied);
        {
            let own = effects.0.own_mut();
            own.canonical_held = aliases;
            own.shared_held_paths = shared;
        }
        let symbols = layer.signed().names().symbols();
        let sigs = layer.signed().sigs();
        let mut rules: BTreeMap<Callee, Vec<RuleId>> = BTreeMap::new();
        let mut allows: BTreeMap<Callee, Vec<RuleId>> = BTreeMap::new();
        let mut contract_rules: BTreeMap<Callee, Vec<RuleId>> = BTreeMap::new();
        for (_, viewed) in layer.bodies().each::<RuleId>() {
            let rule = viewed.parts();
            // One graded `may` allows a value and promises none.
            let of = match rule.parts.binds() {
                Some(_) => &mut rules,
                None => &mut allows,
            };
            if let Some(stands) = rule.parts.callee() {
                of.entry(stands).or_default().push(rule.parts.rule);
            } else if matches!(rule.parts.stands(), RuleStands::Design) {
                for op in rule.parts.ops() {
                    if is_contract_rule(layer, viewed, op) {
                        let made = sigs.of(op).is_ok_and(fair_types::OpSig::made);
                        contract_rules
                            .entry(Provided::Contract(op).callee(made))
                            .or_default()
                            .push(rule.parts.rule);
                    }
                }
            }
        }
        let callees = (symbols.ids()).flat_map(|sym| Provided::calls(sym, sigs));
        let mut drafts: Vec<(Callee, Drafted)> = callees
            .map(|callee| (callee, Drafted::of(layer, &effects, callee).finish(true)))
            .collect();
        for (callee, drafted) in &mut drafts {
            if let Some(stated) =
                Drafted::stated(layer, &effects, applied, *callee, rules.get(callee))
            {
                *drafted = stated.finish(true);
            }
            let all_rules = rules
                .get(callee)
                .into_iter()
                .flatten()
                .chain(allows.get(callee).into_iter().flatten())
                .chain(contract_rules.get(callee).into_iter().flatten())
                .copied();
            seed_stated(layer, &effects, applied, *callee, drafted, all_rules);
        }
        propagate_drafts(&effects, sigs, &mut drafts);
        let own = drafts.into_iter().map(|(id, drafted)| {
            let signature = Footprint {
                reads: drafted.reads,
                writes: drafted.writes,
                stated: drafted.stated,
                declared_writes: drafted.declared_writes,
                rules: rules.remove(&id).unwrap_or_default(),
                allows: allows.remove(&id).unwrap_or_default(),
                does: drafted.does,
                step: step_of(layer, applied, id),
            };
            (id, signature)
        });
        effects.0.own_mut().own = own.collect();
        effects
    }
}

/// Seeds `drafted.stated` and `drafted.rule_sites` from `callee`'s own rules and `step_of`.
fn seed_stated<L: HasTerms>(
    layer: &L,
    effects: &Effects,
    applied: &Applied,
    callee: Callee,
    drafted: &mut Drafted,
    all_rules: impl Iterator<Item = RuleId>,
) {
    if !callee.makes_step() {
        return;
    }
    let makes_calls = drafted.does.is_empty();
    for rule in all_rules {
        stated_in_rule(
            layer,
            effects,
            callee.symbol(),
            &Place::doer(),
            rule,
            makes_calls,
            &mut drafted.stated,
            &mut drafted.rule_sites,
        );
    }
    let sigs = layer.signed().sigs();
    if let Some(step) = step_of(layer, applied, callee)
        && let Some(effect) = callee.effect()
        && let Ok(esig) = sigs.of(effect)
        && let Some(&p0) = esig.params.first()
        && let Ok(msig) = sigs.of(step.machine)
        && let Ok(line) = &msig.line
    {
        drafted
            .stated
            .add(Place::at_fields(Root::of_param(p0), &line.fields));
    }
}

/// Propagates reads, writes, and stated places to fixpoint across `drafts`.
fn propagate_drafts(
    effects: &Effects,
    sigs: fair_types::Signatures<'_>,
    drafts: &mut [(Callee, Drafted)],
) {
    let index: BTreeMap<Callee, usize> = (drafts.iter().enumerate())
        .map(|(at, (id, _))| (*id, at))
        .collect();
    let stated_of = |callee: Callee, drafts: &[(Callee, Drafted)]| -> Reach {
        let mut out = index.get(&callee).map_or_else(
            || effects.signature(callee).stated.clone(),
            |own| drafts[*own].1.stated.clone(),
        );
        if let Some((op, Some(_))) = callee.stepped_on_value(sigs) {
            let contract = Provided::Contract(op).callee(true);
            let extra = index.get(&contract).map_or_else(
                || {
                    effects
                        .try_signature(contract)
                        .map_or(Reach::NOTHING, |sig| sig.stated.clone())
                },
                |own| drafts[*own].1.stated.clone(),
            );
            out.join(extra);
        }
        out
    };
    loop {
        let mut grew = false;
        for at in 0..drafts.len() {
            let track_stated = drafts[at].0.makes_step();
            for nth in 0..drafts[at].1.sites.len() {
                let site = &drafts[at].1.sites[nth];
                let (reads, writes) = index.get(&site.callee).map_or_else(
                    || {
                        let std = effects.signature(site.callee);
                        (&std.reads, &std.writes)
                    },
                    |own| (&drafts[*own].1.reads, &drafts[*own].1.writes),
                );
                let stated = track_stated.then(|| {
                    let callee_stated = stated_of(site.callee, drafts);
                    site.carry(&callee_stated, true)
                });
                let (reads, writes) = (site.carry(reads, false), site.carry(writes, true));
                let caller = &mut drafts[at].1;
                grew |= caller.reads.join(reads);
                grew |= caller.writes.join(writes);
                if let Some(stated) = stated {
                    grew |= caller.stated.join(stated);
                }
            }
            if track_stated {
                for nth in 0..drafts[at].1.rule_sites.len() {
                    let site = &drafts[at].1.rule_sites[nth];
                    let callee_stated = stated_of(site.callee, drafts);
                    let stated = site.carry(&callee_stated, true);
                    grew |= drafts[at].1.stated.join(stated);
                }
            }
        }
        if !grew {
            break;
        }
    }
}

/// A call of a function, an effect or an op in a body, with the place
/// each argument is where it is one.
#[derive(Clone, Debug)]
pub struct Site {
    callee: Callee,
    args: Vec<(Passed, Option<Place>)>,
    /// The instance of the body the call is written in.
    doer: Place,
    at: NodeRef,
}

impl Site {
    /// The call `call`, whose declaration is `owner` and whose instance is
    /// `doer`, makes.
    #[must_use]
    pub fn of(model: &Modelled, ours: (Sym, &Place), call: CallRef<'_>) -> Option<Site> {
        Site::read(model, &model.model.effects, ours, call)
    }

    fn read<L: HasTerms + ?Sized>(
        layer: &L,
        effects: &Effects,
        (owner, doer): (Sym, &Place),
        call: CallRef<'_>,
    ) -> Option<Site> {
        let mut walker = Walker::new(layer, effects, owner, doer);
        walker.call(call);
        walker.out.sites.pop()
    }

    /// The call of `callee` at `at` in a body whose instance is `doer`, each
    /// thing it is given with its place of `args`, where it is one.
    #[must_use]
    pub const fn given(
        (callee, at): (Callee, NodeRef),
        doer: Place,
        args: Vec<(Passed, Option<Place>)>,
    ) -> Site {
        Site {
            callee,
            args,
            doer,
            at,
        }
    }

    /// What it calls.
    pub(crate) const fn callee(&self) -> Callee {
        self.callee
    }

    /// Where the call is written.
    pub(crate) const fn at(&self) -> NodeRef {
        self.at
    }

    /// The call, made where the parameters of the body it is written in
    /// are the arguments of `outer`: each argument's place as the outer
    /// call's caller names it.
    #[must_use]
    pub fn through(&self, outer: &Site) -> Site {
        let args = self.args.iter().map(|(param, place)| {
            let place =
                (place.as_ref()).and_then(|place| place.called(&outer.doer, &outer.args).place());
            (*param, place)
        });
        // A call's instance is never a parameter's.
        let doer =
            (self.doer.called(&outer.doer, &[]).place()).unwrap_or_else(|| self.doer.clone());
        Site {
            callee: self.callee,
            args: args.collect(),
            doer,
            at: self.at,
        }
    }

    /// What the call reaches of what its callee reaches, `writes` being
    /// whether it is what the callee writes.
    #[must_use]
    pub fn carry(&self, callee: &Reach, writes: bool) -> Reach {
        let Some(set) = callee.places() else {
            return callee.clone();
        };
        let mut out = Reach::NOTHING;
        for place in set {
            let at_call = place.called(&self.doer, &self.args);
            if at_call.opens(writes) {
                out.everything(ReachesAll::not_a_place(self.at));
            }
            if let Some(place) = at_call.place() {
                out.add(place);
            }
        }
        out
    }

    /// Each thing the call touches of what its callee reaches.
    pub(crate) fn touches(&self, callee: &Reach) -> Vec<Touch> {
        let Some(set) = callee.places() else {
            return vec![Touch::Somewhere];
        };
        let each = set.iter().filter_map(|place| {
            let given = (self.args.iter()).position(|(of, _)| place.root().passed() == Some(*of));
            match place.called(&self.doer, &self.args) {
                Called::At(place) => Some(Touch::At(place)),
                Called::Declared => None,
                Called::NoPlace | Called::NoArg => {
                    Some(given.map_or(Touch::Somewhere, Touch::Given))
                }
            }
        });
        each.collect()
    }
}

/// One thing that a call touches of what its callee reads or writes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Touch {
    /// This place.
    At(Place),
    /// What its argument of this number is, which names no place.
    Given(usize),
    /// Some place, which nothing says.
    Somewhere,
}

/// What a call touches.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Touches {
    /// What it reads.
    pub reads: Vec<Touch>,
    /// What it writes.
    pub writes: Vec<Touch>,
}

/// A signature as its own body gives it, before its calls are followed.
#[derive(Debug)]
struct Drafted {
    reads: Reach,
    after: Reach,
    writes: Reach,
    stated: Reach,
    declared_writes: Reach,
    sites: Vec<Site>,
    rule_sites: Vec<Site>,
    does: Vec<CallSite>,
}

impl Drafted {
    /// Reaching `reads` and `writes`, with no call to follow.
    fn leaf(reads: Reach, writes: Reach) -> Drafted {
        let declared_writes = writes.clone();
        Drafted {
            reads,
            after: Reach::NOTHING,
            writes,
            stated: Reach::NOTHING,
            declared_writes,
            sites: Vec::new(),
            rule_sites: Vec::new(),
            does: Vec::new(),
        }
    }

    /// Joins primed (after-step) reads into `reads` when `with_after` is true.
    fn finish(mut self, with_after: bool) -> Drafted {
        if with_after {
            self.reads.join(self.after);
            self.after = Reach::NOTHING;
        }
        self
    }

    /// What a framed doer (`effect` or framed inherent `op`) reads, writes, and calls.
    fn of_doer<L: HasTerms + ?Sized>(
        layer: &L,
        effects: &Effects,
        doer: Doer,
        symbol: Sym,
    ) -> Drafted {
        let failed = Reach::all(ReachesAll::failed(symbol));
        let opened = match layer.bodies().open(doer) {
            Ok(Some(opened)) => opened,
            Ok(None) => {
                return match layer.signed().names().symbols().broken(symbol) {
                    Some(_) => Drafted::leaf(failed.clone(), failed),
                    None => Drafted::leaf(Reach::NOTHING, Reach::NOTHING),
                };
            }
            Err(_) => return Drafted::leaf(failed.clone(), failed),
        };
        let mut walker = Walker::new(layer, effects, symbol, &Place::doer());
        walker.effect(symbol, opened.terms, opened.parts);
        walker.out
    }

    /// What a callable whose body is `body` reads, and the calls it makes. A
    /// value the body leaves to choose is one for each set of arguments, so
    /// such a body reads the whole value of each, which `given` lists.
    fn of_body<L: HasTerms + ?Sized>(
        layer: &L,
        effects: &Effects,
        symbol: Sym,
        body: TermRef<'_>,
        given: impl FnOnce() -> Reach,
    ) -> Drafted {
        let mut walker = Walker::new(layer, effects, symbol, &Place::doer());
        walker.value(body);
        if body.has_choice() {
            walker.out.reads.join(given());
        }
        walker.out
    }

    /// What a function, an inherent op or a definition with no body reads, where its own
    /// rules `rules` state it or std gives it: its arguments, and what those rules and the
    /// conditions of the type of what it gives read. None for any other callee, and for a
    /// function the world gives, whose value a step may change.
    fn stated<L: HasTerms>(
        layer: &L,
        effects: &Effects,
        applied: &Applied,
        callee: Callee,
        rules: Option<&Vec<RuleId>>,
    ) -> Option<Drafted> {
        let (symbol, bodies) = (callee.symbol(), layer.bodies());
        let sigs = layer.signed().sigs();
        if callee.makes_step() || !matches!(bodies.open(callee.callable()?), Ok(None)) {
            return None;
        }
        let (args, result, mut promised) = match callee {
            Callee::Fn(function) => {
                let vocab = layer.vocab();
                let observed = |of| applied.carries(Holder::Decl(symbol), of);
                if vocab.observed.is_some_and(observed)
                    || vocab.gives.function(function).is_some()
                    || vocab.ops.role(symbol).is_some()
                {
                    return None;
                }
                let sig = sigs.of(function).ok()?;
                let is_design = layer.signed().names().symbols().is_design(function);
                let reads_held = effects.reads_held(function);
                let args = if reads_held {
                    reads_held_params(layer, effects, function, &sig.params)
                } else {
                    values(&sig.params)
                };
                // A function of std can name no place of the design.
                (args, sig.result, !is_design || reads_held)
            }
            Callee::Method(method) => {
                let sig = sigs.of(method).ok()?;
                (own(&sig.params), sig.result, true)
            }
            Callee::Provided(provided) => {
                let sig = provided.op(sigs).and_then(|op| sigs.of(op)).ok()?;
                let result = sig.result.as_ref().map(|result| result.ty);
                (contract(layer, provided, symbol).reads, result, true)
            }
            Callee::Made(_) => return None,
        };
        let mut walker = Walker::new(layer, effects, symbol, &Place::doer());
        walker.out.reads.join(args);
        for condition in layer.conditions_of(result.into_iter().collect(), &mut walker.types) {
            walker.value(condition);
        }
        for rule in rules.into_iter().flatten() {
            let viewed = bodies.view(*rule)?;
            if bodies.route(viewed).promises().is_empty() {
                continue;
            }
            let contract = bodies.sound(*rule)?;
            for term in contract.when().into_iter().chain([contract.then()]) {
                walker.value(term);
            }
            promised = true;
        }
        promised.then_some(walker.out)
    }

    /// What `callee`'s own line and body read and write, and the calls they make.
    fn of<L: HasTerms + ?Sized>(layer: &L, effects: &Effects, callee: Callee) -> Drafted {
        let symbol = callee.symbol();
        match callee {
            // One that holds an error has no value: what rests on it says so where it stands,
            // and what it would have read is no place of the caller's.
            Callee::Fn(function) => {
                let Ok(sig) = layer.signed().sigs().of(function) else {
                    return Drafted::leaf(Reach::NOTHING, Reach::NOTHING);
                };
                let reads_held = effects.reads_held(function);
                let callable = match layer.bodies().open(function) {
                    Ok(Some(callable)) => callable,
                    Ok(None) => {
                        let reads = leaf(layer, effects, function, &sig.params);
                        return Drafted::leaf(reads, Reach::NOTHING);
                    }
                    Err(_) => return Drafted::leaf(own(&sig.params), Reach::NOTHING),
                };
                let mut drafted = Drafted::of_body(layer, effects, symbol, callable.root(), || {
                    if reads_held {
                        reads_held_params(layer, effects, function, &sig.params)
                    } else {
                        values(&sig.params)
                    }
                });
                if reads_held {
                    drafted
                        .reads
                        .join(reads_held_params(layer, effects, function, &sig.params));
                }
                drafted
            }
            Callee::Method(method) => {
                let Ok(sig) = layer.signed().sigs().of(method) else {
                    return Drafted::leaf(Reach::NOTHING, Reach::NOTHING);
                };
                let Ok(Some(callable)) = layer.bodies().open(Callable::Method(method)) else {
                    return Drafted::leaf(own(&sig.params), Reach::NOTHING);
                };
                Drafted::of_body(layer, effects, symbol, callable.root(), || {
                    values(&sig.params)
                })
            }
            Callee::Made(made) => match made {
                StepMade::Op(op) => Drafted::leaf(Reach::all(ReachesAll::op(op)), Reach::NOTHING),
                StepMade::Effect(effect) => {
                    Drafted::of_doer(layer, effects, Doer::Effect(effect), symbol)
                }
                StepMade::Method(method) => {
                    Drafted::of_doer(layer, effects, Doer::Method(method), symbol)
                }
                StepMade::Provided(provided) => {
                    let failed = Reach::all(ReachesAll::failed(symbol));
                    let Some(answer) = provided.answer() else {
                        return contract(layer, provided, symbol);
                    };
                    match layer.bodies().open(Doer::Answer(answer)) {
                        Ok(Some(opened)) => {
                            let mut walker = Walker::new(layer, effects, symbol, &Place::doer());
                            walker.effect(symbol, opened.terms, opened.parts);
                            walker.out
                        }
                        Ok(None) => contract(layer, provided, symbol),
                        Err(_) => Drafted::leaf(failed.clone(), failed),
                    }
                }
            },
            Callee::Provided(provided) => {
                let Some(answer) = provided.answer() else {
                    return contract(layer, provided, symbol);
                };
                match layer.bodies().open(Callable::Answer(answer)) {
                    Ok(Some(callable)) => {
                        let given = || contract(layer, provided, symbol).reads;
                        Drafted::of_body(layer, effects, symbol, callable.root(), given)
                    }
                    Ok(None) | Err(_) => contract(layer, provided, symbol),
                }
            }
        }
    }
}

/// What a call of an op on a value reads and writes by the op's line: the
/// value and its inputs, and the places its `writes` names.
fn contract<L: HasTerms + ?Sized>(layer: &L, provided: Provided, symbol: Sym) -> Drafted {
    let sigs = layer.signed().sigs();
    let Ok(sig) = provided.op(sigs).and_then(|op| sigs.of(op)) else {
        let failed = Reach::all(ReachesAll::failed(symbol));
        return Drafted::leaf(failed.clone(), failed);
    };
    let read = std::iter::once(Root::ANSWERING)
        .chain((0..sig.inputs.len()).map(Root::input))
        .map(|root| Place::at(root, &[]));
    let reads = Reach::of_places(read.collect());
    let written = sig.writes.iter().map(Place::of_op);
    Drafted::leaf(reads, Reach::of_places(written.collect()))
}

impl Place {
    /// The place an op's `writes` names, as a call of the op on a value reads it.
    pub(crate) fn of_op(place: &OpPlace) -> Place {
        match place.input() {
            None => Place::at(Root::ANSWERING, &[]),
            Some((index, fields)) => Place::at_fields(Root::input(index), fields),
        }
    }
}

/// How a walk reads a term whose value may turn on more than the places it names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reading {
    /// It may read every place.
    Whole,
    /// A call that a step makes reads what its callee names of what it is given.
    Named,
    /// It reads the places it says something of, and never every place: with those it names,
    /// each value that a call is given and what the type of each value in it reads.
    Said,
}

/// The places that the terms `terms` of `body`, whose declaration is `owner` and whose
/// instance is `doer`, say something of, and each call in them. A body that holds an error
/// says nothing of any place.
pub(crate) fn said<P: ?Sized>(
    model: &Modelled,
    body: Viewed<'_, P>,
    (owner, doer): (Sym, &Place),
    terms: impl Iterator<Item = TermId>,
) -> (Reach, Vec<Site>) {
    let Viewing::Sound(opened) = body.0 else {
        return (Reach::NOTHING, Vec::new());
    };
    let mut walker = Walker::new(model, &model.model.effects, owner, doer);
    walker.reading = Reading::Said;
    for term in terms {
        walker.value(opened.terms.term(term));
    }
    let out = walker.out.finish(true);
    (out.reads, out.sites)
}

/// The place `term` names before the step: a var, instance or parameter path,
/// or a declared store value (canonicalized when sharing a static key path).
pub(crate) fn named_place(effects: &Effects, term: TermRef<'_>, doer: &Place) -> Option<Place> {
    term.place()
        .and_then(|path| Place::of(&path, doer))
        .or_else(|| term.refers().and_then(ValueId::of).map(Place::of_store))
        .map(|place| effects.canon_place(place))
}

/// The places `terms` read before the step, and the calls they make or read.
pub(crate) fn named_terms<'t>(
    model: &Modelled,
    (owner, doer): (Sym, &Place),
    terms: impl IntoIterator<Item = TermRef<'t>>,
) -> (Reach, Vec<Site>) {
    let mut walker = Walker::new(model, &model.model.effects, owner, doer);
    walker.reading = Reading::Named;
    for term in terms {
        walker.value(term);
    }
    (walker.out.reads, walker.out.sites)
}

/// What a call's non-place arguments read before the step, any calls inside
/// those arguments, and the call's own site.
pub(crate) fn named_call(
    model: &Modelled,
    (owner, doer): (Sym, &Place),
    call: CallRef<'_>,
) -> (Reach, Vec<Site>, Option<Site>) {
    let mut walker = Walker::new(model, &model.model.effects, owner, doer);
    walker.reading = Reading::Named;
    walker.call(call);
    let site = walker.out.sites.pop();
    (walker.out.reads, walker.out.sites, site)
}

/// The places that a call of `callee`, of which `rules` say what it does,
/// names, or says something of, as `reading` has it, and each call it makes or
/// reads. A function that nothing describes is a value of what it is given, and
/// what an op of another component reads is no place of the caller's.
pub(crate) fn named(
    model: &Modelled,
    (callee, reading): (Callee, Reading),
    rules: impl Iterator<Item = RuleId>,
) -> (Reach, Vec<Site>) {
    let effects = &model.model.effects;
    let symbol = callee.symbol();
    let mut walker = Walker::new(model, effects, symbol, &Place::doer());
    walker.reading = reading;
    if matches!(callee, Callee::Made(StepMade::Op(_))) {
        return (Reach::NOTHING, Vec::new());
    }
    let mut has_body = false;
    if callee.makes_step() || reading == Reading::Said {
        for viewed in rules.filter_map(|rule| model.bodies().view(rule)) {
            has_body = true;
            let parts = &viewed.parts().parts;
            for term in parts.when.into_iter().chain([parts.then]) {
                walker.value(viewed.built().term(term));
            }
        }
    }
    if callee.makes_step() {
        let mut written_params = Vec::new();
        match callee.doer().map(|doer| model.bodies().open(doer)) {
            Some(Ok(Some(opened))) => {
                for entry in &opened.parts.does {
                    has_body = true;
                    match entry.call() {
                        Some(term) => walker.value(opened.terms.term(term)),
                        None => walker.may_read_all(ReachesAll::unwind(symbol)),
                    }
                }
                if !has_body {
                    for term in opened.reads() {
                        match walker.named(term) {
                            Some(place) => _ = walker.out.reads.add(place),
                            None => walker.may_read_all(ReachesAll::not_a_place(term.at())),
                        }
                    }
                    written_params.extend(
                        opened
                            .writes()
                            .filter_map(|term| walker.named(term)?.root().passed()),
                    );
                }
            }
            Some(Err(_)) => walker.may_read_all(ReachesAll::failed(symbol)),
            Some(Ok(None)) | None => {}
        }
        if !has_body && !matches!(callee, Callee::Made(StepMade::Provided(_))) {
            for passed in callee.passes(model.signed().sigs()).unwrap_or_default() {
                let listed = walker
                    .out
                    .reads
                    .places()
                    .is_some_and(|set| set.iter().any(|p| p.root().passed() == Some(passed)));
                if !written_params.contains(&passed) && !listed {
                    walker.out.reads.add(Place::passed(passed).by_value());
                }
            }
        }
        let out = walker.out.finish(reading == Reading::Said);
        return (out.reads, out.sites);
    }
    let reads_held = callee.fn_id().filter(|&of| effects.reads_held(of));
    match callee.callable().map(|of| model.bodies().open(of)) {
        Some(Ok(Some(body))) => walker.value(body.root()),
        Some(Err(_)) => walker.may_read_all(ReachesAll::failed(symbol)),
        Some(Ok(None)) | None => {
            let history =
                |of| matches!(model.vocab().gives.function(of), Some(GivenFn::History(_)));
            if let Some(of) = callee.fn_id().filter(|of| history(*of)) {
                walker.may_read_all(ReachesAll::history(of));
            }
            if reads_held.is_none() {
                let is_computed = (callee.fn_id()).is_some_and(|of| model.vocab().computes(of));
                for passed in callee.passes(model.signed().sigs()).unwrap_or_default() {
                    let place = Place::passed(passed);
                    let read = if is_computed { place.by_value() } else { place };
                    walker.out.reads.add(read);
                }
            }
        }
    }
    if let Some(of) = reads_held
        && let Ok(sig) = model.signed().sigs().of(of)
    {
        walker
            .out
            .reads
            .join(reads_held_params(model, effects, of, &sig.params));
    }
    let out = walker.out.finish(reading == Reading::Said);
    (out.reads, out.sites)
}

/// Each of the parameters `params`, read whole.
fn own(params: &[ParamId]) -> Reach {
    Reach::of_places(params.iter().copied().map(Place::param).collect())
}

/// The value of each of the parameters `params`.
fn values(params: &[ParamId]) -> Reach {
    let each = params.iter().copied().map(Place::param);
    Reach::of_places(each.map(Place::by_value).collect())
}

/// What a `reads_held` function reads of its parameters: `Part::Read(function)` of
/// each held-typed parameter, and the value alone of each other parameter.
fn reads_held_params<L: HasTerms + ?Sized>(
    layer: &L,
    effects: &Effects,
    function: FnId,
    params: &[ParamId],
) -> Reach {
    let sigs = layer.signed().sigs();
    let places = params.iter().copied().map(|param| {
        let place = Place::param(param);
        let is_held = sigs
            .of(param)
            .ok()
            .is_some_and(|&ty| effects.is_held_ty(layer, ty));
        if is_held {
            place.under(&[Part::Read(function)])
        } else {
            place.by_value()
        }
    });
    Reach::of_places(places.collect())
}

/// What a function with no body reads: what the checker gives says.
fn leaf<L: HasTerms + ?Sized>(
    layer: &L,
    effects: &Effects,
    function: FnId,
    params: &[ParamId],
) -> Reach {
    let vocab = layer.vocab();
    if vocab.ops.role(function.symbol()).is_some() {
        return values(params);
    }
    if effects.reads_held(function) {
        return reads_held_params(layer, effects, function, params);
    }
    match vocab.gives.function(function) {
        // The checker computes it from the values it is given.
        Some(GivenFn::CoreNative(_) | GivenFn::Native { .. }) => values(params),
        Some(GivenFn::Model(_)) => Reach::NOTHING,
        Some(GivenFn::History(_)) => Reach::all(ReachesAll::history(function)),
        None => Reach::all(ReachesAll::undescribed(function)),
    }
}

/// The calls of a `do` list.
fn does(body: &Terms, list: &[Does]) -> Vec<CallSite> {
    let each = list.iter().map(|one| match one.call() {
        None => CallSite::UNWIND,
        Some(term) => {
            if let Some(call) = body.term(term).as_call() {
                CallSite::call_of(call.callee, term)
            } else {
                CallSite::failed(term)
            }
        }
    });
    each.collect()
}

/// Reads a sound body's terms into a draft.
struct Walker<'l, L: ?Sized> {
    layer: &'l L,
    effects: &'l Effects,
    owner: Sym,
    /// The instance the body reads.
    doer: Place,
    reading: Reading,
    /// Each type whose conditions it read.
    types: BTreeSet<TyId>,
    out: Drafted,
}

impl<'l, L: HasTerms + ?Sized> Walker<'l, L> {
    fn new(layer: &'l L, effects: &'l Effects, owner: Sym, doer: &Place) -> Self {
        Walker {
            layer,
            effects,
            owner,
            doer: doer.clone(),
            reading: Reading::Whole,
            types: BTreeSet::new(),
            out: Drafted::leaf(Reach::NOTHING, Reach::NOTHING),
        }
    }

    /// What is read may be every place, for `why`.
    fn may_read_all(&mut self, why: ReachesAll) {
        if self.reading != Reading::Said {
            self.out.reads.everything(why);
        }
    }

    /// The place `term` names: a place it reads, or what the store's
    /// value it is holds.
    fn named(&self, term: TermRef<'_>) -> Option<Place> {
        named_place(self.effects, term, &self.doer)
    }

    /// Reads what an effect's line names and the calls of its `do` list.
    fn effect(&mut self, effect: Sym, sound: &Terms, parts: &EffectParts) {
        for (terms, writes) in [(&parts.reads, false), (&parts.writes, true)] {
            for term in terms {
                let term = sound.term(*term);
                let named = self.named(term);
                if writes {
                    match &named {
                        Some(place) => {
                            self.out.declared_writes.add(place.clone());
                        }
                        None => {
                            self.out
                                .declared_writes
                                .everything(ReachesAll::not_a_place(term.at()));
                        }
                    }
                }
                let into = if writes {
                    &mut self.out.writes
                } else {
                    &mut self.out.reads
                };
                // A record written whole splits into its fields; a held thing
                // splits into the `reads_held` functions that take its type.
                let is_held = named.as_ref().is_some_and(Place::is_stored)
                    || self.effects.is_held_ty(self.layer, term.ty());
                let split: Vec<Part> = if is_held {
                    self.effects
                        .reads_held_for(self.layer, term.ty())
                        .into_iter()
                        .map(Part::Read)
                        .collect()
                } else {
                    let ty = self.layer.signed().types().ty(term.ty());
                    let record = ty.fields_written_apart();
                    match record
                        .and_then(|of| LaidOut::found(self.layer.signed().names().layouts(), of))
                    {
                        Some(Ok(layout)) => layout
                            .members()
                            .iter()
                            .map(|one| Part::Field(one.member))
                            .collect(),
                        Some(Err(_)) | None => Vec::new(),
                    }
                };
                match named {
                    Some(place) if !split.is_empty() => {
                        for part in split {
                            into.add(place.under(&[part]));
                        }
                    }
                    Some(place) => {
                        into.add(place);
                    }
                    None => {
                        into.everything(ReachesAll::not_a_place(term.at()));
                    }
                }
            }
        }
        for one in &parts.does {
            let Some(term) = one.call() else {
                self.out.reads.everything(ReachesAll::unwind(effect));
                self.out.writes.everything(ReachesAll::unwind(effect));
                continue;
            };
            if let Some(call) = sound.term(term).as_call() {
                self.call(call);
            }
        }
        self.out.does = does(sound, &parts.does);
    }

    /// Reads a call: the place of each argument that is one, and the
    /// terms of each other.
    fn call(&mut self, call: CallRef<'_>) {
        let callee = call.callee;
        let args = call.args();
        let Ok(given) = callee.passes(self.layer.signed().sigs()) else {
            if callee.makes_step() {
                self.may_read_all(ReachesAll::failed(callee.symbol()));
            }
            for arg in args {
                self.value(arg);
            }
            return;
        };
        let reads_held = callee.fn_id().filter(|&of| self.effects.reads_held(of));
        let mut paired = Vec::with_capacity(args.len());
        for (nth, arg) in args.enumerate() {
            let place = self.named(arg);
            if let Some(fn_id) = reads_held
                && self.effects.is_held_ty(self.layer, arg.ty())
                && !place
                    .as_ref()
                    .is_some_and(|p| p.is_stored() || p.root().passed().is_some())
            {
                for of in self.effects.held_things_of(self.layer, arg.ty()) {
                    let canon = self.effects.canonical_held(of);
                    self.out
                        .reads
                        .add(Place::at(Root::of_store(canon), &[Part::Read(fn_id)]));
                }
            }
            if place.is_none() || self.reading == Reading::Said {
                self.value(arg);
            }
            if let Some(one) = given.get(nth) {
                paired.push((*one, place));
            }
        }
        self.out.sites.push(Site {
            callee,
            args: paired,
            doer: self.doer.clone(),
            at: call.term.at(),
        });
    }

    /// Reads a term that gives a value, and the conditions of each type it names. The type of
    /// each value in it says something of that value too.
    fn value(&mut self, term: TermRef<'_>) {
        let layer = self.layer;
        let mut types = term.types_named();
        if self.reading == Reading::Said {
            types.extend(term.descendants().into_iter().map(TermRef::ty));
        }
        for condition in layer.conditions_of(types, &mut self.types) {
            self.value(condition);
        }
        let reads = term.reads();
        for place in &reads.places {
            if let Some(place) = Place::of(place, &self.doer) {
                self.out
                    .reads
                    .add(self.effects.canon_place(place).by_value());
            }
        }
        // `f'` is what the store holds under `f` after the step.
        for place in &reads.after {
            if let Some(place) = Place::of(place, &self.doer) {
                self.out.after.add(self.effects.canon_place(place));
            }
        }
        for call in reads.calls {
            self.call(call);
        }
        match reads.all {
            Some(ReadsAll::Made(_)) if self.reading != Reading::Whole => {
                let calls = term.calls_made(self.layer.signed()).into_iter();
                for (call, ..) in calls.filter(|(call, ..)| call.callee.makes_step()) {
                    self.call(call);
                }
            }
            Some(all) => self.may_read_all(ReachesAll::term(all, self.owner)),
            None => {}
        }
    }
}

/// A call of a `do` list: the term of the body that makes it, with what it calls.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Call {
    /// What is called.
    pub(crate) callee: Callee,
    /// The call's term.
    pub(crate) term: TermId,
}

/// One entry of a `do` list, as a step's calls read it: a call, `unwind`,
/// or a call that is an error. An effect's list has no gate: each call is
/// made whenever the effect is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct CallSite(CallSiteOf);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
enum CallSiteOf {
    /// A call of a function, an effect or an op.
    Call(Call),
    /// `unwind`: the undo of each effect taken, newest first.
    Unwind,
    /// A call that is an error: its term.
    Failed(TermId),
}

impl CallSite {
    /// The call of `callee` at `term`.
    pub(crate) const fn call_of(callee: Callee, term: TermId) -> CallSite {
        CallSite(CallSiteOf::Call(Call { callee, term }))
    }

    pub(crate) const UNWIND: CallSite = CallSite(CallSiteOf::Unwind);

    pub(crate) const fn failed(term: TermId) -> CallSite {
        CallSite(CallSiteOf::Failed(term))
    }

    /// The call, none for an unwind or a failed entry.
    #[must_use]
    pub(crate) const fn call(&self) -> Option<&Call> {
        match &self.0 {
            CallSiteOf::Call(call) => Some(call),
            CallSiteOf::Unwind | CallSiteOf::Failed(_) => None,
        }
    }

    /// The call's callee and term, or why an unwind or a failed entry of the
    /// list of `effect` may touch every place.
    ///
    /// # Errors
    /// Why an unwind or a failed entry reaches every place.
    pub(crate) const fn reach(&self, effect: Sym) -> Result<(Callee, TermId), ReachesAll> {
        match &self.0 {
            CallSiteOf::Call(call) => Ok((call.callee, call.term)),
            CallSiteOf::Unwind => Err(ReachesAll::unwind(effect)),
            CallSiteOf::Failed(_) => Err(ReachesAll::failed(effect)),
        }
    }

    /// The call's callee and viewed call handle in `body`, or why an entry of
    /// `owner` may touch every place.
    pub(crate) fn view<'m>(
        &self,
        body: &'m fair_terms::Terms,
        owner: Sym,
    ) -> Result<(Callee, CallRef<'m>), ReachesAll> {
        let (callee, term) = self.reach(owner)?;
        let call = body
            .term(term)
            .as_call()
            .ok_or_else(|| ReachesAll::failed(owner))?;
        Ok((callee, call))
    }
}

/// Whether `viewed` is a contract rule of `op`: stands at design level outside any
/// component, names `op`, reads no state, and makes no call except on `this`.
pub(crate) fn is_contract_rule<L: HasTerms + ?Sized>(
    layer: &L,
    viewed: Viewed<'_, KeptRule>,
    op: OpId,
) -> bool {
    let signed = layer.signed();
    let parts = &viewed.parts().parts;
    let mut terms = parts.when.into_iter().chain([parts.then]);
    let this = parts.this.local().map(|id| viewed.built().local(id));
    let is_on_this = |call: CallRef<'_>| {
        let on = call.args().next();
        on.is_some_and(|on| this.is_some_and(|this| on.is_read_of(this)))
    };
    matches!(parts.stands(), RuleStands::Design)
        && signed.names().symbols().component_of(parts.rule).is_none()
        && parts.ops().any(|one| one == op)
        && !terms.any(|term| {
            let term = viewed.built().term(term);
            let calls = term.calls_made(signed).into_iter();
            term.reads_state()
                || calls
                    .into_iter()
                    .any(|(call, made, _)| made && !is_on_this(call))
        })
}

/// Collects places stated by outcomes (`:=` / `:∈`) in `rule`'s `then`, and step-making
/// calls named in `then` when `makes_calls` holds.
#[allow(clippy::too_many_arguments)]
fn stated_in_rule<L: HasTerms + ?Sized>(
    layer: &L,
    effects: &Effects,
    owner: Sym,
    doer: &Place,
    rule: RuleId,
    makes_calls: bool,
    stated: &mut Reach,
    sites: &mut Vec<Site>,
) {
    let Some(contract) = layer.bodies().sound(rule) else {
        return;
    };
    let mut seen_fns = BTreeSet::new();
    stated_in_term(
        layer,
        effects,
        (owner, doer),
        contract.then(),
        makes_calls,
        stated,
        sites,
        &mut seen_fns,
    );
}

/// The primed place `term` names after peeling narrowing, non-value coercions, and fields.
fn stated_place_of(term: TermRef<'_>, doer: &Place) -> Option<Place> {
    if let Some((place, _)) = term.place_after() {
        return Place::of(&place, doer);
    }
    match term.form() {
        Form::Narrowed(inner) => stated_place_of(inner, doer),
        Form::Op(Operation::Coerce(how, inner)) if !how.changes_value() => {
            stated_place_of(inner, doer)
        }
        Form::Op(Operation::Field(field, base)) => {
            Some(stated_place_of(base, doer)?.under_fields(&[field]))
        }
        _ => None,
    }
}

fn peel_written(mut term: TermRef<'_>) -> TermRef<'_> {
    loop {
        match term.form() {
            Form::Narrowed(inner) => term = inner,
            Form::Op(Operation::Coerce(how, inner)) if !how.changes_value() => term = inner,
            _ => return term,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stated_in_term<L: HasTerms + ?Sized>(
    layer: &L,
    effects: &Effects,
    (owner, doer): (Sym, &Place),
    term: TermRef<'_>,
    makes_calls: bool,
    stated: &mut Reach,
    sites: &mut Vec<Site>,
    seen_fns: &mut BTreeSet<FnId>,
) {
    for one in term.descendants() {
        let Some((left, becomes)) = one.outcome() else {
            continue;
        };
        if let Becomes::Any(of_ty) = becomes
            && !layer.signed().asks(of_ty).is_empty()
        {
            continue;
        }
        if let Some(place) = stated_place_of(left, doer) {
            stated.add(effects.canon_place(place));
        } else if let Form::Call(Callee::Fn(of), _, args) = peel_written(left).form()
            && effects.reads_held(of)
        {
            for arg in args {
                if let Some(place) = stated_place_of(arg, doer) {
                    stated.add(effects.canon_place(place).under(&[Part::Read(of)]));
                }
            }
        }
    }
    if !makes_calls {
        return;
    }
    for (call, made, _) in term.calls_made(layer.signed()) {
        if !made {
            continue;
        }
        if call.callee.makes_step() {
            if let Some(site) = Site::read(layer, effects, (owner, doer), call) {
                sites.push(site);
            }
        } else if let Callee::Fn(of) = call.callee
            && seen_fns.insert(of)
            && let Some(body) = layer.bodies().sound(Callable::Fn(of))
            && let Some(outer) = Site::read(layer, effects, (owner, doer), call)
        {
            let mut inner_stated = Reach::NOTHING;
            let mut inner_sites = Vec::new();
            stated_in_term(
                layer,
                effects,
                (of.symbol(), &Place::doer()),
                body.root(),
                true,
                &mut inner_stated,
                &mut inner_sites,
                seen_fns,
            );
            stated.join(outer.carry(&inner_stated, true));
            for inner in inner_sites {
                sites.push(inner.through(&outer));
            }
        }
    }
}
