//! That a value a function or a definition with no body gives meets what it
//! promises, and the few values that are tried where one is asked for: what its
//! own contract names and the least of its type.

use fair_names::symbols::{Callable, FieldId, FnId, Group as _, RuleId, Sym};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, RefinedDecl, ValuedDecl, kind};
use fair_sema::model::rests::GoalOf;
use fair_syntax::NodeRef;
use fair_terms::{Form, LocalRef, Logic, MemberIn, Operation, Ordered, ReadBy, TermRef};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim};

use super::calls::called_bounds;
use super::forms::{UndecidedBounds, law_plan, undecided_limits};
use super::handles::{ArmOf, AtTypes, Why};
use super::interpreted::Interpreted;
use super::laws::{Defined, PromisedCall};
use super::machine::opened_rule;
use super::readback::{OpenValues, Pin};
use super::session::{Keeps, LocalBound, Meaning, Meant, Opens, Session, Truthful, TypesAre};
use super::sorts::Shape;
use super::theory::World;
use super::trial::input_atom;
use super::truths;

/// The most values of a call that are tried.
const TRIED: usize = 16;

/// How many of the least values of its type are among them.
const LEAST: usize = 2;

/// How deep in its type a value is made.
const DEPTH: usize = 3;

/// What a call is asked to give.
pub enum Giving<V> {
    /// Any value.
    Any,
    /// This one of the domain's.
    Of(V),
    /// This one, written out.
    Known(EvalValue),
}

/// One condition on what a call of a function with no body gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Condition<'m> {
    /// What the line of the function says of its result.
    OfResult,
    /// This rule under it.
    Rule(Declared<'m, kind::Rule>),
}

