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
        todo!()
    }
}

// What carries a type that cannot fail leaves no variable unsolved.
impl From<Infallible> for Infer {
    fn from(never: Infallible) -> Infer {
        todo!()
    }
}

/// What may stand for a variable in a type: nothing, or the elaborator's.
pub trait TyVar: Clone + Ord {
    /// A kept type as a type of `types`.
    fn lift(types: &Types<Self>, id: TyId) -> TyId<Self>;
}

impl TyVar for NoVar {
    fn lift(_: &Types<NoVar>, id: TyId) -> TyId {
        todo!()
    }
}

impl TyVar for Infer {
    fn lift(types: &Types<Infer>, id: TyId) -> TyId<Infer> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Whether a name written where it is asked is resolved as the name of
    /// a node in scope: `NAME` or `KIND`. A `member` names a member of the
    /// record or enum its field names, which the name's own scope does not
    /// hold.
    pub(crate) const fn asks_a_name(&self) -> bool {
        todo!()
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
    fn part(_: TyId<V>, _: &mut dyn FnMut(P)) {
        todo!()
    }
}

impl<V> TyForm<V> {
    /// The one interface it is, with its arguments.
    pub(crate) fn as_interface(&self) -> Option<(InterfaceId, &[TyId<V>])> {
        todo!()
    }

    /// Whether it is an interface or a meet of them.
    pub(crate) fn is_met(&self) -> bool {
        todo!()
    }

    /// Whether it is an error.
    pub(crate) fn is_error(&self) -> bool {
        todo!()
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
        todo!()
    }
}

impl<V> TypeTable<V> {
    /// The place of the first kept type no layer of these lifts.
    fn lifted(&self) -> usize {
        todo!()
    }
}

impl<V> LayerEntries for TypeTable<V> {
    fn after(below: &TypeTable<V>) -> TypeTable<V> {
        todo!()
    }
}

impl<V> Owns<TyId<V>> for TypeTable<V> {
    fn holds(&self, id: TyId<V>) -> bool {
        todo!()
    }
}

/// The open layer that lifts a kept type is the one whose places hold it.
impl Owns<TyId> for TypeTable<Infer> {
    fn holds(&self, id: TyId) -> bool {
        todo!()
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
        todo!()
    }
}

impl MapVar<NoVar, Infer> for Lifting<'_> {
    type Err = Infallible;

    fn var(&mut self, var: &NoVar) -> Result<Infer, Infallible> {
        todo!()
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
        todo!()
    }
}

impl<V: TyVar, L> MapVar<V, V> for Rebuilding<'_, '_, V, L> {
    type Err = Infallible;

    fn var(&mut self, var: &V) -> Result<V, Infallible> {
        todo!()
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
        todo!()
    }
}

/// A builder makes each type it is asked.
impl<V: TyVar> Substitutes<V> for Types<V> {
    type Lacks = Infallible;

    fn table(&self) -> &Types<V> {
        todo!()
    }

    fn substituted(
        &mut self,
        ty: TyId<V>,
        params: &[TypeParamId],
        args: &[TyId<V>],
    ) -> Result<TyId<V>, Infallible> {
        todo!()
    }
}

/// A finished table finds only the types it holds.
impl Substitutes<NoVar> for &Types {
    type Lacks = ();

    fn table(&self) -> &Types {
        todo!()
    }

    fn substituted(&mut self, ty: TyId, params: &[TypeParamId], args: &[TyId]) -> Result<TyId, ()> {
        todo!()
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
        todo!()
    }
}

impl<V: TyVar> MapVar<V, V> for Finding<'_, '_, V> {
    type Err = ();

    fn var(&mut self, var: &V) -> Result<V, ()> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The first error `id` is or holds.
    #[must_use]
    pub fn find_error(&self, id: TyId<Infer>) -> Option<&Reported> {
        todo!()
    }

    /// The first variable the type `id` holds that `wanted` is true of.
    pub fn find_var(&self, id: TyId<Infer>, wanted: &dyn Fn(Infer) -> bool) -> Option<Infer> {
        todo!()
    }

    /// The variables numbered from `first` on, one for each of `count`.
    pub(crate) fn vars(&mut self, first: u32, count: usize) -> Vec<TyId<Infer>> {
        todo!()
    }

