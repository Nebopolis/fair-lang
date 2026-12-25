//! The forms that hold more than one expression, and the names a
//! declaration's own line leaves for this stage.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::Name;
use fair_lang_base::{FileId, Reported, error_code};
use fair_names::declare::ReachedScopes;
use fair_names::language::Discharge;
use fair_names::path_at::PathAt;
use fair_names::scope::{Instance, Mixed, Named, Resolution};
use fair_names::symbols::forms::FormLocal;
use fair_names::symbols::{
    AnswerId, Callable, ComponentId, Doer, EachId, EffectId, FieldId, Group as _, Holder,
    InterfaceId, MachineId, MethodId, OpId, Provider, RecordId, Routine, RuleId, StandsIn, Sym,
    TypeParamId, VarId, VariantId,
};
use fair_sema::calls::{PreCalls, ReachedBy};
use fair_sema::form::occasion::Occasion;
use fair_sema::form::stands::RuleStands;
use fair_sema::form::{
    AttrOf, AttrParts, AttrSite, Carrier, CaseParts, Does, EffectParts, Goes, RuleParts, Served,
    StepOn, StepParts, Taken, Under,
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
use fair_types::read::Reader;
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
    todo!()
}

pub(super) fn link_reached(
    reach: &PreCalls,
    reader: &mut Reader<'_>,
    routines: BTreeMap<Routine, ReachedScopes>,
) -> Doers {
    todo!()
}

fn stands_under<'a>(
    elab: &mut Elab<'_, 'a>,
    job: &Job<Defined<'a>>,
    head: InStore<'a, RuleHead>,
    of: Routine,
) -> (RuleStands<Building>, FormLocals, Option<OpenTy>) {
    todo!()
}

impl Doers {
    /// The type the machines that reach `of` run over, where it is one.
    pub(super) fn held(&self, of: Routine) -> Option<TyId> {
        todo!()
    }
}

pub(super) fn flows(reader: &mut Reader<'_>) {
    todo!()
}

