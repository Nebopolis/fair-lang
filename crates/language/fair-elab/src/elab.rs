//! Elaboration: the one pass that reads the syntax of an expression. It
//! takes an expression and the type asked of it, and gives a core term in
//! [`fair_terms::Build`]. Building the term is the type check: a name that
//! names nothing, a value of another type than the one asked and an operator
//! with no rule for its operands are each a term that is an error, with the
//! one diagnostic of the fault.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use fair_base::{Name, Parts};
use fair_lang_base::{ErrorCode, FileId, Id, MapAll as _, MapParts, Reported, error_code};
use fair_names::codes::NamesCode;
use fair_names::declare::{AttrAt, Unelaborated};
use fair_names::language::Warrant;
use fair_names::layer::{DeclaredFiles, Files};
use fair_names::scope::{Named, ScopeId};
use fair_names::symbols::declared::DeclAt;
use fair_names::symbols::{
    AliasId, AnswerId, Callable, ComponentId, ConstId, Declares, EachId, EffectId, EnumId, FieldId,
    FieldOwner, FnId, Group as _, Holder, InterfaceId, MachineId, MethodId, OpId, ParamId,
    ProvisionId, RecordId, Routine, RuleId, SectionId, SubsetId, Sym, UnitId, ValueId, VarId,
    VariantId, VariantOwner,
};
use fair_names::with_kinds;
use fair_sema::elaborated::{
    DesignElaborated, DesignLayer, ElabVocab, Elaborating, StdElaborated, StdLayer,
};
use fair_sema::form::{AttrSite, CondParts, FnParts, ValueParts, Valued};
use fair_syntax::{
    AliasDecl, AnswerDecl, AnswerFrame, Attr, Case, ComponentDecl, ConstDecl, ConstHead, DefFold,
    EffectDecl, EffectHead, EnumDecl, Expr, ExtremeBy, FieldDecl, FnDecl, InStore, InterfaceDecl,
    MachineDecl, Member, MethodDecl, Node, NodeId, NodeRef, OpDecl, OpHead, ProvidesDecl,
    ReadLines, RecordDecl, RuleDecl, RuleHead, SectionDecl, Slot, Stored, SubsetDecl, Transition,
    TransitionHead, UnitDecl, ValueDecl, ValueExpr, ValueHead, ValueHole, VarDecl, VariantDecl,
};
use fair_terms::{
    Arose, AskHow, Build, Building, Built, BuiltLocal, BuiltPat, Callee, Fact, Form as TermForm,
    Kept, LocalBinding, Roots, Terms,
};
use fair_types::asks::RefineId;
use fair_types::codes::TypesCode;
use fair_types::kind::{Base, Infer, OpenTy, TyId, Types};
use fair_types::read::LocalKind;
use fair_types::signs::Signs;
use fair_types::{SigFacts, SignedFiles, SignedWhole, Trial, Unifier};

use crate::stood::Events;
use crate::{decl, expr};

struct Driver<'e, K> {
    sink: Elaborating<K>,
    vocab: ElabVocab,
    files: &'e Files,
    open: Types<Infer>,
    defaults: &'e BTreeSet<FieldId>,
    doers: &'e decl::Doers,
}

macro_rules! run_body {
    (
        $self:expr,
        $job:expr,
        |$elab:ident| $build:expr,
        |$s:ident, $t:ident, $p:ident, $sc:ident, $g:ident| $store:expr $(,)?
    ) => {{
        let draft = DraftBody::of($job, $self.sink.signed().names());
        let scope = draft.scope;
        let ($t, $p, failed_pats, $g) = {
            let lifespan_events = $self.sink.lifespan_events().clone();
            let mut reader = $self.sink.reader($self.files);
            let read = finish_body(
                (reader.unifier(&mut $self.open), draft),
                &$self.vocab,
                $self.files,
                $self.defaults,
                $self.doers,
                &lifespan_events,
                |$elab| $build,
            );
            for (node, is) in read.settled {
                reader.settle_name(node.file, node.slot, is);
            }
            (read.terms, read.parts, read.failed_pats, read.gives)
        };
        $self.sink.note_failed_pats(failed_pats);
        let $s = &mut $self.sink;
        let $sc = scope;
        $store
    }};
}

impl<'a, K> Driver<'a, K> {
    fn lines(&mut self, lines: Vec<Job<ValueLine<'a>>>) {
        for line in lines {
            let value = line.is.value;
            let head = line.is.head;
            let at = line.at;
            let ty = run_body!(
                self,
                &line,
                |elab| {
                    let root = elab.items(at, head.record().last(), head.items());
                    (
                        ValueParts::<Building> {
                            of: Valued::Line(value),
                            root,
                        },
                        None,
                    )
                },
                |sink, terms, parts, scope, gives| {
                    let ty = gives.unwrap_or_else(|| terms.term(parts.root).ty());
                    sink.value(terms, parts, scope);
                    ty
                },
            );
            if self.sink.signed().sigs().value(value).is_none() {
                self.sink.reader(self.files).solve(value, ty);
            }
        }
    }

