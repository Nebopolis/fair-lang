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
        (&[], Some(*self))
    }
}

impl SigFacts for FnSig {
    fn defined(&self) -> (&[ParamId], Option<TyId>) {
        (&self.params, self.result)
    }
}

impl SigFacts for MethodSig {
    fn defined(&self) -> (&[ParamId], Option<TyId>) {
        (&self.params, self.result)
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
        match &self.name {
            Some(name) => name.clone(),
            None => fair_base::fixed!(Name, "input"),
        }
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
        self.reads_this || self.writes()
    }

    /// Whether a call of it changes a place.
    #[must_use]
    pub fn writes(&self) -> bool {
        !self.writes.is_empty()
    }

    /// What it takes where it takes exactly one input.
    #[must_use]
    pub fn one_input(&self) -> Option<&OpParam> {
        match &*self.inputs {
            [input] => Some(input),
            _ => None,
        }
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
        match &self.line {
            Ok(line) => Ok(line.states),
            Err(why) => Err(why.clone()),
        }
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
        match self {
            ValueSig::Stated(ty) | ValueSig::Solved(ty) => ty,
        }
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
        let held = self.root?;
        let to = self.fields.split_last().map_or(&[][..], |(_, to)| to);
        Some((held, to))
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
        later
    }
}

impl Sigs {
    /// The first tables of signatures over what `base` stands on.
    fn start(base: &TableBase<TypesGround>) -> Sigs {
        Sigs {
            stated: Stated::start(base, |std| &std.ground().typing.sigs.stated),
            written: Settled::start(base, |std| &std.ground().typing.sigs.written),
        }
    }

    /// A new layer over both tables, for the next stage's additions.
    fn on(self) -> Sigs {
        Sigs {
            stated: self.stated.on(),
            written: self.written.on(),
        }
    }

    /// What the declaration `of` states, where a stage has stated it:
    /// the reader's while it signs, before every line is read.
    fn get<V: SignTable>(&self, of: V) -> Option<&V::Sig> {
        self.stated
            .0
            .layers()
            .find_map(|layer| V::table(&layer.stated).get(&of))
    }

    /// The type the expression at `node` writes, where a declaration
    /// writes a type there.
    pub(crate) fn written(&self, node: NodeRef) -> Option<TyId> {
        self.written.get(node).map(|written| written.0)
    }

    /// The type of the field `field` the variant `variant` takes through a
    /// spread, at the enum's own parameters, where it differs from the
    /// type its record states.
    fn spread_field(&self, variant: VariantId, field: FieldId) -> Option<TyId> {
        (self.stated.0.layers())
            .find_map(|layer| layer.spread_fields.get(&(variant, field)))
            .copied()
    }

    /// Says the variant `variant` takes `field` through a spread as `ty`.
    fn state_spread_field(&mut self, variant: VariantId, field: FieldId, ty: TyId) {
        (self.stated.0.own_mut().spread_fields).insert((variant, field), ty);
    }

    /// Says the declaration `of` states `sig`, in the shape its kind states.
    fn state<V: SignTable>(&mut self, of: V, sig: V::Sig) {
        V::table_mut(&mut self.stated.0.own_mut().stated).insert(of, sig);
    }

    /// Settles that the expression at `node`, written at `at`, writes the
    /// type `ty`, in place of a type an earlier write gave it.
    pub(crate) fn write(&mut self, node: NodeRef, ty: TyId, at: Span) {
        self.written.settle(node, WrittenTy(ty), at);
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
        Signatures {
            sigs,
            symbols,
            layouts,
        }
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
        V::stated(self, of).ok_or_else(|| self.symbols.unread(of))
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
        match self.of(machine) {
            Ok(sig) => sig.reads.clone(),
            Err(why) => Instance::Failed(why.clone()),
        }
    }

    /// The op `answer` defines, where a call of it writes, so its call is a
    /// step's.
    #[must_use]
    pub fn stepped_op(self, answer: AnswerId) -> Option<OpId> {
        let op = self.of(answer).ok()?.op;
        self.of(op).ok()?.writes().then_some(op)
    }

    /// The type of the declared value `of`, where its line stated it or
    /// the stage that types expressions solved it.
    #[must_use]
    pub fn value(self, of: ValueId) -> Option<TyId> {
        self.sigs.get(of).map(|sig| sig.ty())
    }

    /// The fields the variant `of` carries, in order, written or taken
    /// through a spread, each with the type its line states.
    ///
    /// # Errors
    /// The error of the variant's layout, or of a field's line, which did
    /// not read.
    pub fn payload(self, of: VariantId) -> Result<Vec<(FieldId, TyId)>, &'a Reported> {
        let Some(laid) = self.layouts.payload(of) else {
            return Ok(Vec::new());
        };
        (laid?.members().iter())
            .map(|one| {
                let stated = *self.of(one.member)?;
                let read = self.sigs.spread_field(of, one.member);
                Ok((one.member, read.unwrap_or(stated)))
            })
            .collect()
    }

    /// The type the spread a layout takes at `node` writes: its record, or
    /// the error of its type arguments, where a record's line that reads
    /// writes a spread there.
    #[must_use]
    pub(crate) fn spread(self, node: NodeRef) -> Option<TyId> {
        self.sigs.written.get(node).map(|written| written.0)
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
        let mut types = Types::start(base, |std| std.ground().types());
        types.set_refs(roles.ref_records);
        Typing {
            types,
            shapes: Shapes::start(base, |std| std.ground().shapes()),
            sigs: Sigs::start(base),
            roles,
        }
    }

    /// A new layer over each table, for the next stage's additions.
    pub(crate) fn on(self) -> Typing {
        Typing {
            types: self.types.on(),
            shapes: self.shapes.on(),
            sigs: self.sigs.on(),
            roles: self.roles,
        }
    }
}

/// Every kept type of a layer and of those under it, each lifted once
/// into an open arena, which the open arena of each layer over it goes
/// on from. It is made when a layer over it is first elaborated.
#[derive(Clone, Debug, Default)]
struct Lifted(OnceLock<Types<Infer>>);

