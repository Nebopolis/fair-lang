//! Types, interned: a type is its id, and two ids are one type exactly
//! when they are equal. Only this crate makes one, through constructors
//! that give each type its one form: a sum is flat with each arm once and
//! its optional lifted out, and an error takes the place of what holds it.

use std::collections::BTreeMap;
use std::convert::Infallible;

use fair_base::{Cited, CitedText, Name, Parts};
use fair_lang_base::{Arena, Carried, Diagnosed, MapAll, MapParts, MapVar, Reported, Table};
use fair_lang_derive::Layers;
use fair_syntax::{CollectionKind, NodeRef};

use crate::Signatures;
use crate::asks::{RefineId, TypeFrame};
use crate::num::{NumBase, Shared};
use crate::role::{RefRecords, TypeRole};
use crate::taken::{Arrived, Substitutes};
use fair_core_ids::{LayerEntries, Layered, MapStageId, Mints, Owns, StageId, StagePart};
use fair_names::language::{NodeKind, OwnEnum as _};
use fair_names::layout::{LaidOut, LayoutMember, Layouts};
use fair_names::marks::{NameRole, Role as _};
use fair_names::symbols::{
    AliasId, EnumId, FieldId, Group, InterfaceId, ProvisionId, RecordId, SubsetId, Sym, Symbols,
    TypeParamId, UnitId, VariantId,
};

pub mod kinds;

/// What stands where an inference variable would in a type that is kept:
/// nothing. A type of a declaration holds no variable, because none can
/// be made.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub enum NoVar {}

/// A type not yet known, inside the one declaration being elaborated.
/// Its arena is the elaborator's, so no kept table can hold one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub struct Infer(u32);

impl Infer {
    /// The variable numbered `index` of the declaration being elaborated.
    #[must_use]
    pub(crate) const fn new(index: u32) -> Infer {
        Infer(index)
    }
}

// What carries a type that cannot fail leaves no variable unsolved.
impl From<Infallible> for Infer {
    fn from(never: Infallible) -> Infer {
        match never {}
    }
}

/// What may stand for a variable in a type: nothing, or the elaborator's.
pub trait TyVar: Clone + Ord {
    /// A kept type as a type of `types`.
    fn lift(types: &Types<Self>, id: TyId) -> TyId<Self>;
}

impl TyVar for NoVar {
    fn lift(_: &Types<NoVar>, id: TyId) -> TyId {
        id
    }
}

impl TyVar for Infer {
    fn lift(types: &Types<Infer>, id: TyId) -> TyId<Infer> {
        let layer = types.0.holding(id);
        layer.base[id.id(TypeMint::TOKEN).index().wrapping_sub(layer.first)]
    }
}

/// The id of a type in the arena that interned it, minted only by [`Types`].
pub type TyId<V = NoVar> = StageId<Types<V>, TyForm<V>>;

/// Why a type under its refinements is not of the form asked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum NotForm<V = NoVar> {
    /// The type is an error.
    Broken(Reported),
    /// The type under its refinements, which is of another form.
    Other(TyId<V>),
}

/// What a `NAME` names.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, fair_lang_base::Leaf)]
pub enum NameTarget {
    /// Any node.
    Any,
    /// A declared value of one of these records, in the order of their
    /// ids, none of which takes its fields from another of them.
    Values(Box<[RecordId]>),
}

impl NameTarget {
    /// The records whose declared values it names; none where it names any node.
    #[must_use]
    pub(crate) fn records(&self) -> Option<&[RecordId]> {
        match self {
            NameTarget::Any => None,
            NameTarget::Values(records) => Some(records),
        }
    }
}

/// What a `TYPE` is.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum TypeOf<V = NoVar> {
    /// Any type.
    Any,
    /// This type.
    Is(TyId<V>),
}

impl<V> TypeOf<V> {
    /// The type it is; none where it is any type.
    #[must_use]
    pub(crate) fn ty(&self) -> Option<TyId<V>> {
        match self {
            TypeOf::Any => None,
            TypeOf::Is(ty) => Some(*ty),
        }
    }
}

/// The holes of a template.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum Holes<V = NoVar> {
    /// What the record that holds the template says, which Rust reads.
    Stated,
    /// The fields of this record.
    Of(TyId<V>),
}

impl<V> Holes<V> {
    /// The record whose fields are the holes; none where the holder states them.
    #[must_use]
    pub fn fields_of(&self) -> Option<TyId<V>> {
        match self {
            Holes::Stated => None,
            Holes::Of(of) => Some(*of),
        }
    }
}

/// A type of the design's own nodes: its values are names, checked by
/// resolution.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum RefTy<V = NoVar> {
    /// `NAME` and `NAME[K]`: a node by its name.
    Name(NameTarget),
    /// `KIND[K]`: a node of one of these kinds, in their order.
    Kind(Box<[NodeKind]>),
    /// `TYPE` and `TYPE[P]`: a type as a value.
    Type(TypeOf<V>),
    /// `member[f]`: a member of the record or enum the field `f` names.
    Member(FieldId),
    /// `template` and `template[R]`: a text with holes.
    Template(Holes<V>),
    /// `condition`: an expression its holder reads in its own scope.
    Condition,
    /// `check_code`: a check kind, or one code of it.
    Check,
}

/// What a value of a reference type is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefValue {
    /// A node: `NAME` or `KIND`.
    Node,
    /// A member by its path: `member`.
    Member,
    /// A type: `TYPE`.
    Type,
    /// A text: a template's.
    Text,
    /// A value no stage reads: a `condition`'s.
    Unread,
    /// A check kind or code: a `check_code`.
    Check,
}

impl<V> RefTy<V> {
    /// What a value of it is.
    #[must_use]
    pub const fn value(&self) -> RefValue {
        match self {
            RefTy::Name(_) | RefTy::Kind(_) => RefValue::Node,
            RefTy::Member(_) => RefValue::Member,
            RefTy::Type(_) => RefValue::Type,
            RefTy::Template(_) => RefValue::Text,
            RefTy::Condition => RefValue::Unread,
            RefTy::Check => RefValue::Check,
        }
    }

    /// Whether a name written where it is asked is resolved as the name of
    /// a node in scope: `NAME` or `KIND`. A `member` names a member of the
    /// record or enum its field names, which the name's own scope does not
    /// hold.
    pub(crate) const fn asks_a_name(&self) -> bool {
        match self {
            RefTy::Name(_) | RefTy::Kind(_) => true,
            RefTy::Type(_)
            | RefTy::Member(_)
            | RefTy::Template(_)
            | RefTy::Condition
            | RefTy::Check => false,
        }
    }
}

/// A type as its arena holds it. It answers nothing itself: a reader
/// holds a [`Ty`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Parts, MapParts)]
pub enum TyForm<V = NoVar> {
    /// A type std's core declares.
    Base(kinds::BaseOf),
    /// A number of a unit.
    Quantity(kinds::QuantityOf),
    /// An opaque type.
    Opaque(kinds::OpaqueTy),
    /// A record with a type for each of its parameters.
    Record(kinds::RecordOf<V>),
    /// An enum with a type for each of its parameters, or some of its variants.
    Enum(kinds::Enum<V>),
    /// A variant an op's result writes in place.
    Arm(kinds::ArmOf),
    /// The type of `none` alone.
    None(kinds::NoneOf),
    /// `T?`.
    Optional(kinds::Optional<V>),
    /// `list[T]` or `set[T]`.
    Listed(kinds::ListedOf<V>),
    /// `map[K, V]`.
    Map(kinds::Map<V>),
    /// `(A, B, ...)`: a fixed-arity tuple of two or more element types.
    Tuple(kinds::Tuple<V>),
    /// Two or more arms.
    Sum(kinds::Sum<V>),
    /// A type parameter where its declaration reads it.
    Param(kinds::Param),
    /// `(T where P)`.
    Refined(kinds::Refined<V>),
    /// A type of the design's own nodes.
    Ref(RefTy<V>),
    /// One interface or the meet of several.
    Met(kinds::Met<V>),
    /// A type not yet known.
    Var(kinds::Var<V>),
    /// No type: the error that says why is its own.
    Error(kinds::Error),
}

impl<V> Table for TyForm<V> {
    type Ids = Carried;
}

/// A part type of a later stage, which no type holds.
pub trait LaterPart {}

impl<V, P: LaterPart> StagePart<Types<V>, P> for TyForm<V> {
    fn part(_: TyId<V>, _: &mut dyn FnMut(P)) {}
}

impl<V> TyForm<V> {
    /// The one interface it is, with its arguments.
    pub(crate) fn as_interface(&self) -> Option<(InterfaceId, &[TyId<V>])> {
        let TyForm::Met(kinds::Met(arms)) = self else {
            return None;
        };
        let [(of, args)] = &arms[..] else {
            return None;
        };
        Some((*of, args))
    }

    /// Whether it is an interface or a meet of them.
    pub(crate) fn is_met(&self) -> bool {
        matches!(self, TyForm::Met(_))
    }

    /// Whether it is an error.
    pub(crate) fn is_error(&self) -> bool {
        matches!(self, TyForm::Error(_))
    }
}

/// Every type of std and of a design, each once. A design's table goes
/// on from std's: the ids of the two are one space, a type std holds is
/// the same type in the design, and no type of std is copied.
#[derive(Clone, Debug, Diagnosed, Layers)]
#[layers(on)]
pub struct Types<V = NoVar>(Layered<TypeTable<V>>);

/// Unconstructible capability token required to mint or unwrap type arena ids
/// in `fair-types`.
#[derive(Clone, Copy)]
pub struct TypeMint(());

impl TypeMint {
    const TOKEN: TypeMint = TypeMint(());
}

/// The types one layer interns.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct TypeTable<V = NoVar> {
    kinds: Arena<TyForm<V>>,
    index: BTreeMap<TyForm<V>, TyId<V>>,
    /// The place in the kept arena of the first kept type this layer
    /// lifts: the count the layers under it lift.
    first: usize,
    /// The id here of each kept type this layer lifts, in the order of
    /// their places in the kept arena.
    base: Vec<TyId<V>>,
    /// The declared std records for reference types, for printing.
    refs: Option<RefRecords>,
}

impl<V> Default for TypeTable<V> {
    fn default() -> Self {
        TypeTable {
            kinds: Arena::new(),
            index: BTreeMap::new(),
            first: 0,
            base: Vec::new(),
            refs: None,
        }
    }
}

