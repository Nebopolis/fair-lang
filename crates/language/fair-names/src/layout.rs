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
        self.through.is_empty()
    }

    /// The spread or include of the holder laid out that names it
    /// directly, none where it is the holder itself or is taken through
    /// another.
    pub fn direct(&self) -> Option<NodeRef> {
        match self.through[..] {
            [spread] => Some(spread),
            _ => None,
        }
    }
}

impl<H: Copy> Taken<H> {
    /// The same holder as the holder `T` the layout is of reaches it.
    fn into_home<T: From<H>>(self) -> Taken<T> {
        Taken {
            holder: T::from(self.holder),
            through: self.through,
        }
    }

    /// The same holder, reached first through the spread `node`.
    fn after(&self, node: NodeRef) -> Taken<H> {
        let mut through = vec![node];
        through.extend(self.through.iter().copied());
        Taken {
            holder: self.holder,
            through,
        }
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
        self.home.is_own()
    }

    /// The spread or include it was taken by, in the holder laid out, and
    /// then each one it was taken by on the way; none where it is the
    /// holder's own.
    #[must_use]
    pub fn through(&self) -> &[NodeRef] {
        &self.home.through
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
        &self.members
    }

    /// Whether it may have a member: it states one, or not all it takes from is known.
    #[must_use]
    pub const fn may_have_member(&self) -> bool {
        !self.members.is_empty() || matches!(self.rest, LayoutRest::Unknown(_))
    }

    /// Whether the layout carries `etc` (open fields).
    #[must_use]
    pub const fn is_open(&self) -> bool {
        matches!(self.rest, LayoutRest::Open)
    }

    /// Each holder it takes from, directly or through another, in the
    /// order the spreads are written, each before what it takes from.
    #[must_use]
    pub fn takes(&self) -> &[Taken<H>] {
        &self.takes
    }

    /// Each holder its own spreads or includes name, in the order written.
    pub fn spreads(&self) -> impl Iterator<Item = &H> {
        (self.takes.iter())
            .filter(|taken| taken.direct().is_some())
            .map(|taken| &taken.holder)
    }
}

impl<M: SymView, H: Eq> Layout<M, H> {
    /// The member `of`, where it is one.
    #[must_use]
    pub fn member(&self, of: M) -> Option<&LayoutMember<M, H>> {
        self.members.iter().find(|one| one.member == of)
    }

    /// The member by the name `name`, where it has one.
    fn named(&self, name: &Name) -> Option<&LayoutMember<M, H>> {
        self.by_name
            .get(name)
            .and_then(|member| self.member(*member))
    }

    /// Each way it takes from `holder`, directly or through another.
    pub fn taken(&self, holder: H) -> impl Iterator<Item = &Taken<H>> {
        self.takes
            .iter()
            .filter(move |taken| taken.holder == holder)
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
        self.subsets.get(&subset).map(Vec::as_slice)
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
        match self {
            Unlaid::Broken(why) => why,
            Unlaid::Missing(_) => missing(),
        }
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
    /// A spread or an include: its type, the node written after `...`,
    /// and where that is.
    Takes(Result<TakenType, Reported>, NodeRef, Span),
}

/// The type a spread or an include takes from.
#[derive(Clone, Debug)]
pub(crate) struct TakenType {
    /// What its path names.
    pub(crate) head: Sym,
    /// Each declaration that stands in it: the head and those its type
    /// arguments name, with what each alias and each default there names.
    pub(crate) within: Vec<Sym>,
}

impl<M> ItemSlot<M> {
    /// A member of its own, written at `at`.
    pub(crate) const fn own(member: M, at: Span) -> ItemSlot<M> {
        ItemSlot(SlotKind::Own(member, at))
    }