    /// A kept type's kind as one of this arena. What it holds was
    /// interned before it, so each id is known.
    fn lifted(&self, kind: &TyForm) -> TyForm<Infer> {
        todo!()
    }

    /// The type that is the variable `var`.
    pub(crate) fn var(&mut self, var: Infer) -> TyId<Infer> {
        todo!()
    }
}

impl<V: TyVar> Types<V> {
    /// Sets the declared std records for reference types so printing reads
    /// each record's declared name.
    pub(crate) fn set_refs(&mut self, refs: RefRecords) {
        todo!()
    }

    /// The declared name of the std record for `of`, read from `symbols`.
    fn ref_name<'s>(&self, of: &RefTy<V>, symbols: &'s Symbols) -> &'s str {
        todo!()
    }

    /// What the type `id` is, of this table or of the one it goes on from.
    ///
    /// # Panics
    /// `id` came from the types of another design that held more.
    #[must_use]
    pub fn kind(&self, id: TyId<V>) -> &TyForm<V> {
        todo!()
    }

    /// The type `id` names, read through its view.
    #[must_use]
    pub fn ty(&self, id: TyId<V>) -> Ty<'_, V> {
        todo!()
    }

    /// Every type of the layers this table keeps, in the order interned.
    /// A design's table gives the design's types, and not std's.
    pub(crate) fn ids(&self) -> impl Iterator<Item = TyId<V>> + use<V> {
        todo!()
    }

    /// The type under the refinements of `ty`.
    #[must_use]
    pub fn unrefined(&self, ty: TyId<V>) -> TyId<V> {
        todo!()
    }

    /// What the type under the refinements of `ty` is.
    #[must_use]
    pub(crate) fn bare(&self, ty: TyId<V>) -> &TyForm<V> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The id of `kind`, where this table or the one it goes on from holds it.
    fn known(&self, kind: &TyForm<V>) -> Option<TyId<V>> {
        todo!()
    }

    /// The truth type, where the table holds it: what a function with no
    /// result gives.
    #[must_use]
    pub fn truth_ty(&self) -> Option<TyId<V>> {
        todo!()
    }

    /// The type of the record `of` with no arguments, where the table holds
    /// it: an attribute's type.
    #[must_use]
    pub fn record_ty(&self, of: RecordId) -> Option<TyId<V>> {
        todo!()
    }

    /// The type the record, enum, opaque type or interface `of` declares with no
    /// type arguments, where a line of the design is of it.
    pub(crate) fn declared_ty(&self, of: Sym) -> Option<TyId<V>> {
        todo!()
    }

    /// The type each arm of the interface or meet `ty` is, alone: each was
    /// built before the meet that holds it.
    pub(crate) fn arms(&self, ty: TyId<V>) -> Vec<TyId<V>> {
        todo!()
    }

    fn intern(&mut self, kind: TyForm<V>) -> TyId<V> {
        todo!()
    }

    /// The type that is the error `why`.
    pub fn error(&mut self, why: Reported) -> TyId<V> {
        todo!()
    }

    /// The type of the base `base`.
    pub fn base(&mut self, base: Base) -> TyId<V> {
        todo!()
    }

    /// A number of a unit, where `root` is the unit its unit counts in.
    pub fn quantity(&mut self, root: UnitId) -> TyId<V> {
        todo!()
    }

    /// The opaque type `of`.
    pub fn opaque(&mut self, of: AliasId) -> TyId<V> {
        todo!()
    }

    /// The record `of` with `args`, one for each of its parameters: the
    /// caller has counted them.
    pub fn record(&mut self, of: RecordId, args: Vec<TyId<V>>) -> TyId<V> {
        todo!()
    }

    /// The first of `parts` that is an error, which takes the place of
    /// what holds it (set 134).
    fn first_error(&self, parts: impl IntoIterator<Item = TyId<V>>) -> Option<TyId<V>> {
        todo!()
    }

    /// The type `kind`, or the first of its parts that is an error: an
    /// error takes the place of what holds it, so no type that is not an
    /// error holds one.
    fn built(&mut self, kind: TyForm<V>) -> TyId<V> {
        todo!()
    }

    /// The enum `of` with `args`, holding `held` of its variants.
    fn held(&mut self, of: EnumId, args: Vec<TyId<V>>, held: EnumHeld) -> TyId<V> {
        todo!()
    }

    /// The variants `only` of the enum `of`, whose variants are `all`.
    pub fn variants(
        &mut self,
        of: EnumId,
        args: Vec<TyId<V>>,
        mut only: Vec<VariantId>,
        all: &[VariantId],
    ) -> TyId<V> {
        todo!()
    }

    /// The enum `of` whole, with `args`, one for each of its parameters.
    pub fn enumerated(&mut self, of: EnumId, args: Vec<TyId<V>>) -> TyId<V> {
        todo!()
    }

    /// The type of the arm that is `variant` alone.
    pub fn arm(&mut self, variant: VariantId) -> TyId<V> {
        todo!()
    }

    /// The type of `none`.
    pub fn none(&mut self) -> TyId<V> {
        todo!()
    }

    /// `of?`. An optional and `none` are optional already, and so is a
    /// refinement of one.
    pub fn optional(&mut self, of: TyId<V>) -> TyId<V> {
        todo!()
    }

    /// The list or the set of `of`.
    pub(crate) fn collection(&mut self, kind: CollectionKind, of: TyId<V>) -> TyId<V> {
        todo!()
    }

    /// The type `list[of]`.
    pub fn list(&mut self, of: TyId<V>) -> TyId<V> {
        todo!()
    }

    /// The type `set[of]`.
    pub fn set(&mut self, of: TyId<V>) -> TyId<V> {
        todo!()
    }

    /// The type `map[key, value]`.
    pub fn map(&mut self, key: TyId<V>, value: TyId<V>) -> TyId<V> {
        todo!()
    }

    /// The tuple type `(elems[0], elems[1], ...)`.
    pub fn tuple(&mut self, elems: Vec<TyId<V>>) -> TyId<V> {
        todo!()
    }

    /// The sum of `arms`: flat, each arm once, the arm itself when one
    /// is left. An optional arm or `none` makes the whole optional, and an
    /// arm that is an error is the sum.
    pub fn sum(&mut self, arms: impl IntoIterator<Item = TyId<V>>) -> TyId<V> {
        todo!()
    }

    /// The type parameter `param`.
    pub fn param(&mut self, param: TypeParamId) -> TyId<V> {
        todo!()
    }

    /// The values of `of` that `refine` holds of.
    pub fn refined(&mut self, of: TyId<V>, refine: RefineId) -> TyId<V> {
        todo!()
    }

    /// `NAME[…]` of the records `of`, as `layouts` lays them out. A
    /// record that takes from another of them is left out: its values are
    /// named already, so two such types that name the same values are one
    /// type.
    pub(crate) fn names(&mut self, mut of: Vec<RecordId>, layouts: &Layouts) -> TyId<V> {
        todo!()
    }

    /// `NAME`, any node by its name.
    pub fn any_name(&mut self) -> TyId<V> {
        todo!()
    }

    /// `KIND[K]`, a node of the kind `kind`.
    pub fn of_kind(&mut self, kind: NodeKind) -> TyId<V> {
        todo!()
    }

    /// `TYPE[T]`, the type `of` as a value.
    pub fn type_value(&mut self, of: TyId<V>) -> TyId<V> {
        todo!()
    }

    /// The reference type `of`.
    pub fn reference(&mut self, of: RefTy<V>) -> TyId<V> {
        todo!()
    }

    /// The interface `of` with `args`, one for each of its parameters.
    pub fn interface(&mut self, of: InterfaceId, args: Vec<TyId<V>>) -> TyId<V> {
        todo!()
    }

    /// The meet of `arms`, each an interface or a meet of them: in the
    /// order of their ids, each once, and one arm alone where only one is
    /// left. The caller has left out each arm another arm includes.
    pub(crate) fn meet(&mut self, arms: impl IntoIterator<Item = TyId<V>>) -> TyId<V> {
        todo!()
    }

    /// `ty` with each of `params` replaced by the type of `args` at its place.
    pub fn subst(&mut self, ty: TyId<V>, params: &[TypeParamId], args: &[TyId<V>]) -> TyId<V> {
        todo!()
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
        todo!()
    }

    /// The type of `member` read of a value of the record `of` at `args`.
    pub(crate) fn record_field_ty(
        &mut self,
        sigs: Signatures<'_>,
        (of, args): (RecordId, &[TyId<V>]),
        member: &LayoutMember<FieldId, RecordId>,
    ) -> TyId<V> {
        todo!()
    }

    /// The type `member`'s own line states, or the error type of its fault.
    fn stated_of(
        &mut self,
        sigs: Signatures<'_>,
        member: &LayoutMember<FieldId, RecordId>,
    ) -> Result<TyId<V>, TyId<V>> {
        todo!()
    }

    /// `ty` with each variable replaced by what `by` says stands for it.
    pub(crate) fn rebuild(&mut self, ty: TyId<V>, by: &impl Solved<V>) -> TyId<V> {
        todo!()
    }

    /// `ty` with each type parameter and variable replaced by what
    /// `leaf` says stands for it.
    pub(crate) fn rebuild_leaves(&mut self, ty: TyId<V>, leaf: &impl TyLeaf<V>) -> TyId<V> {
        todo!()
    }

    /// The type `kind` is, through the builder that gives its form its one
    /// shape.
    pub(crate) fn make(&mut self, kind: TyForm<V>) -> TyId<V> {
        todo!()
    }

    /// The interface `provision` states, at its arguments, as a message
    /// cites it: its owner where its signature is a fault.
    #[must_use]
    pub fn provision_said(&self, sigs: Signatures<'_>, provision: ProvisionId) -> CitedText<Cited> {
        todo!()
    }

    /// The type as a message says it, with each declared design name cited by path.
    #[must_use]
    pub fn said(&self, id: TyId<V>, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }

    fn said_ref(&self, of: &RefTy<V>, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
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
        todo!()
    }

    /// The text kind, none otherwise.
    #[must_use]
    pub(crate) const fn chars(self) -> Option<Chars> {
        todo!()
    }

    /// Whether `min` and `max` order its values as they are: a bool or a text.
    #[must_use]
    pub(crate) const fn ordered(self) -> bool {
        todo!()
    }

    /// Whether its values are written as characters.
    #[must_use]
    pub(crate) const fn written(self) -> bool {
        todo!()
    }

    /// Which of its values are values of `asked`: a text is a path and a
    /// path a text, and numbers as [`NumBase`] says.
    pub(crate) fn shares_values(self, asked: Base) -> Shared {
        todo!()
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
        todo!()
    }

    /// Whether it holds `variant`, of the enum these are held of.
    #[must_use]
    pub(crate) fn holds(&self, variant: VariantId) -> bool {
        todo!()
    }

    /// The variants it holds where it holds some, none where it holds all.
    #[must_use]
    pub(crate) fn only(&self) -> Option<&[VariantId]> {
        todo!()
    }

    /// Whether it shares a variant with `other`, of the same enum.
    #[must_use]
    pub(crate) fn shares(&self, other: &EnumHeld) -> bool {
        todo!()
    }

    /// Whether every variant it holds is one `within` holds, of the same enum.
    #[must_use]
    pub(crate) fn within(&self, within: &EnumHeld) -> bool {
        todo!()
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
        todo!()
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
        todo!()
    }
}

