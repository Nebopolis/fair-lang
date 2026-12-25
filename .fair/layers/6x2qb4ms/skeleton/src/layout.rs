//! Layouts: what a record, an interface and an enum hold once what they
//! take from others is laid in. A record's fields through its spreads, an
//! interface's ops through its includes, an enum's variants and what each
//! subset holds. Each is computed once, from resolved names alone. One
//! that could not be computed is the error that says why, and no layout.

use std::collections::{BTreeMap, BTreeSet};

use crate::codes::NamesCode;
use fair_base::{Cited, CitedText, Name};
use fair_lang_base::{Diagnosed, ErrorCode, Reported, Span, error_code};
use fair_syntax::NodeRef;

use crate::cycle::{Cycles, Graph, said};
use crate::scope::missing::Miss;
use crate::scope::{Only, PlaceTakes as _, Resolution};
use crate::symbols::{
    AliasId, EnumId, FieldId, FieldOwner, Generic, Group, InterfaceId, OpId, RecordId, SubsetId,
    Sym, SymView, Symbols, VariantId,
};
use fair_core_ids::{Layered, NoIds};
use fair_lang_derive::Layers;

/// A holder as the holder laid out reaches it: itself, or through the
/// spreads or includes written on the way.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Taken<H> {
    /// The holder reached.
    pub holder: H,
    /// The spread or include it was taken by, in the holder laid out, and
    /// then each one it was taken by on the way. Each is the node of the
    /// type or path written after `...`, so its type arguments are read
    /// there. None for the holder laid out itself.
    pub through: Vec<NodeRef>,
}

impl<H> Taken<H> {
    /// Whether it is the holder laid out itself, taken through no spread.
    fn is_own(&self) -> bool {
        todo!()
    }

    /// The spread or include of the holder laid out that names it
    /// directly, none where it is the holder itself or is taken through
    /// another.
    pub fn direct(&self) -> Option<NodeRef> {
        todo!()
    }
}

impl<H: Copy> Taken<H> {
    /// The same holder as the holder `T` the layout is of reaches it.
    fn into_home<T: From<H>>(self) -> Taken<T> {
        todo!()
    }

    /// The same holder, reached first through the spread `node`.
    fn after(&self, node: NodeRef) -> Taken<H> {
        todo!()
    }
}

/// One member of a layout: a field or an op, and the record or interface
/// whose own line writes it, as the holder laid out takes it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct LayoutMember<M, H> {
    /// The member.
    pub member: M,
    /// The holder whose own line declares it.
    pub(crate) home: Taken<H>,
}

impl<M, H> LayoutMember<M, H> {
    /// Whether the holder laid out writes it on its own line, taken through
    /// no spread.
    #[must_use]
    pub fn is_own(&self) -> bool {
        todo!()
    }

    /// The spread or include it was taken by, in the holder laid out, and
    /// then each one it was taken by on the way; none where it is the
    /// holder's own.
    #[must_use]
    pub fn through(&self) -> &[NodeRef] {
        todo!()
    }
}

/// What a holder has beyond the members laid out.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum LayoutRest {
    /// Nothing: the members are all of them.
    Closed,
    /// `etc`: more than the design states.
    Open,
    /// Not known: something it takes from did not resolve, or takes from
    /// it in turn. The error is that fault's.
    Unknown(Reported),
}

pub mod asked;
pub mod states;
use asked::MemberKey;
use states::StateName;

/// The members of one holder, in order: its own where they are written,
/// and those of each holder it takes from where the spread stands.
#[derive(Clone, Debug, Diagnosed)]
pub struct Layout<M, H> {
    members: Vec<LayoutMember<M, H>>,
    by_name: BTreeMap<Name, M>,
    rest: LayoutRest,
    /// Each holder it takes from, directly or through another.
    takes: Vec<Taken<H>>,
    /// A member given twice, and a holder that takes from itself.
    faults: Vec<Reported>,
}

/// A record's fields through its spreads.
pub type Fields = Layout<FieldId, RecordId>;

