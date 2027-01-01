//! The forms that hold more than one expression, and the names a
//! declaration's own line leaves for this stage.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{CitedText, Name};
use fair_lang_base::{FileId, Reported, error_code};
use fair_names::declare::ReachedScopes;
use fair_names::language::Warrant;
use fair_names::path_at::PathAt;
use fair_names::scope::{Instance, Mixed, Named, Resolution};
use fair_names::symbols::forms::FormLocal;
use fair_names::symbols::{
    AliasId, AnswerId, Callable, ComponentId, ConstId, Doer, EachId, EffectId, FieldId, Group as _,
    Holder, InterfaceId, MachineId, MethodId, OpId, Provider, RecordId, Routine, RuleId, StandsIn,
    Sym, TypeParamId, VarId, VariantId,
};
use fair_sema::calls::{PreCalls, ReachedBy};
use fair_sema::form::occasion::Occasion;
use fair_sema::form::stands::RuleStands;
use fair_sema::form::{
    AttrOf, AttrParts, AttrSite, CaseParts, Does, EffectParts, Goes, RuleParts, Served, StepOn,
    StepParts, Taken, Under,
};
use fair_syntax::{
    AnswerFrame, Attr, DoCall, EffectHead, Expr, FieldPats, FlowDecl, GoalFold, InStore,
    InlineParts, Invoke, Item, Node, NodeId, NodeRef, Pat, Path, RuleHead, StepFold, Target,
    TransitionHead,
};
use fair_terms::{
    Building, BuiltLocal, Callee, FormBound, LocalBinding, Logic, Provided, StepMade,
};
use fair_types::codes::TypesCode;
use fair_types::kind::{Base, OpenTy, TyId};
use fair_types::read::{LocalKind, Reader};
use fair_types::signs::Signs;
use fair_types::taken::Headed as _;
use fair_types::{OpParam, OpSig, SigFacts, SignedWhole, StateSet};

use crate::elab::{Defined, Elab, Job};
use crate::expr::DraftTerm;
use crate::pat::Matched;
use crate::reach::Reached;
use crate::stood::Events;

type FormLocals = Vec<(Name, BuiltLocal)>;

#[derive(Default)]
pub(super) struct Answering {
    pub(super) params: Vec<BuiltLocal>,
    pub(super) names: FormLocals,
    pub(super) answer: Option<OpenTy>,
    pub(super) writes: bool,
}

/// What a rule's `when` reads as: the steps it names, each event written
/// with a pattern of its fields with that pattern, what the patterns bind,
/// and its conditions.
#[derive(Default)]
struct Occasions<'p> {
    on: Vec<Taken<Building>>,
    binds: FormLocals,
    conditions: Vec<Condition<'p>>,
}

enum Condition<'p> {
    Read(Node<'p, Expr>),
    /// A conjunct refused as an occasion, with the error its term states.
    Refused(Reported, Node<'p, Expr>),
}

enum OnRead {
    Step(Occasion, Vec<(NodeRef, Named)>),
    /// An event written with a pattern of its fields, with what the
    /// pattern binds.
    Pattern(Taken<Building>, FormLocals),
    Condition,
    /// A disjunct refused as an occasion, with the error, the names it
    /// resolved and what its pattern binds.
    Refused(Reported, Vec<(NodeRef, Named)>, FormLocals),
}

/// What a rule's `when` may name as the step the rule is asked on.
#[derive(Clone, Copy)]
enum Steps {
    /// None: the rule is of each call of the routine it stands under, and
    /// its `when` is a condition alone.
    No,
    /// An op or an event, of this type where the rule is one machine's.
    Of(Option<OpenTy>),
}

impl Steps {
    /// The type of the events it may name, where one machine takes them.
    const fn event(self) -> Option<OpenTy> {
        match self {
            Steps::No => None,
            Steps::Of(event) => event,
        }
    }
}

/// A conjunct of a rule's `when`, with how each of its disjuncts reads.
type ConjunctRead<'p> = (Node<'p, Expr>, Vec<(Node<'p, Expr>, OnRead)>);

type OpEvent<'p> = (OpId, Vec<(NodeRef, Named)>, Option<InStore<'p, FieldPats>>);

/// A pattern of a transition's `on` or a rule's occasion, its path resolved
/// once: an op it names, or an event's pattern.
enum OnPattern<'p> {
    Op(OpEvent<'p>),
    Event(Matched),
}

/// What the machines that reach a routine run over.
#[derive(Debug)]
struct Over {
    /// The one type they run over, where they run over one that is held.
    ty: Option<TyId>,
    /// What the names a routine reads bare read of their instance.
    reads: Instance,
}

#[derive(Debug)]
pub(super) struct Doers {
    instances: BTreeMap<Routine, Over>,
}

fn instance_of(of: Routine, machines: &[MachineId], at: NodeRef, reader: &Reader<'_>) -> Over {
    let sigs = reader.layer().sigs();
    let mut over: Vec<(MachineId, TyId, Instance)> = Vec::new();
    let mut untyped = Vec::new();
    for machine in machines {
        let reads = sigs.reads(*machine);
        if let Ok(sig) = sigs.of(*machine)
            && let Some(ty) = sig.instance
        {
            over.push((*machine, ty, reads));
        } else {
            untyped.push(reads);
        }
    }
    let types: BTreeSet<TyId> = over.iter().map(|(_, ty, _)| *ty).collect();
    let Some(first) = types.first().copied() else {
        let reads = Instance::untyped(untyped);
        return Over { ty: None, reads };
    };
    if let [(_, _, reads), ..] = over.as_slice()
        && types.len() == 1
    {
        let reads = reads.clone();
        return Over {
            ty: Some(first),
            reads,
        };
    }
    let symbols = reader.layer().names().symbols();
    let mut what = CitedText::new()
        .cite(symbols.path(of.symbol()))
        .text(" is reached from machines over different instances: ");
    for (at, (machine, ty, _)) in over.iter().enumerate() {
        if at > 0 {
            what = what.text(", ");
        }
        let ty = reader.layer().types().said(*ty, symbols);
        what = what
            .cite(symbols.path(machine.symbol()))
            .text(" over ")
            .then(&ty);
    }
    let records = types.iter().filter_map(|ty| reader.instance_record(*ty));
    let mixed = Mixed::new(
        records.collect(),
        reader.layer().names().files().span(at),
        what,
    );
    Over {
        ty: None,
        reads: Instance::Mixed(mixed),
    }
}

pub(super) fn link_reached(
    reach: &PreCalls,
    reader: &mut Reader<'_>,
    routines: BTreeMap<Routine, ReachedScopes>,
) -> Doers {
    let names = reader.layer().names();
    let symbols = names.symbols();
    let mut instances = BTreeMap::new();
    let mut components: BTreeMap<Routine, ComponentId> = BTreeMap::new();
    for ReachedBy {
        routine,
        machines,
        component,
    } in reach.reached(names)
    {
        if let Some(component) = component {
            components.insert(routine, component);
        }
        if let Some(at) = symbols.node(routine) {
            instances.insert(routine, instance_of(routine, &machines, at, reader));
        }
    }
    let doers = Doers { instances };
    for (of, scopes) in routines {
        let instance =
            (doers.instances.get(&of)).map_or(Instance::Unheld, |over| over.reads.clone());
        reader.link_reached(scopes, instance, components.get(&of).copied());
    }
    doers
}

fn stands_under<'a>(
    elab: &mut Elab<'_, 'a>,
    job: &Job<Defined<'a>>,
    head: InStore<'a, RuleHead>,
    of: Routine,
) -> (RuleStands<Building>, FormLocals) {
    match of {
        Routine::Fn(of) => {
            let bool = |elab: &mut Elab<'_, '_>| Some(elab.types.open_mut().base(Base::Bool));
            let (under, bound): (Under<Callable, _>, _) = elab.under_body(of, (job, head), bool);
            (RuleStands::Function(under), bound)
        }
        Routine::Effect(of) => {
            let (under, bound): (Under<EffectId, _>, _) =
                elab.under_body(of, (job, head), |_| None);
            (RuleStands::Effect(under), bound)
        }
        Routine::Method(of) => {
            let framed = elab
                .types
                .tables()
                .0
                .sigs()
                .of(of)
                .is_ok_and(|sig| sig.framed);
            if framed {
                let (under, bound): (Under<MethodId, _>, _) =
                    elab.under_body(of, (job, head), |_| None);
                (RuleStands::MethodFrame(under), bound)
            } else {
                let bool = |elab: &mut Elab<'_, '_>| Some(elab.types.open_mut().base(Base::Bool));
                let (under, bound): (Under<Callable, _>, _) =
                    elab.under_body(of, (job, head), bool);
                (RuleStands::Function(under), bound)
            }
        }
        Routine::Answer(of) => elab.under_answer(of, job, head),
    }
}