impl<V> TypeTable<V> {
    /// The place of the first kept type no layer of these lifts.
    fn lifted(&self) -> usize {
        self.first.saturating_add(self.base.len())
    }
}

impl<V> LayerEntries for TypeTable<V> {
    fn after(below: &TypeTable<V>) -> TypeTable<V> {
        TypeTable {
            kinds: Arena::after(below.kinds.next()),
            first: below.lifted(),
            refs: below.refs,
            ..TypeTable::default()
        }
    }
}

impl<V> Owns<TyId<V>> for TypeTable<V> {
    fn holds(&self, id: TyId<V>) -> bool {
        self.kinds.holds(id.id(TypeMint::TOKEN))
    }
}

/// The open layer that lifts a kept type is the one whose places hold it.
impl Owns<TyId> for TypeTable<Infer> {
    fn holds(&self, id: TyId) -> bool {
        (self.first..self.lifted()).contains(&id.id(TypeMint::TOKEN).index())
    }
}

impl<V> Mints<TyForm<V>> for Types<V> {
    type Mint = TypeMint;
}

/// Carries a kept type into an open arena that holds every part of it.
struct Lifting<'b>(&'b Types<Infer>);

impl MapStageId<Types, TyForm> for Lifting<'_> {
    type ToC = Types<Infer>;
    type ToK = TyForm<Infer>;
    type Err = Infallible;

    fn id(&mut self, id: TyId) -> Result<TyId<Infer>, Infallible> {
        Ok(Infer::lift(self.0, id))
    }
}

impl MapVar<NoVar, Infer> for Lifting<'_> {
    type Err = Infallible;

    fn var(&mut self, var: &NoVar) -> Result<Infer, Infallible> {
        match *var {}
    }
}

/// Builds each part of a type again with what `leaf` says stands for a
/// type parameter or a variable.
struct Rebuilding<'t, 'l, V, L> {
    types: &'t mut Types<V>,
    leaf: &'l L,
}

impl<V: TyVar, L: TyLeaf<V>> MapStageId<Types<V>, TyForm<V>> for Rebuilding<'_, '_, V, L> {
    type ToC = Types<V>;
    type ToK = TyForm<V>;
    type Err = Infallible;

    fn id(&mut self, id: TyId<V>) -> Result<TyId<V>, Infallible> {
        Ok(self.types.rebuild_leaves(id, self.leaf))
    }
}

impl<V: TyVar, L> MapVar<V, V> for Rebuilding<'_, '_, V, L> {
    type Err = Infallible;

    fn var(&mut self, var: &V) -> Result<V, Infallible> {
        Ok(var.clone())
    }
}

impl<V: TyVar> Types<V> {
    /// The interface `to` at the arguments the interface `of`, at `args`,
    /// includes it at, through each include on the way, each read where
    /// `written` gives its type: none where `of` does not include `to` or
    /// an include on the way is not read.
    pub(crate) fn included(
        &mut self,
        (layouts, symbols): (&Layouts, &Symbols),
        written: impl Fn(NodeRef) -> Option<TyId>,
        (of, args): (InterfaceId, &[TyId<V>]),
        to: InterfaceId,
    ) -> Option<TyId<V>> {
        let Some(Ok(laid)) = LaidOut::found(layouts, of) else {
            return None;
        };
        let through = &laid.taken(to).next()?.through;
        let Arrived::Holder(frames) = self.reach(written, (of, args), through) else {
            return None;
        };
        let Ok(given) = self.given(symbols, &frames);
        Some(self.interface(frames.holder(), given))
    }
}

/// A builder makes each type it is asked.
impl<V: TyVar> Substitutes<V> for Types<V> {
    type Lacks = Infallible;

    fn table(&self) -> &Types<V> {
        self
    }

    fn substituted(
        &mut self,
        ty: TyId<V>,
        params: &[TypeParamId],
        args: &[TyId<V>],
    ) -> Result<TyId<V>, Infallible> {
        Ok(self.subst(ty, params, args))
    }
}

/// A finished table finds only the types it holds.
impl Substitutes<NoVar> for &Types {
    type Lacks = ();

    fn table(&self) -> &Types {
        self
    }

    fn substituted(&mut self, ty: TyId, params: &[TypeParamId], args: &[TyId]) -> Result<TyId, ()> {
        self.found_subst(ty, params, args).ok_or(())
    }
}

/// Finds each part of a type with parameters replaced, in a table that
/// is only read.
struct Finding<'t, 'p, V> {
    types: &'t Types<V>,
    params: &'p [TypeParamId],
    args: &'p [TyId<V>],
}

impl<V: TyVar> MapStageId<Types<V>, TyForm<V>> for Finding<'_, '_, V> {
    type ToC = Types<V>;
    type ToK = TyForm<V>;
    type Err = ();

    fn id(&mut self, id: TyId<V>) -> Result<TyId<V>, ()> {
        self.types.found_subst(id, self.params, self.args).ok_or(())
    }
}

impl<V: TyVar> MapVar<V, V> for Finding<'_, '_, V> {
    type Err = ();

    fn var(&mut self, var: &V) -> Result<V, ()> {
        Ok(var.clone())
    }
}

/// What stands for a type parameter or a variable where a type is built again.
pub(crate) trait TyLeaf<V: TyVar> {
    /// What stands for the parameter or variable met, where something does.
    fn leaf(&self, types: &mut Types<V>, leaf: Leaf<V>) -> Option<TyId<V>>;
}

/// What each variable stands for, where something solved it.
pub(crate) trait Solved<V: TyVar> {
    /// What the variable `var` stands for, where something solved it.
    fn solved(&self, types: &mut Types<V>, var: V) -> Option<TyId<V>>;
}

/// The leaves of a type solved by `Solved`: variables only.
struct Solving<'s, S>(&'s S);

impl<V: TyVar, S: Solved<V>> TyLeaf<V> for Solving<'_, S> {
    fn leaf(&self, types: &mut Types<V>, leaf: Leaf<V>) -> Option<TyId<V>> {
        match leaf {
            Leaf::Var(var) => self.0.solved(types, var),
            Leaf::Param(_) => None,
        }
    }
}

/// A leaf of a type that `rebuild` meets: a type parameter or a variable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Leaf<V> {
    /// A type parameter where its declaration reads it.
    Param(TypeParamId),
    /// A variable.
    Var(V),
}

impl Types<Infer> {
    /// Takes in every kept type of `kept`, and of the table it goes on
    /// from, that no layer of this arena lifts yet. Only the layers that
    /// hold such a type are read.
    pub(crate) fn catch_up(&mut self, kept: &Types) {
        let held = self.0.own().lifted();
        let newer = kept
            .0
            .layers()
            .take_while(|layer| layer.kinds.next() > held);
        let layers: Vec<&TypeTable> = newer.collect();
        for layer in layers.into_iter().rev() {
            for id in layer.kinds.ids_from(held) {
                let kind = self.lifted(layer.kinds.get(id));
                let made = self.intern(kind);
                self.0.own_mut().base.push(made);
            }
        }
    }

    /// The first error `id` is or holds.
    #[must_use]
    pub fn find_error(&self, id: TyId<Infer>) -> Option<&Reported> {
        let kind = self.kind(id);
        if let TyForm::Error(kinds::Error(why)) = kind {
            return Some(why);
        }
        let mut parts = kind.all_parts().into_iter();
        parts.find_map(|part| self.find_error(part))
    }

    /// The first variable the type `id` holds that `wanted` is true of.
    pub fn find_var(&self, id: TyId<Infer>, wanted: &dyn Fn(Infer) -> bool) -> Option<Infer> {
        let kind = self.kind(id);
        if let TyForm::Var(kinds::Var(var)) = kind {
            return Some(*var).filter(|var| wanted(*var));
        }
        let mut parts = kind.all_parts().into_iter();
        parts.find_map(|part| self.find_var(part, wanted))
    }

    /// The variables numbered from `first` on, one for each of `count`.
    pub(crate) fn vars(&mut self, first: u32, count: usize) -> Vec<TyId<Infer>> {
        let numbers = (first..).take(count);
        numbers.map(|index| self.var(Infer::new(index))).collect()
    }

    /// A kept type's kind as one of this arena. What it holds was
    /// interned before it, so each id is known.
    fn lifted(&self, kind: &TyForm) -> TyForm<Infer> {
        kind.map_parts(&mut Lifting(self))
    }

    /// The type that is the variable `var`.
    pub(crate) fn var(&mut self, var: Infer) -> TyId<Infer> {
        self.intern(TyForm::Var(kinds::Var(var)))
    }
}

impl<V: TyVar> Types<V> {
    /// Sets the declared std records for reference types so printing reads
    /// each record's declared name.
    pub(crate) fn set_refs(&mut self, refs: RefRecords) {
        self.0.own_mut().refs = Some(refs);
    }

