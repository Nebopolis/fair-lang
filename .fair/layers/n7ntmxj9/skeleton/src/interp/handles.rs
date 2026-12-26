//! The handles the interpreter hands a domain: each is made by fair-interp alone, with its
//! parts private, and answers only what a domain needs of it.

use std::num::NonZeroU32;

use fair_base::{Cited, CitedText};
use fair_lang_base::{Rational, Reported};
use fair_syntax::NodeRef;

use crate::eval::Eval;
use crate::growth::Factor;
use crate::moment::Moment;
use fair_names::symbols::{
    AliasId, Callable, EnumId, FieldId, FieldOwner, FnId, Group as _, RecordId, RuleId, Sym,
    TypeParamId, VariantId,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::MachineRef;
use fair_sema::model::place::ReachesAll;
use fair_sema::model::start::Start;
use fair_terms::{Callee, ReadBy};
use fair_types::asks::RefineId;
use fair_types::kind::TyId;
use fair_value::{CheckerFault, Culprit, EvalValue, Interim, NoValue, Opaque, OpaqueKind, Value};

use super::atom::{Atom, AtomOf};
use super::interpreted::Interpreted;
use super::laws::Defined;
pub use super::precondition::CallCheck;

/// What an arm of a data or finite sort is of the design.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ArmOf {
    /// An optional that holds no value.
    Absent,
    /// An optional that holds a value.
    Held,
    /// A sum's value at its nth arm, of this type where the sum is read
    /// at its arms' types.
    Arm(usize, Option<TyId>),
    /// A record.
    Record(RecordId),
    /// A tuple of this many elements.
    Tuple(usize),
    /// A variant of an enum, or an op's own variant.
    Variant(VariantId),
}

impl ArmOf {
    /// Whether the known `value` is of this arm.
    ///
    /// # Errors
    /// The arm's type cannot be read for `value` (for example an unbound type
    /// parameter, a broken layout, or an untyped sum arm).
    pub(super) fn holds(self, value: &EvalValue, model: &Modelled) -> Result<bool, NoValue> {
        todo!()
    }
}

/// One arm of a data sort or a finite sort: a variant, a sum's member, an
/// optional's absent or present, a record's one arm. Its index is its
/// place in its sort, not an identity.
#[derive(Clone, Copy, Debug)]
pub struct ArmAt<'m> {
    index: u32,
    of: ArmOf,
    model: &'m Modelled,
}

impl<'m> ArmAt<'m> {
    /// The arm `of` at `index` of its sort.
    pub(super) const fn new(index: u32, of: ArmOf, model: &'m Modelled) -> ArmAt<'m> {
        todo!()
    }

    /// Its place among its sort's arms, from 0.
    #[must_use]
    pub const fn index(self) -> u32 {
        todo!()
    }

    /// Its name in a value written as data: its declaration's path, or the
    /// word of an arm the language gives.
    #[must_use]
    pub fn written(self) -> String {
        todo!()
    }

    /// Whether it is an optional's present arm.
    pub(crate) const fn is_held(self) -> bool {
        todo!()
    }

    /// Whether it is an optional's absent arm.
    pub(crate) const fn is_absent(self) -> bool {
        todo!()
    }

    /// Whether `value` is of this arm, for reading a model back.
    ///
    /// # Errors
    /// The arm's type cannot be read for `value`.
    pub(crate) fn holds(self, value: &EvalValue) -> Result<bool, NoValue> {
        todo!()
    }

    /// The value of this arm made of `parts`, for reading a model back;
    /// none where `parts` are not its parts.
    #[must_use]
    pub fn make(self, parts: Vec<EvalValue>) -> Option<EvalValue> {
        todo!()
    }

    /// The known value of this arm made of the known `parts`, each of
    /// which may hold a template with a hole: none where `parts` are not
    /// its parts.
    pub(super) fn make_known(self, parts: Vec<Interim>) -> Option<Interim> {
        todo!()
    }
}

/// What a part of an arm reads of the arm's value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PartOf {
    /// A record's or a variant's field.
    Field(FieldId),
    /// The `idx`-th element of a tuple.
    TupleSlot(usize),
    /// The value an optional holds, or the value a sum's arm is.
    Whole,
}

