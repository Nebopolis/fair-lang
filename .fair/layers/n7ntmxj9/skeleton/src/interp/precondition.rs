//! Call precondition extraction and step-prefix checking across a step.
//!
//! Each call a step makes has rules relating the state it starts from (`from`)
//! to the state it leaves (`to`). This module extracts necessary pre-state
//! conditions from a call's rules without assuming those rules:
//! - direct pre-state conjuncts (no primed place, no call result, no made call),
//! - positive projection through `∧`, `∨`, `⇒`, `when`, and `match`,
//! - substitution and consistency of defining equalities (`v' = e`, `v'`, `¬v'`, `v' ≠ e`),
//! - numeric bound elimination (`L < v' ≤ U` and chained `lo' < hi'`), and
//! - the rules of each call a rule names (`when c then inner`), which hold beside
//!   the body's own, and what each call of the `do` list of one so named asks.

use std::collections::{BTreeMap, HashMap, HashSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::Rational;
use fair_names::symbols::{Callable, Doer, FieldId, FnId, Generic, RuleId};
use fair_sema::model::place::{Place, Root};
use fair_sema::model::{EffectCalls, Modelled};
use fair_sema::term::Contract;
use fair_syntax::NodeRef;
use fair_terms::{
    Arm, Binder, Binding, Callee, Domain, FieldSource, Form, HoleLimit, LocalRef, Logic, MemberIn,
    Operation, Ordered, PlaceRoot, TermRef, Undecided, Viewed, Written,
};
use fair_types::kind::TyId;
use fair_types::num::{NumBase, NumKind};
use fair_value::{EvalValue, Interim, Value};

use crate::moment::Moment;

use super::atom::{Atom, AtomOf, Site};
use super::handles::{Given, GivenOf, Why};
use super::machine::opened_rule;
use super::plan::{Made, Planned, StepPlan};
use super::session::{
    BoundLocals, CallReading, LocalBound, MadeAt, Meant, NamedCall, Opening, Repr, Session,
    Truthful, TypesAre,
};
use super::sorts::Shape;
use super::step::{Argued, bind_result};
use super::theory::{Readout, World};
use super::truths::{self, both, either, then};
use super::turns::Done;

/// Maximum nesting depth when inlining rule-named call preconditions.
const MAX_NAMED_DEPTH: usize = 8;

/// Maximum propagated lower bounds per post-variable to bound Fourier-Motzkin cost.
const MAX_BOUNDS_PER_VAR: usize = 32;

/// Identifies one call site in a step's execution order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CallIndex {
    /// Post-order index across `StepPlan::calls` (nested `do` calls before enclosing calls).
    Direct(usize),
    /// A writing op definition's own rules, checked after its `do` calls.
    Definition,
}

/// One call site in a step whose rules may impose preconditions on the caller's state.
#[derive(Clone, Copy, Debug)]
pub struct CallCheck<'m> {
    pub(super) index: CallIndex,
    callee: Option<Callee>,
    model: &'m Modelled,
}

impl<'m> CallCheck<'m> {
    pub(super) const fn new(
        index: CallIndex,
        callee: Option<Callee>,
        model: &'m Modelled,
    ) -> CallCheck<'m> {
        todo!()
    }

    /// Cited name of the called effect or op, or `None` for a writing definition's own rules.
    #[must_use]
    pub fn said(&self) -> Option<CitedText<Cited>> {
        todo!()
    }
}

/// A call's rule paired with its resolved callee frame and local bindings.
pub(super) struct CallRule<'m, W: World<'m>> {
    pub(super) contract: Contract<'m>,
    pub(super) frame: Opening<'m, W>,
    pub(super) bound: BoundLocals<'m, W>,
    pub(super) post: Post<'m>,
}

/// A resolved post-state variable (primed place or call result/answer).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct PostVar {
    atom: Atom,
}

struct PostDef<'m, W: World<'m>> {
    guard: Option<W::Truth>,
    var: PostVar,
    val: Meant<'m, W>,
    at: NodeRef,
}