    /// The declared name of the std record for `of`, read from `symbols`.
    fn ref_name<'s>(&self, of: &RefTy<V>, symbols: &'s Symbols) -> &'s str {
        if let Some(refs) = self.0.own().refs {
            let record = match of {
                RefTy::Name(_) => refs.name,
                RefTy::Kind(_) => refs.kind,
                RefTy::Type(_) => refs.ty,
                RefTy::Member(_) => refs.member,
                RefTy::Template(_) => refs.template,
                RefTy::Condition => refs.condition,
                RefTy::Check => refs.check,
            };
            return symbols.get(record.symbol()).name().as_str();
        }
        match of {
            RefTy::Name(_) => NameRole::Name.word(),
            RefTy::Kind(_) => NameRole::Kind.word(),
            RefTy::Type(_) => TypeRole::Type.word(),
            RefTy::Member(_) => NameRole::Member.word(),
            RefTy::Template(_) => TypeRole::Template.word(),
            RefTy::Condition => TypeRole::Condition.word(),
            RefTy::Check => TypeRole::Check.word(),
        }
    }

    /// What the type `id` is, of this table or of the one it goes on from.
    ///
    /// # Panics
    /// `id` came from the types of another design that held more.
    #[must_use]
    pub fn kind(&self, id: TyId<V>) -> &TyForm<V> {
        self.0.holding(id).kinds.get(id.id(TypeMint::TOKEN))
    }

    /// The type `id` names, read through its view.
    #[must_use]
    pub fn ty(&self, id: TyId<V>) -> Ty<'_, V> {
        Ty { types: self, id }
    }

    /// Every type of the layers this table keeps, in the order interned.
    /// A design's table gives the design's types, and not std's.
    pub(crate) fn ids(&self) -> impl Iterator<Item = TyId<V>> + use<V> {
        let kept: Vec<_> = self
            .0
            .kept()
            .map(|layer| StageId::arena_ids(TypeMint::TOKEN, &layer.kinds))
            .collect();
        kept.into_iter().rev().flatten()
    }

    /// The type under the refinements of `ty`.
    #[must_use]
    pub fn unrefined(&self, ty: TyId<V>) -> TyId<V> {
        let mut under = ty;
        while let TyForm::Refined(refined) = self.kind(under) {
            under = refined.of;
        }
        under
    }

    /// What the type under the refinements of `ty` is.
    #[must_use]
    pub(crate) fn bare(&self, ty: TyId<V>) -> &TyForm<V> {
        self.kind(self.unrefined(ty))
    }

    /// What `pick` takes of the type under the refinements of `ty`.
    ///
    /// # Errors
    /// The type is an error, or `pick` takes nothing of it.
    pub(crate) fn form<'t, T>(
        &'t self,
        ty: TyId<V>,
        pick: impl FnOnce(&'t TyForm<V>) -> Option<T>,
    ) -> Result<T, NotForm<V>> {
        let bare = self.bare(ty);
        if let TyForm::Error(kinds::Error(why)) = bare {
            return Err(NotForm::Broken(why.clone()));
        }
        pick(bare).ok_or(NotForm::Other(self.unrefined(ty)))
    }

    /// `ty` with each of `params` replaced by the type of `args` at its
    /// place, where the table holds that type already: a reader of a kept
    /// table builds no type.
    #[must_use]
    pub fn found_subst(
        &self,
        ty: TyId<V>,
        params: &[TypeParamId],
        args: &[TyId<V>],
    ) -> Option<TyId<V>> {
        let kind = self.kind(ty);
        if let TyForm::Param(kinds::Param(param)) = kind {
            let at = params.iter().position(|one| one == param);
            return Some(at.and_then(|at| args.get(at).copied()).unwrap_or(ty));
        }
        let parts: Vec<TyId<V>> = kind.all_parts();
        if parts.is_empty() {
            return Some(ty);
        }
        let mut finding = Finding {
            types: self,
            params,
            args,
        };
        let mut kind = MapParts::<V, _, ()>::try_map_parts(kind, &mut finding).ok()?;
        if let TyForm::Sum(kinds::Sum(arms)) = &mut kind {
            arms.sort_unstable();
        }
        self.known(&kind)
    }

    /// The id of `kind`, where this table or the one it goes on from holds it.
    fn known(&self, kind: &TyForm<V>) -> Option<TyId<V>> {
        self.0
            .layers()
            .find_map(|layer| layer.index.get(kind))
            .copied()
    }

    /// The truth type, where the table holds it: what a function with no
    /// result gives.
    #[must_use]
    pub fn truth_ty(&self) -> Option<TyId<V>> {
        self.known(&TyForm::Base(kinds::BaseOf(Base::Bool)))
    }

    /// The type of the record `of` with no arguments, where the table holds
    /// it: an attribute's type.
    #[must_use]
    pub fn record_ty(&self, of: RecordId) -> Option<TyId<V>> {
        let args = Vec::new().into();
        self.known(&TyForm::Record(kinds::RecordOf { of, args }))
    }

    /// The type the record, enum, opaque type or interface `of` declares with no
    /// type arguments, where a line of the design is of it.
    pub(crate) fn declared_ty(&self, of: Sym) -> Option<TyId<V>> {
        let args = || Vec::new().into();
        if let Some(of) = RecordId::of(of) {
            return self.record_ty(of);
        }
        if let Some(of) = InterfaceId::of(of) {
            return self.known(&TyForm::Met(kinds::Met([(of, args())].into())));
        }
        if let Some(of) = AliasId::of(of) {
            return self.known(&TyForm::Opaque(kinds::OpaqueTy(of)));
        }
        let (args, held) = (args(), EnumHeld::All);
        EnumId::of(of).and_then(|of| self.known(&TyForm::Enum(kinds::Enum { of, args, held })))
    }

    /// The type each arm of the interface or meet `ty` is, alone: each was
    /// built before the meet that holds it.
    pub(crate) fn arms(&self, ty: TyId<V>) -> Vec<TyId<V>> {
        let TyForm::Met(kinds::Met(arms)) = self.kind(ty) else {
            return vec![ty];
        };
        if arms.len() == 1 {
            return vec![ty];
        }
        let one = |(of, args): &(InterfaceId, Box<[TyId<V>]>)| {
            self.known(&TyForm::Met(kinds::Met([(*of, args.clone())].into())))
        };
        arms.iter().filter_map(one).collect()
    }

    fn intern(&mut self, kind: TyForm<V>) -> TyId<V> {
        if let Some(known) = self.known(&kind) {
            return known;
        }
        let id = StageId::mint(TypeMint::TOKEN, &mut self.0.own_mut().kinds, kind.clone());
        self.0.own_mut().index.insert(kind, id);
        id
    }

    /// The type that is the error `why`.
    pub fn error(&mut self, why: Reported) -> TyId<V> {
        self.intern(TyForm::Error(kinds::Error(why)))
    }

    /// The type of the base `base`.
    pub fn base(&mut self, base: Base) -> TyId<V> {
        self.intern(TyForm::Base(kinds::BaseOf(base)))
    }

    /// A number of a unit, where `root` is the unit its unit counts in.
    pub fn quantity(&mut self, root: UnitId) -> TyId<V> {
        self.intern(TyForm::Quantity(kinds::QuantityOf(root)))
    }

    /// The opaque type `of`.
    pub fn opaque(&mut self, of: AliasId) -> TyId<V> {
        self.intern(TyForm::Opaque(kinds::OpaqueTy(of)))
    }

    /// The record `of` with `args`, one for each of its parameters: the
    /// caller has counted them.
    pub fn record(&mut self, of: RecordId, args: Vec<TyId<V>>) -> TyId<V> {
        let args = args.into();
        self.built(TyForm::Record(kinds::RecordOf { of, args }))
    }

    /// The first of `parts` that is an error, which takes the place of
    /// what holds it (set 134).
    fn first_error(&self, parts: impl IntoIterator<Item = TyId<V>>) -> Option<TyId<V>> {
        parts.into_iter().find(|part| self.kind(*part).is_error())
    }

    /// The type `kind`, or the first of its parts that is an error: an
    /// error takes the place of what holds it, so no type that is not an
    /// error holds one.
    fn built(&mut self, kind: TyForm<V>) -> TyId<V> {
        let parts: Vec<TyId<V>> = kind.all_parts();
        let error = self.first_error(parts);
        error.unwrap_or_else(|| self.intern(kind))
    }

    /// The enum `of` with `args`, holding `held` of its variants.
    fn held(&mut self, of: EnumId, args: Vec<TyId<V>>, held: EnumHeld) -> TyId<V> {
        let args = args.into();
        self.built(TyForm::Enum(kinds::Enum { of, args, held }))
    }

    /// The variants `only` of the enum `of`, whose variants are `all`.
    pub fn variants(
        &mut self,
        of: EnumId,
        args: Vec<TyId<V>>,
        mut only: Vec<VariantId>,
        all: &[VariantId],
    ) -> TyId<V> {
        only.sort_unstable();
        only.dedup();
        let whole = all.iter().all(|variant| only.contains(variant));
        let held = if whole {
            EnumHeld::All
        } else {
            EnumHeld::Only(only.into())
        };
        self.held(of, args, held)
    }

    /// The enum `of` whole, with `args`, one for each of its parameters.
    pub fn enumerated(&mut self, of: EnumId, args: Vec<TyId<V>>) -> TyId<V> {
        self.held(of, args, EnumHeld::All)
    }

    /// The type of the arm that is `variant` alone.
    pub fn arm(&mut self, variant: VariantId) -> TyId<V> {
        self.intern(TyForm::Arm(kinds::ArmOf(variant)))
    }

    /// The type of `none`.
    pub fn none(&mut self) -> TyId<V> {
        self.intern(TyForm::None(kinds::NoneOf))
    }

    /// `of?`. An optional and `none` are optional already, and so is a
    /// refinement of one.
    pub fn optional(&mut self, of: TyId<V>) -> TyId<V> {
        match self.bare(of) {
            TyForm::Optional(_) | TyForm::None(_) | TyForm::Error(_) => of,
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_) => self.intern(TyForm::Optional(kinds::Optional(of))),
        }
    }

    /// The list or the set of `of`.
    pub(crate) fn collection(&mut self, kind: CollectionKind, of: TyId<V>) -> TyId<V> {
        self.built(TyForm::Listed(kinds::ListedOf { kind, of }))
    }

    /// The type `list[of]`.
    pub fn list(&mut self, of: TyId<V>) -> TyId<V> {
        self.collection(CollectionKind::List, of)
    }

    /// The type `set[of]`.
    pub fn set(&mut self, of: TyId<V>) -> TyId<V> {
        self.collection(CollectionKind::Set, of)
    }

    /// The type `map[key, value]`.
    pub fn map(&mut self, key: TyId<V>, value: TyId<V>) -> TyId<V> {
        self.built(TyForm::Map(kinds::Map { key, value }))
    }

    /// The tuple type `(elems[0], elems[1], ...)`.
    pub fn tuple(&mut self, elems: Vec<TyId<V>>) -> TyId<V> {
        self.built(TyForm::Tuple(kinds::Tuple(elems.into())))
    }

    /// The sum of `arms`: flat, each arm once, the arm itself when one
    /// is left. An optional arm or `none` makes the whole optional, and an
    /// arm that is an error is the sum.
    pub fn sum(&mut self, arms: impl IntoIterator<Item = TyId<V>>) -> TyId<V> {
        let mut flat: Vec<TyId<V>> = Vec::new();
        let mut optional = false;
        let mut open: Vec<TyId<V>> = arms.into_iter().collect();
        open.reverse();
        while let Some(arm) = open.pop() {
            match self.kind(arm) {
                TyForm::Error(_) => return arm,
                TyForm::Sum(kinds::Sum(inner)) => open.extend(inner.iter().rev().copied()),
                TyForm::Optional(kinds::Optional(inner)) => {
                    optional = true;
                    open.push(*inner);
                }
                TyForm::None(_) => optional = true,
                TyForm::Base(_)
                | TyForm::Quantity(_)
                | TyForm::Opaque(_)
                | TyForm::Record(_)
                | TyForm::Enum(_)
                | TyForm::Arm(_)
                | TyForm::Listed(_)
                | TyForm::Map(_)
                | TyForm::Tuple(_)
                | TyForm::Param(_)
                | TyForm::Refined(_)
                | TyForm::Ref(_)
                | TyForm::Met(_)
                | TyForm::Var(_) => flat.push(arm),
            }
        }
        flat.sort_unstable();
        flat.dedup();
        let whole = match flat[..] {
            [] => return self.none(),
            [one] => one,
            [_, _, ..] => self.intern(TyForm::Sum(kinds::Sum(flat.into()))),
        };
        if optional {
            self.optional(whole)
        } else {
            whole
        }
    }

    /// The type parameter `param`.
    pub fn param(&mut self, param: TypeParamId) -> TyId<V> {
        self.intern(TyForm::Param(kinds::Param(param)))
    }

    /// The values of `of` that `refine` holds of.
    pub fn refined(&mut self, of: TyId<V>, refine: RefineId) -> TyId<V> {
        self.built(TyForm::Refined(kinds::Refined { of, by: refine }))
    }

    /// `NAME[…]` of the records `of`, as `layouts` lays them out. A
    /// record that takes from another of them is left out: its values are
    /// named already, so two such types that name the same values are one
    /// type.
    pub(crate) fn names(&mut self, mut of: Vec<RecordId>, layouts: &Layouts) -> TyId<V> {
        of.sort_unstable();
        of.dedup();
        let all = of.clone();
        of.retain(|one| {
            !all.iter()
                .any(|other| other != one && layouts.takes(*one, *other))
        });
        self.reference(RefTy::Name(NameTarget::Values(of.into())))
    }

    /// `NAME`, any node by its name.
    pub fn any_name(&mut self) -> TyId<V> {
        self.reference(RefTy::Name(NameTarget::Any))
    }

    /// `KIND[K]`, a node of the kind `kind`.
    pub fn of_kind(&mut self, kind: NodeKind) -> TyId<V> {
        self.reference(RefTy::Kind([kind].into()))
    }

    /// `TYPE[T]`, the type `of` as a value.
    pub fn type_value(&mut self, of: TyId<V>) -> TyId<V> {
        self.reference(RefTy::Type(TypeOf::Is(of)))
    }

    /// The reference type `of`.
    pub fn reference(&mut self, of: RefTy<V>) -> TyId<V> {
        self.built(TyForm::Ref(of))
    }

    /// The interface `of` with `args`, one for each of its parameters.
    pub fn interface(&mut self, of: InterfaceId, args: Vec<TyId<V>>) -> TyId<V> {
        self.built(TyForm::Met(kinds::Met([(of, args.into())].into())))
    }

    /// The meet of `arms`, each an interface or a meet of them: in the
    /// order of their ids, each once, and one arm alone where only one is
    /// left. The caller has left out each arm another arm includes.
    pub(crate) fn meet(&mut self, arms: impl IntoIterator<Item = TyId<V>>) -> TyId<V> {
        let mut flat: Vec<(InterfaceId, Box<[TyId<V>]>)> = Vec::new();
        for arm in arms {
            match self.kind(arm) {
                TyForm::Met(kinds::Met(inner)) => flat.extend(inner.iter().cloned()),
                TyForm::Error(_)
                | TyForm::Base(_)
                | TyForm::Quantity(_)
                | TyForm::Opaque(_)
                | TyForm::Record(_)
                | TyForm::Enum(_)
                | TyForm::Arm(_)
                | TyForm::None(_)
                | TyForm::Optional(_)
                | TyForm::Listed(_)
                | TyForm::Map(_)
                | TyForm::Tuple(_)
                | TyForm::Sum(_)
                | TyForm::Param(_)
                | TyForm::Refined(_)
                | TyForm::Ref(_)
                | TyForm::Var(_) => return arm,
            }
        }
        flat.sort();
        flat.dedup();
        // Each arm is a type of its own before the meet that holds it.
        for (of, args) in &flat {
            self.interface(*of, args.to_vec());
        }
        self.built(TyForm::Met(kinds::Met(flat.into())))
    }

    /// `ty` with each of `params` replaced by the type of `args` at its place.
    pub fn subst(&mut self, ty: TyId<V>, params: &[TypeParamId], args: &[TyId<V>]) -> TyId<V> {
        if params.is_empty() {
            return ty;
        }
        let outer = None;
        self.rebuild_leaves(
            ty,
            &TypeFrame {
                params,
                args,
                outer,
            },
        )
    }

    /// The type of `member` read of a value of `holder`: the type its own
    /// line states, with what each spread on the way to it gives the type
    /// parameters of the record it takes from, and the holder's type
    /// arguments in place of its own. An enum holder gives the stated type
    /// at its own arguments, and any other holder the stated type.
    pub(crate) fn field_ty(
        &mut self,
        sigs: Signatures<'_>,
        holder: TyId<V>,
        member: &LayoutMember<FieldId, RecordId>,
    ) -> TyId<V> {
        let stated = match self.stated_of(sigs, member) {
            Ok(stated) => stated,
            Err(error) => return error,
        };
        let Ok(ty) = self.field_read(sigs, holder, stated, |_| Ok(member));
        ty
    }

    /// The type of `member` read of a value of the record `of` at `args`.
    pub(crate) fn record_field_ty(
        &mut self,
        sigs: Signatures<'_>,
        (of, args): (RecordId, &[TyId<V>]),
        member: &LayoutMember<FieldId, RecordId>,
    ) -> TyId<V> {
        let stated = match self.stated_of(sigs, member) {
            Ok(stated) => stated,
            Err(error) => return error,
        };
        let Ok(ty) = self.through_spreads(sigs, (of, args), member.through(), stated);
        ty
    }

    /// The type `member`'s own line states, or the error type of its fault.
    fn stated_of(
        &mut self,
        sigs: Signatures<'_>,
        member: &LayoutMember<FieldId, RecordId>,
    ) -> Result<TyId<V>, TyId<V>> {
        match sigs.of(member.member) {
            Ok(stated) => Ok(V::lift(self, *stated)),
            Err(why) => Err(self.error(why.clone())),
        }
    }

    /// `ty` with each variable replaced by what `by` says stands for it.
    pub(crate) fn rebuild(&mut self, ty: TyId<V>, by: &impl Solved<V>) -> TyId<V> {
        self.rebuild_leaves(ty, &Solving(by))
    }

    /// `ty` with each type parameter and variable replaced by what
    /// `leaf` says stands for it.
    pub(crate) fn rebuild_leaves(&mut self, ty: TyId<V>, leaf: &impl TyLeaf<V>) -> TyId<V> {
        let kind = self.kind(ty).clone();
        let met = match &kind {
            TyForm::Param(kinds::Param(param)) => Some(Leaf::Param(*param)),
            TyForm::Var(kinds::Var(var)) => Some(Leaf::Var(var.clone())),
            _ => None,
        };
        if let Some(met) = met {
            return leaf.leaf(self, met).unwrap_or(ty);
        }
        let kind = kind.map_parts(&mut Rebuilding { types: self, leaf });
        self.make(kind)
    }

    /// The type `kind` is, through the builder that gives its form its one
    /// shape.
    pub(crate) fn make(&mut self, kind: TyForm<V>) -> TyId<V> {
        match kind {
            TyForm::Optional(kinds::Optional(of)) => self.optional(of),
            TyForm::Sum(kinds::Sum(arms)) => self.sum(arms.into_vec()),
            TyForm::Met(kinds::Met(arms)) => {
                let each: Vec<TyId<V>> = (arms.into_vec().into_iter())
                    .map(|(of, args)| self.interface(of, args.into_vec()))
                    .collect();
                match each[..] {
                    [one] => one,
                    _ => self.meet(each),
                }
            }
            form @ (TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Var(_)
            | TyForm::Error(_)) => self.built(form),
        }
    }

    /// The interface `provision` states, at its arguments, as a message
    /// cites it: its owner where its signature is a fault.
    #[must_use]
    pub fn provision_said(&self, sigs: Signatures<'_>, provision: ProvisionId) -> CitedText<Cited> {
        let symbols = sigs.symbols;
        match sigs.of(provision) {
            Ok(sig) => self.said(V::lift(self, sig.interface), symbols),
            Err(_) => CitedText::new().cite(symbols.path(symbols.owner(provision).symbol())),
        }
    }

    /// The type as a message says it, with each declared design name cited by path.
    #[must_use]
    pub fn said(&self, id: TyId<V>, symbols: &Symbols) -> CitedText<Cited> {
        let cited = |symbol: Sym| CitedText::new().cite(symbols.path(symbol));
        let list = |ids: &[TyId<V>], between: &str| {
            let mut out = CitedText::new();
            for (at, id) in ids.iter().enumerate() {
                if at > 0 {
                    out = out.text(between);
                }
                out = out.then(&self.said(*id, symbols));
            }
            out
        };
        let applied = |symbol: Sym, args: &[TyId<V>]| {
            if args.is_empty() {
                cited(symbol)
            } else {
                cited(symbol).text("[").then(&list(args, ", ")).text("]")
            }
        };
        let role = TypeRole::word;
        match self.kind(id) {
            TyForm::Base(kinds::BaseOf(base)) => CitedText::from(role(TypeRole::of_base(*base))),
            TyForm::Quantity(kinds::QuantityOf(unit)) => cited(unit.symbol()),
            TyForm::Record(kinds::RecordOf { of, args }) => applied(of.symbol(), args),
            TyForm::Enum(kinds::Enum { of, args, held }) => match held.only() {
                None => applied(of.symbol(), args),
                Some(only) => {
                    let mut out = applied(of.symbol(), args).text(".(");
                    for (at, variant) in only.iter().enumerate() {
                        if at > 0 {
                            out = out.text(" | ");
                        }
                        out = out.cite(symbols.path(variant.symbol()));
                    }
                    out.text(")")
                }
            },
            TyForm::Arm(kinds::ArmOf(variant)) => cited(variant.symbol()),
            TyForm::Opaque(kinds::OpaqueTy(of)) => cited(of.symbol()),
            TyForm::None(_) => CitedText::from("none"),
            TyForm::Optional(kinds::Optional(of)) if matches!(self.kind(*of), TyForm::Sum(_)) => {
                CitedText::new()
                    .text("(")
                    .then(&self.said(*of, symbols))
                    .text(")?")
            }
            TyForm::Optional(kinds::Optional(of)) => self.said(*of, symbols).text("?"),
            TyForm::Listed(kinds::ListedOf { kind, of }) => {
                let head = if kind.is_set() {
                    TypeRole::Set
                } else {
                    TypeRole::List
                };
                CitedText::new()
                    .text(role(head))
                    .text("[")
                    .then(&self.said(*of, symbols))
                    .text("]")
            }
            TyForm::Map(kinds::Map { key, value }) => CitedText::new()
                .text(role(TypeRole::Map))
                .text("[")
                .then(&list(&[*key, *value], ", "))
                .text("]"),
            TyForm::Tuple(kinds::Tuple(elems)) => CitedText::new()
                .text("(")
                .then(&list(elems, ", "))
                .text(")"),
            TyForm::Sum(kinds::Sum(arms)) => list(arms, " ∪ "),
            TyForm::Param(kinds::Param(param)) => cited(param.symbol()),
            TyForm::Refined(kinds::Refined { of, .. }) => CitedText::new()
                .text("(")
                .then(&self.said(*of, symbols))
                .text(" where …)"),
            TyForm::Ref(of) => self.said_ref(of, symbols),
            TyForm::Met(kinds::Met(arms)) => {
                let mut out = CitedText::new();
                for (at, (of, args)) in arms.iter().enumerate() {
                    if at > 0 {
                        out = out.text(" ∩ ");
                    }
                    out = out.then(&applied(of.symbol(), args));
                }
                out
            }
            TyForm::Var(_) => CitedText::from("_"),
            TyForm::Error(_) => CitedText::from("‹error›"),
        }
    }

    fn said_ref(&self, of: &RefTy<V>, symbols: &Symbols) -> CitedText<Cited> {
        let head = self.ref_name(of, symbols);
        let args = match of {
            RefTy::Name(NameTarget::Any)
            | RefTy::Type(TypeOf::Any)
            | RefTy::Template(Holes::Stated)
            | RefTy::Condition
            | RefTy::Check => return CitedText::from(head),
            RefTy::Name(NameTarget::Values(of)) => {
                let mut out = CitedText::new();
                for (at, record) in of.iter().enumerate() {
                    if at > 0 {
                        out = out.text(" ∪ ");
                    }
                    out = out.cite(symbols.path(record.symbol()));
                }
                out
            }
            RefTy::Kind(kinds) => {
                let mut out = CitedText::new();
                for (at, kind) in kinds.iter().enumerate() {
                    if at > 0 {
                        out = out.text(" ∪ ");
                    }
                    out = out.text(kind.word());
                }
                out
            }
            RefTy::Type(TypeOf::Is(of)) | RefTy::Template(Holes::Of(of)) => self.said(*of, symbols),
            RefTy::Member(field) => CitedText::new().cite(symbols.path(field.symbol())),
        };
        CitedText::new().text(head).text("[").then(&args).text("]")
    }
}