impl PartOf {
    /// The part of the known `value`, a value of its arm.
    pub(super) fn read(self, value: &EvalValue) -> Option<&EvalValue> {
        todo!()
    }
}

/// One part of an arm: a field, a payload's field, a present optional's
/// value. Its index is its place in its arm.
#[derive(Clone, Copy, Debug)]
pub struct PartAt<'m> {
    index: usize,
    of: PartOf,
    arm: ArmAt<'m>,
}

impl<'m> PartAt<'m> {
    /// The part `of` at `index` of the arm `arm`.
    pub(super) const fn new(index: usize, of: PartOf, arm: ArmAt<'m>) -> PartAt<'m> {
        todo!()
    }

    /// The arm it is a part of.
    #[must_use]
    pub const fn arm(self) -> ArmAt<'m> {
        todo!()
    }

    /// Its place among its arm's parts, from 0.
    #[must_use]
    pub const fn index(self) -> usize {
        todo!()
    }

    /// Its name in a value written as data: its field's, or its place.
    #[must_use]
    pub fn written(self) -> String {
        todo!()
    }

    /// The part of `value`, a value of its arm, for reading a model back.
    #[must_use]
    pub(crate) fn read(self, value: &EvalValue) -> Option<&EvalValue> {
        todo!()
    }

    /// The field it is, none where it is the whole of an optional or a sum's arm.
    #[must_use]
    pub(crate) const fn field(self) -> Option<FieldId> {
        todo!()
    }
}

/// The values of a fieldless enum, each an arm.
#[derive(Clone, Copy, Debug)]
pub struct Enumerated<'m> {
    count: NonZeroU32,
    of: EnumId,
    model: &'m Modelled,
}

impl<'m> Enumerated<'m> {
    /// The variants of `of`, of which there are `count`.
    pub(super) const fn new(count: NonZeroU32, of: EnumId, model: &'m Modelled) -> Enumerated<'m> {
        todo!()
    }

    /// The path of its enum, which names it where it is written as data.
    #[must_use]
    pub fn written(self) -> String {
        todo!()
    }

    /// How many values it has.
    #[must_use]
    pub const fn count(self) -> NonZeroU32 {
        todo!()
    }

    /// Its values, in order.
    pub fn arms(self) -> impl Iterator<Item = ArmAt<'m>> {
        todo!()
    }

    /// The value `value` is, where it is one of them.
    ///
    /// # Errors
    /// An arm's type cannot be read for `value`.
    pub fn arm_of(self, value: &EvalValue) -> Result<Option<ArmAt<'m>>, NoValue> {
        todo!()
    }
}

/// A declaration of data as its family is made, before any part's sort is
/// folded: its arms, and how many parts each has.
#[derive(Clone, Debug)]
pub struct DeclaredData<'m> {
    arms: Vec<(ArmAt<'m>, usize)>,
}

impl<'m> DeclaredData<'m> {
    /// The declaration of the arms `arms`, each with its count of parts.
    pub(super) const fn new(arms: Vec<(ArmAt<'m>, usize)>) -> DeclaredData<'m> {
        todo!()
    }

    /// Its name where it is written as data: its declaration's path, or the
    /// word of a structure the language gives, with how many types it is of.
    #[must_use]
    pub fn written(&self) -> String {
        todo!()
    }

    /// Each arm, with how many parts it has.
    pub fn arms(&self) -> impl Iterator<Item = (ArmAt<'m>, usize)> {
        todo!()
    }
}

/// The parts of a data family or of one data sort: each arm with the sort
/// of each of its parts, every one folded.
#[derive(Debug)]
pub struct DataShape<'m, S> {
    arms: Vec<ShapeArm<'m, S>>,
}

/// An arm, with the sort of each of its parts.
type ShapeArm<'m, S> = (ArmAt<'m>, Vec<(PartAt<'m>, S)>);

/// The matched arm of a value, with each part's concrete value and sort.
type MatchedArm<'m, 'v, 's, S> = (ArmAt<'m>, Vec<(&'v EvalValue, &'s S)>);

impl<'m, S> DataShape<'m, S> {
    /// The shape of the arms `arms`.
    pub(super) const fn new(arms: Vec<ShapeArm<'m, S>>) -> DataShape<'m, S> {
        todo!()
    }

    /// Each arm, with the sort of each of its parts in order.
    pub fn arms(&self) -> impl Iterator<Item = (ArmAt<'m>, &[(PartAt<'m>, S)])> {
        todo!()
    }

