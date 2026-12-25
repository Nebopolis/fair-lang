//! What declarations say of types, and the one answer to "what does this
//! type ask of a value". A refinement is stored once, where it is
//! written, as a condition over the value it is asked of. What a record
//! or a variant holds is what the relation and that answer read of it.

use std::collections::BTreeMap;

use fair_base::Parts as _;
use fair_lang_base::{Arena, Diagnosed, Fixed, Id, Rational, Reported, Table};
use fair_lang_derive::Layers;
use fair_syntax::NodeRef;

use crate::Signatures;
use crate::kind::{
    Holes, Leaf, NameTarget, RefTy, TyForm, TyId, TyLeaf, TyVar, TypeOf, Types, kinds,
};
use crate::provide::ProvisionTable;
use crate::provide::heads::ProviderHead;
use crate::role::TypeRoles;
use fair_core_ids::{LayerEntries, Layered, Owns};
use fair_names::layout::{LaidOut, Layout, Layouts, Taken};
use fair_names::scope::ScopeId;
use fair_names::symbols::{
    FieldId, Generic, InterfaceId, ProvisionId, RecordId, Sym, TypeParamId, UnitId, VariantId,
};

/// The id of a refinement.
pub type RefineId = Id<Refine>;

/// One `where`: a condition over `self`, the value it is asked of. Where
/// the value is a record's, a name the condition writes bare is a field
/// of it before it is any other name.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Refine {
    /// The condition, an expression the stage that types expressions reads.
    pub(crate) pred: NodeRef,
    /// The scope its names read in.
    pub(crate) scope: ScopeId,
    /// The declaration whose line writes it.
    pub(crate) stated_by: Sym,
}

impl Table for Refine {
    type Ids = Fixed;
}

/// A unit by the unit it counts in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Scaled {
    /// The unit that counts in no other.
    pub(crate) root: UnitId,
    /// How many of the root one of it is.
    pub(crate) scale: Rational,
}

/// What the declarations of std and of a design say of their types. A
/// design's go on from std's, which are read and not copied.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
#[layers(on)]
pub struct Shapes(pub(crate) Layered<ShapeTable>);

/// What one layer's declarations say of their types.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct ShapeTable {
    /// What holds of every value of each record that states it.
    pub(crate) invariants: BTreeMap<RecordId, RefineId>,
    pub(crate) units: BTreeMap<UnitId, Result<Scaled, Reported>>,
    pub(crate) refines: Arena<Refine>,
    /// The provisions each type constructor states.
    pub(super) provisions: ProvisionTable,
}

/// One refinement a type asks, of the part of the value at `path`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub struct Ask {
    /// The refinement, which says where it is written.
    pub refine: RefineId,
    /// The part of the value it is asked of.
    pub path: Vec<PartStep>,
}

impl Ask {
    /// The fields the path reads, up to its first part that is no field.
    #[must_use]
    pub fn fields_read(&self) -> Vec<FieldId> {
        todo!()
    }
}

/// The variants a type holds of its enum, where not all, for the part of
/// the value at `path`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub struct Among {
    /// The variants the part is one of, in the order of their ids.
    pub variants: Box<[VariantId]>,
    /// The part of the value that is one of them.
    pub path: Vec<PartStep>,
}

/// What a type says of each value of it that the value's form does not.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Said {
    /// Each part that is one of some variants alone, once.
    pub among: Vec<Among>,
    /// Each refinement asked, once.
    pub refines: Vec<Ask>,
}

/// A type with what its type parameters stand for where it is read.
#[derive(Debug)]
pub(crate) struct TypeFrame<'e, V> {
    pub(crate) params: &'e [TypeParamId],
    pub(crate) args: &'e [TyId<V>],
    pub(crate) outer: Option<&'e TypeFrame<'e, V>>,
}

impl<V> TypeFrame<'_, V> {
    /// What the type parameter `param` stands for where this frame is
    /// read, with the frame that type is read in.
    pub(crate) fn bound(&self, param: TypeParamId) -> Option<(TyId<V>, Option<&Self>)> {
        todo!()
    }
}

impl<V: TyVar> TyLeaf<V> for TypeFrame<'_, V> {
    fn leaf(&self, types: &mut Types<V>, leaf: Leaf<V>) -> Option<TyId<V>> {
        todo!()
    }
}

impl LayerEntries for ShapeTable {
    fn after(below: &ShapeTable) -> ShapeTable {
        todo!()
    }
}

impl Owns<RefineId> for ShapeTable {
    fn holds(&self, id: RefineId) -> bool {
        todo!()
    }
}

impl Shapes {
    /// What holds of every value of the record `of`, where it states that.
    #[must_use]
    pub fn invariant(&self, of: RecordId) -> Option<RefineId> {
        todo!()
    }

    /// The unit `of` by the unit it counts in.
    #[must_use]
    pub(crate) fn unit(&self, of: UnitId) -> Option<&Result<Scaled, Reported>> {
        todo!()
    }

    /// How many of its root unit one `of` is, or the unit's own error.
    #[must_use]
    pub fn unit_scale(&self, of: UnitId) -> Option<Result<Rational, &Reported>> {
        todo!()
    }

    /// Each provision a type built by `head` states, of every layer,
    /// std's first.
    #[must_use]
    pub(crate) fn provisions(&self, head: ProviderHead) -> Vec<ProvisionId> {
        todo!()
    }

