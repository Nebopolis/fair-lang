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
use fair_names::symbols::{
    FieldId, FnId, Group as _, MachineId, OpId, ParamId, Sym, Symbols, ValueId, VarId,
};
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
        ReachesAll(ReachesAllOf::Undescribed(of))
    }

    pub(crate) const fn op(of: OpId) -> ReachesAll {
        ReachesAll(ReachesAllOf::Op(of))
    }

    pub(crate) const fn history(of: FnId) -> ReachesAll {
        ReachesAll(ReachesAllOf::History(of))
    }

    pub(crate) const fn term(all: ReadsAll, owner: Sym) -> ReachesAll {
        ReachesAll(ReachesAllOf::Term(all, owner))
    }

    pub(crate) const fn not_a_place(at: NodeRef) -> ReachesAll {
        ReachesAll(ReachesAllOf::NotAPlace(at))
    }

    pub(crate) const fn unwind(of: Sym) -> ReachesAll {
        ReachesAll(ReachesAllOf::Unwind(of))
    }

    /// A call of a routine whose body, of the declaration `of`, holds an error.
    #[must_use]
    pub const fn failed(of: Sym) -> ReachesAll {
        ReachesAll(ReachesAllOf::Failed(of))
    }

    /// Whether it undoes what the steps before it did, so that leaving every
    /// place as it was is not one of the things it may do.
    #[must_use]
    pub const fn undoes(&self) -> bool {
        matches!(self.0, ReachesAllOf::Unwind(_))
    }

    /// The declaration or node that caused the reach to be open, and whether
    /// it was an elaboration failure.
    pub(crate) fn origin(self) -> Result<(Sym, bool), NodeRef> {
        match self.0 {
            ReachesAllOf::Failed(sym) => Ok((sym, true)),
            ReachesAllOf::Undescribed(of) | ReachesAllOf::History(of) => Ok((of.symbol(), false)),
            ReachesAllOf::Op(of) => Ok((of.symbol(), false)),
            ReachesAllOf::Term(_, sym) | ReachesAllOf::Unwind(sym) => Ok((sym, false)),
            ReachesAllOf::NotAPlace(at) => Err(at),
        }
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
    let mut said = CitedText::new();
    for (at, member) in through.rev().enumerate() {
        if at > 0 {
            said = said.text(" of ");
        }
        said = said.cite(symbols.path(member));
    }
    if root.is_empty() {
        said
    } else if said.is_empty() {
        root
    } else {
        said.text(" of ").then(&root)
    }
}

/// One step along the path of a place or an atom: a record field, or what a
/// `reads_held` function reads of a stored thing.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub enum Part {
    /// A field of a record.
    Field(FieldId),
    /// What a `reads_held` function reads of a held thing.
    Read(FnId),
}

impl Part {
    /// The field id, where this part is a record field.
    #[must_use]
    pub const fn field(self) -> Option<FieldId> {
        match self {
            Part::Field(id) => Some(id),
            Part::Read(_) => None,
        }
    }

    /// The function id, where this part is a held read.
    #[must_use]
    pub const fn read(self) -> Option<FnId> {
        match self {
            Part::Read(id) => Some(id),
            Part::Field(_) => None,
        }
    }

    /// The symbol of this part.
    #[must_use]
    pub fn symbol(self) -> Sym {
        use fair_names::symbols::Group as _;
        match self {
            Part::Field(id) => id.symbol(),
            Part::Read(id) => id.symbol(),
        }
    }
}

/// A root and the parts read of it in turn. A place holds each place
/// whose path goes on from its own, so reading or writing it reads or
/// writes all of them. A path that would read a part twice is cut, so
/// a place stands for a region of what a step changes, never one value.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub struct Place {
    root: Root,
    path: Box<[Part]>,
    /// Whether only the value a call passes there is read, and not what the
    /// store holds under a file, dir or log it names.
    value_alone: bool,
}

impl Place {
    /// The instance of the machine that does a function or an effect,
    /// which a call puts its caller's instance in place of.
    #[must_use]
    pub fn doer() -> Place {
        Place::at(Root::instance(Whose::Doer), &[])
    }

    /// The instance `machine` runs over: what the var holds where its state
    /// is a field of a var, read the way the var's other fields are, and
    /// the machine's own instance otherwise.
    pub(crate) fn instance<L: HasTerms + ?Sized>(layer: &L, machine: MachineId) -> Place {
        let line = layer
            .signed()
            .sigs()
            .of(machine)
            .ok()
            .and_then(|sig| sig.line.as_ref().ok());
        match line {
            Some(line) => Place::over(machine, line),
            None => Place::at(Root::instance(Whose::of_machine(machine)), &[]),
        }
    }

