//! The operators. Arithmetic and order are typed by the one number
//! table, equality and the operators of sets by the one relation, and
//! what stands after `∈` is told a type or a collection by the one
//! reader of types.

use fair_base::{Cited, CitedText};
use fair_lang_base::{Reported, error_code};
use fair_names::layout::LaidOut;
use fair_syntax::{Expr, InfixFold, InfixOp, Node, NodeRef, PrefixFold, PrefixOp};
use fair_terms::{Arith, Arose, AskHow, Domain, Logic, MemberIn, Modal, Ordered, SetMade, Timed};
use fair_types::codes::TypesCode;
use fair_types::fit::compare::{Comparable, Compared};
use fair_types::fit::{Answer, Apart, Fit};
use fair_types::kind::{Base, Chars, Concat, Infer, OpenTy};
use fair_types::num::{NumBase, NumKind, NumType};
use fair_value::Common;

use crate::elab::{Elab, InferFact};
use crate::expr::DraftTerm;

type Number = (DraftTerm, NumKind);
type CommonSides = (DraftTerm, DraftTerm, Common<Infer>, (OpenTy, OpenTy));

impl<'a> Elab<'_, 'a> {
    fn truth(&mut self) -> OpenTy {
        todo!()
    }

    pub(super) fn number_of(&mut self, term: DraftTerm) -> Result<(DraftTerm, NumKind), DraftTerm> {
        todo!()
    }

    pub(super) fn key_of(&mut self, term: DraftTerm) -> DraftTerm {
        todo!()
    }

    fn some_number(&mut self, term: DraftTerm) -> Option<NumKind> {
        todo!()
    }

    fn numbers(
        &mut self,
        at: NodeRef,
        left: DraftTerm,
        right: DraftTerm,
    ) -> Result<(Number, Number), DraftTerm> {
        todo!()
    }

    pub(super) fn prefix(&mut self, at: NodeRef, op: PrefixOp, of: Node<'a, Expr>) -> DraftTerm {
        todo!()
    }

    pub(super) fn within(
        &mut self,
        at: NodeRef,
        bound: Node<'a, Expr>,
        of: Node<'a, Expr>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn infix(
        &mut self,
        at: NodeRef,
        left: Node<'a, Expr>,
        op: InfixOp,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn waits(&self, expr: Node<'a, Expr>) -> bool {
        todo!()
    }

    fn sides(
        &mut self,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> (DraftTerm, DraftTerm) {
        todo!()
    }

    fn common(
        &mut self,
        at: NodeRef,
        left: DraftTerm,
        right: DraftTerm,
    ) -> Result<CommonSides, DraftTerm> {
        todo!()
    }

    fn comparable(
        &mut self,
        (have, other): (OpenTy, OpenTy),
        at: OpenTy,
        compared: Compared,
    ) -> Result<Comparable, CitedText<Cited>> {
        todo!()
    }

    fn allowed(
        &mut self,
        node: NodeRef,
        sides: (OpenTy, OpenTy),
        at: OpenTy,
        compared: Compared,
        parts: &[DraftTerm],
    ) -> Result<Comparable, DraftTerm> {
        todo!()
    }

    pub(super) fn matchable(
        &mut self,
        node: NodeRef,
        subject: OpenTy,
        of: OpenTy,
        compared: Compared,
    ) -> Result<Comparable, Reported> {
        todo!()
    }

    fn shared(
        &mut self,
        at: (NodeRef, NodeRef),
        have: OpenTy,
        other: OpenTy,
        parts: &[DraftTerm],
        never: &str,
    ) -> Result<OpenTy, DraftTerm> {
        todo!()
    }

    fn common_at(&mut self, joined: OpenTy) -> Common<Infer> {
        todo!()
    }

    pub(super) fn writes(&mut self, then: DraftTerm, facts: &[InferFact]) {
        todo!()
    }

    fn written(&mut self, after: DraftTerm, value: DraftTerm) {
        todo!()
    }

    fn compare(
        &mut self,
        at: NodeRef,
        negated: bool,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
    ) -> DraftTerm {
        todo!()
    }

    fn order(
        &mut self,
        at: NodeRef,
        op: Ordered,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
    ) -> DraftTerm {
        todo!()
    }

    fn arith(
        &mut self,
        at: NodeRef,
        op: Arith,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
    ) -> DraftTerm {
        todo!()
    }

    fn range(&mut self, at: NodeRef, low: Node<'a, Expr>, high: Node<'a, Expr>) -> DraftTerm {
        todo!()
    }

    fn whole_ends(
        &mut self,
        at: NodeRef,
        low: DraftTerm,
        high: DraftTerm,
    ) -> Result<(DraftTerm, DraftTerm), DraftTerm> {
        todo!()
    }

    pub(super) fn ends(
        &mut self,
        at: NodeRef,
        low: DraftTerm,
        high: DraftTerm,
    ) -> Result<(DraftTerm, DraftTerm, NumKind), DraftTerm> {
        todo!()
    }

    fn sets(
        &mut self,
        at: NodeRef,
        op: Option<SetMade>,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn concat(
        &mut self,
        at: NodeRef,
        left: Node<'a, Expr>,
        right: Node<'a, Expr>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn member_of(
        &mut self,
        at: NodeRef,
        negated: bool,
        elem: Node<'a, Expr>,
        of: Node<'a, Expr>,
    ) -> DraftTerm {
        todo!()
    }

    fn rests(&mut self, at: NodeRef, failed: DraftTerm, parts: Vec<DraftTerm>) -> DraftTerm {
        todo!()
    }

    fn in_range(
        &mut self,
        at: NodeRef,
        negated: bool,
        elem: DraftTerm,
        (low, high, kind): (DraftTerm, DraftTerm, NumKind),
    ) -> DraftTerm {
        todo!()
    }

    fn in_typed(&mut self, at: NodeRef, negated: bool, elem: DraftTerm, ty: OpenTy) -> DraftTerm {
        todo!()
    }

    fn in_held(
        &mut self,
        at: NodeRef,
        negated: bool,
        elem: DraftTerm,
        held: DraftTerm,
        member: OpenTy,
    ) -> DraftTerm {
        todo!()
    }
}

struct Operated<'o, 'e, 'a, S> {
    elab: &'o mut Elab<'e, 'a>,
    at: NodeRef,
    sides: S,
    hint: Option<OpenTy>,
}

type Prefixed<'o, 'e, 'a> = Operated<'o, 'e, 'a, Node<'a, Expr>>;
type Infixed<'o, 'e, 'a> = Operated<'o, 'e, 'a, (Node<'a, Expr>, Node<'a, Expr>)>;

impl Prefixed<'_, '_, '_> {
    fn modal(&mut self, op: Modal) -> DraftTerm {
        todo!()
    }
}

