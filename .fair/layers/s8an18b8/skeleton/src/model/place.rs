//! Where a step reads and writes: places, their roots and the reach
//! of a set of them.

use std::collections::BTreeSet;

use fair_base::{Cited, CitedText, Is};
use fair_lang_base::Diagnosed;
use fair_syntax::NodeRef;

use super::called_at::Called;
use super::instance_of::Whose;
use super::machine::Frame;
use crate::elaborated::HasTerms;
use fair_names::symbols::forms::{FormLocal, StatePlace};
use fair_names::symbols::{FieldId, FnId, MachineId, OpId, ParamId, Sym, Symbols, ValueId, VarId};
use fair_terms::{Passed, PlaceRef, ReadsAll, Rooted};
use fair_types::kind::TyId;
use fair_types::{MachineLine, Signatures};

/// Why a signature reaches every place.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
enum ReachesAllOf {
    /// A call of this function, which has no body and is none the checker gives.
    Undescribed(FnId),
    /// A call of this op: the steps of the component that serves it say what it reads.
    Op(OpId),
    /// `since` or `last`, which read what the run has done.
    History(FnId),
    /// A step's call of this op, which writes, on a value of a provider:
    /// its definition is read at no call yet.
    Answering(OpId),
    /// Why a term's own read reaches every place, in the body of this declaration.
    Term(ReadsAll, Sym),
    /// The body of this declaration holds an error.
    Failed(Sym),
    /// What an effect's line names as read or written, or an argument written through a parameter.
    NotAPlace(NodeRef),
    /// `unwind` in the `do` list of this effect, or of a transition of this machine.
    Unwind(Sym),
}

/// Why a signature or call may reach every place.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub struct ReachesAll(ReachesAllOf);

impl ReachesAll {
    pub(crate) const fn undescribed(of: FnId) -> ReachesAll {
        todo!()
    }

    pub(crate) const fn op(of: OpId) -> ReachesAll {
        todo!()
    }

    pub(crate) const fn history(of: FnId) -> ReachesAll {
        todo!()
    }

    pub(crate) const fn term(all: ReadsAll, owner: Sym) -> ReachesAll {
        todo!()
    }

    pub(crate) const fn not_a_place(at: NodeRef) -> ReachesAll {
        todo!()
    }

    pub(crate) const fn unwind(of: Sym) -> ReachesAll {
        todo!()
    }

    /// A call of a routine whose body, of the declaration `of`, holds an error.
    #[must_use]
    pub const fn failed(of: Sym) -> ReachesAll {
        todo!()
    }

    /// A step's call of `op`, which writes, on a value of a provider.
    #[must_use]
    pub const fn answering(op: OpId) -> ReachesAll {
        todo!()
    }

    /// Why a call may write any place, as a message says it, each name cited.
    #[must_use]
    pub fn said(&self, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }
}

/// What is read of a root as a message says it, each design name cited:
/// every field or member in `through`, outermost first, by its own path,
/// innermost first, parted by " of ", then the root `root` already said.
/// The one way a root and the fields read of it are worded.
#[must_use]
pub fn said_through(
    root: CitedText<Cited>,
    through: impl DoubleEndedIterator<Item = Sym>,
    symbols: &Symbols,
) -> CitedText<Cited> {
    todo!()
}

/// A root and the fields read of it in turn. A place holds each place
/// whose path goes on from its own, so reading or writing it reads or
/// writes all of them. A path that would read a field twice is cut, so
/// a place stands for a region of what a step changes, never one value.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub struct Place {
    root: Root,
    path: Box<[FieldId]>,
}

impl Place {
    /// The instance of the machine that does a function or an effect,
    /// which a call puts its caller's instance in place of.
    #[must_use]
    pub fn doer() -> Place {
        todo!()
    }

    /// The instance `machine` runs over: what the var holds where its state
    /// is a field of a var, read the way the var's other fields are, and
    /// the machine's own instance otherwise.
    pub(crate) fn instance<L: HasTerms + ?Sized>(layer: &L, machine: MachineId) -> Place {
        todo!()
    }

    /// Any one member of those `machine` runs an instance for.
    pub(crate) fn any_member(machine: MachineId) -> Place {
        todo!()
    }

    /// The instance `machine`, whose line is `line`, runs over.
    pub(crate) fn over(machine: MachineId, line: &MachineLine) -> Place {
        todo!()
    }

    /// The place `place` is, where `doer` is the instance the body reads,
    /// and none where its local names no root.
    #[must_use]
    pub(crate) fn of(place: &PlaceRef<'_>, doer: &Place) -> Option<Place> {
        todo!()
    }

    /// What the store's value `value` holds.
    pub(crate) fn of_store(value: ValueId) -> Place {
        todo!()
    }

    /// The whole parameter `param`.
    pub(crate) fn param(param: ParamId) -> Place {
        todo!()
    }

    /// The whole of what a call passes as `passed`, in the body it calls.
    #[must_use]
    pub fn passed(passed: Passed) -> Place {
        todo!()
    }

