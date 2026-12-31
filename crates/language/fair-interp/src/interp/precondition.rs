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
use super::theory::World;
use super::truths::{self, Reach, both, either, is_known, then};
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
    /// The rules that say what a step no machine takes does, checked after the
    /// calls of its `do` list.
    Own,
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
        CallCheck {
            index,
            callee,
            model,
        }
    }

    /// Cited name of the called effect or op, or `None` for a writing definition's own rules.
    #[must_use]
    pub fn said(&self) -> Option<CitedText<Cited>> {
        let callee = self.callee?;
        let symbols = self.model.signed().names().symbols();
        Some(CitedText::new().cite(symbols.path(callee.symbol())))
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
        Self {
            truths: Vec::new(),
            defs: Vec::new(),
            neqs: Vec::new(),
            lowers: Vec::new(),
            uppers: Vec::new(),
            rels: Vec::new(),
        }
    }

    fn extend(&mut self, other: Self) {
        self.truths.extend(other.truths);
        self.defs.extend(other.defs);
        self.neqs.extend(other.neqs);
        self.lowers.extend(other.lowers);
        self.uppers.extend(other.uppers);
        self.rels.extend(other.rels);
    }
}

/// Whether `t`, as a rule that holds makes it, names a call of the step
/// through the body of a function it calls.
pub(super) fn names_calls(model: &Modelled, t: TermRef<'_>) -> bool {
    let mut seen = HashSet::new();
    let mut names = |t: TermRef<'_>| {
        let made = t.calls_made(model.signed()).into_iter();
        let made = made
            .filter(|(_, made, _)| *made)
            .map(|(call, ..)| call.callee);
        let mut through = Vec::new();
        for callee in made {
            match callee {
                Callee::Made(_) => return Err(()),
                Callee::Fn(of) if seen.insert(of) => through.push(of),
                Callee::Fn(_) | Callee::Method(_) | Callee::Provided(_) => {}
            }
        }
        Ok(through)
    };
    let Ok(mut open) = names(t) else {
        return true;
    };
    while let Some(of) = open.pop() {
        let Ok(Some(body)) = model.bodies().open(Callable::Fn(of)) else {
            continue;
        };
        match names(body.root()) {
            Ok(through) => open.extend(through),
            Err(()) => return true,
        }
    }
    false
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
        match place.root {
            PlaceRoot::Held(held) => SynthPostKey::Held(held, place.fields.clone()),
            PlaceRoot::Local(local) => SynthPostKey::Local(local.at(), place.fields.clone()),
        }
    }
}

/// Collects every call site in `plan` whose rules may impose a precondition.
pub(super) fn collect_plan_checks<'m>(
    model: &'m Modelled,
    plan: &StepPlan<'m>,
) -> Vec<CallCheck<'m>> {
    let mut out = Vec::new();
    let mut next_direct = 0;
    for made in &plan.calls {
        collect_made_checks(model, made, &mut next_direct, &mut out);
    }
    if let Planned::Lone(lone) = plan.of
        && !lone.asks_its_caller()
    {
        let states_called = lone.doer().is_some_and(|doer| model.states_called(doer));
        if states_called || rules_may_have_precondition(model, lone.says(), 0) {
            out.push(CallCheck::new(CallIndex::Own, None, model));
        }
    }
    out
}

fn collect_made_checks<'m>(
    model: &'m Modelled,
    made: &Made<'m>,
    next_direct: &mut usize,
    out: &mut Vec<CallCheck<'m>>,
) {
    for nested in &made.nested {
        collect_made_checks(model, nested, next_direct, out);
    }
    let idx = *next_direct;
    *next_direct += 1;
    let callee = made.call.callee;
    let mut all_rules: Vec<RuleId> = made.rules.to_vec();
    if let Some((op, _)) = callee.stepped_on_value(model.signed().sigs()) {
        for (rule, _) in model.promised(fair_terms::ReadBy::Op(op)) {
            all_rules.push(rule);
        }
    }
    let states_called = (callee.doer()).is_some_and(|doer| model.states_called(doer));
    if states_called || rules_may_have_precondition(model, &all_rules, 0) {
        out.push(CallCheck::new(CallIndex::Direct(idx), Some(callee), model));
    }
}

/// Whether a call of `callee` that a rule names may ask something of the state
/// it is made in, itself or by a call its `do` list makes.
fn callee_may_ask(model: &Modelled, callee: Callee, depth: usize) -> bool {
    if depth > MAX_NAMED_DEPTH {
        return false;
    }
    if rules_may_have_precondition(model, &callee_rules_for(model, callee), depth) {
        return true;
    }
    let Some(doer) = callee.doer() else {
        return false;
    };
    let calls = match model.effect_calls(doer) {
        EffectCalls::Calls(calls) => calls,
        EffectCalls::None => Vec::new(),
        EffectCalls::Open(_) => return true,
    };
    let mut done = calls.into_iter().flatten();
    model.states_called(doer) || done.any(|(callee, _)| callee_may_ask(model, callee, depth + 1))
}

/// Fast syntactic filter: returns `true` when `rules` may impose any non-trivial
/// pre-state condition (unprimed conjunct, branching pre-condition, rule-named call
/// with a precondition, or >= 2 constraints touching the same post-state place).
fn rules_may_have_precondition(model: &Modelled, rules: &[RuleId], depth: usize) -> bool {
    if rules.is_empty() || depth > MAX_NAMED_DEPTH {
        return false;
    }
    let mut post_counts: BTreeMap<SynthPostKey, usize> = BTreeMap::new();
    for &rule in rules {
        let Ok(contract) = opened_rule(model, rule) else {
            return true;
        };
        let post = post_of(model, contract);
        if scan_term_for_precondition(model, contract.then(), &post, &mut post_counts, depth) {
            return true;
        }
    }
    post_counts.values().any(|&count| count >= 2)
}