impl Interpreted {
    /// Each condition on what a call of `of` gives, where no body gives that: what its
    /// line says first, then each rule under it.
    #[must_use]
    pub fn conditions(&self, of: Declared<'_, kind::CallableDecl>) -> Vec<Condition<'_>> {
        let model = self.model();
        let line = model.bodies().open(of.id()).ok().flatten();
        let limits = line.and_then(|line| undecided_limits(line.root()));
        let limits = limits.filter(|limits| limits.is_limited());
        let rules = model.promised(ReadBy::from(of.id()));
        let rules = rules.map(|(rule, _)| Condition::Rule(model.handle(rule)));
        (limits.map(|_| Condition::OfResult).into_iter())
            .chain(rules)
            .collect()
    }
}

/// What is stated of a call did not read, though nothing told of an error there.
pub(super) const UNREAD: Why = Why::Fault(fair_value::CheckerFault::MalformedTerm);

/// A call, what it takes, and where it is asked of.
type AtInput<'c, 'm, W> = (&'c PromisedCall, &'c [Meant<'m, W>], NodeRef);

/// What one body states of what a call gives.
struct Stating<'m> {
    params: Box<[LocalRef<'m>]>,
    /// What it reads as what the call gives.
    gives: Option<Gives<'m>>,
    terms: Vec<TermRef<'m>>,
}

/// How a body reads what a call gives.
#[derive(Clone, Copy)]
enum Gives<'m> {
    /// As this local of a contract.
    Local(LocalRef<'m>),
    /// By a call of it at the body's own variables, as this term is.
    Call(TermRef<'m>),
}

impl<'m> Gives<'m> {
    /// Whether `term` reads it.
    fn is_read_by(self, term: TermRef<'m>) -> bool {
        match (self, term.form()) {
            (Gives::Local(own), Form::Local(local)) => local == own,
            (Gives::Call(own), Form::Call(callee, ..)) => {
                matches!(own.form(), Form::Call(of, ..) if of == callee)
                    && variables(own) == variables(term)
            }
            _ => false,
        }
    }
}

/// The variables the call `term` is made at, none where it is made at
/// anything else or at one twice.
fn variables(term: TermRef<'_>) -> Option<Box<[LocalRef<'_>]>> {
    let Form::Call(_, _, args) = term.form() else {
        return None;
    };
    let mut locals = Vec::with_capacity(args.len());
    for arg in &args {
        match arg.same_value().form() {
            Form::Local(local) if !locals.contains(&local) => locals.push(local),
            _ => return None,
        }
    }
    Some(locals.into())
}

/// What the design's rule `rule` states of a call of `of` at variables of its
/// own, none where it reads no such call.
fn stated_by(model: &Modelled, rule: RuleId, of: ReadBy) -> Option<Stating<'_>> {
    let plan = law_plan(model.handle::<kind::Rule>(rule).given_law()?);
    let terms: Vec<_> = plan.guards.into_iter().chain([plan.body]).collect();
    let calls = terms.iter().flat_map(|term| term.descendants());
    let (call, params) = calls
        .filter(|term| {
            matches!(term.form(), Form::Call(callee, ..)
                if callee.read_by(model.signed().sigs()) == Some(of))
        })
        .find_map(|term| Some((term, variables(term)?)))?;
    Some(Stating {
        params,
        gives: Some(Gives::Call(call)),
        terms,
    })
}

/// One value every call of a thing may give: a term of what is stated of it,
/// or the number that lies this far from it.
pub(super) struct Beside<'m> {
    named: Named<'m>,
    by: i8,
}

/// The values that the contract of `of`, and the rules `rules` of the design,
/// set beside what a call of it gives, then the other terms they read of what
/// it takes. None reads what no body gives.
fn beside(model: &Modelled, of: ReadBy, rules: impl Iterator<Item = RuleId>) -> Vec<Beside<'_>> {
    let own = of.callable().and_then(|of| stating(model, of));
    let by_rules = rules.filter_map(|by| stated_by(model, by, of));
    let stated = own.into_iter().flatten().chain(by_rules);
    let named = stated.flat_map(|one| one.named());
    // What the checker computes of std is given too.
    let is_open = |of: &Sym| FnId::of(*of).is_none_or(|of| model.vocab().given_fn(of).is_none());
    let is_given = |one: &Named<'_>| {
        one.beside.as_ref().is_none_or(Vec::is_empty)
            && !model.given_reads([one.term], true).iter().any(is_open)
    };
    let (mut first, others): (Vec<_>, Vec<_>) = (named.filter(is_given))
        .flat_map(|named| {
            let by: &[i8] = if named.strict { &[1, -1] } else { &[0] };
            by.iter().map(move |by| Beside {
                named: named.clone(),
                by: *by,
            })
        })
        .partition(|one| one.named.beside.is_some());
    first.extend(others);
    first.truncate(TRIED - LEAST);
    first
}

/// The numbers that the contract of `of`, and the rules `rules` of the design, set beside
/// the input `nth` of a call of it, each with the next one down and the next one up. The
/// type of that input may set them.
pub(super) fn marks(
    model: &Modelled,
    (of, nth): (Callable, usize),
    rules: impl Iterator<Item = RuleId>,
) -> Vec<Beside<'_>> {
    let by_rules = rules.filter_map(|by| stated_by(model, by, of.into()));
    let stated = stating(model, of).into_iter().flatten().chain(by_rules);
    let mut marks = Vec::new();
    for one in stated {
        let Some(input) = one.params.get(nth).copied() else {
            continue;
        };
        marks.extend(set_beside(model, input, &one.terms));
        for ask in model.signed().said_of(input.ty()).refines {
            if let Ok(Some(condition)) = model.bodies().open(ask.refine)
                && let Some(itself) = condition.itself().filter(|_| ask.path.is_empty())
            {
                marks.extend(set_beside(model, itself, &[condition.root()]));
            }
        }
    }
    (marks.into_iter())
        .flat_map(|term| {
            [0, -1, 1].map(|by| Beside {
                named: Named {
                    params: Box::default(),
                    term,
                    beside: None,
                    strict: false,
                },
                by,
            })
        })
        .collect()
}