    /// A spread or an include of the type `taken`, written at `node`,
    /// which is at `at`.
    pub(crate) const fn takes(
        taken: Result<TakenType, Reported>,
        node: NodeRef,
        at: Span,
    ) -> ItemSlot<M> {
        ItemSlot(SlotKind::Takes(taken, node, at))
    }
}

/// A holder as written: its items in order, and whether it ends in `etc`.
/// One whose own line did not read is that line's error.
pub(crate) type Written<M> = Result<(Vec<ItemSlot<M>>, bool), Reported>;

/// What an alias's type names, or the default of a type parameter, which it
/// is an alias of, and where the alias or the type parameter is declared.
#[derive(Clone, Debug, Diagnosed)]
struct Aliased {
    /// What it names where its type is one path, none where it is another
    /// type, or why that is not known: the path did not resolve, or the
    /// alias is on a cycle.
    names: Result<Option<Sym>, Reported>,
    /// Each declaration its type names, and each type parameter that takes
    /// its default there.
    within: Vec<Sym>,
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
        layouts
            .0
            .layers()
            .find_map(|layer| layer.fields.get(&holder))
    }
}

impl Layable for RecordId {
    const EMPTY: Option<&'static str> = Some(
        "states no field, and a record of no field taken by another is a capability: declare \
         an interface, and provide it",
    );

    fn kept(layouts: &Layouts, holder: RecordId) -> bool {
        layouts.0.own().fields.contains_key(&holder)
    }

    fn keep(
        layouts: &mut Layouts,
        holder: RecordId,
        laid: Result<Layout<FieldId, RecordId>, Reported>,
    ) {
        layouts.0.own_mut().fields.insert(holder, laid);
    }
}

impl LaidOut for InterfaceId {
    type Member = OpId;

    fn found(
        layouts: &Layouts,
        holder: InterfaceId,
    ) -> Option<&Result<Layout<OpId, InterfaceId>, Reported>> {
        layouts.0.layers().find_map(|layer| layer.ops.get(&holder))
    }
}

impl Layable for InterfaceId {
    const EMPTY: Option<&'static str> = None;

    fn kept(layouts: &Layouts, holder: InterfaceId) -> bool {
        layouts.0.own().ops.contains_key(&holder)
    }

    fn keep(
        layouts: &mut Layouts,
        holder: InterfaceId,
        laid: Result<Layout<OpId, InterfaceId>, Reported>,
    ) {
        layouts.0.own_mut().ops.insert(holder, laid);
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
    /// Each alias, and each type parameter with a default.
    aliases: BTreeMap<Sym, Aliased>,
    /// Fields that declare a default value.
    defaults: BTreeSet<FieldId>,
}

impl NoIds for LayoutTable {}

impl Layouts {
    /// Records the fields of this layer that declare a default value.
    pub(crate) fn set_defaults(&mut self, defaults: BTreeSet<FieldId>) {
        self.0.own_mut().defaults = defaults;
    }

    /// Whether `field` declares a default value.
    #[must_use]
    pub fn has_default(&self, field: FieldId) -> bool {
        self.0.layers().any(|layer| layer.defaults.contains(&field))
    }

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
        let laid = RecordId::found(self, record)?.as_ref();
        Some(laid.map(|laid| laid.members().iter().map(|one| one.member)))
    }

    /// The layout of what `variant` carries, none where it has none.
    ///
    /// # Errors
    /// The variant's own line did not read, with that error.
    #[must_use]
    pub fn payload(&self, variant: VariantId) -> Option<Result<&Payload, &Reported>> {
        self.laid_payload(variant).map(Result::as_ref)
    }

    /// What `variant` carries, as laid, none where it has no layout.
    fn laid_payload(&self, variant: VariantId) -> Option<&Result<Payload, Reported>> {
        self.0
            .layers()
            .find_map(|layer| layer.payloads.get(&variant))
    }

    /// The field `variant` carries by the name `name`, written or taken
    /// through a spread.
    #[must_use]
    pub fn payload_field(&self, variant: VariantId, name: &Name) -> Option<FieldId> {
        let laid = self.payload(variant)?.ok()?;
        laid.named(name).map(|one| one.member)
    }

    /// Whether the variant `variant` carries a field, written or taken
    /// through a spread. One whose layout is an error carries them.
    #[must_use]
    pub fn carries(&self, variant: VariantId) -> bool {
        match self.payload(variant) {
            Some(Ok(laid)) => !laid.members().is_empty(),
            Some(Err(_)) => true,
            None => false,
        }
    }

