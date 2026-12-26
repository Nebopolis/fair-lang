//! Calls: a function read by its body or by its contract, a native the
//! domain has a theory of, a definition or an op on a provider's value,
//! the calls a step makes and what they gave. The session's call memo
//! holds every call's value, read by its body or by its contract, so a
//! readback reads it.

use std::cell::RefCell;

use fair_syntax::NodeRef;

use crate::eval::{DesignStated, Evaluator, FRAMES};
use crate::library::NativeCall;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    Callable, Doer, FnId, Generic, Group as _, OfHolder as _, OpId, RuleId, Sym,
};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::model::place::Root;
use fair_sema::std_items::GivenFn;
use fair_sema::std_items::role::{CoreNative, HistoryFn};
use fair_sema::term::Contract;
use fair_terms::{Callee, Form, LocalRef, Op, Provided, ReadBy, TermRef};
use fair_types::kind::TyId;
use fair_types::provide::Provisions;

use super::atom::{Atom, AtomOf};
use super::fold::{self, Fold};
use super::forms::{UndecidedBounds, undecided_limits};
use super::interpreted::{Computed, Kept, KnownAs, Once};
use fair_value::{EvalValue, Evaluated, Interim, NoValue, ProvidedValue, Value, ValueOf};

use super::handles::{CallAt, Calling, CallingOf, Given, GivenOf, Why};
use super::laws::{Defined, Head, Injection, Moments};
use super::machine::opened_rule;
use super::readback::Unstated;
use super::session::{
    BoundLocals, GaveRead, Inlined, Interpreting, Keeps, LocalBound, MadeAt, MadeFunc, MadeRead,
    Meaning, Meant, Opens, ReadAt, Session, StepGiven, Truthful,
};
use super::theory::{Sorts, Theory, World};
use super::truths::{self, then};

/// Bound parameter/argument bundle passed into `call_body_or_contract`.
struct CallBinding<'a, 'm, W: World<'m>> {
    params: &'a [LocalRef<'m>],
    args: &'a Passed<'m, W>,
    values: &'a [W::Value],
    bound: &'a BoundLocals<'m, W>,
}

/// A call read by its contract alone, with its value, which a readback
/// reads for the call.
pub(super) struct Applied<'m, W: super::theory::Theory<'m>> {
    pub(super) of: ReadBy,
    pub(super) calling_of: CallingOf,
    pub(super) at: NodeRef,
    pub(super) args: Vec<Meant<'m, W>>,
    pub(super) value: W::Value,
}

/// The arguments of a call, each with its term and what it means.
type Passed<'m, W> = Vec<(TermRef<'m>, Meant<'m, W>)>;

/// A value of the domain, with its sort.
type Sorted<'m, W> = (<W as Theory<'m>>::Value, <W as Sorts<'m>>::Sort);

/// A call the goal read: its term, what it invokes and its arguments' terms.
#[derive(Clone)]
pub(super) struct CallRead<'m> {
    t: TermRef<'m>,
    target: CallTarget,
    of: Callable,
    args: Vec<TermRef<'m>>,
}

/// What a call-like term invokes: a function or definition, or a computed
/// operation.
#[derive(Clone, Copy)]
pub(super) enum CallTarget {
    Callable(Callable),
    Computed(Op),
}

/// What a known call resolves to: a direct native/op meaning, or a sound
/// non-undecided body's parameters and root.
enum KnownTarget<'m, W: Theory<'m>> {
    Direct(Meaning<'m, W>),
    Body(Box<[LocalRef<'m>]>, TermRef<'m>),
}

/// The call of `callee` as the domain names it: a function, a
/// definition or an op by what reads it, and a step's call by what it calls.
fn calling_of(model: &Modelled, callee: Callee) -> Calling<'_> {
    todo!()
}

/// The values the known arguments `known` leave as.
fn leave_all(known: &[Value]) -> Result<Vec<EvalValue>, NoValue> {
    todo!()
}

/// A known evaluation `value` as the meaning of a term of `ty`.
fn evaluated_meaning<'m, W: Theory<'m>>(value: Evaluated, ty: TyId) -> Meaning<'m, W> {
    todo!()
}