    /// The arm `value` is at, with each part's value and sort.
    ///
    /// # Errors
    /// An arm's type cannot be read for `value`.
    pub fn arm_of<'v, 's>(
        &'s self,
        value: &'v EvalValue,
    ) -> Result<Option<MatchedArm<'m, 'v, 's, S>>, NoValue> {
        todo!()
    }
}

/// What a sort of values known only by identity is of the design.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum OpaqueOf {
    /// A type parameter no frame binds: every one is of the one sort.
    Param(TypeParamId),
    /// The design's own nodes, types, conditions and check codes as values.
    Ref,
    /// The values of every interface, whatever provides them.
    Interface,
    /// `none` alone.
    None,
    /// An opaque type's values.
    Alias(AliasId),
    /// An enum of no variant.
    Empty(EnumId),
    /// The nth parameter of a data family, at which the family is declared.
    DataParam(super::sorts::FamilyOf, usize),
    /// The nth type parameter of a law, which it holds at every sort of.
    LawParam(Defined, usize),
}

impl OpaqueOf {
    /// Whether `other` is the same sort: every type parameter no frame binds is.
    pub(super) fn same_sort(&self, other: &OpaqueOf) -> bool {
        todo!()
    }
}

/// A sort of values known only by identity: an alias, a reference, an
/// interface, `none`, a type parameter.
#[derive(Clone, Copy, Debug)]
pub struct OpaqueSort<'m> {
    of: OpaqueOf,
    model: &'m Modelled,
}

impl<'m> OpaqueSort<'m> {
    /// The sort of `of`.
    pub(super) const fn new(of: OpaqueOf, model: &'m Modelled) -> OpaqueSort<'m> {
        todo!()
    }

    /// Its name where it is written as data. Two sorts of one name are one
    /// sort of values.
    #[must_use]
    pub fn written(self) -> String {
        todo!()
    }

    /// The `nth` value of the sort that a model holds and no known value
    /// is, for reading a model back: none where the sort's values are
    /// only the known ones.
    #[must_use]
    pub fn token(self, nth: u32) -> Option<EvalValue> {
        todo!()
    }
}

/// A value of an opaque sort that the interpreter knows: a node, a type, `none`, an
/// alias's value, an interface's value.
#[derive(Clone, Debug)]
pub struct Token<'m> {
    value: EvalValue,
    of: std::marker::PhantomData<&'m ()>,
}

impl<'m> Token<'m> {
    /// The token of the known `value`.
    pub(super) const fn new(value: EvalValue) -> Token<'m> {
        todo!()
    }

    /// The value, for reading a model back.
    #[must_use]
    pub fn read_back(&self) -> EvalValue {
        todo!()
    }
}

/// What a fresh value stands for: a place at a moment, a const, a hole, a
/// free choice, an event's payload, a step's call or what it gave, a
/// temporal term.
#[derive(Clone, Debug)]
pub struct Entity<'m> {
    atom: Atom,
    input: bool,
    unstated: Option<ReadOpen<'m>>,
    /// The node of the read that first asked for it, and its type.
    at: NodeRef,
    ty: Option<TyId>,
}