    /// Whether any variant of the enum `of` carries a field.
    #[must_use]
    pub fn carries_any(&self, symbols: &Symbols, of: EnumId) -> bool {
        (symbols.variants(of).iter()).any(|variant| self.carries(*variant))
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
        let laid = self.payload(variant)?;
        Some(laid.map(|laid| laid.members().iter().map(|one| one.member)))
    }

    /// Whether the record `holder`, or a variant of the enum `holder`, lays
    /// out `field`, written or taken through a spread.
    #[must_use]
    pub fn lays_out(&self, symbols: &Symbols, holder: Sym, field: FieldId) -> bool {
        if let Some(record) = RecordId::of(holder) {
            let fields = self.fields_of(record).and_then(Result::ok);
            return fields.is_some_and(|mut each| each.any(|one| one == field));
        }
        EnumId::of(holder).is_some_and(|of| {
            (symbols.variants(of).iter()).any(|variant| {
                let fields = self.payload_fields(*variant).and_then(Result::ok);
                fields.is_some_and(|mut each| each.any(|one| one == field))
            })
        })
    }

    /// Whether the record `of` takes its fields from `to`, directly or
    /// through another.
    #[must_use]
    pub fn takes(&self, of: RecordId, to: RecordId) -> bool {
        matches!(RecordId::found(self, of), Some(Ok(laid)) if laid.taken(to).next().is_some())
    }

    /// The subsets of `of`, or the error of its own line, which did not read.
    #[must_use]
    pub(crate) fn subsets(&self, of: EnumId) -> Option<&Result<Subsets, Reported>> {
        self.0.layers().find_map(|layer| layer.enums.get(&of))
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
        let of = symbols.owner(subset);
        match self.subsets(of) {
            Some(Ok(laid)) => laid.subset(subset).map(|held| (of, held)),
            Some(Err(why)) => return Err(Unlaid::Broken(why.clone())),
            None => None,
        }
        .ok_or(Unlaid::Missing(of))
    }

    /// What the alias, or the type parameter with a default, `alias` names,
    /// where its type is one path, with or without type arguments, and none
    /// where it is another type.
    ///
    /// # Errors
    /// The path did not resolve, or the alias names itself through
    /// others. The error is that fault's.
    pub fn alias(&self, alias: Sym) -> Result<Option<Sym>, &Reported> {
        let aliased = self.0.layers().find_map(|layer| layer.aliases.get(&alias));
        aliased.map_or(Ok(None), |aliased| aliased.names.as_ref().copied())
    }

    /// The declaration `of` is, or names through aliases: `of` itself
    /// where it is no alias, and the last alias on the way where that
    /// one's type is no path. The way ends: each alias on a cycle names
    /// the cycle's error.
    ///
    /// # Errors
    /// An alias on the way did not resolve, or names itself.
    pub fn named(&self, of: Sym) -> Result<Sym, Reported> {
        let mut at = of;
        while AliasId::of(at).is_some() {
            match self.alias(at) {
                Ok(Some(next)) => at = next,
                Ok(None) => break,
                Err(why) => return Err(why.clone()),
            }
        }
        Ok(at)
    }

    /// The aliases `own` of the own layer, each after every alias its
    /// type names, itself or by a default, except one that names it back on
    /// a cycle.
    #[must_use]
    pub fn alias_order(&self, symbols: &Symbols, own: Vec<AliasId>) -> Vec<AliasId> {
        let aliases = &self.0.own().aliases;
        let graph = Aliases { aliases, symbols };
        let named = graph.after_named(own.into_iter().map(AliasId::symbol));
        named.into_iter().filter_map(AliasId::of).collect()
    }

    /// `named`, and what each alias and each default among them names in turn.
    pub(crate) fn named_through(&self, mut named: Vec<Sym>) -> Vec<Sym> {
        let aliases = &self.0.own().aliases;
        let mut at = 0;
        while let Some(one) = named.get(at) {
            at += 1;
            for next in aliases.get(one).into_iter().flat_map(|one| &one.within) {
                if !named.contains(next) {
                    named.push(*next);
                }
            }
        }
        named
    }

