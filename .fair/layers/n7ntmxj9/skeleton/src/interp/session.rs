//! The session: what the interpreter keeps of one goal's interpretation over one
//! domain. It holds the sorts, the values of consts and declared values,
//! the value of each place at each moment, the calls and the laws given,
//! keyed by the interpreter's own identities, so a domain is handed values, handles
//! and closures alone.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use fair_syntax::NodeRef;

use crate::env::{Binds, Env, Header, Lookup, Owner, Through};
use crate::interp::case::Case;
use crate::moment::Moment;
use fair_names::symbols::{
    AnswerId, Callable, ConstId, Doer, Generic, InterfaceId, RecordId, RuleId, Sym, TypeParamId,
    ValueId,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, ObligationRef, kind};
use fair_sema::model::effects::Touches;
use fair_sema::model::handles::{Branded, Stepping};
use fair_sema::model::place::{Place, Reach};
use fair_sema::term::Contract;
use fair_terms::{Callee, Form, LocalRef, ReadBy, TermRef};
use fair_types::asks::RefineId;
use fair_types::kind::TyId;
use fair_types::provide::Provisions;
use fair_types::taken::Headed as _;
use fair_value::{CheckerFault, EvalValue, Interim, NoValue, Value, ValueOf};

use super::atom::{Atom, Run, Site};
pub use super::forms::SkolemPlan;
use super::handles::{ArmOf, Entity, Given, HeldRule, Unmeant, Why};
use super::interpreted::{Interpreted, Kept, KnownAs};
use super::laws::Defined;
use super::picks::Picks;
use super::plan::StepPlan;
use super::readback::{FoundModel, ReadBack};
use super::step::Taking;
use super::theory::{Readout, Theory, World};
use super::trial::Trial;
use super::turns::{Turn, Unordered};

/// Which laws a goal may rest on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trusted {
    /// Std's laws alone: what a law of the design is asked of.
    Std,
    /// Std's laws and the layer's, and no law the design states of an op
    /// with no body: what such a law is first asked whether it follows from.
    Shown,
    /// Std's laws and the layer's, and each law the design states of an op
    /// with no body but this one: what that law is asked whether it can
    /// hold with.
    Besides(RuleId),
    /// Std's laws and the layer's, and every law the design states of an
    /// op with no body.
    All,
    /// All of those, and what each function no body gives promises of
    /// another: what a goal is asked again where it breaks without them.
    Promises,
}

impl Trusted {
    /// Whether a goal trusting this is given the law the design states as
    /// the rule `rule`, of an op with no body.
    pub(super) fn gives_stated(self, rule: RuleId) -> bool {
        todo!()
    }
}

#[expect(unnameable_types, reason = "the seal of the session's standing")]
pub(crate) mod sealed {
    use std::rc::Rc;

    use super::StepPlan;

    /// Where a session stands, as this crate reads it.
    pub trait Standing<'m> {
        /// The step's plan, where the session stands across a step.
        fn plan(&self) -> Option<Rc<StepPlan<'m>>>;
    }
}

/// Where a session stands: over the design, over one branded machine, or
/// across one step of a machine.
pub trait Standing<'m>: sealed::Standing<'m> {}

/// A session over the design alone, whose bodies read the doer of
/// whichever machine does them.
#[derive(Clone, Copy, Debug)]
pub struct OverDesign(());

impl<'m> sealed::Standing<'m> for OverDesign {
    fn plan(&self) -> Option<Rc<StepPlan<'m>>> {
        todo!()
    }
}

impl Standing<'_> for OverDesign {}

/// A session over the one machine the brand `'b` names, whose bodies read
/// its instance before a step of it.
#[derive(Clone, Copy, Debug)]
pub struct OverMachine<'m, 'b>(pub(super) Branded<'m, 'b>);

impl<'m> sealed::Standing<'m> for OverMachine<'m, '_> {
    fn plan(&self) -> Option<Rc<StepPlan<'m>>> {
        todo!()
    }
}

impl<'m> Standing<'m> for OverMachine<'m, '_> {}

/// A session across the step of the handle `H` it was opened from.
pub struct Across<'m, H> {
    pub(crate) of: H,
    pub(super) plan: Rc<StepPlan<'m>>,
}

impl<H: Clone> Clone for Across<'_, H> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<H: std::fmt::Debug> std::fmt::Debug for Across<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

impl<'m, H> sealed::Standing<'m> for Across<'m, H> {
    fn plan(&self) -> Option<Rc<StepPlan<'m>>> {
        todo!()
    }
}

impl<'m, H> Standing<'m> for Across<'m, H> {}

/// What a scope of a binder's or a law's body leaves in the scope around
/// when it closes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Keeps {
    /// The values its body read of places, read there too.
    Reads,
    /// Those, and the calls its body made: a body read once per member a
    /// binder hands out as items.
    Calls,
}

/// How the frame of one body being interpreted opens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Opens {
    /// The goal's own body: a local of it that nothing binds is a value
    /// of its own.
    Goal,
    /// A body the goal reads through: a local nothing binds has no value.
    Callee,
    /// The body below, read at other moments of the step.
    Moment,
    /// The member a binder binds, in the body of the scope around.
    Member,
    /// The body of a law, whose parameters are the variables it binds.
    Law,
}

impl Opens {
    /// Whether it is a body's own frame, whose rules say what is made in
    /// it: the goal's, a callee's or a law's.
    pub(super) const fn is_body(self) -> bool {
        todo!()
    }
}

/// What a type parameter stands for in a frame.
pub(super) enum TypeIs<'m, W: Theory<'m>> {
    /// A call's type argument.
    Ty(TyId),
    /// A law's sort, which it holds at every sort of.
    Sort(W::Sort),
}

/// Type parameters, each with what it stands for.
pub(super) type TypesAre<'m, W> = Vec<(TypeParamId, TypeIs<'m, W>)>;

impl<'m, W: Theory<'m>> Clone for TypeIs<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