impl<'m> Entity<'m> {
    /// The entity of `atom`, first read at `at` as a value of `ty`, an input
    /// where `input`, and where it is a written place, the read no rule states.
    pub(super) const fn new(
        atom: Atom,
        input: bool,
        unstated: Option<ReadOpen<'m>>,
        (at, ty): (NodeRef, Option<TyId>),
    ) -> Entity<'m> {
        todo!()
    }

    /// Its type, none for which of its events a step takes.
    pub(super) const fn ty(&self) -> Option<TyId> {
        todo!()
    }

    /// Why evaluation that reads no run has no value of it, by what it
    /// stands for.
    pub(crate) fn unread(&self) -> NoValue {
        todo!()
    }

    /// The atom it stands for, which a readback reads the solver session's
    /// value of.
    pub(super) const fn atom(&self) -> &Atom {
        todo!()
    }

    /// The collection it is, where its value is one: the last field it is
    /// read through, else the local or const it is.
    pub(crate) fn sized(&self) -> Factor {
        todo!()
    }

    /// Whether it is a const of the design, or a part of one: the same value
    /// in every goal and every body that reads it.
    #[must_use]
    pub const fn is_const(&self) -> bool {
        todo!()
    }

    /// Whether it is an input of the step: read before it, or chosen by
    /// the design or the run rather than made by a call.
    #[must_use]
    pub const fn is_input(&self) -> bool {
        todo!()
    }

    /// Whether it is what a place holds after a call of the step wrote it.
    #[must_use]
    pub fn is_written(&self) -> bool {
        todo!()
    }

    /// Human-readable label for profiling and tracing dumps.
    #[must_use]
    pub fn profile_label(&self, model: &Modelled) -> String {
        todo!()
    }

    /// Where it is what a place holds after a call of the step wrote it,
    /// the read no rule of the step's calls states, which two models of
    /// the same inputs that give it two values show.
    #[must_use]
    pub fn unstated(&self) -> Option<ReadOpen<'m>> {
        todo!()
    }
}

/// What a law a goal is given is of: one std or the design states by its
/// function, or the body of a function or a definition as its calls'.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum GivenOf {
    /// The fact at this place in the goal's list.
    Fact(u32),
    /// A refinement the type of what the value stands for asks (`true` when nested under a field or member path).
    Asks(RefineId, bool),
    /// What bounds an undecided value: its `∈` and its `where`.
    Bound,
    /// That a value, or a part of it, is one of the variants its type holds
    /// (`true` where it is said of each member of a collection).
    Held(bool),
    /// That a value is of its type, each part of it too.
    Typed,
    /// What a function, a definition or an op called at the node states
    /// of its result.
    Contract(ReadBy, NodeRef),
    /// An instance of the law.
    Law(Defined),
    /// What a rule by assumption under the function, which is called at the
    /// node, says of the call.
    Assumed(RuleId, ReadBy, NodeRef),
    /// The rule asked of every input of its function, at the call at the
    /// node its body makes of itself on a shorter value.
    Inductive(RuleId, NodeRef),
    /// What a value the interpreter builds is: a field of the value it is read of,
    /// what a call gave.
    Built,
    /// A rule: one a machine is held to, before the step, or the rule of
    /// an effect called at the node.
    Rule(RuleId, Option<NodeRef>),
    /// A rule that serves the op the step takes, so it says what the step does.
    Serves(RuleId),
    /// What the step taken says.
    Step,
    /// That a value is the one a model the search found gave it.
    Pinned,
}

/// Where a truth a domain is given comes from, in the model whose session
/// gave it.
#[derive(Clone)]
pub struct Given<'m> {
    of: GivenOf,
    /// The value it is of, where it is of one.
    about: Option<Atom>,
    model: &'m Modelled,
}

// One given of one model: the model is compared by where it is.
impl PartialEq for Given<'_> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for Given<'_> {}

// The model is left out: it is the session's, not the given's.
impl std::fmt::Debug for Given<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// How a reader that proves a goal anew may take what the goal is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Footing {
    /// The design states it, or the step the goal is asked across does.
    Stated,
    /// It says what a function, or a value the interpreter made, is.
    Defines,
    /// It follows from what else is stated, so it is owed a proof.
    Owed,
}

impl<'m> Given<'m> {
    /// How a reader that proves the goal anew may take it.
    #[must_use]
    pub const fn footing(&self) -> Footing {
        todo!()
    }

    /// The given `of`, about `about` where it is of one value, of `model`.
    pub(super) const fn new(of: GivenOf, about: Option<Atom>, model: &'m Modelled) -> Given<'m> {
        todo!()
    }

    /// The function of std or the design whose law it is.
    #[must_use]
    pub fn law_of(&self) -> Option<Declared<'m, kind::Fn>> {
        todo!()
    }

