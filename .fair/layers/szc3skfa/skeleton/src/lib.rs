//! Types: what a type is, the one relation between two types, what each
//! declaration says its type is, and what a type asks of a value. The
//! layer [`SignedFiles`] holds them and answers a later layer's questions
//! of them. A kept type is made by the [`read::Reader`] alone: it reads a
//! written type, closes an open one into the kept arena, and makes the
//! error a term rests on. An open type is made in an arena the layer opens.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

use std::cell::Cell;
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::{Arc, OnceLock};

use fair_base::{Cited, CitedText, FolderPath, Name};
use fair_lang_base::{Diagnosed, Diags, Leaf, MapParts, MapVar, Reported, Span, error_code};
use fair_lang_derive::Layers;
use fair_syntax::{Expr, Node, NodeRef, Otherwise};

use fair_core_ids::{Ground, Layered, MapStageId, NoIds, Settled, Settles, TableBase};
use fair_names::declare::ToSign;
use fair_names::layer::{DeclaredFiles, Files};
use fair_names::layout::asked::MemberKey;
use fair_names::layout::{LaidOut, LayoutMember, Layouts};
use fair_names::scope::missing::Miss;
use fair_names::scope::{Instance, Named, Resolution};
use fair_names::standard::StdError;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    AnswerId, ConstId, EnumId, FieldId, Generic, Group as _, Holder, InterfaceId, MachineId, OpId,
    ParamId, RecordId, Sym, Symbols, TypeParamId, UnitId, ValueId, VariantId,
};

pub mod asks;
pub mod codes;
pub mod fit;
pub mod kind;
pub mod member;
pub mod num;
mod place;
pub mod provide;
pub mod read;
pub mod role;
pub mod signs;
mod streams;
pub mod taken;
pub mod ways;

use signs::Signs;
pub(crate) use signs::{SigTables, SignTable};
use streams::Flow;

use asks::{Ask, Records, RefineId, Shapes};
use codes::TypesCode;
use fit::{Answer, Apart, Fit, Mismatch, Waits};
use kind::{
    Holes, HolesName, Infer, NoVar, OpenTy, OpenTypes, RefTy, Solved, TextRead, TyForm, TyId, Types,
};
use provide::Provisions;
use read::{Reader, Signing};
use role::TypeRoles;
use taken::Substitutes as _;
use ways::{Listing, Unlisted};

/// What an op takes or gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub struct OpValue {
    /// The type of each value.
    pub ty: TyId,
    /// Whether it is one value or a stream.
    pub(crate) flow: Flow,
}

/// What the signature of a declaration a value defines, in the shape its
/// kind's [`SymbolFacts::Sig`](crate::SymbolFacts::Sig) names, says of
/// that value.
pub trait SigFacts {
    /// The parameters a definition of the declaration binds, in order,
    /// and what it gives: its type, or a function's result. With no
    /// result it says whether something holds.
    fn defined(&self) -> (&[ParamId], Option<TyId>);
}

/// The type of a const or a field, which its value or default gives.
impl SigFacts for TyId {
    fn defined(&self) -> (&[ParamId], Option<TyId>) {
        todo!()
    }
}

impl SigFacts for FnSig {
    fn defined(&self) -> (&[ParamId], Option<TyId>) {
        todo!()
    }
}

impl SigFacts for MethodSig {
    fn defined(&self) -> (&[ParamId], Option<TyId>) {
        todo!()
    }
}

/// What a function or an effect states.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct FnSig {
    /// Its parameters in order, each with a type of its own.
    pub params: Vec<ParamId>,
    /// What it gives. With none written, a function says whether
    /// something holds and an effect gives nothing.
    pub result: Option<TyId>,
}

/// What an inherent op on a record, enum, or type states.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct MethodSig {
    /// Its parameters in order, each with a type of its own.
    /// When `has_receiver` is true, `params[0]` is `self` with the enclosing type.
    pub params: Vec<ParamId>,
    /// Whether `params[0]` is the implicit `self` receiver parameter.
    pub has_receiver: bool,
    /// What it gives. With none written, a pure op returns `bool` and a framed op returns nothing.
    pub result: Option<TyId>,
    /// Whether this op declares a stateful frame (`reads`/`writes`).
    pub framed: bool,
}

/// One parameter an op takes: its optional written name and its value type.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct OpParam {
    /// The parameter's written name, if any (always `None` for a single unnamed input).
    pub name: Option<Name>,
    /// The value type and stream flag.
    pub value: OpValue,
}

impl OpParam {
    /// The local name that binds this parameter inside rules, provisions, and transitions.
    #[must_use]
    pub fn local_name(&self) -> Name {
        todo!()
    }
}

/// What an op states.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct OpSig {
    /// What it takes, in order. Empty: it takes nothing.
    pub inputs: Box<[OpParam]>,
    /// What it answers with: the type written, the variants written in
    /// place, or the sum of both.
    pub result: Option<OpValue>,
    /// Whether its line reads `this`.
    pub(crate) reads_this: bool,
    /// What it changes, in the order written.
    pub writes: Box<[OpPlace]>,
}

impl OpSig {
    /// Whether a step makes a call of it, since its line reads `this` or
    /// writes. One made is called as an effect is; any other is a function
    /// of `this` and `inputs`.
    #[must_use]
    pub fn made(&self) -> bool {
        todo!()
    }

    /// Whether a call of it changes a place.
    #[must_use]
    pub fn writes(&self) -> bool {
        todo!()
    }