    /// Any one member of those `machine` runs an instance for.
    pub(crate) fn any_member(machine: MachineId) -> Place {
        Place::at(Root::instance(Whose::AnyMember(machine)), &[])
    }

    /// The instance `machine`, whose line is `line`, runs over.
    pub(crate) fn over(machine: MachineId, line: &MachineLine) -> Place {
        match line.runs_over() {
            Some((root, to)) => Place::at_fields(Root::of(root), to),
            None => Place::at(Root::instance(Whose::of_machine(machine)), &[]),
        }
    }

    /// The place `place` is, where `doer` is the instance the body reads,
    /// and none where its local names no root.
    #[must_use]
    pub(crate) fn of(place: &PlaceRef<'_>, doer: &Place) -> Option<Place> {
        let (rooted, fields) = place.rooted()?;
        Some(match rooted {
            Rooted::Held(held) => Place::at_fields(Root::of(held), fields),
            Rooted::Instance => doer.under_fields(fields),
            Rooted::Param(param) => Place::at_fields(Root::of_param(param), fields),
            Rooted::Answering => Place::at_fields(Root::ANSWERING, fields),
            Rooted::Input(index) => Place::at_fields(Root::input(index), fields),
        })
    }

    /// What the store's value `value` holds.
    pub(crate) fn of_store(value: ValueId) -> Place {
        Place::at(Root::of_store(value), &[])
    }

    /// The whole parameter `param`.
    pub(crate) fn param(param: ParamId) -> Place {
        Place::at(Root::of_param(param), &[])
    }

    /// The whole of what a call passes as `passed`, in the body it calls.
    #[must_use]
    pub fn passed(passed: Passed) -> Place {
        let root = match passed {
            Passed::Param(param) => RootOf::Param(param),
            Passed::Answering => RootOf::Answering,
            Passed::Input(index) => RootOf::Input(index),
        };
        Place::at(Root(root), &[])
    }

    /// The place `path` under `root`. A path that reads a part a second
    /// time is cut before it, so the place holds the longer one and a
    /// recursive call adds no place without end.
    #[must_use]
    pub fn at(root: Root, path: &[Part]) -> Place {
        let mut kept: Vec<Part> = Vec::with_capacity(path.len());
        for part in path {
            if kept.contains(part) {
                break;
            }
            kept.push(*part);
        }
        Place {
            root,
            path: kept.into(),
            value_alone: false,
        }
    }

    /// The place along field steps `fields` under `root`.
    #[must_use]
    pub fn at_fields(root: Root, fields: &[FieldId]) -> Place {
        let parts: Vec<Part> = fields.iter().copied().map(Part::Field).collect();
        Place::at(root, &parts)
    }

    /// The place, where what reads it reads the value there alone. Only what a
    /// call passes may name a thing of the store, so any other is as it was.
    pub(crate) fn by_value(self) -> Place {
        Place {
            value_alone: self.root.given_by_call(),
            ..self
        }
    }

    /// The place as a call made where the instance is `doer` and the
    /// arguments are `args` reaches it: none where it is of a parameter
    /// whose argument names no place, or a value the design declares.
    pub(crate) fn called(&self, doer: &Place, args: &[(Passed, Option<Place>)]) -> Called {
        if self.root.is_doer() {
            return Called::At(doer.under(&self.path));
        }
        let Some(given) = self.root.passed() else {
            return Called::At(self.clone());
        };
        match args.iter().find(|(of, _)| *of == given) {
            Some((_, Some(arg))) if !self.value_alone => Called::At(arg.under(&self.path)),
            Some((_, Some(arg))) if arg.is_stored() => Called::Declared,
            Some((_, Some(arg))) => Called::At(arg.under(&self.path).by_value()),
            Some((_, None)) => Called::NoPlace,
            None => Called::NoArg,
        }
    }

    /// The place `path` under this one.
    #[must_use]
    pub fn under(&self, path: &[Part]) -> Place {
        let whole: Vec<Part> = self.path.iter().chain(path).copied().collect();
        Place::at(self.root, &whole)
    }