/// A type std's core declares and the checker computes with.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, fair_lang_base::Leaf,
)]
pub enum Base {
    /// `bool`.
    Bool,
    /// A type of numbers.
    Num(NumBase),
    /// A type whose values are written as characters.
    Chars(Chars),
}

impl Base {
    /// The number kind, none otherwise.
    #[must_use]
    pub(crate) const fn num(self) -> Option<NumBase> {
        match self {
            Base::Num(num) => Some(num),
            Base::Bool | Base::Chars(_) => None,
        }
    }

    /// The text kind, none otherwise.
    #[must_use]
    pub(crate) const fn chars(self) -> Option<Chars> {
        match self {
            Base::Chars(chars) => Some(chars),
            Base::Bool | Base::Num(_) => None,
        }
    }

    /// Whether `min` and `max` order its values as they are: a bool or a text.
    #[must_use]
    pub(crate) const fn ordered(self) -> bool {
        match self {
            Base::Bool => true,
            Base::Chars(chars) => !chars.is_path(),
            Base::Num(_) => false,
        }
    }

    /// Whether its values are written as characters.
    #[must_use]
    pub(crate) const fn written(self) -> bool {
        match self {
            Base::Chars(_) => true,
            Base::Bool | Base::Num(_) => false,
        }
    }