    /// What it takes where it takes exactly one input.
    #[must_use]
    pub fn one_input(&self) -> Option<&OpParam> {
        todo!()
    }
}

/// What a provision states: the interface a type provides, at its type
/// arguments, and the type that provides it at its own type parameters.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct ProvisionSig {
    /// The interface at its arguments, a `TyForm::Met`.
    pub interface: TyId,
    /// The type that provides it.
    pub provider: TyId,
}

/// What a provider's definition states: the op it defines.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub struct AnswerSig {
    /// The op.
    pub op: OpId,
}

/// What a machine states.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct MachineSig {
    /// The type of the events it steps on, when it accepts enum events.
    pub on: Option<TyId>,
    /// What its own line declares of its state.
    ///
    /// # Errors
    /// The state names nothing, or is of no enum. Every state the
    /// machine's lines name rests on this one error.
    pub line: Result<MachineLine, Reported>,
    /// The type of the instance it runs over, whose fields its lines
    /// read: what its state is a field of. `None` where its state is a
    /// var of its own.
    pub instance: Option<TyId>,
    /// The collection it runs an instance for each member of, `for t ∈
    /// tasks`, as the var and the fields read of it, where it names one.
    pub each: Option<(StatePlace, Box<[FieldId]>)>,
    /// The machine it refines, where its line names one.
    pub refines: Option<MachineId>,
    /// What the names its lines read bare read of its instance, decided
    /// once at signing; [`Signatures::reads`] gives it.
    pub(crate) reads: Instance,
}

impl MachineSig {
    /// The enum of its states, or the error its line holds.
    ///
    /// # Errors
    /// The error its line holds.
    pub fn states(&self) -> Result<EnumId, Reported> {
        todo!()
    }
}

/// What a declared value states, with the stage that settled it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum ValueSig {
    /// Its line states its record, which takes no type arguments.
    Stated(TyId),
    /// Its record takes type arguments, or does not resolve, and the
    /// stage that types expressions solved them from its items.
    Solved(TyId),
}

impl ValueSig {
    /// The type of the value.
    #[must_use]
    pub(crate) const fn ty(self) -> TyId {
        todo!()
    }
}

/// A signature that signing states whole for every line that reads, so
/// a read once signing is done finds it. A declared value's is not one:
/// the stage that types expressions solves some.
pub trait SignedWhole {}

impl SignedWhole for TyId {}
impl SignedWhole for FnSig {}
impl SignedWhole for MethodSig {}
impl SignedWhole for OpSig {}
impl SignedWhole for MachineSig {}
impl SignedWhole for ProvisionSig {}
impl SignedWhole for AnswerSig {}

/// The signature of a kind that states no type: there is none to ask for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Unsigned {}

/// What a machine's own line declares, each name resolved.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct MachineLine {
    /// The enum of its states.
    pub states: EnumId,
    /// The place its state is held in, none where it is a field of the
    /// machine's own instance.
    pub root: Option<StatePlace>,
    /// The fields read of the root to reach the state, outermost first.
    pub fields: Box<[FieldId]>,
    /// The type its state is declared of.
    pub ty: TyId,
    /// Its initial state.
    pub initial: Result<StateSet, Reported>,
    /// The states no step leaves.
    pub terminal: Result<Box<[VariantId]>, Reported>,
    /// What it answers an event no case takes with, where it says.
    pub otherwise: Option<Otherwise>,
}

impl MachineLine {
    /// The instance the machine runs over, where its state is held in a
    /// var or the store: that place, and the fields read of it up to the
    /// last, which reads the state. None where its state is held in the
    /// machine's own instance.
    #[must_use]
    pub fn runs_over(&self) -> Option<(StatePlace, &[FieldId])> {
        todo!()
    }
}

/// The type each declaration states, by its symbol, and the type each
/// type written is, by its expression. A design's go on from std's,
/// which are read and not copied.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct Sigs {
    stated: Stated,
    written: Settled<WrittenTy>,
}

/// The layers of the types declarations state.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
#[layers(on)]
struct Stated(Layered<SigTable>);

/// The types one layer's declarations state.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct SigTable {
    stated: SigTables,
    /// The type of a field a variant takes through a spread, at the enum's
    /// own parameters, where it differs from the type its record states.
    spread_fields: BTreeMap<(VariantId, FieldId), TyId>,
}

impl NoIds for SigTable {}

/// The type an expression a declaration writes is, which a later write
/// at the same node replaces.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
struct WrittenTy(TyId);

impl Settles for WrittenTy {
    fn twice(&self, later: Self, _at: Span) -> Self {
        todo!()
    }
}

impl Sigs {
    /// The first tables of signatures over what `base` stands on.
    fn start(base: &TableBase<TypesGround>) -> Sigs {
        todo!()
    }

    /// A new layer over both tables, for the next stage's additions.
    fn on(self) -> Sigs {
        todo!()
    }

    /// What the declaration `of` states, where a stage has stated it:
    /// the reader's while it signs, before every line is read.
    fn get<V: SignTable>(&self, of: V) -> Option<&V::Sig> {
        todo!()
    }

    /// The type the expression at `node` writes, where a declaration
    /// writes a type there.
    pub(crate) fn written(&self, node: NodeRef) -> Option<TyId> {
        todo!()
    }

    /// The type of the field `field` the variant `variant` takes through a
    /// spread, at the enum's own parameters, where it differs from the
    /// type its record states.
    fn spread_field(&self, variant: VariantId, field: FieldId) -> Option<TyId> {
        todo!()
    }