fn scan_term_for_precondition(
    model: &Modelled,
    t: TermRef<'_>,
    post: &Post<'_>,
    post_counts: &mut BTreeMap<SynthPostKey, usize>,
    depth: usize,
) -> bool {
    if !term_touches_post(t, post, post.makes_calls()) {
        return !matches!(t.form(), Form::Known(Written::Truth(true)));
    }
    match t.form() {
        Form::Narrowed(inner) => scan_term_for_precondition(model, inner, post, post_counts, depth),
        Form::Op(Operation::Logic(Logic::And, [a, b])) => {
            scan_term_for_precondition(model, a, post, post_counts, depth)
                || scan_term_for_precondition(model, b, post, post_counts, depth)
        }
        Form::Op(Operation::Logic(Logic::Implies, [ant, cons])) => {
            !term_touches_post(ant, post, false)
                && scan_term_for_precondition(model, cons, post, post_counts, depth)
        }
        Form::Op(Operation::Logic(Logic::Or, [a, b])) => {
            let mut left = BTreeMap::new();
            let mut right = BTreeMap::new();
            let l_has = scan_term_for_precondition(model, a, post, &mut left, depth)
                || left.values().any(|&c| c >= 2);
            let r_has = scan_term_for_precondition(model, b, post, &mut right, depth)
                || right.values().any(|&c| c >= 2);
            l_has && r_has
        }
        Form::Match(_, arms) => arms.iter().any(|arm| {
            let mut branch = BTreeMap::new();
            scan_term_for_precondition(model, arm.value, post, &mut branch, depth)
                || branch.values().any(|&c| c >= 2)
        }),
        Form::Call(callee, _, _) if matches!(callee, Callee::Made(_)) => {
            callee_may_ask(model, callee, depth + 1)
        }
        // What the body says of one member it may say again of another.
        Form::Binder(Binder::Value {
            quant: Binding::Every | Binding::Some,
            body,
            ..
        }) => {
            let mut member = BTreeMap::new();
            scan_term_for_precondition(model, body, post, &mut member, depth) || !member.is_empty()
        }
        Form::Op(Operation::Equal(_, _, [l, r]) | Operation::Order(_, _, [l, r])) => {
            count_post_constraint(l, r, post, post_counts);
            false
        }
        Form::Op(Operation::Not { of, .. }) => {
            if let Form::Op(Operation::Equal(_, _, [l, r]) | Operation::Order(_, _, [l, r])) =
                of.form()
            {
                count_post_constraint(l, r, post, post_counts);
            } else if let Some(key) = synth_post_key(of, post) {
                *post_counts.entry(key).or_insert(0) += 1;
            }
            false
        }
        _ => {
            if let Some(key) = synth_post_key(t, post) {
                *post_counts.entry(key).or_insert(0) += 1;
            }
            false
        }
    }
}

fn count_post_constraint(
    l: TermRef<'_>,
    r: TermRef<'_>,
    post: &Post<'_>,
    post_counts: &mut BTreeMap<SynthPostKey, usize>,
) {
    match (synth_post_key(l, post), synth_post_key(r, post)) {
        (Some(lk), Some(rk)) => {
            *post_counts.entry(lk).or_insert(0) += 1;
            *post_counts.entry(rk).or_insert(0) += 1;
        }
        (Some(k), None) if !term_touches_post(r, post, false) => {
            *post_counts.entry(k).or_insert(0) += 1;
        }
        (None, Some(k)) if !term_touches_post(l, post, false) => {
            *post_counts.entry(k).or_insert(0) += 1;
        }
        _ => {}
    }
}

fn synth_post_key(t: TermRef<'_>, post: &Post<'_>) -> Option<SynthPostKey> {
    match t.form() {
        Form::Narrowed(inner) => synth_post_key(inner, post),
        Form::Op(Operation::Coerce(how, inner)) if how.keeps_form() => synth_post_key(inner, post),
        Form::Primed(place) => post.is_left(&place).then(|| SynthPostKey::of(&place)),
        Form::Local(local) if post.is_given(local) => {
            Some(SynthPostKey::Local(local.at(), Vec::new()))
        }
        Form::Op(Operation::Field(field, base)) => {
            let mut key = synth_post_key(base, post)?;
            match &mut key {
                SynthPostKey::Held(_, fields) | SynthPostKey::Local(_, fields) => {
                    fields.push(field);
                }
            }
            Some(key)
        }
        _ => None,
    }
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
        self.locals.contains(&local)
    }

    /// Whether the call gives the primed place `place` its value.
    fn is_left(&self, place: &fair_terms::Place<Viewed<'_>>) -> bool {
        self.settled.is_empty() || !self.settled.contains(&SynthPostKey::of(place))
    }

    /// Whether a call the rule names is made as the rule says.
    fn makes_calls(&self) -> bool {
        !matches!(self.names, Names::Listed(_))
    }

    /// It with each of `locals` given by the call too.
    fn with(&self, locals: impl IntoIterator<Item = LocalRef<'m>>) -> Post<'m> {
        let mut post = self.clone();
        post.locals.extend(locals);
        post
    }
}

pub(super) fn post_of<'m>(model: &Modelled, contract: Contract<'m>) -> Post<'m> {
    let answer = contract.answering().answer;
    let answer = answer.filter(|answer| Some(*answer) != contract.result());
    let names = match contract.doer() {
        Some(doer) if model.lists_calls(doer) => Names::Listed(doer),
        Some(doer) if model.states_called(doer) => Names::MadeAndStated,
        Some(_) | None => Names::Made,
    };
    Post {
        locals: contract.result().into_iter().chain(answer).collect(),
        settled: Vec::new(),
        names,
    }
}

fn callee_rules_for(model: &Modelled, callee: Callee) -> Vec<RuleId> {
    let mut rules: Vec<RuleId> = model.footprint(callee).rules().to_vec();
    if let Some((op, _)) = callee.stepped_on_value(model.signed().sigs()) {
        for (rule, _) in model.promised(fair_terms::ReadBy::Op(op)) {
            rules.push(rule);
        }
    }
    rules
}

/// Whether `t` mentions any post-state value (primed place, call result/answer,
/// `.result`/`.answer`, or a made call in positive making position).
pub(super) fn term_touches_post(
    t: TermRef<'_>,
    post: &Post<'_>,
    call_reading_is_make: bool,
) -> bool {
    match t.form() {
        Form::Primed(place) => post.is_left(&place),
        Form::Gave(_) => true,
        Form::Local(local) => post.is_given(local),
        Form::Call(callee, _, args) => {
            if matches!(callee, Callee::Made(_)) && call_reading_is_make {
                return true;
            }
            args.iter().any(|arg| term_touches_post(*arg, post, false))
        }
        Form::Op(op) => op_touches_post(&op, post, call_reading_is_make),
        Form::Computed(_, _, args) | Form::Error(_, args) => {
            args.iter().any(|arg| term_touches_post(*arg, post, false))
        }
        Form::Match(subjects, arms) => {
            subjects.iter().any(|s| term_touches_post(*s, post, false))
                || arms.iter().any(|arm| {
                    arm.when.is_some_and(|w| term_touches_post(w, post, false))
                        || term_touches_post(arm.value, post, call_reading_is_make)
                })
        }
        Form::Takes(cases) => cases
            .iter()
            .any(|(s, _)| term_touches_post(*s, post, false)),
        Form::Narrowed(inner) => term_touches_post(inner, post, call_reading_is_make),
        Form::Binder(binder) => binder_touches_post(&binder, post, call_reading_is_make),
        Form::Undecided(undecided) => undecided_touches_post(&undecided, post),
        Form::Known(_) | Form::Held(_) | Form::Atom(_) | Form::Temporal(_) => false,
    }
}

