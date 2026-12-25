//! Patterns, `is`, `match` and a function's cases.

use crate::codes::MatchesCode;
use fair_base::Name;
use fair_lang_base::{Diag, Reported, error_code};
use fair_lang_derive::Group;
use fair_names::layout::asked::MemberKey;
use fair_names::path_at::PathAt;
use fair_names::scope::Named;
use fair_names::scope::missing::Miss;
use fair_names::symbols::{
    EnumId, FieldId, FieldOwner, Group as _, RecordId, SubsetId, Sym, VariantId,
};
use fair_syntax::{
    Case, CollectionKind, Each, Expr, FieldPatFold, FieldPats, InStore, InlineParts, Node, NodeRef,
    NumPat, Pat as SyntaxPat, PatFold, Path, Rest, Signed,
};
use fair_terms::{
    Arm, Building, BuiltLocal, BuiltPat, Constructed, Fact, Pat, PatNum, Test, Written,
};
use fair_types::codes::TypesCode;
use fair_types::fit::compare::Compared;
use fair_types::kind::{Base, Chars, OpenTy, Ty};
use fair_types::num::NumType;
use fair_types::read::LocalKind;

use crate::elab::{Elab, InferFact};
use crate::expr::DraftTerm;
use crate::leaving::Leaves;
use crate::reach::Reached;

type PatternBinding = (Name, BuiltLocal);

pub(super) struct Matched {
    pub(super) id: BuiltPat,
    pub(super) takes: OpenTy,
    pub(super) leaves: Leaves,
    pub(super) binds: Vec<PatternBinding>,
    pub(super) failed: Option<Reported>,
    /// The variant a named pattern's path resolved to, which is the event
    /// a pattern of a rule's occasion takes.
    pub(super) event: Option<VariantId>,
}

struct PatternFields {
    fields: Vec<(FieldId, BuiltPat)>,
    names: Vec<(NodeRef, Named)>,
    binds: Vec<PatternBinding>,
    failed: Option<Reported>,
    total: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
enum Kinded {
    Built(FieldOwner),
    Subset(SubsetId),
}

impl<'a> Elab<'_, 'a> {
    fn built_pat(
        &mut self,
        owner: FieldOwner,
        at: NodeRef,
        fields: Option<InStore<'a, FieldPats>>,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    fn matched(
        &mut self,
        kind: Pat<Building>,
        at: NodeRef,
        names: Vec<(NodeRef, Named)>,
        takes: OpenTy,
        leaves: Leaves,
    ) -> Matched {
        todo!()
    }

    fn test(
        &mut self,
        at: NodeRef,
        test: Test<Building>,
        (subject, of, compared): (OpenTy, OpenTy, Compared),
        (names, takes, leaves): (Vec<(NodeRef, Named)>, OpenTy, Leaves),
    ) -> Matched {
        todo!()
    }

    fn no_pat(&mut self, why: Reported, at: NodeRef, subject: OpenTy) -> Matched {
        todo!()
    }