    /// Says the variant `variant` takes `field` through a spread as `ty`.
    fn state_spread_field(&mut self, variant: VariantId, field: FieldId, ty: TyId) {
        todo!()
    }

    /// Says the declaration `of` states `sig`, in the shape its kind states.
    fn state<V: SignTable>(&mut self, of: V, sig: V::Sig) {
        todo!()
    }

    /// Settles that the expression at `node`, written at `at`, writes the
    /// type `ty`, in place of a type an earlier write gave it.
    pub(crate) fn write(&mut self, node: NodeRef, ty: TyId, at: Span) {
        todo!()
    }
}

/// What every declaration whose signature signing settles states, once
/// signing has read every line.
#[derive(Clone, Copy, Debug)]
pub struct Signatures<'a> {
    sigs: &'a Sigs,
    pub(crate) symbols: &'a Symbols,
    layouts: &'a Layouts,
}

impl<'a> Signatures<'a> {
    /// The signatures of `sigs`, once every line of `symbols` is read.
    const fn new(sigs: &'a Sigs, symbols: &'a Symbols, layouts: &'a Layouts) -> Signatures<'a> {
        todo!()
    }

    /// What the declaration `of` states, a declaration of std among them.
    ///
    /// # Errors
    /// The error of its own line, which did not read.
    ///
    /// # Panics
    /// `of` came from the table of another design, or signing has not
    /// read every line.
    pub fn of<V: Signs<Sig: SignedWhole>>(self, of: V) -> Result<&'a V::Sig, &'a Reported> {
        todo!()
    }

    /// What the names the lines of `machine` read bare read of its
    /// instance: a record's fields, none, or the error the instance rests
    /// on, which is its line's where that did not read, or its `over`
    /// path's.
    ///
    /// # Panics
    /// `machine` came from the table of another design, or signing has not
    /// read every line.
    #[must_use]
    pub fn reads(self, machine: MachineId) -> Instance {
        todo!()
    }

    /// The op `answer` defines, where a call of it writes, so its call is a
    /// step's.
    #[must_use]
    pub fn stepped_op(self, answer: AnswerId) -> Option<OpId> {
        todo!()
    }

    /// The type of the declared value `of`, where its line stated it or
    /// the stage that types expressions solved it.
    #[must_use]
    pub fn value(self, of: ValueId) -> Option<TyId> {
        todo!()
    }

    /// The fields the variant `of` carries, in order, written or taken
    /// through a spread, each with the type its line states.
    ///
    /// # Errors
    /// The error of the variant's layout, or of a field's line, which did
    /// not read.
    pub fn payload(self, of: VariantId) -> Result<Vec<(FieldId, TyId)>, &'a Reported> {
        todo!()
    }

    /// The type the spread a layout takes at `node` writes: its record, or
    /// the error of its type arguments, where a record's line that reads
    /// writes a spread there.
    #[must_use]
    pub(crate) fn spread(self, node: NodeRef) -> Option<TyId> {
        todo!()
    }
}

/// The tables of types of std or of a design, each a layer over the same
/// table of the stage before, and the declarations of std it knows by role.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct Typing {
    pub(crate) types: Types,
    pub(crate) shapes: Shapes,
    pub(crate) sigs: Sigs,
    pub(crate) roles: Arc<TypeRoles>,
}

/// What a design's types stand on: std's last layer of them, which std's
/// model hands back (fair-core-ids' `Ground`).
type TypesGround = dyn Ground<SignedFiles>;

impl Typing {
    /// The first tables of types over what `base` stands on.
    fn start(base: &TableBase<TypesGround>, roles: Arc<TypeRoles>) -> Typing {
        todo!()
    }

    /// A new layer over each table, for the next stage's additions.
    pub(crate) fn on(self) -> Typing {
        todo!()
    }
}

/// Every kept type of a layer and of those under it, each lifted once
/// into an open arena, which the open arena of each layer over it goes
/// on from. It is made when a layer over it is first elaborated.
#[derive(Clone, Debug, Default)]
struct Lifted(OnceLock<Types<Infer>>);

// The kept types fold their errors where they are kept, and a lifted copy holds none of its own.
impl Diagnosed for Lifted {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

/// Files with the type of every declaration read: the layer after
/// [`DeclaredFiles`]. Only reading a [`DeclaredFiles`] makes one.
#[derive(Clone, Debug, Diagnosed)]
pub struct SignedFiles {
    names: DeclaredFiles,
    typing: Typing,
    base: TableBase<TypesGround>,
    lifted: Lifted,
}

impl SignedFiles {
    /// Signs std's files over `names`: finds the declarations of std the
    /// types read by role once, signs every line, and checks that no
    /// declaration or type holds an error.
    ///
    /// # Errors
    /// Std lacks a role the types read, or a declaration or type of std
    /// holds an error.
    pub fn std(names: DeclaredFiles, to_sign: ToSign) -> Result<SignedFiles, StdError> {
        todo!()
    }

    /// Signs a design's files over `names`, on std's last layer of types,
    /// whose roles it reads through the ground.
    #[must_use]
    pub fn design(
        names: DeclaredFiles,
        to_sign: ToSign,
        std: Arc<dyn Ground<SignedFiles>>,
    ) -> SignedFiles {
        todo!()
    }

    /// A new layer over each table, for the next stage's additions.
    #[must_use]
    pub fn on(self) -> SignedFiles {
        todo!()
    }

    /// The names stage the layer holds, whose tables a reader asks.
    #[must_use]
    pub fn names(&self) -> &DeclaredFiles {
        todo!()
    }

