//! Constructed values: a record or a variant built of its fields.

use std::collections::BTreeMap;

use fair_base::Name;
use fair_lang_base::{Reported, error_code};
use fair_names::codes::NamesCode;
use fair_names::layout::LaidOut;
use fair_names::path_at::PathAt;
use fair_names::scope::Named;
use fair_names::scope::missing::Miss;
use fair_names::symbols::{
    FieldId, FieldOwner, Group as _, Holder, RecordId, Sym, TypeParamId, VariantId,
};
use fair_syntax::{Expr, InStore, InlineParts, Item, ItemFold, Member, Node, NodeRef};
use fair_terms::{Arose, AskHow, Building, Constructed, FieldSource};
use fair_types::codes::TypesCode;
use fair_types::fit::Fit;
use fair_types::kind::{Base, Chars, Fills, HolesName, OpenTy, Ty};
use fair_types::read::Ctx;

use crate::elab::Elab;
use crate::expr::DraftTerm;

#[derive(Clone, Copy)]
struct GivenField {
    term: DraftTerm,
    punned: bool,
}

struct Filling<'f, 'e, 'a, 'x> {
    elab: &'f mut Elab<'e, 'a>,
    asked: &'x [FieldAsked],
    holder: Sym,
    /// True only for open placeholder records in `deliver` (unregistered deliverable kinds):
    /// unknown kind-specific fields are skipped without elaborating their values.
    skip_unknown: bool,
    written: BTreeMap<FieldId, GivenField>,
    spreads: Vec<Spread>,
    parts: Vec<DraftTerm>,
    faults: Vec<DraftTerm>,
    names: Vec<(NodeRef, Named)>,
}

impl<'e, 'a> Filling<'_, 'e, 'a, '_> {
    fn field(
        &mut self,
        node: NodeRef,
        name: &Name,
        punned: bool,
        read: impl FnOnce(&mut Elab<'e, 'a>, Option<OpenTy>) -> DraftTerm,
    ) {
        todo!()
    }
    fn is_unknown_skipped(&self, name: &Name) -> bool {
        todo!()
    }

    fn skip_span(&mut self, within: fair_lang_base::Span) {
        todo!()
    }
}

impl<'p, 'e> ItemFold<'p> for Filling<'_, 'e, 'p, '_> {
    type Out = ();

    fn given(&mut self, member: Node<'p, Member>, value: Node<'p, Expr>) {
        todo!()
    }

    fn punned(&mut self, name: Node<'p, Name>) {
        todo!()
    }

    fn spread(&mut self, of: Node<'p, Expr>) {
        todo!()
    }

    // fair-syntax refined or reported each `@f`, so none is a value here.
    fn bound(&mut self, _name: Node<'p, Name>) {
        todo!()
    }
}

struct FieldAsked {
    field: FieldId,
    name: Name,
    ty: OpenTy,
}

struct Spread {
    value: DraftTerm,
    gives: Vec<FieldAsked>,
}

enum FieldSlot {
    Given(GivenField),
    Spread { spread: usize, field: FieldId },
    Open,
    Faulted,
}

struct ItemsGiven {
    slots: Vec<FieldSlot>,
    spreads: Vec<DraftTerm>,
    parts: Vec<DraftTerm>,
    faults: Vec<DraftTerm>,
    names: Vec<(NodeRef, Named)>,
}

impl<'a> Elab<'_, 'a> {
    pub(super) fn build(
        &mut self,
        at: NodeRef,
        head: Option<Node<'a, Expr>>,
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn record_of(&mut self, ty: OpenTy) -> Option<(RecordId, Vec<OpenTy>)> {
        todo!()
    }

    fn build_asked(
        &mut self,
        at: NodeRef,
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn build_owner(
        &mut self,
        owner: FieldOwner,
        at: NodeRef,
        written: &[Node<'a, Expr>],
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn build_named(
        &mut self,
        at: NodeRef,
        of: Node<'a, Expr>,
        items: InlineParts<'a, Item>,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    fn record_args(
        &mut self,
        of: RecordId,
        written: &[Node<'a, Expr>],
        hint: Option<OpenTy>,
    ) -> Vec<OpenTy> {
        todo!()
    }

    fn build_update(
        &mut self,
        at: NodeRef,
        base: DraftTerm,
        items: InlineParts<'a, Item>,
    ) -> DraftTerm {
        todo!()
    }

    fn fill_template(
        &mut self,
        at: NodeRef,
        base: DraftTerm,
        holes: OpenTy,
        items: InlineParts<'a, Item>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn build_record(
        &mut self,
        at: NodeRef,
        (of, args): (RecordId, &[OpenTy]),
        items: InlineParts<'a, Item>,
        base: Option<DraftTerm>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn build_variant(
        &mut self,
        at: NodeRef,
        variant: VariantId,
        items: impl Iterator<Item = InStore<'a, Item>> + Clone,
        hint: Option<OpenTy>,
    ) -> DraftTerm {
        todo!()
    }

    pub(super) fn given(
        &mut self,
        at: NodeRef,
        of: RecordId,
        items: InlineParts<'a, Item>,
        holder: Holder,
    ) -> Result<Vec<(FieldId, DraftTerm)>, DraftTerm> {
        todo!()
    }

    fn slots(&mut self, of: RecordId, args: &[OpenTy]) -> Result<Vec<FieldAsked>, Reported> {
        todo!()
    }

    fn spread(
        &mut self,
        value: DraftTerm,
        asked: &[FieldAsked],
        holder: Sym,
    ) -> Result<Spread, DraftTerm> {
        todo!()
    }

    fn no_field(
        &mut self,
        node: NodeRef,
        name: &Name,
        holder: Sym,
        parts: Vec<DraftTerm>,
    ) -> (DraftTerm, Named) {
        todo!()
    }

    fn fill(
        &mut self,
        at: NodeRef,
        holder: Sym,
        asked: &[FieldAsked],
        items: impl Iterator<Item = InStore<'a, Item>> + Clone,
        base: Option<DraftTerm>,
    ) -> ItemsGiven {
        todo!()
    }

    fn spread_slot(
        &mut self,
        at: NodeRef,
        holder_path: &fair_base::NodePath,
        slot: &FieldAsked,
        spreads: &[Spread],
    ) -> Result<FieldSlot, DraftTerm> {
        todo!()
    }

    fn complete(
        &mut self,
        at: NodeRef,
        holder: Sym,
        asked: &[FieldAsked],
        mut filled: ItemsGiven,
    ) -> Result<CompletedFields, DraftTerm> {
        todo!()
    }

    fn faulted(&mut self, at: NodeRef, filled: &ItemsGiven) -> Option<DraftTerm> {
        todo!()
    }
}

type CompletedFields = (Vec<(FieldId, FieldSource<Building>)>, ItemsGiven);
