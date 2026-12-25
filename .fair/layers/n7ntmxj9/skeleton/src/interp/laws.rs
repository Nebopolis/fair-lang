//! The laws std and the design state: each a function marked `via law`,
//! whose body holds for every value of its parameters. A law is used
//! through its triggers, the terms of its body whose operands are its
//! parameters alone, of a form a domain has no complete theory of: a
//! product, a quotient, an operation on sets, or a call. Each goal is
//! given each law once, at every sort of its type parameters. A law no
//! trigger set covers is one the domain's own theories decide, and is
//! never given. The table is read once of a model.

use std::cell::Cell;
use std::collections::BTreeSet;

use fair_syntax::NodeRef;

use fair_names::symbols::{
    AnswerId, Callable, FieldId, FnId, Generic, Group as _, Routine, RuleId, Sym, TypeParamId,
};
use fair_sema::elaborated::Bodies;
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::std_items::GivenFn;
pub(super) use fair_terms::LawHead as Head;
use fair_terms::{Callee, LocalRef, ReadBy, TermRef};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim};

use crate::moment::Moment;

use super::calls::{by_theory, called_bounds};
use super::case::Case;
use super::forms::undecided_limits;
use super::handles::{CallAt, Calling, CallingOf, Given, GivenOf, OpaqueOf, Why};
use super::machine::{opened_body, opened_rule};
use super::session::{
    BoundLocals, Interpreting, Keeps, LocalBound, Meaning, Meant, Opening, Opens, Standing,
    Trusted, Truthful, TypeIs,
};
use super::sorts::SortsBy;
use super::theory::{Theory, World};

/// A term of a law's body: its head, and for each operand the place of
/// the parameter it is among the law's parameters.
#[derive(Clone, Debug)]
pub(super) struct Trigger {
    pub(super) head: Head,
    pub(super) params: Box<[usize]>,
}

/// One law, with each set of triggers that together bind each of its
/// parameters: every term of its body that binds them all alone, or else
/// one set of terms that covers them.
#[derive(Clone, Debug)]
pub(super) struct Law {
    pub(super) of: FnId,
    /// Whether the design states it, not std.
    design: bool,
    pub(super) covers: Box<[Box<[Trigger]>]>,
}

/// A rule the design states of functions and ops with no body, read as a law
/// over the variables its leading `∀` binds, with each set of its calls of
/// them that together binds each variable.
#[derive(Clone, Debug)]
pub(super) struct StatedLaw {
    pub(super) rule: RuleId,
    /// The functions and ops it states something of.
    of: Box<[Sym]>,
    /// How many of the variables its leading `∀` binds its calls bind: each
    /// after them stays bound in what it says.
    binds: usize,
    /// How it is used: none where no calls of its variables alone bind each.
    used: Option<Used>,
    /// Whether it says something of one call at a time, of a call of all its
    /// variables, so what each gives rests on no other.
    of_one_call: bool,
}

/// How a stated law is used.
#[derive(Clone, Debug)]
enum Used {
    /// It binds no variable, so it is given as it is.
    Whole,
    /// A goal that met each call of one of these sets is given it there.
    At(Box<[Box<[Trigger]>]>),
}

impl StatedLaw {
    /// Each set of its calls a goal is given it at.
    fn covers(&self) -> &[Box<[Trigger]>] {
        todo!()
    }

    /// The values of its variables at the ways `calls` give it at, at most
    /// `most` of each: none where no calls of its variables alone bind each.
    fn values_at(&self, calls: &[(ReadBy, Box<[EvalValue]>)], most: usize) -> Vec<Vec<EvalValue>> {
        todo!()
    }
}

/// Each set of triggers that together bind each of `count` variables:
/// every trigger that binds them all alone, or else one set that covers
/// them. None where no set covers them.
fn covers(found: Vec<(Head, Box<[usize]>)>, count: usize) -> Option<Box<[Box<[Trigger]>]>> {
    todo!()
}