/// How calls are read in a frame: made, read under a negation or a gave, or
/// read under a quantifier over a collection rather than expanded per member.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CallReading<'m> {
    /// Calls stated in a callee rule are made.
    Make,
    /// As `Make`, in the `then` of an op's rule asked of a writing
    /// definition, where a disjunction of calls is read as its caller makes
    /// it, a choice of one.
    Chosen,
    /// Calls are read and not made (negation, `.result`, or non-collection quantifier).
    Read,
    /// Calls are read, in a rule of this body with a `do`, among those the
    /// list makes: a rule only states, and the list makes them.
    Listed(Doer),
    /// Calls are read under a quantifier over a collection term.
    Quantified(TermRef<'m>),
}

/// The instance a frame's body reads.
pub(super) struct Instance<'m, W: Theory<'m>> {
    /// The place it is held in.
    pub(super) place: Place,
    /// Its value, where a binder gives it.
    pub(super) value: Option<Meant<'m, W>>,
}

impl<'m, W: Theory<'m>> Clone for Instance<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'m, W: Theory<'m>> From<Place> for Instance<'m, W> {
    fn from(place: Place) -> Self {
        todo!()
    }
}

/// The header of the frame of one body being interpreted: how it opens,
/// and the moments its reads read.
pub(super) struct Opening<'m, W: Theory<'m>> {
    pub(super) opens: Opens,
    /// What each type parameter of the body stands for.
    pub(super) types: TypesAre<'m, W>,
    /// The moment a read reads.
    pub(super) now: Moment,
    /// The moment a primed read reads, where the goal is asked across a step.
    pub(super) next: Option<Moment>,
    /// The instance the frame's body reads.
    pub(super) instance: Instance<'m, W>,
    /// The run the frame's body is read in, which tells apart the calls it
    /// names from those another run of the body names.
    pub(super) run: Run,
    /// Whether the frame interprets what a term that reads its calls
    /// stands over, so a call a rule names here is read, and not made.
    pub(super) reading: CallReading<'m>,
    /// The function, definition or op whose contract the frame gives.
    pub(super) gives: Option<ReadBy>,
    /// What its type parameters' sorts are, where it binds them to sorts.
    pub(super) sorts_by: Option<super::sorts::SortsBy>,
}

impl<'m, W: Theory<'m>> Clone for Opening<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'m, W: Theory<'m>> Opening<'m, W> {
    /// The goal's own frame, of `instance`, read before the step.
    pub(super) fn root(instance: Place) -> Opening<'m, W> {
        todo!()
    }

    /// A frame over this one that opens as `opens` says, read at `now`
    /// and, primed, at `next`, of this one's instance and in its run.
    pub(super) fn over(&self, opens: Opens, (now, next): (Moment, Option<Moment>)) -> Self {
        todo!()
    }

    /// A frame over this one that opens as `opens` says, read at its moments.
    pub(super) fn under(&self, opens: Opens) -> Self {
        todo!()
    }

    /// The call the node `at` names in the frame's run.
    pub(super) fn site(&self, at: NodeRef) -> Site {
        todo!()
    }

    /// The frame, of a body or a rule the call `site` reads.
    pub(super) fn of_call(self, site: Site) -> Self {
        todo!()
    }

    /// The frame, of a binder's body read of the tuple at `places` of the
    /// members the binder lists.
    pub(super) fn of_members(self, places: Box<[usize]>) -> Self {
        todo!()
    }
}

impl<'m, W: Theory<'m>> Header for Opening<'m, W> {
    fn through(&self) -> Through {
        todo!()
    }
}

/// The fault of a known value read as a truth that is no truth.
pub(super) const NO_TRUTH: CheckerFault = CheckerFault::UnexpectedForm;

/// What a term means in the interpretation: a value the interpreter knows, or the
/// domain's value or truth, with the term's type.
pub(super) struct Meant<'m, W: Theory<'m>> {
    pub(super) held: Repr<'m, W>,
    pub(super) ty: TyId,
    /// The declaration this value came from, where a term or range bound a
    /// declared value or const directly.
    pub(super) declared: Option<Sym>,
}

/// What a meaning holds.
pub(super) enum Repr<'m, W: Theory<'m>> {
    /// A value the interpreter computed, which may hold a template with a hole or a
    /// record with a part that has no value.
    Known(Interim),
    /// A value of the domain.
    Value(W::Value),
    /// A value of the domain the interpreter made of parts it does not
    /// know whole, with those parts, so a read of a part gives the part.
    Made(W::Value, Rc<Made<'m, W>>),
    /// A list of the domain the interpreter made of elements it does not
    /// know whole, with those elements, so length, indexing, tails, and
    /// iteration over finite lists see the elements statically.
    Listed(W::Value, Rc<[ReadAt<'m, W>]>),
    /// A truth of the domain.
    Truth(W::Truth),
}

impl<'m, W: Theory<'m>> Clone for Repr<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

/// What the interpreter made a value of: the arm, and each part, in the arm's order.
pub(super) struct Made<'m, W: Theory<'m>> {
    pub(super) arm: ArmOf,
    pub(super) parts: Vec<ReadAt<'m, W>>,
}

impl<'m, W: Theory<'m>> PartialEq for Made<'m, W> {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

/// A value as a call or a made value takes it: its domain value, and its
/// meaning, which may know more of it than the domain does.
pub(super) struct ReadAt<'m, W: Theory<'m>> {
    pub(super) value: W::Value,
    pub(super) meant: Meant<'m, W>,
}

impl<'m, W: Theory<'m>> Clone for ReadAt<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'m, W: Theory<'m>> PartialEq for ReadAt<'m, W> {
    /// Two are one where their domain values are and the interpreter
    /// knows the same of each.
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl<'m, W: Theory<'m>> Clone for Meant<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'m, W: Theory<'m>> Meant<'m, W> {
    /// The known `value`, of `ty`.
    pub(super) const fn known(value: Interim, ty: TyId) -> Self {
        todo!()
    }

    /// Records the declaration this value came from.
    pub(super) const fn declared_as(mut self, sym: Sym) -> Self {
        todo!()
    }

    /// The domain's answer `value`, of `ty`, as the interpreter reads it: a known
    /// value, the domain's own value, or no value with the reason, which the
    /// interpreter words where the domain says none. It is the one wrapping of
    /// a domain's value.
    pub(super) fn answer(value: W::Value, ty: TyId, w: &W) -> Meaning<'m, W> {
        todo!()
    }

    /// The domain's answer `truth`, of the truth type `ty`, as the interpreter reads
    /// it. It is the one wrapping of a domain's truth.
    pub(super) fn answer_truth(truth: W::Truth, ty: TyId, w: &W) -> Meaning<'m, W> {
        todo!()
    }