    fn rest(&mut self, jobs: &[Job<Defined<'a>>]) {
        for job in jobs {
            self.defined(job);
        }
    }

    fn defined(&mut self, job: &Job<Defined<'a>>) {
        let at = job.at;
        match job.is {
            Defined::Function(of, decl) => run_body!(
                self,
                job,
                |elab| elab.function_parts(at, of, decl),
                |s, t, p, sc, _g| s.function(t, p, sc),
            ),
            Defined::Method(of, decl) => run_body!(
                self,
                job,
                |elab| elab.method_parts(at, of, decl),
                |s, t, p, sc, _g| s.function(t, p, sc),
            ),
            Defined::MethodFrame(of, frame) => run_body!(
                self,
                job,
                |elab| (elab.method_frame(of, frame), None),
                |s, t, p, sc, _g| s.effect(t, p, sc),
            ),
            Defined::Definition(of, decl) => run_body!(
                self,
                job,
                |elab| elab.definition_parts(at, of, decl),
                |s, t, p, sc, _g| s.function(t, p, sc),
            ),
            Defined::Frame(of, frame) => run_body!(
                self,
                job,
                |elab| (elab.frame(of, frame), None),
                |s, t, p, sc, _g| s.effect(t, p, sc),
            ),
            Defined::Value(id, head) => run_body!(
                self,
                job,
                |elab| {
                    let of = Valued::Const(id);
                    let root = elab.defined_value(at, id, of.arose(), |with| head.is().fold(with));
                    (ValueParts::<Building> { of, root }, None)
                },
                |s, t, p, sc, _g| s.value(t, p, sc),
            ),
            Defined::Default(id, default) => run_body!(
                self,
                job,
                |elab| {
                    let of = Valued::Default(id);
                    let root = elab.defined_value(at, id, of.arose(), |with| default.fold(with));
                    (ValueParts::<Building> { of, root }, None)
                },
                |s, t, p, sc, _g| s.value(t, p, sc),
            ),
            Defined::Refine { id, pred, of } => run_body!(
                self,
                job,
                |elab| {
                    let (itself, root) = elab.refinement(id, pred, (of, at));
                    (
                        CondParts::<Building> {
                            of: id,
                            itself,
                            root,
                        },
                        None,
                    )
                },
                |s, t, p, sc, _g| s.refinement(t, p, sc),
            ),
            Defined::Rule(rule, head, warrant) => run_body!(
                self,
                job,
                |elab| {
                    let parts = elab.rule(job, rule, head, warrant);
                    let failure = parts.by.as_ref().err().cloned();
                    (parts, failure)
                },
                |s, t, p, sc, _g| s.rule(t, p, sc),
            ),
            Defined::Effect(effect, head) => run_body!(
                self,
                job,
                |elab| (elab.effect(job, effect, head), None),
                |s, t, p, sc, _g| s.effect(t, p, sc),
            ),
            Defined::Transition(machine, step, head) => run_body!(
                self,
                job,
                |elab| (elab.transition(job, machine, head, step.cases()), None),
                |s, t, p, sc, _g| s.transition(t, p, sc),
            ),
            Defined::Attribute(site, attr) => run_body!(
                self,
                job,
                |elab| (elab.attribute_at(job, site, attr), None),
                |s, t, p, sc, _g| s.attribute(t, site, p, sc),
            ),
        }
    }
}

struct Driven<K> {
    sink: Elaborating<K>,
    within: BTreeMap<NodeRef, NodeRef>,
    unread: Vec<(NodeRef, Reported)>,
}

fn drive<'p, K>(files: &'p Files, mut sink: Elaborating<K>, left: Unelaborated<'p>) -> Driven<K> {
    let Unelaborated {
        routines,
        attrs,
        within,
        calls,
        unread,
    } = left;
    let (lines, jobs) = jobs(sink.signed(), files, &attrs);
    let reach = sink.pre_calls(calls);
    let mut defaults = sink.default_fields();
    defaults.extend(jobs.iter().filter_map(|job| {
        let Defined::Default(field, _) = job.is else {
            return None;
        };
        Some(field)
    }));
    let doers = {
        let mut reader = sink.reader(files);
        let doers = decl::link_reached(&reach, &mut reader, routines);
        decl::flows(&mut reader);
        doers
    };
    let open = sink.signed().open();
    let vocab = sink.vocab();
    let mut driver = Driver {
        sink,
        vocab,
        files,
        open,
        defaults: &defaults,
        doers: &doers,
    };
    let mut done_refines: std::collections::BTreeSet<RefineId> = jobs
        .iter()
        .filter_map(|job| match job.is {
            Defined::Refine { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    driver.lines(lines);
    driver.rest(&jobs);
    loop {
        let mut extra = Vec::new();
        refinements(driver.sink.signed(), files, &mut extra);
        extra.retain(|job| match job.is {
            Defined::Refine { id, .. } => done_refines.insert(id),
            _ => false,
        });
        if extra.is_empty() {
            break;
        }
        driver.rest(&extra);
    }
    Driven {
        sink: driver.sink,
        within,
        unread,
    }
}

pub(crate) fn run_std<'p, R: fair_names::marks::Role>(
    files: &'p Files,
    sink: Elaborating<StdLayer<R>>,
    left: Unelaborated<'p>,
) -> StdElaborated<R> {
    let driven = drive(files, sink, left);
    driven.sink.finish(&driven.within, driven.unread)
}

pub(crate) fn run_design<'p>(
    files: &'p Files,
    sink: Elaborating<DesignLayer>,
    left: Unelaborated<'p>,
) -> DesignElaborated {
    let driven = drive(files, sink, left);
    driven.sink.finish(&driven.within, driven.unread)
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Defined<'p> {
    Function(FnId, Node<'p, FnDecl>),
    Method(MethodId, Node<'p, MethodDecl>),
    MethodFrame(MethodId, InStore<'p, AnswerFrame>),
    Definition(AnswerId, Node<'p, AnswerDecl>),
    Frame(AnswerId, InStore<'p, AnswerFrame>),
    Value(ConstId, InStore<'p, ConstHead>),
    Rule(RuleId, InStore<'p, RuleHead>, Warrant),
    Effect(EffectId, InStore<'p, EffectHead>),
    Transition(MachineId, Node<'p, Transition>, InStore<'p, TransitionHead>),
    Attribute(AttrSite, InStore<'p, Attr>),
    Default(FieldId, InStore<'p, ValueExpr>),
    Refine {
        id: RefineId,
        /// None where attributes of fields state it.
        pred: Option<Node<'p, Expr>>,
        of: TyId,
    },
}

#[derive(Clone, Copy, Debug)]
struct ValueLine<'p> {
    value: ValueId,
    head: InStore<'p, ValueHead>,
}

#[derive(Clone, Debug)]
pub(crate) struct Job<D> {
    pub(crate) owner: Sym,
    pub(crate) at: NodeRef,
    scope: Option<ScopeId>,
    is: D,
}

struct Definer<'x, 'e, 'a> {
    elab: &'x mut Elab<'e, 'a>,
    at: NodeRef,
    taken: &'x [BuiltLocal],
    want: Option<OpenTy>,
}

impl Definer<'_, '_, '_> {
    fn standing(&mut self, root: Built) -> Built {
        self.elab.failed_at(root, self.at)
    }

    fn unfit(&mut self) -> Built {
        let what = "a function is defined by a value, a hole, a choice or its cases";
        let root = self
            .elab
            .fail(error_code!(NamesCode::Internal), self.at, what, Vec::new());
        self.standing(root)
    }
}

impl<'p> DefFold<'p> for Definer<'_, '_, 'p> {
    type Out = Built;

    fn value(&mut self, value: Node<'p, Expr>) -> Built {
        match self.want {
            Some(want) => self.elab.check(value, want),
            None => self.elab.infer(value, None),
        }
    }
    fn hole(&mut self, hole: InStore<'p, ValueHole>) -> Built {
        let root = self.elab.hole(self.at, hole, self.want);
        self.standing(root)
    }
    fn free_among(&mut self, set: Node<'p, Expr>, refine: Option<Node<'p, Expr>>) -> Built {
        let root = self.elab.free_among(self.at, set, refine, self.want);
        self.standing(root)
    }
    fn free_extreme(&mut self, keyed: InStore<'p, ExtremeBy>) -> Built {
        let root = self.elab.free_extreme(self.at, keyed, self.want);
        self.standing(root)
    }
    fn cases(&mut self, cases: ReadLines<'p, Case>) -> Built {
        let cases: Vec<_> = cases.collect();
        let root = self.elab.cases(self.at, self.taken, &cases, self.want);
        self.standing(root)
    }
    fn unbound(&mut self) -> Built {
        self.unfit()
    }
    fn frame(&mut self, _: InStore<'p, AnswerFrame>) -> Built {
        self.unfit()
    }
}

fn refinements<'p>(signed: &SignedFiles, files: &'p Files, jobs: &mut Vec<Job<Defined<'p>>>) {
    let shapes = signed.shapes();
    for (id, of) in signed.refined_types() {
        let (pred_node, scope, stated_by) = shapes.refine_site(id);
        let file = pred_node.file;
        let written = (pred_node.slot.of::<Expr>()).filter(|_| files.parsed().holds(file));
        let pred = written.and_then(|slot| files.node(NodeId { file, slot }));
        if pred.is_some() || !shapes.apart_by(id).is_empty() {
            jobs.push(Job {
                owner: stated_by,
                at: pred_node,
                scope: Some(scope),
                is: Defined::Refine { id, pred, of },
            });
        }
    }
}

fn jobs<'p>(
    signed: &SignedFiles,
    files: &'p Files,
    attrs: &[AttrAt<'p>],
) -> (Vec<Job<ValueLine<'p>>>, Vec<Job<Defined<'p>>>) {
    let mut listing = ElabJobs {
        signed,
        files,
        facts: (attrs.iter())
            .filter(|at| {
                let record = signed.names().symbol_at(at.attr.record().last());
                record.is_some_and(|record| signed.names().is_fact_mark(record))
            })
            .map(|at| at.holder)
            .collect(),
        lines: Vec::new(),
        jobs: Vec::new(),
    };
    let jobs = &mut listing.jobs;
    for at in attrs {
        let AttrAt {
            attr,
            holder,
            scope,
            owner,
        } = *at;
        let site = AttrSite {
            at: attr.record().last(),
            on: holder,
        };
        jobs.extend(owner.map(|owner| Job {
            owner,
            at: site.at,
            scope: Some(scope),
            is: Defined::Attribute(site, attr),
        }));
    }
    for decl in signed.names().decls() {
        listing.declared(decl);
    }
    refinements(signed, files, &mut listing.jobs);
    (listing.lines, listing.jobs)
}

pub(crate) struct ElabJobs<'s, 'p> {
    signed: &'s SignedFiles,
    files: &'p Files,
    /// Each node that carries std's mark of a fact of the outside world.
    facts: BTreeSet<Holder>,
    lines: Vec<Job<ValueLine<'p>>>,
    jobs: Vec<Job<Defined<'p>>>,
}

impl<'p> ElabJobs<'_, 'p> {
    fn node<D: Stored>(&self, at: NodeId<Id<D>>) -> Option<Node<'p, D>> {
        self.files.node(at)
    }

    fn job<V: Declares>(&mut self, of: V, at: NodeId<Id<V::Decl>>, is: Defined<'p>) {
        self.jobs.push(Job {
            owner: of.symbol(),
            at: at.into(),
            scope: self.signed.names().scopes().inside(of.symbol()),
            is,
        });
    }

    fn defaults(
        &mut self,
        owners: impl IntoIterator<Item = FieldOwner>,
        fields: impl Iterator<Item = InStore<'p, FieldDecl>>,
    ) {
        let symbols = self.signed.names().symbols();
        let stated: BTreeMap<Id<Member>, InStore<'p, ValueExpr>> = fields
            .filter_map(|field| Some((field.name().place().slot, field.default()?)))
            .collect();
        for owner in owners {
            for field in symbols.under::<FieldId>(owner) {
                let at = symbols.at(*field);
                let Some(default) = stated.get(&at.name.slot) else {
                    continue;
                };
                let typed = NodeId {
                    file: at.name.file,
                    slot: Slot::from(at.ty),
                };
                self.jobs.push(Job {
                    owner: field.symbol(),
                    at: at.name.into(),
                    scope: self.signed.names().type_scope(typed),
                    is: Defined::Default(*field, *default),
                });
            }
        }
    }
}

macro_rules! list_declared {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident $(, decl: $decl:ty)?;
    )*) => {
        impl ElabJobs<'_, '_> {
            fn declared(&mut self, decl: DeclAt) {
                match decl {
                    $($(
                        DeclAt::$kind(id, at) => <$decl as DeclJobs<$view>>::list(self, id, at),
                    )?)*
                }
            }
        }
    };
}

with_kinds!(list_declared);

pub(crate) trait DeclJobs<V>: Stored {
    fn list(listing: &mut ElabJobs<'_, '_>, of: V, at: NodeId<Id<Self>>);
}

impl DeclJobs<FnId> for FnDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: FnId, at: NodeId<Id<FnDecl>>) {
        let Some(node) = listing.node(at) else {
            return;
        };
        if node.head().is_err() {
            return;
        }
        if node.is_defined() {
            listing.job(of, at, Defined::Function(of, node));
        }
    }
}