    /// The field `name` of the variant `variant`, written or taken through a
    /// spread: missed as no member of it, or as broken where not all of its
    /// fields are known.
    #[must_use]
    pub fn payload_member(&self, variant: VariantId, name: &Name) -> Resolution<FieldId> {
        let laid = self.laid_payload(variant);
        laid_member(variant.symbol(), laid, |laid| laid.named(name)).map(|laid| laid.member)
    }

    /// The member `name` of the record `holder`.
    #[must_use]
    pub fn field(&self, holder: RecordId, name: &Name) -> Resolution<FieldId> {
        self.member(holder, |laid| laid.named(name))
            .map(|laid| laid.member)
    }

    /// The member `key` of the record `holder`, with the record whose
    /// own line writes it.
    #[must_use]
    pub fn laid_field(
        &self,
        holder: RecordId,
        key: MemberKey<'_>,
    ) -> Resolution<&LayoutMember<FieldId, RecordId>> {
        self.member(holder, |laid| key.laid(laid))
    }

    /// The member `name` of the interface `holder`.
    #[must_use]
    pub fn op(&self, holder: InterfaceId, name: &Name) -> Resolution<OpId> {
        self.member(holder, |laid| laid.named(name))
            .map(|laid| laid.member)
    }

    /// The member of `holder` that `pick` finds in its layout: missed as
    /// no member of it, or as broken where not all of its members are
    /// known. Never left for later.
    fn member<'s, H: LaidOut>(
        &'s self,
        holder: H,
        pick: impl FnOnce(&'s Layout<H::Member, H>) -> Option<&'s LayoutMember<H::Member, H>>,
    ) -> Resolution<&'s LayoutMember<H::Member, H>> {
        laid_member(holder.symbol(), H::found(self, holder), pick)
    }

    /// Says the alias, or the type parameter with a default, `alias`, declared
    /// at `at`, names `names` where its type is one path, and that `within` is
    /// each declaration and each default its type names.
    pub(crate) fn set_alias(
        &mut self,
        alias: Sym,
        names: Result<Option<Sym>, Reported>,
        within: Vec<Sym>,
        at: Span,
    ) {
        let own = &mut self.0.own_mut().aliases;
        own.insert(alias, Aliased { names, within, at });
    }

    /// Finds each cycle of the own layer's aliases, once, and makes its
    /// one error what every alias on it names.
    pub(crate) fn alias_cycles(&mut self, symbols: &Symbols) {
        self.0.own_mut().alias_cycles(symbols);
    }
}

impl LayoutTable {
    fn alias_cycles(&mut self, symbols: &Symbols) {
        let aliases = Aliases {
            aliases: &self.aliases,
            symbols,
        };
        let cycles = aliases.cycles(self.aliases.keys().copied());
        for (cycle, why) in cycles {
            for alias in cycle {
                if let Some(aliased) = self.aliases.get_mut(&alias) {
                    aliased.names = Err(why.clone());
                }
            }
        }
    }
}

/// The aliases and the defaults of one layer, by what each one's type names.
struct Aliases<'a> {
    aliases: &'a BTreeMap<Sym, Aliased>,
    symbols: &'a Symbols,
}

impl Graph for Aliases<'_> {
    type Node = Sym;

    fn next(&self, node: Sym) -> impl Iterator<Item = (Sym, Span)> {
        let aliased = self.aliases.get(&node).into_iter();
        aliased.flat_map(|aliased| aliased.within.iter().map(|next| (*next, aliased.at)))
    }
}

impl Cycles for Aliases<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[Sym]) -> CitedText<Cited> {
        CitedText::new()
            .text("the types name each other: ")
            .then(&said(cycle, self.symbols))
    }
}

/// The records and the interfaces of one layer as written, by what stands
/// in the types each takes from.
struct TakesFrom<'a> {
    records: &'a BTreeMap<RecordId, Written<FieldId>>,
    interfaces: &'a BTreeMap<InterfaceId, Written<OpId>>,
    layouts: &'a Layouts,
    symbols: &'a Symbols,
}