    /// Every type: the layer's own, and std's under them.
    #[must_use]
    pub fn types(&self) -> &Types {
        todo!()
    }

    /// What each declaration states.
    #[must_use]
    pub fn sigs(&self) -> Signatures<'_> {
        todo!()
    }

    /// What declarations say of types.
    #[must_use]
    pub fn shapes(&self) -> &Shapes {
        todo!()
    }

    /// What each record and variant holds.
    #[must_use]
    pub fn records(&self) -> Records<'_> {
        todo!()
    }

    /// The one reader of the stage that types expressions, once signing
    /// has read every line: it writes into this layer's names and types.
    pub fn reader<'a>(&'a mut self, files: &'a Files) -> Reader<'a> {
        todo!()
    }

    /// The one reader of types in the stage `S` over the layer.
    fn reading<'a, S>(&'a mut self, files: &'a Files) -> Reader<'a, S> {
        todo!()
    }

    fn kept_from<K>(
        &mut self,
        closed: Result<TyId, Infer>,
        kind: Option<K>,
        check: Option<Span>,
        unsolved: impl FnOnce() -> Reported,
    ) -> Result<(K, TyId), (TyId, Reported)> {
        todo!()
    }

    /// The error a kept type rests on, or that it makes a set or a map
    /// that compares interface values, worded at `at`.
    fn rests(&self, kept: TyId, at: Span) -> Option<Reported> {
        todo!()
    }

    /// A fresh open arena over every kept type of this layer and those under it.
    #[must_use]
    pub fn open(&self) -> OpenTypes {
        todo!()
    }

    /// Every kept type of this layer and of those under it, lifted once
    /// into an open arena for the layers over it to go on from.
    fn lifted(&self) -> &Types<Infer> {
        todo!()
    }

    /// The declarations of std the types read by role.
    #[must_use]
    pub fn roles(&self) -> &TypeRoles {
        todo!()
    }

    /// The kind of number a number written with the unit `unit` is, none
    /// where the unit's own line did not read.
    #[must_use]
    pub fn unit_kind(&self, unit: UnitId) -> Option<num::NumKind> {
        todo!()
    }

    /// The type each refinement of the layer refines: the type a `where`
    /// follows, or the record whose invariant it is, over its own
    /// parameters where that is interned.
    #[must_use]
    pub fn refined_types(&self) -> BTreeMap<RefineId, TyId> {
        todo!()
    }

    /// Whether no declaration or type holds an error, as std's must not.
    ///
    /// # Errors
    /// The errors they hold.
    fn sound(&self, files: &Files) -> Result<(), StdError> {
        todo!()
    }

    /// Reads the types the declarations state, and resolves what
    /// declaring left for it (`to_sign`), each in a layer of its own over what
    /// declaring made. A design's tables go on from std's, so a type of
    /// std and one of the design are ids of one space, and nothing of
    /// std is copied. What it leaves is the next stage's.
    #[must_use]
    fn read(
        files: &Files,
        declared: DeclaredFiles,
        (roles, base): (Arc<TypeRoles>, TableBase<TypesGround>),
        to_sign: ToSign,
    ) -> SignedFiles {
        todo!()
    }

    /// The type of `field` read of a value of `holder`: the type its own
    /// line states, with what each spread on the way to it gives the type
    /// parameters of the record it takes from, and the holder's type
    /// arguments in place of its own. None where the finished table holds
    /// no such type or `holder` lays out no such field.
    #[must_use]
    pub fn field_ty(&self, holder: TyId, field: FieldId) -> Option<TyId> {
        todo!()
    }

    /// Whether each value of `had` is one of `asked`, as it is, or none of
    /// them is, where the types alone say so.
    #[must_use]
    pub fn reads_each(&self, had: TyId, asked: TyId) -> Option<bool> {
        todo!()
    }

    /// How a value of `had` is read as one of `asked`, where the types let
    /// it be, with or without a refinement left to ask.
    #[must_use]
    pub fn read_as(&self, had: TyId, asked: TyId) -> Option<fit::Coercion> {
        todo!()
    }

    /// Every refinement `ty` asks of a value, each once.
    #[must_use]
    pub fn asks(&self, ty: TyId) -> Vec<Ask> {
        todo!()
    }

    /// What `ty` says of each value of it that the value's form does not:
    /// the refinements it asks and the variants its parts are among.
    #[must_use]
    pub fn said_of(&self, ty: TyId) -> asks::Said {
        todo!()
    }

    /// Whether the record or enum `of` holds itself, or another that does,
    /// at types that grow without end, as `nest[T]` with a field of type
    /// `nest[list[T]]`.
    #[must_use]
    pub fn grows(&self, of: fair_names::symbols::Generic) -> bool {
        todo!()
    }

    /// The provisions a value of `provider` is read through as a value of
    /// `interface`, where it provides it: what the fit records.
    #[must_use]
    pub fn provided(&self, provider: TyId, interface: TyId) -> Option<Provisions> {
        todo!()
    }

    /// Whether a value of the type that `had` declares stands where the one that
    /// `asked` declares is asked, both without type arguments.
    fn stands(&self, had: Sym, asked: Sym) -> bool {
        todo!()
    }

    /// The provisions the value that answers the definition `answer` is
    /// read through, as a value of its op's interface.
    #[must_use]
    pub fn answering(&self, answer: AnswerId) -> Option<Provisions> {
        todo!()
    }

    /// Walks the listed values of `ty` (CR110) through `with`, matching
    /// [`Listing`] in this one place.
    ///
    /// # Errors
    /// `ty` holds an error, its values are not listed, or `with` fails.
    pub fn list_values<L: ways::ListValues>(
        &self,
        ty: TyId,
        with: &mut L,
    ) -> Result<L::Output, L::Error> {
        todo!()
    }

    /// Whether the values of `ty` are listed (CR110): the one answer the
    /// evaluator, which lists them exactly here, and the calls a
    /// quantifier over `ty` makes both read. A refinement lists where
    /// what it refines lists. Any other type lists where each way is a
    /// truth, `none`, a variant that carries nothing, a std record's
    /// declared values, or an arm or present value of a listed type, and
    /// an error lists, since it fails wherever it is read.
    #[must_use]
    pub fn lists_values(&self, ty: TyId) -> bool {
        todo!()
    }

    /// Whether every value of `ty` is a whole number, so that a range of it
    /// between two ends has a next member after each.
    #[must_use]
    pub fn holds_ints(&self, ty: TyId) -> bool {
        todo!()
    }

    /// Each std record whose declared values are among the listed values of `ty`.
    #[must_use]
    pub fn declared_records_listed(&self, ty: TyId) -> Vec<RecordId> {
        todo!()
    }

    /// What a value of `ty`, unrefined, holds directly by its form: the
    /// records and enums it is, the types of its parts, and the
    /// interfaces it is.
    #[must_use]
    pub fn holds(&self, ty: TyId) -> Holds {
        todo!()
    }
}