/// A variant's fields through its spreads: the variant writes its own, and
/// the records it spreads write the others.
pub type Payload = Layout<FieldId, FieldOwner>;

impl<M, H> Layout<M, H> {
    /// The members, in order.
    #[must_use]
    pub fn members(&self) -> &[LayoutMember<M, H>] {
        todo!()
    }

    /// Whether the layout carries `etc` (open fields).
    #[must_use]
    pub const fn is_open(&self) -> bool {
        todo!()
    }

    /// Each holder it takes from, directly or through another, in the
    /// order the spreads are written, each before what it takes from.
    #[must_use]
    pub fn takes(&self) -> &[Taken<H>] {
        todo!()
    }

    /// Each holder its own spreads or includes name, in the order written.
    pub fn spreads(&self) -> impl Iterator<Item = &H> {
        todo!()
    }
}

impl<M: SymView, H: Eq> Layout<M, H> {
    /// The member `of`, where it is one.
    #[must_use]
    pub fn member(&self, of: M) -> Option<&LayoutMember<M, H>> {
        todo!()
    }

    /// The member by the name `name`, where it has one.
    fn named(&self, name: &Name) -> Option<&LayoutMember<M, H>> {
        todo!()
    }

    /// Each way it takes from `holder`, directly or through another.
    pub fn taken(&self, holder: H) -> impl Iterator<Item = &Taken<H>> {
        todo!()
    }
}

/// The variants each subset of an enum holds.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct Subsets {
    subsets: BTreeMap<SubsetId, Vec<VariantId>>,
    /// A subset that holds itself.
    faults: Vec<Reported>,
}

impl Subsets {
    /// The variants `subset` holds, those of the subsets it names included.
    #[must_use]
    pub(crate) fn subset(&self, subset: SubsetId) -> Option<&[VariantId]> {
        todo!()
    }
}

/// Why the variants of a subset are not known. A verdict its readers act
/// on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Unlaid {
    /// The enum's own line did not read.
    Broken(Reported),
    /// The enum's layout has no such subset.
    Missing(EnumId),
}

impl Unlaid {
    /// The enum's own error when broken, or `missing()` when the subset is
    /// absent from the layout.
    pub fn or_reported(self, missing: impl FnOnce() -> Reported) -> Reported {
        todo!()
    }
}

/// One item a holder is written with, each path in it resolved. Its cases
/// are private to layouts, which reads each by what it lays out.
#[derive(Clone, Debug)]
pub(crate) struct ItemSlot<M>(SlotKind<M>);

/// The cases of an [`ItemSlot`].
#[derive(Clone, Debug)]
enum SlotKind<M> {
    /// A member of its own, with where it is written.
    Own(M, Span),
    /// A spread or an include: what its path names, the node written
    /// after `...`, and where that is.
    Takes(Result<Sym, Reported>, NodeRef, Span),
}

impl<M> ItemSlot<M> {
    /// A member of its own, written at `at`.
    pub(crate) const fn own(member: M, at: Span) -> ItemSlot<M> {
        todo!()
    }

    /// A spread or an include of what `named` names, written at `node`,
    /// which is at `at`.
    pub(crate) const fn takes(
        named: Result<Sym, Reported>,
        node: NodeRef,
        at: Span,
    ) -> ItemSlot<M> {
        todo!()
    }
}

/// A holder as written: its items in order, and whether it ends in `etc`.
/// One whose own line did not read is that line's error.
pub(crate) type Written<M> = Result<(Vec<ItemSlot<M>>, bool), Reported>;

/// What an alias's type names, and where the alias is declared.
#[derive(Clone, Debug, Diagnosed)]
struct Aliased {
    /// What it names where its type is one path, none where it is another
    /// type, or why that is not known: the path did not resolve, or the
    /// alias is on a cycle.
    names: Result<Option<Sym>, Reported>,
    /// Each alias its type names where a type is read.
    aliases: Vec<AliasId>,
    at: Span,
}