impl<'a> TakesFrom<'a> {
    /// Each spread or include of `holder`, a record or an interface: its
    /// node, where it is, and what stands in its type.
    fn takes(&self, holder: Sym) -> impl Iterator<Item = (NodeRef, Span, &'a [Sym])> {
        (self.takes_in(self.records, holder)).chain(self.takes_in(self.interfaces, holder))
    }

    fn takes_in<H: LaidOut>(
        &self,
        written: &'a BTreeMap<H, Written<H::Member>>,
        holder: Sym,
    ) -> impl Iterator<Item = (NodeRef, Span, &'a [Sym])> {
        let written = H::of(holder).and_then(|holder| written.get(&holder));
        let slots = written.into_iter().flatten().flat_map(|(slots, _)| slots);
        slots.filter_map(|slot| match &slot.0 {
            SlotKind::Takes(Ok(taken), node, at) => {
                H::of(self.layouts.named(taken.head).ok()?)?;
                Some((*node, *at, taken.within.as_slice()))
            }
            SlotKind::Takes(Err(_), ..) | SlotKind::Own(..) => None,
        })
    }
}

impl Graph for TakesFrom<'_> {
    type Node = Sym;

    fn next(&self, node: Sym) -> impl Iterator<Item = (Sym, Span)> {
        let takes = self.takes(node);
        takes.flat_map(|(_, at, within)| within.iter().map(move |next| (*next, at)))
    }
}

impl Cycles for TakesFrom<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[Sym]) -> CitedText<Cited> {
        CitedText::new()
            .text("each takes from the next, or from a type that names it: ")
            .then(&said(cycle, self.symbols))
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
        self.named.get(&subset).map_or(&[], |(names, _)| names)
    }
}

impl Graph for Subsetted<'_> {
    type Node = SubsetId;

    fn next(&self, node: SubsetId) -> impl Iterator<Item = (SubsetId, Span)> {
        let names = self.named.get(&node).into_iter();
        names.flat_map(|(names, at)| {
            let subsets = names.iter().filter_map(|name| name.subset());
            subsets.map(|subset| (subset, *at))
        })
    }
}

impl Cycles for Subsetted<'_> {
    const CODE: ErrorCode = error_code!(NamesCode::Cycle);

    fn says(&self, cycle: &[SubsetId]) -> CitedText<Cited> {
        let mut out = CitedText::new().text("the subset ");
        if let Some(subset) = cycle.first() {
            out = out.cite(self.symbols.path(subset.symbol()));
        }
        out.text(" holds itself")
    }
}

impl Layouts {
    /// Lays out every record and every interface, each after those it
    /// takes from. A take on a cycle is not laid in: its holder's rest is
    /// the cycle's error, which stands once, in the layout the cycle is
    /// found from.
    pub(crate) fn lay(
        &mut self,
        records: &BTreeMap<RecordId, Written<FieldId>>,
        interfaces: &BTreeMap<InterfaceId, Written<OpId>>,
        symbols: &Symbols,
    ) {
        let cyclic = Cyclic::of(&TakesFrom {
            records,
            interfaces,
            layouts: self,
            symbols,
        });
        for record in records.keys() {
            self.lay_one(*record, records, symbols, &cyclic);
        }
        for interface in interfaces.keys() {
            self.lay_one(*interface, interfaces, symbols, &cyclic);
        }
    }

    fn lay_one<H: Layable>(
        &mut self,
        holder: H,
        written: &BTreeMap<H, Written<H::Member>>,
        symbols: &Symbols,
        cyclic: &Cyclic,
    ) {
        let Some(own) = written.get(&holder).filter(|_| !H::kept(self, holder)) else {
            return;
        };
        let (slots, open) = match own {
            Ok(own) => own,
            Err(why) => {
                H::keep(self, holder, Err(why.clone()));
                return;
            }
        };
        let fault = cyclic.faults.get(&holder.symbol());
        let faults = fault.cloned().into_iter().collect();
        let written_slots = (slots.as_slice(), *open);
        let laid = self.lay_slots(
            holder,
            written_slots,
            faults,
            written,
            symbols,
            |layouts, from, node| {
                if let Some(why) = cyclic.takes.get(&node) {
                    return Err(why.clone());
                }
                layouts.lay_one(from, written, symbols, cyclic);
                Ok(())
            },
        );
        H::keep(self, holder, Ok(laid));
    }