fn op_touches_post(
    op: &Operation<Viewed<'_>>,
    post: &Post<'_>,
    call_reading_is_make: bool,
) -> bool {
    match op {
        Operation::Logic(Logic::And | Logic::Or, [a, b]) => {
            term_touches_post(*a, post, call_reading_is_make)
                || term_touches_post(*b, post, call_reading_is_make)
        }
        Operation::Logic(Logic::Implies, [ant, cons]) => {
            term_touches_post(*ant, post, false)
                || term_touches_post(*cons, post, call_reading_is_make)
        }
        Operation::Logic(Logic::Iff, [a, b])
        | Operation::Equal(_, _, [a, b])
        | Operation::Order(_, _, [a, b])
        | Operation::Arith(_, _, [a, b])
        | Operation::SetOp(_, [a, b])
        | Operation::Subset([a, b])
        | Operation::Concat([a, b])
        | Operation::Range([a, b])
        | Operation::Fill([a, b]) => {
            term_touches_post(*a, post, false) || term_touches_post(*b, post, false)
        }
        Operation::Not { of, .. }
        | Operation::Neg(_, of)
        | Operation::Field(_, of)
        | Operation::TupleIndex(_, of)
        | Operation::ArmField(_, of)
        | Operation::Coerce(_, of) => term_touches_post(*of, post, false),
        Operation::List(items) | Operation::Set(items) | Operation::Tuple(items) => items
            .iter()
            .any(|item| term_touches_post(*item, post, false)),
        Operation::Map(entries) => entries
            .iter()
            .any(|(k, v)| term_touches_post(*k, post, false) || term_touches_post(*v, post, false)),
        Operation::Make {
            spreads, fields, ..
        } => {
            spreads.iter().any(|s| term_touches_post(*s, post, false))
                || fields.iter().any(|(_, src)| match src {
                    FieldSource::Given { term, .. } => term_touches_post(*term, post, false),
                    FieldSource::Spread { .. } | FieldSource::Default => false,
                })
        }
        Operation::Member { elem, of, .. } => {
            term_touches_post(*elem, post, false)
                || match of {
                    MemberIn::Collection(c, _) => term_touches_post(*c, post, false),
                    MemberIn::Range(r) => {
                        term_touches_post(r.low, post, false)
                            || term_touches_post(r.high, post, false)
                    }
                    MemberIn::Type(..) => false,
                }
        }
    }
}

fn domain_touches_post(domain: &Domain<Viewed<'_>>, post: &Post<'_>) -> bool {
    match domain {
        Domain::Collection(c) => term_touches_post(*c, post, false),
        Domain::Range(r) => {
            term_touches_post(r.low, post, false) || term_touches_post(r.high, post, false)
        }
        Domain::Type(_) => false,
    }
}

fn binder_touches_post(
    binder: &Binder<Viewed<'_>>,
    post: &Post<'_>,
    call_reading_is_make: bool,
) -> bool {
    match binder {
        Binder::Value {
            over, filter, body, ..
        } => {
            domain_touches_post(over, post)
                || filter.is_some_and(|f| term_touches_post(f, post, false))
                || term_touches_post(*body, post, call_reading_is_make)
        }
        Binder::ByKeys {
            over, filter, keys, ..
        } => {
            domain_touches_post(over, post)
                || filter.is_some_and(|f| term_touches_post(f, post, false))
                || keys.iter().any(|(k, _)| term_touches_post(*k, post, false))
        }
    }
}

fn undecided_touches_post(undecided: &Undecided<Viewed<'_>>, post: &Post<'_>) -> bool {
    match undecided {
        Undecided::Hole { bound, interim } => {
            bound.is_some_and(|b| match b {
                HoleLimit::In(d) => domain_touches_post(&d, post),
                HoleLimit::Where(c) => term_touches_post(c.holds, post, false),
            }) || interim.is_some_and(|t| term_touches_post(t, post, false))
        }
        Undecided::Among { of, holds } => {
            domain_touches_post(of, post)
                || holds.is_some_and(|c| term_touches_post(c.holds, post, false))
        }
        Undecided::Extreme(t) => term_touches_post(*t, post, false),
    }
}

fn join_guard<'m, W: World<'m>>(
    a: Option<W::Truth>,
    b: Option<W::Truth>,
    w: &mut W,
) -> Option<W::Truth> {
    match (a, b) {
        (None, other) | (other, None) => other,
        (Some(a), Some(b)) => Some(both(a, &b, w)),
    }
}