// The kept types fold their errors where they are kept, and a lifted copy holds none of its own.
impl Diagnosed for Lifted {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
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
        let roles = Arc::new(TypeRoles::find(&names)?);
        let files = names.files().clone();
        let signed = SignedFiles::read(&files, names, (roles, TableBase::ground()), to_sign);
        signed.sound(&files)?;
        Ok(signed)
    }

    /// Signs a design's files over `names`, on std's last layer of types,
    /// whose roles it reads through the ground.
    #[must_use]
    pub fn design(
        names: DeclaredFiles,
        to_sign: ToSign,
        std: Arc<dyn Ground<SignedFiles>>,
    ) -> SignedFiles {
        let roles = Arc::clone(&std.ground().typing.roles);
        let files = names.files().clone();
        SignedFiles::read(&files, names, (roles, TableBase::of(std)), to_sign)
    }

    /// A new layer over each table, for the next stage's additions.
    #[must_use]
    pub fn on(self) -> SignedFiles {
        SignedFiles {
            names: self.names.on(),
            typing: self.typing.on(),
            base: self.base,
            lifted: Lifted::default(),
        }
    }

    /// The names stage the layer holds, whose tables a reader asks.
    #[must_use]
    pub fn names(&self) -> &DeclaredFiles {
        &self.names
    }

    /// Every type: the layer's own, and std's under them.
    #[must_use]
    pub fn types(&self) -> &Types {
        &self.typing.types
    }

    /// What each declaration states.
    #[must_use]
    pub fn sigs(&self) -> Signatures<'_> {
        Signatures::new(
            &self.typing.sigs,
            self.names.symbols(),
            self.names.layouts(),
        )
    }

    /// What declarations say of types.
    #[must_use]
    pub fn shapes(&self) -> &Shapes {
        &self.typing.shapes
    }

    /// What each record and variant holds.
    #[must_use]
    pub fn records(&self) -> Records<'_> {
        Records::new(
            self.shapes(),
            self.names.layouts(),
            self.sigs(),
            &self.typing.roles,
        )
    }

    /// The one reader of the stage that types expressions, once signing
    /// has read every line: it writes into this layer's names and types.
    pub fn reader<'a>(&'a mut self, files: &'a Files) -> Reader<'a> {
        self.reading(files)
    }

    /// The one reader of types in the stage `S` over the layer.
    fn reading<'a, S>(&'a mut self, files: &'a Files) -> Reader<'a, S> {
        Reader {
            signed: self,
            files,
            stage: PhantomData,
        }
    }

    fn kept_from<K>(
        &mut self,
        closed: Result<TyId, Infer>,
        kind: Option<K>,
        check: Option<Span>,
        unsolved: impl FnOnce() -> Reported,
    ) -> Result<(K, TyId), (TyId, Reported)> {
        let fault = match (&closed, check) {
            (Ok(kept), Some(at)) => self.rests(*kept, at),
            _ => None,
        };
        match (kind, closed, fault) {
            (Some(kind), Ok(ty), None) => Ok((kind, ty)),
            (_, _, fault) => {
                let why = fault.unwrap_or_else(unsolved);
                Err((self.typing.types.error(why.clone()), why))
            }
        }
    }

    /// The error a kept type rests on, or that it makes a set or a map
    /// that compares interface values, worded at `at`.
    fn rests(&self, kept: TyId, at: Span) -> Option<Reported> {
        let types = &self.typing.types;
        (types.ty(kept).rests_on().cloned()).or_else(|| {
            let relation = fit::Relation::new(types, self.records());
            let compared = relation.unequal_key(kept)?;
            let said = types.said(compared, self.names.symbols());
            Some(Reported::new(
                error_code!(TypesCode::Interface),
                at,
                read::unequal_key(&said).into(),
            ))
        })
    }

    /// A fresh open arena over every kept type of this layer and those under it.
    #[must_use]
    pub fn open(&self) -> OpenTypes {
        let mut open = Types::start(&self.base, |std| std.ground().lifted());
        open.set_refs(self.typing.roles.ref_records);
        open.catch_up(self.types());
        open
    }

    /// Every kept type of this layer and of those under it, lifted once
    /// into an open arena for the layers over it to go on from.
    fn lifted(&self) -> &Types<Infer> {
        self.lifted.0.get_or_init(|| self.open())
    }

    /// The declarations of std the types read by role.
    #[must_use]
    pub fn roles(&self) -> &TypeRoles {
        &self.typing.roles
    }

    /// The kind of number a number written with the unit `unit` is, none
    /// where the unit's own line did not read.
    #[must_use]
    pub fn unit_kind(&self, unit: UnitId) -> Option<num::NumKind> {
        let root = self.shapes().unit(unit)?.as_ref().ok()?.root;
        Some(if root == self.typing.roles.ms {
            num::NumKind::Base(num::NumBase::Duration)
        } else {
            num::NumKind::Quantity(root)
        })
    }

    /// The type each refinement of the layer refines: the type a `where`
    /// follows, or the record whose invariant it is, over its own
    /// parameters where that is interned.
    #[must_use]
    pub fn refined_types(&self) -> BTreeMap<RefineId, TyId> {
        let (types, shapes) = (self.types(), self.shapes());
        let mut refined: BTreeMap<RefineId, TyId> = BTreeMap::new();
        for ty in types.ids() {
            if let Some(refined_ty) = types.ty(ty).as_refined() {
                refined.entry(refined_ty.by).or_insert(refined_ty.of);
            }
        }
        for ty in types.ids() {
            let Some(record) = types.ty(ty).as_record() else {
                continue;
            };
            let (of, args) = (record.of, &record.args);
            let Some(refine) = shapes.invariant(of) else {
                continue;
            };
            // The record over its own type parameters is read first.
            let params = self.names.symbols().under::<TypeParamId>(of);
            let own = |arg: &TyId| types.ty(*arg).as_param().is_some();
            let whole = args.len() == params.len() && args.iter().all(own);
            if whole || !refined.contains_key(&refine) {
                refined.insert(refine, ty);
            }
        }
        refined
    }

    /// Whether no declaration or type holds an error, as std's must not.
    ///
    /// # Errors
    /// The errors they hold.
    fn sound(&self, files: &Files) -> Result<(), StdError> {
        let faults: Vec<_> = (Diags::of(files).into_iter())
            .chain(Diags::of(self))
            .filter(|diag| diag.severity().is_error())
            .map(|diag| {
                let source = files.parsed().source(diag.at().file());
                let module = source.map(|source| source.folder().clone());
                (module.unwrap_or_else(FolderPath::top), diag.clone())
            })
            .collect();
        if faults.is_empty() {
            Ok(())
        } else {
            Err(StdError::Faults(faults))
        }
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
        let typing = Typing::start(&base, roles);
        let mut signed = SignedFiles {
            names: declared.on(),
            typing,
            base,
            lifted: Lifted::default(),
        };
        signed.reading::<Signing>(files).sign_all(to_sign);
        signed
    }

    /// The type of `field` read of a value of `holder`: the type its own
    /// line states, with what each spread on the way to it gives the type
    /// parameters of the record it takes from, and the holder's type
    /// arguments in place of its own. None where the finished table holds
    /// no such type or `holder` lays out no such field.
    #[must_use]
    pub fn field_ty(&self, holder: TyId, field: FieldId) -> Option<TyId> {
        let sigs = self.sigs();
        let stated = *sigs.of(field).ok()?;
        let member = |of| self.records().laid(of)?.member(field);
        let mut found = self.types();
        found
            .field_read(sigs, holder, stated, |of| member(of).ok_or(()))
            .ok()
    }

    /// Whether each value of `had` is one of `asked`, as it is, or none of
    /// them is, where the types alone say so.
    #[must_use]
    pub fn reads_each(&self, had: TyId, asked: TyId) -> Option<bool> {
        let relation = fit::Relation::new(self.types(), self.records());
        if matches!(relation.fit(had, asked), fit::Fit::Fits(how) if !how.changes_value()) {
            return Some(true);
        }
        (relation.apart(had, asked).disjoint() == Ok(true)).then_some(false)
    }

    /// How a value of `had` is read as one of `asked`, where the types let
    /// it be, with or without a refinement left to ask.
    #[must_use]
    pub fn read_as(&self, had: TyId, asked: TyId) -> Option<fit::Coercion> {
        match fit::Relation::new(self.types(), self.records()).fit(had, asked) {
            fit::Fit::Fits(how) | fit::Fit::Owed(how) => Some(how),
            fit::Fit::No(_) | fit::Fit::Open(_) | fit::Fit::Error(_) => None,
        }
    }

    /// Every refinement `ty` asks of a value, each once.
    #[must_use]
    pub fn asks(&self, ty: TyId) -> Vec<Ask> {
        self.said_of(ty).refines
    }

    /// What `ty` says of each value of it that the value's form does not:
    /// the refinements it asks and the variants its parts are among.
    #[must_use]
    pub fn said_of(&self, ty: TyId) -> asks::Said {
        asks::Asking::said(self.records(), self.types(), ty)
    }

    /// Whether the record or enum `of` holds itself, or another that does,
    /// at types that grow without end, as `nest[T]` with a field of type
    /// `nest[list[T]]`.
    #[must_use]
    pub fn grows(&self, of: fair_names::symbols::Generic) -> bool {
        self.records().grows(self.types(), of)
    }

    /// The provisions a value of `provider` is read through as a value of
    /// `interface`, where it provides it: what the fit records.
    #[must_use]
    pub fn provided(&self, provider: TyId, interface: TyId) -> Option<Provisions> {
        let relation = fit::Relation::new(self.types(), self.records());
        match relation.fit(provider, interface) {
            fit::Fit::Fits(how) => how.provides().cloned(),
            _ => None,
        }
    }

    /// Whether a value of the type that `had` declares stands where the one that
    /// `asked` declares is asked, both without type arguments.
    fn stands(&self, had: Sym, asked: Sym) -> bool {
        let types = self.types();
        let (Some(had), Some(asked)) = (types.declared_ty(had), types.declared_ty(asked)) else {
            return false;
        };
        (fit::Relation::new(types, self.records()).fit(had, asked)).fits()
    }

    /// The provisions the value that answers the definition `answer` is
    /// read through, as a value of its op's interface.
    #[must_use]
    pub fn answering(&self, answer: AnswerId) -> Option<Provisions> {
        let symbols = self.names().symbols();
        let sig = self.sigs().of(symbols.owner(answer)).ok()?;
        self.provided(sig.provider, sig.interface)
    }

    /// What each type parameter of the provider that states the definition
    /// `answer` stands for where a value of `ty` answers by it, none where no
    /// value of `ty` does.
    #[must_use]
    pub fn answers_at(&self, answer: AnswerId, ty: TyId) -> Option<Vec<(TypeParamId, TyId)>> {
        let provision = self.names().symbols().owner(answer);
        let relation = fit::Relation::new(self.types(), self.records());
        let mut each = relation.provisions_of(ty).into_iter();
        let found = each.find(|one| one.by == provision)?;
        Some(found.params.into_iter().zip(found.args).collect())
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
        let types = self.types();
        let records = self.records();
        let ways = match records.ways(types, ty) {
            Ok(ways) => ways,
            Err(Unlisted::Broken(why)) => return Err(with.broken(why)),
            Err(Unlisted::Open) => return Err(with.open(ty)),
        };
        let symbols = records.sigs.symbols;
        let mut parts = Vec::with_capacity(ways.each.len());
        for way in &ways.each {
            let part = match way.listing(symbols, records.layouts) {
                Listing::Whole(plain) => with.whole(plain)?,
                Listing::Declared(of) => with.declared(of)?,
                Listing::Each(of) => self.list_values(of, with)?,
                Listing::Open => return Err(with.open(ty)),
            };
            parts.push(part);
        }
        let own = types.unrefined(ty);
        let combined = with.combine(parts);
        with.refine(ty, own, &ways.refines, combined)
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
        struct Listed;

        impl ways::ListValues for Listed {
            type Output = ();
            type Error = bool;

            fn broken(&mut self, _: Reported) -> bool {
                true
            }

            fn open(&mut self, _: TyId) -> bool {
                false
            }

            fn whole(&mut self, _: ways::Plain) -> Result<(), bool> {
                Ok(())
            }

            fn declared(&mut self, _: RecordId) -> Result<(), bool> {
                Ok(())
            }

            fn combine(&mut self, _: Vec<()>) {}

            fn refine(
                &mut self,
                _: TyId,
                _: TyId,
                _: &[asks::RefineId],
                (): (),
            ) -> Result<(), bool> {
                Ok(())
            }
        }

        match self.list_values(ty, &mut Listed) {
            Ok(()) => true,
            Err(listed) => listed,
        }
    }

    /// Whether every value of `ty` is a whole number, so that a range of it
    /// between two ends has a next member after each.
    #[must_use]
    pub fn holds_ints(&self, ty: TyId) -> bool {
        let types = self.types();
        matches!(
            types.kind(types.unrefined(ty)),
            kind::TyForm::Base(kind::kinds::BaseOf(kind::Base::Num(num))) if num.whole()
        )
    }

    /// Whether a value of `ty` only names a thing: a path, or a record of std
    /// whose values the design declares, as a file is.
    #[must_use]
    pub fn names_things(&self, ty: TyId) -> bool {
        let path = kind::kinds::BaseOf(kind::Base::Chars(kind::Chars::Path));
        let mut arms = self.types().ty(ty).arms_of().into_iter();
        arms.any(|arm| *self.types().kind(arm.id()) == kind::TyForm::Base(path))
            || !self.declared_records_listed(ty).is_empty()
    }

    /// Each std record whose declared values are among the listed values of `ty`.
    #[must_use]
    pub fn declared_records_listed(&self, ty: TyId) -> Vec<RecordId> {
        struct Declared(Vec<RecordId>);

        impl ways::ListValues for Declared {
            type Output = ();
            type Error = ();

            fn broken(&mut self, _: Reported) {}

            fn open(&mut self, _: TyId) {}

            fn whole(&mut self, _: ways::Plain) -> Result<(), ()> {
                Ok(())
            }

            fn declared(&mut self, of: RecordId) -> Result<(), ()> {
                self.0.push(of);
                Ok(())
            }

            fn combine(&mut self, _: Vec<()>) {}

            fn refine(&mut self, _: TyId, _: TyId, _: &[asks::RefineId], (): ()) -> Result<(), ()> {
                Ok(())
            }
        }

        let mut listed = Declared(Vec::new());
        let _ = self.list_values(ty, &mut listed);
        listed.0
    }

    /// What a value of `ty`, unrefined, holds directly by its form: the
    /// records and enums it is, the types of its parts, and the
    /// interfaces it is.
    #[must_use]
    pub fn holds(&self, ty: TyId) -> Holds {
        let types = self.types();
        let mut held = Holds::default();
        match types.kind(types.unrefined(ty)) {
            kind::TyForm::Record(form) => held.records.push(form.of),
            kind::TyForm::Enum(form) => held.enums.push(form.of),
            kind::TyForm::Listed(form) => held.parts.push(form.of),
            kind::TyForm::Optional(form) => held.parts.push(form.0),
            kind::TyForm::Refined(form) => held.parts.push(form.of),
            kind::TyForm::Map(form) => held.parts.extend([form.key, form.value]),
            kind::TyForm::Tuple(form) => held.parts.extend(&form.0),
            kind::TyForm::Sum(form) => held.parts.extend(&form.0),
            kind::TyForm::Met(form) => {
                held.interfaces.extend(form.0.iter().map(|(of, _)| *of));
            }
            kind::TyForm::Base(_)
            | kind::TyForm::Quantity(_)
            | kind::TyForm::Opaque(_)
            | kind::TyForm::Arm(_)
            | kind::TyForm::None(_)
            | kind::TyForm::Param(_)
            | kind::TyForm::Ref(_)
            | kind::TyForm::Var(_)
            | kind::TyForm::Error(_) => {}
        }
        held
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
        Compared {
            types: design.types(),
            ty,
            paired,
            contracted,
            now: is_now.then_some(design),
        }
    }

    /// The declarations of the design now that say what it is: its own, or each
    /// interface it meets. None where one has type arguments.
    fn heads(self) -> Vec<Sym> {
        let head = |of: Sym, args: &[TyId]| {
            let of = args.is_empty().then(|| self.named(of)).flatten();
            of.into_iter().collect()
        };
        match self.types.kind(self.ty) {
            kind::TyForm::Record(form) => head(form.of.into(), &form.args),
            kind::TyForm::Enum(form) => head(form.of.into(), &form.args),
            kind::TyForm::Opaque(form) => head(form.0.into(), &[]),
            kind::TyForm::Met(form) if form.0.iter().all(|(_, args)| args.is_empty()) => {
                (form.0.iter())
                    .filter_map(|(of, _)| self.named(*of))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Whether the design now says that its values are values of `other`: a record
    /// that takes its fields from another, or a type that provides an interface.
    fn stands_as(self, other: Compared<'_>) -> bool {
        let Some(now) = self.now.or(other.now) else {
            return false;
        };
        let (had, asked) = (self.heads(), other.heads());
        !asked.is_empty()
            && (asked.iter()).all(|asked| had.iter().any(|had| now.stands(*had, *asked)))
    }

    /// The type `ty` of the same design.
    const fn at(self, ty: TyId) -> Compared<'t> {
        Compared {
            ty,
            contracted: false,
            ..self
        }
    }

    /// The declaration of the design now that `sym` is.
    fn named(self, sym: impl Into<Sym>) -> Option<Sym> {
        (self.paired)(sym.into())
    }

    /// The type under its refinement or the contract that narrows it,
    /// where it has one.
    fn refined(self) -> Option<Compared<'t>> {
        match self.types.kind(self.ty) {
            kind::TyForm::Refined(refined) => Some(self.at(refined.of)),
            _ if self.contracted => Some(self.at(self.ty)),
            _ => None,
        }
    }

    /// Whether each of `arms` is the same as one of `among`'s.
    fn within(self, arms: &[TyId], other: Compared<'_>, among: &[TyId]) -> bool {
        (arms.iter()).all(|arm| among.iter().any(|one| same(self.at(*arm), other.at(*one))))
    }
}