#[derive(Clone)]
struct PostBound<'m, W: World<'m>> {
    guard: Option<W::Truth>,
    var: PostVar,
    bound: Meant<'m, W>,
    /// For ints: `bound + gap <= var` (lower) or `var + gap <= bound` (upper).
    gap: i128,
    /// For non-ints: strict `<` vs `<=`.
    strict: bool,
    kind: NumKind,
    /// Index of the originating `PostDef` when this bound came from a defining equality.
    from_def: Option<usize>,
}

struct PostOrderRel<T> {
    guard: Option<T>,
    left: PostVar,
    right: PostVar,
    gap: i128,
    strict: bool,
    kind: NumKind,
}

/// Constraints collected within one conjunctive branch of a call's rules.
struct PreScope<'m, W: World<'m>> {
    truths: Vec<W::Truth>,
    defs: Vec<PostDef<'m, W>>,
    neqs: Vec<PostDef<'m, W>>,
    lowers: Vec<PostBound<'m, W>>,
    uppers: Vec<PostBound<'m, W>>,
    rels: Vec<PostOrderRel<W::Truth>>,
}

impl<'m, W: World<'m>> PreScope<'m, W> {
    const fn new() -> Self {
        todo!()
    }
}

/// Whether `w` knows `truth` to be true.
fn is_known<'m, W: World<'m>>(truth: &W::Truth, w: &W) -> bool {
    todo!()
}

/// Whether `t`, as a rule that holds makes it, names a call of the step
/// through the body of a function it calls.
pub(super) fn names_calls(model: &Modelled, t: TermRef<'_>) -> bool {
    todo!()
}

/// Syntactic key for counting how many constraints touch a primed place or result.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum SynthPostKey {
    Held(fair_names::symbols::forms::StatePlace, Vec<FieldId>),
    Local(NodeRef, Vec<FieldId>),
}

impl SynthPostKey {
    /// The key of the primed place `place`.
    fn of(place: &fair_terms::Place<Viewed<'_>>) -> SynthPostKey {
        todo!()
    }
}

/// Collects every call site in `plan` whose rules may impose a precondition.
pub(super) fn collect_plan_checks<'m>(
    model: &'m Modelled,
    plan: &StepPlan<'m>,
) -> Vec<CallCheck<'m>> {
    todo!()
}

fn collect_made_checks<'m>(
    model: &'m Modelled,
    made: &Made<'m>,
    next_direct: &mut usize,
    out: &mut Vec<CallCheck<'m>>,
) {
    todo!()
}

/// Whether a call of `callee` that a rule names may ask something of the state
/// it is made in, itself or by a call its `do` list makes.
fn callee_may_ask(model: &Modelled, callee: Callee, depth: usize) -> bool {
    todo!()
}

/// Fast syntactic filter: returns `true` when `rules` may impose any non-trivial
/// pre-state condition (unprimed conjunct, branching pre-condition, rule-named call
/// with a precondition, or >= 2 constraints touching the same post-state place).
fn rules_may_have_precondition(model: &Modelled, rules: &[RuleId], depth: usize) -> bool {
    todo!()
}

fn scan_term_for_precondition(
    model: &Modelled,
    t: TermRef<'_>,
    post: &Post<'_>,
    post_counts: &mut BTreeMap<SynthPostKey, usize>,
    depth: usize,
) -> bool {
    todo!()
}

fn count_post_constraint(
    l: TermRef<'_>,
    r: TermRef<'_>,
    post: &Post<'_>,
    post_counts: &mut BTreeMap<SynthPostKey, usize>,
) {
    todo!()
}

fn synth_post_key(t: TermRef<'_>, post: &Post<'_>) -> Option<SynthPostKey> {
    todo!()
}

/// What the calls are that a rule of a call names.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Names {
    /// Calls that are made, whose rules hold beside the rule.
    #[default]
    Made,
    /// The same, where some rule of the body also states what one of them
    /// writes, so what each says of it has to agree.
    MadeAndStated,
    /// Calls that the `do` list of the body makes, or does not: a claim of it.
    Listed(Doer),
    /// Calls that are read over.
    PassedOver,
}

/// What a rule of a call reads that the call gives a value: each local that
/// stands for its result, and each place it primes but those `settled`, which
/// the calls of its `do` list hold already.
#[derive(Clone, Default)]
pub(super) struct Post<'m> {
    locals: Vec<LocalRef<'m>>,
    settled: Vec<SynthPostKey>,
    names: Names,
}