    /// The layout of `holder`, written as `slots`, which ends in `etc`
    /// where `open`: each own member where it is written, and the members
    /// of each holder of the kind `F` it takes from, in the place of the
    /// spread or include. `ready` lays a holder taken from, by the spread
    /// or include given, before it is read, or says why a take on a cycle
    /// is not laid in.
    fn lay_slots<F: Layable, H: Group + From<F>>(
        &mut self,
        holder: H,
        (slots, open): (&[ItemSlot<F::Member>], bool),
        faults: Vec<Reported>,
        written: &BTreeMap<F, Written<F::Member>>,
        symbols: &Symbols,
        mut ready: impl FnMut(&mut Layouts, F, NodeRef) -> Result<(), Reported>,
    ) -> Layout<F::Member, H> {
        let holder_sym = holder.symbol();
        let mut laid = Layout {
            members: Vec::new(),
            by_name: BTreeMap::new(),
            rest: if open {
                LayoutRest::Open
            } else {
                LayoutRest::Closed
            },
            takes: Vec::new(),
            faults,
        };
        for slot in slots {
            match &slot.0 {
                SlotKind::Own(member, at) => {
                    let home = Taken {
                        holder,
                        through: Vec::new(),
                    };
                    laid.add(*member, home, *at, symbols);
                }
                SlotKind::Takes(Err(why), ..) => laid.rest = LayoutRest::Unknown(why.clone()),
                SlotKind::Takes(Ok(taken), node, at) => {
                    let named = taken.head;
                    let from = (self.named(named))
                        .and_then(|from| symbols.sound(from).map_err(Clone::clone));
                    match from.map(|from| Only::<F>::default().take(from)) {
                        Err(why) => laid.rest = LayoutRest::Unknown(why),
                        Ok(Ok(from)) => {
                            if let Err(why) = ready(self, from, *node) {
                                laid.rest = LayoutRest::Unknown(why);
                            } else {
                                let by = TakenAt {
                                    named,
                                    node: *node,
                                    at: *at,
                                };
                                self.take_laid(&mut laid, holder_sym, from, &by, written, symbols);
                            }
                        }
                        Ok(Err(miss)) => {
                            let name = symbols.get(named).name().as_str();
                            laid.fault(miss.code(), *at, miss.says(name, symbols));
                        }
                    }
                }
            }
        }
        laid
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
        let states_none = matches!(written.get(&from), Some(Ok((slots, _))) if slots.is_empty());
        if let Some(says) = F::EMPTY.filter(|_| states_none) {
            let what = CitedText::new()
                .cite(symbols.path(by.named))
                .text(" ")
                .text(says);
            let code = error_code!(NamesCode::Interface);
            laid.faults.push(Reported::new(code, by.at, what.into()));
        }
        match F::found(self, from) {
            Some(Ok(taken)) => laid.take_from(holder, from, taken, by, symbols),
            Some(Err(why)) => laid.rest = LayoutRest::Unknown(why.clone()),
            None => {}
        }
    }
}

/// The spreads and includes on a cycle of takes, each with the cycle's
/// error, and the error each cycle stands as, by the holder it is found
/// from.
struct Cyclic {
    takes: BTreeMap<NodeRef, Reported>,
    faults: BTreeMap<Sym, Reported>,
}