    /// Which of its values are values of `asked`: a text is a path and a
    /// path a text, and numbers as [`NumBase`] says.
    pub(crate) fn shares_values(self, asked: Base) -> Shared {
        match (self, asked) {
            (Base::Bool, Base::Bool) | (Base::Chars(_), Base::Chars(_)) => Shared::Always,
            (Base::Num(had), Base::Num(asked)) => had.shares_values(asked),
            (Base::Bool | Base::Num(_) | Base::Chars(_), _) => Shared::Never,
        }
    }
}

/// Which variants of its enum a type holds.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, fair_lang_base::Leaf)]
pub enum EnumHeld {
    /// Every one.
    All,
    /// These, in the order of their ids, and not all of them.
    Only(Box<[VariantId]>),
}

impl EnumHeld {
    /// The variants held of the enum `of`, in the order of their ids.
    #[must_use]
    pub(crate) fn variants<'h>(&'h self, of: EnumId, symbols: &'h Symbols) -> &'h [VariantId] {
        self.only().unwrap_or_else(|| symbols.variants(of))
    }

    /// Whether it holds `variant`, of the enum these are held of.
    #[must_use]
    pub(crate) fn holds(&self, variant: VariantId) -> bool {
        self.only().is_none_or(|some| some.contains(&variant))
    }

    /// The variants it holds where it holds some, none where it holds all.
    #[must_use]
    pub(crate) fn only(&self) -> Option<&[VariantId]> {
        match self {
            EnumHeld::All => None,
            EnumHeld::Only(some) => Some(some),
        }
    }

    /// Whether it shares a variant with `other`, of the same enum.
    #[must_use]
    pub(crate) fn shares(&self, other: &EnumHeld) -> bool {
        match (self.only(), other.only()) {
            (None, _) | (_, None) => true,
            (Some(held), Some(among)) => held.iter().any(|variant| among.contains(variant)),
        }
    }

    /// Whether every variant it holds is one `within` holds, of the same enum.
    #[must_use]
    pub(crate) fn within(&self, within: &EnumHeld) -> bool {
        match (self.only(), within.only()) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some(held), Some(among)) => held.iter().all(|variant| among.contains(variant)),
        }
    }
}

/// A type std's core declares whose values are written as characters.
/// A text and a path share the values written out.
#[derive(
    Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, fair_lang_base::Leaf,
)]
pub enum Chars {
    /// `text`.
    Text,
    /// `path`.
    Path,
}

impl Chars {
    /// Whether it is a path.
    #[must_use]
    pub(crate) const fn is_path(self) -> bool {
        match self {
            Chars::Path => true,
            Chars::Text => false,
        }
    }
}

/// A type, read in its arena: the one way a reader in the crate reads one.
pub struct Ty<'t, V = NoVar> {
    types: &'t Types<V>,
    id: TyId<V>,
}

// It holds a reference and an id, whatever its variable is.
impl<V> Clone for Ty<'_, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for Ty<'_, V> {}