impl PrefixFold for Prefixed<'_, '_, '_> {
    type Out = DraftTerm;

    fn not(&mut self) -> DraftTerm {
        todo!()
    }

    fn always(&mut self) -> DraftTerm {
        todo!()
    }

    fn eventually(&mut self) -> DraftTerm {
        todo!()
    }

    fn once(&mut self) -> DraftTerm {
        todo!()
    }

    fn neg(&mut self) -> DraftTerm {
        todo!()
    }
}

impl Infixed<'_, '_, '_> {
    fn logic(&mut self, op: Logic) -> DraftTerm {
        todo!()
    }

    fn timed(&mut self, op: Timed) -> DraftTerm {
        todo!()
    }

    fn equal(&mut self, negated: bool) -> DraftTerm {
        todo!()
    }

    fn ordered(&mut self, op: Ordered) -> DraftTerm {
        todo!()
    }

    fn within(&mut self, negated: bool) -> DraftTerm {
        todo!()
    }

    fn arithmetic(&mut self, op: Arith) -> DraftTerm {
        todo!()
    }

    fn made(&mut self, op: SetMade) -> DraftTerm {
        todo!()
    }
}

impl InfixFold for Infixed<'_, '_, '_> {
    type Out = DraftTerm;

    fn and(&mut self) -> DraftTerm {
        todo!()
    }

    fn or(&mut self) -> DraftTerm {
        todo!()
    }

    fn implies(&mut self) -> DraftTerm {
        todo!()
    }

    fn iff(&mut self) -> DraftTerm {
        todo!()
    }

    fn before(&mut self) -> DraftTerm {
        todo!()
    }

    fn until(&mut self) -> DraftTerm {
        todo!()
    }

    fn eq(&mut self) -> DraftTerm {
        todo!()
    }

    fn ne(&mut self) -> DraftTerm {
        todo!()
    }

    fn lt(&mut self) -> DraftTerm {
        todo!()
    }

    fn le(&mut self) -> DraftTerm {
        todo!()
    }

    fn gt(&mut self) -> DraftTerm {
        todo!()
    }

    fn ge(&mut self) -> DraftTerm {
        todo!()
    }

    fn in_(&mut self) -> DraftTerm {
        todo!()
    }

    fn not_in(&mut self) -> DraftTerm {
        todo!()
    }

    fn subset(&mut self) -> DraftTerm {
        todo!()
    }

    fn range(&mut self) -> DraftTerm {
        todo!()
    }

    fn add(&mut self) -> DraftTerm {
        todo!()
    }

    fn sub(&mut self) -> DraftTerm {
        todo!()
    }

    fn mul(&mut self) -> DraftTerm {
        todo!()
    }

    fn div(&mut self) -> DraftTerm {
        todo!()
    }

    fn union(&mut self) -> DraftTerm {
        todo!()
    }

    fn inter(&mut self) -> DraftTerm {
        todo!()
    }

    fn without(&mut self) -> DraftTerm {
        todo!()
    }

    fn concat(&mut self) -> DraftTerm {
        todo!()
    }
}