/// Whether `a` and `b` take the same values, read by their forms.
fn same(a: Compared<'_>, b: Compared<'_>) -> bool {
    match (a.refined(), b.refined()) {
        (Some(a), Some(b)) => return same(a, b),
        (Some(_), None) | (None, Some(_)) => return false,
        (None, None) => {}
    }
    let each = |mine: &[TyId], theirs: &[TyId]| {
        mine.len() == theirs.len()
            && (mine.iter().zip(theirs)).all(|(one, other)| same(a.at(*one), b.at(*other)))
    };
    match (a.types.kind(a.ty), b.types.kind(b.ty)) {
        (kind::TyForm::Base(x), kind::TyForm::Base(y)) => x.0 == y.0,
        (kind::TyForm::Quantity(x), kind::TyForm::Quantity(y)) => a.named(x.0) == b.named(y.0),
        (kind::TyForm::Opaque(x), kind::TyForm::Opaque(y)) => a.named(x.0) == b.named(y.0),
        (kind::TyForm::Arm(x), kind::TyForm::Arm(y)) => a.named(x.0) == b.named(y.0),
        (kind::TyForm::Param(x), kind::TyForm::Param(y)) => same_param(a.named(x.0), b.named(y.0)),
        (kind::TyForm::Record(x), kind::TyForm::Record(y)) => {
            a.named(x.of) == b.named(y.of) && each(&x.args, &y.args)
        }
        (kind::TyForm::Enum(x), kind::TyForm::Enum(y)) => {
            let only = |side: Compared<'_>, held: &[VariantId]| -> Vec<Option<Sym>> {
                held.iter().map(|one| side.named(*one)).collect()
            };
            a.named(x.of) == b.named(y.of)
                && match (x.held.only(), y.held.only()) {
                    (None, None) => each(&x.args, &y.args),
                    (Some(mine), Some(theirs)) => {
                        let (mine, theirs) = (only(a, mine), only(b, theirs));
                        (mine.iter().all(|one| theirs.contains(one)))
                            && theirs.iter().all(|one| mine.contains(one))
                    }
                    (Some(_), None) | (None, Some(_)) => false,
                }
        }
        (kind::TyForm::Optional(x), kind::TyForm::Optional(y)) => same(a.at(x.0), b.at(y.0)),
        (kind::TyForm::Listed(x), kind::TyForm::Listed(y)) => {
            x.kind == y.kind && same(a.at(x.of), b.at(y.of))
        }
        (kind::TyForm::Map(x), kind::TyForm::Map(y)) => {
            same(a.at(x.key), b.at(y.key)) && same(a.at(x.value), b.at(y.value))
        }
        (kind::TyForm::Tuple(x), kind::TyForm::Tuple(y)) => each(&x.0, &y.0),
        (kind::TyForm::Sum(x), kind::TyForm::Sum(y)) => {
            a.within(&x.0, b, &y.0) && b.within(&y.0, a, &x.0)
        }
        (kind::TyForm::Met(x), kind::TyForm::Met(y)) => {
            let meets = |mine: &[(InterfaceId, Box<[TyId]>)],
                         side: Compared<'_>,
                         theirs: &[(InterfaceId, Box<[TyId]>)],
                         other: Compared<'_>| {
                mine.iter().all(|(of, args)| {
                    theirs.iter().any(|(them, with)| {
                        side.named(*of) == other.named(*them)
                            && args.len() == with.len()
                            && (args.iter().zip(with.iter()))
                                .all(|(one, two)| same(side.at(*one), other.at(*two)))
                    })
                })
            };
            meets(&x.0, a, &y.0, b) && meets(&y.0, b, &x.0, a)
        }
        (kind::TyForm::Ref(x), kind::TyForm::Ref(y)) => same_ref(a, x, b, y),
        (kind::TyForm::None(_), kind::TyForm::None(_))
        | (kind::TyForm::Var(_), kind::TyForm::Var(_))
        | (kind::TyForm::Error(_), kind::TyForm::Error(_)) => true,
        // Two different forms take different values.
        (
            kind::TyForm::Base(_)
            | kind::TyForm::Quantity(_)
            | kind::TyForm::Opaque(_)
            | kind::TyForm::Record(_)
            | kind::TyForm::Enum(_)
            | kind::TyForm::Arm(_)
            | kind::TyForm::None(_)
            | kind::TyForm::Optional(_)
            | kind::TyForm::Listed(_)
            | kind::TyForm::Map(_)
            | kind::TyForm::Tuple(_)
            | kind::TyForm::Sum(_)
            | kind::TyForm::Param(_)
            | kind::TyForm::Refined(_)
            | kind::TyForm::Ref(_)
            | kind::TyForm::Met(_)
            | kind::TyForm::Var(_)
            | kind::TyForm::Error(_),
            _,
        ) => false,
    }
}