impl Cyclic {
    /// The cycles of `graph`. A take is on one where what stands in its
    /// type takes from its holder in turn.
    fn of(graph: &TakesFrom) -> Cyclic {
        let mut cyclic = Cyclic {
            takes: BTreeMap::new(),
            faults: BTreeMap::new(),
        };
        let records = graph.records.keys().map(|record| record.symbol());
        let interfaces = (graph.interfaces.keys()).map(|interface| interface.symbol());
        for (cycle, why) in graph.cycles(records.chain(interfaces)) {
            for holder in &cycle {
                for (node, _, within) in graph.takes(*holder) {
                    if (within.iter()).any(|one| graph.reach(*one).contains(holder)) {
                        cyclic.takes.entry(node).or_insert_with(|| why.clone());
                    }
                }
            }
            if let Some(first) = cycle.first() {
                cyclic.faults.insert(*first, why);
            }
        }
        cyclic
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
        for (variant, own) in written {
            let laid = match own {
                // Every record is laid before a variant takes from it.
                Ok((slots, open)) => Ok(self.lay_slots(
                    FieldOwner::Variant(*variant),
                    (slots.as_slice(), *open),
                    Vec::new(),
                    records,
                    symbols,
                    |_, _, _| Ok(()),
                )),
                Err(why) => Err(why.clone()),
            };
            self.0.own_mut().payloads.insert(*variant, laid);
        }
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
        if let Err(why) = head {
            self.0.own_mut().enums.insert(of, Err(why));
            return;
        }
        let all = symbols.variants(of);
        let mut laid = Subsets::default();
        let graph = Subsetted { named, symbols };
        for subset in named.keys() {
            let reached = graph.reach(*subset).into_iter();
            let each = reached.flat_map(|subset| graph.written(subset));
            let variants = each.filter_map(|state| state.variant());
            let variants: BTreeSet<VariantId> = variants.collect();
            let mut holds: Vec<VariantId> = variants.into_iter().collect();
            holds.sort_by_key(|held| all.iter().position(|variant| variant == held));
            laid.faults.extend(graph.cycle(*subset).map(|(_, why)| why));
            laid.subsets.insert(*subset, holds);
        }
        self.0.own_mut().enums.insert(of, Ok(laid));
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
    let unknown = |why: &Reported| Resolution::Missed(Miss::Broken(why.clone()));
    let missing = || Resolution::Missed(Miss::NoMember { of });
    match found {
        None => missing(),
        Some(Err(why)) => unknown(why),
        Some(Ok(layout)) => match (pick(layout), &layout.rest) {
            (Some(found), _) => Resolution::Is(found),
            (None, LayoutRest::Unknown(why)) => unknown(why),
            (None, LayoutRest::Closed | LayoutRest::Open) => missing(),
        },
    }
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
        let holder_module = symbols.module_of(holder);
        if taken
            .members
            .iter()
            .any(|m| !symbols.exported_to(m.member.symbol(), holder_module))
        {
            let what = CitedText::new()
                .cite(symbols.path(by.named))
                .text(" has private fields and cannot be spread outside its folder");
            self.fault(error_code!(NamesCode::Private), by.at, what);
        }
        self.takes.push(Taken {
            holder: H::from(from),
            through: vec![by.node],
        });
        let further = taken.takes.iter().map(|on| on.after(by.node).into_home());
        self.takes.extend(further);
        for member in &taken.members {
            let home = member.home.after(by.node).into_home();
            self.add(member.member, home, by.at, symbols);
        }
        match (&taken.rest, &self.rest) {
            (LayoutRest::Closed, _) | (LayoutRest::Open, LayoutRest::Unknown(_)) => {}
            (rest @ (LayoutRest::Open | LayoutRest::Unknown(_)), _) => self.rest = rest.clone(),
        }
    }

    fn fault(&mut self, code: ErrorCode, at: Span, what: CitedText<Cited>) {
        let why = Reported::new(code, at, what.into());
        self.faults.push(why.clone());
        self.rest = LayoutRest::Unknown(why);
    }

    /// Adds `member`, which `home` declares. One of a name it has already
    /// is an error that names both homes.
    fn add(&mut self, member: M, home: Taken<H>, at: Span, symbols: &Symbols) {
        let name = symbols.get(member).name();
        match self.by_name.get(name) {
            Some(first) if *first == member => {}
            Some(first) => {
                let what = CitedText::new()
                    .text("`")
                    .text(name.as_str())
                    .text("` is given twice: by ")
                    .cite(symbols.path(*first))
                    .text(" and by ")
                    .cite(symbols.path(member));
                self.faults.push(Reported::new(
                    error_code!(NamesCode::Twice),
                    at,
                    what.into(),
                ));
            }
            None => {
                self.by_name.insert(name.clone(), member);
                self.members.push(LayoutMember { member, home });
            }
        }
    }
}