    /// The place along field steps `fields` under this one.
    #[must_use]
    pub fn under_fields(&self, fields: &[FieldId]) -> Place {
        let whole: Vec<Part> = self
            .path
            .iter()
            .copied()
            .chain(fields.iter().copied().map(Part::Field))
            .collect();
        Place::at(self.root, &whole)
    }

    /// What the place is read of.
    #[must_use]
    pub const fn root(&self) -> Root {
        self.root
    }

    /// Whether it is of a file or another thing of the store.
    #[must_use]
    pub const fn is_stored(&self) -> bool {
        matches!(self.root.state_place(), Some(StatePlace::Store(_)))
    }

    /// The parts read of the root, outermost first.
    #[must_use]
    pub fn path(&self) -> &[Part] {
        &self.path
    }

    /// Whether this place is `other` or holds it. The value alone holds
    /// nothing of what the store holds under it.
    #[must_use]
    pub fn holds(&self, other: &Place) -> bool {
        self.leads_to(other) && (other.value_alone || !self.value_alone)
    }

    /// Whether writing one of the two changes what the other holds.
    #[must_use]
    pub fn meets(&self, other: &Place) -> bool {
        self.leads_to(other) || other.leads_to(self)
    }

    /// Whether the path of `other` goes on from this one's, or is it.
    fn leads_to(&self, other: &Place) -> bool {
        self.root == other.root && other.path.starts_with(&self.path)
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
        Reach(ReachOf::Everything(why.into()))
    }

    /// The places `places`, as they are.
    pub(crate) const fn of_places(places: BTreeSet<Place>) -> Reach {
        Reach(ReachOf::Places(places))
    }

    /// The places, none where it reaches every place.
    #[must_use]
    pub const fn places(&self) -> Option<&BTreeSet<Place>> {
        match &self.0 {
            ReachOf::Places(places) => Some(places),
            ReachOf::Everything(_) => None,
        }
    }

    /// Why it reaches every place, none where its places are known.
    #[must_use]
    pub(crate) const fn everything_why(&self) -> Option<ReachesAll> {
        match self.0 {
            ReachOf::Everything(why) => Some(why),
            ReachOf::Places(_) => None,
        }
    }

    /// Whether it may touch a place `meets` picks, every place where it
    /// reaches all.
    pub fn touches(&self, meets: impl Fn(&Place) -> bool) -> bool {
        match &self.0 {
            ReachOf::Places(places) => places.iter().any(meets),
            ReachOf::Everything(_) => true,
        }
    }

    /// Whether it reaches every place for an error alone: which it does reach is not known,
    /// and the error is the finding.
    pub(crate) const fn is_unread(&self) -> bool {
        matches!(
            self.0,
            ReachOf::Everything(ReachesAll(ReachesAllOf::Failed(_)))
        )
    }

    /// Adds `place`, keeping no place another holds. Whether it grew.
    pub(crate) fn add(&mut self, place: Place) -> bool {
        match &mut self.0 {
            ReachOf::Everything(_) => false,
            ReachOf::Places(set) => {
                if set.iter().any(|held| held.holds(&place)) {
                    return false;
                }
                set.retain(|held| !place.holds(held));
                set.insert(place)
            }
        }
    }

    /// Reaches every place, for `why` where it did not yet. Whether it grew.
    pub(crate) fn everything(&mut self, why: impl Into<ReachesAll>) -> bool {
        match self.0 {
            ReachOf::Everything(_) => false,
            ReachOf::Places(_) => {
                self.0 = ReachOf::Everything(why.into());
                true
            }
        }
    }

    /// Whether a place one reaches meets a place the other does.
    #[must_use]
    pub fn meets(&self, other: &Reach) -> bool {
        match (&self.0, &other.0) {
            (ReachOf::Everything(_), ReachOf::Places(_) | ReachOf::Everything(_))
            | (ReachOf::Places(_), ReachOf::Everything(_)) => true,
            (ReachOf::Places(one), ReachOf::Places(two)) => one
                .iter()
                .any(|place| two.iter().any(|other| place.meets(other))),
        }
    }

