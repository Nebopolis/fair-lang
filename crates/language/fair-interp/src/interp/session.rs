//! The session: what the interpreter keeps of one goal's interpretation over one
//! domain. It holds the sorts, the values of consts and declared values,
//! the value of each place at each moment, the calls and the laws given,
//! keyed by the interpreter's own identities, so a domain is handed values, handles
//! and closures alone.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use fair_lang_base::FileId;
use fair_syntax::NodeRef;

use crate::env::{Binds, Env, Header, Lookup, Owner, Through};
use crate::eval::FRAMES;
use crate::interp::case::Case;
use crate::moment::Moment;
use fair_names::symbols::{
    AnswerId, Callable, ConstId, Doer, Generic, Group as _, InterfaceId, ModuleId, OpId, RecordId,
    RuleId, Sym, Symbols, TypeParamId, ValueId,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, ObligationRef, kind};
use fair_sema::model::effects::Touches;
use fair_sema::model::handles::{Branded, Stepping};
use fair_sema::model::lone::Lone;
use fair_sema::model::place::{Place, Reach, Root};
use fair_sema::model::rests::GoalOf;
use fair_sema::model::start::GivenIn;
use fair_sema::term::Contract;
use fair_terms::{Callee, CalleeSig, Form, LocalRef, ReadBy, TermRef};
use fair_types::asks::RefineId;
use fair_types::kind::TyId;
use fair_types::provide::Provisions;
use fair_types::taken::Headed as _;
use fair_value::{CheckerFault, EvalValue, Interim, NoValue, Value, ValueOf};

use super::atom::{Atom, Run, Site};
use super::courses::Course;
pub use super::forms::SkolemPlan;
use super::gave::OfCall;
use super::handles::{ArmOf, AtTypes, Entity, Given, HeldRule, Unmeant, Why};
use super::interpreted::{Interpreted, Kept, KnownAs, Told};
use super::laws::{Defined, StatedLaw};
use super::outcome::{StatedPlace, Telling};
use super::picks::Picks;
use super::plan::StepPlan;
use super::readback::{FoundModel, Pin, ReadBack};
pub use super::step::settle::{Settle, SettleHop, SkipHop};
use super::step::{Called, Taking};
pub use super::suits::{Condition, Giving};
use super::theory::{Readout, Theory, World};
use super::trial::Trial;
use super::turns::{Turn, Unordered};
pub use fair_syntax::NodeRef as SendAt;

/// Which laws a goal may rest on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trusted {
    /// Std's laws and what the design assumes: what a law of the design is asked of.
    Std,
    /// Those and what each interface promises: what a law of the design that rests on
    /// such a promise is asked of. It shows no promise in turn.
    Interfaces,
    /// Std's laws and the layer's, and of the laws the design states of an op with no
    /// body those it assumes: what such a law is first asked whether it follows from.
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
    /// Whether a goal trusting this is given `law`, which the design states of an op
    /// with no body: each is but the one asked and those asked with bodies alone.
    pub(super) fn gives_stated(self, law: &StatedLaw) -> bool {
        match self {
            Trusted::All | Trusted::Promises | Trusted::Std | Trusted::Interfaces => true,
            Trusted::Besides(own) => own != law.rule,
            Trusted::Shown => false,
        }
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
        None
    }
}

impl Standing<'_> for OverDesign {}

/// A session over the one machine the brand `'b` names, whose bodies read
/// its instance before a step of it.
#[derive(Clone, Copy, Debug)]
pub struct OverMachine<'m, 'b>(pub(super) Branded<'m, 'b>);

impl<'m> sealed::Standing<'m> for OverMachine<'m, '_> {
    fn plan(&self) -> Option<Rc<StepPlan<'m>>> {
        None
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
        Across {
            of: self.of.clone(),
            plan: Rc::clone(&self.plan),
        }
    }
}

impl<H: std::fmt::Debug> std::fmt::Debug for Across<'_, H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Across").field(&self.of).finish()
    }
}

impl<'m, H> sealed::Standing<'m> for Across<'m, H> {
    fn plan(&self) -> Option<Rc<StepPlan<'m>>> {
        Some(Rc::clone(&self.plan))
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
        matches!(self, Opens::Goal | Opens::Callee | Opens::Law)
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

/// Each type parameter of `types` that stands for a type, with that type.
fn types_given<'m, W: Theory<'m>>(
    types: &[(TypeParamId, TypeIs<'m, W>)],
) -> impl Iterator<Item = (TypeParamId, TyId)> {
    types.iter().filter_map(|(param, is)| match is {
        TypeIs::Ty(ty) => Some((*param, *ty)),
        TypeIs::Sort(_) => None,
    })
}

/// The type that `each` gives for `param`.
fn given<'m, W: Theory<'m>>(
    each: &[(TypeParamId, TypeIs<'m, W>)],
    param: TypeParamId,
) -> Option<TyId> {
    let given = types_given(each).find(|(one, _)| *one == param);
    given.map(|(_, ty)| ty)
}

/// The type parameters of the interface that the provision of the definition
/// `answer` states, and the type it states for each.
pub(super) fn interface_at(model: &Modelled, answer: AnswerId) -> (Vec<TypeParamId>, Vec<TyId>) {
    let signed = model.signed();
    let (symbols, types) = (signed.names().symbols(), signed.types());
    let sig = signed.sigs().of(symbols.owner(answer)).ok();
    let headed = sig.and_then(|sig| InterfaceId::headed(types.ty(sig.interface)));
    let Some((interface, stated)) = headed else {
        return (Vec::new(), Vec::new());
    };
    let params = symbols.type_params_of(Generic::Interface(interface));
    (params, stated.to_vec())
}

impl<'m, W: Theory<'m>> Clone for TypeIs<'m, W> {
    fn clone(&self) -> Self {
        match self {
            TypeIs::Ty(ty) => TypeIs::Ty(*ty),
            TypeIs::Sort(sort) => TypeIs::Sort(sort.clone()),
        }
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

/// The value(s) a binder gives to a frame's instance.
pub(super) enum InstanceValue<'m, W: Theory<'m>> {
    /// No bound value: read from `Instance::place` at the frame's moment(s).
    None,
    /// One bound value, where the frame has one moment.
    One(Meant<'m, W>),
    /// Two bound values (`before` for unprimed reads, `after` for primed reads),
    /// where the frame has two moments and the member is kept across the step.
    Two {
        before: Meant<'m, W>,
        after: Meant<'m, W>,
    },
    /// Only the member after the end (`after` for primed reads), where the frame
    /// has two moments and the collection starts anew. Unprimed reads give a value
    /// only where the place read outlives the lifespan (not in `starts`), and are
    /// refused with [`Why::NoInstanceBefore`] otherwise.
    AfterOnly {
        after: Meant<'m, W>,
        doer: Place,
        starts: &'m Reach,
    },
}

impl<'m, W: Theory<'m>> Clone for InstanceValue<'m, W> {
    fn clone(&self) -> Self {
        match self {
            InstanceValue::None => InstanceValue::None,
            InstanceValue::One(one) => InstanceValue::One(one.clone()),
            InstanceValue::Two { before, after } => InstanceValue::Two {
                before: before.clone(),
                after: after.clone(),
            },
            InstanceValue::AfterOnly {
                after,
                doer,
                starts,
            } => InstanceValue::AfterOnly {
                after: after.clone(),
                doer: doer.clone(),
                starts,
            },
        }
    }
}

/// The instance a frame's body reads.
pub(super) struct Instance<'m, W: Theory<'m>> {
    /// The place it is held in.
    pub(super) place: Place,
    /// Its bound value(s), where a binder gives them.
    pub(super) value: InstanceValue<'m, W>,
}

impl<'m, W: Theory<'m>> Instance<'m, W> {
    /// An instance bound to one value, for a frame with one moment.
    pub(super) const fn at(place: Place, value: Meant<'m, W>) -> Self {
        Instance {
            place,
            value: InstanceValue::One(value),
        }
    }

    /// An instance bound to its value before and after, for a frame with two moments.
    pub(super) const fn across(place: Place, before: Meant<'m, W>, after: Meant<'m, W>) -> Self {
        Instance {
            place,
            value: InstanceValue::Two { before, after },
        }
    }

    /// An instance bound only to its value after an end, for a collection that starts anew.
    pub(super) const fn after_only(
        place: Place,
        after: Meant<'m, W>,
        doer: Place,
        starts: &'m Reach,
    ) -> Self {
        Instance {
            place,
            value: InstanceValue::AfterOnly {
                after,
                doer,
                starts,
            },
        }
    }
}

impl<'m, W: Theory<'m>> Clone for Instance<'m, W> {
    fn clone(&self) -> Self {
        Instance {
            place: self.place.clone(),
            value: self.value.clone(),
        }
    }
}

impl<'m, W: Theory<'m>> From<Place> for Instance<'m, W> {
    fn from(place: Place) -> Self {
        Instance {
            place,
            value: InstanceValue::None,
        }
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
    /// Which call a read of what one gave is of.
    pub(super) gave_of: OfCall,
    /// The function, definition or op whose contract the frame gives.
    pub(super) gives: Option<ReadBy>,
    /// The definition that a value which knows its provider's type, this one, answers the
    /// call read here by.
    pub(super) answers: Option<(AnswerId, TyId)>,
    /// What its type parameters' sorts are, where it binds them to sorts.
    pub(super) sorts_by: Option<super::sorts::SortsBy>,
    /// Whether it reads what a law or a rule states, so no body makes a call in it.
    pub(super) mentions: bool,
    /// What shows that the values it binds are of their types.
    pub(super) rests: Rests,
    /// The number of the first truth that may reach a part inside it.
    pub(super) entered: usize,
    /// The event payload brought by a send to a receiver stage in a settled chain.
    pub(super) brought: Option<Meant<'m, W>>,
}

/// What shows that values are of the types asked of them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(super) struct Rests {
    /// The number of each truth that reaches them and shows it.
    pub(super) reach: Vec<usize>,
    /// Whether the goal asked may not take it as shown elsewhere: a goal that shows it may rest
    /// on what this one shows, or it is read where a type parameter stands for a type that
    /// shares a value with one its own are told apart from.
    pub(super) is_unshown: bool,
}

impl Rests {
    /// Whether it is so wherever the values are read, whatever the goal asked shows.
    pub(super) const fn on_nothing(&self) -> bool {
        self.reach.is_empty() && !self.is_unshown
    }
}

impl<'m, W: Theory<'m>> Clone for Opening<'m, W> {
    fn clone(&self) -> Self {
        Opening {
            opens: self.opens,
            types: self.types.clone(),
            now: self.now,
            next: self.next,
            instance: self.instance.clone(),
            run: self.run.clone(),
            reading: self.reading,
            gave_of: self.gave_of.clone(),
            gives: self.gives,
            answers: self.answers,
            sorts_by: self.sorts_by,
            mentions: self.mentions,
            rests: self.rests.clone(),
            entered: self.entered,
            brought: self.brought.clone(),
        }
    }
}

impl<'m, W: Theory<'m>> Opening<'m, W> {
    /// The goal's own frame, of `instance`, read before the step.
    pub(super) fn root(instance: Place) -> Opening<'m, W> {
        Opening {
            opens: Opens::Goal,
            types: Vec::new(),
            now: Moment::Before,
            next: None,
            instance: instance.into(),
            run: Run::Step,
            reading: CallReading::Make,
            gave_of: OfCall::Any,
            gives: None,
            answers: None,
            sorts_by: None,
            mentions: false,
            rests: Rests::default(),
            entered: 0,
            brought: None,
        }
    }

    /// A frame over this one that opens as `opens` says, read at `now`
    /// and, primed, at `next`, of this one's instance and in its run.
    pub(super) fn over(&self, opens: Opens, (now, next): (Moment, Option<Moment>)) -> Self {
        let brought = match opens {
            Opens::Goal | Opens::Moment | Opens::Member => self.brought.clone(),
            Opens::Callee | Opens::Law => None,
        };
        let value = match (&self.instance.value, next) {
            (InstanceValue::None, _) => InstanceValue::None,
            // Keeping `One` in a two-moment frame causes any read of the instance to fail
            // with `CheckerFault::UnexpectedForm` rather than silently reading another place.
            (InstanceValue::One(one), _) => InstanceValue::One(one.clone()),
            (InstanceValue::Two { before, after }, Some(_)) => InstanceValue::Two {
                before: before.clone(),
                after: after.clone(),
            },
            (InstanceValue::Two { before, after }, None) => {
                let chosen = if Some(now) == self.next {
                    after
                } else {
                    before
                };
                InstanceValue::One(chosen.clone())
            }
            (
                InstanceValue::AfterOnly {
                    after,
                    doer,
                    starts,
                },
                Some(_),
            ) => InstanceValue::AfterOnly {
                after: after.clone(),
                doer: doer.clone(),
                starts,
            },
            (
                InstanceValue::AfterOnly {
                    after,
                    doer,
                    starts,
                },
                None,
            ) => {
                if Some(now) == self.next {
                    InstanceValue::One(after.clone())
                } else {
                    InstanceValue::AfterOnly {
                        after: after.clone(),
                        doer: doer.clone(),
                        starts,
                    }
                }
            }
        };
        Opening {
            opens,
            types: Vec::new(),
            now,
            next,
            instance: Instance {
                place: self.instance.place.clone(),
                value,
            },
            run: self.run.clone(),
            reading: self.reading,
            gave_of: self.gave_of.clone(),
            gives: None,
            answers: None,
            sorts_by: None,
            mentions: self.mentions || opens == Opens::Law,
            rests: self.rests.clone(),
            entered: self.entered,
            brought,
        }
    }

    /// A frame over this one that opens as `opens` says, read at its moments.
    pub(super) fn under(&self, opens: Opens) -> Self {
        self.over(opens, (self.now, self.next))
    }

    /// The goal's own frame, where each type parameter of `types` stands for the type beside it.
    /// A goal is asked in no law, so its frame has no sort of a law that `types` replaces.
    pub(super) fn at_types(&self, types: &[(TypeParamId, TyId)]) -> Self {
        let types = types.iter().map(|(param, ty)| (*param, TypeIs::Ty(*ty)));
        Opening {
            types: types.collect(),
            ..self.clone()
        }
    }

    /// The call the node `at` names in the frame's run.
    pub(super) fn site(&self, at: NodeRef) -> Site {
        Site {
            run: self.run.clone(),
            at,
        }
    }

    /// The frame, of a body or a rule the call `site` reads.
    pub(super) fn of_call(self, site: Site) -> Self {
        Opening {
            run: Run::Of(Rc::new(site)),
            ..self
        }
    }

    /// The frame, where `rests` shows its values to be of their types and `entered` is the
    /// number of the first truth that may reach a part inside it.
    pub(super) fn resting(self, (rests, entered): (Rests, usize)) -> Self {
        Opening {
            rests,
            entered,
            ..self
        }
    }

    /// The frame, of a binder's body read of the tuple at `places` of the
    /// members the binder lists.
    pub(super) fn of_members(self, places: Box<[usize]>) -> Self {
        Opening {
            run: Run::Members(Rc::new((self.run.clone(), places))),
            ..self
        }
    }
}