impl<V> Copy for Ty<'_, V> {}

impl<'t, V: TyVar> Ty<'t, V> {
    /// The type `id` of the same arena.
    pub(crate) const fn at(self, id: TyId<V>) -> Ty<'t, V> {
        todo!()
    }

    /// Its id.
    #[must_use]
    pub fn id(self) -> TyId<V> {
        todo!()
    }

    /// The type under its refinements.
    #[must_use]
    pub fn unrefined(self) -> Ty<'t, V> {
        todo!()
    }

    /// The type under every optional and every refinement (set 130).
    #[must_use]
    pub fn peel(self) -> Ty<'t, V> {
        todo!()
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
        todo!()
    }

    /// What a value of it holds where it holds others: `T?`, a list, a
    /// set, and a refinement of one. The four memberships the walks name
    /// are this one.
    #[must_use]
    pub(crate) fn held(self) -> Option<Ty<'t, V>> {
        todo!()
    }

    /// The collection it is under its refinements, and its member type (set 133).
    #[must_use]
    pub(crate) fn collection(self) -> Option<(CollectionKind, Ty<'t, V>)> {
        todo!()
    }

    /// The interfaces it is, one or a meet.
    #[must_use]
    pub(crate) fn met(self) -> Option<&'t kinds::Met<V>> {
        todo!()
    }

    /// Whether a value of it names a node: `NAME` or `KIND`.
    #[must_use]
    pub fn names_a_node(self) -> bool {
        todo!()
    }

    /// Whether a name written where it is asked is resolved as the name of
    /// a node in scope: `NAME` or `KIND`.
    pub fn asks_a_name(self) -> bool {
        todo!()
    }

    /// Whether a path written where it is asked names a check kind or code.
    #[must_use]
    pub fn asks_check(self) -> bool {
        todo!()
    }

    /// Whether an expression asked as it is read as a type: `TYPE`, or an error.
    #[must_use]
    pub fn reads_as_type(self) -> bool {
        todo!()
    }

    /// Whether it or a part of it is a type parameter.
    #[must_use]
    pub fn reads_param(self) -> bool {
        todo!()
    }

    /// Each type parameter that stands in it, in order, as often as it does.
    pub(crate) fn params(self) -> Vec<TypeParamId> {
        todo!()
    }

    /// Whether a refinement stands in it: itself, or a type it is built
    /// of. A refinement inside `TYPE[P]` or `template[R]` belongs to the
    /// type it names, so it refines no reference type.
    #[must_use]
    pub fn refined_within(self) -> bool {
        todo!()
    }

    /// Whether `min` and `max` order its values as they are: a text, a
    /// bool or an enum.
    #[must_use]
    pub fn orders_as_key(self) -> bool {
        todo!()
    }

    /// Whether it is the arm that holds `variant`: its enum's subset that
    /// holds it, or the arm that is it.
    #[must_use]
    pub fn holds_variant(self, variant: VariantId, symbols: &Symbols) -> bool {
        todo!()
    }

    /// The holes of a template type.
    #[must_use]
    pub(crate) fn template(self) -> Option<&'t Holes<V>> {
        todo!()
    }

    /// The base type, none for any other form.
    #[must_use]
    pub(crate) fn as_base(self) -> Option<&'t Base> {
        todo!()
    }

    /// The record, none for any other form.
    #[must_use]
    pub(crate) fn as_record(self) -> Option<&'t kinds::RecordOf<V>> {
        todo!()
    }

    /// The enum, none for any other form.
    #[must_use]
    pub(crate) fn as_enum(self) -> Option<&'t kinds::Enum<V>> {
        todo!()
    }

    /// What the optional holds, none for any other form.
    #[must_use]
    pub(crate) fn as_optional(self) -> Option<Ty<'t, V>> {
        todo!()
    }

    /// The map, none for any other form.
    #[must_use]
    pub(crate) fn as_map(self) -> Option<&'t kinds::Map<V>> {
        todo!()
    }

    /// The tuple's element types, none for any other form.
    #[must_use]
    pub fn as_tuple(self) -> Option<&'t [TyId<V>]> {
        todo!()
    }

    /// Declaration symbols at the head of this type (after peeling refinements):
    /// record, enum, opaque alias, variant arm, or interface meet arms.
    #[must_use]
    pub fn head_syms(self) -> Vec<Sym> {
        todo!()
    }

    /// Every declaration symbol referenced anywhere inside this type tree
    /// (excluding `RefineId`, which is not a declaration [`Sym`]).
    #[must_use]
    pub fn referenced_syms(self) -> Vec<Sym> {
        todo!()
    }

    /// The sum's arms, none for any other form.
    #[must_use]
    pub(crate) fn as_sum(self) -> Option<&'t [TyId<V>]> {
        todo!()
    }

    /// The parameter, none for any other form.
    #[must_use]
    pub(crate) fn as_param(self) -> Option<TypeParamId> {
        todo!()
    }

    /// The reference type, none for any other form.
    #[must_use]
    pub(crate) fn as_ref(self) -> Option<&'t RefTy<V>> {
        todo!()
    }

    /// The variable, none for any other form.
    #[must_use]
    pub(crate) fn as_var(self) -> Option<&'t V> {
        todo!()
    }

    /// The error it is, which a term of it carries in place of a report of
    /// its own, none for a type.
    #[must_use]
    pub fn rests_on(self) -> Option<&'t Reported> {
        todo!()
    }

    /// The types a value of it that is not `none` may be of, under its
    /// refinements: each arm of a sum, each of what an optional holds, or
    /// itself. `none` is a value of it where [`Ty::holds_none`] says so.
    #[must_use]
    pub fn arms_of(self) -> Vec<Ty<'t, V>> {
        todo!()
    }

    /// Whether a pattern that tests `of` takes a value at it, as an arm of
    /// a sum, under its refinements: the one answer both evaluators read
    /// of the arm a pattern on a sum reaches.
    #[must_use]
    pub fn arm_takes(self, of: ArmPattern, symbols: &Symbols) -> bool {
        todo!()
    }

    /// Whether a value of `variant` is of it: an arm of it holds the
    /// variant, as [`Ty::holds_variant`] says.
    #[must_use]
    pub fn takes_variant(self, variant: VariantId, symbols: &Symbols) -> bool {
        todo!()
    }

    /// The record whose fields are the holes of a template over it: itself,
    /// or each element of a list or a set of it, under refinements. None
    /// where no record stands behind the holes.
    pub(crate) fn holes_record(self) -> Option<&'t kinds::RecordOf<V>> {
        todo!()
    }

    /// Whether `none` is a value of it, under its refinements: it is an
    /// optional.
    #[must_use]
    pub fn holds_none(self) -> bool {
        todo!()
    }

    /// The one arm of it whose collection, under refinements, is of the
    /// kind `kind`, where exactly one is: an arm of a sum, of what an
    /// optional holds, or itself (set 131), with the type it holds.
    #[must_use]
    pub fn collection_arm(self, kind: CollectionKind) -> Option<(Ty<'t, V>, TyId<V>)> {
        todo!()
    }

    /// The one arm of it that is a map, under refinements, where exactly one is:
    /// an arm of a sum, of what an optional holds, or itself, with its key and value types.
    #[must_use]
    pub fn map_arm(self) -> Option<(Ty<'t, V>, TyId<V>, TyId<V>)> {
        todo!()
    }

    /// The one arm of it that is a tuple of length `arity`, under refinements, where exactly one
    /// is: an arm of a sum, of what an optional holds, or itself, with its element types.
    #[must_use]
    pub fn tuple_arm(self, arity: usize) -> Option<(Ty<'t, V>, &'t [TyId<V>])> {
        todo!()
    }

    /// The refinement, none for any other form.
    pub(crate) fn as_refined(self) -> Option<&'t kinds::Refined<V>> {
        todo!()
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
        todo!()
    }

    /// The variant or subset of the name `name` the holder gives, where it gives one.
    #[must_use]
    pub fn member(self, name: &Name, symbols: &Symbols) -> Option<Sym> {
        todo!()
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
        todo!()
    }

    /// The unrefined, unparameterized record this type is: the record whose
    /// values a `NAME[R]` reference to a node of this type names.
    #[must_use]
    pub fn named_record(self) -> Option<RecordId> {
        todo!()
    }

    /// The record whose fields a write of a whole value of it writes one by
    /// one: none for a refined record, whose refinement asks of the value
    /// whole.
    #[must_use]
    pub fn fields_written_apart(self) -> Option<RecordId> {
        todo!()
    }

    /// The record whose layout lays out a value of it, under its
    /// refinements, with its type arguments.
    #[must_use]
    pub fn laid_out_at(self) -> Option<(RecordId, &'t [TyId<V>])> {
        todo!()
    }

    /// The variant or subset `name` names of the enum it is, under its refinements.
    #[must_use]
    pub fn state_named(self, name: &Name, symbols: &Symbols) -> Option<Sym> {
        todo!()
    }

    /// The enums, variants and sets of an enum's values whose names a name
    /// written alone where it is asked reads as.
    #[must_use]
    pub fn name_holders(self) -> Vec<NameHolder> {
        todo!()
    }

    /// The record or enum a value of it is, under refinements, optionals, lists and sets.
    #[must_use]
    pub fn holder(self) -> Option<Sym> {
        todo!()
    }

    /// The variants its values are among, where it holds fewer than its
    /// enum's all, under its refinements.
    ///
    /// # Errors
    /// It is an error.
    pub fn held_variants(self) -> Result<Option<&'t [VariantId]>, Reported> {
        todo!()
    }

    /// Its values other than `none`: what its optional holds, under its
    /// refinements, and itself where it holds no `none`.
    #[must_use]
    pub fn without_none(self) -> Ty<'t, V> {
        todo!()
    }

    /// Whether each of its values but `none` is one plain word of text: a
    /// text, an int, a bool, or a variant of an enum.
    #[must_use]
    pub fn plain_text(self) -> bool {
        todo!()
    }

    /// How many values of it are values of `asked`: all for the same type,
    /// as their bases say for two bases, and none for any other pair.
    #[must_use]
    pub fn shares_values(self, asked: TyId<V>) -> Shared {
        todo!()
    }

    /// What a text written where it is asked is read as.
    #[must_use]
    pub fn text_read(self) -> TextRead<'t, V> {
        todo!()
    }

    /// What `++` joins a value of it with: none where `++` joins nothing to it.
    #[must_use]
    pub fn concat(self) -> Option<Concat> {
        todo!()
    }

    /// Whether `++` written where it is asked joins templates.
    #[must_use]
    pub fn joins_templates(self) -> bool {
        todo!()
    }

    /// What `x { f = v }` builds of a value of it: a value of its record,
    /// or the text of its template.
    #[must_use]
    pub fn fills(self) -> Fills<'t, V> {
        todo!()
    }

    /// What the holes of a template over it name: the fields of its record
    /// (itself, or the element of a list or a set of it), the code's (a
    /// type parameter), an error, or nothing.
    #[must_use]
    pub fn holes_name(self) -> HolesName<V> {
        todo!()
    }

    /// How it reads on a flat surface, a command line or a query string:
    /// the form of what it holds beside `none`, and whether it may be none.
    #[must_use]
    pub fn flat(self) -> Flat {
        todo!()
    }

    /// What a value of it holds as members, and whether it is a list or a
    /// set, under its refinements.
    #[must_use]
    pub fn element(self) -> Option<(CollectionKind, TyId<V>)> {
        todo!()
    }

    /// Whether `{}` written where it is asked is the empty map: it is a map.
    #[must_use]
    pub fn reads_empty_map(self) -> bool {
        todo!()
    }

    /// The field `f` where it is a `member[f]`, alone or under optionals,
    /// under its refinements.
    #[must_use]
    pub fn member_field(self) -> Option<FieldId> {
        todo!()
    }

    /// Whether a value of it is a node of some kinds: `KIND[…]`.
    #[must_use]
    pub fn asks_kinds(self) -> bool {
        todo!()
    }

    /// What a value of it names: a node, no node, or nothing.
    #[must_use]
    pub fn naming(self) -> Naming {
        todo!()
    }

    /// Each interface it is, alone: none where it is no interface or meet.
    #[must_use]
    pub fn interfaces(self) -> Vec<Ty<'t, V>> {
        todo!()
    }
}

impl Types<Infer> {
    /// The variable of this open arena `ty` is, where it is one.
    #[must_use]
    pub fn var_of(&self, ty: OpenTy) -> Option<Infer> {
        todo!()
    }
}

impl Types {
    /// Whether no number of `had` is a value of the base type `asked`; none
    /// where two number arms of `had` share `asked`'s values differently.
    #[must_use]
    pub fn numbers_never(&self, had: TyId, asked: TyId) -> Option<bool> {
        todo!()
    }
}

impl<V: TyVar> Types<V> {
    /// The records a value of `ty` names, through optionals, lists, sets
    /// and maps, under its refinements.
    #[must_use]
    pub fn records_reached(&self, ty: TyId<V>) -> Vec<RecordId> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The arms of `had` where it is a non-optional sum.
    #[must_use]
    pub fn sum_arms_of(&self, had: TyId<V>) -> Option<Vec<TyId<V>>> {
        todo!()
    }

    /// The sum of `kept`, or its one arm: none where it keeps none or every
    /// one of `arms`.
    pub(crate) fn kept_arms(&mut self, arms: &[TyId<V>], kept: Vec<TyId<V>>) -> Option<TyId<V>> {
        todo!()
    }
}