impl<'t, V: TyVar> Ty<'t, V> {
    /// The type `id` of the same arena.
    pub(crate) const fn at(self, id: TyId<V>) -> Ty<'t, V> {
        Ty {
            types: self.types,
            id,
        }
    }

    /// Its id.
    #[must_use]
    pub fn id(self) -> TyId<V> {
        self.id
    }

    /// The type under its refinements.
    #[must_use]
    pub fn unrefined(self) -> Ty<'t, V> {
        self.at(self.types.unrefined(self.id))
    }

    /// The type under every optional and every refinement (set 130).
    #[must_use]
    pub fn peel(self) -> Ty<'t, V> {
        match self.types.kind(self.id) {
            TyForm::Optional(kinds::Optional(of)) | TyForm::Refined(kinds::Refined { of, .. }) => {
                self.at(*of).peel()
            }
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => self,
        }
    }

    /// Under its refinements, what `project` gives of its form, or why it
    /// has none.
    ///
    /// # Errors
    /// It is an error, or of another form.
    pub(crate) fn form_by<T>(
        self,
        project: impl FnOnce(Ty<'t, V>) -> Option<T>,
    ) -> Result<T, NotForm<V>> {
        let bare = self.unrefined();
        match bare.rests_on() {
            Some(why) => Err(NotForm::Broken(why.clone())),
            None => project(bare).ok_or(NotForm::Other(bare.id)),
        }
    }

    /// What a value of it holds where it holds others: `T?`, a list, a
    /// set, and a refinement of one. The four memberships the walks name
    /// are this one.
    #[must_use]
    pub(crate) fn held(self) -> Option<Ty<'t, V>> {
        let bare = self.unrefined();
        match bare.types.kind(bare.id) {
            TyForm::Optional(kinds::Optional(of)) | TyForm::Listed(kinds::ListedOf { of, .. }) => {
                Some(self.at(*of))
            }
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => None,
        }
    }

    /// The collection it is under its refinements, and its member type (set 133).
    #[must_use]
    pub(crate) fn collection(self) -> Option<(CollectionKind, Ty<'t, V>)> {
        let bare = self.unrefined();
        let TyForm::Listed(listed) = bare.types.kind(bare.id) else {
            return None;
        };
        Some((listed.kind, self.at(listed.of)))
    }

    /// The interfaces it is, one or a meet.
    #[must_use]
    pub(crate) fn met(self) -> Option<&'t kinds::Met<V>> {
        if let TyForm::Met(met) = self.types.kind(self.id) {
            Some(met)
        } else {
            None
        }
    }

    /// Whether a value of it names a node: `NAME` or `KIND`.
    #[must_use]
    pub fn names_a_node(self) -> bool {
        self.as_ref().is_some_and(|of| of.value() == RefValue::Node)
    }

    /// Whether a name written where it is asked is resolved as the name of
    /// a node in scope: `NAME` or `KIND`.
    pub fn asks_a_name(self) -> bool {
        self.as_ref().is_some_and(RefTy::asks_a_name)
    }

    /// Whether a path written where it is asked names a check kind or code.
    #[must_use]
    pub fn asks_check(self) -> bool {
        self.as_ref()
            .is_some_and(|of| of.value() == RefValue::Check)
    }

    /// Whether an expression asked as it is read as a type: `TYPE`, or an error.
    #[must_use]
    pub fn reads_as_type(self) -> bool {
        match self.types.kind(self.id) {
            TyForm::Ref(of) => of.value() == RefValue::Type,
            TyForm::Error(_) => true,
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Met(_)
            | TyForm::Var(_) => false,
        }
    }

    /// Whether it or a part of it is a type parameter.
    #[must_use]
    pub fn reads_param(self) -> bool {
        let form = self.types.kind(self.id);
        matches!(form, TyForm::Param(_))
            || (form.all_parts().into_iter()).any(|part| self.at(part).reads_param())
    }

    /// Each type parameter that stands in it, in order, as often as it does.
    pub(crate) fn params(self) -> Vec<TypeParamId> {
        if let Some(param) = self.as_param() {
            return vec![param];
        }
        let parts = self.types.kind(self.id).all_parts().into_iter();
        parts.flat_map(|part| self.at(part).params()).collect()
    }

    /// Whether a refinement stands in it: itself, or a type it is built
    /// of. A refinement inside `TYPE[P]` or `template[R]` belongs to the
    /// type it names, so it refines no reference type.
    #[must_use]
    pub fn refined_within(self) -> bool {
        match self.types.kind(self.id) {
            TyForm::Refined(_) => true,
            TyForm::Ref(_) => false,
            form @ (TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_)) => {
                (form.all_parts().into_iter()).any(|part| self.at(part).refined_within())
            }
        }
    }

    /// Whether `min` and `max` order its values as they are: a text, a
    /// bool or an enum.
    #[must_use]
    pub fn orders_as_key(self) -> bool {
        match self.types.kind(self.id) {
            TyForm::Base(kinds::BaseOf(base)) => base.ordered(),
            TyForm::Enum(_) => true,
            TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::Arm(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => false,
        }
    }

    /// Whether it is the arm that holds `variant`: its enum's subset that
    /// holds it, or the arm that is it.
    #[must_use]
    pub fn holds_variant(self, variant: VariantId, symbols: &Symbols) -> bool {
        match self.types.kind(self.id) {
            TyForm::Enum(of) => symbols.enum_of(variant) == Some(of.of) && of.held.holds(variant),
            TyForm::Arm(kinds::ArmOf(arm)) => *arm == variant,
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Record(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => false,
        }
    }

    /// The holes of a template type.
    #[must_use]
    pub(crate) fn template(self) -> Option<&'t Holes<V>> {
        let TyForm::Ref(RefTy::Template(holes)) = self.types.kind(self.id) else {
            return None;
        };
        Some(holes)
    }

    /// The base type, none for any other form.
    #[must_use]
    pub(crate) fn as_base(self) -> Option<&'t Base> {
        let TyForm::Base(base) = self.types.kind(self.id) else {
            return None;
        };
        Some(&base.0)
    }

    /// The record, none for any other form.
    #[must_use]
    pub(crate) fn as_record(self) -> Option<&'t kinds::RecordOf<V>> {
        let TyForm::Record(record) = self.types.kind(self.id) else {
            return None;
        };
        Some(record)
    }

    /// The enum, none for any other form.
    #[must_use]
    pub(crate) fn as_enum(self) -> Option<&'t kinds::Enum<V>> {
        let TyForm::Enum(of) = self.types.kind(self.id) else {
            return None;
        };
        Some(of)
    }

    /// What the optional holds, none for any other form.
    #[must_use]
    pub(crate) fn as_optional(self) -> Option<Ty<'t, V>> {
        let TyForm::Optional(of) = self.types.kind(self.id) else {
            return None;
        };
        Some(self.at(of.0))
    }

    /// The map, none for any other form.
    #[must_use]
    pub(crate) fn as_map(self) -> Option<&'t kinds::Map<V>> {
        let TyForm::Map(map) = self.types.kind(self.id) else {
            return None;
        };
        Some(map)
    }

    /// The tuple's element types, none for any other form.
    #[must_use]
    pub fn as_tuple(self) -> Option<&'t [TyId<V>]> {
        let TyForm::Tuple(tuple) = self.types.kind(self.id) else {
            return None;
        };
        Some(&tuple.0)
    }

    /// Declaration symbols at the head of this type (after peeling refinements):
    /// record, enum, opaque alias, variant arm, or interface meet arms.
    #[must_use]
    pub fn head_syms(self) -> Vec<Sym> {
        match self.types.kind(self.unrefined().id) {
            TyForm::Record(rec) => vec![Sym::from(rec.of)],
            TyForm::Enum(en) => vec![Sym::from(en.of)],
            TyForm::Opaque(opaque) => vec![Sym::from(opaque.0)],
            TyForm::Arm(arm) => vec![Sym::from(arm.0)],
            TyForm::Met(kinds::Met(arms)) => arms.iter().map(|(of, _)| Sym::from(*of)).collect(),
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => Vec::new(),
        }
    }

    /// Every declaration symbol referenced anywhere inside this type tree
    /// (excluding `RefineId`, which is not a declaration [`Sym`]).
    #[must_use]
    pub fn referenced_syms(self) -> Vec<Sym> {
        let mut out = Vec::new();
        let mut stack = vec![self.id];
        while let Some(id) = stack.pop() {
            match self.types.kind(id) {
                TyForm::Record(rec) => {
                    out.push(Sym::from(rec.of));
                    stack.extend(rec.args.iter().copied());
                }
                TyForm::Enum(en) => {
                    out.push(Sym::from(en.of));
                    if let EnumHeld::Only(variants) = &en.held {
                        out.extend(variants.iter().copied().map(Sym::from));
                    }
                    stack.extend(en.args.iter().copied());
                }
                TyForm::Opaque(opaque) => out.push(Sym::from(opaque.0)),
                TyForm::Arm(arm) => out.push(Sym::from(arm.0)),
                TyForm::Quantity(qty) => out.push(Sym::from(qty.0)),
                TyForm::Optional(opt) => stack.push(opt.0),
                TyForm::Listed(list) => stack.push(list.of),
                TyForm::Map(map) => {
                    stack.push(map.key);
                    stack.push(map.value);
                }
                TyForm::Tuple(tuple) => stack.extend(tuple.0.iter().copied()),
                TyForm::Sum(sum) => stack.extend(sum.0.iter().copied()),
                TyForm::Refined(ref_) => stack.push(ref_.of),
                TyForm::Met(kinds::Met(arms)) => {
                    for (iface, args) in arms {
                        out.push(Sym::from(*iface));
                        stack.extend(args.iter().copied());
                    }
                }
                TyForm::Ref(RefTy::Name(NameTarget::Values(records))) => {
                    out.extend(records.iter().copied().map(Sym::from));
                }
                TyForm::Ref(RefTy::Member(field)) => out.push(Sym::from(*field)),
                TyForm::Ref(RefTy::Type(TypeOf::Is(ty)) | RefTy::Template(Holes::Of(ty))) => {
                    stack.push(*ty);
                }
                TyForm::Ref(
                    RefTy::Name(NameTarget::Any)
                    | RefTy::Kind(_)
                    | RefTy::Type(TypeOf::Any)
                    | RefTy::Template(Holes::Stated)
                    | RefTy::Condition
                    | RefTy::Check,
                )
                | TyForm::Base(_)
                | TyForm::None(_)
                | TyForm::Param(_)
                | TyForm::Var(_)
                | TyForm::Error(_) => {}
            }
        }
        out
    }

    /// The sum's arms, none for any other form.
    #[must_use]
    pub(crate) fn as_sum(self) -> Option<&'t [TyId<V>]> {
        let TyForm::Sum(sum) = self.types.kind(self.id) else {
            return None;
        };
        Some(&sum.0)
    }

    /// The parameter, none for any other form.
    #[must_use]
    pub(crate) fn as_param(self) -> Option<TypeParamId> {
        let TyForm::Param(param) = self.types.kind(self.id) else {
            return None;
        };
        Some(param.0)
    }

    /// The reference type, none for any other form.
    #[must_use]
    pub(crate) fn as_ref(self) -> Option<&'t RefTy<V>> {
        let TyForm::Ref(of) = self.types.kind(self.id) else {
            return None;
        };
        Some(of)
    }

    /// The variable, none for any other form.
    #[must_use]
    pub(crate) fn as_var(self) -> Option<&'t V> {
        let TyForm::Var(var) = self.types.kind(self.id) else {
            return None;
        };
        Some(&var.0)
    }

    /// The error it is, which a term of it carries in place of a report of
    /// its own, none for a type.
    #[must_use]
    pub fn rests_on(self) -> Option<&'t Reported> {
        let TyForm::Error(error) = self.types.kind(self.id) else {
            return None;
        };
        Some(&error.0)
    }

    /// The types a value of it that is not `none` may be of, under its
    /// refinements: each arm of a sum, each of what an optional holds, or
    /// itself. `none` is a value of it where [`Ty::holds_none`] says so.
    #[must_use]
    pub fn arms_of(self) -> Vec<Ty<'t, V>> {
        let bare = self.unrefined();
        if let Some(arms) = bare.as_sum() {
            return arms.iter().map(|arm| self.at(*arm)).collect();
        }
        bare.as_optional().map_or_else(|| vec![bare], Ty::arms_of)
    }

    /// Whether a pattern that tests `of` takes a value at it, as an arm of
    /// a sum, under its refinements: the one answer both evaluators read
    /// of the arm a pattern on a sum reaches.
    #[must_use]
    pub fn arm_takes(self, of: ArmPattern, symbols: &Symbols) -> bool {
        let bare = self.unrefined();
        match of {
            ArmPattern::Variant(variant) => bare.holds_variant(variant, symbols),
            ArmPattern::Record(record) => bare.as_record().is_some_and(|rec| rec.of == record),
            ArmPattern::Tuple(arity) => bare.as_tuple().is_some_and(|elems| elems.len() == arity),
        }
    }

    /// Whether a value of `variant` is of it: an arm of it holds the
    /// variant, as [`Ty::holds_variant`] says.
    #[must_use]
    pub fn takes_variant(self, variant: VariantId, symbols: &Symbols) -> bool {
        (self.arms_of().into_iter()).any(|arm| arm.holds_variant(variant, symbols))
    }

    /// The record whose fields are the holes of a template over it: itself,
    /// or each element of a list or a set of it, under refinements. None
    /// where no record stands behind the holes.
    pub(crate) fn holes_record(self) -> Option<&'t kinds::RecordOf<V>> {
        let of = self.collection().map_or(self, |(_, of)| of);
        of.unrefined().as_record()
    }

    /// Whether `none` is a value of it, under its refinements: it is an
    /// optional.
    #[must_use]
    pub fn holds_none(self) -> bool {
        self.unrefined().as_optional().is_some()
    }

    /// The one arm of it whose collection, under refinements, is of the
    /// kind `kind`, where exactly one is: an arm of a sum, of what an
    /// optional holds, or itself (set 131), with the type it holds.
    #[must_use]
    pub fn collection_arm(self, kind: CollectionKind) -> Option<(Ty<'t, V>, TyId<V>)> {
        let mut of = (self.arms_of().into_iter()).filter_map(|arm| match arm.collection() {
            Some((form, member)) if form == kind => Some((arm, member.id())),
            _ => None,
        });
        let one = of.next()?;
        of.next().is_none().then_some(one)
    }

    /// The one arm of it that is a map, under refinements, where exactly one is:
    /// an arm of a sum, of what an optional holds, or itself, with its key and value types.
    #[must_use]
    pub fn map_arm(self) -> Option<(Ty<'t, V>, TyId<V>, TyId<V>)> {
        let mut of = (self.arms_of().into_iter()).filter_map(|arm| {
            let map = arm.unrefined().as_map()?;
            Some((arm, map.key, map.value))
        });
        let one = of.next()?;
        of.next().is_none().then_some(one)
    }

    /// The one arm of it that is a tuple of length `arity`, under refinements, where exactly one
    /// is: an arm of a sum, of what an optional holds, or itself, with its element types.
    #[must_use]
    pub fn tuple_arm(self, arity: usize) -> Option<(Ty<'t, V>, &'t [TyId<V>])> {
        let mut of = (self.arms_of().into_iter()).filter_map(|arm| {
            let elems = arm.unrefined().as_tuple()?;
            (elems.len() == arity).then_some((arm, elems))
        });
        let one = of.next()?;
        of.next().is_none().then_some(one)
    }

    /// The refinement, none for any other form.
    pub(crate) fn as_refined(self) -> Option<&'t kinds::Refined<V>> {
        let TyForm::Refined(refined) = self.types.kind(self.id) else {
            return None;
        };
        Some(refined)
    }
}