impl<'m> Post<'m> {
    /// Whether the call gives `local` its value.
    fn is_given(&self, local: LocalRef<'_>) -> bool {
        todo!()
    }

    /// Whether the call gives the primed place `place` its value.
    fn is_left(&self, place: &fair_terms::Place<Viewed<'_>>) -> bool {
        todo!()
    }

    /// Whether a call the rule names is made as the rule says.
    fn makes_calls(&self) -> bool {
        todo!()
    }

    /// It with each of `locals` given by the call too.
    fn with(&self, locals: impl IntoIterator<Item = LocalRef<'m>>) -> Post<'m> {
        todo!()
    }
}

pub(super) fn post_of<'m>(model: &Modelled, contract: Contract<'m>) -> Post<'m> {
    todo!()
}

fn callee_rules_for(model: &Modelled, callee: Callee) -> Vec<RuleId> {
    todo!()
}

/// Whether `t` mentions any post-state value (primed place, call result/answer,
/// `.result`/`.answer`, or a made call in positive making position).
pub(super) fn term_touches_post(
    t: TermRef<'_>,
    post: &Post<'_>,
    call_reading_is_make: bool,
) -> bool {
    todo!()
}

fn op_touches_post(
    op: &Operation<Viewed<'_>>,
    post: &Post<'_>,
    call_reading_is_make: bool,
) -> bool {
    todo!()
}

fn domain_touches_post(domain: &Domain<Viewed<'_>>, post: &Post<'_>) -> bool {
    todo!()
}

fn binder_touches_post(
    binder: &Binder<Viewed<'_>>,
    post: &Post<'_>,
    call_reading_is_make: bool,
) -> bool {
    todo!()
}

fn undecided_touches_post(undecided: &Undecided<Viewed<'_>>, post: &Post<'_>) -> bool {
    todo!()
}

fn join_guard<'m, W: World<'m>>(
    a: Option<W::Truth>,
    b: Option<W::Truth>,
    w: &mut W,
) -> Option<W::Truth> {
    todo!()
}