/// What a value of one type holds directly by its form, as
/// [`SignedFiles::holds`] answers it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub struct Holds {
    /// The records it is.
    pub records: Vec<RecordId>,
    /// The enums it is.
    pub enums: Vec<EnumId>,
    /// The types of its parts.
    pub parts: Vec<TyId>,
    /// The interfaces it is.
    pub interfaces: Vec<InterfaceId>,
}

/// A type of one of two designs compared, its declarations read as the
/// design now's, and read as refined where a contract each call assumes
/// narrows it.
#[derive(Clone, Copy)]
pub struct Compared<'t> {
    types: &'t Types,
    ty: TyId,
    paired: &'t dyn Fn(Sym) -> Option<Sym>,
    contracted: bool,
    /// The design now, where it is a type of it, and none for the base's.
    now: Option<&'t SignedFiles>,
}

impl<'t> Compared<'t> {
    /// `ty` of `design`, the design now where `is_now`, each declaration read as
    /// `paired` says, as refined where `contracted`.
    pub fn of(
        (design, is_now): (&'t SignedFiles, bool),
        ty: TyId,
        paired: &'t dyn Fn(Sym) -> Option<Sym>,
        contracted: bool,
    ) -> Compared<'t> {
        todo!()
    }

    /// The declarations of the design now that say what it is: its own, or each
    /// interface it meets. None where one has type arguments.
    fn heads(self) -> Vec<Sym> {
        todo!()
    }

    /// Whether the design now says that its values are values of `other`: a record
    /// that takes its fields from another, or a type that provides an interface.
    fn stands_as(self, other: Compared<'_>) -> bool {
        todo!()
    }

    /// The type `ty` of the same design.
    const fn at(self, ty: TyId) -> Compared<'t> {
        todo!()
    }

    /// The declaration of the design now that `sym` is.
    fn named(self, sym: impl Into<Sym>) -> Option<Sym> {
        todo!()
    }

    /// The type under its refinement or the contract that narrows it,
    /// where it has one.
    fn refined(self) -> Option<Compared<'t>> {
        todo!()
    }

    /// Whether each of `arms` is the same as one of `among`'s.
    fn within(self, arms: &[TyId], other: Compared<'_>, among: &[TyId]) -> bool {
        todo!()
    }
}

/// Whether `a` and `b` take the same values, read by their forms.
fn same(a: Compared<'_>, b: Compared<'_>) -> bool {
    todo!()
}

/// Whether the references `x` of `a` and `y` of `b` take the same values.
fn same_ref(a: Compared<'_>, x: &kind::RefTy, b: Compared<'_>, y: &kind::RefTy) -> bool {
    todo!()
}

/// Whether each value of `some` is one of `more`, as a value of the one stands
/// where the other is asked. Of two refinements it reads the types they refine
/// alone.
#[must_use]
pub fn within(some: Compared<'_>, more: Compared<'_>) -> bool {
    todo!()
}

/// Whether each value of `some` is one of `more` where one of them is a type
/// parameter: a caller of the design now may take its own for any type, and one
/// of the base stands for itself. None where neither is one.
fn within_param(some: Compared<'_>, more: Compared<'_>) -> Option<bool> {
    todo!()
}

/// Whether each node, type or member the reference `x` of `some` names is one
/// that `y` of `more` does.
fn within_ref(some: Compared<'_>, x: &kind::RefTy, more: Compared<'_>, y: &kind::RefTy) -> bool {
    todo!()
}

/// A place an op changes: the value that answers, or a field of one of its inputs.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub enum OpPlace {
    /// `this`: the value that answers, whole.
    This,
    /// The `0`-based input parameter and the fields read of it, outermost first.
    Input(usize, Box<[FieldId]>),
}

impl OpPlace {
    /// The 0-based input parameter index and its fields, none for `this`.
    #[must_use]
    pub fn input(&self) -> Option<(usize, &[FieldId])> {
        todo!()
    }
}

/// The states a machine's line names at one place: fixed states, or a
/// choice among them a const holds.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Leaf)]
pub enum StateSet {
    /// These states: a state, or each state of a subset.
    Are(Box<[VariantId]>),
    /// One of these, as the hole the const holds is decided: an open
    /// choice of state, over the values of the const's type.
    Choice(ConstId, Box<[VariantId]>),
}