impl<'m, W: Theory<'m>> Header for Opening<'m, W> {
    fn through(&self) -> Through {
        match self.opens {
            Opens::Moment | Opens::Member => Through::Below,
            Opens::Goal | Opens::Callee | Opens::Law => Through::Stop,
        }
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
    /// Extra origin carried by a held-thing value or an enum-coerced `NAME`.
    pub(super) origin: Origin<'m, W>,
}

/// Extra origin carried by a [`Meant`] without growing its layout.
pub(super) enum Origin<'m, W: Theory<'m>> {
    /// No extra origin.
    None,
    /// The held root and moment this held-thing value reads at, when primed
    /// or bound to a held parameter.
    Store(Root, Moment),
    /// The enum value and its type this `NAME` value was coerced from, where
    /// it is not known.
    Enum(Rc<(Meant<'m, W>, TyId)>),
}

impl<'m, W: Theory<'m>> Clone for Origin<'m, W> {
    fn clone(&self) -> Self {
        match self {
            Origin::None => Origin::None,
            Origin::Store(root, moment) => Origin::Store(*root, *moment),
            Origin::Enum(origin) => Origin::Enum(Rc::clone(origin)),
        }
    }
}

impl<'m, W: Theory<'m>> Origin<'m, W> {
    pub(super) const fn is_none(&self) -> bool {
        matches!(self, Origin::None)
    }

    pub(super) const fn store_at(&self) -> Option<(Root, Moment)> {
        match self {
            Origin::Store(root, moment) => Some((*root, *moment)),
            Origin::None | Origin::Enum(_) => None,
        }
    }

    pub(super) fn enum_origin(&self) -> Option<&Rc<(Meant<'m, W>, TyId)>> {
        match self {
            Origin::Enum(origin) => Some(origin),
            Origin::None | Origin::Store(..) => None,
        }
    }

    pub(super) fn or(self, fallback: Self) -> Self {
        match self {
            Origin::None => fallback,
            other => other,
        }
    }

    fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Origin::None, Origin::None) => true,
            (Origin::Store(r1, m1), Origin::Store(r2, m2)) => r1 == r2 && m1 == m2,
            (Origin::Enum(a), Origin::Enum(b)) => a.1 == b.1 && a.0.knows_as(&b.0),
            _ => false,
        }
    }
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
    /// A value of a sum of the domain that the interpreter placed at one of several arms,
    /// with the value that it is, so a test or a case reads that, whichever arm it is at.
    Placed(W::Value, Rc<Meant<'m, W>>),
    /// A truth of the domain.
    Truth(W::Truth),
}

impl<'m, W: Theory<'m>> Clone for Repr<'m, W> {
    fn clone(&self) -> Self {
        match self {
            Repr::Known(value) => Repr::Known(value.clone()),
            Repr::Value(value) => Repr::Value(value.clone()),
            Repr::Made(value, made) => Repr::Made(value.clone(), Rc::clone(made)),
            Repr::Listed(value, parts) => Repr::Listed(value.clone(), Rc::clone(parts)),
            Repr::Placed(value, was) => Repr::Placed(value.clone(), Rc::clone(was)),
            Repr::Truth(truth) => Repr::Truth(truth.clone()),
        }
    }
}

/// What the interpreter made a value of: the arm, and each part, in the arm's order.
pub(super) struct Made<'m, W: Theory<'m>> {
    pub(super) arm: ArmOf,
    pub(super) parts: Vec<ReadAt<'m, W>>,
}

impl<'m, W: Theory<'m>> PartialEq for Made<'m, W> {
    fn eq(&self, other: &Self) -> bool {
        self.arm == other.arm && self.parts == other.parts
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
        ReadAt {
            value: self.value.clone(),
            meant: self.meant.clone(),
        }
    }
}

impl<'m, W: Theory<'m>> PartialEq for ReadAt<'m, W> {
    /// Two are one where their domain values are and the interpreter
    /// knows the same of each.
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.meant.knows_as(&other.meant)
    }
}

impl<'m, W: Theory<'m>> Clone for Meant<'m, W> {
    fn clone(&self) -> Self {
        Meant {
            held: self.held.clone(),
            ty: self.ty,
            declared: self.declared,
            origin: self.origin.clone(),
        }
    }
}

