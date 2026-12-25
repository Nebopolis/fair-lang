//! Surface-to-core lowering helpers on [`Elab`] for non-error [`Form`] terms
//! and [`Pat::Test`] patterns.

use std::sync::Arc;

use fair_base::{Decimal, Name};
use fair_names::codes::CheckCode;
use fair_names::scope::Named;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{ConstId, FieldId, Sym, UnitId, ValueId};
use fair_syntax::{NodeRef, TextOf};
use fair_terms::{
    Arith, ArithRule, Arm, Atom, Binder, Building, BuiltLocal, BuiltPat, Callee, Cond, Constructed,
    Domain, FieldSource, Form, HoleLimit, Logic, MemberIn, Modal, NumberLit, Op, Operation,
    Ordered, Pat, PatNum, Place, SetMade, TemporalOp, Test, Timed, TypeArg, Undecided, Written,
};
use fair_types::fit::Coercion;
use fair_types::fit::compare::Comparable;
use fair_types::kind::{Infer, OpenTy};
use fair_types::num::NumKind;
use fair_value::{Common, MemberPath};

use crate::elab::Elab;
use crate::expr::DraftTerm;
use crate::leaving::Leaves;

impl Elab<'_, '_> {
    pub(super) fn lower_none(&mut self, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_truth(&mut self, value: bool, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_number(
        &mut self,
        value: Decimal,
        unit: Option<UnitId>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_text(&mut self, text: Box<str>, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_template(
        &mut self,
        parts: Arc<TextOf<Name>>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_node_name(&mut self, sym: Sym, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_member_path(
        &mut self,
        path: MemberPath,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_type_value(&mut self, of: OpenTy, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_check(&mut self, code: CheckCode, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_empty_map(&mut self, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_local(&mut self, local: BuiltLocal, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_read(&mut self, place: StatePlace, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_prime(
        &mut self,
        place: Place<Building>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_const(&mut self, id: ConstId, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_record_value(&mut self, id: ValueId, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_narrowed(&mut self, of: DraftTerm, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_coerce(
        &mut self,
        how: Coercion<Infer>,
        of: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_gave(&mut self, base: DraftTerm, ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_fill(
        &mut self,
        base: DraftTerm,
        holes: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_field(
        &mut self,
        of: DraftTerm,
        field: FieldId,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_tuple_index(
        &mut self,
        of: DraftTerm,
        index: usize,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_arm_field(
        &mut self,
        of: DraftTerm,
        fields: Box<[FieldId]>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_list(&mut self, items: &[DraftTerm], ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_set(&mut self, items: &[DraftTerm], ty: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_map(
        &mut self,
        entries: &[(DraftTerm, DraftTerm)],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_tuple(
        &mut self,
        items: &[DraftTerm],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_range(
        &mut self,
        low: DraftTerm,
        high: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_call(
        &mut self,
        callee: Callee,
        types: Box<[TypeArg<Building>]>,
        args: &[DraftTerm],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_computed(
        &mut self,
        op: Op,
        types: Box<[TypeArg<Building>]>,
        args: &[DraftTerm],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_make(
        &mut self,
        parts_read: &[DraftTerm],
        of: Constructed,
        spreads: Box<[DraftTerm]>,
        fields: Box<[(FieldId, FieldSource<Building>)]>,
        (ty, at): (OpenTy, NodeRef),
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_not(&mut self, of: DraftTerm, truth: OpenTy, at: NodeRef) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_logic(
        &mut self,
        op: Logic,
        left: DraftTerm,
        right: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_compare(
        &mut self,
        negated: bool,
        (common, plain): (Common<Infer>, Comparable),
        (left, right): (DraftTerm, DraftTerm),
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_order(
        &mut self,
        op: Ordered,
        kind: NumKind,
        left: DraftTerm,
        right: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_arith(
        &mut self,
        op: Arith,
        rule: ArithRule,
        left: DraftTerm,
        right: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_neg(
        &mut self,
        kind: NumKind,
        of: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_set_op(
        &mut self,
        op: SetMade,
        left: DraftTerm,
        right: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_subset(
        &mut self,
        left: DraftTerm,
        right: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_concat(
        &mut self,
        left: DraftTerm,
        right: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_member(
        &mut self,
        negated: bool,
        elem: DraftTerm,
        of: MemberIn<Building>,
        common: Common<Infer>,
        operands: &[DraftTerm],
        (truth, at): (OpenTy, NodeRef),
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_temporal_within(
        &mut self,
        bound: DraftTerm,
        of: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_temporal_modal(
        &mut self,
        op: Modal,
        of: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_temporal_timed(
        &mut self,
        op: Timed,
        left: DraftTerm,
        right: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_is(
        &mut self,
        subject: DraftTerm,
        pat: BuiltPat,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_match(
        &mut self,
        parts: &[DraftTerm],
        subjects: Box<[DraftTerm]>,
        arms: Box<[Arm<Building>]>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_binder_value(
        &mut self,
        parts: &[DraftTerm],
        quant: fair_terms::Binding,
        vars: Box<[BuiltLocal]>,
        (over, filter, body): (Domain<Building>, Option<DraftTerm>, DraftTerm),
        (ty, at): (OpenTy, NodeRef),
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_binder_keys(
        &mut self,
        parts: &[DraftTerm],
        greatest: bool,
        vars: Box<[BuiltLocal]>,
        (over, filter): (Domain<Building>, Option<DraftTerm>),
        keys: Box<[(DraftTerm, bool)]>,
        (ty, at): (OpenTy, NodeRef),
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_hole(
        &mut self,
        parts: &[DraftTerm],
        bound: Option<HoleLimit<Building>>,
        interim: Option<DraftTerm>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_undecided_among(
        &mut self,
        parts: &[DraftTerm],
        of: Domain<Building>,
        holds: Option<Cond<Building>>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_undecided_extreme(
        &mut self,
        parts: &[DraftTerm],
        first: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn lower_test_pat(
        &mut self,
        test: Test<Building>,
        plain: Comparable,
        at: NodeRef,
        names: Vec<(NodeRef, Named)>,
        takes: OpenTy,
        leaves: Leaves,
    ) -> BuiltPat {
        todo!()
    }

    pub(super) const fn pat_num(negative: bool, value: Decimal, unit: Option<UnitId>) -> PatNum {
        todo!()
    }
}