    /// The place `path` under `root`. A path that reads a field a second
    /// time is cut before it, so the place holds the longer one and a
    /// recursive call adds no place without end.
    #[must_use]
    pub fn at(root: Root, path: &[FieldId]) -> Place {
        todo!()
    }

    /// The place as a call made where the instance is `doer` and the
    /// arguments are `args` reaches it: none where it is of a parameter
    /// whose argument names no place.
    pub(crate) fn called(&self, doer: &Place, args: &[(Passed, Option<Place>)]) -> Called {
        todo!()
    }

    /// The place `path` under this one.
    #[must_use]
    pub(crate) fn under(&self, path: &[FieldId]) -> Place {
        todo!()
    }

    /// What the place is read of.
    #[must_use]
    pub const fn root(&self) -> Root {
        todo!()
    }

    /// The fields read of the root, outermost first.
    #[must_use]
    pub fn path(&self) -> &[FieldId] {
        todo!()
    }

    /// Whether this place is `other` or holds it.
    #[must_use]
    pub fn holds(&self, other: &Place) -> bool {
        todo!()
    }

    /// Whether writing one of the two changes what the other holds.
    #[must_use]
    pub fn meets(&self, other: &Place) -> bool {
        todo!()
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Is)]
#[is(on = Reach)]
enum ReachOf {
    /// These places, and each place one of them holds. None of them:
    /// nothing.
    Places(BTreeSet<Place>),
    /// Every place.
    Everything(ReachesAll),
}

/// The places a signature reads or writes: some places, or every place
/// for a reason.
#[derive(Clone, Debug, Diagnosed)]
pub struct Reach(ReachOf);

impl Reach {
    /// No place.
    pub const NOTHING: Reach = Reach(ReachOf::Places(BTreeSet::new()));

    /// Every place, for `why`.
    #[must_use]
    pub fn all(why: impl Into<ReachesAll>) -> Reach {
        todo!()
    }

    /// The places `places`, as they are.
    pub(crate) const fn of_places(places: BTreeSet<Place>) -> Reach {
        todo!()
    }

    /// The places, none where it reaches every place.
    #[must_use]
    pub(crate) const fn places(&self) -> Option<&BTreeSet<Place>> {
        todo!()
    }

    /// Whether it may touch a place `meets` picks, every place where it
    /// reaches all.
    pub fn touches(&self, meets: impl Fn(&Place) -> bool) -> bool {
        todo!()
    }

    /// Adds `place`, keeping no place another holds. Whether it grew.
    pub(crate) fn add(&mut self, place: Place) -> bool {
        todo!()
    }

    /// Reaches every place, for `why` where it did not yet. Whether it grew.
    pub(crate) fn everything(&mut self, why: impl Into<ReachesAll>) -> bool {
        todo!()
    }

    /// Whether a place one reaches meets a place the other does.
    #[must_use]
    pub(crate) fn meets(&self, other: &Reach) -> bool {
        todo!()
    }

    /// Whether this frame covers a write to `place`: `Written` where a place in
    /// it holds `place` (at or below it), `Open` where it reaches every place,
    /// and `Kept` otherwise.
    #[must_use]
    pub(crate) fn frame(&self, place: &Place) -> Frame {
        todo!()
    }

    /// What writing this reach across a step does to `place`: `Written` where
    /// any place in it meets `place` (at, above, or below), `Open` where it
    /// reaches every place, and `Kept` otherwise.
    #[must_use]
    pub fn changes(&self, place: &Place) -> Frame {
        todo!()
    }

    /// Adds what `other` reaches. Whether it grew.
    pub fn join(&mut self, other: Reach) -> bool {
        todo!()
    }

    /// Each of `among` whose `reads` meet what it reaches, or what one so found
    /// reads, which it reaches afterwards.
    pub(crate) fn gather<'a, T>(
        &mut self,
        mut among: Vec<&'a T>,
        reads: impl Fn(&'a T) -> &'a Reach,
    ) -> Vec<&'a T> {
        todo!()
    }
}

// The places of `places`, each kept once, none another holds.
impl FromIterator<Place> for Reach {
    fn from_iter<I: IntoIterator<Item = Place>>(places: I) -> Reach {
        todo!()
    }
}

/// What a place is read of: a var, a parameter, the value an op answers,
/// an op's input, a machine's instance or the store.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
enum RootOf {
    /// What a step changes and a term reads: a var.
    Held(VarId),
    /// A parameter of the function or effect whose signature names the
    /// place. A call puts its argument there.
    Param(ParamId),
    /// The value that answers the op whose definition names the place. A
    /// call puts the value it is made on there.
    Answering,
    /// The `0`-based input parameter of the op whose line names the place. A
    /// call puts its argument there.
    Input(usize),
    /// An instance of a machine.
    Instance(Whose),
    /// A file, a dir or a log of the store, declared by a value line:
    /// what it holds, which the value only names.
    Store(ValueId),
}

/// What a place is read of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub struct Root(RootOf);

impl Root {
    /// The value that answers the op whose definition names the place.
    pub(crate) const ANSWERING: Root = Root(RootOf::Answering);

    /// The `index`-th input of the op whose line names the place.
    pub(crate) const fn input(index: usize) -> Root {
        todo!()
    }