/// The type of a variable not yet known, in an open arena.
pub type OpenTy = TyId<Infer>;

/// An open arena: every kept type lifted, and the types one declaration's
/// elaboration makes over them.
pub type OpenTypes = Types<Infer>;

/// An enum, a variant, or a set of an enum's values whose names a name
/// written alone reads as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NameHolder(NameHolderKind);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NameHolderKind {
    /// The enum's own variants.
    Enum(EnumId),
    /// The variant itself.
    Arm(VariantId),
    /// The subsets of the enum's values.
    Set(EnumId),
}

impl NameHolder {
    /// The symbol of the enum or variant the holder is.
    #[must_use]
    pub fn symbol(self) -> Sym {
        match self.0 {
            NameHolderKind::Enum(of) | NameHolderKind::Set(of) => of.symbol(),
            NameHolderKind::Arm(variant) => variant.symbol(),
        }
    }

    /// The variant or subset of the name `name` the holder gives, where it gives one.
    #[must_use]
    pub fn member(self, name: &Name, symbols: &Symbols) -> Option<Sym> {
        match self.0 {
            NameHolderKind::Enum(of) => symbols.state(of, name),
            NameHolderKind::Set(of) => symbols
                .child(of.symbol(), name)
                .filter(|found| SubsetId::of(*found).is_some()),
            NameHolderKind::Arm(variant) => {
                Some(variant.symbol()).filter(|variant| symbols.get(*variant).name() == name)
            }
        }
    }
}

/// An enum cut into its values of some variants and the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EnumSplit<V> {
    /// The values of the variants taken, where it holds some.
    pub(crate) taken: Option<TyId<V>>,
    /// The values left, where some are.
    pub left: Option<TyId<V>>,
}

/// What a text written where a type is asked is read as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextRead<'t, V> {
    /// A template's text, with its holes.
    Template(&'t Holes<V>),
    /// A path: the path itself, or a sum's one path arm where it has no text arm.
    Path(TyId<V>),
    /// A text.
    Text,
}

/// What `++` joins a value with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Concat {
    /// Another text.
    Text,
    /// Another path.
    Path,
    /// Another list.
    List,
    /// A text, into a template.
    Template,
}

/// What `x { f = v }` builds of a value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fills<'t, V> {
    /// A value of the record, at its type arguments.
    Record(RecordId, &'t [TyId<V>]),
    /// The text of the template, with its holes.
    Template(&'t Holes<V>),
    /// Neither.
    Neither,
}

/// What a pattern on a value of a sum tests, which [`Ty::arm_takes`] reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmPattern {
    /// A variant and what it carries.
    Variant(VariantId),
    /// A record by its fields.
    Record(RecordId),
    /// A tuple of this many elements.
    Tuple(usize),
}

/// How a type reads on a flat surface, a command line or a query string.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flat {
    /// What it holds beside `none`.
    pub form: FlatForm,
    /// Whether `none` is a value of it.
    pub optional: bool,
}

/// The form of what a flat surface holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlatForm {
    /// A single value.
    Scalar,
    /// A list or a set.
    Listed,
    /// A map.
    Map,
    /// The record whose fields lay it out.
    Record(RecordId),
}

/// What the holes of a template over a type name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HolesName<V> {
    /// The fields of the record, at its type arguments.
    Fields(RecordId, Box<[TyId<V>]>),
    /// The code's: the type is a type parameter.
    Code,
    /// The type is an error.
    Broken(Reported),
    /// Nothing.
    Nothing,
}

/// What a value of a type names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Naming {
    /// A node: `NAME` or `KIND`.
    Node,
    /// No node: `member`, `TYPE`, `template`, `condition` or `check_code`.
    NoNode,
    /// Nothing: the type holds no reference.
    Plain,
}

impl<'t, V: TyVar> Ty<'t, V> {
    /// The record whose layout lays out a value of it, under its refinements.
    #[must_use]
    pub fn laid_out_by(self) -> Option<RecordId> {
        self.laid_out_at().map(|(of, _)| of)
    }

    /// The unrefined, unparameterized record this type is: the record whose
    /// values a `NAME[R]` reference to a node of this type names.
    #[must_use]
    pub fn named_record(self) -> Option<RecordId> {
        let record = self.as_record()?;
        record.args.is_empty().then_some(record.of)
    }

    /// The record whose fields a write of a whole value of it writes one by
    /// one: none for a refined record, whose refinement asks of the value
    /// whole.
    #[must_use]
    pub fn fields_written_apart(self) -> Option<RecordId> {
        (self.unrefined().id == self.id)
            .then(|| self.laid_out_by())
            .flatten()
    }

    /// The record whose layout lays out a value of it, under its
    /// refinements, with its type arguments.
    #[must_use]
    pub fn laid_out_at(self) -> Option<(RecordId, &'t [TyId<V>])> {
        let record = self.unrefined().as_record()?;
        Some((record.of, &record.args))
    }

    /// The variant or subset `name` names of the enum it is, under its refinements.
    #[must_use]
    pub fn state_named(self, name: &Name, symbols: &Symbols) -> Option<Sym> {
        let of = self.unrefined().as_enum()?.of;
        symbols.state(of, name)
    }

    /// The enums, variants and sets of an enum's values whose names a name
    /// written alone where it is asked reads as.
    #[must_use]
    pub fn name_holders(self) -> Vec<NameHolder> {
        let mut found = Vec::new();
        let mut open = vec![self.peel()];
        while let Some(ty) = open.pop() {
            let mut sets = Vec::new();
            match ty.types.kind(ty.id) {
                TyForm::Enum(form) => found.push(NameHolder(NameHolderKind::Enum(form.of))),
                TyForm::Arm(form) => found.push(NameHolder(NameHolderKind::Arm(form.0))),
                TyForm::Sum(form) => open.extend(form.0.iter().rev().map(|arm| ty.at(*arm))),
                TyForm::Optional(form) => open.push(ty.at(form.0)),
                TyForm::Refined(form) => open.push(ty.at(form.of)),
                TyForm::Listed(form) => {
                    if form.kind.is_set() {
                        sets.push(form.of);
                    }
                }
                TyForm::Base(_)
                | TyForm::Quantity(_)
                | TyForm::Opaque(_)
                | TyForm::Record(_)
                | TyForm::None(_)
                | TyForm::Map(_)
                | TyForm::Tuple(_)
                | TyForm::Param(_)
                | TyForm::Ref(_)
                | TyForm::Met(_)
                | TyForm::Var(_)
                | TyForm::Error(_) => {}
            }
            while let Some(set) = sets.pop() {
                let of = self.at(set).peel().as_enum();
                found.extend(of.map(|of| NameHolder(NameHolderKind::Set(of.of))));
            }
        }
        found
    }

    /// The record or enum a value of it is, under refinements, optionals, lists and sets.
    #[must_use]
    pub fn holder(self) -> Option<Sym> {
        let ty = self.unrefined();
        let record = ty.as_record().map(|record| record.of.symbol());
        let holder = record.or_else(|| ty.as_enum().map(|of| of.of.symbol()));
        match (holder, ty.held()) {
            (Some(holder), _) => Some(holder),
            (None, Some(of)) => of.holder(),
            (None, None) => None,
        }
    }