impl StateSet {
    /// Every state it may be.
    #[must_use]
    pub fn each(&self) -> &[VariantId] {
        todo!()
    }

    /// The const that chooses among them, none where they are fixed.
    #[must_use]
    pub const fn choice(&self) -> Option<ConstId> {
        todo!()
    }
}

/// What a body's unifier solved each type variable to, with the defaults
/// stated on type parameters.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bindings {
    next: u32,
    bound: BTreeMap<Infer, OpenTy>,
    trail: Vec<Infer>,
    trials: usize,
    defaults: BTreeMap<Infer, OpenTy>,
}

/// Whether a binding trial keeps or discards the variables solved inside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trial {
    /// Keep the variables solved during the trial.
    Keep,
    /// Roll back every variable solved during the trial.
    Discard,
}

impl Bindings {
    pub(crate) const fn new() -> Bindings {
        todo!()
    }

    /// Says `var` stands for `to`. A variable does not stand for a type that
    /// holds it.
    fn bind(&mut self, types: &mut OpenTypes, var: Infer, to: OpenTy) -> bool {
        todo!()
    }

    fn solve(&mut self, types: &mut OpenTypes, waits: &Waits<Infer>) -> bool {
        todo!()
    }

    fn default(&mut self, var: Infer, to: OpenTy) {
        todo!()
    }

    fn each_mention(
        &mut self,
        types: &mut OpenTypes,
        ty: OpenTy,
        vars: &[(usize, Infer)],
    ) -> (OpenTy, Vec<(Infer, usize)>) {
        todo!()
    }

    fn get(&self, var: Infer) -> Option<OpenTy> {
        todo!()
    }
}

enum BoundRef<'u> {
    Owned(Bindings),
    Borrowed(&'u mut Bindings),
}

impl BoundRef<'_> {
    const fn get(&self) -> &Bindings {
        todo!()
    }

    const fn get_mut(&mut self) -> &mut Bindings {
        todo!()
    }
}

/// Per-body open-type unifier over a [`Reader`] and [`OpenTypes`].
pub struct Unifier<'u, 's> {
    reader: &'u mut Reader<'s>,
    open: &'u mut OpenTypes,
    bound: BoundRef<'u>,
}

impl<'u, 's> Unifier<'u, 's> {
    pub(crate) const fn new(reader: &'u mut Reader<'s>, open: &'u mut OpenTypes) -> Self {
        todo!()
    }

    /// The signed layer and open type arena this unifier reads from.
    #[must_use]
    pub fn tables(&self) -> (&SignedFiles, &OpenTypes) {
        todo!()
    }

    /// Mutable access to the open type arena, caught up with the signed layer.
    pub fn open_mut(&mut self) -> &mut OpenTypes {
        todo!()
    }