/// Whether the references `x` of `a` and `y` of `b` take the same values.
fn same_ref(a: Compared<'_>, x: &kind::RefTy, b: Compared<'_>, y: &kind::RefTy) -> bool {
    match (x, y) {
        (kind::RefTy::Name(x), kind::RefTy::Name(y)) => {
            let named = |side: Compared<'_>, target: &kind::NameTarget| -> Vec<Option<Sym>> {
                let records = target.records().unwrap_or_default();
                records.iter().map(|one| side.named(*one)).collect()
            };
            named(a, x) == named(b, y)
        }
        (kind::RefTy::Kind(x), kind::RefTy::Kind(y)) => x == y,
        (kind::RefTy::Type(x), kind::RefTy::Type(y)) => match (x.ty(), y.ty()) {
            (Some(x), Some(y)) => same(a.at(x), b.at(y)),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        },
        (kind::RefTy::Member(x), kind::RefTy::Member(y)) => a.named(*x) == b.named(*y),
        (kind::RefTy::Template(x), kind::RefTy::Template(y)) => {
            match (x.fields_of(), y.fields_of()) {
                (Some(x), Some(y)) => same(a.at(x), b.at(y)),
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            }
        }
        (kind::RefTy::Condition, kind::RefTy::Condition)
        | (kind::RefTy::Check, kind::RefTy::Check) => true,
        (
            kind::RefTy::Name(_)
            | kind::RefTy::Kind(_)
            | kind::RefTy::Type(_)
            | kind::RefTy::Member(_)
            | kind::RefTy::Template(_)
            | kind::RefTy::Condition
            | kind::RefTy::Check,
            _,
        ) => false,
    }
}

/// Whether each value of `some` is one of `more`, as a value of the one stands
/// where the other is asked. Of two refinements it reads the types they refine
/// alone.
#[must_use]
pub fn within(some: Compared<'_>, more: Compared<'_>) -> bool {
    if let Some(told) = within_param(some, more) {
        return told;
    }
    match (some.refined(), more.refined()) {
        (Some(some), Some(more)) => return within(some, more),
        (Some(bare), None) => {
            // An arm that is refined takes `some` and not each value under its refinement.
            let arms = match more.types.kind(more.ty) {
                kind::TyForm::Sum(sum) => &sum.0[..],
                kind::TyForm::Optional(optional) => std::slice::from_ref(&optional.0),
                _ => &[],
            };
            return arms.iter().any(|arm| within(some, more.at(*arm))) || within(bare, more);
        }
        (None, Some(_)) => return false,
        (None, None) => {}
    }
    let each = |mine: &[TyId], theirs: &[TyId]| {
        mine.len() == theirs.len()
            && (mine.iter().zip(theirs)).all(|(one, other)| within(some.at(*one), more.at(*other)))
    };
    let in_arm = |arms: &[TyId]| arms.iter().any(|arm| within(some, more.at(*arm)));
    match (some.types.kind(some.ty), more.types.kind(more.ty)) {
        (kind::TyForm::Error(_), _)
        | (_, kind::TyForm::Error(_))
        | (kind::TyForm::None(_), kind::TyForm::Optional(_)) => true,
        (kind::TyForm::Sum(x), _) => x.0.iter().all(|arm| within(some.at(*arm), more)),
        (kind::TyForm::Optional(x), kind::TyForm::Optional(y)) => {
            within(some.at(x.0), more.at(y.0))
        }
        (kind::TyForm::Optional(x), kind::TyForm::Sum(y)) => {
            let is_none = |arm: &TyId| {
                let arm = more.types.kind(*arm);
                matches!(arm, kind::TyForm::Optional(_) | kind::TyForm::None(_))
            };
            in_arm(&y.0) || y.0.iter().any(is_none) && within(some.at(x.0), more)
        }
        (_, kind::TyForm::Sum(y)) => in_arm(&y.0),
        (_, kind::TyForm::Optional(y)) => within(some, more.at(y.0)),
        (kind::TyForm::Base(x), kind::TyForm::Base(y)) => fit::base_fit::<NoVar>(x.0, y.0).is_ok(),
        (kind::TyForm::Listed(x), kind::TyForm::Listed(y)) => {
            x.kind == y.kind && within(some.at(x.of), more.at(y.of))
        }
        (kind::TyForm::Map(x), kind::TyForm::Map(y)) => {
            within(some.at(x.key), more.at(y.key)) && within(some.at(x.value), more.at(y.value))
        }
        (kind::TyForm::Tuple(x), kind::TyForm::Tuple(y)) => each(&x.0, &y.0),
        (kind::TyForm::Record(x), kind::TyForm::Record(y))
            if some.named(x.of) == more.named(y.of) =>
        {
            each(&x.args, &y.args)
        }
        (kind::TyForm::Enum(x), kind::TyForm::Enum(y)) if some.named(x.of) == more.named(y.of) => {
            match (x.held.only(), y.held.only()) {
                (Some(few), Some(among)) => {
                    let among: Vec<_> = among.iter().map(|one| more.named(*one)).collect();
                    few.iter().all(|one| among.contains(&some.named(*one)))
                }
                (_, None) => each(&x.args, &y.args),
                (None, Some(_)) => false,
            }
        }
        (kind::TyForm::Ref(x), kind::TyForm::Ref(y)) => within_ref(some, x, more, y),
        _ => same(some, more) || some.stands_as(more),
    }
}

