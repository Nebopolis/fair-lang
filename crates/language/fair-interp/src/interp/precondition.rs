//! Call precondition extraction and step-prefix checking across a step.
//!
//! Each call a step makes has rules relating the state it starts from (`from`)
//! to the state it leaves (`to`). This module extracts necessary pre-state
//! conditions from a call's rules without assuming those rules:
//! - direct pre-state conjuncts (no primed place, no call result, no made call),
//! - positive projection through `∧`, `∨`, `⇒`, `when`, and `match`,
//! - substitution and consistency of defining equalities (`v' = e`, `v'`, `¬v'`, `v' ≠ e`),
//! - numeric bound elimination (`L < v' ≤ U` and chained `lo' < hi'`), and
//! - recursive precondition extraction for rule-named calls (`when c then inner`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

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
use fair_value::{Bound, EvalValue, Interim, NoValue, Value};

use crate::moment::Moment;

use super::atom::{Atom, AtomOf, Site};
use super::handles::{Entity, Why};
use super::machine::opened_rule;
use super::plan::{Made, Planned, StepPlan};
use super::session::{
    Across, BoundLocals, CallReading, Interpreting, LocalBound, MadeAt, Meant, Opening, Repr,
    Standing, Truthful, TypesAre,
};
use super::sorts::Shape;
use super::step::{Argued, bind_result};
use super::theory::{Readout, World};
use super::truths::{self, both, either, then};
use super::turns::{Choices, Taken, TurnsRead};

/// Maximum nesting depth when inlining rule-named call preconditions.
const MAX_NAMED_DEPTH: usize = 8;

/// Maximum propagated lower bounds per post-variable to bound Fourier-Motzkin cost.
const MAX_BOUNDS_PER_VAR: usize = 32;

/// Most choices between the calls of one body that are read.
const MOST_CHOICES: usize = 64;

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

/// The call of the step, or the definition, that is asked whether its rules can
/// hold where it is made.
pub(super) struct AskedCall<'m, W: World<'m>> {
    rules: Vec<CallRule<'m, W>>,
    /// The moment it leaves.
    to: Moment,
    /// How many calls were made in turn before it.
    turns: usize,
    /// Each call the step made before it.
    before: Vec<Site>,
}

impl<'m, W: World<'m>> AskedCall<'m, W> {
    /// Whether `atom` is what it leaves or gives, or what a call it makes does.
    fn leaves(&self, atom: &Atom) -> bool {
        match &atom.root {
            AtomOf::Held(_, Moment::Turn(nth)) => {
                usize::try_from(*nth).is_ok_and(|nth| nth >= self.turns)
            }
            AtomOf::Held(_, moment) => *moment == self.to,
            AtomOf::Made(site) | AtomOf::Result(site) => !self.before.contains(site),
            AtomOf::Answer(_) => self.to == Moment::After,
            AtomOf::Local(_)
            | AtomOf::Const(_)
            | AtomOf::Event(_)
            | AtomOf::OpArg(..)
            | AtomOf::Undecided(_)
            | AtomOf::Temporal(_)
            | AtomOf::Taken => false,
        }
    }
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
}