fn guard_truth<'m, W: World<'m>>(guard: Option<W::Truth>, truth: W::Truth, w: &mut W) -> W::Truth {
    match guard {
        Some(g) => then(g, &truth, w),
        None => truth,
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Every call site of this step whose rules may impose a precondition.
    #[must_use]
    pub(super) fn call_checks(&self) -> Vec<CallCheck<'m>> {
        (self.plan()).map_or_else(Vec::new, |plan| collect_plan_checks(self.model, &plan))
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
        let plan = self
            .plan()
            .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
        let done = plan.done(to);
        let done: Vec<Place> = (done.places().into_iter().flatten())
            .filter(|place| self.does_to(to, place).kept())
            .cloned()
            .collect();
        let mut scope = PreScope::new();
        self.collect_rules(&mut scope, None, rules, &done, 0, w)?;
        self.finish_pre_scope(&mut scope, w)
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
        for rule in rules {
            let (contract, mut post) = (rule.contract, rule.post);
            let frame = Opening {
                instance: self.standing_of(contract),
                reading: match post.names {
                    Names::Listed(doer) => CallReading::Listed(doer),
                    Names::Made | Names::MadeAndStated | Names::PassedOver => CallReading::Read,
                },
                ..rule.frame
            };
            self.framed(frame, rule.bound, |session| -> Result<(), Why> {
                session.settle(&mut post, contract, done);
                let (guard, then) = (guard.cloned(), contract.then());
                match contract.when() {
                    Some(when) => {
                        session.collect_implied(scope, guard, (when, then), &post, depth, w)
                    }
                    None => session.collect_positive(scope, guard, then, &post, depth, w),
                }
            })?;
        }
        Ok(())
    }

    /// Adds to `post` each place that `contract`, the rule in the frame on top,
    /// primes and one of `done` holds.
    fn settle(&self, post: &mut Post<'m>, contract: Contract<'m>, done: &[Place]) {
        let (_, Some(next)) = self.moments() else {
            return;
        };
        for term in contract.when().into_iter().chain([contract.then()]) {
            for place in term.step_effects(self.model.signed()).1 {
                let held = self.place_at(&place, next).and_then(|atom| atom.place());
                if held.is_some_and(|held| done.iter().any(|one| one.holds(&held))) {
                    post.settled.push(SynthPostKey::of(&place.viewed()));
                }
            }
        }
    }

    /// Each place the step writes of which `contract`, a rule of a call it
    /// makes read in the frame on top, says the value where it holds, with it.
    pub(super) fn left_said(
        &mut self,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Vec<(Atom, EvalValue)> {
        // What a call it names says of a place is that call's to say.
        let post = Post {
            names: Names::PassedOver,
            ..post_of(self.model, contract)
        };
        if let Some(when) = contract.when() {
            let holds = self.truth_term(when, w);
            if !holds.is_ok_and(|holds| is_known(&holds, true, w)) {
                return Vec::new();
            }
        }
        let mut scope = PreScope::new();
        // What it says beside a part that does not read stands.
        let _ = self.collect_said(&mut scope, contract.then(), &post, w);
        let known = scope.defs.into_iter().filter_map(|def| {
            if def.guard.is_some_and(|guard| !is_known(&guard, true, w)) {
                return None;
            }
            let value = def.val.whole()?.clone().leave().ok()?;
            Some((def.var.atom, value))
        });
        known.collect()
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
        match t.form() {
            Form::Narrowed(inner) => self.collect_said(scope, inner, post, w),
            Form::Op(Operation::Logic(Logic::And, [a, b])) => {
                self.collect_said(scope, a, post, w)?;
                self.collect_said(scope, b, post, w)
            }
            Form::Op(Operation::Logic(Logic::Implies, [when, then])) => {
                let holds = self.truth_term(when, w)?;
                if is_known(&holds, true, w) {
                    self.collect_said(scope, then, post, w)?;
                }
                Ok(())
            }
            Form::Match(subjects, arms) => {
                let truth_ty = self.truth_ty()?;
                // An arm whose test is not known is read as the next one is.
                let mut read = 0;
                let mut own = PreScope::new();
                self.matched_with(
                    &subjects,
                    &arms,
                    truth_ty,
                    |session, body, w| {
                        read += 1;
                        session.collect_said(&mut own, body, post, w)?;
                        Ok(Meant::known(Interim::from(Value::Truth(true)), truth_ty))
                    },
                    w,
                )?;
                if read == 1 {
                    scope.defs.append(&mut own.defs);
                }
                Ok(())
            }
            _ => self.collect_positive(scope, None, t, post, 0, w),
        }
    }

    fn resolve_post_var(&self, t: TermRef<'m>, post: &Post<'m>) -> Option<(PostVar, TyId)> {
        match t.form() {
            Form::Narrowed(inner) => self.resolve_post_var(inner, post),
            // One read at a type that asks less, or more, is the same place.
            Form::Op(Operation::Coerce(how, inner)) if how.keeps_form() => {
                self.resolve_post_var(inner, post)
            }
            Form::Primed(place) if post.is_left(&place) => {
                let (_, to) = self.moments();
                let to = to?;
                let root = match place.root {
                    PlaceRoot::Held(held) => Atom::of(AtomOf::Held(Root::of(held), to)),
                    PlaceRoot::Local(local) => match self.stands(local) {
                        Ok(LocalBound::Place(atom)) => atom.at(to),
                        Ok(LocalBound::Value(_) | LocalBound::Provided(..)) => return None,
                        Err(_) => self.held_atom(local, to)?,
                    },
                };
                Some((
                    PostVar {
                        atom: root.under(&place.fields),
                    },
                    t.ty(),
                ))
            }
            Form::Op(Operation::Field(field, base)) => {
                let (PostVar { atom }, _) = self.resolve_post_var(base, post)?;
                Some((
                    PostVar {
                        atom: atom.with(field),
                    },
                    t.ty(),
                ))
            }
            Form::Local(local) if post.is_given(local) => match self.stands(local) {
                Ok(LocalBound::Place(atom)) => Some((PostVar { atom }, t.ty())),
                Ok(LocalBound::Value(_) | LocalBound::Provided(..)) | Err(_) => None,
            },
            _ => None,
        }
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
        if !self.reads_left(t, post) {
            if matches!(t.form(), Form::Known(Written::Truth(true))) {
                return Ok(());
            }
            let truth = self.truth_term(t, w)?;
            scope.truths.push(guard_truth(guard, truth, w));
            return Ok(());
        }
        match t.form() {
            Form::Narrowed(inner) => self.collect_positive(scope, guard, inner, post, depth, w),
            Form::Op(Operation::Logic(Logic::And, [a, b])) => {
                let mut left = PreScope::new();
                self.collect_positive(&mut left, guard.clone(), a, post, depth, w)?;
                let asked = self.finish_pre_scope(&mut left, w)?;
                scope.extend(left);
                if (asked.as_ref()).is_some_and(|asked| is_known(asked, false, w)) {
                    return Ok(());
                }
                let beside = self.beside(a, asked, post, w);
                self.reached_where(beside, w, |s, w| {
                    s.collect_positive(scope, guard, b, post, depth, w)
                })
            }
            Form::Op(Operation::Logic(Logic::Implies, [ant, cons])) => {
                self.collect_implied(scope, guard, (ant, cons), post, depth, w)
            }
            Form::Op(Operation::Logic(Logic::Or, [a, b])) => {
                let Some(left_t) = self.asks_alone(a, post, depth, w)? else {
                    return Ok(());
                };
                if is_known(&left_t, true, w) {
                    return Ok(());
                }
                let fails = Some(w.not(left_t.clone()));
                let beside = self.beside(a, fails, post, w);
                let right_t =
                    self.reached_where(beside, w, |s, w| s.asks_alone(b, post, depth, w))?;
                let Some(right_t) = right_t else {
                    return Ok(());
                };
                let both_or = either(left_t, &right_t, w);
                scope.truths.push(guard_truth(guard, both_or, w));
                Ok(())
            }
            Form::Match(subjects, arms) => {
                self.collect_match(scope, guard, &subjects, &arms, post, depth, w)
            }
            Form::Call(callee, _, args) if matches!(callee, Callee::Made(_)) => {
                self.collect_named(scope, guard.as_ref(), (t, callee, &args), post, depth, w)
            }
            Form::Call(Callee::Fn(of), _, args) => {
                self.collect_body(scope, guard, (t, of, &args), post, depth, w)
            }
            Form::Binder(binder) => {
                self.collect_members(scope, guard, (t, &binder), post, depth, w)
            }
            _ => self.collect_left(scope, guard, t, post, w),
        }
    }

    /// Collects what `then` asks where `when` holds, beside `guard`. One whose `when` reads
    /// what the call leaves asks nothing here.
    fn collect_implied(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        (when, then): (TermRef<'m>, TermRef<'m>),
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        if term_touches_post(when, post, false) {
            return Ok(());
        }
        let when = self.meant(when, w)?;
        if matches!(
            when.held,
            Repr::Known(ref k) if k.whole() == Some(&Value::Truth(false))
        ) {
            return Ok(());
        }
        let when = when.into_truth(w)?;
        let guard = join_guard(guard, Some(when.clone()), w);
        self.reached_by(Reach::Opening(when), w, |s, w| {
            s.collect_positive(scope, guard, then, post, depth, w)
        })
    }

    /// What `t` asks where it holds, alone: none where it asks nothing.
    fn asks_alone(
        &mut self,
        t: TermRef<'m>,
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let mut own = PreScope::new();
        self.collect_positive(&mut own, None, t, post, depth, w)?;
        self.finish_pre_scope(&mut own, w)
    }

    /// Whether `t` reads what the call leaves, or names a call that it makes.
    fn reads_left(&self, t: TermRef<'m>, post: &Post<'m>) -> bool {
        let makes = post.makes_calls();
        term_touches_post(t, post, makes) || (makes && names_calls(self.model, t))
    }

    /// What reaches the part beside `t`, where `there` is what `t` asks of the state before
    /// the call so that the part is read: none where it asks nothing.
    fn beside(
        &self,
        t: TermRef<'m>,
        there: Option<W::Truth>,
        post: &Post<'m>,
        w: &mut W,
    ) -> Option<Reach<W::Truth>> {
        if self.reads_left(t, post) {
            let there = there.unwrap_or_else(|| w.truth_of(true));
            Some(Reach::Asked(there))
        } else {
            there.map(Reach::Opening)
        }
    }

    /// What `read` gives of a part that `reach` reaches, wherever it is where that is none.
    fn reached_where<T>(
        &mut self,
        reach: Option<Reach<W::Truth>>,
        w: &mut W,
        read: impl FnOnce(&mut Self, &mut W) -> T,
    ) -> T {
        match reach {
            Some(reach) => self.reached_by(reach, w, read),
            None => read(self, w),
        }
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
        let is_recursive = |doer: Doer| self.model.is_recursive(doer.into());
        if post.names == Names::PassedOver
            || depth >= MAX_NAMED_DEPTH
            || callee.doer().is_some_and(is_recursive)
            || args.iter().any(|arg| term_touches_post(*arg, post, false))
        {
            return Ok(());
        }
        // What it says of the state after matters only where something else says more of it.
        if post.names == Names::Made && !callee_may_ask(self.model, callee, depth + 1) {
            return Ok(());
        }
        let (now, Some(next)) = self.moments() else {
            return Ok(());
        };
        let mut places = Vec::with_capacity(args.len());
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            places.push(arg.place().and_then(|path| self.place_at(&path, now)));
            values.push(self.meant(*arg, w));
        }
        let types = self.call_types(callee, t);
        let made = MadeAt {
            callee,
            taken: None,
            args: values,
            types: args.iter().map(|arg| arg.ty()).collect(),
            gives_at: self.gives_at(callee, &types).types,
            site: self.head().site(t.at()),
        };
        let always = w.truth_of(true);
        let one = self.named_call(made, (always, types), places, (now, next));
        self.collect_call(scope, guard, &one, (now, next), depth, w)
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
        let argued = self.argued(one);
        let mut there = guard.cloned();
        let mut asks = Vec::new();
        let done = if depth >= MAX_NAMED_DEPTH {
            None
        } else {
            self.does(one, &argued, moments, w, |session, call, moments, w| {
                match session.asked_of(call, moments, depth + 1, w) {
                    Ok(None) => {}
                    Ok(Some(asked)) => {
                        there = join_guard(there.clone(), Some(asked.clone()), w);
                        asks.push(Ok(asked));
                    }
                    Err(why) => asks.push(Err(why)),
                }
                session.give_said(call, moments, there.as_ref(), w);
            })?
        };
        for asked in asks {
            scope.truths.push(guard_truth(guard.cloned(), asked?, w));
        }
        let at = one.made.site.at;
        let mut settled = Vec::new();
        if let Some(done) = done {
            there = self.settled_at(&done, (moments.1, at), there, w)?;
            // What else the body says of a place the list wrote has to agree with it.
            for place in done.writes.places().into_iter().flatten() {
                settled.push(place.clone());
                let left = Atom::held(place, done.last);
                let Some(ty) = self.place_ty(&left) else {
                    continue;
                };
                scope.defs.push(PostDef {
                    guard: there.clone(),
                    var: PostVar {
                        atom: Atom::held(place, moments.1),
                    },
                    val: self.atom(&left, ty, at, w)?,
                    at,
                });
            }
        }
        let call = (one.made.callee, &one.made.site);
        let rules = self.model.footprint(call.0).rules();
        let rules = self.build_call_rules((call, rules), (&argued, &one.types), moments, w)?;
        self.collect_rules(scope, there.as_ref(), rules, &settled, depth + 1, w)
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
        let is_made = there.as_ref().is_none_or(|there| is_known(there, true, w));
        let stays = self.stay(done, (to, at), is_made, w);
        let stays = truths::all_truthful(stays, w)?;
        let mut places = done.writes.places().into_iter().flatten();
        if places.any(|place| self.stayed.iter().any(|one| one.meets(place))) {
            return Ok(join_guard(there, Some(stays), w));
        }
        self.stayed
            .extend(done.writes.places().into_iter().flatten().cloned());
        let given = Given::new(GivenOf::Step, None, self.model);
        self.assume(Ok(stays), given, w);
        Ok(there)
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
        let mut scope = PreScope::new();
        self.collect_call(&mut scope, None, call, moments, depth, w)?;
        self.finish_pre_scope(&mut scope, w)
    }

    /// Gives what `call` says, made where `there` holds.
    fn give_said(
        &mut self,
        call: &NamedCall<'m, W>,
        moments: (Moment, Moment),
        there: Option<&W::Truth>,
        w: &mut W,
    ) {
        let was_recording = std::mem::replace(&mut self.recording, false);
        let mut parts = Vec::new();
        self.call_says(call, moments, &mut parts, w);
        for (of, part) in parts {
            let part = part.map(|part| guard_truth(there.cloned(), part, w));
            let given = Given::new(of, None, self.model);
            self.assume(part, given, w);
        }
        self.recording = was_recording;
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
        if !term_touches_post(t, post, true) {
            let truth = self.truth_term(t, w)?;
            scope.truths.push(guard_truth(guard, truth, w));
            return Ok(());
        }
        match t.form() {
            Form::Op(Operation::Equal(_, _, [l, r])) => {
                self.collect_equal(scope, guard, t.at(), l, r, false, post, w)
            }
            Form::Op(Operation::Order(op, kind, [l, r])) => {
                self.collect_order(scope, guard, op, kind, l, r, post, w)
            }
            Form::Op(Operation::Not { of, .. }) => self.collect_negated(scope, guard, of, post, w),
            _ => self.collect_bool_post(scope, guard, t, true, post),
        }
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
        let touches = |arg: &TermRef<'m>| term_touches_post(*arg, post, false);
        if depth >= MAX_NAMED_DEPTH || args.iter().any(touches) {
            return Ok(());
        }
        let model = self.model;
        let Ok(Some(body)) = model.bodies().open(Callable::Fn(of)) else {
            return Ok(());
        };
        let mut bound = Vec::with_capacity(args.len());
        for (param, arg) in body.params().iter().zip(args) {
            bound.push((*param, LocalBound::Value(self.meant(*arg, w)?)));
        }
        self.call_frame((Generic::Fn(of), t), None, bound, |session| {
            session.collect_positive(scope, guard, body.root(), &Post::default(), depth + 1, w)
        })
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
        let Binder::Value {
            quant,
            over,
            filter,
            body,
            ..
        } = binder
        else {
            return Ok(());
        };
        if t.quantified_collection(self.model.signed()).is_some()
            || domain_touches_post(over, post)
            || filter.is_some_and(|filter| term_touches_post(filter, post, false))
        {
            return Ok(());
        }
        let every = matches!(quant, Binding::Every);
        let Some(frames) = self.listed_frames(t, binder, w)? else {
            return Ok(());
        };
        let mut any = Vec::with_capacity(frames.len());
        for (head, bound) in frames {
            let asked = self.framed(head, bound, |session| -> Result<_, Why> {
                let taken = filter
                    .map(|filter| session.truth_term(filter, w))
                    .transpose()?;
                if every {
                    let guard = join_guard(guard.clone(), taken.clone(), w);
                    session.reached_where(taken.map(Reach::Opening), w, |s, w| {
                        s.collect_positive(scope, guard, *body, post, depth, w)
                    })?;
                    return Ok(None);
                }
                let reach = taken.clone().map(Reach::Opening);
                let asked =
                    session.reached_where(reach, w, |s, w| s.asks_alone(*body, post, depth, w))?;
                Ok(join_guard(taken, asked, w))
            })?;
            match asked {
                Some(asked) => any.push(asked),
                None if every => {}
                // One member asks nothing, so the `∃` can hold by it.
                None => return Ok(()),
            }
        }
        if !every {
            let any = truths::any(any, w);
            scope.truths.push(guard_truth(guard, any, w));
        }
        Ok(())
    }

    fn collect_negated(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        of: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) -> Result<(), Why> {
        match of.form() {
            Form::Op(Operation::Equal(_, _, [l, r])) => {
                self.collect_equal(scope, guard, of.at(), l, r, true, post, w)
            }
            Form::Op(Operation::Order(op, kind, [l, r])) => {
                self.collect_order(scope, guard, flip_order(op), kind, l, r, post, w)
            }
            _ => self.collect_bool_post(scope, guard, of, false, post),
        }
    }

    fn collect_bool_post(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        t: TermRef<'m>,
        value: bool,
        post: &Post<'m>,
    ) -> Result<(), Why> {
        if let Some((var, ty)) = self.resolve_post_var(t, post)
            && matches!(&*self.shape(ty)?, Shape::Truth)
        {
            let truth_ty = self.truth_ty()?;
            scope.defs.push(PostDef {
                guard,
                var,
                val: Meant::known(Interim::from(Value::Truth(value)), truth_ty),
                at: t.at(),
            });
        }
        Ok(())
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
        let subjects_pre = subjects.iter().all(|s| !term_touches_post(*s, post, false))
            && arms
                .iter()
                .all(|arm| arm.when.is_none_or(|g| !term_touches_post(g, post, false)));
        if subjects_pre {
            let truth_ty = self.truth_ty()?;
            let matched = self.matched_with(
                subjects,
                arms,
                truth_ty,
                |session, body, w| match session.asks_alone(body, post, depth, w)? {
                    Some(truth) => Meant::answer_truth(truth, truth_ty, w),
                    None => Ok(Meant::known(Interim::from(Value::Truth(true)), truth_ty)),
                },
                w,
            )?;
            if matches!(
                matched.held,
                Repr::Known(ref k) if k.whole() == Some(&Value::Truth(true))
            ) {
                return Ok(());
            }
            let truth = matched.into_truth(w)?;
            scope.truths.push(guard_truth(guard, truth, w));
            return Ok(());
        }
        // When matching a post-state value (such as an external op's `.answer`),
        // any arm may hold, so require the disjunction of arm preconditions.
        let mut disjuncts = Vec::with_capacity(arms.len());
        for arm in arms {
            let arm_post = post.with(arm.pats.iter().flat_map(|pat| pat.binds()));
            let taken = Reach::Asked(w.truth_of(true));
            let arm_t = self.reached_by(taken, w, |s, w| {
                s.asks_alone(arm.value, &arm_post, depth, w)
            })?;
            let Some(arm_t) = arm_t else {
                return Ok(());
            };
            disjuncts.push(arm_t);
        }
        if !disjuncts.is_empty() {
            let any_arm = truths::any(disjuncts, w);
            scope.truths.push(guard_truth(guard, any_arm, w));
        }
        Ok(())
    }

    pub(super) fn build_call_rules(
        &mut self,
        ((callee, site), effect_rules): ((Callee, &Site), &[RuleId]),
        (argued, types): (&[Argued<'m, W>], &TypesAre<'m, W>),
        (from, to): (crate::moment::Moment, crate::moment::Moment),
        w: &mut W,
    ) -> Result<Vec<CallRule<'m, W>>, Why> {
        let mut out = Vec::new();
        for &rule in effect_rules {
            let contract = opened_rule(self.model, rule)?;
            let (mut head, mut bound) =
                self.callee_frame_of(site, &contract.params(), argued, (from, to))?;
            head.types.clone_from(types);
            bind_result(contract, site, &mut bound);
            let post = post_of(self.model, contract);
            out.push(CallRule {
                contract,
                frame: head,
                bound,
                post,
            });
        }
        if let Some((op, definition)) = callee.stepped_on_value(self.model.signed().sigs()) {
            for (rule, _) in self.model.promised(fair_terms::ReadBy::Op(op)) {
                let contract = opened_rule(self.model, rule)?;
                let given = (site, argued, types);
                let (head, bound) =
                    self.op_rule_frame((contract, definition), given, (from, to), w)?;
                let post = post_of(self.model, contract);
                out.push(CallRule {
                    contract,
                    frame: head,
                    bound,
                    post,
                });
            }
        }
        Ok(out)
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
        let target = if let Some((var, _)) = self.resolve_post_var(l, post)
            && !term_touches_post(r, post, false)
        {
            Some((var, r))
        } else if let Some((var, _)) = self.resolve_post_var(r, post)
            && !term_touches_post(l, post, false)
        {
            Some((var, l))
        } else {
            None
        };
        if let Some((var, expr)) = target {
            let val = self.meant(expr, w)?;
            let def = PostDef {
                guard,
                var,
                val,
                at,
            };
            if negated {
                scope.neqs.push(def);
            } else {
                scope.defs.push(def);
            }
        }
        Ok(())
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
        // Optional comparisons require presence checks; keep numeric elimination to plain numbers.
        if self.shape(l.ty())?.held().is_some() || self.shape(r.ty())?.held().is_some() {
            return Ok(());
        }
        let strict = op.strict();
        let (low, high) = op.ordered(l, r);
        let gap = i128::from(strict);
        match (
            self.resolve_post_var(low, post),
            self.resolve_post_var(high, post),
        ) {
            (Some((left, _)), Some((right, _))) => {
                scope.rels.push(PostOrderRel {
                    guard,
                    left,
                    right,
                    gap,
                    strict,
                    kind,
                });
            }
            (Some((var, _)), None) if !term_touches_post(high, post, false) => {
                let bound = self.meant(high, w)?;
                scope.uppers.push(PostBound {
                    guard,
                    var,
                    bound,
                    gap,
                    strict,
                    kind,
                    from_def: None,
                });
            }
            (None, Some((var, _))) if !term_touches_post(low, post, false) => {
                let bound = self.meant(low, w)?;
                scope.lowers.push(PostBound {
                    guard,
                    var,
                    bound,
                    gap,
                    strict,
                    kind,
                    from_def: None,
                });
            }
            _ => {}
        }
        Ok(())
    }

    /// What the parts collected in `scope` ask together, which stay as they were: none
    /// where they ask nothing.
    fn finish_pre_scope(
        &mut self,
        scope: &mut PreScope<'m, W>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let (lowers, uppers) = (scope.lowers.len(), scope.uppers.len());
        let mut out = scope.truths.clone();
        // 1. Multiple defining equalities on the same post-variable must agree.
        for i in 0..scope.defs.len() {
            for j in (i + 1)..scope.defs.len() {
                if scope.defs[i].var != scope.defs[j].var {
                    continue;
                }
                let eq = self.equal(
                    scope.defs[i].val.clone(),
                    scope.defs[j].val.clone(),
                    scope.defs[j].at,
                    w,
                )?;
                let g = join_guard(scope.defs[i].guard.clone(), scope.defs[j].guard.clone(), w);
                out.push(guard_truth(g, eq, w));
            }
        }
        // 2. Defining equalities must satisfy any disequalities on the same post-variable.
        for def in &scope.defs {
            for neq in &scope.neqs {
                if def.var != neq.var {
                    continue;
                }
                let eq = self.equal(def.val.clone(), neq.val.clone(), neq.at, w)?;
                let neq_t = w.not(eq);
                let g = join_guard(def.guard.clone(), neq.guard.clone(), w);
                out.push(guard_truth(g, neq_t, w));
            }
        }
        self.promote_defs_to_bounds(scope);
        propagate_lower_bounds(&mut scope.lowers, &scope.rels, w);
        // Pair every lower bound with every upper bound on the same post-variable.
        for lower in &scope.lowers {
            for upper in &scope.uppers {
                if lower.var != upper.var || lower.kind != upper.kind {
                    continue;
                }
                if lower.from_def.is_some() && lower.from_def == upper.from_def {
                    continue;
                }
                let cmp = self.compare_bounds(lower, upper, w)?;
                let g = join_guard(lower.guard.clone(), upper.guard.clone(), w);
                out.push(guard_truth(g, cmp, w));
            }
        }
        scope.lowers.truncate(lowers);
        scope.uppers.truncate(uppers);
        if out.is_empty() {
            Ok(None)
        } else {
            Ok(Some(truths::all(out, w)))
        }
    }

    fn promote_defs_to_bounds(&mut self, scope: &mut PreScope<'m, W>) {
        let mut bounded_vars: HashSet<PostVar> = HashSet::new();
        for b in scope.lowers.iter().chain(&scope.uppers) {
            bounded_vars.insert(b.var.clone());
        }
        for r in &scope.rels {
            bounded_vars.insert(r.left.clone());
            bounded_vars.insert(r.right.clone());
        }
        for (def_idx, def) in scope.defs.iter().enumerate() {
            if !bounded_vars.contains(&def.var) {
                continue;
            }
            let Ok(shape) = self.shape(def.val.ty) else {
                continue;
            };
            let kind = match *shape {
                Shape::Int => NumKind::Base(NumBase::Int),
                Shape::Ratio => NumKind::Base(NumBase::Ratio),
                _ => continue,
            };
            scope.lowers.push(PostBound {
                guard: def.guard.clone(),
                var: def.var.clone(),
                bound: def.val.clone(),
                gap: 0,
                strict: false,
                kind,
                from_def: Some(def_idx),
            });
            scope.uppers.push(PostBound {
                guard: def.guard.clone(),
                var: def.var.clone(),
                bound: def.val.clone(),
                gap: 0,
                strict: false,
                kind,
                from_def: Some(def_idx),
            });
        }
    }

    fn compare_bounds(
        &mut self,
        lower: &PostBound<'m, W>,
        upper: &PostBound<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let is_int = lower.kind == NumKind::Base(NumBase::Int);
        let total_gap = lower.gap.saturating_add(upper.gap);
        let strict = lower.strict || upper.strict;
        let low_ty = lower.bound.ty;
        self.folded_test(
            [lower.bound.clone(), upper.bound.clone()],
            |[l, h]| match (l, h) {
                (Value::Num(low), Value::Num(high)) => {
                    if is_int {
                        if total_gap == 0 {
                            Ok(*low <= *high)
                        } else if total_gap == 1 {
                            Ok(*low < *high)
                        } else if let Ok(shifted) = low.checked_add(Rational::from(total_gap)) {
                            Ok(shifted <= *high)
                        } else {
                            Ok(high
                                .checked_sub(*low)
                                .is_ok_and(|diff| diff >= Rational::from(total_gap)))
                        }
                    } else if strict {
                        Ok(*low < *high)
                    } else {
                        Ok(*low <= *high)
                    }
                }
                _ => Err(fair_value::NoValue::Unread(low_ty)),
            },
            |session, [low, high], w| {
                let (low_val, high_val, sort) = session.common_numbers(low, high, w)?;
                if is_int {
                    Ok(match total_gap {
                        0 => w.at_most(low_val, high_val, &sort),
                        1 => w.less(low_val, high_val, &sort),
                        gap => {
                            let offset = w.number(Rational::from(gap), &sort);
                            let shifted = w.add(low_val, offset, &sort);
                            w.at_most(shifted, high_val, &sort)
                        }
                    })
                } else if strict {
                    Ok(w.less(low_val, high_val, &sort))
                } else {
                    Ok(w.at_most(low_val, high_val, &sort))
                }
            },
            w,
        )
    }

    /// Registers deterministic made calls from calls after the checked call so
    /// step-level call reads (such as `¬store.write(fa)`) see later gated calls
    /// without assuming those later calls' non-call rules.
    pub(super) fn register_deterministic_made_calls(
        &mut self,
        rules: &[CallRule<'m, W>],
        w: &mut W,
    ) {
        for rule in rules {
            let instance = self.standing_of(rule.contract);
            let mut frame = Opening {
                instance,
                ..rule.frame.clone()
            };
            frame.reading = CallReading::Read;
            let (then, post) = (rule.contract.then(), &rule.post);
            self.framed(frame, rule.bound.clone(), |session| {
                match rule.contract.when() {
                    Some(when) => session.register_made_where(None, (when, then), post, w),
                    None => session.register_made_in_term(None, then, post, w),
                }
            });
        }
    }

    /// Registers the calls that `then` makes where `when` holds, beside `guard`: none
    /// where `when` reads what the call leaves, or does not read.
    fn register_made_where(
        &mut self,
        guard: Option<W::Truth>,
        (when, then): (TermRef<'m>, TermRef<'m>),
        post: &Post<'m>,
        w: &mut W,
    ) {
        if term_touches_post(when, post, false) {
            return;
        }
        let Ok(when) = self.truth_term(when, w) else {
            return;
        };
        let guard = join_guard(guard, Some(when.clone()), w);
        self.reached_by(Reach::Opening(when), w, |s, w| {
            s.register_made_in_term(guard, then, post, w);
        });
    }

    fn register_made_in_term(
        &mut self,
        guard: Option<W::Truth>,
        t: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) {
        match t.form() {
            Form::Narrowed(inner) => self.register_made_in_term(guard, inner, post, w),
            Form::Op(Operation::Logic(Logic::And, [a, b])) => {
                self.register_made_in_term(guard.clone(), a, post, w);
                let is_before = !term_touches_post(a, post, true) && !names_calls(self.model, a);
                let left = is_before.then(|| self.truth_term(a, w).ok()).flatten();
                let reach = match left {
                    Some(left) => Reach::Opening(left),
                    None => Reach::Asked(w.truth_of(true)),
                };
                self.reached_by(reach, w, |s, w| {
                    s.register_made_in_term(guard, b, post, w);
                });
            }
            Form::Op(Operation::Logic(Logic::Implies, [ant, cons])) => {
                self.register_made_where(guard, (ant, cons), post, w);
            }
            // A call of a body with a `do` is made by that.
            Form::Call(..) if !post.makes_calls() => {}
            Form::Call(callee, _, args) if matches!(callee, Callee::Made(_)) => {
                let mut vals = Vec::with_capacity(args.len());
                let mut types = Vec::with_capacity(args.len());
                for arg in &args {
                    if term_touches_post(*arg, post, false) {
                        return;
                    }
                    vals.push(self.meant(*arg, w));
                    types.push(arg.ty());
                }
                let made = MadeAt {
                    callee,
                    taken: guard,
                    args: vals,
                    types,
                    gives_at: self.gives_at(callee, &self.call_types(callee, t)).types,
                    site: self.head().site(t.at()),
                };
                self.innermost_mut().made.push(made);
            }
            _ => {}
        }
    }
}

fn propagate_lower_bounds<'m, W: World<'m>>(
    lowers: &mut Vec<PostBound<'m, W>>,
    rels: &[PostOrderRel<W::Truth>],
    w: &mut W,
) {
    if rels.is_empty() {
        return;
    }
    let mut per_var: HashMap<PostVar, usize> = HashMap::new();
    for lower in lowers.iter() {
        *per_var.entry(lower.var.clone()).or_insert(0) += 1;
    }
    let rounds = rels.len().min(8);
    for _ in 0..rounds {
        let mut added = Vec::new();
        for rel in rels {
            let count = per_var.get(&rel.right).copied().unwrap_or(0);
            if count >= MAX_BOUNDS_PER_VAR {
                continue;
            }
            for lower in lowers.iter() {
                if lower.var != rel.left || lower.kind != rel.kind {
                    continue;
                }
                if count + added.len() >= MAX_BOUNDS_PER_VAR {
                    break;
                }
                added.push(PostBound {
                    guard: join_guard(lower.guard.clone(), rel.guard.clone(), w),
                    var: rel.right.clone(),
                    bound: lower.bound.clone(),
                    gap: lower.gap.saturating_add(rel.gap),
                    strict: lower.strict || rel.strict,
                    kind: rel.kind,
                    from_def: None,
                });
            }
        }
        if added.is_empty() {
            break;
        }
        for one in added {
            *per_var.entry(one.var.clone()).or_insert(0) += 1;
            lowers.push(one);
        }
    }
}

const fn flip_order(op: Ordered) -> Ordered {
    match op {
        Ordered::Less => Ordered::AtLeast,
        Ordered::AtMost => Ordered::Greater,
        Ordered::Greater => Ordered::AtMost,
        Ordered::AtLeast => Ordered::Less,
    }
}