impl fair_base::__derived::Sealed<Layouts> for RecordId {}
impl fair_base::__derived::Sealed<Layouts> for InterfaceId {}

/// A kind of holder that is laid out: a record of fields, an interface of ops.
/// Sealed to the kinds this crate lays out.
pub trait LaidOut: fair_base::__derived::Sealed<Layouts> + SymView + Into<Generic> {
    /// The kind of its members.
    type Member: SymView;

    /// What `layouts` holds of the holder `holder`, of its kind.
    fn found(
        layouts: &Layouts,
        holder: Self,
    ) -> Option<&Result<Layout<Self::Member, Self>, Reported>>;
}

/// Crate-private layout-building operations on [`LaidOut`] holders.
pub(crate) trait Layable: LaidOut {
    /// What a spread or an include of one that states no member is, where
    /// it is an error: a record of no field is a capability, which an
    /// interface states.
    const EMPTY: Option<&'static str>;

    /// Whether the own layer of `layouts` holds the layout of `holder`.
    fn kept(layouts: &Layouts, holder: Self) -> bool;

    /// Adds `laid` as what `layouts` holds of the holder `holder`, in its own layer.
    fn keep(
        layouts: &mut Layouts,
        holder: Self,
        laid: Result<Layout<Self::Member, Self>, Reported>,
    );
}

type Laying<H> = BTreeMap<H, Result<Layout<<H as LaidOut>::Member, H>, Reported>>;

impl LaidOut for RecordId {
    type Member = FieldId;

    fn found(
        layouts: &Layouts,
        holder: RecordId,
    ) -> Option<&Result<Layout<FieldId, RecordId>, Reported>> {
        todo!()
    }
}

impl Layable for RecordId {
    const EMPTY: Option<&'static str> = Some(
        "states no field, and a record of no field taken by another is a capability: declare \
         an interface, and provide it",
    );

    fn kept(layouts: &Layouts, holder: RecordId) -> bool {
        todo!()
    }

    fn keep(
        layouts: &mut Layouts,
        holder: RecordId,
        laid: Result<Layout<FieldId, RecordId>, Reported>,
    ) {
        todo!()
    }
}

impl LaidOut for InterfaceId {
    type Member = OpId;

    fn found(
        layouts: &Layouts,
        holder: InterfaceId,
    ) -> Option<&Result<Layout<OpId, InterfaceId>, Reported>> {
        todo!()
    }
}

impl Layable for InterfaceId {
    const EMPTY: Option<&'static str> = None;

    fn kept(layouts: &Layouts, holder: InterfaceId) -> bool {
        todo!()
    }

    fn keep(
        layouts: &mut Layouts,
        holder: InterfaceId,
        laid: Result<Layout<OpId, InterfaceId>, Reported>,
    ) {
        todo!()
    }
}

/// Every layout of std and of a design, and the declaration each alias
/// names. A design's layers go on from std's, which are read where they are.
#[derive(Clone, Debug, Diagnosed, Layers)]
pub struct Layouts(Layered<LayoutTable>);

/// The layouts one layer lays out.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct LayoutTable {
    fields: Laying<RecordId>,
    ops: Laying<InterfaceId>,
    payloads: BTreeMap<VariantId, Result<Payload, Reported>>,
    enums: BTreeMap<EnumId, Result<Subsets, Reported>>,
    aliases: BTreeMap<AliasId, Aliased>,
}

impl NoIds for LayoutTable {}