/// Whether each value of `some` is one of `more` where one of them is a type
/// parameter: a caller of the design now may take its own for any type, and one
/// of the base stands for itself. None where neither is one.
fn within_param(some: Compared<'_>, more: Compared<'_>) -> Option<bool> {
    let param = |of: Compared<'_>| match of.types.kind(of.ty) {
        kind::TyForm::Param(param) => Some((param.0, of.now.is_some())),
        _ => None,
    };
    match (param(some), param(more)) {
        (None, None) => None,
        (Some((_, is_now)), None) | (None, Some((_, is_now))) => Some(is_now),
        (Some((x, _)), Some((y, _))) => Some(same_param(some.named(x), more.named(y))),
    }
}

/// Whether two type parameters are one: a parameter with no name of the other's was renamed, and
/// has no key to say to what.
fn same_param(x: Option<Sym>, y: Option<Sym>) -> bool {
    match (x, y) {
        (Some(x), Some(y)) => x == y,
        (None, _) | (_, None) => true,
    }
}

/// Whether each node, type or member the reference `x` of `some` names is one
/// that `y` of `more` does.
fn within_ref(some: Compared<'_>, x: &kind::RefTy, more: Compared<'_>, y: &kind::RefTy) -> bool {
    match (x, y) {
        (kind::RefTy::Name(_) | kind::RefTy::Kind(_), kind::RefTy::Name(kind::NameTarget::Any))
        | (kind::RefTy::Type(_), kind::RefTy::Type(kind::TypeOf::Any)) => true,
        (kind::RefTy::Name(x), kind::RefTy::Name(y)) => {
            let among: Vec<_> = (y.records().unwrap_or_default().iter())
                .map(|one| more.named(*one))
                .collect();
            x.records().is_some_and(|records| {
                (records.iter()).all(|one| among.contains(&some.named(*one)))
            })
        }
        (kind::RefTy::Kind(x), kind::RefTy::Kind(y)) => x.iter().all(|kind| y.contains(kind)),
        _ => same_ref(some, x, more, y),
    }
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
        match self {
            OpPlace::Input(index, fields) => Some((*index, fields)),
            OpPlace::This => None,
        }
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
        match self {
            StateSet::Are(states) | StateSet::Choice(_, states) => states,
        }
    }

    /// The const that chooses among them, none where they are fixed.
    #[must_use]
    pub const fn choice(&self) -> Option<ConstId> {
        match self {
            StateSet::Choice(of, _) => Some(*of),
            StateSet::Are(_) => None,
        }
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
        Bindings {
            next: 0,
            bound: BTreeMap::new(),
            trail: Vec::new(),
            trials: 0,
            defaults: BTreeMap::new(),
        }
    }

    /// Says `var` stands for `to`. A variable does not stand for a type that
    /// holds it.
    fn bind(&mut self, types: &mut OpenTypes, var: Infer, to: OpenTy) -> bool {
        let to = types.rebuild(to, self);
        if types.var_of(to) == Some(var) {
            return true;
        }
        if self.bound.contains_key(&var) || types.find_var(to, &|held| held == var).is_some() {
            return false;
        }
        self.bound.insert(var, to);
        if self.trials > 0 {
            self.trail.push(var);
        }
        true
    }

    fn solve(&mut self, types: &mut OpenTypes, waits: &Waits<Infer>) -> bool {
        let against = waits.against(types);
        self.bind(types, waits.var, against)
    }

    fn default(&mut self, var: Infer, to: OpenTy) {
        self.defaults.insert(var, to);
    }

    fn each_mention(
        &mut self,
        types: &mut OpenTypes,
        ty: OpenTy,
        vars: &[(usize, Infer)],
    ) -> (OpenTy, Vec<(Infer, usize)>) {
        let mentions = Mentions {
            vars,
            next: Cell::new(self.next),
            each: Cell::default(),
        };
        let ty = types.rebuild(ty, &mentions);
        self.next = mentions.next.get();
        (ty, mentions.each.take())
    }

    fn get(&self, var: Infer) -> Option<OpenTy> {
        self.bound.get(&var).copied()
    }
}

enum BoundRef<'u> {
    Owned(Bindings),
    Borrowed(&'u mut Bindings),
}