impl DeclJobs<MethodId> for MethodDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: MethodId, at: NodeId<Id<MethodDecl>>) {
        let Some(node) = listing.node(at) else {
            return;
        };
        if node.head().is_err() {
            return;
        }
        let defined = if let Some(frame) = node.frame() {
            Some(Defined::MethodFrame(of, frame))
        } else if node.is_defined() {
            Some(Defined::Method(of, node))
        } else {
            None
        };
        if let Some(is) = defined {
            listing.job(of, at, is);
        }
    }
}

impl DeclJobs<AnswerId> for AnswerDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: AnswerId, at: NodeId<Id<AnswerDecl>>) {
        let Some(node) = listing.node(at) else {
            return;
        };
        if node.head().is_err() {
            return;
        }
        let defined = if let Some(frame) = node.frame() {
            Some(Defined::Frame(of, frame))
        } else if node.is_defined() {
            Some(Defined::Definition(of, node))
        } else {
            None
        };
        if let Some(is) = defined {
            listing.job(of, at, is);
        }
    }
}

impl DeclJobs<ConstId> for ConstDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: ConstId, at: NodeId<Id<ConstDecl>>) {
        let Some(head) = listing.node(at).and_then(|node| node.head().ok()) else {
            return;
        };
        listing.jobs.push(Job {
            owner: of.symbol(),
            at: at.into(),
            scope: listing.signed.names().type_scope(head.ty().at()),
            is: Defined::Value(of, head),
        });
    }
}