    /// Type relation over the caught-up open arena and this layer's records.
    pub fn relation(&mut self) -> fit::Relation<'_, Infer> {
        todo!()
    }

    /// Reads a written type expression and lifts it into the open arena.
    pub fn read_type(&mut self, expr: Node<'s, Expr>, ctx: read::Ctx) -> OpenTy {
        todo!()
    }

    /// Reads explicit type arguments (applying `of`'s parameter defaults when
    /// `of` is given) and lifts each into the open arena.
    pub fn read_type_args(
        &mut self,
        of: Option<Generic>,
        args: &[Node<'s, Expr>],
        ctx: read::Ctx,
    ) -> Vec<OpenTy> {
        todo!()
    }

    /// Reads `expr` as a type when syntactically unambiguous and lifts it.
    pub fn as_type(&mut self, expr: Node<'s, Expr>, ctx: read::Ctx) -> Option<OpenTy> {
        todo!()
    }

    /// Lifted open type of a number measured in `unit`.
    ///
    /// # Errors
    /// The unit's declaration has an error.
    pub fn measured(&mut self, unit: UnitId) -> Result<OpenTy, Reported> {
        todo!()
    }

    /// Declares a local binding (binder or pattern) in the signed layer's names.
    pub fn declare_local(
        &mut self,
        kind: read::LocalKind,
        name: fair_base::Name,
        owner: Sym,
        at: NodeRef,
    ) -> read::Declared {
        todo!()
    }

    /// Open type for a name pointing at one of `records`, resolving layouts in this layer.
    pub fn names_of(&mut self, records: Vec<RecordId>) -> OpenTy {
        todo!()
    }

    /// Narrows `ty` to the variants `held` of `of`, when `ty` is an enum of `of`.
    pub fn of_variants(&mut self, ty: OpenTy, of: EnumId, held: Vec<VariantId>) -> Option<OpenTy> {
        todo!()
    }

    /// Splits an enum type `ty` into the variants in `held` and those left.
    pub fn split_enum(&mut self, ty: OpenTy, held: &[VariantId]) -> Option<kind::EnumSplit<Infer>> {
        todo!()
    }

    /// Field type of `member` on `holder`, catching up the open arena first.
    pub fn field_ty(&mut self, holder: OpenTy, member: &LayoutMember<FieldId, RecordId>) -> OpenTy {
        todo!()
    }

    /// Looks up member `key` on `ty` over the caught-up open arena.
    ///
    /// # Errors
    /// `ty` has no such member or rests on an error.
    pub fn member(
        &mut self,
        ty: OpenTy,
        key: fair_names::layout::asked::MemberKey<'_>,
    ) -> Result<member::MemberRead<Infer>, member::no_field::NoField<Infer>> {
        todo!()
    }

    /// Instantiated interface type of `target` included by `(iface, args)`.
    pub fn included(
        &mut self,
        of: (InterfaceId, &[OpenTy]),
        target: InterfaceId,
    ) -> Option<OpenTy> {
        todo!()
    }

    /// Ways a value of `ty` is built, catching up the open arena first.
    ///
    /// # Errors
    /// `ty` is open or rests on an error.
    pub fn ways(&mut self, ty: OpenTy) -> Result<ways::Ways<Infer>, ways::Unlisted> {
        todo!()
    }

    /// Ways a value of `ty` is built, together with each way's parts, catching
    /// up the open arena first.
    ///
    /// # Errors
    /// `ty` is open or rests on an error.
    pub fn ways_with_parts(
        &mut self,
        ty: OpenTy,
    ) -> Result<Vec<ways::WayParts<Infer>>, ways::Unlisted> {
        todo!()
    }

    /// `count` fresh open type variables.
    pub(crate) fn fresh(&mut self, count: usize) -> Vec<OpenTy> {
        todo!()
    }

    /// `ty` with each solved variable replaced by its bound type.
    pub fn settle(&mut self, ty: OpenTy) -> OpenTy {
        todo!()
    }

    /// Settles `ty` and peels outer refinements.
    pub fn peel_refined(&mut self, ty: OpenTy) -> OpenTy {
        todo!()
    }

    /// `ty` without `none`, where its unrefined form holds `none`.
    pub fn present(&mut self, ty: OpenTy) -> Option<OpenTy> {
        todo!()
    }

    /// Settles `ty` and says it against the layer's symbols, citing design names by path.
    pub fn said(&mut self, ty: OpenTy) -> CitedText<Cited> {
        todo!()
    }

    /// Where `var_ty` settles to an unsolved variable, binds that variable to `to`.
    pub fn bind_ty(&mut self, var_ty: OpenTy, to: OpenTy) -> bool {
        todo!()
    }

    /// Where `arg` settles to a variable that `result` does not mention, binds
    /// it to `param`'s own type parameter and returns `true`.
    pub fn bind_unread(&mut self, arg: OpenTy, result: OpenTy, param: TypeParamId) -> bool {
        todo!()
    }

    /// Binds the first unsolved variable in `in_ty` to `to`, returning `true`
    /// when one was found and bound.
    pub fn bind_first_var(&mut self, in_ty: OpenTy, to: OpenTy) -> bool {
        todo!()
    }

    /// Binds each unsolved variable carrying a default to that default, in creation order.
    pub fn take_defaults(&mut self) {
        todo!()
    }

    /// Runs `with` in a binding trial, keeping solved variables iff it returns
    /// [`Trial::Keep`].
    pub fn trial<T>(&mut self, with: impl FnOnce(Unifier<'_, 's>) -> (T, Trial)) -> T {
        todo!()
    }

    /// Fresh open type arguments for `of`, linking any defaulted parameters.
    pub fn args_of(&mut self, of: impl Into<Generic>) -> Vec<OpenTy> {
        todo!()
    }

    /// Fits `have` into `want`, solving open variables.
    pub fn fit(&mut self, have: OpenTy, want: OpenTy) -> Fit<Infer> {
        todo!()
    }

    /// Joins `a` and `b`, solving open variables.
    pub fn join(&mut self, a: OpenTy, b: OpenTy) -> Answer<OpenTy, Infer> {
        todo!()
    }

    /// Whether `have` fits unconditionally into `want`, keeping bindings only on an error-free fit.
    pub fn within(&mut self, have: OpenTy, want: OpenTy) -> bool {
        todo!()
    }

    /// Settles `a` and `b` and checks whether they are disjoint.
    pub fn apart(&mut self, a: OpenTy, b: OpenTy) -> Apart<Infer> {
        todo!()
    }

    /// Narrowed sum of the arms of `had` that overlap `ty`, or `None` when
    /// `had` is no sum or keeps none or all of its arms.
    ///
    /// # Errors
    /// A disjointness check hits a broken type.
    pub fn sum_arms(&mut self, had: OpenTy, ty: OpenTy) -> Result<Option<OpenTy>, Reported> {
        todo!()
    }

    /// Sum of the arms of `had` not wholly within `ty`, when `ty` carries no inner refinement.
    pub fn arms_outside(&mut self, had: OpenTy, ty: OpenTy) -> Option<OpenTy> {
        todo!()
    }

    /// Splits the enum `ty` at `variant`, returning the taken variant alone
    /// when `only` and the remaining variants otherwise.
    pub fn variant_split(&mut self, ty: OpenTy, variant: VariantId, only: bool) -> Option<OpenTy> {
        todo!()
    }

    /// The type `slot` of an attribute on `holder`, with the holes of a bare
    /// `template` given as the fields of the record, the one input of the
    /// op or the payload of the variant `holder` is. Any other slot, or
    /// holder, leaves it as it is.
    pub fn with_holes_of(&mut self, slot: OpenTy, holder: Holder) -> OpenTy {
        todo!()
    }

    /// The open type whose fields the declaration `sym` holds: a record, a
    /// variant's payload or an op's one input.
    fn holder_ty(&mut self, sym: Sym) -> Option<OpenTy> {
        todo!()
    }

    /// Fresh open type of `variant` alone, with the fresh open type arguments
    /// of its enclosing enum when it belongs to one.
    pub fn variant_ty(&mut self, variant: VariantId) -> (OpenTy, Vec<OpenTy>) {
        todo!()
    }

    /// Fits `have` into `asked` in a rolled-back trial with each mention of an
    /// unsolved variable in `slots` split into a fresh variable, returning
    /// `(slot_index, bound_ty)` for each mention that the fit bound.
    pub fn mentions(
        &mut self,
        (have, asked): (OpenTy, OpenTy),
        slots: &[OpenTy],
    ) -> Vec<(usize, OpenTy)> {
        todo!()
    }

    /// Words a type mismatch `inner` between `have` and `want`.
    pub fn mismatch_said(
        &mut self,
        have: OpenTy,
        want: OpenTy,
        inner: &Mismatch<Infer>,
    ) -> CitedText<Cited> {
        todo!()
    }

    /// Lifts kept `id` into `self.open`, catching `open` up with the layer's types.
    pub fn lift(&mut self, id: TyId) -> OpenTy {
        todo!()
    }

    /// Allocates one fresh open type variable.
    pub fn fresh_one(&mut self) -> OpenTy {
        todo!()
    }

    /// Checks whether `(have, other)` are comparable at `at` for `compared`,
    /// formatting any refusal with settled open types.
    ///
    /// # Errors
    /// Cited refusal wording when `(have, other)` are not comparable.
    pub fn comparable(
        &mut self,
        (have, other): (OpenTy, OpenTy),
        at: OpenTy,
        compared: fit::compare::Compared,
    ) -> Result<fit::compare::Comparable, CitedText<Cited>> {
        todo!()
    }

    /// Opens a [`Closing`] over this unifier's solved variables into the layer's kept types.
    pub fn closing(&mut self) -> Closing<'_> {
        todo!()
    }
}

