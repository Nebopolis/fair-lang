//! Binders, and what a declaration is defined by when it is no plain
//! expression: a hole, a free choice, and the condition of a refinement.

use fair_base::Name;
use fair_lang_base::error_code;
use fair_names::scope::{Named, Resolution, Wants};
use fair_names::symbols::Group as _;
use fair_names::symbols::forms::{FormLocal, ValueForm};
use fair_syntax::{
    Expr, ExtremeBy, Extremum, HoleBoundFold, InStore, InlineParts, Key, Node, NodeRef, Quant,
    QuantFold, Ranged, ValueHole,
};
use fair_terms::{AskHow, Binding, Building, BuiltLocal, Cond, Domain, Fact, HoleLimit};
use fair_types::codes::TypesCode;
use fair_types::fit::Fit;
use fair_types::kind::{Base, OpenTy, TyId};
use fair_types::num::NumBase;
use fair_types::read::LocalKind;

use fair_terms::FormBound;

use crate::elab::{Elab, InferFact};
use crate::expr::DraftTerm;

struct RangeRead {
    domain: Domain<Building>,
    member: OpenTy,
    vars: Vec<BuiltLocal>,
    binds: Vec<(Name, BuiltLocal)>,
    names: Vec<(NodeRef, Named)>,
    filter: Option<DraftTerm>,
    facts: Vec<InferFact>,
    parts: Vec<DraftTerm>,
}

fn form_name(which: FormLocal) -> Option<Name> {
    todo!()
}

pub(super) trait Sought<'a> {
    type Read;
    fn waits(&self, _elab: &Elab<'_, 'a>) -> bool {
        todo!()
    }
    fn read(self, elab: &mut Elab<'_, 'a>, hint: Option<OpenTy>) -> Self::Read;
    fn term(read: &Self::Read) -> Option<DraftTerm>;
}

impl Sought<'_> for () {
    type Read = ();
    fn read(self, _: &mut Elab<'_, '_>, _: Option<OpenTy>) {
        todo!()
    }
    fn term((): &()) -> Option<DraftTerm> {
        todo!()
    }
}

impl<'a> Sought<'a> for Node<'a, Expr> {
    type Read = DraftTerm;
    fn waits(&self, elab: &Elab<'_, 'a>) -> bool {
        todo!()
    }
    fn read(self, elab: &mut Elab<'_, 'a>, hint: Option<OpenTy>) -> DraftTerm {
        todo!()
    }
    fn term(read: &DraftTerm) -> Option<DraftTerm> {
        todo!()
    }
}

pub(super) type DomainRead = Result<(Domain<Building>, OpenTy, Vec<DraftTerm>), DraftTerm>;