    /// The rule whose law it is: one the design states of an op with no
    /// body.
    #[must_use]
    pub fn stated_law(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// Whether it is what a type asks of the value it is of: an input's
    /// refinement or its record's invariant, and not what a call states.
    pub(crate) const fn asked(&self) -> bool {
        todo!()
    }

    /// Whether this given is what a type says of each member of a collection.
    #[must_use]
    pub const fn is_nested_ask(&self) -> bool {
        todo!()
    }

    /// The rule taken by assumption it is.
    #[must_use]
    pub fn assumed_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// The rule it is: one the step or the definition taken states, a rule
    /// of a call, or the rule taken by assumption.
    #[must_use]
    pub fn stated_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// What is called, where it is what is stated of a call under it.
    pub(super) const fn stated_of(&self) -> Option<ReadBy> {
        todo!()
    }

    /// The function, definition or op whose contract at a call it is, or
    /// which promises it of each of its calls.
    #[must_use]
    pub fn contract_of(&self) -> Option<Declared<'m, Any>> {
        todo!()
    }

    /// The rule of a call it is, or the rule taken by assumption.
    #[must_use]
    pub fn called_rule(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// Whether it is so of one step or one case alone: a guard, what the step
    /// or a rule of a call in it says, or what a search found.
    #[must_use]
    pub const fn is_of_a_step(&self) -> bool {
        todo!()
    }

    /// What the design states by it, as a message names it: a contract, a rule
    /// or a type. None where it says only what a value is, or is of one step.
    #[must_use]
    pub fn states(&self) -> Option<CitedText<Cited>> {
        todo!()
    }

    /// The place in the goal's list of the fact it is, where it is one.
    pub(crate) const fn fact(&self) -> Option<u32> {
        todo!()
    }

    /// Whether this given is kept when filtering by whether call rules and
    /// body-unfolding laws are included.
    #[must_use]
    pub fn is_kept(&self, call_rules: bool, defines: bool) -> bool {
        todo!()
    }

    /// Short origin label for profiling and tracing (e.g. `contract(fn_name)`,
    /// `ask(nested:TypeName)`, `law(fn_name)`).
    #[must_use]
    pub fn profile_label(&self) -> String {
        todo!()
    }

    /// Whether it is the law of a body: a model needs only the instances
    /// its search reached, since evaluation computes the call.
    #[must_use]
    pub fn defines(&self) -> bool {
        todo!()
    }

    /// Whether it is a law of a function no body gives and the checker does
    /// not compute, so that nothing else says what the function gives.
    #[must_use]
    pub fn assumes(&self) -> bool {
        todo!()
    }
}

/// A state rule of a machine held back until a candidate model needs it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HeldRule<'m> {
    rule: RuleId,
    every: Option<MachineRef<'m>>,
}

impl<'m> HeldRule<'m> {
    /// The rule `rule`, of the one instance a step is asked of.
    pub(super) const fn new(rule: RuleId) -> Self {
        todo!()
    }

    /// The rule `rule`, of every instance of `of`, the machine it stands under.
    pub(super) const fn of_every(rule: RuleId, of: MachineRef<'m>) -> Self {
        todo!()
    }

    /// The rules of `start`, each of every instance of the machine it is of,
    /// then of the one that `start` has there. So the rule asked comes last.
    pub(super) fn at_start(start: &Start<'m>) -> Vec<Self> {
        todo!()
    }

    pub(super) const fn id(self) -> RuleId {
        todo!()
    }

    /// The machine it stands under, where it is of every instance of that.
    pub(super) const fn every(self) -> Option<MachineRef<'m>> {
        todo!()
    }
}

/// What a domain's probe of unknown deferred rules decided to activate.
#[derive(Clone, Debug)]
pub enum DeferredAction<'m> {
    /// The model satisfies every deferred rule; no re-solve is needed.
    Satisfied,
    /// Activate these specific conflicting rules and re-solve.
    Activate(Vec<HeldRule<'m>>),
    /// Activate these specific rules, plus the deferred collection-replacement axiom if read.
    ActivateWithReplaced(Vec<HeldRule<'m>>),
    /// Activate the deferred collection-replacement axiom if pending and read, else all unknown rules.
    ActivateReplacedOrAll,
    /// Activate all unknown rules (and the collection-replacement axiom if read) and re-solve.
    ActivateAll,
}

/// What a read the design leaves open is.
#[derive(Clone, Copy, Debug)]
pub(super) enum OpenOf {
    /// A place a call may write whatever it does.
    Reaches(ReachesAll),
    /// A place a call of the step writes, read where no rule of the call
    /// states it.
    Unstated(Callee),
}

/// A read the design leaves open: a place a call may write with no rule
/// pinning it, or a place a call of the step writes read where no rule of
/// the call states it.
#[derive(Clone, Debug)]
pub struct ReadOpen<'m> {
    of: OpenOf,
    /// The place read, as the step reads it before.
    place: Option<Atom>,
    model: &'m Modelled,
}