impl BoundRef<'_> {
    const fn get(&self) -> &Bindings {
        match self {
            BoundRef::Owned(b) => b,
            BoundRef::Borrowed(b) => b,
        }
    }

    const fn get_mut(&mut self) -> &mut Bindings {
        match self {
            BoundRef::Owned(b) => b,
            BoundRef::Borrowed(b) => b,
        }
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
        Unifier {
            reader,
            open,
            bound: BoundRef::Owned(Bindings::new()),
        }
    }

    /// The signed layer and open type arena this unifier reads from.
    #[must_use]
    pub fn tables(&self) -> (&SignedFiles, &OpenTypes) {
        (self.reader.layer(), self.open)
    }

    /// Mutable access to the open type arena, caught up with the signed layer.
    pub fn open_mut(&mut self) -> &mut OpenTypes {
        self.open.catch_up(self.reader.layer().types());
        self.open
    }

    /// Type relation over the caught-up open arena and this layer's records.
    pub fn relation(&mut self) -> fit::Relation<'_, Infer> {
        self.open.catch_up(self.reader.layer().types());
        self.reader.relation(self.open)
    }

    /// Reads a written type expression and lifts it into the open arena.
    pub fn read_type(&mut self, expr: Node<'s, Expr>, ctx: read::Ctx) -> OpenTy {
        let ty = self.reader.read(expr, ctx);
        self.lift(ty)
    }

    /// Reads explicit type arguments (applying `of`'s parameter defaults when
    /// `of` is given) and lifts each into the open arena.
    pub fn read_type_args(
        &mut self,
        of: Option<Generic>,
        args: &[Node<'s, Expr>],
        ctx: read::Ctx,
    ) -> Vec<OpenTy> {
        let read: Vec<TyId> = args.iter().map(|arg| self.reader.read(*arg, ctx)).collect();
        let read = match of {
            Some(of) => self.reader.defaulted(of, read),
            None => read,
        };
        read.into_iter().map(|ty| self.lift(ty)).collect()
    }

    /// Reads `expr` as a type when syntactically unambiguous and lifts it.
    pub fn as_type(&mut self, expr: Node<'s, Expr>, ctx: read::Ctx) -> Option<OpenTy> {
        if let Some(record) = self.reader.bare_generic(expr, ctx) {
            // Each argument is the record's own parameter, a type of its own.
            let symbols = self.reader.layer().names().symbols();
            let params = symbols.under::<TypeParamId>(record).to_vec();
            let args = (params.into_iter())
                .map(|param| self.open_mut().param(param))
                .collect();
            return Some(self.open_mut().record(record, args));
        }
        let ty = self.reader.as_type(expr, ctx)?;
        Some(self.lift(ty))
    }

    /// Lifted open type of a number measured in `unit`.
    ///
    /// # Errors
    /// The unit's declaration has an error.
    pub fn measured(&mut self, unit: UnitId) -> Result<OpenTy, Reported> {
        let ty = self.reader.measured(unit)?;
        Ok(self.lift(ty))
    }

    /// Declares a local binding (binder or pattern) in the signed layer's names.
    pub fn declare_local(
        &mut self,
        kind: read::LocalKind,
        name: fair_base::Name,
        owner: Sym,
        at: NodeRef,
    ) -> read::Declared {
        let names = &mut self.reader.signed.names;
        match kind {
            read::LocalKind::Binder => {
                read::Declared::Binder(names.declare_ranged(name, owner, at))
            }
            read::LocalKind::Pattern => {
                read::Declared::Pattern(names.declare_bind(name, owner, at))
            }
            read::LocalKind::Form(which) => {
                read::Declared::Form(which, names.declare_form_name(name, owner, at))
            }
        }
    }

    /// Open type for a name pointing at one of `records`, resolving layouts in this layer.
    pub fn names_of(&mut self, records: Vec<RecordId>) -> OpenTy {
        self.open.catch_up(self.reader.layer().types());
        self.open
            .names(records, self.reader.layer().names().layouts())
    }

    /// Narrows `ty` to the variants `held` of `of`, when `ty` is an enum of `of`.
    pub fn of_variants(&mut self, ty: OpenTy, of: EnumId, held: Vec<VariantId>) -> Option<OpenTy> {
        self.open.catch_up(self.reader.layer().types());
        self.open
            .of_variants(ty, of, held, self.reader.layer().names().symbols())
    }

    /// Splits an enum type `ty` into the variants in `held` and those left.
    pub fn split_enum(&mut self, ty: OpenTy, held: &[VariantId]) -> Option<kind::EnumSplit<Infer>> {
        self.open.catch_up(self.reader.layer().types());
        self.open
            .split_enum(ty, held, self.reader.layer().names().symbols())
    }

    /// Field type of `member` on `holder`, catching up the open arena first.
    pub fn field_ty(&mut self, holder: OpenTy, member: &LayoutMember<FieldId, RecordId>) -> OpenTy {
        self.open.catch_up(self.reader.layer().types());
        self.open
            .field_ty(self.reader.layer().sigs(), holder, member)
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
        self.open.catch_up(self.reader.layer().types());
        self.reader.layer().records().member(self.open, ty, key)
    }

    /// Instantiated interface type of `target` included by `(iface, args)`.
    pub fn included(
        &mut self,
        of: (InterfaceId, &[OpenTy]),
        target: InterfaceId,
    ) -> Option<OpenTy> {
        self.open.catch_up(self.reader.layer().types());
        let signed = self.reader.layer().sigs();
        let tables = (
            self.reader.layer().names().layouts(),
            self.reader.layer().names().symbols(),
        );
        self.open
            .included(tables, |node| signed.spread(node), of, target)
    }

    /// Ways a value of `ty` is built, catching up the open arena first.
    ///
    /// # Errors
    /// `ty` is open or rests on an error.
    pub fn ways(&mut self, ty: OpenTy) -> Result<ways::Ways<Infer>, ways::Unlisted> {
        self.open.catch_up(self.reader.layer().types());
        self.reader.layer().records().ways(self.open, ty)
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
        self.open.catch_up(self.reader.layer().types());
        let ways = self.reader.layer().records().ways(self.open, ty)?;
        ways.with_parts(self.reader.layer().records(), self.open)
    }

    /// `count` fresh open type variables.
    pub(crate) fn fresh(&mut self, count: usize) -> Vec<OpenTy> {
        let bound = self.bound.get_mut();
        let first = bound.next;
        let taken = u32::try_from(count).unwrap_or(u32::MAX);
        bound.next = bound.next.saturating_add(taken);
        self.open.vars(first, count)
    }

    /// `ty` with each solved variable replaced by its bound type.
    pub fn settle(&mut self, ty: OpenTy) -> OpenTy {
        self.open.rebuild(ty, self.bound.get())
    }

    /// Settles `ty` and peels outer refinements.
    pub fn peel_refined(&mut self, ty: OpenTy) -> OpenTy {
        let at = self.settle(ty);
        self.open.unrefined(at)
    }

    /// `ty` without `none`, where its unrefined form holds `none`.
    pub fn present(&mut self, ty: OpenTy) -> Option<OpenTy> {
        let ty = self.peel_refined(ty);
        let ty = self.open.ty(ty);
        ty.holds_none().then(|| ty.without_none().id())
    }

    /// Settles `ty` and says it against the layer's symbols, citing design names by path.
    pub fn said(&mut self, ty: OpenTy) -> CitedText<Cited> {
        let ty = self.settle(ty);
        self.open.said(ty, self.reader.layer().names().symbols())
    }

    /// Where `var_ty` settles to an unsolved variable, binds that variable to `to`.
    pub fn bind_ty(&mut self, var_ty: OpenTy, to: OpenTy) -> bool {
        let var_ty = self.settle(var_ty);
        let Some(var) = self.open.var_of(var_ty) else {
            return false;
        };
        self.bound.get_mut().bind(self.open, var, to)
    }

    /// Where `arg` settles to a variable that `result` does not mention, binds
    /// it to `param`'s own type parameter and returns `true`.
    pub fn bind_unread(&mut self, arg: OpenTy, result: OpenTy, param: TypeParamId) -> bool {
        let (arg, result) = (self.settle(arg), self.settle(result));
        let Some(var) = self.open.var_of(arg) else {
            return false;
        };
        let read = self.open.find_var(result, &|held| held == var);
        let itself = self.open.param(param);
        read.is_none() && self.bound.get_mut().bind(self.open, var, itself)
    }

    /// Binds the first unsolved variable in `in_ty` to `to`, returning `true`
    /// when one was found and bound.
    pub fn bind_first_var(&mut self, in_ty: OpenTy, to: OpenTy) -> bool {
        let Some(var) = self.open.find_var(in_ty, &|_| true) else {
            return false;
        };
        self.bound.get_mut().bind(self.open, var, to)
    }

    /// Binds each unsolved variable carrying a default to that default, in creation order.
    pub fn take_defaults(&mut self) {
        for (var, default) in std::mem::take(&mut self.bound.get_mut().defaults) {
            let at = self.open.var(var);
            let at = self.open.rebuild(at, self.bound.get());
            if let Some(free) = self.open.var_of(at) {
                self.bound.get_mut().bind(self.open, free, default);
            }
        }
    }

    /// Runs `with` in a binding trial, keeping solved variables iff it returns
    /// [`Trial::Keep`].
    pub fn trial<T>(&mut self, with: impl FnOnce(Unifier<'_, 's>) -> (T, Trial)) -> T {
        let mark = self.bound.get().trail.len();
        self.bound.get_mut().trials = self.bound.get().trials.saturating_add(1);
        let (given, outcome) = with(Unifier {
            reader: self.reader,
            open: self.open,
            bound: BoundRef::Borrowed(self.bound.get_mut()),
        });
        let bound = self.bound.get_mut();
        bound.trials = bound.trials.saturating_sub(1);
        if matches!(outcome, Trial::Discard) {
            for var in bound.trail.split_off(mark) {
                bound.bound.remove(&var);
            }
        }
        if bound.trials == 0 {
            bound.trail.clear();
        }
        given
    }

    /// Fresh open type arguments for `of`, linking any defaulted parameters.
    pub fn args_of(&mut self, of: impl Into<Generic>) -> Vec<OpenTy> {
        let params = self
            .reader
            .layer()
            .names()
            .symbols()
            .type_params_of(of.into());
        let args = self.fresh(params.len());
        for (place, (param, arg)) in params.iter().zip(&args).enumerate() {
            let Some(default) = self.reader.default_of(*param) else {
                continue;
            };
            self.open.catch_up(self.reader.layer().types());
            let default = kind::TyVar::lift(self.open, default);
            let before = args.get(..place).unwrap_or_default();
            let filled = self
                .open
                .subst(default, params.get(..place).unwrap_or_default(), before);
            if let Some(var) = self.open.var_of(*arg) {
                self.bound.get_mut().default(var, filled);
            }
        }
        args
    }

    /// Fits `have` into `want`, solving open variables.
    pub fn fit(&mut self, have: OpenTy, want: OpenTy) -> Fit<Infer> {
        let mut rounds = 0;
        loop {
            let (have, want) = (self.settle(have), self.settle(want));
            let answer = self.reader.relation(self.open).fit(have, want);
            rounds += 1;
            match answer {
                Fit::Open(waits)
                    if rounds < read::OPEN_ROUNDS
                        && self.bound.get_mut().solve(self.open, &waits) => {}
                other @ (Fit::Fits(_)
                | Fit::Owed(_)
                | Fit::No(_)
                | Fit::Open(_)
                | Fit::Error(_)) => return other,
            }
        }
    }

    /// Joins `a` and `b`, solving open variables.
    pub fn join(&mut self, a: OpenTy, b: OpenTy) -> Answer<OpenTy, Infer> {
        let mut rounds = 0;
        loop {
            let (a, b) = (self.settle(a), self.settle(b));
            let answer = self.reader.layer().records().join(self.open, a, b);
            rounds += 1;
            match answer {
                Answer::Open(waits)
                    if rounds < read::OPEN_ROUNDS
                        && self.bound.get_mut().solve(self.open, &waits) => {}
                other @ (Answer::Yes(_) | Answer::No(_) | Answer::Open(_) | Answer::Error(_)) => {
                    return other;
                }
            }
        }
    }

    /// Whether `have` fits unconditionally into `want`, keeping bindings only on an error-free fit.
    pub fn within(&mut self, have: OpenTy, want: OpenTy) -> bool {
        self.trial(|mut u| match u.fit(have, want) {
            Fit::Fits(_) => (true, Trial::Keep),
            Fit::Error(_) => (true, Trial::Discard),
            Fit::Owed(_) | Fit::No(_) | Fit::Open(_) => (false, Trial::Discard),
        })
    }

    /// Settles `a` and `b` and checks whether they are disjoint.
    pub fn apart(&mut self, a: OpenTy, b: OpenTy) -> Apart<Infer> {
        let (a, b) = (self.settle(a), self.settle(b));
        self.reader.relation(self.open).apart(a, b)
    }

    /// Narrowed sum of the arms of `had` that overlap `ty`, or `None` when
    /// `had` is no sum or keeps none or all of its arms.
    ///
    /// # Errors
    /// A disjointness check hits a broken type.
    pub fn sum_arms(&mut self, had: OpenTy, ty: OpenTy) -> Result<Option<OpenTy>, Reported> {
        let had = self.peel_refined(had);
        let Some(arms) = self.open.sum_arms_of(had) else {
            return Ok(None);
        };
        let mut kept = Vec::new();
        for arm in &arms {
            if self.within(*arm, ty) {
                kept.push(*arm);
            } else if !self.apart(*arm, ty).disjoint()? {
                kept.push(ty);
            }
        }
        Ok(self.open.kept_arms(&arms, kept))
    }

    /// Sum of the arms of `had` not wholly within `ty`, when `ty` carries no inner refinement.
    pub fn arms_outside(&mut self, had: OpenTy, ty: OpenTy) -> Option<OpenTy> {
        if self.open.ty(ty).refined_within() {
            return None;
        }
        let had = self.peel_refined(had);
        let arms = self.open.sum_arms_of(had)?;
        let kept: Vec<OpenTy> = arms
            .iter()
            .copied()
            .filter(|arm| !self.within(*arm, ty))
            .collect();
        self.open.kept_arms(&arms, kept)
    }

    /// Splits the enum `ty` at `variant`, returning the taken variant alone
    /// when `only` and the remaining variants otherwise.
    pub fn variant_split(&mut self, ty: OpenTy, variant: VariantId, only: bool) -> Option<OpenTy> {
        let ty = self.peel_refined(ty);
        let split = self
            .open
            .split_enum(ty, &[variant], self.reader.layer().names().symbols())?;
        if only {
            split.taken
        } else {
            split.taken.and(split.left)
        }
    }

    /// The type `slot` of an attribute on `holder`, with the holes of a bare
    /// `template` given as the fields of the record, the one input of the
    /// op or the payload of the variant `holder` is. Any other slot, or
    /// holder, leaves it as it is.
    pub fn with_holes_of(&mut self, slot: OpenTy, holder: Holder) -> OpenTy {
        let bare = matches!(
            self.open.ty(slot).text_read(),
            TextRead::Template(Holes::Stated)
        );
        let Some(sym) = holder.declaration().filter(|_| bare) else {
            return slot;
        };
        self.holder_ty(sym).map_or(slot, |own| {
            self.open_mut().reference(RefTy::Template(Holes::Of(own)))
        })
    }

    /// The open type whose fields the declaration `sym` holds: a record, a
    /// variant's payload or an op's one input.
    fn holder_ty(&mut self, sym: Sym) -> Option<OpenTy> {
        if let Some(record) = RecordId::of(sym) {
            let args = self.args_of(record);
            return Some(self.open_mut().record(record, args));
        }
        if let Some(variant) = VariantId::of(sym) {
            return Some(self.open_mut().arm(variant));
        }
        let sigs = self.reader.layer().sigs();
        let ty = sigs.of(OpId::of(sym)?).ok()?.one_input()?.value.ty;
        Some(self.lift(ty))
    }

    /// Fresh open type of `variant` alone, with the fresh open type arguments
    /// of its enclosing enum when it belongs to one.
    pub fn variant_ty(&mut self, variant: VariantId) -> (OpenTy, Vec<OpenTy>) {
        match self.reader.layer().names().symbols().enum_of(variant) {
            Some(of) => {
                let all = self.reader.layer().names().symbols().variants(of).to_vec();
                let args = self.args_of(of);
                let ty = self.open.variants(of, args.clone(), vec![variant], &all);
                (ty, args)
            }
            None => (self.open.arm(variant), Vec::new()),
        }
    }

    /// Fits `have` into `asked` in a rolled-back trial with each mention of an
    /// unsolved variable in `slots` split into a fresh variable, returning
    /// `(slot_index, bound_ty)` for each mention that the fit bound.
    pub fn mentions(
        &mut self,
        (have, asked): (OpenTy, OpenTy),
        slots: &[OpenTy],
    ) -> Vec<(usize, OpenTy)> {
        let vars: Vec<(usize, Infer)> = slots
            .iter()
            .enumerate()
            .filter_map(|(slot, ty)| {
                let ty = self.settle(*ty);
                Some((slot, self.open.var_of(ty)?))
            })
            .collect();
        let (have, asked) = (self.settle(have), self.settle(asked));
        let (have, mut each) = self.bound.get_mut().each_mention(self.open, have, &vars);
        let (asked, more) = self.bound.get_mut().each_mention(self.open, asked, &vars);
        each.extend(more);
        self.trial(|mut u| {
            let mut said = Vec::new();
            for _ in 0..read::OPEN_ROUNDS {
                let (have, asked) = (u.settle(have), u.settle(asked));
                let fit = u.reader.relation(u.open).fit(have, asked);
                let waits = match fit {
                    Fit::Open(waits) => waits,
                    Fit::Fits(_) | Fit::Owed(_) | Fit::No(_) | Fit::Error(_) => break,
                };
                let against = waits.against(u.open);
                if !u.bound.get_mut().bind(u.open, waits.var, against) {
                    break;
                }
                if let Some((_, slot)) = each.iter().find(|(own, _)| *own == waits.var) {
                    said.push((*slot, against));
                }
            }
            (said, Trial::Discard)
        })
    }

    /// Words a type mismatch `inner` between `have` and `want`.
    pub fn mismatch_said(
        &mut self,
        have: OpenTy,
        want: OpenTy,
        inner: &Mismatch<Infer>,
    ) -> CitedText<Cited> {
        inner.said(
            (have, want),
            self.open,
            self.bound.get(),
            self.reader.layer().sigs(),
        )
    }

    /// Lifts kept `id` into `self.open`, catching `open` up with the layer's types.
    pub fn lift(&mut self, id: TyId) -> OpenTy {
        self.open.catch_up(self.reader.layer().types());
        kind::TyVar::lift(self.open, id)
    }

    /// Allocates one fresh open type variable.
    pub fn fresh_one(&mut self) -> OpenTy {
        let bound = self.bound.get_mut();
        let next = bound.next;
        bound.next = next.saturating_add(1);
        self.open.var(Infer::new(next))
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
        let (have, other, at) = (self.settle(have), self.settle(other), self.settle(at));
        let relation = self.reader.relation(self.open);
        relation
            .comparable((have, other), at, compared)
            .map_err(|refused| {
                let symbols = self.reader.layer().names().symbols();
                refused.said(self.open, self.bound.get(), symbols)
            })
    }

    /// Opens a [`Closing`] over this unifier's solved variables into the layer's kept types.
    pub fn closing(&mut self) -> Closing<'_> {
        Closing::new(self.open, self.bound.get(), self.reader.signed)
    }
}