/// Each rule of `layer` that states what functions and ops with no body
/// give, as a law. Its triggers are its calls that read one. A rule with an
/// occasion says what holds at a call or a step alone, which is given there.
fn stated(layer: &Modelled) -> Vec<StatedLaw> {
    todo!()
}

/// What a function or a definition of the design that no body gives
/// promises of others no body gives.
#[derive(Clone, Debug)]
struct PromiseOfOthers {
    by: Callable,
    /// The others.
    of: Box<[Sym]>,
    /// Whether it is read at given values: no body gives what it is of, which
    /// has no type parameter.
    is_read: bool,
    /// How it is used: none where no calls of its parameters alone bind each.
    used: Option<Used>,
}

/// Whether a body of `bodies` says what `of` gives, and not only what is so of it.
pub(super) fn gives_value(bodies: &Bodies, of: Callable) -> bool {
    todo!()
}

/// Each such promise of `layer`.
fn promises_of_others(layer: &Modelled) -> Vec<PromiseOfOthers> {
    todo!()
}

/// One thing that is stated of functions no body gives.
#[derive(Clone, Copy, Debug)]
pub(super) enum Linked<'t> {
    /// A rule outside them.
    Law(&'t StatedLaw),
    /// What this one promises of its own calls and of others'.
    Promise(Callable),
}

impl Linked<'_> {
    /// The rule or the function that states it.
    pub(super) fn symbol(self) -> Sym {
        todo!()
    }

    /// Whether it says nothing of one call by what another gives.
    pub(super) const fn is_of_one_call(self) -> bool {
        todo!()
    }
}

/// How a provider's values are put in the one sort of every interface
/// value: of the provider's type `from`, read as the interface type `to`.
/// One injection's values answer each op by one definition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) struct Injection {
    pub(super) from: TyId,
    pub(super) to: TyId,
}

/// The moment a frame's reads read, and the one its primed reads read.
pub(super) type Moments = (Moment, Option<Moment>);

/// What the law that a call is a body is of, or a law std or the design
/// states by its function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Defined {
    /// A law std or the design states.
    Stated(FnId),
    /// A call of the function or the definition, read by its body, at these
    /// moments of the step where its value rests on a place.
    Call(Callable, Option<Moments>),
    /// A call of the definition's op on a value of the injection.
    Through(AnswerId, Injection),
    /// A rule the design states of an op with no body.
    Rule(RuleId),
    /// What the function or the definition, which no body gives, promises of
    /// every call of it.
    Promised(Callable),
}

impl Defined {
    /// The function or the definition whose body the law reads, none for
    /// a rule's or a promise's.
    pub(super) const fn callable(self) -> Option<Callable> {
        todo!()
    }

    /// The symbol of what states the law.
    pub(super) fn symbol(self) -> Sym {
        todo!()
    }

    /// Whether it is the law of a body, which a call reads.
    pub(super) const fn is_body(self) -> bool {
        todo!()
    }
}

/// What a model's laws are, read once.
#[derive(Debug)]
pub(crate) struct LawTable {
    /// The laws a goal's terms match.
    matched: Vec<Law>,
    /// The laws the design states as rules of ops with no body.
    stated: Vec<StatedLaw>,
    /// What functions no body gives promise of others no body gives.
    promises: Vec<PromiseOfOthers>,
    /// The laws of no parameters over a step, such as that time advances,
    /// which every step holds.
    steps: Vec<FnId>,
    /// Each function or definition with a body that reaches itself through
    /// calls: its calls are read by its body as a law of them.
    recursive: Vec<Callable>,
    /// Each callable (`fn`, inherent `op`, or `provides` answer) whose body,
    /// or one it calls, reads a place.
    reading: BTreeSet<Callable>,
    /// Each function whose value rests on the design's declarations alone.
    declarative: BTreeSet<FnId>,
    /// Each callable of the layer the world gives a value of: `via observed`.
    observed: Vec<Callable>,
    /// Each function and op a rule outside it states something of.
    stated_outside: BTreeSet<Sym>,
    /// Each field no two elements of a collection of its record share:
    /// `via unique`.
    unique: Vec<FieldId>,
}