    /// It, where it is the domain's own value, as made of `parts` at `arm`.
    pub(super) fn made_of(self, arm: ArmOf, parts: Vec<ReadAt<'m, W>>) -> Self {
        todo!()
    }

    /// It, where it is the domain's own value, as a list of `parts`.
    pub(super) fn listed_of(self, parts: Vec<ReadAt<'m, W>>) -> Self {
        todo!()
    }

    /// It as an already-evaluated binding whose computation cost has been
    /// paid once at its binding site (call argument or `match` subject).
    pub(super) fn bound_in(self, w: &mut W) -> Self {
        todo!()
    }

    /// What the interpreter made it of, where it made it of parts it does not know whole.
    pub(super) fn made(&self) -> Option<&Made<'m, W>> {
        todo!()
    }

    /// The elements the interpreter built this list of, where it made it of elements not all known whole.
    pub(super) fn listed(&self) -> Option<&[ReadAt<'m, W>]> {
        todo!()
    }

    /// Whether the interpreter knows the same of it as of `other`, past
    /// their domain values: the same value, the same parts it made each
    /// of, or nothing of either.
    pub(super) fn knows_as(&self, other: &Self) -> bool {
        todo!()
    }

    /// The value the interpreter knows it is, where every part of it has one.
    pub(super) fn whole(&self) -> Option<&Value> {
        todo!()
    }

    /// The members of a known list or set, none where it is not known whole
    /// or holds no members.
    pub(super) fn known_members(&self) -> Option<Vec<&Value>> {
        todo!()
    }

    /// The truth the interpreter knows it to be, none where it knows no value whole.
    ///
    /// # Errors
    /// A value it knows whole is no truth.
    pub(super) fn known_truth(&self) -> Result<Option<bool>, Why> {
        todo!()
    }

    /// The value the interpreter knows it is, with any part that has none, where it
    /// knows one.
    pub(super) const fn known_part(&self) -> Option<&Interim> {
        todo!()
    }

    /// It read as a value of `ty`.
    pub(super) fn retyped(self, ty: TyId) -> Self {
        todo!()
    }

    /// The domain's truth of `self`.
    pub(super) fn into_truth(self, w: &mut W) -> Truthful<'m, W> {
        todo!()
    }

    /// What it is known whole as, where every part of it has a value.
    pub(super) fn known_as(&self) -> Option<KnownAs> {
        todo!()
    }

    /// The meaning of a value `known` whole.
    pub(super) fn of_known((value, ty, declared): &KnownAs) -> Self {
        todo!()
    }
}

/// What a term means, or why it has none.
pub(super) type Meaning<'m, W> = Result<Meant<'m, W>, Why>;

/// A truth of the domain, or why there is none.
pub(super) type Truthful<'m, W> = Result<<W as Theory<'m>>::Truth, Why>;
/// What a local stands for: a value, or the place it is bound to.
pub(super) enum LocalBound<'m, W: Theory<'m>> {
    /// A value.
    Value(Meant<'m, W>),
    /// A place, read at whichever moment the frame reads.
    Place(Atom),
    /// A place that holds a provider's value, of the type, read at whichever
    /// moment the frame reads as a value of the interface the provisions name.
    Provided(Atom, TyId, Rc<Provisions>),
}

impl<'m, W: Theory<'m>> Clone for LocalBound<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

/// Locals, each with what it stands for.
pub(super) type BoundLocals<'m, W> = Vec<(LocalRef<'m>, LocalBound<'m, W>)>;

/// The frame a body is read in, with the locals it binds.
pub(super) type Framing<'m, W> = (Opening<'m, W>, BoundLocals<'m, W>);

/// The frames of locals of the bodies being interpreted.
pub(super) type Frames<'m, W> = Env<LocalRef<'m>, LocalBound<'m, W>, Opening<'m, W>>;

/// A call of a function read by its body: the function, each argument,
/// and the moments the frame reads, with what it gives.
pub(super) struct Inlined<'m, W: Theory<'m>> {
    pub(super) of: Callable,
    pub(super) args: Vec<ReadAt<'m, W>>,
    pub(super) moments: (Moment, Option<Moment>),
    pub(super) gives: Meant<'m, W>,
}

/// A term of a form some law has a trigger of: its head, its operands,
/// and the value it is, where it is one.
pub(super) struct Triggered<'m, W: Theory<'m>> {
    pub(super) head: super::laws::Head,
    pub(super) operands: Vec<W::Value>,
    pub(super) made: Option<W::Value>,
}

/// A call a step makes, interpreted as the step makes it: under the event
/// it is taken on, where the step takes several, with each argument.
pub(super) struct MadeAt<'m, W: Theory<'m>> {
    pub(super) callee: Callee,
    /// The truth the call is made under: its own, and in a several-event
    /// step, its event's too. None for a call the plan makes outside one.
    pub(super) taken: Option<W::Truth>,
    pub(super) args: Vec<Meaning<'m, W>>,
    /// The type of each argument as written.
    pub(super) types: Vec<TyId>,
    /// Which call it is.
    pub(super) site: Site,
}

impl<'m, W: Theory<'m>> Clone for MadeAt<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

/// A call of `made` a rule names, or the `do` list of such a call makes, whose
/// own rules are to be given where it is made.
pub(super) struct NamedCall<'m, W: Theory<'m>> {
    pub(super) made: MadeAt<'m, W>,
    pub(super) holds: W::Truth,
    /// Those of the body that makes it.
    pub(super) moments: (Moment, Moment),
    /// What each type parameter of a generic effect called stands for.
    pub(super) types: TypesAre<'m, W>,
    /// The place of each argument, where the call reaches it.
    pub(super) places: Vec<Option<Atom>>,
    /// What it writes.
    pub(super) writes: Reach,
    /// Each thing it reads or writes.
    pub(super) touches: Touches,
    /// Whether a `do` list makes it.
    pub(super) by_do: bool,
}

impl<'m, W: Theory<'m>> Clone for NamedCall<'m, W> {
    fn clone(&self) -> Self {
        todo!()
    }
}