impl DeclJobs<RecordId> for RecordDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: RecordId, at: NodeId<Id<RecordDecl>>) {
        let head = listing.node(at).and_then(|node| node.head().ok());
        let fields = head.into_iter().flat_map(|head| head.slots().fields());
        listing.defaults([FieldOwner::Record(of)], fields);
    }
}

impl DeclJobs<EnumId> for EnumDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: EnumId, at: NodeId<Id<EnumDecl>>) {
        let variants = listing.node(at).into_iter().flat_map(Node::variants);
        let fields = variants.flat_map(InStore::<VariantDecl>::fields);
        let held = listing.signed.names().symbols().variants(of);
        listing.defaults(
            held.iter().map(|variant| FieldOwner::Variant(*variant)),
            fields,
        );
    }
}

impl DeclJobs<OpId> for OpDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: OpId, at: NodeId<Id<OpDecl>>) {
        let head = listing.node(at).and_then(|node| node.head().ok());
        let gives = head.and_then(InStore::<OpHead>::result);
        let variants = gives
            .into_iter()
            .flat_map(|result| result.gives().variants());
        let fields = variants.flat_map(InStore::<VariantDecl>::fields);
        let gives = listing
            .signed
            .names()
            .symbols()
            .under::<VariantId>(VariantOwner::Op(of));
        listing.defaults(
            gives.iter().map(|variant| FieldOwner::Variant(*variant)),
            fields,
        );
    }
}