impl<'a> Elab<'_, 'a> {
    /// Whether `expr` is a path to a declaration with no runtime value (such as a machine or rule),
    /// which needs a `NAME`/`KIND` type hint from the right-hand side of `∈`.
    fn waits_for_name(&self, expr: Node<'a, Expr>) -> bool {
        todo!()
    }

    pub(super) fn domain<S: Sought<'a>>(
        &mut self,
        of: Node<'a, Expr>,
        sought: S,
    ) -> (S::Read, DomainRead) {
        todo!()
    }

    fn held(&mut self, at: NodeRef, looked: Option<DraftTerm>, held: DraftTerm) -> DomainRead {
        todo!()
    }

    fn ranged(&mut self, over: InStore<'a, Ranged>) -> RangeRead {
        todo!()
    }

    pub(super) fn binder(
        &mut self,
        at: NodeRef,
        quant: Quant,
        over: InStore<'a, Ranged>,
        body: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn keyed(
        &mut self,
        at: NodeRef,
        which: Extremum,
        over: InStore<'a, Ranged>,
        keys: InlineParts<'a, Key>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn form_local(
        &mut self,
        which: FormLocal,
        ty: OpenTy,
        at: NodeRef,
    ) -> Option<(Name, BuiltLocal)> {
        todo!()
    }

    pub(super) fn named_form_local(
        &mut self,
        which: FormLocal,
        name: Name,
        ty: OpenTy,
        at: NodeRef,
    ) -> (Name, BuiltLocal) {
        todo!()
    }

    fn cond(
        &mut self,
        pred: Node<'a, Expr>,
        ty: OpenTy,
        which: FormLocal,
    ) -> (Option<Cond<Building>>, DraftTerm) {
        todo!()
    }

    fn among(
        &mut self,
        at: NodeRef,
        member: OpenTy,
        want: OpenTy,
        parts: &[DraftTerm],
    ) -> Result<Option<AskHow>, DraftTerm> {
        todo!()
    }

    pub(super) fn hole(
        &mut self,
        at: NodeRef,
        hole: InStore<'a, ValueHole>,
        want: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn free_among(
        &mut self,
        at: NodeRef,
        set: Node<'a, Expr>,
        refine: Option<Node<'a, Expr>>,
        want: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn free_extreme(
        &mut self,
        at: NodeRef,
        keyed: InStore<'a, ExtremeBy>,
        want: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn refinement(
        &mut self,
        pred: Node<'a, Expr>,
        of: TyId,
    ) -> (FormBound<Building>, DraftTerm) {
        todo!()
    }
}

struct QuantBody<'f, 'e, 'a, 'p> {
    elab: &'f mut Elab<'e, 'a>,
    body: Node<'p, Expr>,
    truth: OpenTy,
    elem_hint: Option<OpenTy>,
}

impl<'a> QuantBody<'_, '_, 'a, 'a> {
    fn truth(&mut self) -> DraftTerm {
        todo!()
    }

    fn value(&mut self) -> DraftTerm {
        todo!()
    }
}

impl<'a> QuantFold for QuantBody<'_, '_, 'a, 'a> {
    type Out = DraftTerm;

    fn every(&mut self) -> DraftTerm {
        todo!()
    }
    fn some(&mut self) -> DraftTerm {
        todo!()
    }
    fn count(&mut self) -> DraftTerm {
        todo!()
    }
    fn sum(&mut self) -> DraftTerm {
        todo!()
    }
    fn each(&mut self) -> DraftTerm {
        todo!()
    }
    fn least(&mut self) -> DraftTerm {
        todo!()
    }
    fn greatest(&mut self) -> DraftTerm {
        todo!()
    }
}

struct Says;

impl QuantFold for Says {
    type Out = Binding;

    fn every(&mut self) -> Binding {
        todo!()
    }
    fn some(&mut self) -> Binding {
        todo!()
    }
    fn count(&mut self) -> Binding {
        todo!()
    }
    fn sum(&mut self) -> Binding {
        todo!()
    }
    fn each(&mut self) -> Binding {
        todo!()
    }
    fn least(&mut self) -> Binding {
        todo!()
    }
    fn greatest(&mut self) -> Binding {
        todo!()
    }
}

struct BinderGives<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    body: DraftTerm,
    truth: OpenTy,
    as_list: bool,
}

impl BinderGives<'_, '_, '_> {
    fn number(&mut self) -> Result<(DraftTerm, OpenTy), DraftTerm> {
        todo!()
    }
}

impl QuantFold for BinderGives<'_, '_, '_> {
    type Out = Result<(DraftTerm, OpenTy), DraftTerm>;

    fn every(&mut self) -> Self::Out {
        todo!()
    }
    fn some(&mut self) -> Self::Out {
        todo!()
    }
    fn count(&mut self) -> Self::Out {
        todo!()
    }
    fn sum(&mut self) -> Self::Out {
        todo!()
    }
    fn each(&mut self) -> Self::Out {
        todo!()
    }
    fn least(&mut self) -> Self::Out {
        todo!()
    }
    fn greatest(&mut self) -> Self::Out {
        todo!()
    }
}

struct Limiting<'f, 'e, 'a, 'p> {
    elab: &'f mut Elab<'e, 'a>,
    want: OpenTy,
    parts: &'p mut Vec<DraftTerm>,
    owed: &'p mut Option<AskHow>,
}

impl<'p> HoleBoundFold<'p> for Limiting<'_, '_, 'p, '_> {
    type Out = Result<Option<HoleLimit<Building>>, DraftTerm>;

    fn among(&mut self, set: Node<'p, Expr>) -> Self::Out {
        todo!()
    }

    fn where_(&mut self, pred: Node<'p, Expr>) -> Self::Out {
        todo!()
    }
}