struct Mentions<'v> {
    vars: &'v [(usize, Infer)],
    next: Cell<u32>,
    each: Cell<Vec<(Infer, usize)>>,
}

impl Solved<Infer> for Mentions<'_> {
    fn solved(&self, types: &mut Types<Infer>, var: Infer) -> Option<TyId<Infer>> {
        todo!()
    }
}

impl Solved<Infer> for Bindings {
    fn solved(&self, types: &mut Types<Infer>, var: Infer) -> Option<TyId<Infer>> {
        todo!()
    }
}

/// Closes a body's open types into the kept types of a [`SignedFiles`].
#[derive(Debug)]
pub struct Closing<'t> {
    open: &'t OpenTypes,
    bound: &'t Bindings,
    signed: &'t mut SignedFiles,
}

impl<'t> Closing<'t> {
    pub(crate) const fn new(
        open: &'t OpenTypes,
        bound: &'t Bindings,
        signed: &'t mut SignedFiles,
    ) -> Closing<'t> {
        todo!()
    }
}

impl Closing<'_> {
    /// Words an unsolved-type diagnostic at `at`, or reuses the enclosing failure in `under`.
    pub fn unsolved(&self, under: &[Reported], at: NodeRef) -> Reported {
        todo!()
    }

    /// Closes `ty` and returns the refinements its kept type asks of a value.
    ///
    /// # Errors
    /// `ty` holds an unsolved variable, worded at `at` (or `under`).
    pub fn asks(
        &mut self,
        ty: OpenTy,
        at: NodeRef,
        under: &[Reported],
    ) -> Result<Vec<Ask>, Reported> {
        todo!()
    }

    /// The fields the holes `holes_at` name, read of the type `closed` by the
    /// one member read, or none where it holds no fields for them to name.
    fn hole_members(
        &mut self,
        closed: TyId,
        holes_at: &[(NodeRef, Name)],
    ) -> Option<Vec<(NodeRef, Named)>> {
        todo!()
    }

    /// Resolves template `holes` and `holes_at` against their closed record type,
    /// appending settled hole occurrences to `settled`.
    ///
    /// # Errors
    /// The template's hole type is unsolved or names a type with no fields.
    pub fn resolve_holes(
        &mut self,
        at: NodeRef,
        holes: &Holes<Infer>,
        holes_at: &[(NodeRef, Name)],
        under: &[Reported],
        settled: &mut Vec<(NodeRef, Named)>,
    ) -> Result<(), Reported> {
        todo!()
    }

    /// The kept type of the open type `ty`, each variable replaced by what
    /// [`Bindings`] says it stands for, closed into the layer's kept types.
    ///
    /// # Errors
    /// It holds a variable nothing solved, which is given.
    pub fn close(&mut self, mut ty: OpenTy) -> Result<TyId, Infer> {
        todo!()
    }

    /// Closes `ty` with carried `kind`, checking for rested-on errors and interface
    /// keys at `at` when `check` is `true`, and wording unsolved variables from `under`.
    ///
    /// # Errors
    /// The term rests on an error, which is the kept type.
    pub fn kept<K>(
        &mut self,
        ty: OpenTy,
        kind: Option<K>,
        at: NodeRef,
        check: bool,
        under: &[Reported],
    ) -> Result<(K, TyId), (TyId, Reported)> {
        todo!()
    }
}

impl MapStageId<Types<Infer>, TyForm<Infer>> for Closing<'_> {
    type ToC = Types;
    type ToK = TyForm;
    type Err = Infer;

    fn id(&mut self, id: TyId<Infer>) -> Result<TyId, Infer> {
        todo!()
    }
}

impl MapVar<Infer, NoVar> for Closing<'_> {
    type Err = Infer;

    fn var(&mut self, var: &Infer) -> Result<NoVar, Infer> {
        todo!()
    }
}