impl Layouts {
    /// The fields of `record` in layout order, none where it has no
    /// layout.
    ///
    /// # Errors
    /// The record's own line did not read, with that error.
    #[must_use]
    pub fn fields_of(
        &self,
        record: RecordId,
    ) -> Option<Result<impl Iterator<Item = FieldId> + '_, &Reported>> {
        todo!()
    }

    /// The layout of what `variant` carries, none where it has none.
    ///
    /// # Errors
    /// The variant's own line did not read, with that error.
    #[must_use]
    pub fn payload(&self, variant: VariantId) -> Option<Result<&Payload, &Reported>> {
        todo!()
    }

    /// What `variant` carries, as laid, none where it has no layout.
    fn laid_payload(&self, variant: VariantId) -> Option<&Result<Payload, Reported>> {
        todo!()
    }

    /// The field `variant` carries by the name `name`, written or taken
    /// through a spread.
    #[must_use]
    pub fn payload_field(&self, variant: VariantId, name: &Name) -> Option<FieldId> {
        todo!()
    }

    /// Whether the variant `variant` carries a field, written or taken
    /// through a spread. One whose layout is an error carries them.
    #[must_use]
    pub fn carries(&self, variant: VariantId) -> bool {
        todo!()
    }

    /// Whether any variant of the enum `of` carries a field.
    #[must_use]
    pub fn carries_any(&self, symbols: &Symbols, of: EnumId) -> bool {
        todo!()
    }

    /// The fields `variant` carries in layout order, none where it has no
    /// layout.
    ///
    /// # Errors
    /// The variant's own line did not read, with that error.
    #[must_use]
    pub fn payload_fields(
        &self,
        variant: VariantId,
    ) -> Option<Result<impl Iterator<Item = FieldId> + '_, &Reported>> {
        todo!()
    }

    /// Whether the record `holder`, or a variant of the enum `holder`, lays
    /// out `field`, written or taken through a spread.
    #[must_use]
    pub fn lays_out(&self, symbols: &Symbols, holder: Sym, field: FieldId) -> bool {
        todo!()
    }

    /// Whether the record `of` takes its fields from `to`, directly or
    /// through another.
    #[must_use]
    pub fn takes(&self, of: RecordId, to: RecordId) -> bool {
        todo!()
    }

    /// The subsets of `of`, or the error of its own line, which did not read.
    #[must_use]
    pub(crate) fn subsets(&self, of: EnumId) -> Option<&Result<Subsets, Reported>> {
        todo!()
    }

    /// The enum the subset `subset` is of, and the variants it holds.
    ///
    /// # Errors
    /// Why the variants are not known.
    pub fn held(
        &self,
        symbols: &Symbols,
        subset: SubsetId,
    ) -> Result<(EnumId, &[VariantId]), Unlaid> {
        todo!()
    }

    /// What the alias `alias` names, where its type is one path, with or
    /// without type arguments, and none where it is another type.
    ///
    /// # Errors
    /// The path did not resolve, or the alias names itself through
    /// others. The error is that fault's.
    pub fn alias(&self, alias: AliasId) -> Result<Option<Sym>, &Reported> {
        todo!()
    }

    /// The declaration `of` is, or names through aliases: `of` itself
    /// where it is no alias, and the last alias on the way where that
    /// one's type is no path. The way ends: each alias on a cycle names
    /// the cycle's error.
    ///
    /// # Errors
    /// An alias on the way did not resolve, or names itself.
    pub fn named(&self, of: Sym) -> Result<Sym, Reported> {
        todo!()
    }

    /// The aliases `own` of the own layer, each after every alias its
    /// type names, except one that names it back on a cycle.
    #[must_use]
    pub fn alias_order(&self, symbols: &Symbols, own: Vec<AliasId>) -> Vec<AliasId> {
        todo!()
    }

    /// The field `name` of the variant `variant`, written or taken through a
    /// spread: missed as no member of it, or as broken where not all of its
    /// fields are known.
    #[must_use]
    pub fn payload_member(&self, variant: VariantId, name: &Name) -> Resolution<FieldId> {
        todo!()
    }

    /// The member `name` of the record `holder`.
    #[must_use]
    pub fn field(&self, holder: RecordId, name: &Name) -> Resolution<FieldId> {
        todo!()
    }

    /// The member `key` of the record `holder`, with the record whose
    /// own line writes it.
    #[must_use]
    pub fn laid_field(
        &self,
        holder: RecordId,
        key: MemberKey<'_>,
    ) -> Resolution<&LayoutMember<FieldId, RecordId>> {
        todo!()
    }

    /// The member `name` of the interface `holder`.
    #[must_use]
    pub fn op(&self, holder: InterfaceId, name: &Name) -> Resolution<OpId> {
        todo!()
    }

    /// The member of `holder` that `pick` finds in its layout: missed as
    /// no member of it, or as broken where not all of its members are
    /// known. Never left for later.
    fn member<'s, H: LaidOut>(
        &'s self,
        holder: H,
        pick: impl FnOnce(&'s Layout<H::Member, H>) -> Option<&'s LayoutMember<H::Member, H>>,
    ) -> Resolution<&'s LayoutMember<H::Member, H>> {
        todo!()
    }

    /// Says the alias `alias`, declared at `at`, names `names` where its
    /// type is one path, and names `aliases` where a type is read.
    pub(crate) fn set_alias(
        &mut self,
        alias: AliasId,
        names: Result<Option<Sym>, Reported>,
        aliases: Vec<AliasId>,
        at: Span,
    ) {
        todo!()
    }

    /// Finds each cycle of the own layer's aliases, once, and makes its
    /// one error what every alias on it names.
    pub(crate) fn alias_cycles(&mut self, symbols: &Symbols) {
        todo!()
    }
}