impl LawTable {
    /// The laws of `layer` and of std under it.
    pub(super) fn of(layer: &Modelled) -> LawTable {
        todo!()
    }

    /// Whether `of`'s value at given arguments rests on the design's
    /// declarations alone, so one call at those arguments is every call's
    /// value, in every goal.
    pub(super) fn declarative(&self, of: FnId) -> bool {
        todo!()
    }

    /// Whether `of`'s value rests on a place it or a callable it calls
    /// reads, so two calls at one moment and arguments are one value and
    /// calls at two moments need not be.
    pub(super) fn reads_state(&self, of: Callable) -> bool {
        todo!()
    }

    /// Whether `of` is read by its contracts rather than a body: an op, a
    /// definition with no body, a `via observed` callable, a given-arguments
    /// function, or one with a promised contract.
    pub(super) fn read_by_contract(&self, model: &Modelled, of: ReadBy) -> bool {
        todo!()
    }

    /// Whether no two elements of a collection of `field`'s record share
    /// its value: it is `via unique`.
    pub(super) fn unique(&self, field: FieldId) -> bool {
        todo!()
    }

    /// Whether `of` reaches itself through calls, so its calls are read by
    /// the law of its body.
    pub(super) fn recursive(&self, of: Callable) -> bool {
        todo!()
    }

    /// The functions and ops the design's rule `rule` states something of.
    pub(super) fn stated_of(&self, rule: RuleId) -> &[Sym] {
        todo!()
    }

    /// All that is stated of the functions and ops `of`, and of those it says
    /// something of in turn, but for the rule `but`. What says something of
    /// fewer calls is first, so what it rules out is not tried in the rest.
    /// None where a part of it is of no form that is read at values.
    pub(super) fn linked(&self, of: &[Sym], but: Option<RuleId>) -> Option<Vec<Linked<'_>>> {
        todo!()
    }

    /// Whether the rules `given` at a call of `of`, each of which says
    /// something of that call alone, are all that is stated of what it gives.
    fn states_no_more(&self, of: ReadBy, given: &[RuleId]) -> bool {
        todo!()
    }

    /// Whether some rule outside `of`, or what no body gives by a promise of
    /// its own, states something of what it gives.
    pub(super) fn states(&self, of: ReadBy) -> bool {
        todo!()
    }

    /// Whether another function or definition no body gives promises
    /// something of `of`.
    pub(super) fn is_promised(&self, of: Sym) -> bool {
        todo!()
    }

    /// Whether `of` is marked `via observed`.
    pub(super) fn observed(&self, of: Callable) -> bool {
        todo!()
    }

    /// The laws every step holds.
    pub(super) fn steps(&self) -> &[FnId] {
        todo!()
    }

    /// Whether some law a goal trusting `std_alone` is given has a
    /// trigger of `head`.
    pub(super) fn wants(&self, head: Head, std_alone: bool) -> bool {
        todo!()
    }

    /// Every law a goal is given: std's alone where `std_alone`.
    pub(super) fn given(&self, std_alone: bool) -> impl Iterator<Item = &Law> {
        todo!()
    }
}