/// Each op that a conjunct of steps alone in `read` names.
fn ops_named(read: &[ConjunctRead<'_>]) -> Vec<OpId> {
    let step = |(_, is): &(Node<'_, Expr>, OnRead)| match is {
        OnRead::Step(occasion, _) => Some(OpId::of(occasion.symbol())),
        OnRead::Pattern(..) => Some(None),
        OnRead::Condition | OnRead::Refused(..) => None,
    };
    let steps = read
        .iter()
        .filter_map(|(_, any)| any.iter().map(step).collect::<Option<Vec<_>>>());
    steps.flatten().flatten().collect()
}

impl Doers {
    /// The type the machines that reach `of` run over, where it is one.
    pub(super) fn held(&self, of: Routine) -> Option<TyId> {
        self.instances.get(&of)?.ty
    }
}

pub(super) fn flows(reader: &mut Reader<'_>) {
    let names = &*reader;
    let files = reader.layer().names().files();
    let symbols = names.layer().names().symbols();
    let symbol_at = |at: NodeRef| names.layer().names().symbol_at(at);
    let mut machines: Vec<(MachineId, Sym)> = Vec::new();
    let mut carried: Vec<(FileId, PathAt, Option<Sym>)> = Vec::new();
    for decl in names.layer().names().decls() {
        let Some(machine) = MachineId::of(decl.symbol()) else {
            continue;
        };
        let at = symbols.at(machine);
        let head = files.node(at).and_then(|node| node.head().ok());
        let of = head.and_then(InStore::owner);
        let of = of.and_then(|of| symbol_at(of.last()));
        let under = symbols.owner(machine).symbol();
        machines.push((machine, of.unwrap_or(under)));
    }
    for (file, source) in files.parsed().sources() {
        for flow in source.file().each::<FlowDecl>() {
            let Ok(head) = flow.head() else {
                continue;
            };
            let to = symbol_at(head.to().last());
            let items = head.carries().map(PathAt::of);
            carried.extend(items.map(|item| (file, item, to)));
        }
    }
    let mut settled: Vec<(FileId, PathAt, Option<Sym>)> = Vec::new();
    for (file, path, to) in carried {
        let (head_slot, name) = path.head();
        let head = NodeId {
            file,
            slot: head_slot,
        };
        if !names.layer().names().is_left(head) {
            continue;
        }
        let scoped = names.layer().names().alone_at(head).is_some();
        let event = |machine: &MachineId| {
            let on = reader.layer().sigs().of(*machine).ok()?.on?;
            let symbols = reader.layer().names().symbols();
            reader.layer().types().ty(on).state_named(name, symbols)
        };
        let received = machines.iter().filter(|(_, of)| to == Some(*of));
        let found = if scoped || path.alone().is_none() {
            None
        } else {
            let mut unique: Option<Sym> = None;
            let mut ambiguous = false;
            for sym in received.map(|(machine, _)| machine).filter_map(event) {
                match unique {
                    None => unique = Some(sym),
                    Some(prev) if prev == sym => {}
                    Some(_) => {
                        ambiguous = true;
                        break;
                    }
                }
            }
            if ambiguous { None } else { unique }
        };
        settled.push((file, path, found));
    }
    for (file, path, found) in settled {
        reader.settle_path(file, path, found);
    }
}

impl<'a> Elab<'_, 'a> {
    fn instance(&mut self, ty: OpenTy, at: NodeRef) {
        if let Some((_, local)) = self.form_local(FormLocal::Instance, ty, at) {
            self.draft.instance = Some(self.read_local(at, local));
        }
    }

    fn enter_machine(&mut self, machine: MachineId, at: NodeRef) -> Option<OpenTy> {
        let names = self.types.tables().0.names();
        let symbols = names.symbols();
        let signed = self.types.tables().0.sigs();
        let sig = signed.of(machine).ok();
        let (on, instance) = (sig.and_then(|sig| sig.on), sig.and_then(|sig| sig.instance));
        let each = symbols.under::<EachId>(machine).first().and_then(|member| {
            let ty = *signed.of(*member).ok()?;
            Some((*member, ty, symbols.get(*member).name().clone()))
        });
        let over = (sig.and_then(|sig| sig.line.as_ref().ok())).and_then(|line| {
            let (root, to) = line.runs_over()?;
            let var = VarId::of(root.symbol())?;
            Some((var, Box::<[FieldId]>::from(to)))
        });
        let member = each.map(|(member, ty, name)| {
            let ty = self.types.lift(ty);
            let local = self
                .draft
                .build
                .local(name, ty, LocalBinding::Each(member), at);
            self.draft.each.insert(member, local);
            local
        });
        let place = over.map(|(var, to)| self.var_instance(at, var, &to));
        match (place, member, instance) {
            (Some(place), _, _) => self.draft.instance = Some(place),
            (None, Some(member), _) => self.draft.instance = Some(self.read_local(at, member)),
            (None, None, Some(instance)) => {
                let ty = self.types.lift(instance);
                self.instance(ty, at);
            }
            (None, None, None) => {}
        }
        on.map(|on| self.types.lift(on))
    }

    pub(super) fn enter_reached(&mut self, reached: Routine, at: NodeRef) {
        if let Some(one) = self.doers.held(reached) {
            let ty = self.types.lift(one);
            self.instance(ty, at);
        }
    }

    /// An error at `at`, which a rule's occasion states.
    fn refused(&self, at: NodeRef, what: &str) -> Reported {
        let span = self.types.tables().0.names().files().span(at);
        Reported::new(error_code!(TypesCode::Form), span, what.into())
    }

    fn occasion(&mut self, expr: Node<'a, Expr>, steps: Steps) -> OnRead {
        let event = steps.event();
        if let Some(pat) = expr.event_pattern() {
            return self.occasion_pattern(pat, event);
        }
        if let Some((why, head)) = expr.unread_pattern() {
            // A construction whose fields read as no pattern is refused with
            // what an occasion's fields take where it binds an `@f` or its
            // head is an event; any other keeps its meaning, whose own read
            // resolves its head.
            let Some(head) = head else {
                return OnRead::Refused(why.clone(), Vec::new(), Vec::new());
            };
            self.draft.events = Events::On;
            let (names, reached) = self.resolve(expr.at(), &PathAt::steps(head), event);
            self.draft.events = Events::No;
            return match reached.symbol().and_then(VariantId::of) {
                Some(_) => OnRead::Refused(why.clone(), names, Vec::new()),
                None => OnRead::Condition,
            };
        }
        let (Steps::Of(_), Some(path)) = (steps, expr.path()) else {
            return OnRead::Condition;
        };
        let path = PathAt::steps(path);
        self.draft.events = Events::When;
        let (names, reached) = self.resolve(expr.at(), &path, event);
        self.draft.events = Events::No;
        if let Some(found) = reached.symbol() {
            return Occasion::of(found)
                .map_or(OnRead::Condition, |occasion| OnRead::Step(occasion, names));
        }
        reached.two_ways().map_or(OnRead::Condition, |why| {
            OnRead::Refused(why, names, Vec::new())
        })
    }

    /// The pattern `pat` a disjunct of a rule's `when` is written as, read
    /// as a transition's `on` pattern over the machine's event type `event`.
    fn occasion_pattern(&mut self, pat: Node<'a, Pat>, event: Option<OpenTy>) -> OnRead {
        let matched = match self.on_pattern(pat, event) {
            // An op written with fields keeps its meaning as the op's call,
            // whose own read resolves its path (follow-up: bind its fields).
            OnPattern::Op(_) if pat.binds().is_empty() => return OnRead::Condition,
            OnPattern::Op((_, read, _)) => {
                let what = "an op written in an occasion reads its input as `input`, \
                            so `@f` binds no field of it";
                return OnRead::Refused(self.refused(pat.at(), what), read, Vec::new());
            }
            OnPattern::Event(matched) => matched,
        };
        if let Some(why) = matched.failed {
            return OnRead::Refused(why, Vec::new(), matched.binds);
        }
        let what = match (event, matched.event) {
            (Some(_), Some(variant)) => {
                let taken = Taken {
                    occasion: Occasion::Event(variant),
                    fields: Some(matched.id),
                };
                return OnRead::Pattern(taken, matched.binds);
            }
            (None, _) => "a rule that stands under no machine takes no event pattern",
            (Some(_), None) => {
                "an event pattern in an occasion takes an event of the rule's machine"
            }
        };
        OnRead::Refused(self.refused(pat.at(), what), Vec::new(), matched.binds)
    }

    fn carried_answer(&mut self, ops: &[OpId], at: NodeRef) -> Option<(Name, BuiltLocal)> {
        let carried = |op: &OpId| self.types.tables().0.sigs().of(*op).ok()?.result;
        let results: Vec<_> = ops.iter().map(carried).collect();
        let first = results.iter().flatten().next().copied()?;
        let ty = if results.iter().flatten().any(|res| res.is_stream()) {
            let what = "the result of this op is a stream, so `answer` has no single value";
            let span = self.types.tables().0.names().files().span(at);
            let why = Reported::new(error_code!(TypesCode::Form), span, what.into());
            self.types.open_mut().error(why)
        } else if results
            .iter()
            .all(|res| res.is_some_and(|res| res.ty == first.ty))
        {
            self.types.lift(first.ty)
        } else {
            let what = "the ops this rule is of take or answer different types, so this has \
                        no one type here";
            let span = self.types.tables().0.names().files().span(at);
            let why = Reported::new(error_code!(TypesCode::Mismatch), span, what.into());
            self.types.open_mut().error(why)
        };
        self.form_local(FormLocal::Answer, ty, at)
    }

    fn carried_inputs(&mut self, ops: &[OpId], at: NodeRef) -> Vec<Option<(Name, BuiltLocal)>> {
        let param_lists: Vec<Vec<(Name, fair_types::OpValue)>> = ops
            .iter()
            .map(|op| {
                self.types
                    .tables()
                    .0
                    .sigs()
                    .of(*op)
                    .ok()
                    .map_or_default(|sig| {
                        sig.inputs
                            .iter()
                            .map(|param| (param.local_name(), param.value))
                            .collect()
                    })
            })
            .collect();
        let max_arity = param_lists.iter().map(Vec::len).max().unwrap_or(0);
        if max_arity == 0 {
            return Vec::new();
        }
        let mismatch = |elab: &mut Self| {
            let what = "the ops this rule is of take or answer different types, so this has \
                        no one type here";
            let span = elab.types.tables().0.names().files().span(at);
            let why = Reported::new(error_code!(TypesCode::Mismatch), span, what.into());
            elab.types.open_mut().error(why)
        };
        let mut bound = Vec::with_capacity(max_arity);
        for index in 0..max_arity {
            let at_pos: Vec<Option<&(Name, fair_types::OpValue)>> =
                param_lists.iter().map(|list| list.get(index)).collect();
            let Some((first_name, first_value)) = at_pos.iter().flatten().next().copied() else {
                bound.push(None);
                continue;
            };
            let same_name = at_pos
                .iter()
                .flatten()
                .all(|(name, _)| *name == *first_name);
            if !same_name {
                bound.push(None);
                continue;
            }
            let ty = if at_pos.iter().flatten().any(|(_, v)| v.is_stream()) {
                let what = CitedText::new()
                    .text("`")
                    .text(first_name.as_str())
                    .text("` is a stream, so it has no single value");
                let span = self.types.tables().0.names().files().span(at);
                let why = Reported::new(error_code!(TypesCode::Form), span, what.into());
                self.types.open_mut().error(why)
            } else if at_pos
                .iter()
                .all(|one| one.is_some_and(|(_, v)| v.ty == first_value.ty))
            {
                self.types.lift(first_value.ty)
            } else {
                mismatch(self)
            };
            bound.push(Some(self.named_form_local(
                FormLocal::Input(index),
                first_name.clone(),
                ty,
                at,
            )));
        }
        bound
    }

    fn stands(
        &mut self,
        rule: RuleId,
        job: &Job<Defined<'a>>,
        head: InStore<'a, RuleHead>,
    ) -> (RuleStands<Building>, FormLocals, Steps) {
        match self.types.tables().0.names().stands_in(rule) {
            StandsIn::Routine(reached) => {
                let (stands, names) = stands_under(self, job, head, reached);
                (stands, names, Steps::No)
            }
            StandsIn::Machine(machine) => {
                let event = self.enter_machine(machine, job.at);
                (RuleStands::Machine(machine), Vec::new(), Steps::Of(event))
            }
            StandsIn::Design => (RuleStands::Design, Vec::new(), Steps::Of(None)),
        }
    }

    fn under_body<V, R>(
        &mut self,
        of: V,
        (job, head): (&Job<Defined<'a>>, InStore<'a, RuleHead>),
        unstated: impl FnOnce(&mut Self) -> Option<OpenTy>,
    ) -> (Under<R, Building>, FormLocals)
    where
        V: Signs<Sig: SigFacts + SignedWhole> + Into<Routine>,
        R: From<V>,
    {
        let result = self
            .types
            .tables()
            .0
            .sigs()
            .of(of)
            .ok()
            .and_then(|sig| sig.defined().1);
        let params = self.signed(of).0;
        self.enter_reached(of.into(), job.at);
        let result = match result {
            Some(result) => Some(self.types.lift(result)),
            None => unstated(self),
        };
        let stated = head.then().at();
        let bound = result.and_then(|result| self.form_local(FormLocal::Result, result, stated));
        let under = Under {
            of: R::from(of),
            params: params.into(),
            result: FormBound::of(bound.as_ref()),
        };
        (under, bound.into_iter().collect())
    }

    fn under_answer(
        &mut self,
        answer: AnswerId,
        _job: &Job<Defined<'a>>,
        head: InStore<'a, RuleHead>,
    ) -> (RuleStands<Building>, FormLocals) {
        let at = head.then().at();
        let answering = self.answering(answer);
        let mut names = answering.names.clone();
        let bound = (answering.answer).and_then(|ty| self.form_local(FormLocal::Answer, ty, at));
        names.extend(bound.clone());
        let (params, result) = (answering.params.into(), FormBound::of(bound.as_ref()));
        let stands = if answering.writes {
            RuleStands::Writes(Under {
                of: answer,
                params,
                result,
            })
        } else {
            RuleStands::Function(Under {
                of: Callable::Answer(answer),
                params,
                result,
            })
        };
        (stands, names)
    }

    pub(super) fn answering(&mut self, answer: AnswerId) -> Answering {
        let decl = self.types.tables().0.names().symbols().at(answer);
        let at = NodeRef::from(decl);
        let named =
            (self.types.tables().0.names().files().node(decl)).and_then(|node| node.head().ok());
        let input_at = named.map_or(at, |head| head.op().at());
        let signed = self.types.tables().0.sigs();
        let op = match signed.of(answer) {
            Ok(sig) => sig.op,
            Err(why) => {
                self.draft.build.prepend_errors([why.clone()]);
                return Answering::default();
            }
        };
        let provision = self.types.tables().0.names().symbols().owner(answer);
        let stated = signed.of(provision).ok().cloned();
        let provider = stated.as_ref().map(|sig| sig.provider);
        let sig = signed.of(op).ok().cloned();
        let interface = stated.as_ref().map(|sig| self.types.lift(sig.interface));
        let given = interface.and_then(|ty| {
            let (of, args) = InterfaceId::headed(self.types.tables().1.ty(ty))?;
            Some((of, args.to_vec()))
        });
        let (params, given) = match given {
            Some((of, args)) => {
                let params = self
                    .types
                    .tables()
                    .0
                    .names()
                    .symbols()
                    .under::<TypeParamId>(of);
                (params.to_vec(), args)
            }
            None => (Vec::new(), Vec::new()),
        };
        let read = |elab: &mut Self, ty: TyId| {
            let ty = elab.types.lift(ty);
            elab.types.open_mut().subst(ty, &params, &given)
        };
        let mut answering = Answering {
            writes: sig.as_ref().is_some_and(OpSig::writes),
            ..Answering::default()
        };
        self.draft.writes_this = answering.writes;
        if let Some(provider) = provider {
            let ty = self.types.lift(provider);
            if let Some((name, local)) = self.form_local(FormLocal::This, ty, at) {
                self.draft.itself = Some(local);
                self.draft.build.keep_local(local);
                answering.params.push(local);
                answering.names.push((name, local));
            }
        }
        let op_inputs: Vec<OpParam> = sig.as_ref().map_or_default(|sig| sig.inputs.to_vec());
        for (index, param) in op_inputs.into_iter().enumerate() {
            let ty = read(self, param.value.ty);
            let (name, local) =
                self.named_form_local(FormLocal::Input(index), param.local_name(), ty, input_at);
            self.draft.build.keep_local(local);
            answering.params.push(local);
            answering.names.push((name, local));
        }
        answering.answer = (sig.and_then(|sig| sig.result)).map(|result| read(self, result.ty));
        answering
    }

    /// Each conjunct of a rule's `when`, read for the steps it names before
    /// the words an op binds are known.
    fn when_read(&mut self, when: Option<Node<'a, Expr>>, steps: Steps) -> Vec<ConjunctRead<'a>> {
        let conjuncts = when.map_or_default(Node::conjuncts);
        let read = conjuncts.into_iter().map(|conjunct| {
            let any = conjunct.disjuncts().into_iter();
            let any = any.map(|one| (one, self.occasion(one, steps)));
            (conjunct, any.collect())
        });
        read.collect()
    }

    /// Reads again each name alone that `read` takes for a step, where a
    /// word the rule's ops bind is spelled as it is: the word hides every
    /// declaration of its name.
    fn read_with_words(&mut self, read: &mut [ConjunctRead<'a>], steps: Steps) {
        for (one, is) in read.iter_mut().flat_map(|(_, any)| any) {
            let word = (one.name()).is_some_and(|name| self.local_named(name.name()).is_some());
            if word && matches!(is, OnRead::Step(..)) {
                *is = self.occasion(*one, steps);
            }
        }
    }

    fn occasions(&mut self, read: Vec<ConjunctRead<'a>>) -> Occasions<'a> {
        let mut found = Occasions::default();
        for (conjunct, any) in read {
            let named: Vec<OnRead> = any.into_iter().map(|(_, is)| is).collect();
            if let Some(why) = self.refusal(conjunct, &named, &found.on) {
                // A refused occasion settles the names its disjuncts resolved,
                // and what its patterns bind is read, so no error joins its own.
                for one in named {
                    match one {
                        OnRead::Step(_, read) => self.draft.build.settle_loose(read),
                        OnRead::Refused(_, read, binds) => {
                            self.draft.build.settle_loose(read);
                            found.binds.extend(binds);
                        }
                        OnRead::Pattern(_, binds) => found.binds.extend(binds),
                        OnRead::Condition => {}
                    }
                }
                found.conditions.push(Condition::Refused(why, conjunct));
                continue;
            }
            if named.iter().any(|one| matches!(one, OnRead::Condition)) {
                found.conditions.push(Condition::Read(conjunct));
                continue;
            }
            for one in named {
                match one {
                    OnRead::Step(occasion, read) => {
                        let fields = None;
                        found.on.push(Taken { occasion, fields });
                        self.draft.build.settle_loose(read);
                    }
                    OnRead::Pattern(taken, binds) => {
                        found.on.push(taken);
                        found.binds.extend(binds);
                    }
                    OnRead::Condition | OnRead::Refused(..) => {}
                }
            }
        }
        found
    }

    /// Why the disjuncts `named` of the conjunct `conjunct` of a rule's
    /// `when`, after the steps `before` its earlier conjuncts take, stand
    /// as no occasion and no condition, where they hold an error, an earlier
    /// conjunct names the steps already, or an event pattern stands among
    /// them as it may not.
    fn refusal(
        &mut self,
        conjunct: Node<'a, Expr>,
        named: &[OnRead],
        before: &[Taken<Building>],
    ) -> Option<Reported> {
        let refused = named.iter().find_map(|one| match one {
            OnRead::Refused(why, ..) => Some(why.clone()),
            OnRead::Step(..) | OnRead::Pattern(..) | OnRead::Condition => None,
        });
        if refused.is_some() {
            return refused;
        }
        let patterned = named.iter().any(|one| matches!(one, OnRead::Pattern(..)));
        if !patterned && named.iter().any(|one| matches!(one, OnRead::Condition)) {
            return None;
        }
        let mut taken = Vec::new();
        let mut binds = false;
        for one in named {
            match one {
                OnRead::Step(occasion, _) => taken.push((*occasion, false)),
                OnRead::Pattern(pattern, bound) => {
                    taken.push((pattern.occasion, true));
                    binds |= !bound.is_empty();
                }
                OnRead::Condition => {
                    let what = "an event pattern stands in an occasion only among steps";
                    return Some(self.refused(conjunct.at(), what));
                }
                OnRead::Refused(..) => {}
            }
        }
        // An event a pattern names is named once in the whole `when`.
        let twice = (before.iter().map(|on| (on.occasion, on.fields.is_some())))
            .chain(taken.iter().copied())
            .collect::<Vec<_>>();
        let named_twice = (twice.iter().enumerate()).any(|(at, (one, matches))| {
            (twice[..at].iter()).any(|(other, also)| other == one && (*matches || *also))
        });
        let what = if named_twice {
            "an occasion names an event it matches with a pattern once"
        } else if !before.is_empty() {
            "a `when` names its steps in one conjunct: write `a ∨ b` for a rule on either step, \
             and compare a value, as in `x = b`"
        } else if binds && named.len() > 1 {
            "a pattern binds with `@f` only where it is its conjunct's one occasion, \
             as one of several patterns binds no name"
        } else {
            return None;
        };
        Some(self.refused(conjunct.at(), what))
    }

    pub(super) fn rule(
        &mut self,
        job: &Job<Defined<'a>>,
        rule: RuleId,
        head: InStore<'a, RuleHead>,
        warrant: Warrant,
    ) -> RuleParts<Building> {
        let truth = self.types.open_mut().base(Base::Bool);
        let (stands, mut names, steps) = self.stands(rule, job, head);
        let mut read = self.when_read(head.when(), steps);
        let ops = ops_named(&read);
        let (mut inputs, mut answer, mut this) = (Vec::new(), None, None);
        let stated = head.then();
        if let Some(when) = head.when() {
            inputs = self.carried_inputs(&ops, when.at());
            answer = self.carried_answer(&ops, job.at);
            this = self.answerer(&ops, stated.at());
        }
        let words = (inputs.iter().flatten().chain(&answer).chain(&this)).cloned();
        let words: FormLocals = words.collect();
        self.scoped(words.clone(), Vec::new(), |elab| {
            elab.read_with_words(&mut read, steps);
        });
        let Occasions {
            on,
            binds,
            conditions,
        } = self.occasions(read);
        names.extend(binds);
        names.extend(words);
        let (mut when, mut facts) = (None, Vec::new());
        for condition in conditions {
            let (term, bound, condition) = match condition {
                Condition::Read(condition) => {
                    let (term, bound) = self.scoped(names.clone(), facts.clone(), |elab| {
                        elab.tested(|elab| elab.check(condition, truth))
                    });
                    (term, bound, condition)
                }
                Condition::Refused(why, condition) => {
                    let at = condition.at();
                    (self.broken(why, at, Vec::new()), Vec::new(), condition)
                }
            };
            facts.extend(self.learn(term, true));
            names.extend(bound);
            when = Some(match when {
                None => term,
                Some(left) => self.lower_logic(Logic::And, left, term, truth, condition.at()),
            });
        }
        let is_of_start = !on.is_empty()
            && on.iter().all(|taken| {
                taken
                    .occasion
                    .as_event()
                    .is_some_and(|variant| self.lifespan_events.contains(&variant))
            });
        let is_of_call = match &stands {
            RuleStands::Effect(_) | RuleStands::Writes(_) | RuleStands::MethodFrame(_) => true,
            RuleStands::Function(_) => false,
            RuleStands::Machine(_) | RuleStands::Design => !ops.is_empty() || is_of_start,
        };
        let places = is_of_call.then(|| stated.outcomes());
        self.draft.outcomes.clone_from(&places);
        let then = self.scoped(names, facts, |elab| elab.check(stated, truth));
        self.draft.outcomes = None;
        if head.grade().breaks().is_none() && self.cause(&[then]).is_none() {
            let states_outcome = self.draft.build.has_outcomes()
                || !self.draft.becomes_any.is_empty()
                || places
                    .as_deref()
                    .is_some_and(|places| self.draft.build.has_made_call_at(places));
            if !states_outcome {
                let what = "a `may` rule states one of several outcomes of a call with `:=` or \
                            `:∈` under an effect, a writing definition, or on an op: anywhere \
                            else it asks nothing";
                let span = self.types.tables().0.names().files().span(job.at);
                self.draft.build.note_error(Reported::new(
                    error_code!(TypesCode::Form),
                    span,
                    what.into(),
                ));
            }
        }
        RuleParts {
            rule,
            stands,
            on: on.into(),
            grade: head.grade(),
            by: self.shown(head).map(|()| warrant),
            when,
            then,
            inputs: inputs
                .iter()
                .map(|one| FormBound::of(one.as_ref()))
                .collect(),
            answer: FormBound::of(answer.as_ref()),
            this: FormBound::of(this.as_ref()),
        }
    }

    fn answerer(&mut self, ops: &[OpId], at: NodeRef) -> Option<(Name, BuiltLocal)> {
        let symbols = self.types.tables().0.names().symbols();
        let mut of = ops.iter().map(|op| symbols.owner(*op));
        let first = of.next()?;
        if of.any(|other| other != first) {
            return None;
        }
        let signed = self.types.tables().0.sigs();
        self.draft.writes_this = (ops.iter()).any(|op| signed.of(*op).is_ok_and(OpSig::writes));
        let params = symbols.under::<TypeParamId>(first).to_vec();
        let args = params
            .into_iter()
            .map(|param| self.types.open_mut().param(param))
            .collect();
        let ty = self.types.open_mut().interface(first, args);
        self.form_local(FormLocal::This, ty, at)
    }

    /// Whether the name after the rule's `by`, where it has one, is a way a rule is shown.
    fn shown(&self, head: InStore<'a, RuleHead>) -> Result<(), Reported> {
        let Some(by) = head.by() else {
            return Ok(());
        };
        let at = by.at();
        let names = self.types.tables().0;
        let no_way = || {
            let what = "the name after `by` is no way a rule is shown";
            let span = self.types.tables().0.names().files().span(at);
            Reported::new(error_code!(TypesCode::Discharge), span, what.into())
        };
        let found = names.names().found_at(at).symbol_or(no_way)?;
        self.types
            .tables()
            .0
            .names()
            .discharge(found)
            .map(|_| ())
            .ok_or_else(no_way)
    }

    fn does(&mut self, calls: InlineParts<'a, DoCall>) -> Box<[Does<Building>]> {
        calls
            .map(|call| call.fold(&mut Doing { elab: self }))
            .collect()
    }

    fn made(&mut self, invoke: InStore<'a, Invoke>) -> DraftTerm {
        let at = invoke.of().last();
        let written = invoke.args();
        let args: Vec<Node<'a, Expr>> = written.clone().into_iter().flatten().collect();
        match self
            .types
            .tables()
            .0
            .names()
            .found_at(at)
            .missed_as(Reported::clone)
        {
            Resolution::Is(found) => {
                let Some(callee) = self.callee_of(found) else {
                    return self.unmade(at, &args, None, false);
                };
                if written.is_none() && callee.effect().is_some() {
                    return self.alone(at, callee, None);
                }
                self.invoke(at, callee, &[], &args, None)
            }
            Resolution::Missed(why) => self.unmade(at, &args, Some(why), false),
            Resolution::Later => {
                let whole = PathAt::of(invoke.of());
                let head_node = self.at(whole.head().0);
                if self.local_named(whole.head().1).is_none()
                    && self.types.tables().0.names().is_left(head_node)
                {
                    let (names, reached) = self.resolve(at, &whole, None);
                    if let Some(found) = reached.symbol() {
                        if let Some(callee) = self.callee_of(found) {
                            let term = if written.is_none() && callee.effect().is_some() {
                                self.alone(at, callee, None)
                            } else {
                                self.invoke(at, callee, &[], &args, None)
                            };
                            self.named(term, names);
                            return term;
                        }
                        if whole.split_last().is_none() {
                            let term = self.unmade(at, &args, None, false);
                            self.named(term, names);
                            return term;
                        }
                    } else if let Reached::Missed(why) = reached {
                        let term = self.unmade(at, &args, Some(why), false);
                        self.named(term, names);
                        return term;
                    }
                }
                let Some((receiver, (last, name))) = whole.split_last() else {
                    return self.unmade(at, &args, None, true);
                };
                let member = NodeId {
                    file: whole.file(),
                    slot: last,
                };
                let value = self.settled_value(&receiver);
                self.call_on_value(
                    at,
                    value,
                    (member, name),
                    &[],
                    written.map(|_| &args[..]),
                    None,
                )
            }
        }
    }

    fn unmade(
        &mut self,
        at: NodeRef,
        args: &[Node<'a, Expr>],
        fault: Option<Reported>,
        settle: bool,
    ) -> DraftTerm {
        let parts = self.unasked(args);
        let why = fault.unwrap_or_else(|| {
            let what = "what a `do` calls is an effect or an op, named by a path";
            Reported::new(
                error_code!(TypesCode::Form),
                self.files.span(at),
                what.into(),
            )
        });
        let failed = self.broken(why.clone(), at, parts);
        if settle {
            self.named(failed, vec![(at, Named::Missed(why))]);
        }
        failed
    }

    fn settled_value(&mut self, path: &PathAt) -> DraftTerm {
        let (slot, name) = path.head();
        let head = self.at(slot);
        if self.local_named(name).is_some() {
            return self.path(head, path, None);
        }
        if self.types.tables().0.names().is_left(head) {
            let (names, reached) = self.resolve(head, path, None);
            if let Some(found) = reached.symbol()
                && let Some(machine) = MachineId::of(found)
            {
                let term = self.machine_instance(head, machine);
                self.named(term, names);
                return term;
            }
            return self.path(head, path, None);
        }
        let steps: Vec<(NodeRef, &Name, Resolution<Sym, Reported>)> = path
            .each()
            .map(|(slot, name)| {
                let node = self.at(slot);
                let found = self
                    .types
                    .tables()
                    .0
                    .names()
                    .found_at(node)
                    .missed_as(Reported::clone);
                (node, name, found)
            })
            .collect();
        if let Some((miss_at, _, Resolution::Missed(why))) = steps
            .iter()
            .find(|(_, _, found)| matches!(found, Resolution::Missed(_)))
        {
            let why = why.clone();
            let open: Vec<(NodeRef, Named)> = steps
                .iter()
                .filter(|(_, _, found)| matches!(found, Resolution::Later))
                .map(|(node, _, _)| (*node, Named::Missed(why.clone())))
                .collect();
            let failed = self.broken(why, *miss_at, Vec::new());
            self.named(failed, open);
            return failed;
        }
        let mut root: Option<(usize, NodeRef, Sym)> = None;
        for (i, (node, _, found)) in steps.iter().enumerate() {
            let Resolution::Is(sym) = found else {
                break;
            };
            if i == 0 || FieldId::of(*sym).is_none() {
                root = Some((i, *node, *sym));
            }
        }
        let Some((root_idx, root_at, base)) = root else {
            let what = "what a `do` calls an op on is a value, named by a path";
            let span = self.types.tables().0.names().files().span(head);
            let why = Reported::new(error_code!(TypesCode::Form), span, what.into());
            let open: Vec<(NodeRef, Named)> = steps
                .iter()
                .filter(|(_, _, found)| matches!(found, Resolution::Later))
                .map(|(node, _, _)| (*node, Named::Missed(why.clone())))
                .collect();
            let failed = self.broken(why, head, Vec::new());
            self.named(failed, open);
            return failed;
        };
        let mut term = match MachineId::of(base) {
            Some(machine) => self.machine_instance(root_at, machine),
            None => self.of_symbol(root_at, base, None),
        };
        for (node, name, found) in steps.iter().skip(root_idx + 1) {
            term = match found {
                Resolution::Is(sym) => match self.cause(&[term]) {
                    Some(why) => self.broken(why, *node, vec![term]),
                    None => self.field_named(term, *sym, *node),
                },
                Resolution::Later => self.member(term, *node, name),
                Resolution::Missed(why) => self.broken(why.clone(), *node, vec![term]),
            };
        }
        term
    }

    pub(super) fn effect(
        &mut self,
        job: &Job<Defined<'a>>,
        effect: EffectId,
        head: InStore<'a, EffectHead>,
    ) -> EffectParts<Building> {
        let (params, _) = self.signed(effect);
        self.enter_reached(Routine::Effect(effect), job.at);
        EffectParts {
            effect: Doer::Effect(effect),
            params: params.into(),
            reads: self.places(head.reads()),
            writes: self.places(head.writes()),
            does: self.does(head.calls()),
        }
    }

    fn places(&mut self, paths: InlineParts<'a, Path>) -> Box<[DraftTerm]> {
        paths
            .map(|path| {
                let path = PathAt::of(path);
                let head = self.at(path.head().0);
                self.path(head, &path, None)
            })
            .collect()
    }

    pub(super) fn frame(
        &mut self,
        answer: AnswerId,
        frame: InStore<'a, AnswerFrame>,
    ) -> EffectParts<Building> {
        let answering = self.answering(answer);
        let params = answering.params.clone();
        self.scoped(answering.names, Vec::new(), |elab| EffectParts {
            effect: Doer::Answer(answer),
            params: params.into(),
            reads: elab.places(frame.reads()),
            writes: elab.places(frame.writes()),
            does: elab.does(frame.calls()),
        })
    }

    pub(super) fn method_frame(
        &mut self,
        method: MethodId,
        frame: InStore<'a, AnswerFrame>,
    ) -> EffectParts<Building> {
        let (params, _) = self.signed(method);
        let reads = self.method_places(method, &params, frame.reads());
        let writes = self.method_places(method, &params, frame.writes());
        let does = self.does(frame.calls());
        EffectParts {
            effect: Doer::Method(method),
            params: params.into(),
            reads,
            writes,
            does,
        }
    }

    fn method_places(
        &mut self,
        method: MethodId,
        params: &[BuiltLocal],
        paths: InlineParts<'a, Path>,
    ) -> Box<[DraftTerm]> {
        let (owner, has_receiver) = {
            let layer = self.types.tables().0;
            let owner = layer.names().symbols().owner(method);
            let has_receiver = layer.sigs().of(method).is_ok_and(|sig| sig.has_receiver);
            (owner, has_receiver)
        };
        let self_local = has_receiver.then(|| params.first().copied()).flatten();
        paths
            .map(|path| {
                let path = PathAt::of(path);
                let head_at = self.at(path.head().0);
                let head_name = path.head().1;
                let term = if let (Some(self_local), Provider::Record(record)) = (self_local, owner)
                    && self.local_named(head_name).is_none()
                    && matches!(
                        self.types
                            .tables()
                            .0
                            .names()
                            .layouts()
                            .field(record, head_name),
                        Resolution::Is(_)
                    ) {
                    let self_ty = self.draft.build.local_ty(self_local);
                    let mut term = self.lower_local(self_local, self_ty, head_at);
                    let steps: Vec<_> = path
                        .each()
                        .map(|(slot, name)| (slot, name.clone()))
                        .collect();
                    for (slot, name) in steps {
                        let at = self.at(slot);
                        term = self.member(term, at, &name);
                    }
                    term
                } else {
                    self.path(head_at, &path, None)
                };
                if self.cause(&[term]).is_none() && self.place(term).is_none() {
                    let what = "a `reads`/`writes` frame path must name `self`, a field of the enclosing record, a parameter path, or a state place";
                    self.fail_in_place(term, error_code!(TypesCode::Form), what);
                }
                term
            })
            .collect()
    }

    /// The pattern `pat` of a transition's `on` or a rule's occasion over
    /// the machine's event type `event`, its path resolved once: the op it
    /// names, or the event's pattern, read as one.
    fn on_pattern(&mut self, pat: Node<'a, Pat>, event: Option<OpenTy>) -> OnPattern<'a> {
        let subject = event.unwrap_or_else(|| self.types.fresh_one());
        let subject = self.types.settle(subject);
        self.draft.events = Events::On;
        let read = match pat.named() {
            Some((path, fields)) => {
                let path = PathAt::of(path);
                let (names, reached) = self.resolve(pat.at(), &path, Some(subject));
                if let Some(op) = reached.symbol().and_then(OpId::of) {
                    OnPattern::Op((op, names, fields))
                } else {
                    let written = (&path, fields);
                    OnPattern::Event(self.event_pat(pat, written, (names, reached), subject))
                }
            }
            None => OnPattern::Event(self.pattern(pat, subject)),
        };
        self.draft.events = Events::No;
        read
    }

    fn served_on(
        &mut self,
        pat: Node<'a, Pat>,
        (op, read, written): OpEvent<'a>,
        names: &mut FormLocals,
    ) -> Option<Served<Building>> {
        let at = pat.at();
        if let Some(what) = self.unserved(op) {
            self.draft.build.settle_loose(read);
            let why = Reported::new(
                error_code!(TypesCode::Interface),
                self.types.tables().0.names().files().span(at),
                what.into(),
            );
            self.draft.build.note_error(why);
            return None;
        }
        let inputs = self.carried_inputs(&[op], at);
        let bound: Box<[_]> = inputs
            .iter()
            .map(|one| FormBound::of(one.as_ref()))
            .collect();
        let single_ty = (inputs.len() == 1)
            .then(|| {
                inputs[0]
                    .as_ref()
                    .map(|(_, local)| self.draft.build.local_ty(*local))
            })
            .flatten();
        let record = single_ty
            .and_then(|ty| self.record_of(ty))
            .map(|(of, _)| of);
        let fields = match (written, record, single_ty) {
            (Some(written), Some(record), Some(ty)) => {
                let matched = self.record_pat(at, record, Some(written), read, ty);
                names.extend(matched.binds.iter().cloned());
                Some(matched.id)
            }
            (Some(_), _, _) if inputs.len() > 1 => {
                self.draft.build.settle_loose(read);
                let what = "a field pattern on `on` applies to an op taking one record value";
                let why = Reported::new(
                    error_code!(TypesCode::Form),
                    self.types.tables().0.names().files().span(at),
                    what.into(),
                );
                self.draft.build.note_error(why);
                None
            }
            (Some(_), _, _) => {
                let subject = single_ty.unwrap_or_else(|| self.types.fresh_one());
                let matched = self.pattern(pat, subject);
                names.extend(matched.binds);
                None
            }
            (None, _, _) => {
                self.draft.build.settle_loose(read);
                None
            }
        };
        names.extend(inputs.into_iter().flatten());
        Some(Served {
            op,
            inputs: bound,
            fields,
        })
    }

    /// The error of a transition of `machine` on an event, `event` where its
    /// pattern names one, where the machine's line names no type of events.
    fn no_event_type(&self, machine: MachineId, at: NodeRef, event: Option<VariantId>) -> Reported {
        let names = self.types.tables().0.names();
        let symbols = names.symbols();
        let mut what = CitedText::new()
            .text(
                "a transition takes an event only where its machine's line names their type, and ",
            )
            .cite(symbols.path(machine.symbol()))
            .text(" names none: write `on` with ");
        what = match event.and_then(|event| symbols.enum_of(event)) {
            Some(of) => what.cite(symbols.path(of.symbol())),
            None => what.text("the enum of its events"),
        };
        Reported::new(
            error_code!(TypesCode::Form),
            names.files().span(at),
            what.into(),
        )
    }

    fn step_answer(&mut self, expr: Node<'a, Expr>, ops: &[OpId]) -> DraftTerm {
        let at = expr.at();
        if ops.is_empty() {
            let what = "`gives` states what an op answers, and this transition takes no op";
            let span = self.types.tables().0.names().files().span(at);
            let why = Reported::new(error_code!(TypesCode::Form), span, what.into());
            return self.broken(why, at, Vec::new());
        }
        let carried = |op: &OpId| self.types.tables().0.sigs().of(*op).ok()?.result;
        let results: Vec<_> = ops.iter().map(carried).collect();
        let Some(first) = results.iter().flatten().next().copied() else {
            let what = "`gives` states what an op answers, and this op answers nothing";
            let span = self.types.tables().0.names().files().span(at);
            let why = Reported::new(error_code!(TypesCode::Form), span, what.into());
            return self.broken(why, at, Vec::new());
        };
        if results.iter().flatten().any(|res| res.is_stream()) {
            let what = "`gives` states one value an op answers, and this op answers a stream";
            let span = self.types.tables().0.names().files().span(at);
            let why = Reported::new(error_code!(TypesCode::Form), span, what.into());
            return self.broken(why, at, Vec::new());
        }
        let expected = if results
            .iter()
            .all(|res| res.is_some_and(|res| res.ty == first.ty))
        {
            self.types.lift(first.ty)
        } else {
            let what = "the ops this transition takes answer different types, so `gives` has \
                        no one type here";
            let span = self.types.tables().0.names().files().span(at);
            let why = Reported::new(error_code!(TypesCode::Mismatch), span, what.into());
            return self.broken(why, at, Vec::new());
        };
        self.check(expr, expected)
    }

    /// Adds to `names` what the event or op at `at`, one of those a transition
    /// takes, binds. A name an earlier one binds too is one local, whose value
    /// the one taken gives, or an error where they give it no one type.
    fn alternative(&mut self, names: &mut FormLocals, binds: FormLocals, at: NodeRef) {
        let binds: BTreeMap<Name, BuiltLocal> = binds.into_iter().collect();
        for (name, local) in binds {
            let Some((_, held)) = names.iter_mut().find(|(one, _)| *one == name) else {
                names.push((name, local));
                continue;
            };
            let [first, second] = [*held, local].map(|one| self.draft.build.local_ty(one));
            let why = match self.joined(first, second) {
                Ok(Some(both)) => {
                    self.draft.build.same_local(*held, local, both);
                    continue;
                }
                Ok(None) => {
                    let what = CitedText::new()
                        .text("the events and ops this transition takes give `")
                        .text(name.as_str())
                        .text("`");
                    let what = self.not_joined(what, (first, second));
                    let span = self.types.tables().0.names().files().span(at);
                    Reported::new(error_code!(TypesCode::Mismatch), span, what.into())
                }
                Err(why) => why,
            };
            let ty = self.types.open_mut().error(why);
            *held = self.local(&name, ty, LocalKind::Pattern, at).0;
        }
    }

    pub(super) fn transition(
        &mut self,
        job: &Job<Defined<'a>>,
        machine: MachineId,
        step: InStore<'a, TransitionHead>,
        targets: Vec<(Option<Node<'a, Expr>>, bool, InStore<'a, Target>)>,
    ) -> StepParts<Building> {
        let truth = self.types.open_mut().base(Base::Bool);
        let event = self.enter_machine(machine, job.at);
        let (mut names, mut on) = (Vec::new(), Vec::new());
        for pat in step.on() {
            let mut binds = Vec::new();
            match self.on_pattern(pat, event) {
                OnPattern::Op(op_event) => {
                    if let Some(served) = self.served_on(pat, op_event, &mut binds) {
                        on.push(StepOn::Op(served));
                    }
                }
                OnPattern::Event(matched) => {
                    if event.is_none() && matched.failed.is_none() {
                        let why = self.no_event_type(machine, pat.at(), matched.event);
                        self.draft.build.note_error(why);
                    }
                    binds = matched.binds;
                    on.push(StepOn::Event(matched.id));
                }
            }
            self.alternative(&mut names, binds, pat.at());
        }
        let ops: Vec<OpId> = on
            .iter()
            .filter_map(|one| match one {
                StepOn::Op(served) => Some(served.op),
                StepOn::Event(_) => None,
            })
            .collect();
        let mut facts = Vec::new();
        let when = step.when().map(|when| {
            let (term, bound) = self.scoped(names.clone(), Vec::new(), |elab| {
                elab.tested(|elab| elab.check(when, truth))
            });
            facts = self.learn(term, true);
            names.extend(bound);
            term
        });
        let mut cases = Vec::new();
        for (guard, nondet, target) in targets {
            let (mut names, mut facts) = (names.clone(), facts.clone());
            let guard = guard.map(|guard| {
                let (term, bound) = self.scoped(names.clone(), facts.clone(), |elab| {
                    elab.tested(|elab| elab.check(guard, truth))
                });
                facts.extend(self.learn(term, true));
                names.extend(bound);
                term
            });
            let does = self.scoped(names.clone(), facts.clone(), |elab| {
                elab.does(target.calls())
            });
            let answer = target
                .gives()
                .map(|expr| self.scoped(names, facts, |elab| elab.step_answer(expr, &ops)));
            let to = target.to().fold(&mut Going {
                elab: self,
                machine,
            });
            cases.push(CaseParts {
                guard,
                nondet,
                to,
                does,
                answer,
            });
        }
        let from = step.from();
        let from = from.map(|path| self.state_at(machine, path.last()));
        StepParts {
            at: job.at,
            machine,
            from: from.collect(),
            on: on.into(),
            when,
            cases: cases.into(),
        }
    }

    fn state_at(&self, machine: MachineId, node: NodeRef) -> Result<StateSet, Reported> {
        let states = self
            .types
            .tables()
            .0
            .sigs()
            .of(machine)
            .map_err(Clone::clone)?;
        let states = states.states()?;
        self.types.tables().0.state_set(node, states)
    }

    fn record_at(&self, node: NodeRef) -> Result<RecordId, Reported> {
        let layer = self.types.tables().0;
        let not_a_record = || {
            let what = "the items of this line are given to a record";
            let span = layer.names().files().span(node);
            Reported::new(error_code!(TypesCode::Form), span, what.into())
        };
        let found = layer.names().found_at(node).symbol_or(not_a_record)?;
        let of = layer.names().layouts().named(found)?;
        RecordId::of(of).ok_or_else(not_a_record)
    }

    pub(super) fn items(
        &mut self,
        at: NodeRef,
        record: NodeRef,
        items: InlineParts<'a, Item>,
    ) -> DraftTerm {
        match self.record_at(record) {
            Ok(of) => {
                let args = self.types.args_of(of);
                let built = self.build_record(at, (of, &args), items, None);
                self.draft.value = Some(BuiltValue {
                    term: built,
                    of,
                    args,
                });
                built
            }
            Err(why) => self.broken(why, at, Vec::new()),
        }
    }

    pub(super) fn close_value(&mut self, value: BuiltValue) {
        let BuiltValue { term, of, args } = value;
        let args: Vec<OpenTy> = args.into_iter().map(|arg| self.types.settle(arg)).collect();
        let unsolved =
            (args.iter()).position(|arg| self.types.tables().1.find_var(*arg, &|_| true).is_some());
        let params = self
            .types
            .tables()
            .0
            .names()
            .symbols()
            .under::<TypeParamId>(of);
        let Some(param) = unsolved.and_then(|place| params.get(place)).copied() else {
            self.draft.gives = Some(self.types.open_mut().record(of, args));
            return;
        };
        if self.cause(&[term]).is_some() {
            return;
        }
        let symbols = self.types.tables().0.names().symbols();
        let what = CitedText::new()
            .text("no field of this value says the type argument ")
            .cite(symbols.path(param.symbol()))
            .text(" of ")
            .cite(symbols.path(of.symbol()))
            .text(": give the field that fixes it");
        self.fail_in_place(term, error_code!(TypesCode::Form), what);
    }
}

#[derive(Debug)]
pub(super) struct BuiltValue {
    term: DraftTerm,
    of: RecordId,
    args: Vec<OpenTy>,
}

impl<'a> Elab<'_, 'a> {
    pub(super) fn attribute_at(
        &mut self,
        job: &Job<Defined<'a>>,
        site: AttrSite,
        attr: InStore<'a, Attr>,
    ) -> AttrParts<Building> {
        match self.record_at(site.at) {
            Ok(of) => self.attribute(job, of, attr.items(), site.on),
            Err(why) => {
                let failed = self.broken(why, site.at, Vec::new());
                AttrParts::Failed([failed].into())
            }
        }
    }

    fn attribute(
        &mut self,
        job: &Job<Defined<'a>>,
        of: RecordId,
        items: InlineParts<'a, Item>,
        on: Holder,
    ) -> AttrParts<Building> {
        let definition = AnswerId::of(job.owner).map(|of| Callee::from(Callable::Answer(of)));
        let Carried {
            params,
            names,
            gives,
        } = match definition.or_else(|| self.callee_of(job.owner)) {
            Some(callee) => AttrCarries {
                elab: self,
                at: job.at,
            }
            .of_callee(callee),
            None => Carried::default(),
        };
        let states_an_answer = self.types.tables().0.names().is_answer_mark(of);
        let answer_ty = gives.or_else(|| {
            if !states_an_answer {
                return None;
            }
            if let Some(konst) = ConstId::of(job.owner) {
                let ty = *self.types.tables().0.sigs().of(konst).ok()?;
                return Some(self.types.lift(ty));
            }
            if let Some(alias) = AliasId::of(job.owner) {
                let ty = *self.types.tables().0.sigs().of(alias).ok()?;
                return Some(self.types.lift(ty));
            }
            if let Some(rec) = RecordId::of(job.owner) {
                let params: Vec<TypeParamId> = self
                    .types
                    .tables()
                    .0
                    .names()
                    .symbols()
                    .under::<TypeParamId>(rec)
                    .to_vec();
                let args: Vec<OpenTy> = params
                    .into_iter()
                    .map(|param| self.types.open_mut().param(param))
                    .collect();
                return Some(self.types.open_mut().record(rec, args));
            }
            None
        });
        let args = match answer_ty.filter(|_| states_an_answer) {
            Some(ty) => vec![ty],
            None => self.types.args_of(of),
        };
        let prev_visible = self.draft.visible_names;
        self.draft.visible_names = self.types.tables().0.names().is_holds_by_mark(of);
        let given = self.scoped(names, Vec::new(), |elab| {
            elab.given(job.at, (of, &args), items, on)
        });
        self.draft.visible_names = prev_visible;
        if !args.is_empty() {
            self.draft.attr_args.push((of, args));
        }
        match given {
            Ok((value, given)) => AttrParts::Of(AttrOf {
                record: of,
                params,
                given: given.into(),
                value,
            }),
            Err(failed) => AttrParts::Failed([failed].into()),
        }
    }
}

struct Doing<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
}

impl<'p> StepFold<'p> for Doing<'_, '_, 'p> {
    type Out = Does<Building>;

    fn unwind(&mut self) -> Does<Building> {
        Does::Unwind
    }

    fn call(&mut self, invoke: InStore<'p, Invoke>) -> Does<Building> {
        Does::Call(self.elab.made(invoke))
    }
}

struct Going<'f, 'e, 'a> {
    elab: &'f Elab<'e, 'a>,
    machine: MachineId,
}

impl<'p> GoalFold<'p> for Going<'_, '_, 'p> {
    type Out = Result<Goes, Reported>;

    fn state(&mut self, path: InStore<'p, Path>) -> Result<Goes, Reported> {
        let at = path.last();
        self.elab.state_at(self.machine, at).map(Goes::to_states)
    }

    fn exit(&mut self) -> Result<Goes, Reported> {
        Ok(Goes::EXIT)
    }

    fn stay(&mut self) -> Result<Goes, Reported> {
        Ok(Goes::STAY)
    }

    fn refuse(&mut self) -> Result<Goes, Reported> {
        Ok(Goes::REFUSE)
    }
}