impl LayoutTable {
    fn alias_cycles(&mut self, symbols: &Symbols) {
        todo!()
    }
}

/// The aliases of one layer, by the aliases each one's type names.
struct Aliases<'a> {
    aliases: &'a BTreeMap<AliasId, Aliased>,
    symbols: &'a Symbols,
}

impl Graph for Aliases<'_> {
    type Node = AliasId;

    fn next(&self, node: AliasId) -> impl Iterator<Item = (AliasId, Span)> {
        todo!()
    }
}

impl Cycles for Aliases<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[AliasId]) -> CitedText<Cited> {
        todo!()
    }
}

/// The records or the interfaces of one layer as written, by what each
/// takes from.
struct TakesFrom<'a, H: LaidOut> {
    written: &'a BTreeMap<H, Written<H::Member>>,
    layouts: &'a Layouts,
    symbols: &'a Symbols,
}

impl<H: LaidOut> Graph for TakesFrom<'_, H> {
    type Node = H;

    fn next(&self, node: H) -> impl Iterator<Item = (H, Span)> {
        todo!()
    }
}

impl<H: LaidOut> Cycles for TakesFrom<'_, H> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[H]) -> CitedText<Cited> {
        todo!()
    }
}

/// The subsets of one enum, by the subsets each is written with.
struct Subsetted<'a> {
    named: &'a BTreeMap<SubsetId, (Vec<StateName>, Span)>,
    symbols: &'a Symbols,
}

impl Subsetted<'_> {
    /// What `subset` is written with.
    fn written(&self, subset: SubsetId) -> &[StateName] {
        todo!()
    }
}

impl Graph for Subsetted<'_> {
    type Node = SubsetId;

    fn next(&self, node: SubsetId) -> impl Iterator<Item = (SubsetId, Span)> {
        todo!()
    }
}

impl Cycles for Subsetted<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[SubsetId]) -> CitedText<Cited> {
        todo!()
    }
}

impl Layouts {
    /// Lays out every holder of `written`, each after those it takes from.
    /// A take on a cycle is not laid in: its holder's rest is the cycle's
    /// error, which stands once, in the layout the cycle is found from.
    pub(crate) fn lay<H: Layable>(
        &mut self,
        written: &BTreeMap<H, Written<H::Member>>,
        symbols: &Symbols,
    ) {
        todo!()
    }

    fn lay_one<H: Layable>(
        &mut self,
        holder: H,
        written: &BTreeMap<H, Written<H::Member>>,
        symbols: &Symbols,
        cyclic: &mut Cyclic<H>,
    ) {
        todo!()
    }