impl<'m, W: Theory<'m>> Meant<'m, W> {
    /// The known `value`, of `ty`.
    pub(super) const fn known(value: Interim, ty: TyId) -> Self {
        Meant {
            held: Repr::Known(value),
            ty,
            declared: None,
            origin: Origin::None,
        }
    }

    /// Records the declaration this value came from.
    pub(super) const fn declared_as(mut self, sym: Sym) -> Self {
        self.declared = Some(sym);
        self
    }

    /// Records the held root and moment this held-thing value reads at.
    pub(super) fn at_store(mut self, root: Root, moment: Moment) -> Self {
        self.origin = Origin::Store(root, moment);
        self
    }

    /// Records the enum value and type this `NAME` value was coerced from.
    pub(super) fn of_enum(mut self, origin: Rc<(Meant<'m, W>, TyId)>) -> Self {
        self.origin = Origin::Enum(origin);
        self
    }

    /// The domain's answer `value`, of `ty`, as the interpreter reads it: a known
    /// value, the domain's own value, or no value with the reason, which the
    /// interpreter words where the domain says none. It is the one wrapping of
    /// a domain's value.
    pub(super) fn answer(value: W::Value, ty: TyId, w: &W) -> Meaning<'m, W> {
        match w.answered(&value) {
            Readout::Known(known) => Ok(Meant::known(Interim::from(known), ty)),
            Readout::Without(why) => Err(Why::from(why)),
            Readout::Unread => Err(Why::from(NoValue::Unread(ty))),
            Readout::Own => Ok(Meant {
                held: Repr::Value(value),
                ty,
                declared: None,
                origin: Origin::None,
            }),
        }
    }

    /// The domain's answer `truth`, of the truth type `ty`, as the interpreter reads
    /// it. It is the one wrapping of a domain's truth.
    pub(super) fn answer_truth(truth: W::Truth, ty: TyId, w: &W) -> Meaning<'m, W> {
        match w.answered_truth(&truth) {
            Readout::Known(holds) => Ok(Meant::known(Interim::from(EvalValue::Truth(holds)), ty)),
            Readout::Without(why) => Err(Why::from(why)),
            Readout::Unread => Err(Why::from(NoValue::Unread(ty))),
            Readout::Own => Ok(Meant {
                held: Repr::Truth(truth),
                ty,
                declared: None,
                origin: Origin::None,
            }),
        }
    }

    /// It, where it is the domain's own value, as made of `parts` at `arm`.
    pub(super) fn made_of(self, arm: ArmOf, parts: Vec<ReadAt<'m, W>>) -> Self {
        match self.held {
            Repr::Value(value) => Meant {
                held: Repr::Made(value, Rc::new(Made { arm, parts })),
                ..self
            },
            Repr::Known(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => self,
        }
    }

    /// It, where it is the domain's own value, as a list of `parts`.
    pub(super) fn listed_of(self, parts: Vec<ReadAt<'m, W>>) -> Self {
        match self.held {
            Repr::Value(value) => Meant {
                held: Repr::Listed(value, Rc::from(parts)),
                ..self
            },
            Repr::Known(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => self,
        }
    }

    /// It, where it is the domain's own value, as the value `was` placed in a sum.
    pub(super) fn placed_from(self, was: Self) -> Self {
        match self.held {
            Repr::Value(value) => Meant {
                held: Repr::Placed(value, Rc::new(was)),
                ..self
            },
            Repr::Known(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => self,
        }
    }

    /// It as an already-evaluated binding whose computation cost has been
    /// paid once at its binding site (call argument or `match` subject).
    pub(super) fn bound_in(self, w: &mut W) -> Self {
        if !w.tracks_value_cost() {
            return self;
        }
        let held = match self.held {
            Repr::Known(known) => Repr::Known(known),
            Repr::Value(value) => Repr::Value(w.bound_value(value)),
            Repr::Made(value, made) => {
                let parts = made
                    .parts
                    .iter()
                    .map(|part| ReadAt {
                        value: w.bound_value(part.value.clone()),
                        meant: part.meant.clone().bound_in(w),
                    })
                    .collect();
                Repr::Made(
                    w.bound_value(value),
                    Rc::new(Made {
                        arm: made.arm,
                        parts,
                    }),
                )
            }
            Repr::Listed(value, parts) => {
                let parts = parts
                    .iter()
                    .map(|part| ReadAt {
                        value: w.bound_value(part.value.clone()),
                        meant: part.meant.clone().bound_in(w),
                    })
                    .collect();
                Repr::Listed(w.bound_value(value), parts)
            }
            Repr::Placed(value, was) => {
                let was = Rc::new(was.as_ref().clone().bound_in(w));
                Repr::Placed(w.bound_value(value), was)
            }
            Repr::Truth(truth) => Repr::Truth(w.bound_truth(truth)),
        };
        Meant { held, ..self }
    }

    /// What the interpreter made it of, where it made it of parts it does not know whole.
    pub(super) fn made(&self) -> Option<&Made<'m, W>> {
        match &self.held {
            Repr::Made(_, made) => Some(made),
            Repr::Known(_)
            | Repr::Value(_)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => None,
        }
    }

    /// The value of no sum that it is, where the interpreter placed that in a sum.
    pub(super) fn placed(&self) -> Option<&Self> {
        match &self.held {
            Repr::Placed(_, was) => Some(was),
            Repr::Made(_, made) => match (made.arm, made.parts.as_slice()) {
                (ArmOf::Arm(..), [was]) => Some(&was.meant),
                _ => None,
            },
            Repr::Known(_) | Repr::Value(_) | Repr::Listed(..) | Repr::Truth(_) => None,
        }
    }

    /// The elements the interpreter built this list of, where it made it of elements not all known whole.
    pub(super) fn listed(&self) -> Option<&[ReadAt<'m, W>]> {
        match &self.held {
            Repr::Listed(_, parts) => Some(parts),
            Repr::Known(_)
            | Repr::Value(_)
            | Repr::Made(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => None,
        }
    }

    /// Whether the interpreter knows the same of it as of `other`, past
    /// their domain values: the same value, the same parts it made each
    /// of, or nothing of either.
    pub(super) fn knows_as(&self, other: &Self) -> bool {
        if !self.origin.same_as(&other.origin) {
            return false;
        }
        match (&self.held, &other.held) {
            (Repr::Known(a), Repr::Known(b)) => a == b,
            (Repr::Made(_, a), Repr::Made(_, b)) => a == b,
            (Repr::Listed(_, a), Repr::Listed(_, b)) => a == b,
            (Repr::Placed(_, a), Repr::Placed(_, b)) => a.ty == b.ty && a.knows_as(b),
            (Repr::Value(_) | Repr::Truth(_), Repr::Value(_) | Repr::Truth(_)) => true,
            (
                Repr::Known(_)
                | Repr::Value(_)
                | Repr::Made(..)
                | Repr::Listed(..)
                | Repr::Placed(..)
                | Repr::Truth(_),
                _,
            ) => false,
        }
    }

    /// The value the interpreter knows it is, where every part of it has one.
    pub(super) fn whole(&self) -> Option<&Value> {
        match &self.held {
            Repr::Known(known) => known.whole(),
            Repr::Value(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => None,
        }
    }

    /// The members of a known list or set, none where it is not known whole
    /// or holds no members.
    pub(super) fn known_members(&self) -> Option<Vec<&Value>> {
        self.whole()?.members()
    }

    /// The truth the interpreter knows it to be, none where it knows no value whole.
    ///
    /// # Errors
    /// A value it knows whole is no truth.
    pub(super) fn known_truth(&self) -> Result<Option<bool>, Why> {
        match &self.held {
            Repr::Known(Interim::Whole(Value::Truth(holds))) => Ok(Some(*holds)),
            Repr::Known(_) => Err(Why::Fault(NO_TRUTH)),
            Repr::Value(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => Ok(None),
        }
    }

    /// The value the interpreter knows it is, with any part that has none, where it
    /// knows one.
    pub(super) const fn known_part(&self) -> Option<&Interim> {
        match &self.held {
            Repr::Known(value) => Some(value),
            Repr::Value(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => None,
        }
    }

    /// Whether it is a value of the domain, of which the interpreter knows no part.
    pub(super) const fn is_opaque(&self) -> bool {
        matches!(self.held, Repr::Value(_) | Repr::Placed(..))
    }

    /// It read as a value of `ty`.
    pub(super) fn retyped(self, ty: TyId) -> Self {
        Meant { ty, ..self }
    }

    /// The domain's truth of `self`.
    pub(super) fn into_truth(self, w: &mut W) -> Truthful<'m, W> {
        match self.held {
            Repr::Truth(truth) => Ok(truth),
            Repr::Value(value)
            | Repr::Made(value, _)
            | Repr::Listed(value, _)
            | Repr::Placed(value, _) => Ok(w.as_truth(value)),
            Repr::Known(Interim::Whole(ValueOf::Truth(holds))) => Ok(w.truth_of(holds)),
            Repr::Known(_) => Err(Why::Fault(NO_TRUTH)),
        }
    }

    /// What it is known whole as, where every part of it has a value.
    pub(super) fn known_as(&self) -> Option<KnownAs> {
        let value = self.whole()?.clone().leave().ok()?;
        Some((value, self.ty, self.declared))
    }

    /// The meaning of a value `known` whole.
    pub(super) fn of_known((value, ty, declared): &KnownAs) -> Self {
        Meant {
            declared: *declared,
            ..Meant::known(Interim::from(value.clone()), *ty)
        }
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
        match self {
            LocalBound::Value(value) => LocalBound::Value(value.clone()),
            LocalBound::Place(atom) => LocalBound::Place(atom.clone()),
            LocalBound::Provided(atom, ty, by) => {
                LocalBound::Provided(atom.clone(), *ty, Rc::clone(by))
            }
        }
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
    pub(super) of: AtTypes<Callable>,
    pub(super) args: Vec<ReadAt<'m, W>>,
    pub(super) moments: (Moment, Option<Moment>),
    pub(super) gives: Meant<'m, W>,
    /// What is stated of the calls that its body makes, where that rests on what reaches
    /// them.
    pub(super) stated: std::rc::Rc<[StatedOf<'m, W>]>,
    /// The number of the innermost reach that `stated` was given under: it holds while
    /// that lasts. None where it holds wherever the goal reads it.
    pub(super) under: Option<usize>,
}

/// What the design states of a call that a body makes, whose arguments are of their types
/// by what reaches it.
pub(super) struct StatedOf<'m, W: Theory<'m>> {
    pub(super) holds: W::Truth,
    pub(super) given: Given<'m>,
    /// What reaches the call in the body, the outermost first: none where it rests only on
    /// what the arguments of the body's own call rest on.
    pub(super) reach: Vec<W::Truth>,
    /// Whether it is of a member that a binder in the body binds, and so says nothing
    /// outside that binder.
    pub(super) of_member: bool,
}

/// A body read now, whose call is kept for the next read of it.
pub(super) struct Inlining<'m, W: Theory<'m>> {
    /// How many scopes were open where it was entered.
    pub(super) scopes: usize,
    /// The number of the first truth that may reach a part of it.
    pub(super) entered: usize,
    /// The innermost truth around it that `stated` was given under.
    pub(super) under: Option<usize>,
    /// What is stated of the calls it made so far, where that rests on what reaches them.
    pub(super) stated: Vec<StatedOf<'m, W>>,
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
    /// The types it is made at, as [`Session::gives_at`] says.
    pub(super) gives_at: Option<TyId>,
    /// Which call it is.
    pub(super) site: Site,
}

impl<'m, W: Theory<'m>> MadeAt<'m, W> {
    /// Whether what a read of `read` gave may be what this call gave, by what is called.
    pub(super) fn may_give(&self, read: AtTypes<Callee>) -> bool {
        read.covers(&AtTypes {
            of: self.callee,
            types: self.gives_at,
        })
    }
}

impl<'m, W: Theory<'m>> Clone for MadeAt<'m, W> {
    fn clone(&self) -> Self {
        MadeAt {
            callee: self.callee,
            taken: self.taken.clone(),
            args: self.args.clone(),
            types: self.types.clone(),
            gives_at: self.gives_at,
            site: self.site.clone(),
        }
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
    /// Call sites on the left of an enclosing `∨` whose making rules out this call.
    pub(super) excludes: Vec<Site>,
}

impl<'m, W: Theory<'m>> Clone for NamedCall<'m, W> {
    fn clone(&self) -> Self {
        NamedCall {
            made: self.made.clone(),
            holds: self.holds.clone(),
            moments: self.moments,
            types: self.types.clone(),
            places: self.places.clone(),
            writes: self.writes.clone(),
            touches: self.touches.clone(),
            by_do: self.by_do,
            excludes: self.excludes.clone(),
        }
    }
}

/// A read in `body`, at `at`, of what a call of `callee` with `args` gave:
/// the result of the one of those calls that `of` says, at the same types
/// where what it gives is of one.
pub(super) struct GaveRead<'m, W: Theory<'m>> {
    pub(super) callee: AtTypes<Callee>,
    pub(super) args: Vec<Meant<'m, W>>,
    pub(super) value: Meant<'m, W>,
    pub(super) at: NodeRef,
    pub(super) of: OfCall,
    pub(super) body: Run,
    /// Whether `value` was tied to what each call gave.
    pub(super) is_tied: bool,
}

impl<'m, W: Theory<'m>> Clone for GaveRead<'m, W> {
    fn clone(&self) -> Self {
        GaveRead {
            callee: self.callee,
            args: self.args.clone(),
            value: self.value.clone(),
            at: self.at,
            of: self.of.clone(),
            body: self.body.clone(),
            is_tied: self.is_tied,
        }
    }
}

/// A read at `at` of whether the step makes a call of `callee` with
/// `args`, whose `answer` the domain gave: it holds exactly where some
/// call the step makes has those arguments.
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
        match self {
            StepGiven::Taken(takings) => takings,
            StepGiven::Before | StepGiven::Taking(_) => &[],
        }
    }
}

/// What one scope of the interpretation made: the goal's, or a body's
/// inside a binder or a law, which reads what the scopes around it made.
pub(super) struct Layer<'m, W: Theory<'m>> {
    /// What each atom stands for, by the atom.
    pub(super) atoms: Vec<(Atom, W::Value, TyId)>,
    /// Each value of an atom that was given to be of this type, read at this node.
    pub(super) typed: Vec<(W::Value, TyId, NodeRef)>,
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
    /// The terms of the forms some law has a trigger of.
    pub(super) seen: Vec<Triggered<'m, W>>,
    /// Whether it is a body's inside a binder or a law.
    pub(super) inside: bool,
}

impl<'m, W: Theory<'m>> Layer<'m, W> {
    pub(super) const fn new(inside: bool) -> Self {
        Layer {
            atoms: Vec::new(),
            typed: Vec::new(),
            inlined: Vec::new(),
            applied: Vec::new(),
            made: Vec::new(),
            named: Vec::new(),
            gaves: Vec::new(),
            seen: Vec::new(),
            inside,
        }
    }

    /// Leaves out each call recorded past the first `made` calls made and
    /// the first `named` calls named.
    pub(super) fn forget_calls(&mut self, (made, named): (usize, usize)) {
        self.made.truncate(made);
        self.named.truncate(named);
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

/// A value of an interface the domain made of a provider's: the value made, the
/// provider's, of the provider's type, and the provisions it is read through.
pub(super) struct Provider<'m, W: World<'m>> {
    pub(super) made: W::Value,
    pub(super) value: Meant<'m, W>,
    pub(super) through: Provisions,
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
    /// Whether each refinement read is one a type asks of a text.
    pub(super) of_text: HashMap<RefineId, bool>,
    /// The sort of each type, by what its type parameters stand for. A
    /// data sort is kept before its parts are folded.
    pub(super) sorts: HashMap<super::sorts::SortKey, Result<W::Sort, Why>>,
    /// Each data family made, once, with the failure of its first part
    /// whose sort failed or the domain's refusal where one did.
    pub(super) families: Vec<(super::sorts::FamilyOf, FamilyMemo<'m, W>)>,
    /// The same of each family of one type alone.
    pub(super) alone: Vec<(super::sorts::SortKey, FamilyMemo<'m, W>)>,
    /// Whether each record and enum read at arguments has a part of another form there.
    pub(super) folds: HashMap<TyId, bool>,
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
    /// interpretation computed it, with the bodies of binders and of calls
    /// that one's own terms read.
    pub(super) charged: BTreeMap<Kept, usize>,
    /// The values declared of each record a goal ranged over or read the
    /// declared fields of, each with its value or why it has none.
    pub(super) records: HashMap<RecordId, Rc<[DeclaredOf]>>,
    /// The family of functions of each callable called, asked once.
    pub(super) callees: Vec<(super::handles::CallingOf, W::Callee)>,
    /// Each function of the domain made.
    pub(super) funcs: Vec<MadeFunc<'m, W>>,
    /// Each value of an interface made of a provider's, where one of its definitions leads
    /// to one that comes back to itself.
    pub(super) providers: Vec<Provider<'m, W>>,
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
        Memo {
            shapes: HashMap::new(),
            of_text: HashMap::new(),
            sorts: HashMap::new(),
            families: Vec::new(),
            alone: Vec::new(),
            folds: HashMap::new(),
            opaque: Vec::new(),
            finite: Vec::new(),
            fresh: HashMap::new(),
            consts: HashMap::new(),
            declared: HashMap::new(),
            charged: BTreeMap::new(),
            records: HashMap::new(),
            callees: Vec::new(),
            funcs: Vec::new(),
            providers: Vec::new(),
            applied: HashSet::new(),
            met: HashSet::new(),
            laws: HashSet::new(),
            defines: Vec::new(),
            called: HashMap::new(),
        }
    }
}

/// The bodies of binders and of calls a goal may still read, which
/// [`fair_value::Bound::WORK`] bounds, and the picks it has read.
pub(super) struct Work {
    left: usize,
    /// The picks read, each by its place in the interpretation's store.
    picked: HashSet<*const Picks>,
}

impl Work {
    /// A goal's whole budget.
    fn whole() -> Work {
        Work {
            left: fair_value::Bound::WORK,
            picked: HashSet::new(),
        }
    }

    /// Takes the reads of `bodies` bodies: false, with none left, where the
    /// goal has fewer.
    pub(super) fn take(&mut self, bodies: usize) -> bool {
        let left = self.left.checked_sub(bodies);
        self.left = left.unwrap_or(0);
        left.is_some()
    }

    /// The bodies the goal has read.
    pub(super) const fn spent(&self) -> usize {
        fair_value::Bound::WORK - self.left
    }

    /// The reads that making `picks` takes, where the goal has not read
    /// them yet, so a goal is charged them whichever goal made them.
    pub(super) fn owed(&mut self, picks: &Arc<Picks>) -> usize {
        if self.picked.insert(Arc::as_ptr(picks)) {
            picks.reads()
        } else {
            0
        }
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

/// The definitions of the design a goal's calls are read by, where not by each.
/// A call of any other gives any value, of its type where the goal may rest on that.
#[derive(Clone, Debug)]
pub enum Bodies<'m> {
    /// By the body of this alone.
    Of(Declared<'m, kind::CallableDecl>),
    /// By each but those these rules stand under. What a rule says of a call of
    /// the one it stands under is given in place of the body.
    But(Rc<[Declared<'m, kind::Rule>]>),
    /// As [`Bodies::But`], with nothing else known of a call these rules speak of:
    /// what a rule under a function says of every value of a type is asked of one,
    /// which may be any, as it is of the function's inputs, and a call is computed or
    /// kept apart from its body only where one of these rules needs it to be.
    Named(Rc<[Declared<'m, kind::Rule>]>),
    /// As [`Bodies::Named`], with what a type asks of a value read by the bodies it
    /// calls too, where the others leave it as it is named.
    NamedInTypes(Rc<[Declared<'m, kind::Rule>]>),
}

/// Whether a session gives calls what their contracts state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Contracts {
    Given,
    LeftOut,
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
        &self.session
    }
}

impl<'m, W: World<'m>, Over: Standing<'m>> std::ops::DerefMut for Interpreting<'m, W, Over> {
    fn deref_mut(&mut self) -> &mut Session<'m, W> {
        &mut self.session
    }
}

/// Which `may` start rules of a lifespan end are active in the current pass.
#[derive(Clone, Copy)]
pub(super) enum EndMay {
    /// Normal lifespan-end handling: collect all `allows` as `may` rules.
    Normal,
    /// Reach probe running only `says` (no `may` start rules).
    None,
    /// Reach probe assuming `says` together with `allows[nth]`.
    Only(usize),
}

/// One goal's interpretation over the domain `W`, wherever it stands: what
/// interprets a term is compiled once for each domain, and not again for
/// each thing a session is opened over.
pub struct Session<'m, W: World<'m>> {
    /// The interpretation it is opened in: its natives, deliverables and
    /// law table.
    pub(crate) within: &'m Interpreted,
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
    /// The most frames that were open where it asked whether more may be.
    pub(super) deepest: usize,
    /// The goal's own scope, always open.
    pub(super) outer: Layer<'m, W>,
    /// The scopes a binder or a law opened inside it, the outermost first.
    pub(super) inner: Vec<Layer<'m, W>>,
    pub(super) memo: Memo<'m, W>,
    /// The bodies of binders and of calls the goal may still read.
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
    /// Each body read now whose call is kept for the next read of it, the innermost
    /// last.
    pub(super) inlining: Vec<Inlining<'m, W>>,
    /// How far the step is given to the domain.
    pub(super) given: StepGiven<'m, W>,
    /// Each call of the `do` list of a call a rule names, in the order read.
    pub(super) turns: Vec<Turn<W::Truth>>,
    /// The rules of the call whose question is read, which say what it leaves.
    pub(super) telling: Option<Telling<'m, W>>,
    /// Each place that something of this step states or leaves open at a moment.
    pub(super) stated_places: Vec<StatedPlace<W::Truth>>,
    /// Static fact per moment: places that some rule ending at that moment states in some state.
    pub(super) moment_stated: HashMap<Moment, Reach>,
    /// `(moment, root)` pairs for which no stay sentence may be given.
    pub(super) no_stay: HashSet<(Moment, Root)>,
    /// Moments for which no stay sentence may be given for any root.
    pub(super) no_stay_all: HashSet<Moment>,
    /// Whether a `may` rule is currently being read to collect stated places, with its call depth.
    pub(super) in_may: Option<usize>,
    /// Which `may` start rules of a lifespan end are active in this pass.
    pub(super) end_may: EndMay,
    /// Atoms whose stay sentence has already been emitted (one per place and moment).
    pub(super) emitted_stays: HashSet<Atom>,
    /// Stay sentences assumed so far, checked by readback.
    pub(super) stays: Vec<W::Truth>,
    /// Each two calls that the rules of one body name, whose order is said by
    /// no `do` list and changes what the body leaves.
    pub(super) unordered: Vec<Unordered<'m, W>>,
    /// How many reads of what a call of the step gave were read.
    pub(super) gave_reads: usize,
    /// Each rule read so far of a call that a rule names, with where that call is made.
    pub(super) named_rules: Vec<(Called<'m, W>, W::Truth)>,
    /// The truths under which the part read now is reached, as evaluation
    /// reaches it: each case's test, each `when`, and each side of a join
    /// that leaves the other unsettled. A call is made only where reached. Each
    /// has the number it was entered as.
    pub(super) reach: Vec<(usize, super::truths::Reach<W::Truth>)>,
    /// How many of them the goal entered so far.
    pub(super) reaches: usize,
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
    /// What each call of what is known by its contract alone is held to, by
    /// what is called.
    pub(super) pins: Vec<(AtTypes<ReadBy>, Pin)>,
    /// The place of the one thing asked, of those the refinement of the goal says.
    pub(super) alone: Option<usize>,
    /// The rules that bodies and contracts show, so that one the goal is not
    /// given is no doubt.
    pub(super) shown: Vec<RuleId>,
    /// What the question was told of the functions whose promises may keep it from an
    /// answer, once it was given its laws.
    pub(super) told: Told,
    /// Which definitions of the design its calls are read by: each where it is
    /// none.
    bodies: Option<Bodies<'m>>,
    /// Whether calls are given what contracts state.
    pub(super) contracts: Contracts,
    /// The functions and definitions whose contracts the goal may not rest on.
    pub(super) unsaid: BTreeSet<Sym>,
    /// What it is given of calls that lie any distance apart.
    pub(super) courses: Vec<Course>,
    /// What the goal shows, where another goal may rest on that.
    pub(super) shows: Option<GoalOf>,
    /// Who asks the goal, which decides which rules of other folders it may see.
    pub(super) asker: Asker,
    /// Each op of an interface whose promise a call was not given, as the goal may not
    /// rest on it: the promise may rule out the value the call has.
    pub(super) held_back: BTreeSet<OpId>,
    /// Whether what is promised of each op asked for rests on none of the answers the
    /// goal asks.
    promised_apart: RefCell<BTreeMap<OpId, bool>>,
    /// What the contracts of the calls `pins` holds state, where the
    /// session gathers them in place of giving them.
    pub(super) diverted: Option<Vec<W::Truth>>,
    /// The case it reads the goal's inputs and its endless types at, where
    /// the goal is asked of one.
    pub(super) case: Option<Case<'m>>,
    /// Call sites on the left of an enclosing `∨` that rule out calls on its right.
    pub(super) excluded_sites: Vec<Site>,
    /// The step's plan, where it stands across a step.
    plan: Option<Rc<StepPlan<'m>>>,
}

/// Who asks a goal, deciding which rules of other folders it may see.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Asker {
    /// A goal of this folder: sees its own rules, `pub` rules of other folders,
    /// rules under exported declarations, and std's rules.
    Folder(ModuleId),
    /// An evaluation (which takes no laws), or std asking of itself.
    Everything,
}

impl Asker {
    /// The folder `sym` is declared in.
    #[must_use]
    pub fn of(model: &Modelled, sym: impl Into<Sym>) -> Asker {
        let symbols = model.signed().names().symbols();
        ModuleId::of(symbols.module_of(sym)).map_or(Asker::Everything, Asker::Folder)
    }

    /// The folder `file` belongs to.
    #[must_use]
    pub fn of_file(model: &Modelled, file: FileId) -> Asker {
        model
            .signed()
            .names()
            .module_of_file(file)
            .map_or(Asker::Everything, Asker::Folder)
    }

    /// Whether this asker sees `sym`: in `Folder(m)`, `symbols.seen_from(sym, m.symbol())`;
    /// in `Everything`, every symbol.
    #[must_use]
    pub fn sees(self, symbols: &Symbols, sym: Sym) -> bool {
        match self {
            Asker::Folder(module) => symbols.seen_from(sym, module.symbol()),
            Asker::Everything => true,
        }
    }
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
        asker: Asker,
        over: impl FnOnce(&'m Modelled) -> Over,
    ) -> Result<Self, OtherModel> {
        if handle_model.is_some_and(|model| !within.owns(model)) {
            return Err(OtherModel);
        }
        Ok(Self::open_checked(
            within,
            instance,
            laws,
            asker,
            over(within.model()),
        ))
    }

    /// The session in `within` over `over`, once any handle has been checked.
    fn open_checked(
        within: &'m Interpreted,
        instance: Place,
        laws: Option<Trusted>,
        asker: Asker,
        over: Over,
    ) -> Self {
        let session = Session {
            within,
            model: within.model(),
            trusted: laws,
            long_ranges: LongRanges::ByEnds,
            env: Env::new(Opening::root(instance)),
            beneath: 0,
            deepest: 0,
            outer: Layer::new(false),
            inner: Vec::new(),
            memo: Memo::new(),
            work: Work::whole(),
            inducting: None,
            uses_induction: false,
            refining: Vec::new(),
            parting: Vec::new(),
            widening: Vec::new(),
            unfolding_recursive: Vec::new(),
            call_reads: 0,
            inlining: Vec::new(),
            given: StepGiven::Before,
            turns: Vec::new(),
            telling: None,
            stated_places: Vec::new(),
            moment_stated: HashMap::new(),
            no_stay: HashSet::new(),
            no_stay_all: HashSet::new(),
            in_may: None,
            end_may: EndMay::Normal,
            emitted_stays: HashSet::new(),
            stays: Vec::new(),
            unordered: Vec::new(),
            gave_reads: 0,
            named_rules: Vec::new(),
            reach: Vec::new(),
            reaches: 0,
            pending_held: Vec::new(),
            pending_replaced: false,
            recording: false,
            touched: Vec::new(),
            witnesses: Vec::new(),
            pins: Vec::new(),
            alone: None,
            shown: Vec::new(),
            told: Told::default(),
            bodies: None,
            contracts: Contracts::Given,
            unsaid: BTreeSet::new(),
            courses: Vec::new(),
            shows: None,
            asker,
            held_back: BTreeSet::new(),
            promised_apart: RefCell::new(BTreeMap::new()),
            diverted: None,
            case: None,
            excluded_sites: Vec::new(),
            plan: over.plan(),
        };
        Interpreting { session, over }
    }

    /// This session, which reads each input of the goal and each endless
    /// type at `case`, where there is one.
    #[must_use]
    pub(crate) fn at_case(mut self, case: Option<Case<'m>>) -> Self {
        self.session.case = case;
        self
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Whether it is over a step or a state of a run a case takes.
    pub(super) fn in_run(&self) -> bool {
        self.case.as_ref().and_then(Case::event).is_some()
    }

    /// Notes for the case that evaluation reads inside each of `operands`
    /// that is a known text or number.
    pub(super) fn reads_into<const N: usize>(&self, operands: [&Meant<'m, W>; N]) {
        let Some(case) = &self.case else {
            return;
        };
        for operand in operands {
            if let Some(value @ (ValueOf::Num(_) | ValueOf::Text(_))) = operand.whole()
                && let Ok(value) = value.clone().leave()
            {
                case.read_into([&value]);
            }
        }
    }

    /// Notes for the case that what evaluation reads holds `value`, written out.
    pub(super) fn wrote(&self, value: &Value) {
        if let Some(case) = &self.case
            && let Ok(value) = value.clone().leave()
        {
            case.wrote(&value);
        }
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W> {
    /// A session over the design `within` interprets, resting on the laws
    /// `laws` names, for a goal asked by `asker`.
    #[must_use]
    pub fn over(within: &'m Interpreted, asker: Asker, laws: Trusted) -> Interpreting<'m, W> {
        Self::open_checked(within, Place::doer(), Some(laws), asker, OverDesign(()))
    }

    /// The same, for what a type asks of a value given in `given`: the names
    /// there read the instance of its machine.
    #[must_use]
    pub fn where_given(
        within: &'m Interpreted,
        given: &GivenIn<'m>,
        asker: Asker,
        laws: Trusted,
    ) -> Interpreting<'m, W> {
        Self::open_checked(within, given.instance(), Some(laws), asker, OverDesign(()))
    }

    /// A session over the design that gives no law: an evaluation's.
    pub(crate) fn evaluating(within: &'m Interpreted) -> Interpreting<'m, W> {
        Self::open_checked(
            within,
            Place::doer(),
            None,
            Asker::Everything,
            OverDesign(()),
        )
    }

    /// The same, over the instance `instance`.
    pub(crate) fn evaluating_over(within: &'m Interpreted, instance: Place) -> Self {
        Self::open_checked(within, instance, None, Asker::Everything, OverDesign(()))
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
        let machine_ref = machine.machine();
        let asker = Asker::Folder(machine_ref.declared().module().id());
        Self::open(
            within,
            Some(machine_ref.model()),
            machine_ref.doer(),
            Some(laws),
            asker,
            |_| OverMachine(machine),
        )
    }
}

impl<'m, W: World<'m>, H: Stepping<'m>> Interpreting<'m, W, Across<'m, H>> {
    /// A session across the step `of` is asked of, in the design `within`
    /// interprets, resting on the laws `laws` names.
    ///
    /// # Errors
    /// [`OtherModel`] where `of` is of another model than `within` interprets.
    pub fn across(within: &'m Interpreted, of: H, laws: Trusted) -> Result<Self, OtherModel> {
        let step = Stepping::step(&of);
        let asker = Asker::Folder(Stepping::module(&of).id());
        Self::open(
            within,
            Some(step.machine().model()),
            step.machine().doer(),
            Some(laws),
            asker,
            |model| {
                let plan = Rc::new(StepPlan::of(model, step));
                Across { of, plan }
            },
        )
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
        if !within.owns(answer.owner()) {
            return Err(OtherModel);
        }
        let Some(call) = within.model().lone_call(answer.id()) else {
            return Ok(None);
        };
        let asker = Asker::Folder(answer.module().id());
        Self::across_lone(within, (call, of), asker, laws).map(Some)
    }

    /// A session across `step`, which no machine takes, that `of` is asked of.
    ///
    /// # Errors
    /// [`OtherModel`] where `step` is of another model than `within` interprets.
    pub fn across_lone(
        within: &'m Interpreted,
        (step, of): (Lone<'m>, H),
        asker: Asker,
        laws: Trusted,
    ) -> Result<Self, OtherModel> {
        let handle_model = Some(step.model());
        Self::open(
            within,
            handle_model,
            Place::doer(),
            Some(laws),
            asker,
            |model| {
                let plan = Rc::new(StepPlan::of_lone(model, step));
                Across { of, plan }
            },
        )
    }

    /// A session across `step`, an end step of a lifespan, that `of` is asked of.
    /// When `ask_stated` is true, places stated by start-outcome rules (`:=` / `:∈`)
    /// are excluded from `sets` so their type refinements are asked rather than assumed.
    ///
    /// # Errors
    /// [`OtherModel`] where `step` is of another model than `within` interprets.
    pub fn across_end(
        within: &'m Interpreted,
        (step, of): (fair_sema::model::lifespan::EndStep<'m>, H),
        ask_stated: bool,
        asker: Asker,
        laws: Trusted,
    ) -> Result<Self, OtherModel> {
        let handle_model = Some(step.model());
        let instance = step
            .cut_machine()
            .map_or_else(Place::doer, |machine| machine.doer());
        Self::open(within, handle_model, instance, Some(laws), asker, |model| {
            let sets = if ask_stated {
                let stated = step.stated();
                if stated
                    .places()
                    .is_some_and(std::collections::BTreeSet::is_empty)
                {
                    step.starts().clone()
                } else {
                    let left: std::collections::BTreeSet<Place> = step
                        .starts()
                        .places()
                        .into_iter()
                        .flatten()
                        .filter(|place| !stated.touches(|one| one.holds(place)))
                        .cloned()
                        .collect();
                    fair_sema::model::place::Reach::from_iter(left)
                }
            } else {
                let mut sets = step.starts().clone();
                sets.join(fair_sema::model::place::Reach::from_iter(
                    step.kept_collections().iter().map(|col| col.place.clone()),
                ));
                sets
            };
            let plan = Rc::new(StepPlan::of_end(model, step, sets));
            Across { of, plan }
        })
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, Across<'m, Settle<'m>>> {
    /// A session across a settled chain of steps for a `◇ P` rule: a root step
    /// followed by receiver steps for each item sent, in order.
    ///
    /// # Errors
    /// [`OtherModel`] where `settle`'s rule is of another model than `within` interprets.
    pub fn across_settle(
        within: &'m Interpreted,
        settle: Settle<'m>,
        laws: Trusted,
    ) -> Result<Self, OtherModel> {
        let handle_model = Some(settle.rule.owner());
        let asker = Asker::Folder(settle.rule.module().id());
        let instance = settle.root.doer();
        Self::open(within, handle_model, instance, Some(laws), asker, |model| {
            let plan = Rc::new(StepPlan::of_settle(model, &settle));
            Across { of: settle, plan }
        })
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
        let root = self.env.root().instance.place.clone();
        let mut alike =
            Interpreting::open_checked(self.within, root, None, self.asker, self.over.clone())
                .of_a_goal()
                .at_case(self.case.clone());
        alike.read_by(self.bodies.as_ref());
        alike
    }

    /// The session, as the evaluation of a goal or of a model of one.
    pub(crate) fn of_a_goal(mut self) -> Self {
        self.session.long_ranges = LongRanges::ByInts;
        self
    }

    /// What evaluation computes with the values `model` gives, read over
    /// this interpretation.
    pub fn readback<'r>(
        &'r self,
        model: &'r mut dyn FoundModel<'m, W>,
    ) -> ReadBack<'r, 'm, W, Over> {
        ReadBack::over(self, model)
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// How many frames are open, its own and those beneath it, which
    /// [`crate::eval::FRAMES`] bounds.
    pub(super) fn depth(&self) -> usize {
        self.env.depth().saturating_add(self.beneath)
    }

    /// Whether more frames are open than a goal may open.
    pub(super) fn is_past_frames(&mut self) -> bool {
        let depth = self.depth();
        self.deepest = self.deepest.max(depth);
        depth > FRAMES
    }

    /// Drops what the goal's frames bound and what its scopes made, gives
    /// the next goal a whole budget of work, and keeps what the session
    /// holds for the whole goal: an evaluation asks one goal after another
    /// of one session.
    pub(crate) fn clear_goal(&mut self) {
        self.env = Env::new(self.env.root().clone());
        self.outer = Layer::new(false);
        self.inner.clear();
        self.work = Work::whole();
        self.inducting = None;
        self.uses_induction = false;
        self.recording = false;
        self.touched.clear();
        self.witnesses.clear();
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
        self.env.push(head, binds);
        let out = with(self);
        self.env.pop();
        out
    }

    /// What `with` gives with the frame on top headed `head`, its own head
    /// back once `with` returns.
    pub(super) fn reheaded<R>(
        &mut self,
        head: Opening<'m, W>,
        with: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let was = self.env.swap_head(head);
        let out = with(self);
        self.env.swap_head(was);
        out
    }

    /// What `with` gives with `binds` bound in the frame on top, and what
    /// it binds there too, until it returns.
    pub(super) fn scoped<R>(
        &mut self,
        binds: impl IntoIterator<Item = (LocalRef<'m>, LocalBound<'m, W>)>,
        with: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let mark = self.env.mark_top();
        self.env.bind_top(binds);
        let out = with(self);
        self.env.back_to(mark);
        out
    }

    /// What `with` gives, where what it binds through the [`Binds`] it is
    /// handed, and what it binds in the frame on top, stays bound only
    /// where it succeeds.
    pub(super) fn tried<R, E>(
        &mut self,
        with: impl FnOnce(&mut Self, &mut Binds<LocalRef<'m>, LocalBound<'m, W>>) -> Result<R, E>,
    ) -> Result<R, E> {
        let mark = self.env.mark_top();
        let mut binds = Binds::none();
        let out = with(self, &mut binds);
        if out.is_ok() {
            self.env.bind_top(binds.into_binds());
        } else {
            self.env.back_to(mark);
        }
        out
    }

    /// Binds `local`, which a search ended unbound at the frame `owner`,
    /// to `value` there, for as long as that frame is open.
    pub(super) fn own(&mut self, owner: Owner, local: LocalRef<'m>, value: LocalBound<'m, W>) {
        self.env.own_at(owner, local, value);
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Gives the domain each law the goal may rest on that it was not
    /// given, and ties what each call of the step gave to the call: done
    /// before each question the domain asks.
    pub fn give_laws(&mut self, w: &mut W) {
        self.give_stays(w);
        self.told = w.told();
        self.tie_gaves(w);
        self.laws_given(w);
    }

    /// Gives the domain each law of std a goal may be given, whatever was
    /// read.
    pub fn give_std_laws(&mut self, w: &mut W) {
        self.std_laws_given(w);
    }

    /// Whether the interpretation made a call of the step, whose rules may
    /// leave a value it writes open.
    #[must_use]
    pub fn makes_calls(&self) -> bool {
        self.layers().any(|layer| !layer.made.is_empty())
    }

    /// Whether the active scopes of the interpretation read `entity`.
    #[must_use]
    pub fn has_entity(&self, entity: &Entity<'m>) -> bool {
        self.has_atom(entity.atom())
    }

    /// Whether the goal assumed an inductive hypothesis at a recursive call.
    #[must_use]
    pub const fn uses_induction(&self) -> bool {
        self.uses_induction
    }

    /// The scopes open, the goal's own first.
    pub(super) fn layers(&self) -> impl DoubleEndedIterator<Item = &Layer<'m, W>> {
        std::iter::once(&self.outer).chain(&self.inner)
    }

    /// The scopes open, the goal's own first, to write to.
    pub(super) fn layers_mut(&mut self) -> impl Iterator<Item = &mut Layer<'m, W>> {
        std::iter::once(&mut self.outer).chain(&mut self.inner)
    }

    /// The scope the interpretation is in.
    pub(super) fn innermost(&self) -> &Layer<'m, W> {
        self.inner.last().unwrap_or(&self.outer)
    }

    /// The scope the interpretation is in, to write to.
    pub(super) fn innermost_mut(&mut self) -> &mut Layer<'m, W> {
        self.inner.last_mut().unwrap_or(&mut self.outer)
    }

    /// Why a term has no meaning, as a domain is handed it.
    pub(super) const fn unmeant(&self, why: Why) -> Unmeant<'m> {
        Unmeant::new(why, self.model)
    }

    /// Gives the domain `holds`, for `from`: a truth that has no meaning
    /// is a doubt of the goal, which the domain is handed failed.
    pub(super) fn assume(&mut self, holds: Truthful<'m, W>, from: Given<'m>, w: &mut W) {
        let holds = self.truth_or_failed(holds, w);
        let pinned = (from.stated_of()).is_some_and(|of| self.is_held(of));
        if pinned && let Some(diverted) = &mut self.diverted {
            diverted.push(w.where_taken(holds));
            return;
        }
        w.assume(holds, from);
    }

    /// The domain's truth of `truth`, or a failed truth for why there is none.
    pub(super) fn truth_or_failed(&mut self, truth: Truthful<'m, W>, w: &mut W) -> W::Truth {
        match truth {
            Ok(truth) => truth,
            Err(why) => {
                let sort = w.truth_sort();
                let failed = w.failed(self.unmeant(why), &sort);
                w.as_truth(failed)
            }
        }
    }

    /// The domain's value of `meant`, of `ty`, or a failed value for why
    /// there is none.
    pub(super) fn value_or_failed(
        &mut self,
        meant: Meaning<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> W::Value {
        match meant.and_then(|meant| self.value(meant, w)) {
            Ok(value) => value,
            Err(why) => {
                let sort = match self.sort_of(ty, w) {
                    Ok(sort) => sort,
                    Err(why) => w.failed_sort(self.unmeant(why)),
                };
                w.failed(self.unmeant(why), &sort)
            }
        }
    }

    /// The domain's value of `meant`: a known value written through the
    /// domain's leaf constructors, a truth read as a value.
    pub(super) fn value(&mut self, meant: Meant<'m, W>, w: &mut W) -> Result<W::Value, Why> {
        match meant.held {
            Repr::Value(value)
            | Repr::Made(value, _)
            | Repr::Listed(value, _)
            | Repr::Placed(value, _) => Ok(value),
            Repr::Truth(truth) => Ok(w.as_value(truth)),
            Repr::Known(value) => {
                // A template with a hole, or a part with no value, is no
                // value a domain is handed.
                let whole = value.into_whole().and_then(Value::leave)?;
                self.write(&whole, meant.ty, w)
            }
        }
    }

    /// The type of truths, which a test's meaning is of.
    pub(super) fn truth_ty(&self) -> Result<TyId, Why> {
        (self.model.signed().types().truth_ty()).ok_or(Why::Fault(CheckerFault::UnboundEnv))
    }

    /// Whether the laws the goal rests on are std's alone: none where it
    /// rests on none, as an evaluation does, which gives no law.
    pub(super) fn std_only(&self) -> Option<bool> {
        (self.trusted).map(|trusted| matches!(trusted, Trusted::Std | Trusted::Interfaces))
    }

    /// The header of the frame on top.
    pub(super) fn head(&self) -> &Opening<'m, W> {
        self.env.head()
    }

    /// The moment a read reads, and the one a primed read reads.
    pub(super) fn moments(&self) -> (Moment, Option<Moment>) {
        let head = self.env.head();
        (head.now, head.next)
    }

    /// Whether the interpretation is inside the body of a binder or a law.
    pub(super) fn inside(&self) -> bool {
        self.innermost().inside
    }

    /// Whether the interpretation is inside the body of a law.
    pub(super) fn in_law(&self) -> bool {
        self.env.heads().any(|head| head.opens == Opens::Law)
    }

    /// The step's plan, where the session is across a step.
    pub(super) fn plan(&self) -> Option<Rc<StepPlan<'m>>> {
        self.plan.clone()
    }

    /// The type of the instance the machine runs over, where the session
    /// stands across a step.
    pub(super) fn instance_ty(&self) -> Option<TyId> {
        self.plan().and_then(|plan| plan.machine()?.instance_ty())
    }

    /// What `local` stands for in the frames that reach it, or, where the
    /// search ends at a frame, how it opens and that frame where it is the
    /// goal's own scope's.
    pub(super) fn stands(
        &self,
        local: LocalRef<'m>,
    ) -> Result<LocalBound<'m, W>, (Opens, Option<Owner>)> {
        match self.env.find(local) {
            Lookup::Bound(stands) => Ok(stands.clone()),
            Lookup::Stopped(head, owner) => Err((head.opens, (!self.inside()).then_some(owner))),
            Lookup::Out => Err((Opens::Goal, None)),
        }
    }

    /// What `with` gives in a frame of a body other than the goal's, with
    /// `bound` bound.
    pub(super) fn callee<T>(
        &mut self,
        bound: BoundLocals<'m, W>,
        with: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let head = self.env.head().under(Opens::Callee);
        self.framed(head, bound, with)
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
        let head = self.head_of_call((of, t), gives);
        self.framed(head, bound, with)
    }

    /// What `with` gives in a frame of a rule that says something of the call `t`, as
    /// [`Self::call_frame`] opens one of a body. The rule says nothing of a call that
    /// gives a type parameter a type that shares a value with one its own are told apart from.
    pub(super) fn said_frame<T>(
        &mut self,
        (of, t): (Generic, TermRef<'_>),
        gives: Option<ReadBy>,
        bound: BoundLocals<'m, W>,
        with: impl FnOnce(&mut Self) -> Result<T, Why>,
    ) -> Result<T, Why> {
        self.is_stated_of(of, t)?;
        let mut head = self.head_of_call((of, t), gives);
        head.mentions = true;
        self.framed(head, bound, with)
    }

    /// That what is stated of `of` is so of the call `t`, as [`Self::is_stated_at`] says of
    /// the types it gives.
    pub(super) fn is_stated_of(&self, of: Generic, t: TermRef<'_>) -> Result<(), Why> {
        self.is_stated_at(of, &self.types_of_call(of, t))
    }

    /// That what is stated of `of` is so where its type parameters are `types`.
    ///
    /// # Errors
    /// The type parameter by which it may be false.
    pub(super) fn is_stated_at(&self, of: Generic, types: &TypesAre<'m, W>) -> Result<(), Why> {
        let unshown = self.model.unshown(of, types_given(types));
        unshown.map_or(Ok(()), |shared| Err(Why::Shares(shared)))
    }

    /// What shows that the arguments of the call `t` are of their types: what shows it of the
    /// values the frame binds, the goals of the text that writes `t`, and each truth inside
    /// the frame where an argument rests on what holds there.
    pub(super) fn rests_of(&self, t: TermRef<'_>) -> Rests {
        let inside = match t.form() {
            Form::Call(_, _, args) => args.iter().any(|arg| arg.rests_on_facts()),
            _ => t.rests_on_facts(),
        };
        let mut rests = self.rests_here(inside);
        rests.is_unshown |= !self.takes_passed_in(t.body().owner()) || !self.is_read_as_shown();
        rests
    }

    /// Whether no type parameter stands here for a type that shares a value with one its own
    /// are told apart from, in the text read now or in one around it that reads it.
    pub(super) fn is_read_as_shown(&self) -> bool {
        (self.env.heads()).all(|head| self.model.unshown_at(types_given(&head.types)).is_none())
    }

    /// What shows that the values the frame binds are of their types, with each truth
    /// `inside` it that reaches the part read now.
    pub(super) fn rests_here(&self, inside: bool) -> Rests {
        let head = self.head();
        let around = self.reach.iter().map(|(nth, _)| *nth);
        let rests =
            |nth: &usize| head.rests.reach.contains(nth) || (inside && *nth >= head.entered);
        Rests {
            reach: around.filter(rests).collect(),
            is_unshown: head.rests.is_unshown,
        }
    }

    fn head_of_call(
        &mut self,
        (of, t): (Generic, TermRef<'_>),
        gives: Option<ReadBy>,
    ) -> Opening<'m, W> {
        let site = self.head().site(t.at());
        let rests = (self.rests_of(t), self.reaches);
        let head = self.env.head().under(Opens::Callee);
        let mut head = head.of_call(site).resting(rests);
        head.gives = gives;
        head.types = self.types_of_call(of, t);
        head
    }

    /// What each type parameter of `of` stands for at the call `t` of it.
    pub(super) fn types_read_at(&self, of: ReadBy, t: TermRef<'_>) -> TypesAre<'m, W> {
        let generic = of.callee().generic(self.model.signed().names().symbols());
        let types = generic.map(|generic| self.types_of_call(generic, t));
        types.unwrap_or_default()
    }

    /// What each type parameter that `of` reads stands for at `t`, a call of it or of an op
    /// that it answers.
    fn types_of_call(&self, of: Generic, t: TermRef<'_>) -> TypesAre<'m, W> {
        if let Generic::Answer(answer) = of
            && let Some(at) = self.provider_of(answer)
        {
            return self.types_provided(answer, at);
        }
        match t.form() {
            Form::Call(callee, ..) => self.call_types(callee, t),
            _ => self.type_args(of, t),
        }
    }

    /// The type of the value that the call read here is on, where it is a call of the op
    /// that `answer` answers. Its term says the interface's type alone.
    pub(super) fn provider_of(&self, answer: AnswerId) -> Option<TyId> {
        let answers = self.head().answers.filter(|(one, _)| *one == answer);
        answers.map(|(_, at)| at)
    }

    /// Whether the goal may rest here on what `of` promises of the value it gives.
    /// Where a goal of the design has to show that, the type of what a body gives counts as
    /// [`Self::takes_type_of`] says. What an interface promises, and the type of what turns on
    /// a state, count at the calls a body makes, and at none that a law or a rule only
    /// mentions: what mentions it may be what shows it. An answer stated of a function shows
    /// no promise but one that rests on what is stated of the function, so its goal takes each
    /// other. A law, and a rule another goal names, rest on none of these, but for the
    /// promises of interfaces where they show none.
    pub(super) fn may_rest_on(&self, of: ReadBy) -> bool {
        if self.unsaid.contains(&Sym::from(of)) {
            return false;
        }
        // At a case, what is promised says which values are tried.
        if self.case.is_some() || !self.within.laws().owes(self.model, of) {
            return true;
        }
        if let Some(body) = of.callable()
            && self.within.laws().typed_by_body(body)
        {
            return self.takes_types_of(body.symbol());
        }
        match self.trusted {
            Some(Trusted::Std) => false,
            Some(Trusted::Interfaces) => {
                !matches!(of.callable(), Some(Callable::Fn(_) | Callable::Method(_)))
            }
            _ => {
                !self.head().mentions || matches!(of, ReadBy::Op(op) if self.is_promised_apart(op))
            }
        }
    }

    /// Who asks the goal of this session.
    pub(super) const fn asker(&self) -> Asker {
        self.asker
    }

    /// Whether the goal's asker sees `sym`.
    pub(super) fn sees_sym(&self, sym: Sym) -> bool {
        self.asker.sees(self.model.signed().names().symbols(), sym)
    }

    /// Whether the goal's asker sees `rule`.
    pub(super) fn sees_rule(&self, rule: RuleId) -> bool {
        self.sees_sym(rule.symbol())
    }

    /// Whether the goal may be given a law, which rests on what an interface promises
    /// where `rests_on_a_promise`.
    pub(super) const fn takes_law(&self, rests_on_a_promise: bool) -> bool {
        !rests_on_a_promise || matches!(self.shows, None | Some(GoalOf::Claim(_)))
    }

    /// Whether the goal may take here that what the text of `of` passes to each call, and what
    /// its body gives, is of the type asked there. Any other goal may where the goals of that
    /// text rest on nothing that it shows. A goal of a body may at each call that a body makes
    /// too: what it shows of the value at some inputs rests there on calls that end before that
    /// value is given.
    fn takes_types_of(&self, of: Sym) -> bool {
        let by_body = matches!(self.shows, Some(GoalOf::Types(on) | GoalOf::Promise(on))
            if Callable::of(on).is_some());
        let answered = self.answers_asked().into_iter().map(GoalOf::Claim);
        self.is_made() && by_body && self.model.are_types_by_calls(of)
            || (self.shows.into_iter().chain(answered))
                .all(|goal| self.model.are_types_apart(of, goal))
    }

    /// Whether the goal may take here that what the text of `of` passes to each call is of
    /// the type asked there, as [`Self::takes_types_of`] says. A goal of that text may of what
    /// it reads first.
    fn takes_passed_in(&self, of: Sym) -> bool {
        let is_own = self.shows == Some(GoalOf::Types(of)) && self.is_made();
        // At a case, what is passed is known.
        is_own || self.case.is_some() || self.takes_types_of(of)
    }

    /// Whether what the frame reads is what a body reads, and nothing that a law, a rule or a
    /// type only mentions.
    fn is_made(&self) -> bool {
        !self.head().mentions && self.refining.is_empty()
    }

    /// Whether the goal asks answers stated of functions, and what is promised of `op`
    /// rests on nothing that is stated of those.
    fn is_promised_apart(&self, op: OpId) -> bool {
        let answered = self.answers_asked();
        let rests =
            |of: &Sym| Callable::of(*of).is_none_or(|of| self.model.promise_rests_on(op, of));
        let mut known = self.promised_apart.borrow_mut();
        !answered.is_empty()
            && *known
                .entry(op)
                .or_insert_with(|| !answered.iter().any(rests))
    }

    /// Whether the call `t` of `of` is one that a body of the recursion the goal goes
    /// into makes.
    pub(super) fn is_inductive_at(&self, of: Callable, t: TermRef<'m>) -> bool {
        self.inducting.as_ref().is_some_and(|inducting| {
            let owner = t.body().owner();
            inducting.scc.contains(&of) && inducting.scc.iter().any(|one| one.symbol() == owner)
        })
    }

    /// Whether a call of `callee` is given nothing its contract states: a
    /// frame gives the contract itself, or the session leaves out each one.
    pub(super) fn gives_contract(&self, callee: ReadBy) -> bool {
        self.contracts == Contracts::LeftOut
            || self.unsaid.contains(&Sym::from(callee))
            || self.env.heads().any(|head| head.gives == Some(callee))
            || self.rests_on_what_is_asked(callee)
    }

    /// The functions each call of which the session reads as the answer stated of it.
    pub(super) fn answers_asked(&self) -> BTreeSet<Sym> {
        let stated = self.pins.iter().filter(|(_, pin)| *pin == Pin::Stated);
        stated.map(|(by, _)| by.of.symbol()).collect()
    }

    /// Whether what `callee` promises is what the session asks of a stated answer, or is
    /// shown of a body that reads a function which that is an answer of.
    fn rests_on_what_is_asked(&self, callee: ReadBy) -> bool {
        let answered = self.answers_asked();
        let reads = |callee| self.model.reads_one(callee, &answered);
        !answered.is_empty()
            && (answered.contains(&Sym::from(callee)) || callee.callable().is_some_and(reads))
    }

    /// From now on, what a call with no body gives is any value of its type:
    /// nothing else its contract states is given.
    pub const fn leave_contracts(&mut self) {
        self.contracts = Contracts::LeftOut;
    }

    /// From now on, the goal is given nothing that the contracts of `these` state, and what
    /// they state is no doubt of it.
    pub fn rest_on_none_of(&mut self, these: &[Declared<'m, Any>]) {
        self.unsaid = these.iter().map(Declared::sym).collect();
    }

    /// From now on, a call is read by the bodies `bodies` says, and by each where
    /// it is none.
    pub fn read_by(&mut self, bodies: Option<&Bodies<'m>>) {
        self.bodies = bodies.cloned();
    }

    /// Whether the session was told to leave the bodies of some definitions unread.
    pub(super) const fn leaves_some(&self) -> bool {
        self.bodies.is_some()
    }

    /// Whether the goal is asked with the rules it names, as [`Bodies::Named`] says.
    pub(super) const fn is_by_named(&self) -> bool {
        matches!(
            self.bodies,
            Some(Bodies::Named(_) | Bodies::NamedInTypes(_))
        )
    }

    /// The rules given of a call of `of` in place of its body: none where the
    /// session reads that.
    pub(super) fn in_place_of(&self, of: Callable) -> Option<Vec<RuleId>> {
        match self.bodies.as_ref()? {
            Bodies::Of(definition) => {
                let symbols = self.model.signed().names().symbols();
                let is_read = !symbols.is_design(of.symbol()) || definition.sym() == of.symbol();
                (!is_read).then(Vec::new)
            }
            bodies @ (Bodies::But(rules) | Bodies::Named(rules) | Bodies::NamedInTypes(rules)) => {
                let under = |rule: &&Declared<'m, kind::Rule>| {
                    (rule.callable()).is_some_and(|under| under.sym() == of.symbol())
                };
                let given: Vec<RuleId> = rules.iter().filter(under).map(Declared::id).collect();
                let symbols = self.model.signed().names().symbols();
                let is_of_a_type = !matches!(bodies, Bodies::NamedInTypes(_))
                    && !self.refining.is_empty()
                    && symbols.is_design(of.symbol());
                (!given.is_empty() || is_of_a_type).then_some(given)
            }
        }
    }

    /// The type that the innermost frame which binds the type parameter `param` binds it to,
    /// or the type of its own that it is there.
    fn type_is(&self, param: TypeParamId) -> TyId {
        let is = self.env.heads().find_map(|head| {
            let is = head.types.iter().find(|(one, _)| *one == param);
            is.map(|(_, is)| match is {
                TypeIs::Ty(ty) => Some(*ty),
                TypeIs::Sort(_) => None,
            })
        });
        let own = || self.model.signed().types().own_param(param);
        is.flatten().unwrap_or_else(own)
    }

    /// The sort that the innermost frame which binds the type parameter `param` to one, as a
    /// law does, binds it to: what the type of its own that it is there has.
    pub(super) fn sort_is(&self, param: TypeParamId) -> Option<W::Sort> {
        let mut bound = self.env.heads().flat_map(|head| &head.types);
        bound.find_map(|(one, is)| match is {
            TypeIs::Sort(sort) if *one == param => Some(sort.clone()),
            TypeIs::Sort(_) | TypeIs::Ty(_) => None,
        })
    }

    /// Whether `ty` names a type parameter, which only a use of its
    /// declaration gives a type.
    pub(super) fn generic(&self, ty: TyId) -> bool {
        self.model.signed().types().ty(ty).reads_param()
    }

    /// `ty` with each type parameter that its line reads replaced by what it stands for in the
    /// frames on top. One that is left is a type of its own, so reading the result again gives
    /// the same type in every frame.
    pub(super) fn resolved(&self, ty: TyId) -> TyId {
        self.read_with(ty, |param| self.type_is(param))
    }

    /// `ty` with each type parameter that its line reads replaced by what `is` says of it.
    fn read_with(&self, ty: TyId, is: impl Fn(TypeParamId) -> TyId) -> TyId {
        let types = self.model.signed().types();
        let params = types.ty(ty).params();
        if params.is_empty() {
            return ty;
        }
        let args: Vec<TyId> = params.iter().map(|param| is(*param)).collect();
        types.filled(ty, &params, &args)
    }

    /// What each type parameter that the body and the rules of `callee` read
    /// stands for at the call `t` of it. A provider's definition reads its
    /// provider's, and the rules of its op the interface's.
    pub(super) fn call_types(&self, callee: Callee, t: TermRef<'_>) -> TypesAre<'m, W> {
        let symbols = self.model.signed().names().symbols();
        let Some(of) = callee.generic(symbols) else {
            return Vec::new();
        };
        let mut types = self.type_args(of, t);
        if let Generic::Answer(answer) = of {
            types.extend(self.interface_types(answer, &types));
        }
        types
    }

    /// The frame bindings of the type parameters of `of` to the type
    /// arguments of the call `t`, each read in the frames around it.
    fn type_args(&self, of: Generic, t: TermRef<'_>) -> TypesAre<'m, W> {
        let form = t.form();
        let (Form::Call(_, args, _) | Form::Computed(_, args, _)) = &form else {
            return Vec::new();
        };
        let signed = self.model.signed();
        let is = |arg: Option<TyId>| match arg {
            Some(ty) => self.resolved(ty),
            None => signed.types().unshown_param(),
        };
        let params = signed.names().symbols().type_params_of(of);
        (params.into_iter().zip(args.iter()))
            .map(|(param, arg)| (param, TypeIs::Ty(is(arg.ty()))))
            .collect()
    }

    /// `of` at the types its type parameters stand for at the call `t` of it, or else in the
    /// frame, where the value of a call rests on them. One that a law holds at every sort of
    /// is no type, so a law reads no function at one.
    pub(super) fn at_types(&self, of: Callable, t: Option<TermRef<'_>>) -> AtTypes<Callable> {
        let (types, any) = (self.model.signed().types(), AtTypes::any(of));
        if !self.within.laws().reads_its_types(of) {
            return any;
        }
        let args = t.map(|t| self.types_of_call(Generic::from(of), t));
        let is_sort = |param: &TypeParamId| self.sort_is(*param).is_some();
        let mut each = Vec::new();
        for param in self
            .model
            .signed()
            .names()
            .symbols()
            .type_params_of(Generic::from(of))
        {
            let ty = match &args {
                Some(args) => given(args, param).unwrap_or_else(|| types.own_param(param)),
                None => self.type_is(param),
            };
            if types.ty(ty).own_params().iter().any(is_sort) {
                return any;
            }
            each.push(ty);
        }
        AtTypes {
            of,
            types: Some(types.as_one(each)),
        }
    }

    /// `callee` at `types`, what its type parameters stand for at a call of it, where what one
    /// call gives is no value of a call at other types: its value rests on them, or the type of
    /// what it gives names one.
    pub(super) fn gives_at(
        &self,
        callee: Callee,
        types: &[(TypeParamId, TypeIs<'m, W>)],
    ) -> AtTypes<Callee> {
        let signed = self.model.signed();
        let symbols = signed.names().symbols();
        let rests = |of| self.within.laws().reads_its_types(of);
        let gives = (callee.sig(signed.sigs()).ok()).and_then(CalleeSig::gives);
        let is_of_types =
            callee.callable().is_some_and(rests) || gives.is_some_and(|ty| self.generic(ty));
        let Some(generic) = callee.generic(symbols).filter(|_| is_of_types) else {
            return AtTypes::any(callee);
        };
        let own = |param| signed.types().own_param(param);
        let params = symbols.type_params_of(generic).into_iter();
        let each = params.map(|param| given(types, param).unwrap_or_else(|| own(param)));
        AtTypes {
            of: callee,
            types: Some(signed.types().as_one(each.collect())),
        }
    }

    /// What each type parameter of `of` stands for at the types it is called at: nothing said
    /// where it is of none.
    pub(super) fn types_at(&self, of: AtTypes<Callable>) -> TypesAre<'m, W> {
        let signed = self.model.signed();
        let Some(each) = of.types.and_then(|at| signed.types().ty(at).as_tuple()) else {
            return Vec::new();
        };
        let params = signed.names().symbols().type_params_of(of.of.into());
        let mut types: TypesAre<'m, W> = (params.into_iter())
            .zip(each)
            .map(|(param, ty)| (param, TypeIs::Ty(*ty)))
            .collect();
        if let Callable::Answer(answer) = of.of {
            types.extend(self.interface_types(answer, &types));
        }
        types
    }

    /// `ty`, which the line of `of` states, at the types it is called at where it is of some.
    pub(super) fn filled_at(&self, ty: TyId, of: AtTypes<Callable>) -> TyId {
        let (symbols, types) = (
            self.model.signed().names().symbols(),
            self.model.signed().types(),
        );
        let args = of.types.and_then(|at| types.ty(at).as_tuple());
        let params = symbols.type_params_of(Generic::from(of.of));
        self.resolved(args.map_or(ty, |args| types.filled(ty, &params, args)))
    }

    /// What each type parameter that the definition `answer` reads stands for where a value of
    /// the provider's type `at` answers by it.
    pub(super) fn types_provided(&self, answer: AnswerId, at: TyId) -> TypesAre<'m, W> {
        let provider = self.model.signed().answers_at(answer, at);
        let mut types: TypesAre<'m, W> = (provider.into_iter().flatten())
            .map(|(param, ty)| (param, TypeIs::Ty(ty)))
            .collect();
        types.extend(self.interface_types(answer, &types));
        types
    }

    /// What each type parameter of the interface that the provision of the
    /// definition `answer` states stands for, where those of its provider
    /// stand for `provider`.
    pub(super) fn interface_types(
        &self,
        answer: AnswerId,
        provider: &[(TypeParamId, TypeIs<'m, W>)],
    ) -> TypesAre<'m, W> {
        let types = self.model.signed().types();
        let (each, stated) = interface_at(self.model, answer);
        let is = |param| given(provider, param).unwrap_or_else(|| types.own_param(param));
        (each.into_iter().zip(stated))
            .map(|(param, ty)| (param, TypeIs::Ty(self.read_with(ty, is))))
            .collect()
    }

    /// The type of `field`, read of a value of `holder`: the type its line
    /// states, at the holder's arguments where its line names a parameter.
    pub(super) fn field_ty(
        &mut self,
        field: fair_names::symbols::FieldId,
        holder: TyId,
    ) -> Result<TyId, Why> {
        let declared = match self.model.signed().sigs().of(field) {
            Ok(ty) => *ty,
            Err(why) => return Err(Why::Error(why.clone())),
        };
        if !self.generic(declared) {
            return Ok(declared);
        }
        let found = self.laid_part_ty(self.resolved(holder), field);
        Ok(self.resolved(found.unwrap_or(declared)))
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
        self.inner.push(Layer::new(true));
        let out = self.framed(head, bound, |session| with(session, w));
        if let Some(closed) = self.inner.pop() {
            for (atom, _, ty) in closed.atoms {
                let _kept = self.atom(&atom, ty, at, w);
            }
            // A law is given at a call of its variables wherever its body writes it.
            if self.in_law() {
                self.innermost_mut().seen.extend(closed.seen);
            }
            match keeps {
                Keeps::Reads => {}
                Keeps::Calls => {
                    let outer = self.innermost_mut();
                    outer.made.extend(closed.made);
                    outer.named.extend(closed.named);
                    outer.applied.extend(closed.applied);
                }
            }
        }
        out
    }
}

impl<'m, W: World<'m>> Interpreting<'m, W, OverDesign> {
    /// That the rule `rule` holds, read before any step: its condition,
    /// where it has one, implies what it states.
    pub fn rule_truth(&mut self, rule: Contract<'m>, w: &mut W) -> W::Truth {
        self.shows = Some(GoalOf::Claim(rule.then().body().owner()));
        let holds = self.implied(rule, w);
        self.truth_or_failed(holds, w)
    }

    /// Peels leading universal type quantifiers and guards from `rule` for
    /// goal-level skolemization when the rule does not read state.
    #[must_use]
    pub fn skolem_plan(rule: Contract<'m>) -> Option<SkolemPlan<'m>> {
        super::forms::skolem_plan(rule)
    }

    /// A plan for each part of a rule that reads no state, which holds where each
    /// does: each conjunct, at each member of a written set a leading `∀` ranges
    /// over. Empty where it is one goal.
    #[must_use]
    pub fn part_plans(rule: Contract<'m>) -> Vec<SkolemPlan<'m>> {
        super::forms::part_plans(rule, Vec::new())
    }

    /// That a skolemized pure rule holds, lowering peeled variables as
    /// goal-level atoms and peeled guards as top-level givens.
    pub fn rule_truth_skolem(&mut self, plan: &SkolemPlan<'m>, w: &mut W) -> W::Truth {
        self.shows = Some(GoalOf::Claim(plan.body.body().owner()));
        let holds = self.skolem_rule_truth(plan, w);
        self.truth_or_failed(holds, w)
    }

    /// The plan a rule the design states of an op with no body is asked
    /// by: its leading `∀` and guards peeled, or its condition alone.
    #[must_use]
    pub fn stated_plan(rule: Contract<'m>) -> SkolemPlan<'m> {
        super::forms::law_plan(rule)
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
        self.shows = Some(GoalOf::Claim(plan.body.body().owner()));
        let holds = self.stated_rule_truth(plan, inputs, w);
        self.truth_or_failed(holds, w)
    }

    /// Holds each call read as an application of what `pins` names to what is
    /// beside it, as though it were a function that gives that one value at
    /// every argument, or what the rules define.
    pub fn pin_open(&mut self, pins: super::readback::OpenValues) {
        self.pins = pins.0;
    }

    /// Takes the rules `shown` as ones that bodies and contracts show: they
    /// rule nothing out, so one the goal is not given is no doubt.
    pub fn take_shown(&mut self, shown: &[Declared<'m, kind::Rule>]) {
        self.shown = shown.iter().map(Declared::id).collect();
    }

    /// Gathers what the contracts of the calls held by [`Self::pin_open`]
    /// state, and the facts of the outside world under them, in place of giving it,
    /// so a goal can ask it.
    pub fn divert_pinned(&mut self) {
        self.diverted = Some(Vec::new());
    }

    /// That what the contracts of the calls held by [`Self::pin_open`]
    /// state holds, as [`Self::divert_pinned`] gathered it.
    pub fn pinned_contracts(&mut self, w: &mut W) -> W::Truth {
        let gathered = self.diverted.take().unwrap_or_default();
        super::truths::all(gathered, w)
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
        let goal = (self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)));
        let meant = self.framed(goal, Vec::new(), |session| session.meant(term, w));
        self.clear_goal();
        let meant = meant.map_err(Why::no_value)?;
        Ok(self.value(meant, w).ok())
    }

    /// Evaluates a `via reads_through` function `of` on `target` in the current domain.
    ///
    /// # Errors
    /// Why calling `of` has no meaning.
    pub(crate) fn call_reads_through(
        &mut self,
        of: fair_names::symbols::FnId,
        target: fair_names::symbols::Holder,
        w: &mut W,
    ) -> Result<Option<W::Value>, NoValue> {
        let goal = (self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)));
        let at = self
            .model
            .signed()
            .names()
            .symbols()
            .node(of.symbol())
            .ok_or(NoValue::Model(of.symbol()))?;
        let arg = Interim::from(EvalValue::Node(target));
        let meant = self.framed(goal, Vec::new(), |session| {
            session.call_known(Callable::Fn(of), &[arg], at, w)
        });
        self.clear_goal();
        let meant = meant.map_err(Why::no_value)?;
        Ok(self.value(meant, w).ok())
    }

    /// That `child` implies `parent` in every state they read.
    pub fn narrows(&mut self, child: TermRef<'m>, parent: TermRef<'m>, w: &mut W) -> W::Truth {
        let holds = self.implies(Some(child), parent, w);
        self.truth_or_failed(holds, w)
    }

    /// That the refinement `owed` asks holds of its value, with each of its
    /// facts given, a primed place read after a step: all it says, or the thing at `alone`
    /// of those. The rules that hold where it is given are held back.
    pub fn meets(
        &mut self,
        owed: ObligationRef<'m>,
        (given, alone): (&GivenIn<'m>, Option<usize>),
        w: &mut W,
    ) -> W::Truth {
        self.alone = alone;
        self.shows = Some(GoalOf::Types(owed.owner().sym()));
        self.hold_where_given(given, w);
        let head = self.head().at_types(owed.types());
        self.reheaded(head, |session| {
            let holds = session.met(owed.owed(), w);
            session.truth_or_failed(holds, w)
        })
    }

    /// That the rule of `trial`, or `part` of it where that is some, holds of
    /// each input its function takes, with what the type of each input asks
    /// given, and, for a rule under the function, the rule given at each call
    /// its body makes of itself.
    pub fn inputs(
        &mut self,
        trial: &Trial<'m>,
        part: Option<&SkolemPlan<'m>>,
        w: &mut W,
    ) -> W::Truth {
        self.shows = Some(trial.shows());
        match self.trial_apart((trial, part), w) {
            Some(truth) => truth,
            None => self.trial_outcome(trial, part, w).0,
        }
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
    use crate::interp::session::{Asker, Interpreting, OtherModel, Trusted};
    use crate::interp::theory::Theory;

    struct EmptyModel;

    impl<'m, W: Theory<'m>> FoundModel<'m, W> for EmptyModel {
        fn value(&mut self, _: &W::Value) -> Option<EvalValue> {
            None
        }

        fn truth(&mut self, _: &W::Truth) -> Option<bool> {
            None
        }
    }

    #[test]
    fn over_machine_refuses_a_machine_of_another_model() {
        let first = fair_std::fixture::design(&[("a/x.fair", "# fair\nconst n: int = 1\n")]);
        let second = fair_std::fixture::design(&[(
            "b/y.fair",
            "# fair\n\
             enum state = idle\n\
             enum event = go\n\
             record task { state: state }\n\
             var t: task\n\
             machine m over task.state on event initial idle\n\
               idle on go → stay\n",
        )]);
        let within = Interpreted::for_test(Arc::clone(first.model()));
        let Some(declared) = second.model().declared_by_design::<kind::Machine>().next() else {
            panic!("the second design declares a machine");
        };
        let Some(Ok(machine)) = second.model().machine(declared.id()) else {
            panic!("the second design's machine is sound");
        };
        machine.branded(|branded| {
            let opened = Interpreting::<Evaluator<'_, DesignStated>, _>::over_machine(
                &within,
                branded,
                Trusted::All,
            );
            assert!(matches!(opened, Err(OtherModel)));
        });
    }

    #[test]
    fn meets_and_readback_refuse_an_obligation_whose_body_failed() {
        let text = "# fair\n\
            type pos = int where self > 0\n\
            fn only_pos(n: pos) → int = n\n\
            const bad: int = only_pos(1) + nope\n";
        let read = fair_std::fixture::design(&[("a/x.fair", text)]);
        let within = Interpreted::for_test(Arc::clone(read.model()));
        let Some(ob) = within
            .model()
            .obligations()
            .find(|ob| ob.failure().is_some())
        else {
            panic!("the broken body emits a failed obligation");
        };
        let Some(body_error) = ob.failure() else {
            panic!("the obligation carries its body's error");
        };

        let mut eval = Eval::over(&within);
        let eval_met = eval.meets(ob);
        let Met::NotComputed(eval_why) = eval_met else {
            panic!("Eval::meets must refuse a failed obligation body, got {eval_met:?}");
        };
        assert_eq!(eval_why.into_raw(), NoValue::Error(body_error.clone()));

        let asker = Asker::of(within.model(), ob.owner().sym());
        let session =
            Interpreting::<Evaluator<'_, DesignStated>, _>::over(&within, asker, Trusted::All);
        let mut model = EmptyModel;
        let readback_met = session.readback(&mut model).meets(ob);
        let Met::NotComputed(readback_why) = readback_met else {
            panic!("ReadBack::meets must refuse a failed obligation body, got {readback_met:?}");
        };
        assert_eq!(readback_why.into_raw(), NoValue::Error(body_error.clone()));
    }
}