/// A read of what a call of `callee` with `args` gave, at `at`, which is
/// the result of each call the step makes with those arguments.
pub(super) struct GaveRead<'m, W: Theory<'m>> {
    pub(super) callee: Callee,
    pub(super) args: Vec<Meant<'m, W>>,
    pub(super) value: Meant<'m, W>,
    pub(super) at: NodeRef,
}

/// A read at `at` of whether the step makes a call of `callee` with
/// `args`, whose `answer` the domain gave: it holds exactly where some
/// call the step makes has those arguments. Unlike a [`GaveRead`], tied
/// to each call as it comes, its tie needs every call at once.
pub(super) struct MadeRead<'m, W: Theory<'m>> {
    pub(super) callee: Callee,
    pub(super) args: Vec<Meant<'m, W>>,
    pub(super) answer: W::Truth,
    pub(super) at: NodeRef,
}

/// How far the step is given to the domain.
pub(super) enum StepGiven<'m, W: Theory<'m>> {
    /// Not yet.
    Before,
    /// The step is being taken: each read of whether it makes a call, outside
    /// a binder, waits to be tied to all its calls.
    Taking(Vec<MadeRead<'m, W>>),
    /// What the step says for each event it takes.
    Taken(Vec<Taking<'m, W>>),
}

impl<'m, W: Theory<'m>> StepGiven<'m, W> {
    /// What the step says for each event it takes, once taken.
    pub(super) fn takings(&self) -> &[Taking<'m, W>] {
        todo!()
    }
}

/// What one scope of the interpretation made: the goal's, or a body's
/// inside a binder or a law, which reads what the scopes around it made.
pub(super) struct Layer<'m, W: Theory<'m>> {
    /// What each atom stands for, by the atom.
    pub(super) atoms: Vec<(Atom, W::Value, TyId)>,
    /// Each call read by its body.
    pub(super) inlined: Vec<Inlined<'m, W>>,
    /// Each call read by its contract alone, which a readback reads.
    pub(super) applied: Vec<super::calls::Applied<'m, W>>,
    /// Each call the step the goal is asked across makes.
    pub(super) made: Vec<MadeAt<'m, W>>,
    /// Each call of `made` a rule names.
    pub(super) named: Vec<NamedCall<'m, W>>,
    /// Each read of what a call the step makes gave, outside a binder.
    pub(super) gaves: Vec<GaveRead<'m, W>>,
    /// Each read of `gaves` and call of `made` it was tied to, by place.
    pub(super) tied: Vec<(usize, usize)>,
    /// The terms of the forms some law has a trigger of.
    pub(super) seen: Vec<Triggered<'m, W>>,
    /// Whether it is a body's inside a binder or a law.
    pub(super) inside: bool,
}

impl<'m, W: Theory<'m>> Layer<'m, W> {
    pub(super) const fn new(inside: bool) -> Self {
        todo!()
    }

    /// Leaves out each call recorded past the first `made` calls made and
    /// the first `named` calls named.
    pub(super) fn forget_calls(&mut self, (made, named): (usize, usize)) {
        todo!()
    }
}

/// A function of the domain made once: what it is, the types of its
/// arguments and result, and what binds the type parameters they read.
pub(super) struct MadeFunc<'m, W: World<'m>> {
    pub(super) of: super::handles::CallingOf,
    pub(super) takes: Vec<TyId>,
    pub(super) gives: TyId,
    pub(super) by: Option<super::sorts::SortsBy>,
    pub(super) func: W::Func,
}

/// One value declared of a record, by a value line or a const, with its
/// value or why it has none.
pub(super) type DeclaredOf = (Sym, Result<Interim, Why>);

/// What the session keeps of one data family: the family, or why it failed.
pub(super) type FamilyMemo<'m, W> =
    Result<<W as super::theory::Sorts<'m>>::Family, super::sorts::FamilyFailed<'m, W>>;

/// What the session keeps for the whole goal, whatever scope made it.
pub(super) struct Memo<'m, W: World<'m>> {
    /// How each type is read.
    pub(super) shapes: HashMap<TyId, Rc<super::sorts::Shape>>,
    /// The sort of each type, by what its type parameters stand for. A
    /// data sort is kept before its parts are folded.
    pub(super) sorts: HashMap<super::sorts::SortKey, Result<W::Sort, Why>>,
    /// Each data family made, once, with the failure of its first part
    /// whose sort failed or the domain's refusal where one did.
    pub(super) families: Vec<(super::sorts::FamilyOf, FamilyMemo<'m, W>)>,
    /// Each opaque sort, once.
    pub(super) opaque: Vec<(super::handles::OpaqueOf, W::Sort)>,
    /// Each enum's finite sort, once, whatever type reaches it.
    pub(super) finite: Vec<(fair_names::symbols::EnumId, W::Sort)>,
    /// The domain's value of each atom it was asked for.
    pub(super) fresh: HashMap<Atom, W::Value>,
    /// What each const the goal read means.
    pub(super) consts: HashMap<ConstId, Meant<'m, W>>,
    /// What each declared value the goal read means, by its line.
    pub(super) declared: HashMap<ValueId, Meant<'m, W>>,
    /// Each const and declared value the session was charged as its
    /// interpretation computed it, with the bodies of binders that one's
    /// own terms read.
    pub(super) charged: BTreeMap<Kept, usize>,
    /// The values declared of each record a goal ranged over or read the
    /// declared fields of, each with its value or why it has none.
    pub(super) records: HashMap<RecordId, Rc<[DeclaredOf]>>,
    /// The family of functions of each callable called, asked once.
    pub(super) callees: Vec<(super::handles::CallingOf, W::Callee)>,
    /// Each function of the domain made.
    pub(super) funcs: Vec<MadeFunc<'m, W>>,
    /// Each function, definition and op that the goal, or a law given,
    /// applies.
    pub(super) applied: HashSet<Sym>,
    /// Each form some law has a trigger of that the goal, or a law given,
    /// met in any scope.
    pub(super) met: HashSet<fair_terms::LawHead>,
    /// Each law given, once.
    pub(super) laws: HashSet<Defined>,
    /// Each recursive function or definition a call read by its law, and
    /// each definition a provider's value read through its interface
    /// reads, whose law the goal is to be given, once.
    pub(super) defines: Vec<Defined>,
    /// Each call the goal read, by its node, which a call stated again at
    /// argument values reads as it was written.
    pub(super) called: HashMap<NodeRef, super::calls::CallRead<'m>>,
}

impl<'m, W: World<'m>> Memo<'m, W> {
    fn new() -> Self {
        todo!()
    }
}