impl<'a> Elab<'_, 'a> {
    fn instance(&mut self, ty: OpenTy, at: NodeRef) {
        todo!()
    }

    fn enter_machine(&mut self, machine: MachineId, at: NodeRef) -> Option<OpenTy> {
        todo!()
    }

    pub(super) fn enter_reached(&mut self, reached: Routine, at: NodeRef) {
        todo!()
    }

    /// An error at `at`, which a rule's occasion states.
    fn refused(&self, at: NodeRef, what: &str) -> Reported {
        todo!()
    }

    fn occasion(&mut self, expr: Node<'a, Expr>, event: Option<OpenTy>) -> OnRead {
        todo!()
    }

    /// The pattern `pat` a disjunct of a rule's `when` is written as, read
    /// as a transition's `on` pattern over the machine's event type `event`.
    fn occasion_pattern(&mut self, pat: Node<'a, Pat>, event: Option<OpenTy>) -> OnRead {
        todo!()
    }

    fn carried_answer(&mut self, ops: &[OpId], at: NodeRef) -> Option<(Name, BuiltLocal)> {
        todo!()
    }

    fn carried_inputs(&mut self, ops: &[OpId], at: NodeRef) -> Vec<Option<(Name, BuiltLocal)>> {
        todo!()
    }

    fn stands(
        &mut self,
        rule: RuleId,
        job: &Job<Defined<'a>>,
        head: InStore<'a, RuleHead>,
    ) -> (RuleStands<Building>, FormLocals, Option<OpenTy>) {
        todo!()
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
        todo!()
    }

    fn under_answer(
        &mut self,
        answer: AnswerId,
        _job: &Job<Defined<'a>>,
        head: InStore<'a, RuleHead>,
    ) -> (RuleStands<Building>, FormLocals, Option<OpenTy>) {
        todo!()
    }

    pub(super) fn answering(&mut self, answer: AnswerId) -> Answering {
        todo!()
    }

    fn occasions(&mut self, when: Option<Node<'a, Expr>>, event: Option<OpenTy>) -> Occasions<'a> {
        todo!()
    }

    /// Why the disjuncts `named` of the conjunct `conjunct` of a rule's
    /// `when`, after the steps `before` its earlier conjuncts take, stand
    /// as no occasion and no condition, where they hold an error or an
    /// event pattern stands among them as it may not.
    fn refusal(
        &mut self,
        conjunct: Node<'a, Expr>,
        named: &[OnRead],
        before: &[Taken<Building>],
    ) -> Option<Reported> {
        todo!()
    }

    pub(super) fn rule(
        &mut self,
        job: &Job<Defined<'a>>,
        rule: RuleId,
        head: InStore<'a, RuleHead>,
    ) -> RuleParts<Building> {
        todo!()
    }

    fn answerer(&mut self, ops: &[OpId], at: NodeRef) -> Option<(Name, BuiltLocal)> {
        todo!()
    }

    fn shown(&self, head: InStore<'a, RuleHead>) -> Result<Discharge, Reported> {
        todo!()
    }

    fn does(&mut self, calls: InlineParts<'a, DoCall>) -> Box<[Does<Building>]> {
        todo!()
    }

    fn made(&mut self, invoke: InStore<'a, Invoke>) -> DraftTerm {
        todo!()
    }

    fn unmade(
        &mut self,
        at: NodeRef,
        args: &[Node<'a, Expr>],
        fault: Option<Reported>,
        settle: bool,
    ) -> DraftTerm {
        todo!()
    }

    fn settled_value(&mut self, path: &PathAt) -> DraftTerm {
        todo!()
    }

    pub(super) fn effect(
        &mut self,
        job: &Job<Defined<'a>>,
        effect: EffectId,
        head: InStore<'a, EffectHead>,
    ) -> EffectParts<Building> {
        todo!()
    }

    fn places(&mut self, paths: InlineParts<'a, Path>) -> Box<[DraftTerm]> {
        todo!()
    }

    pub(super) fn frame(
        &mut self,
        answer: AnswerId,
        frame: InStore<'a, AnswerFrame>,
    ) -> EffectParts<Building> {
        todo!()
    }

    pub(super) fn method_frame(
        &mut self,
        method: MethodId,
        frame: InStore<'a, AnswerFrame>,
    ) -> EffectParts<Building> {
        todo!()
    }

    fn method_places(
        &mut self,
        method: MethodId,
        params: &[BuiltLocal],
        paths: InlineParts<'a, Path>,
    ) -> Box<[DraftTerm]> {
        todo!()
    }

    /// The pattern `pat` of a transition's `on` or a rule's occasion over
    /// the machine's event type `event`, its path resolved once: the op it
    /// names, or the event's pattern, read as one.
    fn on_pattern(&mut self, pat: Node<'a, Pat>, event: Option<OpenTy>) -> OnPattern<'a> {
        todo!()
    }

    fn served_on(
        &mut self,
        pat: Node<'a, Pat>,
        (op, read, written): OpEvent<'a>,
        names: &mut FormLocals,
    ) -> Option<Served<Building>> {
        todo!()
    }

    fn step_answer(&mut self, expr: Node<'a, Expr>, ops: &[OpId]) -> DraftTerm {
        todo!()
    }

    pub(super) fn transition(
        &mut self,
        job: &Job<Defined<'a>>,
        machine: MachineId,
        step: InStore<'a, TransitionHead>,
        targets: Vec<(Option<Node<'a, Expr>>, bool, InStore<'a, Target>)>,
    ) -> StepParts<Building> {
        todo!()
    }

    fn state_at(&self, machine: MachineId, node: NodeRef) -> Result<StateSet, Reported> {
        todo!()
    }

    fn record_at(&self, node: NodeRef) -> Result<RecordId, Reported> {
        todo!()
    }

    pub(super) fn items(
        &mut self,
        at: NodeRef,
        record: NodeRef,
        items: InlineParts<'a, Item>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn close_value(&mut self, value: BuiltValue) {
        todo!()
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
    ) -> (Carrier<Building>, AttrParts<Building>) {
        todo!()
    }

    fn attribute(
        &mut self,
        job: &Job<Defined<'a>>,
        of: RecordId,
        items: InlineParts<'a, Item>,
        on: Holder,
    ) -> (Carrier<Building>, AttrParts<Building>) {
        todo!()
    }
}

struct Doing<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
}

impl<'p> StepFold<'p> for Doing<'_, '_, 'p> {
    type Out = Does<Building>;

    fn unwind(&mut self) -> Does<Building> {
        todo!()
    }

    fn call(&mut self, invoke: InStore<'p, Invoke>) -> Does<Building> {
        todo!()
    }
}

struct Going<'f, 'e, 'a> {
    elab: &'f Elab<'e, 'a>,
    machine: MachineId,
}

impl<'p> GoalFold<'p> for Going<'_, '_, 'p> {
    type Out = Result<Goes, Reported>;

    fn state(&mut self, path: InStore<'p, Path>) -> Result<Goes, Reported> {
        todo!()
    }

    fn exit(&mut self) -> Result<Goes, Reported> {
        todo!()
    }

    fn stay(&mut self) -> Result<Goes, Reported> {
        todo!()
    }

    fn refuse(&mut self) -> Result<Goes, Reported> {
        todo!()
    }
}

struct AttrCarries<'v, 'e, 'a> {
    elab: &'v mut Elab<'e, 'a>,
    at: NodeRef,
}

impl AttrCarries<'_, '_, '_> {
    fn params<V>(&mut self, owner: V) -> (Carrier<Building>, FormLocals)
    where
        V: Signs<Sig: SigFacts + SignedWhole>,
    {
        todo!()
    }

    fn of_callee(&mut self, callee: Callee) -> (Carrier<Building>, FormLocals) {
        todo!()
    }

    fn of_provided(&mut self, provided: Provided) -> (Carrier<Building>, FormLocals) {
        todo!()
    }
}