struct Mentions<'v> {
    vars: &'v [(usize, Infer)],
    next: Cell<u32>,
    each: Cell<Vec<(Infer, usize)>>,
}

impl Solved<Infer> for Mentions<'_> {
    fn solved(&self, types: &mut Types<Infer>, var: Infer) -> Option<TyId<Infer>> {
        let &(slot, _) = self.vars.iter().find(|(_, candidate)| *candidate == var)?;
        let own = Infer::new(self.next.get());
        let made = types.var(own);
        self.next.set(self.next.get().saturating_add(1));
        let mut each = self.each.take();
        each.push((own, slot));
        self.each.set(each);
        Some(made)
    }
}

impl Solved<Infer> for Bindings {
    fn solved(&self, types: &mut Types<Infer>, var: Infer) -> Option<TyId<Infer>> {
        let bound = *self.bound.get(&var)?;
        Some(types.rebuild(bound, self))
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
        Closing {
            open,
            bound,
            signed,
        }
    }
}

impl Closing<'_> {
    /// Words an unsolved-type diagnostic at `at`, or reuses the enclosing failure in `under`.
    pub fn unsolved(&self, under: &[Reported], at: NodeRef) -> Reported {
        under.last().cloned().unwrap_or_else(|| {
            let what = "cannot tell the type of this, write it";
            let span = self.signed.names().files().span(at);
            Reported::new(error_code!(TypesCode::Form), span, what.into())
        })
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
        let closed = self.close(ty).map_err(|_| self.unsolved(under, at))?;
        Ok(self.signed.asks(closed))
    }

    /// The fields the holes `holes_at` name, read of the type `closed` by the
    /// one member read, or none where it holds no fields for them to name.
    fn hole_members(
        &mut self,
        closed: TyId,
        holes_at: &[(NodeRef, Name)],
    ) -> Option<Vec<(NodeRef, Named)>> {
        let names = &self.signed.names;
        let symbols = names.symbols();
        let sigs = Signatures::new(&self.signed.typing.sigs, symbols, names.layouts());
        let records = Records::new(
            &self.signed.typing.shapes,
            names.layouts(),
            sigs,
            &self.signed.typing.roles,
        );
        let types = &mut self.signed.typing.types;
        let mut found = Vec::new();
        for (node, name) in holes_at {
            let key = MemberKey::Name(name);
            let read = records.member(types, closed, key);
            let read = read.and_then(|read| read.joined(|a, b| records.join(types, a, b).found()));
            let resolved = match read {
                Ok(read) => Resolution::Is(Sym::from(read.first)),
                Err(unread) if unread.no_member() => {
                    let at = names.files().span(*node);
                    let written = key.said(symbols);
                    let say = &mut |ty| types.said(ty, symbols);
                    Resolution::Missed(unread.miss_by_name(closed, &written, at, say))
                }
                Err(_) => return None,
            };
            let missed = |miss: Miss| names.missed(*node, name, miss);
            if let Some(is) = resolved.missed_as(missed).settled() {
                found.push((*node, is));
            }
        }
        (!holes_at.is_empty()).then_some(found)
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
        let rest = |why: &Reported| {
            holes_at
                .iter()
                .map(|(node, _)| (*node, Named::Missed(why.clone())))
                .collect::<Vec<_>>()
        };
        let code = holes_at.iter().map(|(node, _)| (*node, Named::Code));
        let Some(holes_ty) = holes.fields_of() else {
            if holes_at.is_empty() {
                return Ok(());
            }
            let what = CitedText::new().text(
                "a template with no type argument has holes only as an attribute's field on an \
                 op, a record or a variant: write `template[R]` for the record R whose fields \
                 they name",
            );
            let why = Reported::new(
                error_code!(TypesCode::Template),
                self.signed.names().files().span(at),
                what.into(),
            );
            settled.extend(rest(&why));
            return Err(why);
        };
        let Ok(closed) = self.close(holes_ty) else {
            let why = self.unsolved(under, at);
            settled.extend(rest(&why));
            return Err(why);
        };
        let hole_kind = self.signed.types().ty(closed).holes_name();
        let record = match hole_kind {
            HolesName::Code => {
                settled.extend(code);
                return Ok(());
            }
            HolesName::Broken(why) => {
                settled.extend(rest(&why));
                return Ok(());
            }
            HolesName::Fields(record, _) => Some(record),
            HolesName::Nothing => {
                if let Some(read) = self.hole_members(closed, holes_at) {
                    settled.extend(read);
                    return Ok(());
                }
                None
            }
        };
        let names = self.signed.names();
        let fielded = record.filter(|record| {
            let fields = LaidOut::found(names.layouts(), *record);
            !matches!(fields, Some(Ok(layout)) if layout.members().is_empty())
        });
        let Some(record) = fielded else {
            if holes_at.is_empty() {
                return Ok(());
            }
            let said = self.signed.types().said(closed, names.symbols());
            let what = CitedText::new()
                .text("the holes of a template name the fields of a record, and a ")
                .then(&said)
                .text(
                    " has none: state the record they name, as a `file` or a `dir` does in its \
                     `keys` field",
                );
            let why = Reported::new(
                error_code!(TypesCode::Template),
                names.files().span(at),
                what.into(),
            );
            settled.extend(rest(&why));
            return Err(why);
        };
        for (node, name) in holes_at {
            let found = names.layouts().field(record, name).map(Sym::from);
            let missed = |miss: Miss| names.missed(*node, name, miss);
            let Some(is) = found.missed_as(missed).settled() else {
                continue;
            };
            settled.push((*node, is));
        }
        Ok(())
    }

    /// The kept type of the open type `ty`, each variable replaced by what
    /// [`Bindings`] says it stands for, closed into the layer's kept types.
    ///
    /// # Errors
    /// It holds a variable nothing solved, which is given.
    pub fn close(&mut self, mut ty: OpenTy) -> Result<TyId, Infer> {
        let mut seen = Vec::new();
        while let TyForm::Var(kind::kinds::Var(var)) = *self.open.kind(ty) {
            if seen.contains(&var) {
                return Err(var);
            }
            seen.push(var);
            ty = self.bound.get(var).ok_or(var)?;
        }
        let kind = MapParts::<NoVar, _, Infer>::try_map_parts(self.open.kind(ty), self)?;
        Ok(self.signed.typing.types.make(kind))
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
        let closed = self.close(ty);
        let span = check.then(|| self.signed.names().files().span(at));
        let unsolved = self.unsolved(under, at);
        self.signed.kept_from(closed, kind, span, || unsolved)
    }
}

impl MapStageId<Types<Infer>, TyForm<Infer>> for Closing<'_> {
    type ToC = Types;
    type ToK = TyForm;
    type Err = Infer;

    fn id(&mut self, id: TyId<Infer>) -> Result<TyId, Infer> {
        self.close(id)
    }
}

impl MapVar<Infer, NoVar> for Closing<'_> {
    type Err = Infer;

    fn var(&mut self, var: &Infer) -> Result<NoVar, Infer> {
        Err(*var)
    }
}