    /// If `self` and `other` can touch a common place, returns `Some(place)` with
    /// a concrete place where they meet, or `Some(None)` when both reach every
    /// place. Returns `None` when either side is empty or they are disjoint.
    #[must_use]
    pub fn meeting(&self, other: &Reach) -> Option<Option<Place>> {
        match (&self.0, &other.0) {
            (ReachOf::Places(one), _) if one.is_empty() => None,
            (_, ReachOf::Places(two)) if two.is_empty() => None,
            (ReachOf::Everything(_), ReachOf::Everything(_)) => Some(None),
            (ReachOf::Everything(_), ReachOf::Places(two)) => Some(two.iter().next().cloned()),
            (ReachOf::Places(one), ReachOf::Everything(_)) => Some(one.iter().next().cloned()),
            (ReachOf::Places(one), ReachOf::Places(two)) => one.iter().find_map(|a| {
                two.iter().find_map(|b| {
                    a.meets(b)
                        .then(|| Some(if a.holds(b) { b.clone() } else { a.clone() }))
                })
            }),
        }
    }

    /// Whether this frame covers a write to `place`: `Written` where a place in
    /// it holds `place` (at or below it), `Open` where it reaches every place,
    /// and `Kept` otherwise.
    #[must_use]
    pub(crate) fn frame(&self, place: &Place) -> Frame {
        match &self.0 {
            ReachOf::Everything(why) => Frame::Open(*why),
            ReachOf::Places(set) if set.iter().any(|one| one.holds(place)) => Frame::Written,
            ReachOf::Places(_) => Frame::Kept,
        }
    }

    /// What writing this reach across a step does to `place`: `Written` where
    /// any place in it meets `place` (at, above, or below), `Open` where it
    /// reaches every place, and `Kept` otherwise.
    #[must_use]
    pub fn changes(&self, place: &Place) -> Frame {
        match &self.0 {
            ReachOf::Everything(why) => Frame::Open(*why),
            ReachOf::Places(set) if set.iter().any(|one| one.meets(place)) => Frame::Written,
            ReachOf::Places(_) => Frame::Kept,
        }
    }

    /// Adds what `other` reaches. Whether it grew.
    pub fn join(&mut self, other: Reach) -> bool {
        match other.0 {
            ReachOf::Everything(why) => self.everything(why),
            ReachOf::Places(set) => set
                .into_iter()
                .fold(false, |grew, place| self.add(place) | grew),
        }
    }

    /// Each of `among` whose `reads` meet what it reaches, or what one so found
    /// reads, which it reaches afterwards.
    pub(crate) fn gather<'a, T>(
        &mut self,
        mut among: Vec<&'a T>,
        reads: impl Fn(&'a T) -> &'a Reach,
    ) -> Vec<&'a T> {
        let mut found = Vec::new();
        while let Some(at) = among.iter().position(|one| reads(one).meets(self)) {
            let one = among.swap_remove(at);
            self.join(reads(one).clone());
            found.push(one);
        }
        found
    }
}

// The places of `places`, each kept once, none another holds.
impl FromIterator<Place> for Reach {
    fn from_iter<I: IntoIterator<Item = Place>>(places: I) -> Reach {
        let mut reach = Reach::NOTHING;
        for place in places {
            reach.add(place);
        }
        reach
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

/// What a design query sees of a place's root.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum QueryRoot {
    /// A var or store declaration.
    Sym(Sym),
    /// A machine instance (`None` for an unbound doer instance).
    Instance(Option<MachineId>),
    /// A call parameter (undecided in `reads_of`/`writes_of`).
    Param(ParamId),
    /// An op input or answering receiver (undecided in `reads_of`/`writes_of`).
    CallLocal,
}

/// What a place is read of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub struct Root(RootOf);

impl Root {
    /// The value that answers the op whose definition names the place.
    pub(crate) const ANSWERING: Root = Root(RootOf::Answering);

    /// The `index`-th input of the op whose line names the place.
    pub(crate) const fn input(index: usize) -> Root {
        Root(RootOf::Input(index))
    }

    /// The root of what a term names a step change by.
    #[must_use]
    pub(crate) fn of(held: StatePlace) -> Root {
        Root(match held {
            StatePlace::Var(id) => RootOf::Held(id),
            StatePlace::Instance(id) => RootOf::Instance(Whose::of_machine(id)),
            StatePlace::Store(id) => RootOf::Store(id),
        })
    }

    /// The var or store place this root names, none for an instance, parameter,
    /// answering value, or op input.
    #[must_use]
    pub const fn state_place(self) -> Option<StatePlace> {
        match self.0 {
            RootOf::Held(var) => Some(StatePlace::Var(var)),
            RootOf::Store(value) => Some(StatePlace::Store(value)),
            RootOf::Instance(_) | RootOf::Param(_) | RootOf::Answering | RootOf::Input(_) => None,
        }
    }