impl<'m> ReadOpen<'m> {
    /// The read `of`, of `place` where it names one.
    pub(super) const fn new(of: OpenOf, place: Option<Atom>, model: &'m Modelled) -> ReadOpen<'m> {
        todo!()
    }

    /// Why, in a reader's words.
    #[must_use]
    pub fn words(&self) -> CitedText<Cited> {
        todo!()
    }
}

/// What a callable as one call reads it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CallingOf {
    /// A function, a definition or an op read by its contract, or by its
    /// body where it has one.
    By(ReadBy),
    /// A function whose value rests on a place it or a function it calls
    /// reads, called at these moments.
    ReadsAt(ReadBy, Moment, Option<Moment>),
    /// A function the checker computes.
    Computed(FnId),
    /// A call a step makes of an effect.
    Step(Callee),
    /// A node's or a type's name read as a value of its type.
    Reflect,
    /// How far from a start a node a reach of a graph holds is.
    Depth(Callable),
    /// The member of a collection whose field `via unique` is this value.
    Picked(FieldId),
}

impl CallingOf {
    /// The function, definition or op it is by what reads it, where it is
    /// one.
    pub(super) const fn read_by(self) -> Option<ReadBy> {
        todo!()
    }
}

/// A callable as one call reads it: a function, an op on a value, a step's
/// call. It is the same at every call of it.
#[derive(Clone, Copy, Debug)]
pub struct Calling<'m> {
    of: CallingOf,
    model: &'m Modelled,
}

/// One call of a callable: the callable, and the node of the call, which
/// a reason it has no value is reported at.
#[derive(Clone, Copy, Debug)]
pub struct CallAt<'m> {
    calling: Calling<'m>,
    node: NodeRef,
}

impl<'m> CallAt<'m> {
    /// The call of `calling` at `node`.
    pub(super) const fn new(calling: Calling<'m>, node: NodeRef) -> CallAt<'m> {
        todo!()
    }

    /// The node of the call.
    pub(crate) const fn node(self) -> NodeRef {
        todo!()
    }

    /// The callable it calls.
    #[must_use]
    pub const fn calling(self) -> Calling<'m> {
        todo!()
    }

    /// What the call reads its callable as.
    pub(super) const fn calling_of(self) -> CallingOf {
        todo!()
    }

    /// The function, definition or op it calls by what reads it, where it
    /// calls one.
    pub(crate) const fn read_by(self) -> Option<ReadBy> {
        todo!()
    }

    /// The effect or op a step's call calls, where it is one.
    pub(crate) const fn step_call(self) -> Option<Callee> {
        todo!()
    }

    /// Why the call, read by its contract alone, has no value the design
    /// states.
    pub(crate) fn unstated(self) -> NoValue {
        todo!()
    }

    /// The effect or op the call calls, as a step's call or by what reads
    /// it, where it calls one.
    pub(crate) fn callee(self) -> Option<Callee> {
        todo!()
    }

    /// Why whether the step makes the call, or what the call gave, has no
    /// value where no run is read.
    pub(crate) fn unrun(self) -> NoValue {
        todo!()
    }

    /// Why what the call gave has no value where the step does not make it.
    pub(crate) fn unmade(self) -> NoValue {
        todo!()
    }
}