impl DeclJobs<RuleId> for RuleDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: RuleId, at: NodeId<Id<RuleDecl>>) {
        if let Some(head) = listing.node(at).and_then(|node| node.head().ok()) {
            let warrant = if listing.facts.contains(&Holder::Decl(of.symbol())) {
                Warrant::Fact
            } else {
                Warrant::Check
            };
            listing.job(of, at, Defined::Rule(of, head, warrant));
        }
    }
}

impl DeclJobs<EffectId> for EffectDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: EffectId, at: NodeId<Id<EffectDecl>>) {
        let written = |head: &InStore<'_, EffectHead>| {
            head.reads().len() > 0 || head.writes().len() > 0 || head.calls().len() > 0
        };
        let head = listing.node(at).and_then(|node| node.head().ok());
        if let Some(head) = head.filter(written) {
            listing.job(of, at, Defined::Effect(of, head));
        }
    }
}

impl DeclJobs<MachineId> for MachineDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: MachineId, at: NodeId<Id<MachineDecl>>) {
        let Some(node) = listing.node(at) else {
            return;
        };
        for transition in node.under().filter_map(InStore::transition) {
            let Ok(head) = transition.head() else {
                continue;
            };
            listing.jobs.push(Job {
                owner: of.symbol(),
                at: transition.at(),
                scope: listing.signed.names().scopes().inside(of.symbol()),
                is: Defined::Transition(of, transition, head),
            });
        }
    }
}

impl DeclJobs<ValueId> for ValueDecl {
    fn list(listing: &mut ElabJobs<'_, '_>, of: ValueId, at: NodeId<Id<ValueDecl>>) {
        let Some(head) = listing.node(at).and_then(|node| node.head().ok()) else {
            return;
        };
        listing.lines.push(Job {
            owner: of.symbol(),
            at: at.into(),
            scope: None,
            is: ValueLine { value: of, head },
        });
    }
}

macro_rules! unelaborated {
    ($( $decl:ident: $id:ident, )*) => {$(
        impl DeclJobs<$id> for $decl {
            fn list(_: &mut ElabJobs<'_, '_>, _: $id, _: NodeId<Id<$decl>>) {}
        }
    )*};
}

unelaborated! {
    SectionDecl: SectionId,
    SubsetDecl: SubsetId,
    AliasDecl: AliasId,
    UnitDecl: UnitId,
    VarDecl: VarId,
    InterfaceDecl: InterfaceId,
    ComponentDecl: ComponentId,
    ProvidesDecl: ProvisionId,
}

pub(crate) type InferFact = Fact<Building>;