fn guard_truth<'m, W: World<'m>>(guard: Option<W::Truth>, truth: W::Truth, w: &mut W) -> W::Truth {
    todo!()
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Every call site of this step whose rules may impose a precondition.
    #[must_use]
    pub(super) fn call_checks(&self) -> Vec<CallCheck<'m>> {
        todo!()
    }

    /// What `rules`, those of one call of the step or of a definition, ask of
    /// the state it is made in, so that some values of what it leaves at `to`
    /// meet them. None where they ask nothing.
    pub(super) fn call_asks(
        &mut self,
        rules: Vec<CallRule<'m, W>>,
        to: Moment,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        todo!()
    }

    /// Collects what `rules`, those of one call, ask where `guard` holds. Its
    /// `do` list has written each place of `done` before they are read.
    fn collect_rules(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<&W::Truth>,
        rules: Vec<CallRule<'m, W>>,
        done: &[Place],
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    /// Adds to `post` each place that `contract`, the rule in the frame on top,
    /// primes and one of `done` holds.
    fn settle(&self, post: &mut Post<'m>, contract: Contract<'m>, done: &[Place]) {
        todo!()
    }

    /// Each place the step writes of which `contract`, a rule of a call it
    /// makes read in the frame on top, says the value where it holds, with it.
    pub(super) fn left_said(
        &mut self,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Vec<(Atom, EvalValue)> {
        todo!()
    }

    /// Collects the equations of `t`, which holds, those of the arm a
    /// `match` takes included.
    fn collect_said(
        &mut self,
        scope: &mut PreScope<'m, W>,
        t: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    fn resolve_post_var(&self, t: TermRef<'m>, post: &Post<'m>) -> Option<(PostVar, TyId)> {
        todo!()
    }

    fn collect_positive(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        t: TermRef<'m>,
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    /// Collects what the rules of the call `t` of `callee` with `args`, which a
    /// rule names, ask beside the body's own: it finds what the body finds and
    /// leaves what the body leaves. Where it has a `do`, each call of that is
    /// asked from the state the one before it left.
    fn collect_named(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<&W::Truth>,
        (t, callee, args): (TermRef<'m>, Callee, &[TermRef<'m>]),
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    /// Collects what `one`, made at the first of `moments` and leaving the
    /// second, asks: each call of its `do` list, then its rules. What each call
    /// of the list says is given where that call can hold, as what a call the
    /// step makes before this one says is.
    fn collect_call(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<&W::Truth>,
        one: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    /// Gives that each place the `do` list `done` wrote holds at `to` what the
    /// last of its calls left, and `there` as it was. Where another list wrote
    /// one of them too, only one of the two is made: `there` with it instead.
    fn settled_at(
        &mut self,
        done: &Done,
        (to, at): (Moment, NodeRef),
        there: Option<W::Truth>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        todo!()
    }

    /// What `call` asks of the state it is made in, as [`Self::collect_call`]
    /// collects it. None where it asks nothing.
    fn asked_of(
        &mut self,
        call: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        depth: usize,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        todo!()
    }

    /// Gives what `call` says, made where `there` holds.
    fn give_said(
        &mut self,
        call: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        there: Option<&W::Truth>,
        w: &mut W,
    ) {
        todo!()
    }

    /// Collects what `t`, which holds, asks of what the call leaves: no join
    /// of parts, and no call.
    fn collect_left(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        t: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    /// Collects what the body of the function `of`, called as `t`, asks where
    /// it holds. A body whose arguments a call of the step gives, or one
    /// nested too deep, asks nothing here.
    fn collect_body(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        (t, of, args): (TermRef<'m>, FnId, &[TermRef<'m>]),
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    /// Collects what the `∀` or `∃` of `t` asks of each tuple of the members
    /// it lists, as a conjunction or a disjunction of its body does. One
    /// that lists none, or whose filter reads what a call leaves, asks
    /// nothing here.
    fn collect_members(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        (t, binder): (TermRef<'m>, &Binder<Viewed<'m>>),
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    fn collect_negated(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        of: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    fn collect_bool_post(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        t: TermRef<'m>,
        value: bool,
        post: &Post<'m>,
    ) -> Result<(), Why> {
        todo!()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "match precondition projection carries scope, guard, match parts, post locals, and recursion depth"
    )]
    fn collect_match(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        subjects: &[TermRef<'m>],
        arms: &[Arm<Viewed<'m>>],
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    pub(super) fn build_call_rules(
        &mut self,
        ((callee, site), effect_rules): ((Callee, &Site), &[RuleId]),
        (argued, types): (&[Argued<'m, W>], &TypesAre<'m, W>),
        (from, to): (crate::moment::Moment, crate::moment::Moment),
        w: &mut W,
    ) -> Result<Vec<CallRule<'m, W>>, Why> {
        todo!()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "equality collection takes scope, guard, site, operands, negation flag, and post locals"
    )]
    fn collect_equal(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        at: NodeRef,
        l: TermRef<'m>,
        r: TermRef<'m>,
        negated: bool,
        post: &Post<'m>,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "order collection takes scope, guard, operator, number kind, operands, and post locals"
    )]
    fn collect_order(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        op: Ordered,
        kind: NumKind,
        l: TermRef<'m>,
        r: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) -> Result<(), Why> {
        todo!()
    }

    fn finish_pre_scope(
        &mut self,
        mut scope: PreScope<'m, W>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        todo!()
    }

    fn promote_defs_to_bounds(&mut self, scope: &mut PreScope<'m, W>) {
        todo!()
    }

    fn compare_bounds(
        &mut self,
        lower: &PostBound<'m, W>,
        upper: &PostBound<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Registers deterministic made calls from calls after the checked call so
    /// step-level call reads (such as `¬store.write(fa)`) see later gated calls
    /// without assuming those later calls' non-call rules.
    pub(super) fn register_deterministic_made_calls(
        &mut self,
        rules: &[CallRule<'m, W>],
        w: &mut W,
    ) {
        todo!()
    }

    fn register_made_in_term(
        &mut self,
        guard: Option<W::Truth>,
        t: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) {
        todo!()
    }
}

fn propagate_lower_bounds<'m, W: World<'m>>(
    lowers: &mut Vec<PostBound<'m, W>>,
    rels: &[PostOrderRel<W::Truth>],
    w: &mut W,
) {
    todo!()
}

const fn flip_order(op: Ordered) -> Ordered {
    todo!()
}
