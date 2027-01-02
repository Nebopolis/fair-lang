//! Each question a step is asked about the rules of a call it makes, and those rules read
//! as one call's: with what each parameter stands for, and which of what they read the call
//! leaves or gives. What the question asks of them is said in [`super::outcome`].

use fair_base::{Cited, CitedText};
use fair_names::symbols::{Doer, Group as _, RuleId};
use fair_sema::model::Modelled;
use fair_sema::term::Contract;
use fair_terms::{
    Binder, Callee, Domain, FieldSource, Form, HoleLimit, LocalRef, Logic, MemberIn, Operation,
    ReadBy, TermRef, Undecided, Viewed,
};

use crate::moment::Moment;

use super::atom::Site;
use super::handles::Why;
use super::machine::opened_rule;
use super::plan::{Made, Planned, StepPlan};
use super::session::{BoundLocals, CallReading, InstanceValue, MadeAt, Opening, Session, TypesAre};
use super::step::{Argued, bind_result};
use super::theory::World;
use super::truths::{Reach, both};

/// Which rules of a step one question asks of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CallIndex {
    /// None yet: what a step no machine takes is given before any call of it.
    Before,
    /// Those of the call at this place of [`StepPlan::calls`], each after the calls of its
    /// own `do` list.
    Direct(usize),
    /// Those that say what the step itself does, after the calls of its `do` list.
    Own,
    /// The same, of the outcome that this one of the rules graded `may` states.
    May(usize),
}

/// One question about the rules of a call that a step makes, or of the step itself.
#[derive(Clone, Copy, Debug)]
pub struct CallCheck<'m> {
    pub(super) index: CallIndex,
    of: Option<Callee>,
    by: Option<RuleId>,
    model: &'m Modelled,
}

impl<'m> CallCheck<'m> {
    /// What a step no machine takes, of a design of `model`, is given: whether some state
    /// allows it.
    #[must_use]
    pub const fn before(model: &'m Modelled) -> CallCheck<'m> {
        CallCheck {
            index: CallIndex::Before,
            of: None,
            by: None,
            model,
        }
    }

    /// Cited name of the called effect or op, or `None` for the step's own rules.
    #[must_use]
    pub fn said(&self) -> Option<CitedText<Cited>> {
        let of = self.of?;
        let symbols = self.model.signed().names().symbols();
        Some(CitedText::new().cite(symbols.path(of.symbol())))
    }

    /// Cited name of the rule graded `may` whose outcome is asked about.
    #[must_use]
    pub fn allowed_by(&self) -> Option<CitedText<Cited>> {
        self.by.map(|by| self.rule_said(by))
    }

    /// Cited name of `rule`, one of those the question is about.
    #[must_use]
    pub fn rule_said(&self, rule: RuleId) -> CitedText<Cited> {
        let symbols = self.model.signed().names().symbols();
        CitedText::new().cite(symbols.path(rule.symbol()))
    }
}

/// A rule of a call, with the frame it is read in.
pub(super) struct CallRule<'m, W: World<'m>> {
    pub(super) rule: RuleId,
    pub(super) contract: Contract<'m>,
    pub(super) frame: Opening<'m, W>,
    pub(super) bound: BoundLocals<'m, W>,
    pub(super) post: Post<'m>,
}

/// What the calls are that a rule of a call names.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Names {
    /// Calls that are made, whose rules hold beside the rule.
    #[default]
    Made,
    /// Calls that the `do` list of the body makes, or does not: a claim of it.
    Listed(Doer),
    /// Calls that are read over.
    PassedOver,
}

/// What a rule of a call reads that the call gives a value: each place it primes, and each
/// local that stands for what it gives.
#[derive(Clone, Default)]
pub(super) struct Post<'m> {
    locals: Vec<LocalRef<'m>>,
    names: Names,
}

impl<'m> Post<'m> {
    /// Of the rule `contract`, whose calls are made unless the body has a `do`.
    fn of(model: &Modelled, contract: Contract<'m>) -> Post<'m> {
        let answer = contract.answering().answer;
        let answer = answer.filter(|answer| Some(*answer) != contract.result());
        let lists = contract.doer().filter(|doer| model.lists_calls(*doer));
        Post {
            locals: contract.result().into_iter().chain(answer).collect(),
            names: lists.map_or(Names::Made, Names::Listed),
        }
    }

    /// The same, with each call it names read over.
    fn passing_over(self) -> Post<'m> {
        Post {
            names: Names::PassedOver,
            ..self
        }
    }

    /// The locals that stand for what the call gives.
    pub(super) fn given(&self) -> &[LocalRef<'m>] {
        &self.locals
    }