impl<'m, W: super::theory::World<'m>, Over: Standing<'m>>
    super::session::Interpreting<'m, W, Over>
{
    /// Gives the domain each law the goal may rest on, once and at every
    /// sort of its type parameters: each recursive function's or
    /// definition's body a call read asked for, then each law std or the
    /// design states that some cover of triggers the goal met, or that has
    /// a meaning, then the bodies those asked for. A law that has no
    /// meaning is a doubt only where the goal met each head of one of its
    /// covers.
    pub(super) fn laws_given(&mut self, w: &mut W) {
        todo!()
    }

    /// Gives the domain each law of std a goal may be given.
    pub(super) fn std_laws_given(&mut self, w: &mut W) {
        todo!()
    }

    /// Gives the domain each law the design states of a function or an op
    /// the goal applies, and each it states of what those laws apply in
    /// turn. One the goal cannot be given is a doubt: what the domain finds
    /// without it may be what the design rules out.
    fn stated_laws_given(&mut self, trusted: Trusted, w: &mut W) {
        todo!()
    }

    /// Gives the domain what `of`, which no body gives, promises of its calls,
    /// once: at each, and at those of the others it promises something of.
    /// Whether it is given.
    fn promise_given_at_calls(&mut self, of: Callable, w: &mut W) -> bool {
        todo!()
    }

    /// The call `trigger` matches, at the values `vars` of a law's variables.
    fn call_of_trigger(
        &mut self,
        trigger: &Trigger,
        vars: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// Gives the domain the laws the design states of what `case` gives a
    /// call of, at the calls made there. They rule values out, and may not
    /// rule out each they could, so what rests on such a value is none of the
    /// design's. One that reads a call not made says nothing.
    fn stated_laws_at(&mut self, case: &Case<'m>, trusted: Trusted, w: &mut W) {
        todo!()
    }

    /// The type of each value `linked` is read at.
    pub(super) fn types_of(&self, linked: Linked<'_>) -> Option<Vec<TyId>> {
        todo!()
    }

    /// What `linked` says at `values`, where a case gives each call no body
    /// gives its result.
    pub(super) fn said_at(
        &mut self,
        linked: Linked<'_>,
        values: &[EvalValue],
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// What `law` says where its variables have `values`.
    pub(super) fn stated_at_values(
        &mut self,
        law: &StatedLaw,
        values: &[EvalValue],
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Whether the goal, or a law it is given, applies one of the functions
    /// and ops `of`, which a law states something of.
    fn applies(&self, of: &[Sym]) -> bool {
        todo!()
    }

    /// Whether the goal, or a law it is given, met each call of one of the
    /// sets `law` is given at.
    fn meets_one(&self, law: &StatedLaw) -> bool {
        todo!()
    }
}

/// What a law's body gives: its truth, and for each cover of triggers the
/// terms it matched.
type LawRead<'m, W> = (<W as Theory<'m>>::Truth, Vec<Vec<<W as Theory<'m>>::Value>>);

/// What a call of a function or a definition takes and gives, in order, as
/// its own line states the types.
struct PromisedCall {
    of: Callable,
    takes: Vec<TyId>,
    gives: TyId,
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// Gives the law of each recursive function a term read, and of each
    /// such function a law read asks for in turn.
    fn laws_defined(&mut self, w: &mut W) {
        todo!()
    }

    /// Asks that the goal be given the law `defined`, once.
    pub(super) fn ask_law(&mut self, defined: Defined) {
        todo!()
    }

    /// The frame the law `defined`, of `of`, is read in, at the moments it is
    /// of. Each type parameter it holds at every type of is an opaque sort
    /// unlike every other, which it gives too.
    fn law_frame(
        &mut self,
        defined: Defined,
        of: Callable,
        w: &mut W,
    ) -> (Opening<'m, W>, Vec<W::Sort>) {
        todo!()
    }

    /// Gives the domain what `of`, which no body gives, promises of every
    /// call of it, once, at every sort of its type parameters: where each
    /// argument is a value of its parameter's type, what the call gives is a
    /// value of its own, and keeps each rule a call of `of` is given.
    fn promise_given(&mut self, of: Callable, w: &mut W) {
        todo!()
    }

    /// What a call of `of` takes and gives, none where its line did not read.
    fn promised_call(&self, of: Callable) -> Option<PromisedCall> {
        todo!()
    }

    /// What `call` gives at `values`, as the domain's application of it.
    fn applied_at(
        &mut self,
        call: &PromisedCall,
        values: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That a call of `of` gives `gives` at `args`, all known values, stated
    /// to a domain that knows a call by its law. Each type parameter of `of`
    /// is the ints.
    pub fn call_gives(
        &mut self,
        of: Callable,
        args: &[EvalValue],
        gives: &EvalValue,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }

    fn call_given(
        &mut self,
        of: Callable,
        args: &[EvalValue],
        gives: &EvalValue,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// What `call` promises at `args` and any further arguments of the types
    /// it takes.
    fn promised_at(
        &mut self,
        call: &PromisedCall,
        args: Vec<Meant<'m, W>>,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        todo!()
    }

    /// What `call` promises of `applied`, what it gives at `args`.
    fn promised_of(
        &mut self,
        call: &PromisedCall,
        args: Vec<Meant<'m, W>>,
        applied: Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        todo!()
    }

    /// The place the next law opened has among the laws, which its type
    /// parameters' sorts are kept apart by.
    fn law_number(&self) -> u32 {
        todo!()
    }

    /// Gives the domain the law `defined`, once, at every sort of its type
    /// parameters. A law that has no meaning is a doubt only where `met`.
    fn law_given(
        &mut self,
        defined: Defined,
        covers: Option<&[Box<[Trigger]>]>,
        met: bool,
        w: &mut W,
    ) {
        todo!()
    }

    /// That each of `vars` is a value of its type of `tys`.
    fn each_of_its_type(
        &mut self,
        vars: &[W::Value],
        tys: &[TyId],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        todo!()
    }

    /// Gives the domain the law the design states as the rule of `law`,
    /// once: at each value of its variables' types, its guards imply its
    /// body. Whether it was given: not where it does not read, or where the
    /// domain met no call it is given at.
    fn stated_given(&mut self, law: &StatedLaw, w: &mut W) -> bool {
        todo!()
    }

    fn stated_as(&mut self, law: &StatedLaw, defined: Defined, w: &mut W) -> bool {
        todo!()
    }

    /// Where the law `defined` has no body to read: a doubt where `met`,
    /// and no law given otherwise.
    fn law_unread(&mut self, defined: Defined, why: Why, met: bool, given: Given<'m>, w: &mut W) {
        todo!()
    }

    /// What the body `root` of the law `defined` says of the variables
    /// `vars`, with the terms of each cover of triggers it met.
    fn law_read(
        &mut self,
        defined: Defined,
        covers: Option<&[Box<[Trigger]>]>,
        (root, tys, root_ty): (TermRef<'m>, &[TyId], TyId),
        vars: &[W::Value],
        w: &mut W,
    ) -> Result<LawRead<'m, W>, Why> {
        todo!()
    }

    /// The term of the law's body that `trigger` matches, at the law's
    /// variables, where the body met one.
    fn law_trigger(&self, trigger: &Trigger, vars: &[W::Value]) -> Option<W::Value> {
        todo!()
    }

    /// The call a body's law is of, applied to the law's variables.
    fn law_applied(
        &mut self,
        defined: Defined,
        (tys, root_ty): (&[TyId], TyId),
        vars: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// The call of the op `answer` defines on the value `members` begins
    /// with, put in the interface sort by `through`, at the rest of
    /// `members`, of the types `tys`, giving one of `result`: the term the
    /// law of the definition's body equals its body.
    fn answered_on(
        &mut self,
        (answer, through): (AnswerId, Injection),
        (tys, result): (&[TyId], TyId),
        members: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }
}

/// Each function and definition of `layer` with a body that gives its value
/// and reaches itself through calls. One that a contract alone states is
/// none, whatever the contract calls.
fn recursive(layer: &Modelled) -> Vec<Callable> {
    todo!()
}

/// Each callable (`fn`, inherent `op`, or `provides` answer) of `layer`
/// whose body, or that of a callable it calls, reads a place.
fn reading(layer: &Modelled) -> BTreeSet<Callable> {
    todo!()
}

/// Each function of `layer` with a body and no type parameter whose value
/// rests on the design's declarations alone: neither it nor a callable it
/// reaches reads a place, a step or a run, calls an op on a value, reaches
/// itself, or is one whose value the world or the run gives.
fn declarative(
    layer: &Modelled,
    recursive: &[Callable],
    reading: &BTreeSet<Callable>,
    observed: &[Callable],
) -> BTreeSet<FnId> {
    todo!()
}