    /// The root of what a term names a step change by.
    #[must_use]
    pub fn of(held: StatePlace) -> Root {
        todo!()
    }

    /// The var or store place this root names, none for an instance, parameter,
    /// answering value, or op input.
    #[must_use]
    pub const fn state_place(self) -> Option<StatePlace> {
        todo!()
    }

    /// The parameter `param`.
    pub(crate) const fn of_param(param: ParamId) -> Root {
        todo!()
    }

    /// The instance `whose` names.
    pub(crate) const fn instance(whose: Whose) -> Root {
        todo!()
    }

    /// What the store's value `value` holds.
    pub(crate) const fn of_store(value: ValueId) -> Root {
        todo!()
    }

    /// What a call passes there, none where a call puts nothing there.
    pub(crate) const fn passed(self) -> Option<Passed> {
        todo!()
    }

    /// Whether it is any one member of those a machine runs an instance for.
    #[must_use]
    pub const fn is_any_member(self) -> bool {
        todo!()
    }

    /// Whether it is the doer's instance, which a call puts its caller's
    /// instance in place of.
    pub(crate) const fn is_doer(self) -> bool {
        todo!()
    }

    /// The var held, none otherwise.
    #[must_use]
    pub(crate) const fn held(self) -> Option<VarId> {
        todo!()
    }

    /// Whether this root is the held variable `var`.
    #[must_use]
    pub fn is_var(self, var: VarId) -> bool {
        todo!()
    }

    /// The stored value, none otherwise.
    #[must_use]
    pub(crate) const fn store(self) -> Option<ValueId> {
        todo!()
    }

    /// Whether a call puts the value there: a parameter, `this` or an op's input.
    #[must_use]
    pub const fn given_by_call(self) -> bool {
        todo!()
    }

    /// Whether it is a machine's instance, decided for each.
    #[must_use]
    pub(crate) const fn is_instance(self) -> bool {
        todo!()
    }

    /// The type it holds, `doer` being the type of the doer's instance.
    /// None for an op's own places, which a call names, and the store.
    #[must_use]
    pub fn ty(self, sigs: Signatures<'_>, doer: Option<TyId>) -> Option<TyId> {
        todo!()
    }

    /// What it reads of, as a message says it, each design name cited.
    #[must_use]
    pub fn said(self, symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }
    /// What `self` followed by `fields` reads, as a message says it: a field of
    /// the machine's instance omits "the instance".
    #[must_use]
    pub fn said_fields(self, fields: &[FieldId], symbols: &Symbols) -> CitedText<Cited> {
        todo!()
    }
}
/// A [`Place`] bound to its [`Modelled`](crate::model::Modelled), so callers can
/// ask its wording, store, or var directly on the place.
#[derive(Clone, Debug)]
pub struct PlaceAt<'m> {
    model: &'m crate::model::Modelled,
    place: Place,
}

impl PartialEq for PlaceAt<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for PlaceAt<'_> {}

impl<'m> PlaceAt<'m> {
    /// Binds `place` to `model`.
    #[must_use]
    pub(crate) const fn new(model: &'m crate::model::Modelled, place: Place) -> PlaceAt<'m> {
        todo!()
    }

    /// The place as a message says it, each design name cited: a field of the
    /// instance leaves the instance out.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        todo!()
    }

    /// The declared value whose store this place is of, none for another root.
    #[must_use]
    pub fn store(
        &self,
    ) -> Option<crate::model::declared::Declared<'m, crate::model::declared::kind::Value>> {
        todo!()
    }

    /// The underlying place without its model binding.
    #[must_use]
    pub const fn raw(&self) -> &Place {
        todo!()
    }

    /// The var this place is rooted at, none for a local, an instance, or a store.
    #[must_use]
    pub fn var(
        &self,
    ) -> Option<crate::model::declared::Declared<'m, crate::model::declared::kind::Var>> {
        todo!()
    }
}

/// A set of places bound to the [`crate::model::Modelled`] they belong to.
#[derive(Clone, Debug)]
pub struct ReachAt<'m> {
    model: &'m crate::model::Modelled,
    reach: std::borrow::Cow<'m, Reach>,
}

impl<'m> ReachAt<'m> {
    /// Binds a borrowed `reach` to `model`.
    #[must_use]
    pub(crate) const fn borrowed(
        model: &'m crate::model::Modelled,
        reach: &'m Reach,
    ) -> ReachAt<'m> {
        todo!()
    }

    /// Binds an owned `reach` to `model`.
    #[must_use]
    pub(crate) const fn owned(model: &'m crate::model::Modelled, reach: Reach) -> ReachAt<'m> {
        todo!()
    }

    /// Each place in the reach, bound to its model; none when it may reach every place.
    #[must_use]
    pub fn places(&self) -> Option<Vec<PlaceAt<'m>>> {
        todo!()
    }

    /// The underlying reach without its model binding.
    #[must_use]
    pub fn raw(&self) -> &Reach {
        todo!()
    }

    /// What a step writing these places does to `place`.
    #[must_use]
    pub fn frame(&self, place: &PlaceAt<'_>) -> Frame {
        todo!()
    }
}