/// What the node that carries an attribute binds for it, by name, and the type of what
/// it gives.
#[derive(Default)]
struct Carried {
    params: Box<[BuiltLocal]>,
    names: FormLocals,
    gives: Option<OpenTy>,
}

struct AttrCarries<'v, 'e, 'a> {
    elab: &'v mut Elab<'e, 'a>,
    at: NodeRef,
}

impl AttrCarries<'_, '_, '_> {
    fn params<V>(&mut self, owner: V) -> Carried
    where
        V: Signs<Sig: SigFacts + SignedWhole>,
    {
        let (params, gives) = self.elab.signed(owner);
        Carried {
            params: params.into(),
            names: Vec::new(),
            gives,
        }
    }

    fn of_callee(&mut self, callee: Callee) -> Carried {
        match callee {
            Callee::Fn(of) => self.params(of),
            Callee::Method(of) => self.params(of),
            Callee::Made(made) => match made {
                StepMade::Effect(of) => self.params(of),
                StepMade::Method(of) => self.params(of),
                StepMade::Op(op) => {
                    let names: FormLocals = self
                        .elab
                        .carried_inputs(&[op], self.at)
                        .into_iter()
                        .flatten()
                        .collect();
                    Carried {
                        params: names.iter().map(|(_, local)| *local).collect(),
                        names,
                        gives: None,
                    }
                }
                StepMade::Provided(provided) => self.of_provided(provided),
            },
            Callee::Provided(provided) => self.of_provided(provided),
        }
    }

    fn of_provided(&mut self, provided: Provided) -> Carried {
        match provided.answer() {
            Some(answer) => {
                let answering = self.elab.answering(answer);
                Carried {
                    params: answering.params.into(),
                    names: answering.names,
                    gives: answering.answer,
                }
            }
            None => Carried::default(),
        }
    }
}