    fn bad_pat(
        &mut self,
        at: NodeRef,
        what: impl Into<fair_lang_base::Message>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    fn never(
        &mut self,
        at: NodeRef,
        what: impl Into<fair_base::CitedText<fair_base::Cited>>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    pub(super) fn arms_of(&mut self, ty: OpenTy) -> Vec<OpenTy> {
        todo!()
    }

    pub(super) fn arms_left(&mut self, subject: OpenTy, variant: VariantId) -> Option<OpenTy> {
        todo!()
    }

    /// The type of the values of `left` that are of `rest` too, both what
    /// cases leave of one subject: `left` where no type says them apart.
    fn left_in_both(&mut self, left: OpenTy, rest: OpenTy) -> OpenTy {
        todo!()
    }

    pub(super) fn pattern(&mut self, pat: Node<'a, SyntaxPat>, subject: OpenTy) -> Matched {
        todo!()
    }

    fn pattern_after(
        &mut self,
        pat: Node<'a, SyntaxPat>,
        subject: OpenTy,
        left: Option<OpenTy>,
    ) -> Matched {
        todo!()
    }

    /// The error `ty` rests on, where it rests on one.
    fn rests_on(&self, ty: OpenTy) -> Option<Reported> {
        todo!()
    }

    /// The named pattern `pat`, of `path` with `fields`, over the settled
    /// `subject`, whose path `resolved` reached: a pattern of a transition's
    /// `on` or a rule's occasion, whose path its reader resolved to tell an
    /// event from an op. Over a subject that rests on an error it reads as
    /// that error, and its names rest on it.
    pub(super) fn event_pat(
        &mut self,
        pat: Node<'a, SyntaxPat>,
        named: (&PathAt, Option<InStore<'a, FieldPats>>),
        resolved: (Vec<(NodeRef, Named)>, Reached),
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    fn retake(&mut self, made: &Matched) {
        todo!()
    }

    fn binding(&mut self, name: Node<'a, Name>, subject: OpenTy) -> Matched {
        todo!()
    }

    fn literal(
        &mut self,
        at: NodeRef,
        written: Written<Building>,
        of: OpenTy,
        what: &str,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    fn in_type(
        &mut self,
        at: NodeRef,
        bind: Option<Node<'a, Name>>,
        ty: Node<'a, Expr>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    fn number_pat(&mut self, at: NodeRef, number: InStore<'a, NumPat>, subject: OpenTy) -> Matched {
        todo!()
    }

    fn any_of(&mut self, at: NodeRef, alts: Each<'a, SyntaxPat>, subject: OpenTy) -> Matched {
        todo!()
    }

    fn list_pat(
        &mut self,
        at: NodeRef,
        list: Each<'a, SyntaxPat>,
        rest: Option<InStore<'a, Rest>>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    fn tuple_pat(&mut self, at: NodeRef, pats: Each<'a, SyntaxPat>, subject: OpenTy) -> Matched {
        todo!()
    }

    fn named_pat(
        &mut self,
        at: NodeRef,
        path: InStore<'a, Path>,
        fields: Option<InStore<'a, FieldPats>>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    /// The named pattern at `at`, of `path` with `fields`, whose path
    /// `resolved` reached over `subject`.
    pub(super) fn named_reached(
        &mut self,
        at: NodeRef,
        (path, fields): (&PathAt, Option<InStore<'a, FieldPats>>),
        (names, reached): (Vec<(NodeRef, Named)>, Reached),
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    fn field_pats(
        &mut self,
        fields: Option<InStore<'a, FieldPats>>,
        holder: Sym,
        takes: OpenTy,
    ) -> PatternFields {
        todo!()
    }

    fn variant_pat(
        &mut self,
        at: NodeRef,
        variant: VariantId,
        fields: Option<InStore<'a, FieldPats>>,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    pub(super) fn record_pat(
        &mut self,
        at: NodeRef,
        of: RecordId,
        fields: Option<InStore<'a, FieldPats>>,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    pub(super) fn subset_in(
        &mut self,
        subset: SubsetId,
        ty: OpenTy,
    ) -> Option<(EnumId, Vec<VariantId>, OpenTy)> {
        todo!()
    }

    fn subset_pat(
        &mut self,
        at: NodeRef,
        subset: SubsetId,
        names: Vec<(NodeRef, Named)>,
        subject: OpenTy,
    ) -> Matched {
        todo!()
    }

    pub(super) fn is(
        &mut self,
        at: NodeRef,
        subject: Node<'a, Expr>,
        pat: Node<'a, SyntaxPat>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn choice(
        &mut self,
        at: NodeRef,
        subject: Node<'a, Expr>,
        arms: InlineParts<'a, Case>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn cases(
        &mut self,
        at: NodeRef,
        params: &[BuiltLocal],
        cases: &[Result<InStore<'a, Case>, &Reported>],
        want: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one pass over the cases, which share what the cases above left"
    )]
    fn arms(
        &mut self,
        at: NodeRef,
        subjects: Vec<DraftTerm>,
        cases: &[Result<InStore<'a, Case>, &Reported>],
        want: Option<OpenTy>,
        checked: bool,
    ) -> DraftTerm {
        todo!()
    }
}

struct Matching<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    at: NodeRef,
    subject: OpenTy,
    left: Option<OpenTy>,
}

impl<'p> PatFold<'p> for Matching<'_, '_, 'p> {
    type Out = Matched;

    fn wild(&mut self) -> Matched {
        todo!()
    }

    fn binds(&mut self, name: Node<'p, Name>) -> Matched {
        todo!()
    }

    fn in_type(&mut self, bind: Option<Node<'p, Name>>, ty: Node<'p, Expr>) -> Matched {
        todo!()
    }

    fn named(
        &mut self,
        path: InStore<'p, Path>,
        fields: Option<InStore<'p, FieldPats>>,
    ) -> Matched {
        todo!()
    }

    fn in_range(&mut self, range: InStore<'p, NumPat>) -> Matched {
        todo!()
    }

    fn text_is(&mut self, text: &'p str) -> Matched {
        todo!()
    }

    fn truth_is(&mut self, value: bool) -> Matched {
        todo!()
    }

    fn none_is(&mut self) -> Matched {
        todo!()
    }

    fn any_of(&mut self, pats: Each<'p, SyntaxPat>) -> Matched {
        todo!()
    }

    fn list(&mut self, items: Each<'p, SyntaxPat>, rest: Option<InStore<'p, Rest>>) -> Matched {
        todo!()
    }

    fn tuple(&mut self, items: Each<'p, SyntaxPat>) -> Matched {
        todo!()
    }
}

struct FieldRead<'f, 'e, 'a> {
    elab: &'f mut Elab<'e, 'a>,
    asked: &'f mut PatternFields,
    node: NodeRef,
    takes: OpenTy,
    found: Option<(FieldId, OpenTy)>,
}

impl FieldRead<'_, '_, '_> {
    fn matched(&mut self, found: FieldId, sub: Matched) {
        todo!()
    }
}

impl<'a> FieldPatFold<'a> for FieldRead<'_, '_, 'a> {
    type Out = ();

    fn field_is(&mut self, pat: Node<'a, SyntaxPat>) {
        todo!()
    }

    fn field_bound(&mut self, name: Node<'a, Name>) {
        todo!()
    }
}