/// The bodies of binders a goal may still read, which
/// [`fair_value::Bound::WORK`] bounds, and the picks it has read.
pub(super) struct Work {
    left: usize,
    /// The picks read, each by its place in the interpretation's store.
    picked: HashSet<*const Picks>,
}

impl Work {
    /// A goal's whole budget.
    fn whole() -> Work {
        todo!()
    }

    /// Takes the reads of `bodies` bodies: false, with none left, where the
    /// goal has fewer.
    pub(super) fn take(&mut self, bodies: usize) -> bool {
        todo!()
    }

    /// The bodies the goal has read.
    pub(super) const fn spent(&self) -> usize {
        todo!()
    }

    /// The reads that making `picks` takes, where the goal has not read
    /// them yet, so a goal is charged them whichever goal made them.
    pub(super) fn owed(&mut self, picks: &Arc<Picks>) -> usize {
        todo!()
    }
}

/// How a session reads a range of known ends too long to write out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum LongRanges {
    /// By its ends, which the domain is handed.
    ByEnds,
    /// By each of its ints in turn, as the evaluation of a goal, or of a
    /// model of one, reads it.
    ByInts,
}

/// One goal's interpretation over the domain `W`, standing where `Over`
/// says. It is opened once per goal and dropped with it.
pub struct Interpreting<'m, W: World<'m>, Over: Standing<'m> = OverDesign> {
    pub(super) session: Session<'m, W>,
    /// What it was opened over.
    pub(super) over: Over,
}

impl<'m, W: World<'m>, Over: Standing<'m>> std::ops::Deref for Interpreting<'m, W, Over> {
    type Target = Session<'m, W>;

    fn deref(&self) -> &Session<'m, W> {
        todo!()
    }
}

impl<'m, W: World<'m>, Over: Standing<'m>> std::ops::DerefMut for Interpreting<'m, W, Over> {
    fn deref_mut(&mut self) -> &mut Session<'m, W> {
        todo!()
    }
}

/// One goal's interpretation over the domain `W`, wherever it stands: what
/// interprets a term is compiled once for each domain, and not again for
/// each thing a session is opened over.
pub struct Session<'m, W: World<'m>> {
    /// The interpretation it is opened in: its natives, deliverables and
    /// law table.
    pub(super) within: &'m Interpreted,
    /// The model `within` interprets.
    pub(crate) model: &'m Modelled,
    /// The laws the goal may rest on: none for an evaluation, which gives
    /// no law.
    pub(super) trusted: Option<Trusted>,
    /// How it reads a range of known ends too long to write out.
    pub(super) long_ranges: LongRanges,
    pub(super) env: Frames<'m, W>,
    /// The frames open beneath it in the sessions whose computation opened
    /// it: none for a goal's.
    pub(super) beneath: usize,
    /// The goal's own scope, always open.
    pub(super) outer: Layer<'m, W>,
    /// The scopes a binder or a law opened inside it, the outermost first.
    pub(super) inner: Vec<Layer<'m, W>>,
    pub(super) memo: Memo<'m, W>,
    /// The bodies of binders the goal may still read.
    pub(super) work: Work,
    /// The function, rule, and SCC whose rules hold at recursive calls within
    /// the SCC while a trial reads its body.
    pub(super) inducting: Option<super::trial::Inducting>,
    /// Whether this goal assumed an inductive hypothesis at a top-level recursive call.
    pub(super) uses_induction: bool,
    /// The refinements whose conditions are being read, the outermost first.
    pub(super) refining: Vec<RefineId>,
    /// The type of each value being read part by part, with the type of one
    /// declaration with it that it is read as, the outermost first.
    pub(super) parting: Vec<(TyId, TyId)>,
    /// The type each value being made again at a wider one is read from and
    /// made at, the outermost first.
    pub(super) widening: Vec<(TyId, TyId)>,
    /// Recursive callables currently being unfolded one step on a constructed argument.
    pub(super) unfolding_recursive: Vec<Callable>,
    /// How many reads of whether the step makes a call the goal has read.
    pub(super) call_reads: usize,
    /// How far the step is given to the domain.
    pub(super) given: StepGiven<'m, W>,
    /// Each call of the `do` list of a call a rule names, in the order read.
    pub(super) turns: Vec<Turn<W::Truth>>,
    /// Each place that the `do` list of a call a rule names wrote, where what
    /// that call asks is read.
    pub(super) stayed: Vec<Place>,
    /// Each two calls that the rules of one body name, whose order is said by
    /// no `do` list and changes what the body leaves.
    pub(super) unordered: Vec<Unordered<'m, W>>,
    /// The truths under which the part read now is reached, as evaluation
    /// reaches it: each case's test, each `when`, and each side of a join
    /// that leaves the other unsettled. A call is made only where reached.
    pub(super) reach: Vec<W::Truth>,
    /// State rules of the step's machine not yet assumed in this session,
    /// ordered by canonical path so declaration order does not perturb search.
    pub(super) pending_held: Vec<HeldRule<'m>>,
    /// Whether the step writes a collection member and has not yet emitted its
    /// collection-replacement axiom because nothing has read the collection.
    pub(super) pending_replaced: bool,
    /// Whether readback is recording touched atoms and breaking quantifier witnesses.
    pub(super) recording: bool,
    /// Atoms read while `recording` is enabled.
    pub(super) touched: Vec<Atom>,
    /// Bound members `(collection_atom, var_sym, value)` of a falsified `∀`
    /// recorded while `recording` is enabled.
    pub(super) witnesses: Vec<(Option<Atom>, Sym, EvalValue)>,
    /// The one value each call of what is known by its contract alone is
    /// held to, by what is called.
    pub(super) pins: Vec<(ReadBy, EvalValue)>,
    /// What the contracts of the calls `pins` holds state, where the
    /// session gathers them in place of giving them.
    pub(super) diverted: Option<Vec<W::Truth>>,
    /// The case it reads the goal's inputs and its endless types at, where
    /// the goal is asked of one.
    pub(super) case: Option<Case<'m>>,
    /// The step's plan, where it stands across a step.
    plan: Option<Rc<StepPlan<'m>>>,
}