fn finish_body<'e, 'a, P, Q>(
    (mut types, mut draft): (Unifier<'e, 'a>, DraftBody),
    vocab: &'e ElabVocab,
    files: &'e Files,
    defaults: &'e BTreeSet<FieldId>,
    doers: &'e decl::Doers,
    lifespan_events: &'e BTreeSet<VariantId>,
    make: impl FnOnce(&mut Elab<'_, 'a>) -> (P, Option<Reported>),
) -> BodyRead<Q>
where
    P: Parts<Built>
        + Parts<BuiltLocal>
        + Parts<BuiltPat>
        + for<'x, 'y, 'z> MapParts<Kept, Roots<'x, 'y, 'z>, Infallible, Out = Q>,
{
    let (parts, failure) = types.trial(|types| {
        let mut elab = Elab {
            types,
            vocab,
            files,
            defaults,
            doers,
            lifespan_events,
            draft: &mut draft,
        };
        let (parts, failure) = make(&mut elab);
        elab.types.take_defaults();
        for (of, args) in std::mem::take(&mut elab.draft.attr_args) {
            let params: Vec<_> = elab
                .types
                .tables()
                .0
                .names()
                .symbols()
                .under::<fair_names::symbols::TypeParamId>(of)
                .to_vec();
            for (arg, param) in args.into_iter().zip(params) {
                let settled = elab.types.settle(arg);
                if elab.types.tables().1.var_of(settled).is_some() {
                    let param_ty = elab.types.open_mut().param(param);
                    elab.types.bind_first_var(settled, param_ty);
                }
            }
        }
        for call in std::mem::take(&mut elab.draft.calls) {
            elab.close_call(call);
        }
        if let Some(value) = elab.draft.value.take() {
            elab.close_value(value);
        }
        ((parts, failure), Trial::Keep)
    });
    let roots: Vec<Built> = parts.all_parts();
    let root_locals: Vec<BuiltLocal> = parts.all_parts();
    let root_pats: Vec<BuiltPat> = parts.all_parts();
    let mut closing = types.closing();
    for (term, at, ty) in draft.becomes_any {
        match closing.asks(ty, at, &[]) {
            Ok(asks) if asks.is_empty() => draft.build.states(term),
            Ok(_) => {
                let span = files.span(at);
                let what = "the right of `:∈` asks something of its values, so it may hold none: \
                            write a plain type, or state an outcome with `:=` or a rule graded \
                            `may`";
                draft.build.note_error(Reported::new(
                    error_code!(TypesCode::Form),
                    span,
                    what.into(),
                ));
            }
            Err(_) => {}
        }
    }
    let built = draft.build.finish(
        (&roots, &root_locals, &root_pats),
        failure,
        &mut closing,
        |roots| parts.map_parts(roots),
    );
    let gives = draft.gives.and_then(|ty| closing.close(ty).ok());
    BodyRead {
        terms: built.terms,
        parts: built.form,
        settled: built.settled,
        failed_pats: built.failed_pats,
        gives,
    }
}

/// Elaborator state for one body around its [`Build`].
#[derive(Debug)]
pub(crate) struct DraftBody {
    pub(crate) file: FileId,
    pub(crate) scope: ScopeId,
    pub(crate) owner: Sym,
    pub(crate) build: Build,
    pub(crate) params: Vec<(ParamId, BuiltLocal)>,
    pub(crate) env: Vec<(Name, BuiltLocal)>,
    pub(crate) pending: Vec<(Name, BuiltLocal)>,
    pub(crate) facts: Vec<InferFact>,
    pub(crate) itself: Option<BuiltLocal>,
    pub(crate) writes_this: bool,
    /// Each local binding already declared at a node for a name, so repeated
    /// passes over the same node reuse the same symbol without colliding across
    /// distinct form locals (such as `instance` and `answer`) at one rule node.
    bound_at: BTreeMap<(NodeRef, Name), LocalBinding>,
    /// Where the rule being read may state an outcome. None where it is of no call, and in
    /// any other body.
    pub(crate) outcomes: Option<Vec<NodeRef>>,
    /// Each `:∈` waiting for its type to close so that a type asking something of its values
    /// is refused.
    pub(crate) becomes_any: Vec<(Built, NodeRef, OpenTy)>,
    /// Whether name expressions (`KIND[rule]`) must respect cross-folder visibility (`via holds_by`).
    pub(crate) visible_names: bool,
    pub(crate) instance: Option<Built>,
    pub(crate) each: BTreeMap<EachId, BuiltLocal>,
    pub(crate) events: Events,
    pub(crate) arose: Arose,
    pub(crate) gives: Option<OpenTy>,
    pub(crate) value: Option<decl::BuiltValue>,
    pub(crate) attr_args: Vec<(RecordId, Vec<OpenTy>)>,
    pub(crate) calls: Vec<expr::OpenCall>,
    /// What each call that a step makes gives, at the types of the call.
    pub(crate) step_gives: BTreeMap<Built, OpenTy>,
    pub(crate) members: Vec<(FieldId, Sym)>,
    pub(crate) type_terms: BTreeMap<Built, OpenTy>,
    pub(crate) name_terms: BTreeMap<Built, Sym>,
}

/// The elaborator of one body.
pub(crate) struct Elab<'e, 'a> {
    pub(crate) types: Unifier<'e, 'a>,
    pub(crate) vocab: &'e ElabVocab,
    pub(crate) files: &'e Files,
    pub(crate) defaults: &'e BTreeSet<FieldId>,
    pub(crate) doers: &'e decl::Doers,
    pub(crate) lifespan_events: &'e BTreeSet<VariantId>,
    pub(crate) draft: &'e mut DraftBody,
}

impl DraftBody {
    fn of<D>(job: &Job<D>, names: &DeclaredFiles) -> DraftBody {
        DraftBody {
            file: job.at.file,
            scope: names.reads_in(job.at.file, job.scope),
            owner: job.owner,
            build: Build::start(job.owner),
            params: Vec::new(),
            env: Vec::new(),
            pending: Vec::new(),
            facts: Vec::new(),
            itself: None,
            writes_this: false,
            bound_at: BTreeMap::new(),
            outcomes: None,
            becomes_any: Vec::new(),
            visible_names: false,
            instance: None,
            each: BTreeMap::new(),
            events: Events::No,
            arose: Arose::Within(job.owner),
            gives: None,
            value: None,
            attr_args: Vec::new(),
            calls: Vec::new(),
            step_gives: BTreeMap::new(),
            members: Vec::new(),
            type_terms: BTreeMap::new(),
            name_terms: BTreeMap::new(),
        }
    }
}