/// Each of `params` bound to the argument written at its place, with
/// evaluation cost stripped once the call accounts for its arguments.
fn bound_to<'m, W: Theory<'m>>(
    params: &[LocalRef<'m>],
    args: &Passed<'m, W>,
    w: &mut W,
) -> BoundLocals<'m, W> {
    todo!()
}

/// The locals of the rule `contract` of a function or a definition where a
/// call gives it `args` and gives `value`.
pub(super) fn called_bounds<'m, W: Theory<'m>>(
    contract: Contract<'m>,
    args: impl IntoIterator<Item = Meant<'m, W>>,
    value: &Meant<'m, W>,
) -> BoundLocals<'m, W> {
    todo!()
}

/// Each of `args` as a call reads it, with its domain value of `values`.
fn args_as_read<'m, W: Theory<'m>>(
    values: &[W::Value],
    args: &Passed<'m, W>,
) -> Vec<ReadAt<'m, W>> {
    todo!()
}

/// The values of `args`, where each is known.
fn known_args<'m, W: World<'m>>(args: &Passed<'m, W>) -> Option<Vec<EvalValue>> {
    todo!()
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The call of `callee` at `args` of the term `t`.
    pub(super) fn call(
        &mut self,
        t: TermRef<'m>,
        callee: Callee,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// A call of a computed operation `op` at `args`, of the term `t`.
    pub(super) fn computed(
        &mut self,
        t: TermRef<'m>,
        op: Op,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The meaning of `op` at the known `known`, of `ty`, called at `at`.
    fn computed_known(&self, op: Op, known: &[Value], ty: TyId, at: NodeRef) -> Meaning<'m, W> {
        todo!()
    }

    /// What the call `call_t` gave, read at `t`.
    pub(super) fn gave(
        &mut self,
        t: TermRef<'m>,
        call_t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// Ties each read of what a call the step makes gave to each call the
    /// step makes with those arguments, once.
    pub(super) fn tie_gaves(&mut self, w: &mut W) {
        todo!()
    }

    /// That where the step makes `call` with the arguments `read` was
    /// made with, `read` is what the call gave.
    fn gave_tied(
        &mut self,
        read: &GaveRead<'m, W>,
        call: &MadeAt<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Gives the domain that `read`'s answer holds exactly where some call
    /// the step makes, of all it records now, has `read`'s arguments.
    pub(super) fn tie_made_read(&mut self, read: &MadeRead<'m, W>, w: &mut W) {
        todo!()
    }

    /// That the `do` list of `doer`, whose rule is read, makes a call of `callee`
    /// with `args` at any depth: each call it makes is recorded already. A call
    /// that the check reports the list to leave out is read as the rule says.
    fn list_makes(
        &mut self,
        doer: Doer,
        (callee, at): (Callee, NodeRef),
        args: &[Meant<'m, W>],
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That the step makes `call` with `args`: it is taken, and each
    /// argument is the one it is made with. Of two values of types that do
    /// not meet, one is never the other.
    fn made_with(
        &mut self,
        call: &MadeAt<'m, W>,
        args: &[Meant<'m, W>],
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// A provider's `value`, of `from`, read as its interface's, of `to`,
    /// through `provisions`; each definition it answers by is a law the
    /// goal is to be given.
    pub(super) fn provided_value(
        &mut self,
        value: Meant<'m, W>,
        provisions: &Provisions,
        (from, to): (TyId, TyId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The function of the domain `of` is, at the types `takes` giving
    /// `gives`, made once.
    pub(super) fn func(
        &mut self,
        of: CallingOf,
        takes: &[TyId],
        gives: TyId,
        w: &mut W,
    ) -> Result<W::Func, Why> {
        todo!()
    }

    /// The family of functions of `of`, asked once.
    fn call_callee(&mut self, of: CallingOf, w: &mut W) -> W::Callee {
        todo!()
    }

    /// Notes a term of the form `head` some law has a trigger of, with its
    /// operands: its place, none where no law wants it.
    pub(super) fn meet(&mut self, head: Head, operands: Vec<W::Value>) -> Option<usize> {
        todo!()
    }

    /// The value the term noted at `seen` is.
    pub(super) fn met_as(&mut self, seen: Option<usize>, made: &Meant<'m, W>, w: &mut W) {
        todo!()
    }

    /// The meaning of each argument of a call, with its term.
    fn call_args(&mut self, args: &[TermRef<'m>], w: &mut W) -> Result<Passed<'m, W>, Why> {
        todo!()
    }

    /// The domain's value of each argument.
    fn call_values(&mut self, args: &Passed<'m, W>, w: &mut W) -> Result<Vec<W::Value>, Why> {
        todo!()
    }

    /// The domain's value of each argument, with its sort.
    fn sorted_values(
        &mut self,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<Vec<Sorted<'m, W>>, Why> {
        todo!()
    }

    /// A call of `target` of the term `t` at `args`: its value as
    /// [`Interpreting::called`] reads it, with each rule under it that holds
    /// at every call given of the call.
    fn call_target(
        &mut self,
        t: TermRef<'m>,
        target: CallTarget,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value of the call `t` of `target` (`of`) at `lowered`, with each
    /// rule under it that holds at every call given of the call.
    fn call_at(
        &mut self,
        t: TermRef<'m>,
        (target, of): (CallTarget, Callable),
        lowered: &Passed<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// Whether a call of `of` at `args` at a case computed `value` by the
    /// body of `of`, so nothing more need be given of it.
    fn computes_at_case(&self, of: Callable, args: &Passed<'m, W>, value: &Meant<'m, W>) -> bool {
        todo!()
    }

    /// Whether the design says nothing of what a call of `of`, of the type
    /// `ty`, gives: it has no body, no rule and no mark of the world.
    fn says_nothing(&self, of: ReadBy, ty: TyId) -> bool {
        todo!()
    }

    /// The value the case the goal is asked at gives the call `t` of `of`,
    /// which no body computes, at the known `args`: the same at each call
    /// of it there. None for a goal asked at none.
    fn given_at_case(
        &self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
    ) -> Option<Meaning<'m, W>> {
        todo!()
    }

    /// What the run the goal is asked along gives the call `t` of `of`, where
    /// that says when an event came last: none anywhere else.
    fn given_in_run(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Option<Meaning<'m, W>> {
        todo!()
    }

    /// Gives each rule under `of` that holds at every call of it, of the
    /// call `t` at `args` whose value is `value`. Such a rule's own call of
    /// `of` is its application alone.
    fn call_under(
        &mut self,
        of: Callable,
        t: TermRef<'m>,
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    /// Notes for the case that its contract was given of the call of `of` at
    /// `args`, which is all the design states of it where no rule else does.
    fn stated_at_case(&self, of: ReadBy, args: &Passed<'m, W>) {
        todo!()
    }

    /// A call of an op on a value of the term `t`: the definition it
    /// names, read as a function's call is, or the op on a value of its
    /// interface, an application each rule of the op's contract holds of.
    /// Such a rule's own call of the op is its application alone.
    fn call_provided(
        &mut self,
        t: TermRef<'m>,
        provided: Provided,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// What the rule `rule` on an op says of the call `t` on a value: the
    /// value put in for `this`, the input for `input` and the call's value
    /// for `answer`.
    fn call_rule_op(
        &mut self,
        (op, rule): (OpId, RuleId),
        t: TermRef<'m>,
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        gives: Option<ReadBy>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// What the rule `rule` under a function or a definition, which holds
    /// at every call of it, says of the call `t` of `of` at `args` whose
    /// value is `value`.
    fn call_rule(
        &mut self,
        rule: RuleId,
        (of, t): (Generic, TermRef<'m>),
        args: &Passed<'m, W>,
        value: &Meant<'m, W>,
        gives: Option<ReadBy>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// The value of a call of `target` (`of`) at `args`, with the term a law's
    /// trigger matches it by: the value the check computes, the domain's
    /// theory of the computed operation, its body with the arguments bound
    /// where it holds no hole and no error, and otherwise an application with
    /// its contract.
    fn called(
        &mut self,
        t: TermRef<'m>,
        target: CallTarget,
        of: Callable,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<(Meant<'m, W>, Meant<'m, W>), Why> {
        todo!()
    }

    /// The value of a call of `of` at `args` that the interpreter does not fold, with
    /// the term a law's trigger matches it by: its body with the arguments
    /// bound where it holds no hole, and otherwise an application with its
    /// contract. The application is made only where the session gives laws.
    ///
    /// # Errors
    /// A body that holds an error is that error for every domain: the call
    /// has no value and rests on it, as the contract does not stand in.
    fn called_by_domain(
        &mut self,
        t: TermRef<'m>,
        of: Callable,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<(Meant<'m, W>, Meant<'m, W>), Why> {
        todo!()
    }

    /// Keeps what a call read by its body gave, for the next read of it.
    /// A body that read a call of the step since `call_reads` were read
    /// names that call anew each time it is read, so it is not kept.
    fn keep_inlined(&mut self, inlined: Inlined<'m, W>, call_reads: usize) {
        todo!()
    }

    fn call_body_or_contract(
        &mut self,
        call: (TermRef<'m>, Callable, ReadBy, TyId),
        binding: &CallBinding<'_, 'm, W>,
        root: TermRef<'m>,
        w: &mut W,
    ) -> Result<Meant<'m, W>, Why> {
        todo!()
    }

    /// Carries return-type refinements and held variants across calls to pure
    /// functions whose body obligations have already checked clean, guarded by
    /// the parameter types' requirements on the passed arguments so invalid
    /// arguments never falsely assume a return refinement.
    fn assume_verified_return_refinements(
        &mut self,
        (of, callee, t, ty): (Callable, ReadBy, TermRef<'m>, TyId),
        (params, args, bound): (&[LocalRef<'m>], &Passed<'m, W>, &BoundLocals<'m, W>),
        value: &Meant<'m, W>,
        w: &mut W,
    ) {
        todo!()
    }

    /// Conjunction of all parameter-type requirements (held variants, uniqueness,
    /// and refinements) evaluated on `args`. Returns `None` if any requirement
    /// fails to lower or is currently under active refinement recursion.
    fn verified_param_ok(
        &mut self,
        (of, t): (Callable, TermRef<'m>),
        params: &[LocalRef<'m>],
        args: &Passed<'m, W>,
        bound: &BoundLocals<'m, W>,
        w: &mut W,
    ) -> Option<W::Truth> {
        todo!()
    }

    /// A recursive call in the domain: unfolds one structural step when called on a
    /// structurally matched constructed value or at a top-level refinement, else
    /// records the body-unfolding law and emits the symbolic application.
    fn call_recursive(
        &mut self,
        (t, of, args, ty): (TermRef<'m>, Callable, &Passed<'m, W>, TyId),
        values: &[W::Value],
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        w: &mut W,
    ) -> Result<(Meant<'m, W>, Meant<'m, W>), Why> {
        todo!()
    }

    /// The value of the root `root` of the body of `of`, called at `t`, in
    /// a frame that binds `bound`, also returning its structured [`Meant`] when
    /// it carries a `Made`, `Listed`, or `Known` representation.
    fn call_body_structured(
        &mut self,
        (of, t): (Callable, TermRef<'m>),
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        w: &mut W,
    ) -> (W::Value, Option<Meant<'m, W>>) {
        todo!()
    }

    /// That `applied`, the application of `of` called at `t`, is the value
    /// of the root `root` of its body.
    fn call_same(
        &mut self,
        (of, t): (Callable, TermRef<'m>),
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        applied: Meant<'m, W>,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }

    /// A call of a function or a definition whose body states only what
    /// its value is among and what holds of it: an application, with that
    /// assumed.
    fn call_contract(
        &mut self,
        (t, of, args): (TermRef<'m>, Callable, &Passed<'m, W>),
        values: &[W::Value],
        root: TermRef<'m>,
        bound: BoundLocals<'m, W>,
        limits: UndecidedBounds<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// A call of `of` that the domain knows only by its contract, or the
    /// checker computes: an application of a function of its own, with
    /// what the call's type asks assumed of the result.
    fn contract_applied(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        values: &[W::Value],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// States in the goal's own scope each call of `unstated` at its
    /// argument values, as a call written there is read, so each model of a
    /// question asked again gives it a value. Whether it stated one it had
    /// not.
    pub fn state(&mut self, unstated: &[Unstated<'m>], w: &mut W) -> bool {
        todo!()
    }

    /// States the call `one` at its argument values, where the goal read
    /// its term and no application of it is stated at those values.
    fn stated_at(&mut self, one: &Unstated<'m>, w: &mut W) -> Result<bool, Why> {
        todo!()
    }

    /// Whether the domain knows a call of `of` by a law of every call of it:
    /// it reads calls so, the goal rests on laws, and `of` reads no place.
    fn reads_by_law(&self, of: Callable, w: &W) -> bool {
        todo!()
    }

    /// The moments the frame on top reads, where the value of `of` rests on a
    /// place.
    fn placed_at(&self, of: Callable) -> Option<Moments> {
        todo!()
    }

    /// The calling key of `of` at the current frame: computed where the checker
    /// computes it, moment-indexed where it reads state, else its contract key.
    pub(super) fn calling_of(&self, of: ReadBy) -> CallingOf {
        todo!()
    }

    /// The function the call `t` of `of` at `args` is of: the one the
    /// checker computes, the one of a function that reads a place at the
    /// moments the frame reads, or the one its contract names.
    fn call_func(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Result<(W::Func, CallAt<'m>), Why> {
        todo!()
    }

    /// The application of the function of `of` at `values`, with no
    /// contract: what a call is as a value of the domain.
    fn application(
        &mut self,
        t: TermRef<'m>,
        of: ReadBy,
        args: &Passed<'m, W>,
        values: &[W::Value],
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// The meaning of a call of `target` at `args` that are all known: what
    /// the check computes, else its body that leaves nothing undecided. None
    /// where an argument is not known or the call is neither.
    fn called_known(
        &mut self,
        t: TermRef<'m>,
        target: CallTarget,
        args: &Passed<'m, W>,
        w: &mut W,
    ) -> Fold<Meant<'m, W>> {
        todo!()
    }

    /// The shared condition for a known call of `of` at `known` arguments of
    /// result type `ty`: a core op or native where it is one, else its sound
    /// body when its root is not undecided.
    fn known_callable_target(
        &mut self,
        of: Callable,
        known: Option<&[Value]>,
        ty: Option<TyId>,
        at: NodeRef,
        w: &mut W,
    ) -> Option<KnownTarget<'m, W>> {
        todo!()
    }

    /// The meaning of the root `root` of the body of `of`, called at `at`
    /// at known arguments, in a frame that binds `bound`: the frame of the
    /// call `t` where there is a term.
    fn known_body(
        &mut self,
        (of, term): (Callable, Option<TermRef<'m>>),
        (root, at): (TermRef<'m>, NodeRef),
        bound: BoundLocals<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The meaning of a call of `of` at `bound`, where `of` is declarative
    /// and each argument is known whole, as the interpretation computes it.
    /// None where it is not such a call or the computation knows no value.
    fn declarative_call(
        &mut self,
        of: Callable,
        bound: &BoundLocals<'m, W>,
        at: NodeRef,
    ) -> Option<Meaning<'m, W>> {
        todo!()
    }

    /// The meaning of `once` as the interpretation computes it once,
    /// charged to the goal as reading it here would charge it: the bodies
    /// its own terms read, and those of each const and declared value it
    /// read that the session has not, so a goal's meaning is the same
    /// whichever goal computed it. None where the computation knows no
    /// value, which a computation opened past the frames' bound, as one in
    /// a cycle is, never does.
    pub(super) fn computed_once(&mut self, once: Once, at: NodeRef) -> Option<Meaning<'m, W>> {
        todo!()
    }

    /// What `once` computes in this session, which is opened for it alone.
    fn computing(&mut self, once: &Once, w: &mut W) -> Computed {
        todo!()
    }

    /// What a call of `of` at `args` is known whole as.
    fn declarative_body(&mut self, of: FnId, args: &[KnownAs], w: &mut W) -> Option<KnownAs> {
        todo!()
    }

    /// Why a call at `at` has no meaning where the frames are open past
    /// the bound.
    fn past_frames(&self, at: NodeRef) -> Result<(), Why> {
        todo!()
    }

    /// The call of `of` (a function or inherent op) at the known `args`, with no
    /// term: what the check computes, else the meaning of its body with each parameter bound.
    pub(super) fn call_known(
        &mut self,
        of: Callable,
        args: &[Interim],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value of a call of the library native `function`, at the known
    /// `known`, reading this session through an evaluation.
    pub(super) fn native_call(
        &mut self,
        function: FnId,
        known: &[Value],
        at: NodeRef,
        w: &mut W,
    ) -> Evaluated {
        todo!()
    }

    /// The value of a call of the core native `native`, at the known `known`,
    /// reading this session through an evaluation.
    pub(super) fn core_native_call(
        &mut self,
        native: CoreNative,
        known: &[Value],
        at: NodeRef,
        w: &mut W,
    ) -> Evaluated {
        todo!()
    }

    /// Exact sequence-theory encoding of `under(p, q)` when `p` is a known
    /// concrete path, holding where the computed op holds at `q`. The op
    /// reads a `q` other than `""` by `q` less its trailing slashes, which
    /// holds only as a prefix of `p`, so each `q` is `""`, or a prefix of
    /// `p` that ends in no slash (`"/"` for the empty one) followed by
    /// slashes, and the op is asked at each of those.
    fn under_known_path(
        &mut self,
        args: &Passed<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        todo!()
    }

    /// The meaning of a call of `function` at the known `known` the check
    /// computes, as a library native or a model function: none where it is
    /// neither, and its reason where it gives no value there.
    pub(super) fn known_call(
        &mut self,
        function: Callable,
        known: &[Value],
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Option<Meaning<'m, W>> {
        todo!()
    }

    /// That the set `reached` a call `t` of the reach function `reach`
    /// gives holds nothing more than its contract asks: each member is
    /// one it starts from, or one an edge leads to from a member nearer
    /// the start, by a count of steps the call's own depth gives.
    fn call_reached_least(
        &mut self,
        (t, reach): (TermRef<'m>, Callable),
        args: &Passed<'m, W>,
        reached: &Meant<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That the step the goal is asked across makes a call of `callee`
    /// with the arguments `args`, or with any where none are written. Where
    /// a rule of a call the step makes names it to be made, it is that call
    /// itself, made or not. Elsewhere it is the domain's answer, tied
    /// outside a binder to every call the step makes, whatever rule records
    /// it and in whatever order.
    fn step_makes(
        &mut self,
        t: TermRef<'m>,
        callee: Callee,
        args: &[TermRef<'m>],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }
}

/// What a library native reads of the session that calls it at known
/// arguments: the one adapter of a session to std's [`Evaluating`].
pub(super) struct Evaluation<'s, 'm, W: World<'m>> {
    pub(super) session: &'s mut Session<'m, W>,
    pub(super) w: &'s mut W,
}

impl<'m, W: World<'m>> Evaluation<'_, 'm, W> {
    fn defined(
        &mut self,
        of: fair_sema::form::Valued,
        at: NodeRef,
    ) -> Option<fair_value::Evaluated> {
        todo!()
    }
}

impl<'m, W: World<'m>> crate::library::Evaluating for Evaluation<'_, 'm, W> {
    fn follow(&mut self, value: &EvalValue, at: NodeRef) -> Option<fair_value::Evaluated> {
        todo!()
    }

    fn edges<'v>(&self, edges: &'v [EvalValue]) -> Option<Vec<(&'v EvalValue, &'v EvalValue)>> {
        todo!()
    }

    fn folders(&self) -> Option<crate::library::Folders<'_>> {
        todo!()
    }

    fn delivered(&self) -> Option<&dyn crate::library::Delivered> {
        todo!()
    }
}

/// Whether a recursive call argument carries a known or structurally constructed
/// value that a match pattern can reduce.
fn is_structured_repr<'m, W: Theory<'m>>(arg: &Meant<'m, W>) -> bool {
    todo!()
}

/// Whether `root` structurally matches on a parameter bound to a constructed or
/// known value, avoiding spurious unrolling triggered solely by literal
/// accumulator/counter arguments (such as `line_no = 1`).
fn has_reducible_recursive_arg<'m, W: Theory<'m>>(
    root: TermRef<'m>,
    bound: &BoundLocals<'m, W>,
    args: &Passed<'m, W>,
) -> bool {
    todo!()
}

macro_rules! theory_dispatch {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
        /// The domain's theory of the native `op` at `values`, of `sort`: none
        /// where the domain has none, or the values are not its arguments.
        pub(super) fn by_theory<'m, W: super::theory::CoreNatives<'m>>(
            op: Op,
            values: &[W::Value],
            sort: &W::Sort,
            w: &mut W,
        ) -> Option<W::Value> {
            match op {
                $( Op::$variant => {
                    let [$first, $($rest),*] = values else {
                        return None;
                    };
                    super::theory::CoreNatives::$method(w, $first.clone(), $($rest.clone(),)* sort)
                } )*
            }
        }
    };
}

fair_terms::with_computations!(theory_dispatch);