    /// What a design query (`reads_of`/`writes_of`) sees of this root: a design
    /// place symbol, a machine instance (whose var/collection the query resolves),
    /// a parameter (making the query undecided), or a call-local input/receiver.
    #[must_use]
    pub(crate) fn query_root(self) -> QueryRoot {
        match self.0 {
            RootOf::Held(var) => QueryRoot::Sym(var.symbol()),
            RootOf::Store(value) => QueryRoot::Sym(value.symbol()),
            RootOf::Instance(whose) => QueryRoot::Instance(whose.machine()),
            RootOf::Param(param) => QueryRoot::Param(param),
            RootOf::Answering | RootOf::Input(_) => QueryRoot::CallLocal,
        }
    }

    /// The parameter `param`.
    pub(crate) const fn of_param(param: ParamId) -> Root {
        Root(RootOf::Param(param))
    }

    /// The instance `whose` names.
    pub(crate) const fn instance(whose: Whose) -> Root {
        Root(RootOf::Instance(whose))
    }

    /// What the store's value `value` holds.
    #[must_use]
    pub(crate) const fn of_store(value: ValueId) -> Root {
        Root(RootOf::Store(value))
    }

    /// What a call passes there, none where a call puts nothing there.
    pub(crate) const fn passed(self) -> Option<Passed> {
        match self.0 {
            RootOf::Param(param) => Some(Passed::Param(param)),
            RootOf::Answering => Some(Passed::Answering),
            RootOf::Input(index) => Some(Passed::Input(index)),
            RootOf::Held(_) | RootOf::Instance(_) | RootOf::Store(_) => None,
        }
    }

    /// The machine whose instance this root names, if any.
    #[must_use]
    pub(crate) const fn machine_instance(self) -> Option<MachineId> {
        match self.0 {
            RootOf::Instance(Whose::Machine(id) | Whose::AnyMember(id)) => Some(id),
            RootOf::Instance(Whose::Doer)
            | RootOf::Held(_)
            | RootOf::Param(_)
            | RootOf::Answering
            | RootOf::Input(_)
            | RootOf::Store(_) => None,
        }
    }

    /// Whether it is any one member of those a machine runs an instance for.
    #[must_use]
    pub const fn is_any_member(self) -> bool {
        matches!(self.0, RootOf::Instance(Whose::AnyMember(_)))
    }

    /// Whether it is the doer's instance, which a call puts its caller's
    /// instance in place of.
    pub(crate) const fn is_doer(self) -> bool {
        match self.0 {
            RootOf::Instance(whose) => whose.is_doer(),
            RootOf::Held(_)
            | RootOf::Param(_)
            | RootOf::Answering
            | RootOf::Input(_)
            | RootOf::Store(_) => false,
        }
    }

    /// The var held, none otherwise.
    #[must_use]
    pub(crate) const fn held(self) -> Option<VarId> {
        match self.0 {
            RootOf::Held(var) => Some(var),
            RootOf::Param(_)
            | RootOf::Answering
            | RootOf::Input(_)
            | RootOf::Instance(_)
            | RootOf::Store(_) => None,
        }
    }

    /// Whether this root is the held variable `var`.
    #[must_use]
    pub fn is_var(self, var: VarId) -> bool {
        self.held() == Some(var)
    }

    /// The stored value, none otherwise.
    #[must_use]
    pub const fn store(self) -> Option<ValueId> {
        match self.0 {
            RootOf::Store(value) => Some(value),
            RootOf::Held(_)
            | RootOf::Param(_)
            | RootOf::Answering
            | RootOf::Input(_)
            | RootOf::Instance(_) => None,
        }
    }

    /// Whether a call puts the value there: a parameter, `this` or an op's input.
    #[must_use]
    pub const fn given_by_call(self) -> bool {
        match self.0 {
            RootOf::Param(_) | RootOf::Answering | RootOf::Input(_) => true,
            RootOf::Held(_) | RootOf::Instance(_) | RootOf::Store(_) => false,
        }
    }

    /// Whether it is a machine's instance, decided for each.
    #[must_use]
    pub(crate) const fn is_instance(self) -> bool {
        match self.0 {
            RootOf::Instance(_) => true,
            RootOf::Held(_)
            | RootOf::Param(_)
            | RootOf::Answering
            | RootOf::Input(_)
            | RootOf::Store(_) => false,
        }
    }