    /// The layout of `holder`, written as `slots`, which ends in `etc`
    /// where `open`: each own member where it is written, and the members
    /// of each holder of the kind `F` it takes from, in the place of the
    /// spread or include. `ready` lays a holder taken from before it is
    /// read, or says why a take on a cycle is not laid in.
    fn lay_slots<F: Layable, H: Group + From<F>>(
        &mut self,
        holder: H,
        (slots, open): (&[ItemSlot<F::Member>], bool),
        faults: Vec<Reported>,
        written: &BTreeMap<F, Written<F::Member>>,
        symbols: &Symbols,
        mut ready: impl FnMut(&mut Layouts, F) -> Result<(), Option<Reported>>,
    ) -> Layout<F::Member, H> {
        todo!()
    }

    /// Lays into `laid`, the layout of the holder `holder`, what the
    /// holder `from` has, where the spread or include `by` stands.
    fn take_laid<F: Layable, H: Copy + From<F>>(
        &self,
        laid: &mut Layout<F::Member, H>,
        holder: Sym,
        from: F,
        by: &TakenAt,
        written: &BTreeMap<F, Written<F::Member>>,
        symbols: &Symbols,
    ) {
        todo!()
    }
}

/// The holders on a cycle of takes, each with the cycle's error, and the
/// error each cycle stands as, by the holder it is found from.
struct Cyclic<H> {
    on: BTreeMap<H, Reported>,
    faults: BTreeMap<H, Reported>,
}

impl<H: LaidOut> Cyclic<H> {
    /// Whether `holder` taking from `from` is on a cycle: `from` takes
    /// from `holder` in turn.
    fn closes(
        &self,
        holder: H,
        from: H,
        written: &BTreeMap<H, Written<H::Member>>,
        layouts: &Layouts,
        symbols: &Symbols,
    ) -> bool {
        todo!()
    }
}

impl Layouts {
    /// Lays out what each variant of `written` carries, after the records
    /// its spreads name, which `records` wrote and `lay` laid.
    pub(crate) fn lay_variants(
        &mut self,
        written: &BTreeMap<VariantId, Written<FieldId>>,
        records: &BTreeMap<RecordId, Written<FieldId>>,
        symbols: &Symbols,
    ) {
        todo!()
    }

    /// Lays out the subsets of the enum `of`, each with the variants it
    /// holds in the order written, where `named` gives what each subset
    /// is written with. An enum whose own line did not read is that
    /// line's error.
    pub(crate) fn lay_enum(
        &mut self,
        of: EnumId,
        head: Result<(), Reported>,
        named: &BTreeMap<SubsetId, (Vec<StateName>, Span)>,
        symbols: &Symbols,
    ) {
        todo!()
    }
}

/// The member of `of`, laid out as `found`, that `pick` finds: missed as
/// no member of it, or as broken where not all of its members are known.
/// Never left for later.
fn laid_member<'s, M, H>(
    of: Sym,
    found: Option<&'s Result<Layout<M, H>, Reported>>,
    pick: impl FnOnce(&'s Layout<M, H>) -> Option<&'s LayoutMember<M, H>>,
) -> Resolution<&'s LayoutMember<M, H>> {
    todo!()
}

/// A spread or an include as written: what its path names, the node
/// written after `...`, and where that is.
struct TakenAt {
    named: Sym,
    node: NodeRef,
    at: Span,
}

impl<M: SymView, H: Copy> Layout<M, H> {
    /// Lays in what `taken` has, the layout of the holder `from`, where the
    /// spread `by` of the holder `holder` stands.
    fn take_from<F: Copy>(
        &mut self,
        holder: Sym,
        from: F,
        taken: &Layout<M, F>,
        by: &TakenAt,
        symbols: &Symbols,
    ) where
        H: From<F>,
    {
        todo!()
    }

    fn fault(&mut self, code: ErrorCode, at: Span, what: CitedText<Cited>) {
        todo!()
    }

    /// Adds `member`, which `home` declares. One of a name it has already
    /// is an error that names both homes.
    fn add(&mut self, member: M, home: Taken<H>, at: Span, symbols: &Symbols) {
        todo!()
    }
}