    /// Each provision of `interface`, of every layer, std's first.
    #[must_use]
    pub fn provisions_of(&self, interface: InterfaceId) -> Vec<ProvisionId> {
        todo!()
    }

    /// Whether the record `of` declares a record-level `where` invariant.
    #[must_use]
    pub fn has_invariant(&self, of: RecordId) -> bool {
        todo!()
    }

    /// Declaring symbols of every `where` refinement in this design and std, without allocating.
    pub fn refine_owners(&self) -> impl Iterator<Item = Sym> + '_ {
        todo!()
    }

    /// The declaration whose line wrote the refinement `id`.
    ///
    /// # Panics
    /// `id` came from the shapes of another design that held more.
    #[must_use]
    pub fn refine_owner(&self, id: RefineId) -> Sym {
        todo!()
    }

    /// Where the refinement `id` is written: its predicate node, scope, and
    /// declaring symbol.
    ///
    /// # Panics
    /// `id` came from the shapes of another design that held more.
    #[must_use]
    pub fn refine_site(&self, id: RefineId) -> (NodeRef, ScopeId, Sym) {
        todo!()
    }
}

/// What the declarations say a record or a variant holds: the fields a
/// record lays out and the records it takes them from, the type each
/// field states, and what holds of every value of a record.
#[derive(Clone, Copy, Debug)]
pub struct Records<'a> {
    pub(crate) shapes: &'a Shapes,
    pub(crate) layouts: &'a Layouts,
    pub(crate) sigs: Signatures<'a>,
    pub(crate) roles: &'a TypeRoles,
}

impl<'a> Records<'a> {
    /// What `shapes`, `layouts` and `sigs` say of one design's records, with
    /// the records `roles` gives each kind of node.
    pub(crate) const fn new(
        shapes: &'a Shapes,
        layouts: &'a Layouts,
        sigs: Signatures<'a>,
        roles: &'a TypeRoles,
    ) -> Records<'a> {
        todo!()
    }

    /// The layout of the holder `of`, where it laid out without error.
    pub(crate) fn laid<H: LaidOut>(self, of: H) -> Option<&'a Layout<H::Member, H>> {
        todo!()
    }

    /// The types the lines of the record or enum `of` give, with its own
    /// type parameters: each field's, and each record's it takes fields from.
    fn held_by(self, of: Generic) -> Vec<TyId> {
        todo!()
    }

    /// Whether the record or enum `of` holds itself, or another that does,
    /// at types that grow without end, as `nest[T]` with a field of type
    /// `nest[list[T]]`. Its type parameters then stand for one another in a
    /// circle, and one of them stands inside the type given for the next.
    pub(crate) fn grows(self, types: &Types, of: Generic) -> bool {
        todo!()
    }
}

/// The walk of [`SignedFiles::said_of`](crate::SignedFiles::said_of).
pub(crate) struct Asking<'a> {
    records: Records<'a>,
    types: &'a Types,
    path: Vec<PartStep>,
    /// The record and enum instantiations being read, so a recursive type
    /// ends: each with its arguments as its line writes them, and as
    /// [`closed`] does.
    within: Vec<(Generic, Vec<TyId>, Vec<TyId>)>,
    found: Said,
}

/// Writes to `out` what `ty` is where `env` reads it: the type, and what each
/// type parameter in it stands for, in order. Two types that write alike
/// are one type.
fn closed(
    types: &Types,
    ty: TyId,
    env: Option<&TypeFrame<'_, crate::kind::NoVar>>,
    out: &mut Vec<TyId>,
) {
    todo!()
}

impl<'a> Asking<'a> {
    /// What `ty` says of a value of it.
    pub(crate) fn said(records: Records<'a>, types: &'a Types, ty: TyId) -> Said {
        todo!()
    }
}

impl Asking<'_> {
    fn part(&mut self, step: PartStep, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        todo!()
    }

    fn ty(&mut self, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        todo!()
    }

    /// Opens `of` at `args` to be read, where it is not being read at them,
    /// written alike and standing for the same types. What a type that grows
    /// as it nests is given stands for another type each time, so there the
    /// writing alone decides.
    fn enters(
        &mut self,
        of: Generic,
        args: &[TyId],
        env: Option<&TypeFrame<'_, crate::kind::NoVar>>,
    ) -> bool {
        todo!()
    }

    fn fields(&mut self, fields: &[(FieldId, TyId)], frame: &TypeFrame<'_, crate::kind::NoVar>) {
        todo!()
    }

    /// A record asks its invariant and its fields', and what each record
    /// it takes from asks, of the same value.
    fn record(
        &mut self,
        of: RecordId,
        args: &[TyId],
        env: Option<&TypeFrame<'_, crate::kind::NoVar>>,
    ) {
        todo!()
    }
}

/// One step from a value to a part of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub enum PartStep {
    /// The value of an optional that is not `none`.
    Present,
    /// Each element of a list or a set.
    Element,
    /// Each key of a map.
    Key,
    /// Each value of a map.
    Value,
    /// The value where it is of this arm of a sum.
    Arm(TyId),
    /// The value where it is this variant.
    Variant(VariantId),
    /// The field of a record or a variant.
    Field(FieldId),
    /// A positional element of a tuple.
    TupleIndex(usize),
}