    /// The type it holds, `doer` being the type of the doer's instance.
    /// None for an op's own places, which a call names.
    #[must_use]
    pub fn ty(self, sigs: Signatures<'_>, doer: Option<TyId>) -> Option<TyId> {
        match self.0 {
            RootOf::Held(var) => sigs.of(var).ok().copied(),
            RootOf::Store(value) => sigs.value(value),
            RootOf::Param(param) => sigs.of(param).ok().copied(),
            RootOf::Instance(whose) => whose.ty(sigs, doer),
            RootOf::Answering | RootOf::Input(_) => None,
        }
    }

    /// What it reads of, as a message says it, each design name cited.
    #[must_use]
    pub fn said(self, symbols: &Symbols) -> CitedText<Cited> {
        let of = CitedText::new();
        match self.0 {
            RootOf::Held(var) => of.cite(symbols.path(var)),
            RootOf::Store(value) => of.cite(symbols.path(value)),
            RootOf::Param(param) => of.cite(symbols.path(param)),
            RootOf::Instance(Whose::AnyMember(_)) => of.text("a member"),
            RootOf::Instance(Whose::Doer | Whose::Machine(_)) => of.text("the instance"),
            RootOf::Answering => of.text(FormLocal::This.into()),
            RootOf::Input(0) => of.text(FormLocal::Input(0).into()),
            RootOf::Input(index) => of.text(&format!("input#{index}")),
        }
    }
    /// What `self` followed by `parts` reads, as a message says it: a part of
    /// the machine's instance omits "the instance".
    #[must_use]
    pub fn said_parts(self, parts: &[Part], symbols: &Symbols) -> CitedText<Cited> {
        let root = if self.is_instance() && !self.is_any_member() && !parts.is_empty() {
            CitedText::new()
        } else {
            self.said(symbols)
        };
        said_through(root, parts.iter().map(|part| part.symbol()), symbols)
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
        self.place == other.place
    }
}

impl Eq for PlaceAt<'_> {}

impl<'m> PlaceAt<'m> {
    /// Binds `place` to `model`.
    #[must_use]
    pub const fn new(model: &'m crate::model::Modelled, place: Place) -> PlaceAt<'m> {
        PlaceAt { model, place }
    }

    /// The place as a message says it, each design name cited: a field of the
    /// instance leaves the instance out.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let symbols = self.model.signed().names().symbols();
        self.place.root().said_parts(self.place.path(), symbols)
    }

    /// The declared value whose store this place is of, none for another root.
    #[must_use]
    pub fn store(
        &self,
    ) -> Option<crate::model::declared::Declared<'m, crate::model::declared::kind::Value>> {
        use fair_names::symbols::Group as _;
        let value = self.place.root().store()?;
        Some(crate::model::declared::Declared::of(
            self.model,
            value.symbol(),
        ))
    }

    /// The underlying place without its model binding.
    #[must_use]
    pub const fn raw(&self) -> &Place {
        &self.place
    }

    /// The var this place is rooted at, none for a local, an instance, or a store.
    #[must_use]
    pub fn var(
        &self,
    ) -> Option<crate::model::declared::Declared<'m, crate::model::declared::kind::Var>> {
        use fair_names::symbols::Group as _;
        let var = self.place.root().held()?;
        Some(crate::model::declared::Declared::of(
            self.model,
            var.symbol(),
        ))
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
        ReachAt {
            model,
            reach: std::borrow::Cow::Borrowed(reach),
        }
    }

    /// Binds an owned `reach` to `model`.
    #[must_use]
    pub(crate) const fn owned(model: &'m crate::model::Modelled, reach: Reach) -> ReachAt<'m> {
        ReachAt {
            model,
            reach: std::borrow::Cow::Owned(reach),
        }
    }

    /// Each place in the reach, bound to its model; none when it may reach every place.
    #[must_use]
    pub fn places(&self) -> Option<Vec<PlaceAt<'m>>> {
        let model = self.model;
        self.reach.places().map(|places| {
            places
                .iter()
                .cloned()
                .map(|place| PlaceAt::new(model, place))
                .collect()
        })
    }

    /// Whether an error keeps it from being known.
    #[must_use]
    pub fn is_unread(&self) -> bool {
        self.reach.is_unread()
    }

    /// The underlying reach without its model binding.
    #[must_use]
    pub fn raw(&self) -> &Reach {
        &self.reach
    }

    /// What a step writing these places does to `place`.
    #[must_use]
    pub fn frame(&self, place: &PlaceAt<'_>) -> Frame {
        self.reach.frame(&place.place)
    }
}
