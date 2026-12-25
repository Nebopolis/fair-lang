//! The forms of an expression that are no operator: literals, names,
//! field reads, calls, lists and sets, and coercions.

use std::sync::Arc;

use fair_base::{Cited, CitedText, Decimal, Name, NodePath};
use fair_lang_base::{Reported, Span, error_code, is_whole_decimal};
use fair_names::codes::NamesCode;
use fair_names::layout::asked::MemberKey;
use fair_names::layout::states::StateName;
use fair_names::path_at::PathAt;
use fair_names::scope::missing::Miss;
use fair_names::scope::{Named, Resolution, Split, Wants};
use fair_names::symbols::forms::{FormLocal, StatePlace, StatedId, ValueForm};
use fair_names::symbols::{
    AliasId, AnswerId, EachId, EnumId, FieldId, FnId, Group as _, InterfaceId, MachineId, MethodId,
    OpId, ParamId, Provider, RecordId, SubsetId, Sym, TypeParamId, UnitId, ValueId, VarId,
    VariantId,
};
use fair_syntax::{
    Case, CollectionKind, Each, Expr, ExprFold, Extremum, InStore, InfixOp, InlineParts, Item, Key,
    Member, Node, NodeRef, Num, Pat, PrefixOp, Quant, Ranged, Slot, TextNode, TypeInValue,
};
use fair_terms::{
    Arose, AskHow, Building, Built, BuiltLocal, Callee, Place, PlaceRoot, Provided, StepMade,
    TypeArg,
};
use fair_types::codes::TypesCode;
use fair_types::fit::{Coercion, Fit, Mismatch, coercion};
use fair_types::kind::{
    Base, Chars, Holes, Infer, NameHolder, Naming, OpenTy, TextRead, Ty, TyForm, TyId,
};
use fair_types::member::no_field::NoField;
use fair_types::num::NumBase;
use fair_types::read::Ctx;
use fair_types::signs::Signs;
use fair_types::taken::Headed as _;
use fair_types::{FnSig, OpSig, provide};
use fair_value::MemberPath;

use crate::elab::Elab;
use crate::reach::Reached;

pub(super) type DraftTerm = Built;

struct OpOn {
    op: OpId,
    answer: Option<AnswerId>,
    interface: OpenTy,
}

enum NoOpOn {
    Ambiguous(CitedText<Cited>),
    RestsOn(Reported),
}

#[derive(Debug)]
pub(super) struct OpenCall {
    term: DraftTerm,
    path: NodePath,
    of: Vec<TypeParamId>,
    given: Vec<OpenTy>,
    result: OpenTy,
}

struct CallSig {
    callee: Callee,
    path: NodePath,
    of: Vec<TypeParamId>,
    given: Vec<OpenTy>,
    params: Vec<ParamId>,
    result: Option<OpenTy>,
}