impl<'a> Elab<'_, 'a> {
    fn function_parts(
        &mut self,
        at: NodeRef,
        of: FnId,
        decl: Node<'a, FnDecl>,
    ) -> (FnParts<Building>, Option<Reported>) {
        let (params, want) = self.signed(of);
        self.enter_reached(Routine::Fn(of), at);
        self.draft.arose = Arose::Result(Callee::Fn(of));
        let root = decl.define(&mut Definer {
            elab: self,
            at,
            taken: &params,
            want,
        });
        (
            FnParts {
                of: Callable::Fn(of),
                params: params.into(),
                root,
            },
            None,
        )
    }

    fn method_parts(
        &mut self,
        at: NodeRef,
        of: MethodId,
        decl: Node<'a, MethodDecl>,
    ) -> (FnParts<Building>, Option<Reported>) {
        let (params, want) = self.signed(of);
        self.draft.arose = Arose::Result(Callee::Method(of));
        let root = decl.define(&mut Definer {
            elab: self,
            at,
            taken: &params,
            want,
        });
        (
            FnParts {
                of: Callable::Method(of),
                params: params.into(),
                root,
            },
            None,
        )
    }

    fn definition_parts(
        &mut self,
        at: NodeRef,
        of: AnswerId,
        decl: Node<'a, AnswerDecl>,
    ) -> (FnParts<Building>, Option<Reported>) {
        let answering = self.answering(of);
        let callable = Callable::Answer(of);
        self.draft.arose = Arose::Result(Callee::from(callable));
        let taken = answering.params.get(1..).unwrap_or_default().to_vec();
        let want = answering.answer;
        let root = self.scoped(answering.names, Vec::new(), |elab| {
            decl.define(&mut Definer {
                elab,
                at,
                taken: &taken,
                want,
            })
        });
        (
            FnParts {
                of: callable,
                params: answering.params.into(),
                root,
            },
            None,
        )
    }

    fn defined_value<V>(
        &mut self,
        at: NodeRef,
        owner: V,
        arose: Arose,
        define: impl FnOnce(&mut Definer<'_, '_, 'a>) -> Built,
    ) -> Built
    where
        V: Signs<Sig: SigFacts + SignedWhole>,
    {
        let (params, want) = self.signed(owner);
        self.draft.arose = arose;
        define(&mut Definer {
            elab: self,
            at,
            taken: &params,
            want,
        })
    }

    pub(crate) fn signed<V>(&mut self, owner: V) -> (Vec<BuiltLocal>, Option<OpenTy>)
    where
        V: Signs<Sig: SigFacts + SignedWhole>,
    {
        let sig = match self.types.tables().0.sigs().of(owner) {
            Ok(sig) => sig,
            Err(why) => {
                self.draft.build.prepend_errors([why.clone()]);
                return (Vec::new(), None);
            }
        };
        let (params, result) = sig.defined();
        let params = params.to_vec();
        let (mut bound, mut failed) = (Vec::with_capacity(params.len()), Vec::new());
        for param in params {
            let (local, why) = self.param(param);
            bound.push((param, local));
            failed.extend(why);
        }
        self.draft.build.prepend_errors(failed);
        let taken = bound.iter().map(|(_, local)| *local).collect();
        self.draft.params = bound;
        let want = match result {
            Some(result) => self.types.lift(result),
            None => self.types.open_mut().base(Base::Bool),
        };
        (taken, Some(want))
    }
}