/// Whether `w` knows `truth` to be true.
fn is_known<'m, W: World<'m>>(truth: &W::Truth, w: &W) -> bool {
    matches!(w.answered_truth(truth), Readout::Known(true))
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
    if let Planned::Definition(answer, _) = plan.of {
        let doer = Doer::Answer(answer.id());
        let rules = model.footprint(Callee::from(doer)).rules();
        if model.states_called(doer) || rules_may_have_precondition(model, rules, 0) {
            out.push(CallCheck::new(CallIndex::Definition, None, model));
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
        let post = post_of(contract);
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
    if !term_touches_post(t, post, true) {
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

/// What a rule of a call reads that the call gives a value: each local that
/// stands for its result, and each place it primes but those `settled`, which
/// the calls it made before hold already.
#[derive(Clone, Default)]
pub(super) struct Post<'m> {
    locals: Vec<LocalRef<'m>>,
    settled: Vec<SynthPostKey>,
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

    /// It with each of `locals` given by the call too.
    fn with(&self, locals: impl IntoIterator<Item = LocalRef<'m>>) -> Post<'m> {
        let mut post = self.clone();
        post.locals.extend(locals);
        post
    }
}

pub(super) fn post_of(contract: Contract<'_>) -> Post<'_> {
    let answer = contract.answering().answer;
    let answer = answer.filter(|answer| Some(*answer) != contract.result());
    Post {
        locals: contract.result().into_iter().chain(answer).collect(),
        settled: Vec::new(),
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

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// Whether `entity` is what the call last asked about leaves or gives, or
    /// what a call it makes does, rather than what is there where it is made.
    #[must_use]
    pub fn is_left_by_asked(&self, entity: &Entity<'m>) -> bool {
        let asked = self.asked_call.as_ref().filter(|_| !entity.is_input());
        asked.is_some_and(|asked| asked.leaves(entity.atom()))
    }
}

impl<'m, W: World<'m>, H> Interpreting<'m, W, Across<'m, H>> {
    /// Every call site of this step whose rules may impose a precondition.
    #[must_use]
    pub fn call_checks(&self) -> Vec<CallCheck<'m>> {
        collect_plan_checks(self.model, &self.over.plan)
    }

    /// That the rules of the call last asked about hold beside those of the
    /// calls they name. None where they name none, or one does not read.
    pub fn asked_can_hold(&mut self, w: &mut W) -> Option<W::Truth> {
        let asked = self.asked_call.take()?;
        let was_recording = std::mem::replace(&mut self.recording, false);
        let read = self.turns_of(&asked.rules, asked.to, w);
        self.recording = was_recording;
        self.asked_call = Some(asked);
        let holds = read.before(read.calls.len());
        (read.is_whole && !read.calls.is_empty()).then(|| truths::all(holds, w))
    }

    /// What `rules`, those of one call of the step or of a definition, ask of
    /// the state it is made in, so that some values of what it leaves at `to`
    /// meet them beside what the calls it makes leave. None where they ask
    /// nothing. Where the body may choose between calls, one choice that they
    /// can hold by is enough.
    pub(super) fn call_asks(
        &mut self,
        rules: Vec<CallRule<'m, W>>,
        (site, to): (Option<&Site>, Moment),
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let made = self.layers().flat_map(|layer| &layer.made);
        let before = made.map(|made| &made.site).filter(|one| Some(*one) != site);
        let asked = AskedCall {
            to,
            turns: self.turns.len(),
            before: before.cloned().collect(),
            rules,
        };
        let asks = self.any_choice(&asked.rules, to, w);
        self.asked_call = Some(asked);
        asks
    }

    /// The same, by any choice between the calls that the body names.
    fn any_choice(
        &mut self,
        rules: &[CallRule<'m, W>],
        to: Moment,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let mut any = Vec::new();
        let mut next = Some(Choices::default());
        while let Some(choices) = next {
            if any.len() == MOST_CHOICES
                && let Some(rule) = rules.first()
            {
                let past = NoValue::Past(Bound::Work, rule.contract.then().at());
                return Err(Why::from(past));
            }
            let was_recording = std::mem::replace(&mut self.recording, false);
            self.choices = Some(choices);
            let read = self.turns_of(rules, to, w);
            self.recording = was_recording;
            self.turns_read = Some(Rc::new(read));
            let asked = self.extract_call_precondition(rules, 0, w);
            self.turns_read = None;
            next = self.choices.take().and_then(Choices::next);
            match asked? {
                Some(asked) => any.push(asked),
                None => return Ok(None),
            }
        }
        Ok(Some(truths::any(any, w)))
    }

    /// What the calls say that the body of `rules`, which leaves `to`, makes.
    fn turns_of(&mut self, rules: &[CallRule<'m, W>], to: Moment, w: &mut W) -> TurnsRead<'m, W> {
        let mut read = TurnsRead::new();
        if (rules.iter()).any(|rule| names_calls(self.model, rule.contract.then())) {
            let layer = self.innermost();
            let calls = (layer.made.len(), layer.named.len());
            let first = self.named_len();
            let mut said = Vec::with_capacity(rules.len());
            for rule in rules {
                let opens = (rule.frame.clone(), rule.bound.clone());
                said.extend(self.rule_in(rule.contract, opens, w).ok());
            }
            read = self.named_calls(first, &mut Vec::new(), w);
            read.is_whole &= said.len() == rules.len();
            read.rules = said;
            self.innermost_mut().forget_calls(calls);
        }
        let done = self.over.plan.done(to);
        let holds = |place: &Place| self.does_to(to, place).kept() || !read.stays.is_empty();
        let done: Vec<Place> = (done.places().into_iter().flatten())
            .filter(|place| holds(place))
            .cloned()
            .collect();
        let always = w.truth_of(true);
        read.written
            .extend(done.into_iter().map(|place| (place, always.clone())));
        read
    }

    /// Extracts the symbolic precondition of `rules` for one call site.
    /// Returns `Ok(None)` when every rule is trivially satisfiable from any pre-state.
    fn extract_call_precondition(
        &mut self,
        rules: &[CallRule<'m, W>],
        depth: usize,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let mut scope = PreScope::new();
        for rule in rules {
            let instance = self.standing_of(rule.contract);
            let mut frame = Opening {
                instance,
                ..rule.frame.clone()
            };
            frame.reading = CallReading::Read;
            let bound = rule.bound.clone();
            self.framed(frame, bound, |session| -> Result<(), Why> {
                let guard = match rule.contract.when() {
                    Some(when) => {
                        if term_touches_post(when, &rule.post, false) {
                            return Ok(());
                        }
                        let meant = session.meant(when, w)?;
                        if matches!(
                            meant.held,
                            Repr::Known(ref k) if k.whole() == Some(&Value::Truth(false))
                        ) {
                            return Ok(());
                        }
                        Some(meant.into_truth(w)?)
                    }
                    None => None,
                };
                session.collect_positive(
                    &mut scope,
                    guard,
                    rule.contract.then(),
                    &rule.post,
                    depth,
                    w,
                )
            })?;
        }
        self.finish_pre_scope(scope, w)
    }

    /// Each place the step writes of which `contract`, a rule of a call it
    /// makes read in the frame on top, says the value where it holds, with it.
    pub(super) fn left_said(
        &mut self,
        contract: Contract<'m>,
        w: &mut W,
    ) -> Vec<(Atom, EvalValue)> {
        let post = post_of(contract);
        if let Some(when) = contract.when() {
            let holds = self.truth_term(when, w);
            if !holds.is_ok_and(|holds| is_known(&holds, w)) {
                return Vec::new();
            }
        }
        let mut scope = PreScope::new();
        // What it says beside a part that does not read stands.
        let _ = self.collect_said(&mut scope, contract.then(), &post, w);
        let known = scope.defs.into_iter().filter_map(|def| {
            if def.guard.is_some_and(|guard| !is_known(&guard, w)) {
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
                if is_known(&holds, w) {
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
        if !term_touches_post(t, post, true) && !names_calls(self.model, t) {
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
                self.collect_positive(scope, guard.clone(), a, post, depth, w)?;
                self.collect_positive(scope, guard, b, post, depth, w)
            }
            Form::Op(Operation::Logic(Logic::Implies, [ant, cons])) => {
                if term_touches_post(ant, post, false) {
                    return Ok(());
                }
                let ant_m = self.meant(ant, w)?;
                if matches!(
                    ant_m.held,
                    Repr::Known(ref k) if k.whole() == Some(&Value::Truth(false))
                ) {
                    return Ok(());
                }
                let ant_t = ant_m.into_truth(w)?;
                let sub = join_guard(guard, Some(ant_t), w);
                self.collect_positive(scope, sub, cons, post, depth, w)
            }
            Form::Op(Operation::Logic(Logic::Or, [a, b])) => {
                if let Some(is_left) = self.takes_left(t) {
                    // The calls of the right side alone are made where the left one fails.
                    if !is_left && !term_touches_post(a, post, true) && !names_calls(self.model, a)
                    {
                        let left = self.truth_term(a, w)?;
                        let fails = w.not(left);
                        scope.truths.push(guard_truth(guard.clone(), fails, w));
                    }
                    let taken = if is_left { a } else { b };
                    return self.collect_positive(scope, guard, taken, post, depth, w);
                }
                let mut left_scope = PreScope::new();
                self.collect_positive(&mut left_scope, None, a, post, depth, w)?;
                let Some(left_t) = self.finish_pre_scope(left_scope, w)? else {
                    return Ok(());
                };
                let mut right_scope = PreScope::new();
                self.collect_positive(&mut right_scope, None, b, post, depth, w)?;
                let Some(right_t) = self.finish_pre_scope(right_scope, w)? else {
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
                self.collect_named_call_precondition(scope, guard, t, callee, &args, post, depth, w)
            }
            Form::Call(Callee::Fn(of), _, args) => {
                self.collect_body(scope, guard, (t, of, &args), post, depth, w)
            }
            Form::Binder(binder) => {
                self.collect_members(scope, guard, (t, &binder), post, depth, w)
            }
            _ => {
                let Some((settled, made)) = self.settled_in(t, post, w) else {
                    return self.collect_left(scope, guard, t, post, w);
                };
                // Where they are made, it is held to what each says it leaves.
                let said = (self.turns_read.as_ref()).map(|read| read.left());
                let said = truths::all(said.unwrap_or_default(), w);
                let there = join_guard(guard.clone(), Some(both(made.clone(), &said, w)), w);
                self.collect_left(scope, there, t, &settled, w)?;
                if is_known(&made, w) {
                    return Ok(());
                }
                let not = w.not(made);
                let elsewhere = join_guard(guard, Some(not), w);
                self.collect_left(scope, elsewhere, t, post, w)
            }
        }
    }

    /// What the `nth` of the calls that `read` lists asks of the state it is
    /// made in, where the body's rules hold and the calls before it are made,
    /// with what each call of its own `do` list asks.
    fn turn_asks(
        &mut self,
        read: &TurnsRead<'m, W>,
        nth: usize,
        depth: usize,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let Some(one) = read.calls.get(nth) else {
            return Ok(None);
        };
        let mut asks = Vec::new();
        for (nth, done) in one.body.calls.iter().enumerate() {
            if done.call.by_do {
                asks.extend(self.turn_asks(&one.body, nth, depth + 1, w)?);
            }
        }
        let callee = one.call.made.callee;
        let rules = self.model.footprint(callee).rules();
        let argued = self.argued(&one.call);
        let call = ((callee, &one.call.made.site), rules);
        let rules = self.build_call_rules(call, (&argued, &one.call.types), one.moments, w)?;
        let outer = self.turns_read.replace(Rc::clone(&one.body));
        let own = self.extract_call_precondition(&rules, depth + 1, w);
        self.turns_read = outer;
        asks.extend(own?);
        if asks.is_empty() {
            return Ok(None);
        }
        let before = truths::all(read.before(nth), w);
        let asks = truths::all(asks, w);
        Ok(Some(then(before, &asks, w)))
    }

    /// `post` where the calls the rule's body makes write some place that `t`
    /// primes, and so hold it, with the truth that they are made. None where
    /// they write none.
    fn settled_in(
        &mut self,
        t: TermRef<'m>,
        post: &Post<'m>,
        w: &mut W,
    ) -> Option<(Post<'m>, W::Truth)> {
        let read = self.turns_read.clone()?;
        let (_, next) = self.moments();
        let (_, primed) = t.step_effects(self.model.signed());
        let mut settled = post.clone();
        let mut all = Vec::new();
        for place in primed {
            let Some(held) = self.place_at(&place, next?).and_then(|atom| atom.place()) else {
                continue;
            };
            let by = read.written.iter().filter(|(one, _)| one.holds(&held));
            let by: Vec<W::Truth> = by.map(|(_, holds)| holds.clone()).collect();
            if !by.is_empty() {
                settled.settled.push(SynthPostKey::of(&place.viewed()));
                all.push(truths::any(by, w));
            }
        }
        (!all.is_empty()).then(|| (settled, truths::all(all, w)))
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
        if !every && let Some(taken) = self.member_taken(t, binder, w)? {
            let Taken::Member((head, bound)) = taken else {
                let none = w.truth_of(false);
                scope.truths.push(guard_truth(guard, none, w));
                return Ok(());
            };
            return self.framed(head, bound, |session| {
                if let Some(filter) = filter {
                    let holds = session.truth_term(*filter, w)?;
                    scope.truths.push(guard_truth(guard.clone(), holds, w));
                }
                session.collect_positive(scope, guard, *body, post, depth, w)
            });
        }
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
                    let guard = join_guard(guard.clone(), taken, w);
                    session.collect_positive(scope, guard, *body, post, depth, w)?;
                    return Ok(None);
                }
                let mut own = PreScope::new();
                session.collect_positive(&mut own, None, *body, post, depth, w)?;
                let asked = session.finish_pre_scope(own, w)?;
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
                |session, body, w| {
                    let mut arm_scope = PreScope::new();
                    session.collect_positive(&mut arm_scope, None, body, post, depth, w)?;
                    match session.finish_pre_scope(arm_scope, w)? {
                        Some(truth) => Meant::answer_truth(truth, truth_ty, w),
                        None => Ok(Meant::known(Interim::from(Value::Truth(true)), truth_ty)),
                    }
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
            let mut arm_scope = PreScope::new();
            self.collect_positive(&mut arm_scope, None, arm.value, &arm_post, depth, w)?;
            let Some(arm_t) = self.finish_pre_scope(arm_scope, w)? else {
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

    #[expect(
        clippy::too_many_arguments,
        reason = "inlining a rule-named call's precondition needs scope, guard, call term/callee/args, post locals, and depth"
    )]
    fn collect_named_call_precondition(
        &mut self,
        scope: &mut PreScope<'m, W>,
        guard: Option<W::Truth>,
        t: TermRef<'m>,
        callee: Callee,
        args: &[TermRef<'m>],
        post: &Post<'m>,
        depth: usize,
        w: &mut W,
    ) -> Result<(), Why> {
        if depth >= MAX_NAMED_DEPTH {
            return Ok(());
        }
        let doer = callee.doer();
        if doer.is_some_and(|doer| self.model.is_recursive(doer.into())) {
            return Ok(());
        }
        if args.iter().any(|arg| term_touches_post(*arg, post, false)) {
            return Ok(());
        }
        let site = self.head().site(t.at());
        if let Some(read) = self.turns_read.clone() {
            let nth = (read.calls.iter()).position(|one| one.call.made.site == site);
            let asked = match nth {
                Some(nth) if callee_may_ask(self.model, callee, depth + 1) => {
                    self.turn_asks(&read, nth, depth, w)?
                }
                // It is not made where it is named.
                None if read.is_whole => Some(w.truth_of(false)),
                Some(_) | None => None,
            };
            if nth.is_some() || read.is_whole {
                let asked = asked.map(|asked| guard_truth(guard, asked, w));
                scope.truths.extend(asked);
                return Ok(());
            }
        }
        let rule_ids = callee_rules_for(self.model, callee);
        if !rules_may_have_precondition(self.model, &rule_ids, depth + 1) {
            return Ok(());
        }
        let (now, Some(next)) = self.moments() else {
            return Ok(());
        };
        let Ok(passes) = callee.passes(self.model.signed().sigs()) else {
            return Ok(());
        };
        let mut argued = Vec::with_capacity(args.len());
        for arg in args.iter().take(passes.len()) {
            let place = arg.place().and_then(|path| self.place_at(&path, now));
            argued.push(Argued {
                value: self.meant(*arg, w),
                place,
            });
        }
        let types = self.call_types(callee, t);
        let site = self.head().site(t.at());
        let call = ((callee, &site), &*rule_ids);
        let nested_rules = self.build_call_rules(call, (&argued, &types), (now, next), w)?;
        if let Some(precond) = self.extract_call_precondition(&nested_rules, depth + 1, w)? {
            scope.truths.push(guard_truth(guard, precond, w));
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
            let post = post_of(contract);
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
                let post = post_of(contract);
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

    fn finish_pre_scope(
        &mut self,
        mut scope: PreScope<'m, W>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let mut out = std::mem::take(&mut scope.truths);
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
        self.promote_defs_to_bounds(&mut scope);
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
            let _ = self.framed(frame, rule.bound.clone(), |session| -> Result<(), Why> {
                let guard = match rule.contract.when() {
                    Some(when) => {
                        if term_touches_post(when, &rule.post, false) {
                            return Ok(());
                        }
                        Some(session.truth_term(when, w)?)
                    }
                    None => None,
                };
                session.register_made_in_term(guard, rule.contract.then(), &rule.post, w);
                Ok(())
            });
        }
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
                self.register_made_in_term(guard, b, post, w);
            }
            Form::Op(Operation::Logic(Logic::Implies, [ant, cons])) => {
                if term_touches_post(ant, post, false) {
                    return;
                }
                if let Ok(ant_t) = self.truth_term(ant, w) {
                    let sub = join_guard(guard, Some(ant_t), w);
                    self.register_made_in_term(sub, cons, post, w);
                }
            }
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