impl<'a> Elab<'_, 'a> {
    pub(super) fn peel(&mut self, ty: OpenTy) -> OpenTy {
        todo!()
    }

    pub(super) fn check(&mut self, node: Node<'a, Expr>, want: OpenTy) -> DraftTerm {
        todo!()
    }

    pub(super) fn coerce(&mut self, term: DraftTerm, want: OpenTy) -> DraftTerm {
        todo!()
    }

    fn mismatch(
        &mut self,
        have: OpenTy,
        want: OpenTy,
        inner: &Mismatch<Infer>,
    ) -> CitedText<Cited> {
        todo!()
    }

    pub(super) fn infer(&mut self, node: Node<'a, Expr>, hint: Option<OpenTy>) -> DraftTerm {
        todo!()
    }

    fn form(&mut self, node: Node<'a, Expr>, at: NodeRef, hint: Option<OpenTy>) -> DraftTerm {
        todo!()
    }

    fn type_as_value(&mut self, written: TypeInValue<'a>, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn local_named(&self, name: &Name) -> Option<BuiltLocal> {
        todo!()
    }

    pub(super) fn names_local(&self, node: Node<'a, Expr>) -> bool {
        todo!()
    }

    fn own_field(&mut self, name: &Name) -> Result<Option<FieldId>, Reported> {
        todo!()
    }

    fn event_named(&mut self, name: &Name, hint: Option<OpenTy>) -> Option<Sym> {
        todo!()
    }

    fn whole(&mut self, at: NodeRef) -> Option<DraftTerm> {
        todo!()
    }

    pub(super) fn machine_instance(&mut self, at: NodeRef, machine: MachineId) -> DraftTerm {
        todo!()
    }

    pub(super) fn var_instance(&mut self, at: NodeRef, var: VarId, to: &[FieldId]) -> DraftTerm {
        todo!()
    }

    fn own(&mut self, at: NodeRef, field: FieldId) -> DraftTerm {
        todo!()
    }

    pub(super) fn read_local(&mut self, at: NodeRef, local: BuiltLocal) -> DraftTerm {
        todo!()
    }

    fn asks_type(&mut self, hint: OpenTy) -> bool {
        todo!()
    }

    fn asks_check(&mut self, hint: OpenTy) -> bool {
        todo!()
    }

    /// A path asked as a check kind or code: its value, or the error that
    /// it names none, with each of its names settled either way.
    fn check_path(&mut self, at: NodeRef, path: &PathAt, hint: OpenTy) -> DraftTerm {
        todo!()
    }

    pub(super) fn as_type(&mut self, node: Node<'a, Expr>) -> Option<OpenTy> {
        todo!()
    }

    pub(super) fn number(
        &mut self,
        at: NodeRef,
        number: Num,
        unit: Option<Node<'a, Name>>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn numeral(
        &mut self,
        at: NodeRef,
        number: Num,
        unit: Option<Node<'a, Name>>,
    ) -> Result<(Decimal, Option<UnitId>, OpenTy), Reported> {
        todo!()
    }

    fn text(
        &mut self,
        at: NodeRef,
        text: InStore<'a, TextNode>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn template(
        &mut self,
        at: NodeRef,
        text: InStore<'a, TextNode>,
        asked: OpenTy,
        holes: &Holes<Infer>,
    ) -> DraftTerm {
        todo!()
    }

    fn asked_member(&mut self, hint: Option<OpenTy>, form: CollectionKind) -> Option<OpenTy> {
        todo!()
    }

    fn asked_map(&mut self, hint: Option<OpenTy>) -> Option<(OpenTy, OpenTy)> {
        todo!()
    }

    fn join_terms(
        &mut self,
        terms: &[DraftTerm],
        asked: Option<OpenTy>,
        role: &str,
        at: NodeRef,
        all_parts: &[DraftTerm],
    ) -> Result<OpenTy, DraftTerm> {
        todo!()
    }

    fn map_literal(
        &mut self,
        at: NodeRef,
        entries: &[(Node<'a, Expr>, Node<'a, Expr>)],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn tuple_literal(
        &mut self,
        at: NodeRef,
        items: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn tuple_index(&mut self, at: NodeRef, of: Node<'a, Expr>, index: usize) -> DraftTerm {
        todo!()
    }

    fn brackets(
        &mut self,
        at: NodeRef,
        items: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
        form: CollectionKind,
    ) -> DraftTerm {
        todo!()
    }

    /// A set written where a list of members is asked, or a list where a
    /// set of them is: each item read as `member`, a member of the
    /// collection asked, and one mismatch that says how to write it.
    fn other_brackets(
        &mut self,
        at: NodeRef,
        items: &[Node<'a, Expr>],
        member: OpenTy,
        written: CollectionKind,
    ) -> DraftTerm {
        todo!()
    }

    fn holders(&mut self, hint: Option<OpenTy>) -> Vec<NameHolder> {
        todo!()
    }

    fn members_asked(&mut self, name: &Name, hint: Option<OpenTy>) -> Option<(Vec<Sym>, Sym)> {
        todo!()
    }

    fn two_ways(
        &mut self,
        name: &Name,
        scoped: Sym,
        node: NodeRef,
        hint: Option<OpenTy>,
    ) -> Option<Reported> {
        todo!()
    }

    fn asked_variant(
        &mut self,
        name: &Name,
        found: Resolution,
        node: NodeRef,
        hint: Option<OpenTy>,
    ) -> Result<Resolution, (Sym, Reported)> {
        todo!()
    }

    pub(super) fn path(&mut self, at: NodeRef, path: &PathAt, hint: Option<OpenTy>) -> DraftTerm {
        todo!()
    }

    pub(super) fn asks_member(&self, ty: OpenTy) -> Option<FieldId> {
        todo!()
    }

    fn member_path(
        &mut self,
        at: NodeRef,
        path: &PathAt,
        (field, hint): (FieldId, OpenTy),
    ) -> Option<DraftTerm> {
        todo!()
    }

    fn field_of(&self, holder: Sym, name: &Name) -> Option<FieldId> {
        todo!()
    }

    pub(super) fn holder_of(&mut self, ty: OpenTy) -> Option<Sym> {
        todo!()
    }

    pub(super) fn reached(
        &mut self,
        at: NodeRef,
        path: &PathAt,
        names: Vec<(NodeRef, Named)>,
        reached: &Reached,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn resolve(
        &mut self,
        at: NodeRef,
        path: &PathAt,
        hint: Option<OpenTy>,
    ) -> (Vec<(NodeRef, Named)>, Reached) {
        todo!()
    }

    fn event(
        &mut self,
        head: &Name,
        found: Sym,
        node: NodeRef,
        hint: Option<OpenTy>,
    ) -> (Vec<(NodeRef, Named)>, Reached) {
        todo!()
    }

    fn misses(
        &self,
        names: &mut Vec<(NodeRef, Named)>,
        here: NodeRef,
        split: &Split<'_>,
        miss: &Miss,
    ) -> Reported {
        todo!()
    }

    fn stated(&mut self, of: StatedId) -> Option<OpenTy> {
        todo!()
    }

    fn stated_of<V: Signs<Sig = TyId>>(&mut self, of: V) -> Option<OpenTy> {
        todo!()
    }

    fn asks_name(&mut self, hint: Option<OpenTy>) -> bool {
        todo!()
    }

    fn asks_kind(&mut self, hint: Option<OpenTy>) -> bool {
        todo!()
    }

    fn node_name(&mut self, at: NodeRef, symbol: Sym) -> DraftTerm {
        todo!()
    }

    fn line_record(&self, of: ValueId) -> Option<RecordId> {
        todo!()
    }

    pub(super) fn alone(&mut self, at: NodeRef, callee: Callee, hint: Option<OpenTy>) -> DraftTerm {
        todo!()
    }

    fn called_bare(
        &mut self,
        at: NodeRef,
        callee: Callee,
        sig: Option<FnSig>,
        hint: Option<OpenTy>,
    ) -> Option<DraftTerm> {
        todo!()
    }

    fn unargued(&mut self, at: NodeRef, callee: Callee) -> DraftTerm {
        todo!()
    }

    pub(super) fn of_symbol(
        &mut self,
        at: NodeRef,
        symbol: Sym,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn lost(&mut self, at: NodeRef, symbol: Sym) -> DraftTerm {
        todo!()
    }

    fn no_value(&mut self, at: NodeRef, symbol: Sym, hint: Option<OpenTy>) -> DraftTerm {
        todo!()
    }

    fn subset_set(
        &mut self,
        at: NodeRef,
        subset: SubsetId,
        hint: Option<OpenTy>,
    ) -> Option<DraftTerm> {
        todo!()
    }

    fn field(
        &mut self,
        whole: Node<'a, Expr>,
        of: Node<'a, Expr>,
        member: Node<'a, Member>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn member(&mut self, base: DraftTerm, at: NodeRef, written: &Name) -> DraftTerm {
        todo!()
    }

    pub(super) fn field_named(&mut self, base: DraftTerm, found: Sym, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn field_private(&self, field: FieldId, at: NodeRef) -> Option<Reported> {
        todo!()
    }

    fn read_member(
        &mut self,
        base: DraftTerm,
        key: MemberKey<'_>,
        written: &Name,
        at: NodeRef,
        wording: impl FnOnce(
            NoField<Infer>,
            OpenTy,
            &CitedText<Cited>,
            Span,
            &mut dyn FnMut(OpenTy) -> CitedText<Cited>,
        ) -> Miss,
    ) -> Result<(DraftTerm, FieldId), Reported> {
        todo!()
    }

    fn prime(&mut self, at: NodeRef, of: Node<'a, Expr>, hint: Option<OpenTy>) -> DraftTerm {
        todo!()
    }

    fn stepped(&self, root: PlaceRoot<Building>) -> bool {
        todo!()
    }

    fn after_step(
        &mut self,
        base: DraftTerm,
        read: DraftTerm,
        field: FieldId,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn unasked(&mut self, args: &[Node<'a, Expr>]) -> Vec<DraftTerm> {
        todo!()
    }

    pub(super) fn callee_of(&self, sym: Sym) -> Option<Callee> {
        todo!()
    }

    fn inherent_method_on(&self, ty: OpenTy, name: &Name) -> Option<(MethodId, Vec<OpenTy>)> {
        todo!()
    }

    fn call(
        &mut self,
        at: NodeRef,
        callee: Node<'a, Expr>,
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn sends_optional(&mut self, callee: Callee, terms: &[DraftTerm]) -> Option<CitedText<Cited>> {
        todo!()
    }

    pub(super) fn invoke(
        &mut self,
        at: NodeRef,
        callee: Callee,
        written: &[Node<'a, Expr>],
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn signed_call(
        &mut self,
        at: NodeRef,
        callee: Callee,
        sig: Option<FnSig>,
        (written, args): (&[Node<'a, Expr>], &[Node<'a, Expr>]),
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn not_on_value(&mut self, at: NodeRef, args: &[Node<'a, Expr>]) -> DraftTerm {
        todo!()
    }

    pub(super) fn unserved(&self, op: OpId) -> Option<CitedText<Cited>> {
        todo!()
    }

    fn call_op(&mut self, at: NodeRef, op: OpId, args: &[Node<'a, Expr>]) -> DraftTerm {
        todo!()
    }

    fn call_on(
        &mut self,
        at: NodeRef,
        receiver: Node<'a, Expr>,
        name: Node<'a, Member>,
        written: &[Node<'a, Expr>],
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn fail_member(
        &mut self,
        at: NodeRef,
        member: NodeRef,
        why: Reported,
        parts: Vec<DraftTerm>,
    ) -> DraftTerm {
        todo!()
    }

    fn op_arity_error(
        &mut self,
        (at, member): (NodeRef, NodeRef),
        op: OpId,
        expected: usize,
        given: usize,
        parts: Vec<DraftTerm>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn call_on_value(
        &mut self,
        at: NodeRef,
        value: DraftTerm,
        (member, written): (NodeRef, &Name),
        type_args: &[Node<'a, Expr>],
        args: Option<&[Node<'a, Expr>]>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn call_interface_op_on_value(
        &mut self,
        at: NodeRef,
        value: DraftTerm,
        ty: OpenTy,
        (member, written): (NodeRef, &Name),
        args: Option<&[Node<'a, Expr>]>,
    ) -> DraftTerm {
        todo!()
    }

    fn op_call(
        &mut self,
        (at, member): (NodeRef, NodeRef),
        (op, answer): (OpId, Option<AnswerId>),
        (made, result): (bool, Option<OpenTy>),
        terms: &[DraftTerm],
    ) -> DraftTerm {
        todo!()
    }

    fn declares(&mut self, op: OpId, interface: OpenTy) -> Option<OpenTy> {
        todo!()
    }

    fn op_types(&mut self, op: OpId, interface: OpenTy) -> (Vec<OpenTy>, Option<OpenTy>) {
        todo!()
    }

    fn names_place(&self, node: Node<'a, Expr>) -> bool {
        todo!()
    }

    pub(super) fn reads_this(&self) -> bool {
        todo!()
    }

    fn provides(&mut self, ty: OpenTy) -> bool {
        todo!()
    }

    fn picked<T>(
        &mut self,
        found: Vec<T>,
        arity: Option<usize>,
        settled: &[Option<DraftTerm>],
        on: impl Fn(&T) -> &OpOn,
    ) -> Vec<T> {
        todo!()
    }

    fn takes(&mut self, on: &OpOn, arity: Option<usize>, settled: &[Option<DraftTerm>]) -> bool {
        todo!()
    }

    fn op_on(
        &mut self,
        ty: OpenTy,
        name: &Name,
        arity: Option<usize>,
        settled: &[Option<DraftTerm>],
    ) -> Result<Option<OpOn>, NoOpOn> {
        todo!()
    }

    fn called(
        &mut self,
        at: NodeRef,
        callee: Callee,
        sig: Option<FnSig>,
        (written, args): (&[Node<'a, Expr>], &[Node<'a, Expr>]),
    ) -> Result<CallSig, DraftTerm> {
        todo!()
    }

    fn with_bound<T>(
        &mut self,
        slots: &[OpenTy],
        vars: &[(usize, OpenTy)],
        with: impl FnOnce(&mut Elab<'_, 'a>) -> T,
    ) -> T {
        todo!()
    }

    fn mentions(&mut self, have: OpenTy, asked: OpenTy, slots: &[OpenTy]) -> Vec<(usize, OpenTy)> {
        todo!()
    }

    fn joined_all(&mut self, said: &[(usize, OpenTy)]) -> Vec<(usize, OpenTy)> {
        todo!()
    }

    fn arguments(
        &mut self,
        args: &[Node<'a, Expr>],
        asked: &[OpenTy],
        by: &[Arose],
        slots: &[OpenTy],
        initial: Vec<(usize, OpenTy)>,
    ) -> (Vec<DraftTerm>, Vec<(usize, OpenTy)>) {
        todo!()
    }

    fn solved(
        &mut self,
        at: NodeRef,
        path: &NodePath,
        slot_count: usize,
        said: &[(usize, OpenTy)],
        read: &[DraftTerm],
    ) -> Result<Vec<(usize, OpenTy)>, DraftTerm> {
        todo!()
    }

    /// Collects combined owner + own type arguments for a receiver call on `method`.
    fn method_type_args(
        &mut self,
        method: MethodId,
        mut given: Vec<OpenTy>,
        written: &[Node<'a, Expr>],
    ) -> (Vec<TypeParamId>, usize, Vec<OpenTy>) {
        todo!()
    }

    fn call_inherent_on_value(
        &mut self,
        at: NodeRef,
        value: DraftTerm,
        (member, method, owner_args): (NodeRef, MethodId, Vec<OpenTy>),
        written: &[Node<'a, Expr>],
        args: Option<&[Node<'a, Expr>]>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn apply(
        &mut self,
        at: NodeRef,
        called: CallSig,
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn apply_inner(
        &mut self,
        at: NodeRef,
        called: CallSig,
        receiver: Option<DraftTerm>,
        args: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn close_call(&mut self, call: OpenCall) {
        todo!()
    }
}

struct OfValue<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    at: NodeRef,
    symbol: Sym,
    hint: Option<OpenTy>,
}

impl OfValue<'_, '_, '_> {
    fn of(&mut self, form: ValueForm) -> DraftTerm {
        todo!()
    }

    fn param(&mut self, param: ParamId) -> DraftTerm {
        todo!()
    }

    fn stated(&mut self, read: StatedId) -> DraftTerm {
        todo!()
    }

    fn called(&mut self, callee: Callee) -> DraftTerm {
        todo!()
    }

    fn variant(&mut self, variant: VariantId) -> DraftTerm {
        todo!()
    }

    fn field(&mut self, field: FieldId) -> DraftTerm {
        todo!()
    }

    fn each(&mut self, each: EachId) -> DraftTerm {
        todo!()
    }

    fn bound(&mut self) -> DraftTerm {
        todo!()
    }
}

fn stated_ty(signed: &fair_types::SignedFiles, id: StatedId) -> Option<TyId> {
    todo!()
}

struct Forming<'f, 'e, 'a, 'p> {
    elab: &'f mut Elab<'e, 'a>,
    whole: Node<'p, Expr>,
    at: NodeRef,
    hint: Option<OpenTy>,
}

impl<'p> ExprFold<'p> for Forming<'_, '_, 'p, 'p> {
    type Out = DraftTerm;

    fn name(&mut self, _: Node<'p, Name>) -> DraftTerm {
        todo!()
    }

    fn none(&mut self) -> DraftTerm {
        todo!()
    }

    fn truth(&mut self, value: bool) -> DraftTerm {
        todo!()
    }

    fn number(&mut self, value: Num, unit: Option<Node<'p, Name>>) -> DraftTerm {
        todo!()
    }

    fn text(&mut self, text: InStore<'p, TextNode>) -> DraftTerm {
        todo!()
    }

    fn collection(&mut self, kind: CollectionKind, items: Each<'p, Expr>) -> DraftTerm {
        todo!()
    }

    fn map(&mut self, entries: InlineParts<'p, fair_syntax::MapEntry>) -> DraftTerm {
        todo!()
    }

    fn tuple(&mut self, items: Each<'p, Expr>) -> DraftTerm {
        todo!()
    }

    fn field(
        &mut self,
        whole: Node<'p, Expr>,
        of: Node<'p, Expr>,
        member: Node<'p, Member>,
    ) -> DraftTerm {
        todo!()
    }

    fn tuple_index(&mut self, of: Node<'p, Expr>, index: usize) -> DraftTerm {
        todo!()
    }

    fn prime(&mut self, of: Node<'p, Expr>) -> DraftTerm {
        todo!()
    }

    fn type_written(&mut self, written: TypeInValue<'p>) -> DraftTerm {
        todo!()
    }

    fn call(&mut self, callee: Node<'p, Expr>, args: Each<'p, Expr>) -> DraftTerm {
        todo!()
    }

    fn build_asked(&mut self, items: InlineParts<'p, Item>) -> DraftTerm {
        todo!()
    }

    fn build_of(&mut self, head: Node<'p, Expr>, items: InlineParts<'p, Item>) -> DraftTerm {
        todo!()
    }

    fn prefix(&mut self, op: PrefixOp, of: Node<'p, Expr>) -> DraftTerm {
        todo!()
    }

    fn infix(&mut self, left: Node<'p, Expr>, op: InfixOp, right: Node<'p, Expr>) -> DraftTerm {
        todo!()
    }

    fn within(&mut self, bound: Node<'p, Expr>, of: Node<'p, Expr>) -> DraftTerm {
        todo!()
    }

    fn is(&mut self, subject: Node<'p, Expr>, pat: Node<'p, Pat>) -> DraftTerm {
        todo!()
    }

    fn binder(
        &mut self,
        quant: Quant,
        over: InStore<'p, Ranged>,
        body: Node<'p, Expr>,
    ) -> DraftTerm {
        todo!()
    }

    fn keyed(
        &mut self,
        which: Extremum,
        over: InStore<'p, Ranged>,
        keys: InlineParts<'p, Key>,
    ) -> DraftTerm {
        todo!()
    }

    fn choice(&mut self, subject: Node<'p, Expr>, arms: InlineParts<'p, Case>) -> DraftTerm {
        todo!()
    }
}

struct NamedAlone<'v, 'e, 'a> {
    elab: &'v mut Elab<'e, 'a>,
    at: NodeRef,
    callee: Callee,
    hint: Option<OpenTy>,
}

impl NamedAlone<'_, '_, '_> {
    fn of(&mut self, callee: Callee) -> DraftTerm {
        todo!()
    }

    fn made(&mut self, made: StepMade) -> DraftTerm {
        todo!()
    }
}

struct Invoked<'v, 'e, 'a, 'w> {
    elab: &'v mut Elab<'e, 'a>,
    at: NodeRef,
    callee: Callee,
    written: &'w [Node<'a, Expr>],
    args: &'w [Node<'a, Expr>],
    hint: Option<OpenTy>,
}

impl Invoked<'_, '_, '_, '_> {
    fn signed(&mut self, sig: Option<FnSig>) -> DraftTerm {
        todo!()
    }

    fn of(&mut self, callee: Callee) -> DraftTerm {
        todo!()
    }

    fn made(&mut self, made: StepMade) -> DraftTerm {
        todo!()
    }
}

struct ReachedTerm<'w, 'e, 'r> {
    elab: &'w mut Elab<'e, 'r>,
    at: NodeRef,
    path: &'w PathAt,
    names: Vec<(NodeRef, Named)>,
    hint: Option<OpenTy>,
}

impl ReachedTerm<'_, '_, '_> {
    fn here(&self) -> NodeRef {
        todo!()
    }

    fn members(&mut self, term: DraftTerm, rest: &[(Slot, Name)]) -> DraftTerm {
        todo!()
    }

    fn of(&mut self, reached: &Reached) -> DraftTerm {
        todo!()
    }

    fn instance(&mut self) -> DraftTerm {
        todo!()
    }
}