/// A handle given when opening a session is of another model than the
/// interpretation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OtherModel;

fair_base::error!(OtherModel: fair_base::Cited {
    OtherModel => ["a handle is of another model than the interpretation"],
});

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The session in `within` over `over`, its root frame of `instance`,
    /// refusing any handle of another model.
    fn open(
        within: &'m Interpreted,
        handle_model: Option<&'m Modelled>,
        instance: Place,
        laws: Option<Trusted>,
        over: impl FnOnce(&'m Modelled) -> Over,
    ) -> Result<Self, OtherModel> {
        todo!()
    }

    /// The session in `within` over `over`, once any handle has been checked.
    fn open_checked(
        within: &'m Interpreted,
        instance: Place,
        laws: Option<Trusted>,
        over: Over,
    ) -> Self {
        todo!()
    }

    /// This session, which reads each input of the goal and each endless
    /// type at `case`, where there is one.
    #[must_use]
    pub(crate) fn at_case(mut self, case: Option<Case<'m>>) -> Self {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Whether it is over a step or a state of a run a case takes.
    pub(super) fn in_run(&self) -> bool {
        todo!()
    }

    /// Notes for the case that evaluation reads inside each of `operands`
    /// that is a known text or number.
    pub(super) fn reads_into<const N: usize>(&self, operands: [&Meant<'m, W>; N]) {
        todo!()
    }

    /// Notes for the case that what evaluation reads holds `value`, written out.
    pub(super) fn wrote(&self, value: &Value) {
        todo!()
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W> {
    /// A session over the design `within` interprets, resting on the laws
    /// `laws` names.
    #[must_use]
    pub fn over(within: &'m Interpreted, laws: Trusted) -> Interpreting<'m, W> {
        todo!()
    }

    /// A session over the design that gives no law: an evaluation's.
    pub(crate) fn evaluating(within: &'m Interpreted) -> Interpreting<'m, W> {
        todo!()
    }
}

impl<'m, 'b, W: World<'m>> Interpreting<'m, W, OverMachine<'m, 'b>> {
    /// A session over the machine `machine` names, in the design `within`
    /// interprets, resting on the laws `laws` names, which takes only its
    /// machine's handles.
    ///
    /// # Errors
    /// [`OtherModel`] where `machine` is of another model than `within` interprets.
    pub fn over_machine(
        within: &'m Interpreted,
        machine: Branded<'m, 'b>,
        laws: Trusted,
    ) -> Result<Self, OtherModel> {
        todo!()
    }
}

impl<'m, W: World<'m>, H: Stepping<'m>> Interpreting<'m, W, Across<'m, H>> {
    /// A session across the step `of` is asked of, in the design `within`
    /// interprets, resting on the laws `laws` names.
    ///
    /// # Errors
    /// [`OtherModel`] where `of` is of another model than `within` interprets.
    pub fn across(within: &'m Interpreted, of: H, laws: Trusted) -> Result<Self, OtherModel> {
        todo!()
    }
}

impl<'m, W: World<'m>, H> Interpreting<'m, W, Across<'m, H>> {
    /// A session across one call of the writing definition `answer`, as the
    /// step of its op, which `of` is asked of: its `this` and its input any
    /// values their types admit. None where the definition's op writes
    /// nothing.
    ///
    /// # Errors
    /// [`OtherModel`] where `answer` is of another model than `within` interprets.
    pub fn across_definition(
        within: &'m Interpreted,
        (answer, of): (Declared<'m, kind::Answer>, H),
        laws: Trusted,
    ) -> Result<Option<Self>, OtherModel> {
        todo!()
    }
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// A session over the same model, standing where this one stands and
    /// over its root instance, over the domain `V`, that gives no law: the
    /// evaluation a readback reads a model by.
    pub(super) fn opened_alike<V: World<'m>>(&self) -> Interpreting<'m, V, Over>
    where
        Over: Clone,
    {
        todo!()
    }

    /// The session, as the evaluation of a goal or of a model of one.
    pub(crate) fn of_a_goal(mut self) -> Self {
        todo!()
    }

    /// What evaluation computes with the values `model` gives, read over
    /// this interpretation.
    pub fn readback<'r>(
        &'r self,
        model: &'r mut dyn FoundModel<'m, W>,
    ) -> ReadBack<'r, 'm, W, Over> {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// How many frames are open, its own and those beneath it, which
    /// [`crate::eval::FRAMES`] bounds.
    pub(super) fn depth(&self) -> usize {
        todo!()
    }

    /// Drops what the goal's frames bound and what its scopes made, gives
    /// the next goal a whole budget of work, and keeps what the session
    /// holds for the whole goal: an evaluation asks one goal after another
    /// of one session.
    pub(crate) fn clear_goal(&mut self) {
        todo!()
    }
}

/// The frames of locals, opened and bound as [`crate::env::HasEnv`] opens
/// and binds them.
impl<'m, W: World<'m>> Session<'m, W> {
    /// What `with` gives in a frame headed `head` that binds `binds`,
    /// closed when `with` returns.
    pub(super) fn framed<R>(
        &mut self,
        head: Opening<'m, W>,
        binds: BoundLocals<'m, W>,
        with: impl FnOnce(&mut Self) -> R,
    ) -> R {
        todo!()
    }

    /// What `with` gives with the frame on top headed `head`, its own head
    /// back once `with` returns.
    pub(super) fn reheaded<R>(
        &mut self,
        head: Opening<'m, W>,
        with: impl FnOnce(&mut Self) -> R,
    ) -> R {
        todo!()
    }

    /// What `with` gives with `binds` bound in the frame on top, and what
    /// it binds there too, until it returns.
    pub(super) fn scoped<R>(
        &mut self,
        binds: impl IntoIterator<Item = (LocalRef<'m>, LocalBound<'m, W>)>,
        with: impl FnOnce(&mut Self) -> R,
    ) -> R {
        todo!()
    }

    /// What `with` gives, where what it binds through the [`Binds`] it is
    /// handed, and what it binds in the frame on top, stays bound only
    /// where it succeeds.
    pub(super) fn tried<R, E>(
        &mut self,
        with: impl FnOnce(&mut Self, &mut Binds<LocalRef<'m>, LocalBound<'m, W>>) -> Result<R, E>,
    ) -> Result<R, E> {
        todo!()
    }

    /// Binds `local`, which a search ended unbound at the frame `owner`,
    /// to `value` there, for as long as that frame is open.
    pub(super) fn own(&mut self, owner: Owner, local: LocalRef<'m>, value: LocalBound<'m, W>) {
        todo!()
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Gives the domain each law the goal may rest on that it was not
    /// given, and ties what each call of the step gave to the call: done
    /// before each question the domain asks.
    pub fn give_laws(&mut self, w: &mut W) {
        todo!()
    }

    /// Gives the domain each law of std a goal may be given, whatever was
    /// read.
    pub fn give_std_laws(&mut self, w: &mut W) {
        todo!()
    }

    /// Whether the interpretation made a call of the step, whose rules may
    /// leave a value it writes open.
    #[must_use]
    pub fn makes_calls(&self) -> bool {
        todo!()
    }

    /// Whether the active scopes of the interpretation read `entity`.
    #[must_use]
    pub fn has_entity(&self, entity: &Entity<'m>) -> bool {
        todo!()
    }

    /// Whether the goal assumed an inductive hypothesis at a recursive call.
    #[must_use]
    pub const fn uses_induction(&self) -> bool {
        todo!()
    }

    /// The scopes open, the goal's own first.
    pub(super) fn layers(&self) -> impl DoubleEndedIterator<Item = &Layer<'m, W>> {
        todo!()
    }

    /// The scopes open, the goal's own first, to write to.
    pub(super) fn layers_mut(&mut self) -> impl Iterator<Item = &mut Layer<'m, W>> {
        todo!()
    }

    /// The scope the interpretation is in.
    pub(super) fn innermost(&self) -> &Layer<'m, W> {
        todo!()
    }

    /// The scope the interpretation is in, to write to.
    pub(super) fn innermost_mut(&mut self) -> &mut Layer<'m, W> {
        todo!()
    }

    /// Why a term has no meaning, as a domain is handed it.
    pub(super) const fn unmeant(&self, why: Why) -> Unmeant<'m> {
        todo!()
    }

    /// Gives the domain `holds`, for `from`: a truth that has no meaning
    /// is a doubt of the goal, which the domain is handed failed.
    pub(super) fn assume(&mut self, holds: Truthful<'m, W>, from: Given<'m>, w: &mut W) {
        todo!()
    }

    /// The domain's truth of `truth`, or a failed truth for why there is none.
    pub(super) fn truth_or_failed(&mut self, truth: Truthful<'m, W>, w: &mut W) -> W::Truth {
        todo!()
    }

    /// The domain's value of `meant`, of `ty`, or a failed value for why
    /// there is none.
    pub(super) fn value_or_failed(
        &mut self,
        meant: Meaning<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> W::Value {
        todo!()
    }

    /// The domain's value of `meant`: a known value written through the
    /// domain's leaf constructors, a truth read as a value.
    pub(super) fn value(&mut self, meant: Meant<'m, W>, w: &mut W) -> Result<W::Value, Why> {
        todo!()
    }

    /// The type of truths, which a test's meaning is of.
    pub(super) fn truth_ty(&self) -> Result<TyId, Why> {
        todo!()
    }

    /// Whether the laws the goal rests on are std's alone: none where it
    /// rests on none, as an evaluation does, which gives no law.
    pub(super) fn std_only(&self) -> Option<bool> {
        todo!()
    }

    /// The header of the frame on top.
    pub(super) fn head(&self) -> &Opening<'m, W> {
        todo!()
    }

    /// The moment a read reads, and the one a primed read reads.
    pub(super) fn moments(&self) -> (Moment, Option<Moment>) {
        todo!()
    }

    /// Whether the interpretation is inside the body of a binder or a law.
    pub(super) fn inside(&self) -> bool {
        todo!()
    }

    /// Whether the interpretation is inside the body of a law.
    pub(super) fn in_law(&self) -> bool {
        todo!()
    }

    /// Whether `of` belongs to the recursive SCC currently being inducted on.
    pub(super) fn is_inducting(&self, of: Callable) -> bool {
        todo!()
    }

    /// The step's plan, where the session is across a step.
    pub(super) fn plan(&self) -> Option<Rc<StepPlan<'m>>> {
        todo!()
    }

    /// The type of the instance the machine runs over, where the session
    /// stands across a step.
    pub(super) fn instance_ty(&self) -> Option<TyId> {
        todo!()
    }

    /// What `local` stands for in the frames that reach it, or, where the
    /// search ends at a frame, how it opens and that frame where it is the
    /// goal's own scope's.
    pub(super) fn stands(
        &self,
        local: LocalRef<'m>,
    ) -> Result<LocalBound<'m, W>, (Opens, Option<Owner>)> {
        todo!()
    }

    /// What `with` gives in a frame of a body other than the goal's, with
    /// `bound` bound.
    pub(super) fn callee<T>(
        &mut self,
        bound: BoundLocals<'m, W>,
        with: impl FnOnce(&mut Self) -> T,
    ) -> T {
        todo!()
    }

    /// What `with` gives in a frame of the body of `of`, called at `t`,
    /// with `bound` bound and its type parameters the call's types. The
    /// frame gives the contract of `gives`, where it is one.
    pub(super) fn call_frame<T>(
        &mut self,
        (of, t): (Generic, TermRef<'_>),
        gives: Option<ReadBy>,
        bound: BoundLocals<'m, W>,
        with: impl FnOnce(&mut Self) -> T,
    ) -> T {
        todo!()
    }

    /// Whether a frame gives the contract of `callee`.
    pub(super) fn gives_contract(&self, callee: ReadBy) -> bool {
        todo!()
    }

    /// What the type parameter `param` stands for in the innermost frame
    /// that binds it.
    pub(super) fn type_is(&self, param: TypeParamId) -> Option<TypeIs<'m, W>> {
        todo!()
    }

    /// Whether `ty` names a type parameter, which only a use of its
    /// declaration gives a type.
    pub(super) fn generic(&self, ty: TyId) -> bool {
        todo!()
    }

    /// `ty` with each type parameter a frame binds to a type replaced by it.
    pub(super) fn resolved(&self, ty: TyId) -> TyId {
        todo!()
    }

    /// What each type parameter that the body and the rules of `callee` read
    /// stands for at the call `t` of it. A provider's definition reads its
    /// provider's, and the rules of its op the interface's.
    pub(super) fn call_types(&self, callee: Callee, t: TermRef<'_>) -> TypesAre<'m, W> {
        todo!()
    }

    /// The frame bindings of the type parameters of `of` to the type
    /// arguments of the call `t`, each read in the frames around it.
    fn type_args(&self, of: Generic, t: TermRef<'_>) -> TypesAre<'m, W> {
        todo!()
    }

    /// What each type parameter of the interface that the provision of the
    /// definition `answer` states stands for, where those of its provider
    /// stand for `provider`.
    pub(super) fn interface_types(
        &self,
        answer: AnswerId,
        provider: &[(TypeParamId, TypeIs<'m, W>)],
    ) -> TypesAre<'m, W> {
        todo!()
    }

    /// The type of `field`, read of a value of `holder`: the type its line
    /// states, at the holder's arguments where its line names a parameter.
    pub(super) fn field_ty(
        &mut self,
        field: fair_names::symbols::FieldId,
        holder: TyId,
    ) -> Result<TyId, Why> {
        todo!()
    }

    /// What `with` gives in the body of a binder or a law, in a scope of
    /// its own whose frame opens as `head`. Each value the body read of a
    /// place is read in the scope around too, as it would be there, and
    /// what else the scope leaves there `keeps` says.
    pub(super) fn within<T>(
        &mut self,
        (head, bound): (Opening<'m, W>, BoundLocals<'m, W>),
        keeps: Keeps,
        at: NodeRef,
        w: &mut W,
        with: impl FnOnce(&mut Self, &mut W) -> T,
    ) -> T {
        todo!()
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, OverDesign> {
    /// That the rule `rule` holds, read before any step: its condition,
    /// where it has one, implies what it states.
    pub fn rule_truth(&mut self, rule: Contract<'m>, w: &mut W) -> W::Truth {
        todo!()
    }

    /// Peels leading universal type quantifiers and guards from `rule` for
    /// goal-level skolemization when the rule does not read state.
    #[must_use]
    pub fn skolem_plan(rule: Contract<'m>) -> Option<SkolemPlan<'m>> {
        todo!()
    }

    /// That a skolemized pure rule holds, lowering peeled variables as
    /// goal-level atoms and peeled guards as top-level givens.
    pub fn rule_truth_skolem(&mut self, plan: &SkolemPlan<'m>, w: &mut W) -> W::Truth {
        todo!()
    }

    /// The plan a rule the design states of an op with no body is asked
    /// by: its leading `∀` and guards peeled, or its condition alone.
    #[must_use]
    pub fn stated_plan(rule: Contract<'m>) -> SkolemPlan<'m> {
        todo!()
    }

    /// That a rule the design states of an op with no body holds, at
    /// `inputs` where they are some, else at any value of each peeled
    /// variable. A peeled guard that reads such an op stays a premise.
    pub fn rule_truth_stated(
        &mut self,
        plan: &SkolemPlan<'m>,
        inputs: Option<&[EvalValue]>,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }

    /// Holds each call read as an application of what `pins` names to the
    /// one value beside it, as though it were a function that gives that
    /// value at every argument.
    pub fn pin_open(&mut self, pins: super::readback::OpenValues) {
        todo!()
    }

    /// Gathers what the contracts of the calls held by [`Self::pin_open`]
    /// state, and the rules by assumption under them, in place of giving it,
    /// so a goal can ask it.
    pub fn divert_pinned(&mut self) {
        todo!()
    }

    /// That what the contracts of the calls held by [`Self::pin_open`]
    /// state holds, as [`Self::divert_pinned`] gathered it.
    pub fn pinned_contracts(&mut self, w: &mut W) -> W::Truth {
        todo!()
    }

    /// The domain's value of `term`, read as a goal of its own: each local
    /// it reads that nothing binds is a value of its own, with what its
    /// type asks given. None where the interpreter knows a value the domain
    /// is handed none of, such as a template with a hole.
    ///
    /// # Errors
    /// Why the term has no meaning.
    pub(crate) fn reading(
        &mut self,
        term: TermRef<'m>,
        w: &mut W,
    ) -> Result<Option<W::Value>, NoValue> {
        todo!()
    }

    /// That the refinement `owed` asks holds of its value, with each of its
    /// facts given, a primed place read after a step.
    pub fn meets(&mut self, owed: ObligationRef<'m>, w: &mut W) -> W::Truth {
        todo!()
    }

    /// That the rule of `trial` holds of each input its function takes,
    /// with what the type of each input asks given, and, for a rule under
    /// the function, the rule given at each call its body makes of itself.
    pub fn inputs(&mut self, trial: &Trial<'m>, w: &mut W) -> W::Truth {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fair_sema::model::declared::kind;
    use fair_value::{EvalValue, NoValue};

    use crate::eval::{DesignStated, Eval, Evaluator, Met};
    use crate::interp::interpreted::Interpreted;
    use crate::interp::readback::FoundModel;
    use crate::interp::session::{Interpreting, OtherModel, Trusted};
    use crate::interp::theory::Theory;

    struct EmptyModel;

    impl<'m, W: Theory<'m>> FoundModel<'m, W> for EmptyModel {
        fn value(&mut self, _: &W::Value) -> Option<EvalValue> {
            todo!()
        }

        fn truth(&mut self, _: &W::Truth) -> Option<bool> {
            todo!()
        }
    }

    #[test]
    fn over_machine_refuses_a_machine_of_another_model() {
        todo!()
    }

    #[test]
    fn meets_and_readback_refuse_an_obligation_whose_body_failed() {
        todo!()
    }
}
