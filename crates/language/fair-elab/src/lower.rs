//! Surface-to-core lowering helpers on [`Elab`] for non-error [`Form`] terms
//! and [`Pat::Test`] patterns.

use std::sync::Arc;

use fair_base::{Decimal, Name};
use fair_names::codes::CheckCode;
use fair_names::scope::Named;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{ConstId, FieldId, Generic, Sym, UnitId, ValueId};
use fair_syntax::{NodeRef, TextOf};
use fair_terms::{
    Arith, ArithRule, Arm, Arose, AskHow, Atom, Binder, Building, BuiltLocal, BuiltPat, Callee,
    CalleeSig, Cond, Constructed, Domain, FieldSource, Form, HoleLimit, Keyed, Logic, MemberIn,
    Modal, NumberLit, Op, Operation, Ordered, Pat, PatNum, Place, SetMade, TemporalOp, Test, Timed,
    TypeArg, Undecided, Written,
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
        self.term(Form::Known(Written::None), ty, at)
    }

    pub(super) fn lower_truth(&mut self, value: bool, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Known(Written::Truth(value)), ty, at)
    }

    pub(super) fn lower_number(
        &mut self,
        value: Decimal,
        unit: Option<UnitId>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(
            Form::Known(Written::Number(NumberLit { value, unit })),
            ty,
            at,
        )
    }

    pub(super) fn lower_text(&mut self, text: Box<str>, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Known(Written::Text(text)), ty, at)
    }

    pub(super) fn lower_template(
        &mut self,
        parts: Arc<TextOf<Name>>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Known(Written::Template(parts)), ty, at)
    }

    pub(super) fn lower_node_name(&mut self, sym: Sym, ty: OpenTy, at: NodeRef) -> DraftTerm {
        let term = self.term(Form::Known(Written::Name(sym)), ty, at);
        self.draft.name_terms.insert(term, sym);
        term
    }

    pub(super) fn lower_member_path(
        &mut self,
        path: MemberPath,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Known(Written::Member(path)), ty, at)
    }

    pub(super) fn lower_type_value(&mut self, of: OpenTy, ty: OpenTy, at: NodeRef) -> DraftTerm {
        let term = self.term(Form::Known(Written::Type(of)), ty, at);
        self.draft.type_terms.insert(term, of);
        term
    }

    pub(super) fn lower_check(&mut self, code: CheckCode, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Known(Written::Check(code)), ty, at)
    }

    pub(super) fn lower_empty_map(&mut self, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Known(Written::EmptyMap), ty, at)
    }

    pub(super) fn lower_local(&mut self, local: BuiltLocal, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Local(local), ty, at)
    }

    pub(super) fn lower_read(&mut self, place: StatePlace, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Held(place), ty, at)
    }

    pub(super) fn lower_prime(
        &mut self,
        place: Place<Building>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Primed(place), ty, at)
    }

    pub(super) fn lower_const(&mut self, id: ConstId, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Atom(Atom::Const(id)), ty, at)
    }

    pub(super) fn lower_record_value(&mut self, id: ValueId, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Atom(Atom::Value(id)), ty, at)
    }

    pub(super) fn lower_narrowed(&mut self, of: DraftTerm, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Narrowed(of), ty, at)
    }

    pub(super) fn lower_coerce(
        &mut self,
        how: Coercion<Infer>,
        of: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Op(Operation::Coerce(how, of)), ty, at)
    }

    pub(super) fn lower_gave(&mut self, base: DraftTerm, ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.term(Form::Gave(base), ty, at)
    }

    pub(super) fn lower_fill(
        &mut self,
        base: DraftTerm,
        holes: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Op(Operation::Fill([base, holes])), ty, at)
    }

    pub(super) fn lower_field(
        &mut self,
        of: DraftTerm,
        field: FieldId,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Op(Operation::Field(field, of)), ty, at)
    }

    pub(super) fn lower_tuple_index(
        &mut self,
        of: DraftTerm,
        index: usize,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Op(Operation::TupleIndex(index, of)), ty, at)
    }

    pub(super) fn lower_arm_field(
        &mut self,
        of: DraftTerm,
        fields: Box<[FieldId]>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Op(Operation::ArmField(fields, of)), ty, at)
    }

    pub(super) fn lower_list(&mut self, items: &[DraftTerm], ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.built(items, at, Form::Op(Operation::List(items.into())), ty)
    }

    pub(super) fn lower_set(&mut self, items: &[DraftTerm], ty: OpenTy, at: NodeRef) -> DraftTerm {
        self.built(items, at, Form::Op(Operation::Set(items.into())), ty)
    }

    pub(super) fn lower_map(
        &mut self,
        entries: &[(DraftTerm, DraftTerm)],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        let flat: Vec<DraftTerm> = entries.iter().flat_map(|&(k, v)| [k, v]).collect();
        self.built(&flat, at, Form::Op(Operation::Map(entries.into())), ty)
    }

    pub(super) fn lower_tuple(
        &mut self,
        items: &[DraftTerm],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(items, at, Form::Op(Operation::Tuple(items.into())), ty)
    }

    pub(super) fn lower_range(
        &mut self,
        low: DraftTerm,
        high: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            &[low, high],
            at,
            Form::Op(Operation::Range([low, high])),
            ty,
        )
    }

    pub(super) fn lower_call(
        &mut self,
        callee: Callee,
        types: Box<[TypeArg<Building>]>,
        args: &[DraftTerm],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        let signed = self.types.tables().0;
        let how = match callee.generic(signed.names().symbols()) {
            // The provision states the type, and the provider may have type parameters the
            // call does not give.
            Some(Generic::Interface(_) | Generic::Answer(_)) => Some(AskHow::Every),
            _ if types.is_empty() => None,
            _ => {
                let stated = callee.sig(signed.sigs()).ok().and_then(CalleeSig::gives);
                stated.map(AskHow::Stated)
            }
        };
        let term = self.built(args, at, Form::Call(callee, types, args.into()), ty);
        if let Some(how) = how {
            self.asked_by(Arose::Again(callee), |elab| elab.owes(term, ty, how));
        }
        term
    }

    pub(super) fn lower_computed(
        &mut self,
        op: Op,
        types: Box<[TypeArg<Building>]>,
        args: &[DraftTerm],
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(args, at, Form::Computed(op, types, args.into()), ty)
    }

    pub(super) fn lower_make(
        &mut self,
        parts_read: &[DraftTerm],
        of: Constructed,
        spreads: Box<[DraftTerm]>,
        fields: Box<[(FieldId, FieldSource<Building>)]>,
        (ty, at): (OpenTy, NodeRef),
    ) -> DraftTerm {
        self.built(
            parts_read,
            at,
            Form::Op(Operation::Make {
                of,
                spreads,
                fields,
            }),
            ty,
        )
    }

    pub(super) fn lower_not(&mut self, of: DraftTerm, truth: OpenTy, at: NodeRef) -> DraftTerm {
        self.built(
            &[of],
            at,
            Form::Op(Operation::Not { lowered: false, of }),
            truth,
        )
    }

    pub(super) fn lower_logic(
        &mut self,
        op: Logic,
        left: DraftTerm,
        right: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            &[left, right],
            at,
            Form::Op(Operation::Logic(op, [left, right])),
            truth,
        )
    }

    pub(super) fn lower_compare(
        &mut self,
        negated: bool,
        (common, plain): (Common<Infer>, Comparable),
        (left, right): (DraftTerm, DraftTerm),
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        if let Some(why) = self.cause(&[left, right]) {
            return self.broken(why, at, vec![left, right]);
        }
        let eq = self.term(
            Form::Op(Operation::Equal(common, plain, [left, right])),
            truth,
            at,
        );
        if negated {
            self.term(
                Form::Op(Operation::Not {
                    lowered: true,
                    of: eq,
                }),
                truth,
                at,
            )
        } else {
            eq
        }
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
        self.built(
            &[left, right],
            at,
            Form::Op(Operation::Order(op, kind, [left, right])),
            truth,
        )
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
        self.built(
            &[left, right],
            at,
            Form::Op(Operation::Arith(op, rule, [left, right])),
            ty,
        )
    }

    pub(super) fn lower_neg(
        &mut self,
        kind: NumKind,
        of: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(&[of], at, Form::Op(Operation::Neg(kind, of)), ty)
    }

    pub(super) fn lower_set_op(
        &mut self,
        op: SetMade,
        left: DraftTerm,
        right: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            &[left, right],
            at,
            Form::Op(Operation::SetOp(op, [left, right])),
            ty,
        )
    }

    pub(super) fn lower_subset(
        &mut self,
        left: DraftTerm,
        right: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            &[left, right],
            at,
            Form::Op(Operation::Subset([left, right])),
            truth,
        )
    }

    pub(super) fn lower_concat(
        &mut self,
        left: DraftTerm,
        right: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            &[left, right],
            at,
            Form::Op(Operation::Concat([left, right])),
            ty,
        )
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
        if let Some(why) = self.cause(operands) {
            return self.broken(why, at, operands.to_vec());
        }
        let member = self.term(
            Form::Op(Operation::Member {
                elem,
                of,
                at: common,
            }),
            truth,
            at,
        );
        if negated {
            self.term(
                Form::Op(Operation::Not {
                    lowered: true,
                    of: member,
                }),
                truth,
                at,
            )
        } else {
            member
        }
    }

    pub(super) fn lower_temporal_within(
        &mut self,
        bound: DraftTerm,
        of: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            &[bound, of],
            at,
            Form::Temporal(TemporalOp::Within { bound, target: of }),
            truth,
        )
    }

    pub(super) fn lower_temporal_modal(
        &mut self,
        op: Modal,
        of: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(&[of], at, Form::Temporal(TemporalOp::Modal(op, of)), truth)
    }

    pub(super) fn lower_temporal_timed(
        &mut self,
        op: Timed,
        left: DraftTerm,
        right: DraftTerm,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            &[left, right],
            at,
            Form::Temporal(TemporalOp::Time(op, left, right)),
            truth,
        )
    }

    pub(super) fn lower_is(
        &mut self,
        subject: DraftTerm,
        pat: BuiltPat,
        truth: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.term(Form::Takes([(subject, pat)].into()), truth, at)
    }

    pub(super) fn lower_match(
        &mut self,
        parts: &[DraftTerm],
        subjects: Box<[DraftTerm]>,
        arms: Box<[Arm<Building>]>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(parts, at, Form::Match(subjects, arms), ty)
    }

    pub(super) fn lower_binder_value(
        &mut self,
        parts: &[DraftTerm],
        quant: fair_terms::Binding,
        vars: Box<[BuiltLocal]>,
        (over, filter, body): (Domain<Building>, Option<DraftTerm>, DraftTerm),
        (ty, at): (OpenTy, NodeRef),
    ) -> DraftTerm {
        let binder = Binder::Value {
            quant,
            vars,
            over,
            filter,
            body,
        };
        self.built(parts, at, Form::Binder(binder), ty)
    }

    pub(super) fn lower_binder_keys(
        &mut self,
        parts: &[DraftTerm],
        gives: Keyed,
        vars: Box<[BuiltLocal]>,
        (over, filter): (Domain<Building>, Option<DraftTerm>),
        keys: Box<[(DraftTerm, bool)]>,
        (ty, at): (OpenTy, NodeRef),
    ) -> DraftTerm {
        let binder = Binder::ByKeys {
            gives,
            vars,
            over,
            filter,
            keys,
        };
        self.built(parts, at, Form::Binder(binder), ty)
    }

    pub(super) fn lower_hole(
        &mut self,
        parts: &[DraftTerm],
        bound: Option<HoleLimit<Building>>,
        interim: Option<DraftTerm>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            parts,
            at,
            Form::Undecided(Undecided::Hole { bound, interim }),
            ty,
        )
    }

    pub(super) fn lower_undecided_among(
        &mut self,
        parts: &[DraftTerm],
        of: Domain<Building>,
        holds: Option<Cond<Building>>,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(
            parts,
            at,
            Form::Undecided(Undecided::Among { of, holds }),
            ty,
        )
    }

    pub(super) fn lower_undecided_extreme(
        &mut self,
        parts: &[DraftTerm],
        first: DraftTerm,
        ty: OpenTy,
        at: NodeRef,
    ) -> DraftTerm {
        self.built(parts, at, Form::Undecided(Undecided::Extreme(first)), ty)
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
        self.draft
            .build
            .pat(Pat::Test(test, plain), at, names, takes, leaves.rest())
    }

    pub(super) const fn pat_num(negative: bool, value: Decimal, unit: Option<UnitId>) -> PatNum {
        PatNum {
            negative,
            value,
            unit,
        }
    }
}