impl<'a> Elab<'_, 'a> {
    pub(crate) fn local(
        &mut self,
        name: &Name,
        ty: TyId<Infer>,
        binds: LocalKind,
        at: NodeRef,
    ) -> (BuiltLocal, Named) {
        let key = (at, name.clone());
        let bound_by = if let Some(known) = self.draft.bound_at.get(&key) {
            *known
        } else {
            let declared = self
                .types
                .declare_local(binds, name.clone(), self.draft.owner, at);
            let made = LocalBinding::Declared(declared);
            self.draft.bound_at.insert(key, made);
            made
        };
        let local = self.draft.build.local(name.clone(), ty, bound_by, at);
        let declares = match binds {
            LocalKind::Form(_) => Named::Declares(bound_by.symbol()),
            LocalKind::Binder | LocalKind::Pattern => {
                let names = self.types.tables().0.names();
                names.bound(at, name, bound_by.symbol())
            }
        };
        (local, declares)
    }

    pub(crate) fn asked_by<T>(&mut self, arose: Arose, with: impl FnOnce(&mut Self) -> T) -> T {
        let around = std::mem::replace(&mut self.draft.arose, arose);
        let given = with(self);
        self.draft.arose = around;
        given
    }

    pub(crate) fn owes(&mut self, value: Built, want: TyId<Infer>, owed: AskHow) {
        let (facts, arose) = (self.draft.facts.clone(), self.draft.arose);
        self.draft.build.owe(value, want, owed, facts, arose);
    }

    pub(crate) fn scoped<T>(
        &mut self,
        names: Vec<(Name, BuiltLocal)>,
        facts: Vec<InferFact>,
        with: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let (env, said) = (self.draft.env.len(), self.draft.facts.len());
        self.draft.env.extend(names);
        self.draft.facts.extend(facts);
        let given = with(self);
        self.draft.env.truncate(env);
        self.draft.facts.truncate(said);
        given
    }

    pub(crate) fn tested(
        &mut self,
        with: impl FnOnce(&mut Self) -> Built,
    ) -> (Built, Vec<(Name, BuiltLocal)>) {
        let mark = self.draft.pending.len();
        let term = with(self);
        let bound = self.draft.pending.get(mark..).unwrap_or_default().to_vec();
        (term, bound)
    }

    pub(crate) fn param(&mut self, param: ParamId) -> (BuiltLocal, Option<Reported>) {
        let symbols = self.types.tables().0.names().symbols();
        let (name, at) = (
            symbols.get(param).name().clone(),
            symbols.at(param).name.into(),
        );
        let (ty, failed) = match self
            .types
            .tables()
            .0
            .sigs()
            .of(param)
            .copied()
            .map_err(Clone::clone)
        {
            Ok(ty) => {
                let failed = self.types.tables().0.types().ty(ty).rests_on().cloned();
                (self.types.lift(ty), failed)
            }
            Err(why) => (self.types.open_mut().error(why.clone()), Some(why)),
        };
        let local = self.draft.build.param(name, param, ty, at);
        (local, failed)
    }

    pub(crate) fn at(&self, slot: impl Into<Slot>) -> NodeRef {
        NodeId {
            file: self.draft.file,
            slot: slot.into(),
        }
    }

    pub(crate) fn ty_of(&mut self, term: Built) -> TyId<Infer> {
        let ty = self.draft.build.term_ref(term).ty();
        self.types.settle(ty)
    }

    pub(crate) fn node_of(&self, term: Built) -> NodeRef {
        self.draft.build.term_ref(term).at()
    }

    pub(crate) fn trial<T>(&mut self, with: impl FnOnce(&mut Elab<'_, 'a>) -> (T, Trial)) -> T {
        let Elab {
            types,
            vocab,
            files,
            defaults,
            doers,
            lifespan_events,
            draft,
        } = self;
        types.trial(|types| {
            let mut nested = Elab {
                types,
                vocab,
                files,
                defaults,
                doers,
                lifespan_events,
                draft,
            };
            with(&mut nested)
        })
    }

    pub(crate) fn term(&mut self, kind: TermForm<Building>, ty: TyId<Infer>, at: NodeRef) -> Built {
        let ty = self.types.settle(ty);
        self.draft.build.term(kind, ty, at, self.types.open_mut())
    }

    pub(crate) fn named(&mut self, term: Built, names: Vec<(NodeRef, Named)>) {
        self.draft.build.settles(term, names);
    }

    pub(crate) fn broken(&mut self, why: Reported, at: NodeRef, parts: Vec<Built>) -> Built {
        let ty = self.types.open_mut().error(why.clone());
        self.term(TermForm::Error(why, parts.into()), ty, at)
    }

    pub(crate) fn failed_at(&mut self, term: Built, at: NodeRef) -> Built {
        let r = self.draft.build.term_ref(term);
        match r.error().cloned() {
            Some(why) if r.at() != at => self.broken(why, at, vec![term]),
            Some(_) | None => term,
        }
    }

    pub(crate) fn fail(
        &mut self,
        code: ErrorCode,
        at: NodeRef,
        what: impl Into<fair_lang_base::Message>,
        parts: Vec<Built>,
    ) -> Built {
        let span = self.files.span(at);
        self.broken(Reported::new(code, span, what.into()), at, parts)
    }

    pub(crate) fn fail_in_place(
        &mut self,
        term: Built,
        code: ErrorCode,
        what: impl Into<fair_lang_base::Message>,
    ) {
        let at = self.node_of(term);
        let why = Reported::new(code, self.files.span(at), what.into());
        self.fail_with(term, why);
    }

    pub(crate) fn fail_with(&mut self, term: Built, why: Reported) {
        let error_ty = self.types.open_mut().error(why.clone());
        self.draft.build.fail_with(term, why, error_ty);
    }

    pub(crate) fn cause(&mut self, terms: &[Built]) -> Option<Reported> {
        terms.iter().find_map(|term| {
            let r = self.draft.build.term_ref(*term);
            r.error()
                .cloned()
                .or_else(|| self.types.tables().1.ty(r.ty()).rests_on().cloned())
        })
    }

    pub(crate) fn built(
        &mut self,
        parts: &[Built],
        at: NodeRef,
        kind: TermForm<Building>,
        ty: TyId<Infer>,
    ) -> Built {
        match self.cause(parts) {
            Some(why) => self.broken(why, at, parts.to_vec()),
            None => self.term(kind, ty, at),
        }
    }
}

struct BodyRead<P> {
    terms: Terms,
    parts: P,
    settled: Vec<(NodeRef, Named)>,
    failed_pats: Vec<(NodeRef, Reported)>,
    gives: Option<TyId>,
}