/// Each term of `terms` that reads nothing and is compared with one that reads `input` and
/// makes no call that no body gives.
fn set_beside<'m>(
    model: &Modelled,
    input: LocalRef<'m>,
    terms: &[TermRef<'m>],
) -> Vec<TermRef<'m>> {
    let mut found = Vec::new();
    for term in terms.iter().flat_map(|term| term.descendants()) {
        let sides = match term.form() {
            Form::Op(Operation::Equal(_, _, sides) | Operation::Order(_, _, sides)) => {
                sides.to_vec()
            }
            Form::Op(Operation::Member {
                elem,
                of: MemberIn::Range(of),
                ..
            }) => vec![elem, of.low, of.high],
            _ => continue,
        };
        let is_known = |term: &TermRef<'m>| model.open_reads([*term]).is_empty();
        let reads = sides.into_iter().filter(is_known);
        let reads = reads.filter_map(|term| Some((term, term.reads_locals()?)));
        let reads: Vec<_> = reads.collect();
        if reads.iter().any(|(_, reads)| reads.contains(&input)) {
            let closed = reads.into_iter().filter(|(term, reads)| {
                reads.is_empty() && !term.reads_state() && !term.rests_on_facts()
            });
            found.extend(closed.map(|(term, _)| term));
        }
    }
    found
}

/// How many values [`Session::tried_at`] knows for a call of `of`, of which
/// `rules` state something.
pub(super) fn tries(model: &Modelled, of: ReadBy, rules: impl Iterator<Item = RuleId>) -> usize {
    beside(model, of, rules).len() + LEAST
}

/// The place of the least value of its type among those [`Session::tried_at`] knows for
/// a call of `of`, of which `rules` state something.
pub(super) fn first_least(
    model: &Modelled,
    of: ReadBy,
    rules: impl Iterator<Item = RuleId>,
) -> usize {
    beside(model, of, rules).len()
}

/// A term of a contract that reads the call's inputs alone.
#[derive(Clone)]
struct Named<'m> {
    /// The locals the inputs are in its body.
    params: Box<[LocalRef<'m>]>,
    term: TermRef<'m>,
    /// The part of what the call gives that the contract sets beside it, by
    /// the fields that lead there.
    beside: Option<Vec<FieldId>>,
    /// Whether that part is to be strictly above it or below it.
    strict: bool,
}

/// Each body that states something of what a call of `of` gives, none where
/// one holds an error.
fn stating(model: &Modelled, of: Callable) -> Option<Vec<Stating<'_>>> {
    let mut all = Vec::new();
    if let Some(body) = model.bodies().open(of).ok()? {
        let limits = undecided_limits(body.root())?;
        let cond = limits.holds;
        all.push(Stating {
            params: body.params(),
            gives: cond.as_ref().map(|cond| Gives::Local(cond.it)),
            terms: cond.map(|cond| cond.holds).into_iter().collect(),
        });
    }
    for (rule, _) in model.promised(ReadBy::from(of)) {
        let contract = opened_rule(model, rule).ok()?;
        all.push(Stating {
            params: contract.params(),
            gives: contract.result().map(Gives::Local),
            terms: (contract.when().into_iter())
                .chain([contract.then()])
                .collect(),
        });
    }
    Some(all)
}

/// The symbols of the locals that hold what a call of `of` takes, in what is first
/// stated of it.
pub(super) fn params_of(model: &Modelled, of: Callable) -> Option<Vec<Sym>> {
    let stating = stating(model, of)?;
    let params = &stating.first()?.params;
    Some(params.iter().map(|param| param.symbol()).collect())
}

/// The fields that lead from `whole` to the part of it `term` is.
fn part_of<'m>(term: TermRef<'m>, whole: Gives<'m>) -> Option<Vec<FieldId>> {
    let term = term.same_value();
    if whole.is_read_by(term) {
        return Some(Vec::new());
    }
    let Form::Op(Operation::Field(field, of)) = term.form() else {
        return None;
    };
    let mut path = part_of(of, whole)?;
    path.push(field);
    Some(path)
}