    fn is_given(&self, local: LocalRef<'_>) -> bool {
        self.locals.contains(&local)
    }

    /// Whether a call the rule names is made as the rule says.
    pub(super) const fn makes_calls(&self) -> bool {
        matches!(self.names, Names::Made)
    }
}

/// Whether `t` mentions any post-state value (primed place, call result/answer,
/// `.result`/`.answer`, or a made call in positive making position).
pub(super) fn term_touches_post(
    t: TermRef<'_>,
    post: &Post<'_>,
    call_reading_is_make: bool,
) -> bool {
    match t.form() {
        Form::Primed(_) | Form::Gave(_) => true,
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
                    FieldSource::Spread { .. }
                    | FieldSource::Default
                    | FieldSource::Inherited(_) => false,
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

pub(super) fn domain_touches_post(domain: &Domain<Viewed<'_>>, post: &Post<'_>) -> bool {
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

/// Each question about the rules of the calls of the step `plan`, and of the step itself.
fn checks_of<'m>(model: &'m Modelled, plan: &StepPlan<'m>) -> Vec<CallCheck<'m>> {
    let of = |index, of, by| CallCheck {
        index,
        of,
        by,
        model,
    };
    let mut found = Vec::new();
    let (says, allows) = match &plan.of {
        Planned::Step(step) => (
            step.serves().next().is_some(),
            step.allows().map(|rule| rule.id()).collect(),
        ),
        Planned::Lone(lone) => (
            (!lone.says().is_empty()
                || (lone.is_of_definition()
                    && lone.op().is_some_and(|op| {
                        !model.allowed_on_op(op).is_empty()
                            && model.promised(ReadBy::Op(op)).next().is_none()
                    })))
                && !lone.is_asked_in_place(),
            lone.allows().to_vec(),
        ),
        Planned::End(end) => (!end.says().is_empty(), end.allows().to_vec()),
        Planned::Settle(_) => (false, Vec::new()),
    };
    let is_in_place = matches!(plan.of, Planned::Lone(lone) if lone.is_asked_in_place());
    if !is_in_place {
        let mut calls = Vec::new();
        for made in &plan.calls {
            in_order(made, &mut calls);
        }
        for (nth, made) in calls.into_iter().enumerate() {
            let callee = made.call.callee;
            if states_anything(model, made) {
                found.push(of(CallIndex::Direct(nth), Some(callee), None));
            }
        }
    }
    if says {
        found.push(of(CallIndex::Own, None, None));
    }
    for (nth, rule) in allows.into_iter().enumerate() {
        found.push(of(CallIndex::May(nth), None, Some(rule)));
    }
    found
}

/// `made` after each call of its `do` list, at any depth.
fn in_order<'p, 'm>(made: &'p Made<'m>, found: &mut Vec<&'p Made<'m>>) {
    for nested in &made.nested {
        in_order(nested, found);
    }
    found.push(made);
}

/// Whether a rule, or a machine whose step it is, says what the call `made` does, and
/// nothing else asks it. An op (on a value or served over a flow) is asked that once, of
/// whatever it is given.
fn states_anything(model: &Modelled, made: &Made<'_>) -> bool {
    let callee = made.call.callee;
    let is_op = matches!(callee, Callee::Made(fair_terms::StepMade::Op(_)))
        || callee.stepped_on_value(model.signed().sigs()).is_some();
    !is_op && (!made.rules.is_empty() || model.footprint(callee).step().is_some())
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Each question about the rules of the calls of this step, and of the step itself.
    #[must_use]
    pub(super) fn call_checks(&self) -> Vec<CallCheck<'m>> {
        (self.plan()).map_or_else(Vec::new, |plan| checks_of(self.model, &plan))
    }

    /// The rule `rule`, which `contract` opens, as one of a call: read in `frame`, where its
    /// bare names are those of the machine it stands under or of the frame on top.
    pub(super) fn rule_of_call(
        &self,
        (rule, contract): (RuleId, Contract<'m>),
        frame: Opening<'m, W>,
        bound: BoundLocals<'m, W>,
    ) -> CallRule<'m, W> {
        let post = Post::of(self.model, contract);
        let reading = match post.names {
            Names::Listed(doer) => CallReading::Listed(doer),
            Names::Made | Names::PassedOver => CallReading::Read,
        };
        let instance = match frame.instance.value {
            InstanceValue::None => self.standing_of(contract),
            InstanceValue::One(_) | InstanceValue::Two { .. } | InstanceValue::AfterOnly { .. } => {
                frame.instance
            }
        };
        CallRule {
            rule,
            contract,
            frame: Opening {
                instance,
                reading,
                ..frame
            },
            bound,
            post,
        }
    }

    /// The same, where what a call that it names leaves is that call's to say.
    pub(super) fn rule_alone(
        &self,
        rule: (RuleId, Contract<'m>),
        frame: Opening<'m, W>,
        bound: BoundLocals<'m, W>,
    ) -> CallRule<'m, W> {
        let rule = self.rule_of_call(rule, frame, bound);
        CallRule {
            post: rule.post.passing_over(),
            ..rule
        }
    }

    /// The rules `rules`, each under what the call `site` calls, given `argued` at `types`
    /// from the first of `moments` to the second.
    pub(super) fn rules_under(
        &self,
        (site, rules): (&Site, &[RuleId]),
        (argued, types): (&[Argued<'m, W>], &TypesAre<'m, W>),
        moments: (Moment, Moment),
    ) -> Result<Vec<CallRule<'m, W>>, Why> {
        let each = rules.iter().map(|rule| {
            let contract = opened_rule(self.model, *rule)?;
            let (mut head, mut bound) =
                self.callee_frame_of(site, &contract.params(), argued, moments)?;
            head.types.clone_from(types);
            bind_result(contract, site, &mut bound);
            Ok(self.rule_of_call((*rule, contract), head, bound))
        });
        each.collect()
    }

    /// The same of a call of `callee`, with the rules on the op it is a call of.
    pub(super) fn build_call_rules(
        &mut self,
        ((callee, site), rules): ((Callee, &Site), &[RuleId]),
        (argued, types): (&[Argued<'m, W>], &TypesAre<'m, W>),
        moments: (Moment, Moment),
        w: &mut W,
    ) -> Result<Vec<CallRule<'m, W>>, Why> {
        let mut out = self.rules_under((site, rules), (argued, types), moments)?;
        if let Some((op, definition)) = callee.stepped_on_value(self.model.signed().sigs()) {
            for (rule, _) in self.model.promised(ReadBy::Op(op)) {
                let contract = opened_rule(self.model, rule)?;
                let given = (site, argued, types);
                let (head, bound) =
                    self.op_rule_frame((contract, definition), given, moments, w)?;
                out.push(self.rule_of_call((rule, contract), head, bound));
            }
        }
        Ok(out)
    }

    /// The `may` rules of a call of `callee`, with those on the op it is a call of.
    pub(super) fn build_may_rules(
        &mut self,
        (callee, site): (Callee, &Site),
        (argued, types): (&[Argued<'m, W>], &TypesAre<'m, W>),
        moments: (Moment, Moment),
        w: &mut W,
    ) -> Result<Vec<CallRule<'m, W>>, Why> {
        let allows = self.model.footprint(callee).allows();
        let mut out = self.rules_under((site, allows), (argued, types), moments)?;
        if let Some((op, definition)) = callee.stepped_on_value(self.model.signed().sigs()) {
            for &rule in self.model.allowed_on_op(op) {
                let contract = opened_rule(self.model, rule)?;
                let given = (site, argued, types);
                let (head, bound) =
                    self.op_rule_frame((contract, definition), given, moments, w)?;
                out.push(self.rule_of_call((rule, contract), head, bound));
            }
        }
        Ok(out)
    }

    /// Records each call that `rules` name and so make, where whether it is made reads
    /// nothing the call leaves.
    pub(super) fn register_deterministic_made_calls(
        &mut self,
        rules: &[CallRule<'m, W>],
        w: &mut W,
    ) {
        for rule in rules {
            let (contract, post) = (rule.contract, &rule.post);
            self.framed(
                rule.frame.clone(),
                rule.bound.clone(),
                |session| match contract.when() {
                    Some(when) => {
                        session.register_made_where(None, (when, contract.then()), post, w);
                    }
                    None => session.register_made_in_term(None, contract.then(), post, w),
                },
            );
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
        let guard = match guard {
            Some(guard) => both(guard, &when, w),
            None => when.clone(),
        };
        self.reached_by(Reach::Opening(when), w, |s, w| {
            s.register_made_in_term(Some(guard), then, post, w);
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
                let is_before = !term_touches_post(a, post, true) && !self.model.names_calls(a);
                match is_before.then(|| self.truth_term(a, w).ok()).flatten() {
                    Some(left) => self.reached_by(Reach::Opening(left), w, |s, w| {
                        s.register_made_in_term(guard, b, post, w);
                    }),
                    None => self.register_made_in_term(guard, b, post, w),
                }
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