impl<'m> Calling<'m> {
    /// The callable `of`.
    pub(super) const fn new(of: CallingOf, model: &'m Modelled) -> Calling<'m> {
        todo!()
    }

    /// The callable in a reader's words.
    #[must_use]
    pub fn cite(self) -> CitedText<Cited> {
        todo!()
    }

    /// Its name where it is written as data: the path of what it calls, with
    /// what sets one reading of it apart from another.
    #[must_use]
    pub fn written(self) -> String {
        todo!()
    }

    /// Whether it is another function at each list of sorts, which no line of
    /// the design says and its name does not.
    #[must_use]
    pub const fn of_each_sort(self) -> bool {
        todo!()
    }

    /// Whether its value rests on a place, read at the moments of the frame
    /// that calls it, so two callables of one function are two functions.
    #[must_use]
    pub const fn reads_state(self) -> bool {
        todo!()
    }

    /// Whether it is a function read by its body, which evaluation computes
    /// at its arguments' values, so a domain may hold the body of a call
    /// of it until a model needs it.
    #[must_use]
    pub const fn evaluates_body(self) -> bool {
        todo!()
    }

    /// Its value at `args`, where the checker computes it or evaluates its
    /// body, in a model's search over the design `within` interprets, where
    /// no call is cited: none where it computes none or is of another model.
    #[must_use]
    pub fn compute(self, within: &Interpreted, args: &[EvalValue]) -> Option<EvalValue> {
        todo!()
    }
}

/// Why a term has no meaning for a domain.
#[derive(Clone, Debug)]
pub(super) enum Why {
    /// An error of the design the goal rests on.
    Error(Reported),
    /// The checker's own fault: what it read disagrees with the model.
    Fault(CheckerFault),
    /// Evaluation of what the term reads does not compute, for this reason.
    Uncomputed(NoValue),
    /// A declaration the goal reads that has no body.
    NoBody(fair_names::symbols::Sym),
    /// A definition whose provider is not read as the op's interface.
    Unprovided(fair_names::symbols::Sym),
    /// A value left undecided, at the node, inside a body the goal reads
    /// through.
    Nested(NodeRef),
    /// A `send` call written under a quantifier over a collection: read and
    /// not made per member.
    QuantifiedSend(NodeRef, fair_sema::model::flow::UnmadeSend),
    /// A rule that states what a function or an op the goal reads gives,
    /// which the goal is not given.
    Unused(RuleId),
    /// A function or a definition no body gives that promises something of
    /// another the goal reads, which the goal is not given.
    LeftOut(fair_names::symbols::Callable),
    /// A record or an enum the goal reads that holds itself at types that
    /// grow without end, so its values have no sort.
    Grows(fair_names::symbols::Generic),
}

impl Why {
    /// Why evaluation has no value, for the reason a term has no meaning:
    /// the one conversion from a session's reason to an evaluator's.
    pub(super) fn no_value(self) -> NoValue {
        todo!()
    }
}

/// Why evaluation computed no value, as a reason a term has no meaning:
/// an error it rests on is an error, and the checker's own fault keeps its words.
impl From<NoValue> for Why {
    fn from(why: NoValue) -> Why {
        todo!()
    }
}

/// Why a term has no meaning: an error of the design, a form the checker
/// cannot read, or a value no rule of the design decides.
#[derive(Clone, Debug)]
pub struct Unmeant<'m> {
    why: Why,
    model: &'m Modelled,
}

/// Why a term has no meaning, classified for the domain's verdict.
#[derive(Clone, Debug)]
pub enum UnmeantKind<'m> {
    /// An error of the design the goal rests on.
    Erred(Reported),
    /// A value evaluation did not compute, bound to its model.
    Uncomputed(fair_sema::model::value::ModelNoValue<'m>),
    /// The checker's own fault, in a reader's words.
    CheckerFault(CitedText<Cited>),
    /// A design reason why the term has no meaning, in a reader's words.
    Unlowered(CitedText<Cited>),
    /// What another function promises of one the goal reads, which the goal
    /// was not given, in a reader's words.
    LeftOut(CitedText<Cited>),
}

impl<'m> Unmeant<'m> {
    /// Why the term has no meaning.
    pub(super) const fn new(why: Why, model: &'m Modelled) -> Unmeant<'m> {
        todo!()
    }

    /// Why evaluation has no value of the term.
    pub(crate) fn no_value(&self) -> NoValue {
        todo!()
    }

    /// Classifies why the term has no meaning into the outcome the domain acts on.
    #[must_use]
    pub fn into_kind(self) -> UnmeantKind<'m> {
        todo!()
    }

    /// Why, in a reader's words.
    #[must_use]
    pub(crate) fn words(&self) -> CitedText<Cited> {
        todo!()
    }
}