impl<'m> Stating<'m> {
    /// Each term that reads the inputs alone, what the contract sets beside a
    /// part of what the call gives first.
    fn named(&self) -> Vec<Named<'m>> {
        let mut beside = Vec::new();
        let mut others = Vec::new();
        let of_inputs = |term: TermRef<'m>| {
            let reads = term.reads_locals();
            reads.is_some_and(|reads| reads.iter().all(|local| self.params.contains(local)))
                && !term.reads_state()
                && !term.rests_on_facts()
        };
        let part = |term: TermRef<'m>| part_of(term, self.gives?);
        let mut note = |to: TermRef<'m>, term: TermRef<'m>, strict: bool| {
            let parts = match to.same_value().form() {
                Form::Op(Operation::Concat(both)) => both.to_vec(),
                _ => vec![to],
            };
            for path in parts.into_iter().filter_map(part) {
                if of_inputs(term) {
                    beside.push(Named {
                        params: self.params.clone(),
                        term,
                        beside: Some(path),
                        strict,
                    });
                }
            }
        };
        for term in self.terms.iter().flat_map(|term| term.descendants()) {
            let sides = match term.form() {
                Form::Op(
                    Operation::Equal(_, _, sides)
                    | Operation::Order(Ordered::AtMost | Ordered::AtLeast, _, sides)
                    | Operation::Logic(Logic::Iff, sides),
                ) => Some((sides, false)),
                Form::Op(Operation::Order(Ordered::Less | Ordered::Greater, _, sides)) => {
                    Some((sides, true))
                }
                _ => None,
            };
            if let Some(([left, right], strict)) = sides {
                note(left, right, strict);
                note(right, left, strict);
            }
            if of_inputs(term) {
                others.push(Named {
                    params: self.params.clone(),
                    term,
                    beside: None,
                    strict: false,
                });
            }
        }
        beside.extend(others);
        beside
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The value `nth` of those tried for every call of `of`, for one at
    /// `args` that gives a value of `ty`. The same term or constant is read at
    /// each call, so what it gives is a function of what the call takes. None
    /// where it is of another type.
    pub(super) fn tried_at(
        &mut self,
        (of, nth): (ReadBy, usize),
        args: &[Meant<'m, W>],
        ty: TyId,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let (model, ty) = (self.model, self.resolved(ty));
        let named = [of.symbol()];
        let set = beside(model, of, self.within.laws().stating(&named));
        let Some(one) = set.get(nth) else {
            let mut least = self.least(ty, DEPTH, w).into_iter();
            return Ok(least.nth(nth - set.len()));
        };
        self.beside_at(one, args, ty, w)
    }

    /// The value `one` is for a call at `args`, none where it is not of `ty`.
    pub(super) fn beside_at(
        &mut self,
        one: &Beside<'m>,
        args: &[Meant<'m, W>],
        ty: TyId,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let Beside { named, by } = one;
        let types = self.model.signed().types();
        let is_of = types.unrefined(self.resolved(named.term.ty())) == types.unrefined(ty);
        if !is_of || named.params.len() != args.len() {
            return Ok(None);
        }
        let bound = (named.params.iter().zip(args))
            .map(|(local, arg)| (*local, LocalBound::Value(arg.clone())))
            .collect();
        let head = self.head().under(Opens::Law);
        let value = self.within((head, bound), Keeps::Reads, named.term.at(), w, |s, w| {
            s.meant(named.term, w)
        })?;
        if *by == 0 {
            return Ok(Some(value));
        }
        let (sort, value) = (self.sort_of(ty, w)?, self.value(value, w)?);
        let one = w.number(1.into(), &sort);
        let next = match by {
            1 => w.add(value, one, &sort),
            _ => w.sub(value, one, &sort),
        };
        Meant::answer(next, ty, w).map(Some)
    }

    /// The value that stands for any one a call of `of` gives, once
    /// [`Self::may_give`] was asked of it.
    pub fn given_any(&self, of: Declared<'m, kind::CallableDecl>) -> Option<W::Value> {
        self.memo.fresh.get(&input_atom(of.sym())).cloned()
    }

    /// That a call of `of` may give `gives` at any input: what `of` promises of it.
    pub fn may_give(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
        gives: Giving<W::Value>,
        w: &mut W,
    ) -> W::Truth {
        self.may_give_at(self.at_types(of.id(), None), gives, w)
    }

    /// That some value of the type of `of` meets the limits of its free set or hole.
    pub fn may_hold_value(&mut self, of: ValuedDecl<'m>, w: &mut W) -> W::Truth {
        let sym = of.of().symbol();
        self.shows = Some(GoalOf::Claim(sym));
        let said = (|| {
            let body = self
                .model
                .bodies()
                .open(of.of())
                .ok()
                .flatten()
                .ok_or(UNREAD)?;
            let root = body.root();
            let at = root.at();
            let ty = root.ty();
            let atom = input_atom(sym);
            let value = self.domain_value(&atom, ty, at, w)?;
            let gives = Meant::answer(value, ty, w)?;
            let typed = self.says_all(&gives, ty, at, w)?.into_truth(w)?;
            let limits = match undecided_limits(root) {
                Some(limits) => {
                    let resolved = self.resolved(ty);
                    let is_type = |dom: &fair_terms::Domain<_>| matches!(dom, fair_terms::Domain::Type(t) if self.resolved(*t) == resolved);
                    let domain = limits.domain.filter(|dom| !is_type(dom));
                    let each: Result<Vec<_>, Why> = self
                        .bounded(at, (gives, ty), UndecidedBounds { domain, ..limits }, w)
                        .into_iter()
                        .collect();
                    truths::all(each?, w)
                }
                None => w.truth_of(true),
            };
            Ok(truths::both(typed, &limits, w))
        })();
        self.truth_or_failed(said, w)
    }

    /// That `answer` meets the free set or hole contract of `of`.
    pub fn valued_answer_meets(
        &mut self,
        of: ValuedDecl<'m>,
        answer: TermRef<'m>,
        w: &mut W,
    ) -> W::Truth {
        let sym = of.of().symbol();
        self.shows = Some(GoalOf::Claim(sym));
        let said = (|| {
            let body = self
                .model
                .bodies()
                .open(of.of())
                .ok()
                .flatten()
                .ok_or(UNREAD)?;
            let root = body.root();
            let at = root.at();
            let ty = root.ty();
            let head = self.head().under(Opens::Law);
            let gives = self.within((head, Vec::new()), Keeps::Reads, answer.at(), w, |s, w| {
                s.meant(answer, w)
            })?;
            let limits = match undecided_limits(root) {
                Some(limits) => {
                    let resolved = self.resolved(ty);
                    let is_type = |dom: &fair_terms::Domain<_>| matches!(dom, fair_terms::Domain::Type(t) if self.resolved(*t) == resolved);
                    let domain = limits.domain.filter(|dom| !is_type(dom));
                    let each: Result<Vec<_>, Why> = self
                        .bounded(at, (gives, ty), UndecidedBounds { domain, ..limits }, w)
                        .into_iter()
                        .collect();
                    truths::all(each?, w)
                }
                None => w.truth_of(true),
            };
            Ok(limits)
        })();
        self.truth_or_failed(said, w)
    }

    /// That some value of the refined type or record `of` exists.
    pub fn may_inhabit(&mut self, of: RefinedDecl<'m>, w: &mut W) -> W::Truth {
        let (at, _, stated_by) = self.model.signed().shapes().refine_site(of.refine());
        self.shows = Some(GoalOf::Claim(stated_by));
        let said = (|| {
            let ty = of.ty();
            let atom = input_atom(stated_by);
            let value = self.domain_value(&atom, ty, at, w)?;
            let gives = Meant::answer(value, ty, w)?;
            self.says_all(&gives, ty, at, w)?.into_truth(w)
        })();
        self.truth_or_failed(said, w)
    }

    /// The same, of a call at the types of `at_types`.
    fn may_give_at(
        &mut self,
        at_types: AtTypes<Callable>,
        gives: Giving<W::Value>,
        w: &mut W,
    ) -> W::Truth {
        self.at_any_input_of(at_types, w, |s, (call, args, at), w| {
            let is_any = matches!(gives, Giving::Any);
            let gives = match gives {
                Giving::Any => s.any_given(call, at, w)?,
                Giving::Of(own) => Meant::answer(own, call.gives, w)?,
                Giving::Known(value) => Meant::known(Interim::from(value), call.gives),
            };
            let typed = s.of_type(&gives, call.gives, at, w);
            let typed = match typed.and_then(|typed| typed.into_truth(w)) {
                Err(Why::Spent(_)) if is_any => w.truth_of(true),
                typed => typed?,
            };
            s.promises(call, (args, &gives), (typed, None), w)
        })
    }

    /// That each function `gave` holds to a value may give that value at any input, each
    /// call of one read as its value. False where it holds an op of an interface to one, or
    /// a function to something other than one value.
    pub fn may_all_give(&mut self, gave: &OpenValues, w: &mut W) -> W::Truth {
        self.pins.clone_from(&gave.0);
        // What these promise is what is asked.
        self.unsaid = gave.0.iter().map(|(by, _)| by.of.symbol()).collect();
        let mut all = w.truth_of(true);
        for (by, pin) in &gave.0 {
            let one = match (by.of.callable(), pin) {
                (Some(of), Pin::Value(value)) => {
                    self.may_give_at(by.map(|_| of), Giving::Known(value.clone()), w)
                }
                _ => w.truth_of(false),
            };
            all = w.and(all, one);
        }
        all
    }

    /// That the answer `via met_by` on `of` states meets what `of` promises at any input,
    /// or the one condition `alone` of that, each call of `of` itself read as what that
    /// answer gives there, and so of each other whose promise turns on that of `of` in turn
    /// and that states one. Nothing that rests on what these promise is given. That the
    /// answer is of the type is asked where the design writes it, as of each value given in
    /// a place.
    pub fn answer_meets(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
        alone: Option<Condition<'m>>,
        w: &mut W,
    ) -> W::Truth {
        let by = ReadBy::from(of.id());
        let model = self.model;
        let mut answered = self.within.laws().round_of(of.id());
        answered.retain(|one| model.handle::<kind::CallableDecl>(*one).met_by().is_some());
        if answered.is_empty() {
            answered.push(of.id());
        }
        let stated = |one| (AtTypes::any(ReadBy::from(one)), Pin::Stated);
        self.pins = answered.into_iter().map(stated).collect();
        self.at_any_input(of.id(), w, |s, (call, args, _), w| {
            let gives = s.answer_at((by, Vec::new()), args, w)?.ok_or(UNREAD)?;
            let typed = w.truth_of(true);
            s.promises(call, (args, &gives), (typed, alone), w)
        })
    }

    /// That what a call of `of` gives at any input meets what `of` promises.
    pub fn call_meets(&mut self, of: Declared<'m, kind::CallableDecl>, w: &mut W) -> W::Truth {
        self.at_any_input(of.id(), w, |s, (call, args, at), w| {
            let args_of = args.iter().cloned();
            let values: Result<Vec<_>, Why> = args_of.map(|arg| s.value(arg, w)).collect();
            let gives = s.applied_at(call, &values?, at, w)?;
            s.meets_all(call, args, &gives, at, w)
        })
    }

    /// What the answer `via met_by` on `of` states is at `args`, where the type parameters of
    /// `of` that the frame does not give stand for `types`: none where it states none.
    pub(super) fn answer_at(
        &mut self,
        (of, types): (ReadBy, TypesAre<'m, W>),
        args: &[Meant<'m, W>],
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let model = self.model;
        let Some(of) = of.callable() else {
            return Ok(None);
        };
        let Some(answer) = model.handle::<kind::CallableDecl>(of).met_by() else {
            return Ok(None);
        };
        let args = args.iter().cloned().map(LocalBound::Value);
        let bound = answer.params.into_iter().zip(args).collect();
        let mut head = self.head().under(Opens::Law);
        head.types = types;
        let at = answer.gives.at();
        let value = self.within((head, bound), Keeps::Reads, at, w, |s, w| {
            s.meant(answer.gives, w)
        })?;
        Ok(Some(value))
    }

    /// That what a call of `of` takes is `takes`.
    pub fn takes_are(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
        takes: &[EvalValue],
        w: &mut W,
    ) -> W::Truth {
        self.at_any_input(of.id(), w, |s, (call, args, at), w| {
            let mut each = Vec::with_capacity(args.len());
            for ((own, ty), known) in args.iter().zip(&call.takes).zip(takes) {
                let known = s.write(known, *ty, w)?;
                let known = Meant::answer(known, *ty, w)?;
                each.push(s.equal(own.clone(), known, at, w)?);
            }
            Ok(truths::all(each, w))
        })
    }

    /// The least value of the type a call of `of` gives, of the sort that
    /// [`Self::may_give`] reads it at.
    pub fn least_given(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
        w: &mut W,
    ) -> Option<W::Value> {
        let gives = self.promised_call(of.id())?.gives;
        let at_types = self.at_types(of.id(), None);
        let (head, _) = self.law_frame(Defined::Promised(at_types), of.id(), w);
        self.framed(head, Vec::new(), |s| {
            let least = s.least(gives, DEPTH, w).into_iter().next()?;
            s.value(least, w).ok()
        })
    }

    /// What `ask` says of a call of `of` at any values of what it takes, each type parameter
    /// of it a type of its own where its value rests on them.
    pub(super) fn at_any_input(
        &mut self,
        of: Callable,
        w: &mut W,
        ask: impl FnOnce(&mut Self, AtInput<'_, 'm, W>, &mut W) -> Truthful<'m, W>,
    ) -> W::Truth {
        self.at_any_input_of(self.at_types(of, None), w, ask)
    }

    /// The same, of a call at the types of `at_types`.
    fn at_any_input_of(
        &mut self,
        at_types: AtTypes<Callable>,
        w: &mut W,
        ask: impl FnOnce(&mut Self, AtInput<'_, 'm, W>, &mut W) -> Truthful<'m, W>,
    ) -> W::Truth {
        let of = at_types.of;
        self.shows = Some(GoalOf::Claim(of.symbol()));
        let node = self.model.signed().names().symbols().node(of.symbol());
        let read = (self.promised_call(of).zip(params_of(self.model, of))).zip(node);
        let (head, _) = self.law_frame(Defined::Promised(at_types), of, w);
        let said = self.framed(head, Vec::new(), |s| {
            let ((call, params), at) = read.ok_or(UNREAD)?;
            let mut args = Vec::with_capacity(params.len());
            for (param, ty) in params.iter().zip(&call.takes) {
                args.push(s.atom(&input_atom(*param), *ty, at, w)?);
            }
            ask(s, (&call, &args, at), w)
        });
        self.truth_or_failed(said, w)
    }

    /// The value that stands for any one `call` gives, of which nothing is given.
    fn any_given(&mut self, call: &PromisedCall, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        let atom = input_atom(call.of.symbol());
        let value = self.once(
            |memo| &mut memo.fresh,
            atom.clone(),
            |s, w| s.domain_value(&atom, call.gives, at, w),
            w,
        )?;
        Meant::answer(value, call.gives, w)
    }

    /// That `gives` is of the type `call` gives, and that each limit and each
    /// rule of the call holds of it: each read where those before it hold.
    pub(super) fn meets_all(
        &mut self,
        call: &PromisedCall,
        args: &[Meant<'m, W>],
        gives: &Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let typed = self.of_type(gives, call.gives, at, w)?.into_truth(w)?;
        self.promises(call, (args, gives), (typed, None), w)
    }

    /// That `typed` holds, and what [`Self::meets_all`] says of `gives` beside its type, or
    /// the one condition `alone` of that: a rule where the limits hold.
    fn promises(
        &mut self,
        call: &PromisedCall,
        (args, gives): (&[Meant<'m, W>], &Meant<'m, W>),
        (typed, alone): (W::Truth, Option<Condition<'m>>),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let value = self.value(gives.clone(), w)?;
        let holds: Truthful<'m, W> = World::under_asked(w, (typed.clone(), &value), |w| {
            let limits = self.limits_hold(call, args, gives, w)?;
            let limits = truths::all(limits, w);
            let promises: Vec<RuleId> = match alone {
                Some(Condition::OfResult) => return Ok(limits),
                Some(Condition::Rule(rule)) => vec![rule.id()],
                None => (self.model.promised(ReadBy::from(call.of)))
                    .map(|(rule, _)| rule)
                    .collect(),
            };
            let asked = (limits.clone(), &value);
            let ruled: Truthful<'m, W> = World::under_asked(w, asked, |w| {
                let mut all = Vec::with_capacity(promises.len());
                for rule in promises {
                    let contract = opened_rule(self.model, rule)?;
                    let bound = called_bounds(contract, args.iter().cloned(), gives);
                    all.push(self.callee(bound, |s| s.implied(contract, w))?);
                }
                Ok(truths::all(all, w))
            });
            let ruled = ruled?;
            Ok(match alone {
                Some(_) => truths::then(limits, &ruled, w),
                None => truths::both(limits, &ruled, w),
            })
        });
        Ok(truths::both(typed, &holds?, w))
    }

    /// The least value of `ty`, or one for each of its arms: first a few that
    /// meet what it asks of one whole, where it asks something.
    fn least(&mut self, ty: TyId, depth: usize, w: &mut W) -> Vec<Meant<'m, W>> {
        let mut found = Vec::new();
        if self.asks_whole(ty) && !self.generic(ty) {
            let samples = self.within.samples(self.resolved(ty));
            let known = |value: &EvalValue| Meant::known(Interim::from(value.clone()), ty);
            found.extend(samples.iter().map(known));
        }
        found.extend(self.least_formed(ty, depth, w));
        found
    }

    /// The least value of the form of `ty`, whatever it asks of one whole.
    fn least_formed(&mut self, ty: TyId, depth: usize, w: &mut W) -> Vec<Meant<'m, W>> {
        let Ok(shape) = self.shape(ty) else {
            return Vec::new();
        };
        let known = |value: EvalValue| vec![Meant::known(Interim::from(value), ty)];
        match &*shape {
            Shape::Truth => [false, true]
                .into_iter()
                .map(|holds| Meant::known(Interim::from(EvalValue::Truth(holds)), ty))
                .collect(),
            Shape::Int | Shape::Ratio => [0, 1]
                .into_iter()
                .map(|n| Meant::known(Interim::from(EvalValue::Num(n.into())), ty))
                .collect(),
            Shape::Text => known(EvalValue::Text(Box::default())),
            Shape::List(_) => known(EvalValue::List(Box::default())),
            Shape::Set(_) => known(EvalValue::Set(std::collections::BTreeSet::new())),
            Shape::Map(..) => known(EvalValue::Map(std::collections::BTreeMap::new())),
            Shape::Finite(_) => {
                let variants = self.variants_of(ty).unwrap_or_default();
                let made = variants.into_iter().take(TRIED).filter_map(|variant| {
                    self.made_at(ty, ArmOf::Variant(variant), Vec::new(), w)
                        .ok()
                });
                made.collect()
            }
            Shape::Data { arms, .. } => {
                let mut made = Vec::new();
                for (arm, parts) in arms.iter().take(TRIED) {
                    if depth == 0 && !parts.is_empty() {
                        continue;
                    }
                    let mut each = Vec::with_capacity(parts.len());
                    for (_, ty) in parts {
                        each.extend(
                            self.least(*ty, depth.saturating_sub(1), w)
                                .into_iter()
                                .next(),
                        );
                    }
                    if each.len() == parts.len() {
                        made.extend(self.made_at(ty, *arm, each, w).ok());
                    }
                }
                made
            }
            Shape::Opaque(_) => Vec::new(),
        }
    }
}