    /// The variants its values are among, where it holds fewer than its
    /// enum's all, under its refinements.
    ///
    /// # Errors
    /// It is an error.
    pub fn held_variants(self) -> Result<Option<&'t [VariantId]>, Reported> {
        match self.form_by(|ty| Some(ty.as_enum()?.held.only())) {
            Ok(held) => Ok(held),
            Err(NotForm::Broken(why)) => Err(why),
            Err(NotForm::Other(_)) => Ok(None),
        }
    }

    /// Its values other than `none`: what its optional holds, under its
    /// refinements, and itself where it holds no `none`.
    #[must_use]
    pub fn without_none(self) -> Ty<'t, V> {
        self.unrefined().as_optional().unwrap_or(self)
    }

    /// Whether each of its values but `none` is one plain word of text: a
    /// text, an int, a bool, or a variant of an enum.
    #[must_use]
    pub fn plain_text(self) -> bool {
        let ty = self.without_none().unrefined();
        ty.as_enum().is_some()
            || matches!(
                ty.as_base(),
                Some(Base::Bool | Base::Chars(Chars::Text) | Base::Num(NumBase::Int))
            )
    }

    /// How many values of it are values of `asked`: all for the same type,
    /// as their bases say for two bases, and none for any other pair.
    #[must_use]
    pub fn shares_values(self, asked: TyId<V>) -> Shared {
        if self.id == asked {
            return Shared::Always;
        }
        match (self.as_base(), self.at(asked).as_base()) {
            (Some(had), Some(asked)) => had.shares_values(*asked),
            _ => Shared::Never,
        }
    }

    /// What a text written where it is asked is read as.
    #[must_use]
    pub fn text_read(self) -> TextRead<'t, V> {
        let asked = self.peel();
        if let Some(holes) = asked.template() {
            return TextRead::Template(holes);
        }
        let is = |arm: Ty<'t, V>, base: Base| arm.as_base() == Some(&base);
        let (text, path) = (Base::Chars(Chars::Text), Base::Chars(Chars::Path));
        match asked.as_sum() {
            Some(arms) => {
                let has_text = arms.iter().any(|arm| is(asked.at(*arm), text));
                let one_path = arms.iter().find(|arm| is(asked.at(**arm), path));
                match one_path {
                    Some(arm) if !has_text => TextRead::Path(*arm),
                    _ => TextRead::Text,
                }
            }
            None if is(asked, path) => TextRead::Path(asked.id),
            None => TextRead::Text,
        }
    }

    /// What `++` joins a value of it with: none where `++` joins nothing to it.
    #[must_use]
    pub fn concat(self) -> Option<Concat> {
        let inner = self.unrefined();
        if inner.as_base() == Some(&Base::Chars(Chars::Text)) {
            Some(Concat::Text)
        } else if inner.as_base() == Some(&Base::Chars(Chars::Path)) {
            Some(Concat::Path)
        } else if inner.collection().is_some_and(|(kind, _)| !kind.is_set()) {
            Some(Concat::List)
        } else if inner.template().is_some() {
            Some(Concat::Template)
        } else {
            None
        }
    }

    /// Whether `++` written where it is asked joins templates.
    #[must_use]
    pub fn joins_templates(self) -> bool {
        self.concat() == Some(Concat::Template)
    }

    /// What `x { f = v }` builds of a value of it: a value of its record,
    /// or the text of its template.
    #[must_use]
    pub fn fills(self) -> Fills<'t, V> {
        if let Some((of, args)) = self.laid_out_at() {
            return Fills::Record(of, args);
        }
        match self.unrefined().template() {
            Some(holes) => Fills::Template(holes),
            None => Fills::Neither,
        }
    }

    /// What the holes of a template over it name: the fields of its record
    /// (itself, or the element of a list or a set of it), the code's (a
    /// type parameter), an error, or nothing.
    #[must_use]
    pub fn holes_name(self) -> HolesName<V> {
        if self.as_param().is_some() {
            return HolesName::Code;
        }
        if let Some(why) = self.rests_on() {
            return HolesName::Broken(why.clone());
        }
        let element = self.collection().map_or(self, |(_, of)| of).unrefined();
        match element.as_record() {
            Some(record) => HolesName::Fields(record.of, record.args.clone()),
            None => HolesName::Nothing,
        }
    }

    /// How it reads on a flat surface, a command line or a query string:
    /// the form of what it holds beside `none`, and whether it may be none.
    #[must_use]
    pub fn flat(self) -> Flat {
        let optional = self.holds_none();
        let inner = self.without_none();
        let form = if inner.element().is_some() {
            FlatForm::Listed
        } else if inner.as_map().is_some() {
            FlatForm::Map
        } else if let Some(record) = inner.laid_out_by() {
            FlatForm::Record(record)
        } else {
            FlatForm::Scalar
        };
        Flat { form, optional }
    }

    /// What a value of it holds as members, and whether it is a list or a
    /// set, under its refinements.
    #[must_use]
    pub fn element(self) -> Option<(CollectionKind, TyId<V>)> {
        let (kind, of) = self.collection()?;
        Some((kind, of.id))
    }

    /// Whether `{}` written where it is asked is the empty map: it is a map.
    #[must_use]
    pub fn reads_empty_map(self) -> bool {
        self.peel().as_map().is_some()
    }

    /// The field `f` where it is a `member[f]`, alone or under optionals,
    /// under its refinements.
    #[must_use]
    pub fn member_field(self) -> Option<FieldId> {
        match self.peel().as_ref() {
            Some(RefTy::Member(field)) => Some(*field),
            Some(
                RefTy::Name(_)
                | RefTy::Kind(_)
                | RefTy::Type(_)
                | RefTy::Template(_)
                | RefTy::Condition
                | RefTy::Check,
            )
            | None => None,
        }
    }

    /// Whether a value of it is a node of some kinds: `KIND[…]`.
    #[must_use]
    pub fn asks_kinds(self) -> bool {
        matches!(self.peel().as_ref(), Some(RefTy::Kind(_)))
    }

    /// What a value of it names: a node, no node, or nothing.
    #[must_use]
    pub fn naming(self) -> Naming {
        match self.peel().as_ref().map(|of| of.value() == RefValue::Node) {
            Some(true) => Naming::Node,
            Some(false) => Naming::NoNode,
            None => Naming::Plain,
        }
    }

    /// Each interface it is, alone: none where it is no interface or meet.
    #[must_use]
    pub fn interfaces(self) -> Vec<Ty<'t, V>> {
        if self.met().is_none() {
            return Vec::new();
        }
        self.types
            .arms(self.id)
            .into_iter()
            .map(|arm| self.at(arm))
            .collect()
    }
}

impl Types<Infer> {
    /// The variable of this open arena `ty` is, where it is one.
    #[must_use]
    pub fn var_of(&self, ty: OpenTy) -> Option<Infer> {
        self.ty(ty).as_var().copied()
    }
}

impl Types {
    /// Whether no number of `had` is a value of the base type `asked`; none
    /// where two number arms of `had` share `asked`'s values differently.
    #[must_use]
    pub fn numbers_never(&self, had: TyId, asked: TyId) -> Option<bool> {
        let Some(asked) = self.ty(asked).unrefined().as_base().copied() else {
            return Some(false);
        };
        let mut said = None;
        for arm in self.ty(had).arms_of() {
            let Some(base) = arm.unrefined().as_base().copied() else {
                continue;
            };
            if base.num().is_none() {
                continue;
            }
            let shared = base.shares_values(asked);
            if said.is_some_and(|one| one != shared) {
                return None;
            }
            said = Some(shared);
        }
        Some(said == Some(Shared::Never))
    }
}

impl<V: TyVar> Types<V> {
    /// The records a value of `ty` names, through optionals, lists, sets
    /// and maps, under its refinements.
    #[must_use]
    pub fn records_reached(&self, ty: TyId<V>) -> Vec<RecordId> {
        let ty = self.ty(ty).unrefined();
        if let Some(record) = ty.as_record() {
            return vec![record.of];
        }
        if let Some(held) = ty.held() {
            return self.records_reached(held.id());
        }
        if let Some(map) = ty.as_map() {
            let mut all = self.records_reached(map.key);
            all.extend(self.records_reached(map.value));
            return all;
        }
        if let Some(elems) = ty.as_tuple() {
            let mut all = Vec::new();
            for &el in elems {
                all.extend(self.records_reached(el));
            }
            return all;
        }
        // A value of an interface names its provider by no type the step reads.
        Vec::new()
    }

    /// The enum `ty` is, under its refinements, cut into its values of
    /// `taken` and the rest: none where it is no enum. An enum that holds
    /// none of `taken` gives no taken part and itself as the rest.
    pub(crate) fn split_enum(
        &mut self,
        ty: TyId<V>,
        taken: &[VariantId],
        symbols: &Symbols,
    ) -> Option<EnumSplit<V>> {
        let TyForm::Enum(kinds::Enum { of, args, held }) = self.bare(ty).clone() else {
            return None;
        };
        let all = symbols.variants(of);
        let had = held.variants(of, symbols);
        let (cut, rest): (Vec<VariantId>, Vec<VariantId>) =
            had.iter().partition(|variant| taken.contains(variant));
        if cut.is_empty() {
            return Some(EnumSplit {
                taken: None,
                left: Some(ty),
            });
        }
        let args = args.into_vec();
        let left = (!rest.is_empty()).then(|| self.variants(of, args.clone(), rest, all));
        let taken = Some(self.variants(of, args, cut, all));
        Some(EnumSplit { taken, left })
    }

    /// The type of the values of `held` of `of`, at the type arguments the
    /// arm of `ty` that is `of` gives: none where no arm of it is `of`.
    pub(crate) fn of_variants(
        &mut self,
        ty: TyId<V>,
        of: EnumId,
        held: Vec<VariantId>,
        symbols: &Symbols,
    ) -> Option<TyId<V>> {
        let mut args = None;
        for arm in self.ty(ty).arms_of() {
            if let Some(enumerated) = arm.unrefined().as_enum()
                && enumerated.of == of
            {
                args = Some(enumerated.args.to_vec());
            }
        }
        Some(self.variants(of, args?, held, symbols.variants(of)))
    }

    /// The arms of `had` where it is a non-optional sum.
    #[must_use]
    pub fn sum_arms_of(&self, had: TyId<V>) -> Option<Vec<TyId<V>>> {
        let had = self.ty(had);
        let arms = had.arms_of();
        (arms.len() > 1 && !had.holds_none()).then(|| arms.into_iter().map(Ty::id).collect())
    }

    /// The sum of `kept`, or its one arm: none where it keeps none or every
    /// one of `arms`.
    pub(crate) fn kept_arms(&mut self, arms: &[TyId<V>], kept: Vec<TyId<V>>) -> Option<TyId<V>> {
        if kept.is_empty() || kept == arms {
            return None;
        }
        Some(self.sum(kept))
    }
}
