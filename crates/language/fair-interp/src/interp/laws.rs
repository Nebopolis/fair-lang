//! The laws std and the design state: each a function marked `via law`,
//! whose body holds for every value of its parameters. A law is used
//! through its triggers, the terms of its body whose operands are its
//! parameters alone, of a form a domain has no complete theory of: a
//! product, a quotient, an operation on sets, or a call. Each goal is
//! given each law once, at every sort of its type parameters, and what
//! says what a function gives that tests for its types once at each list
//! of types it is called at. A law no trigger set covers is one the
//! domain's own theories decide, and is never given. The table is read
//! once of a model.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use fair_syntax::NodeRef;

use fair_names::symbols::{
    AnswerId, Callable, FnId, Generic, Group as _, OpId, RuleId, Sym, Symbols, TypeParamId,
};
use fair_sema::elaborated::Bodies;
use fair_sema::form::Valued;
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_sema::std_items::GivenFn;
pub(super) use fair_terms::LawHead as Head;
use fair_terms::{
    Atom, CallRef, Callee, Domain, Form, LocalRef, Op, ReadBy, SetMade, TermRef, Terms, Undecided,
};
use fair_types::asks::ParamsGiven;
use fair_types::kind::{Base, TyForm, TyId, kinds};
use fair_value::{EvalValue, Interim};

use crate::moment::Moment;

use super::calls::{by_theory, called_bounds};
use super::case::Case;
use super::courses::Course;
use super::forms::undecided_limits;
use super::handles::{AtTypes, CallAt, Calling, CallingOf, Given, GivenOf, OpaqueOf, Why};
use super::interpreted::Told;
use super::machine::{opened_body, opened_rule};
use super::parts::Says;
use super::session::{
    Asker, BoundLocals, Keeps, LocalBound, Meaning, Meant, Opening, Opens, Session, Trusted,
    Truthful, TypeIs, interface_at,
};
use super::sorts::SortsBy;
use super::theory::{Theory, World};
use super::truths::Reach;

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
    /// Whether it rests on what an interface promises, so it shows no promise.
    rests_on_a_promise: bool,
    pub(super) covers: Box<[Box<[Trigger]>]>,
}

/// A rule the design states of functions and ops with no body, read as a law
/// over the variables its leading `∀` binds, with each set of its calls of
/// them that together binds each variable.
#[derive(Clone, Debug)]
pub(super) struct StatedLaw {
    pub(super) rule: RuleId,
    /// The function or the definition it stands under.
    under: Option<Sym>,
    /// Whether it rests on what an interface promises, so it shows no promise.
    rests_on_a_promise: bool,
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
    /// At what it reads the calls it says something of.
    reads: Reads,
}

/// What a statement reads that other statements may say more of.
#[derive(Clone, Debug)]
struct Reads {
    /// Each call it makes of what it says something of, with what it takes.
    calls: Box<[(Sym, Takes)]>,
    /// Whether it reads a const that the design leaves open, or a state.
    reads_more: bool,
}

/// What a call takes.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Takes {
    /// The variables at these places.
    Variables(Box<[usize]>),
    /// Variables, and what calls of these give, each of its type.
    Calls(Box<[(Sym, TyId)]>),
    /// Something else, such as what is computed from a variable, or what a body gives it.
    Other,
}

impl Takes {
    /// What `call` takes, of the variables `params` and what calls of `of` give.
    fn of<'b>(
        layer: &Modelled,
        call: CallRef<'b>,
        params: &[LocalRef<'b>],
        of: &BTreeSet<Sym>,
    ) -> Takes {
        let mut places = Vec::new();
        let mut taken = Vec::new();
        for arg in call.places(params) {
            match arg {
                Ok(place) => places.push(place),
                Err(term) => {
                    let by = term.as_call().and_then(|call| {
                        let by = call.callee.read_by(layer.signed().sigs())?;
                        Some(Sym::from(by)).filter(|by| of.contains(by))
                    });
                    match by {
                        Some(by) => taken.push((by, term.ty())),
                        None => return Takes::Other,
                    }
                }
            }
        }
        if taken.is_empty() {
            Takes::Variables(places.into())
        } else {
            Takes::Calls(taken.into())
        }
    }
}

impl Reads {
    /// Those of `of` in the terms `said`, each with the variables it is over, and in the
    /// bodies that `said` calls, with what the terms read `beside`.
    fn of<'t, 'b: 't>(
        layer: &Modelled,
        said: impl Iterator<Item = (&'t [LocalRef<'b>], TermRef<'b>)>,
        of: &BTreeSet<Sym>,
        beside: ReadBeside,
    ) -> Reads {
        let mut each: Vec<_> = (beside.of.into_iter())
            .map(|of| (of, Takes::Other))
            .collect();
        for (params, term) in said {
            for call in term.calls() {
                let Some(by) = call.callee.read_by(layer.signed().sigs()) else {
                    continue;
                };
                if of.contains(&Sym::from(by)) {
                    each.push((Sym::from(by), Takes::of(layer, call, params, of)));
                } else if let Some(by) = by.callable() {
                    let is_read = |one: &&Sym| layer.reads_one(by, &BTreeSet::from([**one]));
                    each.extend(of.iter().filter(is_read).map(|one| (*one, Takes::Other)));
                }
            }
        }
        Reads {
            calls: each.into(),
            reads_more: beside.reads_more,
        }
    }

    /// The places of the variables that each takes, where all take the same: else it may
    /// say something of one call by another at other arguments.
    fn each_at(&self) -> Option<&[usize]> {
        let (_, first) = self.calls.first()?;
        let Takes::Variables(places) = first else {
            return None;
        };
        { self.calls.iter() }
            .all(|(_, takes)| takes == first)
            .then_some(places)
    }

    /// Each function, definition and op it says something of, once for each call.
    fn named(&self) -> impl Iterator<Item = Sym> {
        self.calls.iter().map(|(of, _)| *of)
    }

    /// Each way of its `binds` variables at which it reads one of `calls`: none where one
    /// of those does not tell them. A call tells them that takes them all, or that takes
    /// what other calls give, which [`Reads::keep_fresh`] keeps.
    fn values_at(&self, binds: usize, calls: &[CallGiven]) -> Option<Vec<Vec<EvalValue>>> {
        let mut each = Vec::new();
        for (by, args) in calls {
            for (_, takes) in self.calls.iter().filter(|(of, _)| *of == by.of.symbol()) {
                let places = match takes {
                    _ if self.reads_more => return None,
                    // It has one way.
                    _ if binds == 0 => &[],
                    Takes::Variables(places) => &places[..],
                    Takes::Calls(_) => continue,
                    Takes::Other => return None,
                };
                let value_at = |at: usize| {
                    let place = places.iter().position(|place| *place == at)?;
                    args.get(place).cloned()
                };
                each.push((0..binds).map(value_at).collect::<Option<Vec<_>>>()?);
            }
        }
        Some(each)
    }

    /// Keeps a call that takes what others give as one that tells its ways only where
    /// those are read nowhere else and give a number or a text, and nothing else is said
    /// of any function here, so each is among `free`: one that is not given can then give
    /// what no given call takes.
    fn keep_fresh(&mut self, layer: &Modelled, free: &BTreeSet<Sym>) {
        let is_unlimited = |ty| {
            matches!(
                layer.signed().types().kind(ty),
                TyForm::Base(kinds::BaseOf(Base::Chars(_) | Base::Num(_)))
            )
        };
        let taken = self.calls.iter().filter_map(|(_, takes)| match takes {
            Takes::Calls(of) => Some(of),
            Takes::Variables(_) | Takes::Other => None,
        });
        let taken: Vec<_> = taken.flatten().copied().collect();
        let made = |by: Sym| self.calls.iter().filter(|(of, _)| *of == by).count();
        let is_taken_alone = |by: Sym| made(by) == taken.iter().filter(|(of, _)| *of == by).count();
        let are_fresh = self.calls.iter().all(|(of, _)| free.contains(of))
            && taken
                .iter()
                .all(|(of, ty)| is_unlimited(*ty) && is_taken_alone(*of));
        if are_fresh {
            return;
        }
        for (_, takes) in &mut self.calls {
            if matches!(takes, Takes::Calls(_)) {
                *takes = Takes::Other;
            }
        }
    }
}

/// How a stated law is used.
#[derive(Clone, Debug)]
enum Used {
    /// It binds no variable, so it is given as it is.
    Whole,
    /// A goal that met each call of one of these sets is given it there.
    At(Box<[Box<[Trigger]>]>),
}

/// A call at known arguments.
type CallGiven = (AtTypes<ReadBy>, Box<[EvalValue]>);

impl StatedLaw {
    /// Each set of its calls a goal is given it at.
    fn covers(&self) -> &[Box<[Trigger]>] {
        match &self.used {
            Some(Used::At(covers)) => covers,
            Some(Used::Whole) | None => &[],
        }
    }

    /// The values of its variables at the ways `calls` give it at, at most
    /// `most` of each: none where no calls of its variables alone bind each.
    fn values_at(&self, calls: &[CallGiven], most: usize) -> Vec<Vec<EvalValue>> {
        (self.used.as_ref()).map_or_else(Vec::new, |used| used.values_at(self.binds, calls, most))
    }
}

/// Whether a function can be given a value whatever those it reads give.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Apart {
    /// It can, so what it promises rules nothing out.
    Yes,
    /// Each call of it can, whatever its other calls give, which it reads.
    EachCall,
    /// It is not found to.
    No,
}

/// What is left out of all that is stated of some functions.
#[derive(Clone, Copy)]
pub(super) struct Beside<'t> {
    /// This rule.
    pub(super) but: Option<RuleId>,
    /// All that each of these promises.
    pub(super) unsaid: &'t BTreeSet<Sym>,
    /// What each function that this holds of promises of others, where none of what is left
    /// reads it: it can be given a value whatever those give.
    pub(super) is_apart: &'t dyn Fn(Sym) -> bool,
    /// Who asks, which decides which rules and promises of other folders are visible.
    pub(super) asker: Asker,
}

impl Beside<'_> {
    /// Nothing but the rule `but`, seen by `asker`.
    pub(super) const fn rule(but: Option<RuleId>, asker: Asker) -> Beside<'static> {
        const NONE: &BTreeSet<Sym> = &BTreeSet::new();
        Beside {
            but,
            unsaid: NONE,
            is_apart: &|_| false,
            asker,
        }
    }
}

impl Used {
    /// The values of the `binds` variables at the ways `calls` give it at, at most `most`
    /// of each.
    fn values_at(&self, binds: usize, calls: &[CallGiven], most: usize) -> Vec<Vec<EvalValue>> {
        let covers = match self {
            Used::Whole => return vec![Vec::new()],
            Used::At(covers) => covers,
        };
        let mut each = Vec::new();
        for cover in covers {
            let mut found: Vec<Vec<Option<EvalValue>>> = vec![vec![None; binds]];
            for trigger in cover {
                let taken = calls.iter().filter(|(of, args)| {
                    matches!(trigger.head, Head::Call(by) if of.of.callable() == Some(by))
                        && args.len() == trigger.params.len()
                });
                let taken: Vec<_> = taken.collect();
                found = (found.iter())
                    .flat_map(|had| taken.iter().map(move |(_, args)| (had, args)))
                    .filter_map(|(had, args)| {
                        let mut had = had.clone();
                        for (at, arg) in trigger.params.iter().zip(args) {
                            match had.get_mut(*at)? {
                                Some(value) if value != arg => return None,
                                value => *value = Some(arg.clone()),
                            }
                        }
                        Some(had)
                    })
                    .take(most)
                    .collect();
            }
            each.extend(
                found
                    .into_iter()
                    .filter_map(|one| one.into_iter().collect()),
            );
        }
        each
    }
}

/// Each set of triggers that together bind each of `count` variables:
/// every trigger that binds them all alone, or else one set that covers
/// them. None where no set covers them.
fn covers(found: Vec<(Head, Box<[usize]>)>, count: usize) -> Option<Box<[Box<[Trigger]>]>> {
    let mut alone: Vec<Box<[Trigger]>> = Vec::new();
    let mut triggers: Vec<Trigger> = Vec::new();
    let mut covered = vec![false; count];
    for (head, places) in found {
        let trigger = Trigger {
            head,
            params: places,
        };
        if (0..count).all(|at| trigger.params.contains(&at)) {
            alone.push(Box::new([trigger.clone()]));
        }
        // A trigger that binds nothing new adds only instances.
        if trigger
            .params
            .iter()
            .all(|at| covered.get(*at).copied().unwrap_or(true))
        {
            continue;
        }
        for at in &trigger.params {
            if let Some(one) = covered.get_mut(*at) {
                *one = true;
            }
        }
        triggers.push(trigger);
    }
    // A term a domain's own theory reads stands in many goals the law says nothing of.
    let is_read = |set: &[Trigger]| {
        matches!(
            set,
            [Trigger {
                head: Head::Computed(fair_terms::Op::Length | fair_terms::Op::Contains),
                ..
            }]
        )
    };
    if alone.iter().any(|set| !is_read(set.as_ref())) {
        alone.retain(|set| !is_read(set.as_ref()));
    }
    if !alone.is_empty() {
        Some(alone.into())
    } else if !triggers.is_empty() && covered.iter().all(|one| *one) {
        Some(Box::new([triggers.into()]))
    } else {
        None
    }
}

/// Each rule of `layer` that states what functions and ops with no body
/// give, as a law. Its triggers are its calls that read one. A rule with an
/// occasion says what holds at a call or a step alone, which is given there.
fn stated(layer: &Modelled) -> Vec<StatedLaw> {
    let rules = (layer.every::<kind::Rule>()).filter(|rule| rule.on_events().is_empty());
    let laws = rules.filter_map(|rule| {
        let contract = rule.given_law()?;
        let mut of = rule.says_of();
        if !rule.is_assumed() {
            of.retain(|sym| !layer.is_observed(*sym));
        }
        let found = |most: usize| {
            let plan = super::forms::law_plan_of(contract, most);
            let locals: Vec<_> = plan.vars.iter().map(|(local, ..)| *local).collect();
            let terms = plan.guards.iter().chain([&plan.body]).copied();
            let found: Vec<_> = (terms.flat_map(|term| term.law_triggers(&locals)))
                .filter(|(head, _)| matches!(head, Head::Call(by) if layer.reads_one(*by, &of)))
                .collect();
            (locals, found)
        };
        let (mut locals, mut calls) = found(usize::MAX);
        let binds = locals.len();
        // A variable after those its calls bind is left bound in what it says.
        let bound = (0..binds).take_while(|at| calls.iter().any(|(_, places)| places.contains(at)));
        let bound = bound.count();
        if bound > 0 && bound < binds {
            let some = found(bound);
            // A `∀` that binds one of them with one after them binds all of its own.
            if some.0.len() == bound {
                (locals, calls) = some;
            }
        }
        let binds = locals.len();
        let terms = || contract.when().into_iter().chain([contract.then()]);
        let beside = ReadBeside::of(layer, terms(), None, BTreeSet::new());
        let said = terms().map(|term| (&locals[..], term));
        let reads = Reads::of(layer, said, &of, beside);
        let of_one_call = of.len() == 1
            && reads.each_at().is_some_and(|places| {
                let mut places = places.to_vec();
                places.sort_unstable();
                places.into_iter().eq(0..binds)
            });
        let used = if binds == 0 {
            Some(Used::Whole)
        } else {
            covers(calls, binds).map(Used::At)
        };
        Some(StatedLaw {
            rule: rule.id(),
            under: rule.callable().map(|of| of.sym()),
            rests_on_a_promise: !rule.is_assumed() && rule.rests_on_a_promise(),
            of: of.into_iter().collect(),
            binds,
            used,
            of_one_call,
            reads,
        })
    });
    laws.collect()
}

/// What a callable of the design that no body gives promises of others
/// no body gives, or of other calls of itself.
#[derive(Clone, Debug)]
struct PromiseOfOthers {
    by: Callable,
    /// The others: none where it is of its own calls alone.
    of: Box<[Sym]>,
    /// Whether it is of other calls of itself.
    is_of_itself: bool,
    /// How many parameters it has.
    binds: usize,
    /// Whether it is read at given values: no body gives what it is of, which
    /// has no type parameter.
    is_read: bool,
    /// How it is used: none where no calls of its parameters alone bind each.
    used: Option<Used>,
    /// At what it reads the calls of the others.
    reads: Reads,
}

/// Whether a body of `bodies` says what `of` gives, and not only what is so of it.
pub(crate) fn gives_value(bodies: &Bodies, of: Callable) -> bool {
    (bodies.sound(of)).is_some_and(|body| undecided_limits(body.root()).is_none())
}

/// What some terms read at any depth beside the calls they and the bodies they call make.
#[derive(Debug, Default)]
struct ReadBeside {
    /// Each function, definition and op of the design that no body gives which the
    /// condition of a type calls.
    of: BTreeSet<Sym>,
    /// Whether they read a const that the design leaves open, or a state.
    reads_more: bool,
}

impl ReadBeside {
    /// That of `said`, and of a value of the type `gives`, but for the conditions of the
    /// types `but`.
    fn of<'m>(
        layer: &'m Modelled,
        said: impl Iterator<Item = TermRef<'m>>,
        gives: Option<TyId>,
        but: BTreeSet<TyId>,
    ) -> ReadBeside {
        let (signed, bodies) = (layer.signed(), layer.bodies());
        let mut found = ReadBeside::default();
        let (mut types, mut read) = (but, BTreeSet::new());
        let mut asked = |ty: TyId| {
            let is_new = types.insert(ty);
            let asks = if is_new { signed.asks(ty) } else { Vec::new() };
            let conditions = asks.into_iter().filter_map(|ask| bodies.sound(ask.refine));
            conditions.map(|condition| (condition.root(), true))
        };
        // Each term with whether the condition of a type reads it.
        let mut todo: Vec<(TermRef<'m>, bool)> = said.map(|term| (term, false)).collect();
        todo.extend(gives.into_iter().flat_map(&mut asked));
        while let Some((term, by_type)) = todo.pop() {
            found.reads_more |= term.reads_state();
            for term in term.descendants() {
                todo.extend(term.types().into_iter().flat_map(&mut asked));
                let (of, body) = match term.form() {
                    Form::Atom(atom) => {
                        let (of, valued) = match atom {
                            Atom::Const(of) => (of.symbol(), Valued::Const(of)),
                            Atom::Value(of) => (of.symbol(), Valued::Line(of)),
                        };
                        let value = bodies.sound(valued).map(|value| value.root());
                        let mut terms = value.iter().flat_map(|value| value.descendants());
                        found.reads_more |= value.is_none()
                            || terms.any(|term| matches!(term.form(), Form::Undecided(_)));
                        (of, value)
                    }
                    Form::Call(..) => {
                        let by = term
                            .as_call()
                            .and_then(|call| call.callee.read_by(signed.sigs()));
                        let Some(by) = by else { continue };
                        let of = Sym::from(by);
                        if by_type
                            && signed.names().symbols().is_design(of)
                            && layer.is_left_open(of)
                        {
                            found.of.insert(of);
                        }
                        let body = by.callable().and_then(|by| bodies.sound(by));
                        (of, body.map(|body| body.root()))
                    }
                    _ => continue,
                };
                if read.insert((of, by_type)) {
                    todo.extend(body.map(|body| (body, by_type)));
                }
            }
        }
        found
    }
}

/// Whether the function `of`, which no body gives, states no more of what it gives than
/// the type of it, which itself says nothing more.
fn states_a_type_alone(layer: &Modelled, of: Sym) -> bool {
    let Some(of) = Callable::of(of) else {
        return false;
    };
    let is_plain = |ty| {
        let says = layer.signed().said_of(ty);
        says.among.is_empty() && says.refines.is_empty()
    };
    let is_type_alone = match layer.bodies().sound(of).map(|body| body.root().form()) {
        None => true,
        Some(Form::Undecided(Undecided::Among {
            of: Domain::Type(ty),
            holds: None,
        })) => is_plain(ty),
        Some(_) => false,
    };
    is_type_alone && layer.promised(ReadBy::from(of)).next().is_none()
}

/// What the line of `of` takes and gives, none where it did not read. A
/// definition's is the op's, at the types its provider states.
fn stated_types(layer: &Modelled, of: Callable) -> Option<(Vec<TyId>, Option<TyId>)> {
    let (sigs, types) = (layer.signed().sigs(), layer.signed().types());
    let sig = Callee::from(of).sig(sigs).ok()?;
    let (params, args) = match of {
        Callable::Answer(answer) => interface_at(layer, answer),
        Callable::Fn(_) | Callable::Method(_) => (Vec::new(), Vec::new()),
    };
    let at = |ty: TyId| types.filled(ty, &params, &args);
    let takes = sig.takes(sigs).into_iter().map(at).collect();
    Some((takes, sig.gives().map(at)))
}

/// Each such promise of `layer`.
fn promises_of_others(layer: &Modelled) -> Vec<PromiseOfOthers> {
    let bodies = layer.bodies();
    let symbols = layer.signed().names().symbols();
    let functions = (layer.every::<kind::Fn>()).map(|of| Callable::Fn(of.id()));
    let methods = (layer.every::<kind::Method>()).map(|of| Callable::Method(of.id()));
    let answers = (symbols.ids().filter_map(AnswerId::of)).map(Callable::Answer);
    let each = functions.chain(methods).chain(answers);
    let each = each.filter(|by| symbols.is_design(by.symbol()));
    let said = each.filter_map(|by| {
        let mut said: Vec<(Box<[LocalRef<'_>]>, TermRef<'_>)> = Vec::new();
        for (rule, _) in layer.promised(ReadBy::from(by)) {
            if let Some(contract) = bodies.sound(rule) {
                let terms = contract.when().into_iter().chain([contract.then()]);
                said.extend(terms.map(|term| (contract.params(), term)));
            }
        }
        if let Some(body) = bodies.sound(by)
            && undecided_limits(body.root()).is_some()
        {
            said.push((body.params(), body.root()));
        }
        // What a body gives is not told by the promise alone.
        let is_given = gives_value(bodies, by);
        let (takes, gives) = stated_types(layer, by)?;
        let terms = || said.iter().map(|(_, term)| *term);
        let mut of = layer.given_reads(terms(), false);
        let mut is_of_itself = of.remove(&by.symbol());
        let mut beside = ReadBeside::default();
        if !is_given {
            // It promises nothing of a call that takes what is not of the type it asks.
            let but = takes.iter().copied().collect();
            beside = ReadBeside::of(layer, terms(), gives, but);
            is_of_itself |= beside.of.remove(&by.symbol());
        }
        let binds = said.first().map_or(takes.len(), |(params, _)| params.len());
        let generic = symbols.under::<TypeParamId>(Generic::from(by));
        let calls = |(params, term): &(Box<[LocalRef<'_>]>, TermRef<'_>)| term.law_triggers(params);
        let found = (said.iter().flat_map(calls))
            .filter(|(head, _)| matches!(head, Head::Call(at) if of.contains(&at.symbol())));
        let used = match binds {
            _ if is_given || !generic.is_empty() => None,
            0 => Some(Used::Whole),
            _ => covers(found.collect(), binds).map(Used::At),
        };
        let each = said.iter().map(|(params, term)| (&params[..], *term));
        let mut reads = Reads::of(layer, each, &of, beside);
        reads.keep_fresh(layer, &BTreeSet::new());
        (is_of_itself || !reads.calls.is_empty()).then(|| PromiseOfOthers {
            by,
            reads,
            of: of.into_iter().collect(),
            is_of_itself,
            binds,
            is_read: !is_given && generic.is_empty(),
            used,
        })
    });
    said.collect()
}

/// One thing that is stated of functions no body gives.
#[derive(Clone, Copy, Debug)]
pub(super) enum Linked<'t> {
    /// A rule outside them.
    Law(&'t StatedLaw),
    /// What this one promises of its own calls and of others'.
    Promise(AtTypes<Callable>),
}

impl Linked<'_> {
    /// The rule or the function that states it.
    pub(super) fn symbol(self) -> Sym {
        match self {
            Linked::Law(law) => law.rule.symbol(),
            Linked::Promise(of) => of.of.symbol(),
        }
    }
}

/// How a provider's values are put in the one sort of every interface
/// value: of the provider's type `from`, as the interface type `to`. One
/// injection's values answer each op by one definition.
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
    Call(AtTypes<Callable>, Option<Moments>),
    /// A call of the definition's op on a value of the injection, at these moments of
    /// the step where what the op gives rests on a place.
    Through(AnswerId, Injection, Option<Moments>),
    /// A rule the design states of an op with no body.
    Rule(RuleId),
    /// What the function or the definition, which no body gives, promises of
    /// every call of it.
    Promised(AtTypes<Callable>),
    /// What calls of a function that no body gives give over any distance, which was shown
    /// of each step.
    Course(Course),
    /// What the type, which holds itself, says of each value of it.
    Typed(TyId),
}

impl Defined {
    /// The function or the definition whose body the law reads, none for
    /// a rule's, a promise's, a course's or a type's.
    pub(super) const fn callable(self) -> Option<Callable> {
        match self {
            Defined::Stated(of) => Some(Callable::Fn(of)),
            Defined::Call(of, _) => Some(of.of),
            Defined::Through(answer, ..) => Some(Callable::Answer(answer)),
            Defined::Rule(_) | Defined::Promised(_) | Defined::Course(_) | Defined::Typed(_) => {
                None
            }
        }
    }

    /// The symbol of what states the law, none for a course's or a type's.
    pub(super) fn symbol(self) -> Option<Sym> {
        match self {
            Defined::Stated(of) => Some(of.symbol()),
            Defined::Call(of, _) | Defined::Promised(of) => Some(of.of.symbol()),
            Defined::Through(answer, ..) => Some(answer.symbol()),
            Defined::Rule(rule) => Some(rule.symbol()),
            Defined::Course(_) | Defined::Typed(_) => None,
        }
    }

    /// The types that it is of what it says something of at.
    const fn types(self) -> Option<TyId> {
        match self {
            Defined::Call(of, _) | Defined::Promised(of) => of.types,
            Defined::Stated(_)
            | Defined::Through(..)
            | Defined::Rule(_)
            | Defined::Course(_)
            | Defined::Typed(_) => None,
        }
    }

    /// Whether it says what a function or a test of a type gives, which a call or a
    /// test of it reads.
    pub(super) const fn is_body(self) -> bool {
        match self {
            Defined::Stated(_) | Defined::Rule(_) | Defined::Promised(_) | Defined::Course(_) => {
                false
            }
            Defined::Call(..) | Defined::Through(..) | Defined::Typed(_) => true,
        }
    }
}

/// What a model's laws are, read once.
#[derive(Debug)]
pub(crate) struct LawTable {
    /// The laws a goal's terms match.
    matched: Vec<Law>,
    /// The laws the design states as rules of ops with no body.
    stated: Vec<StatedLaw>,
    /// What callables no body gives promise of others no body gives.
    promises: Vec<PromiseOfOthers>,
    /// The laws of no parameters over a step, such as that time advances,
    /// which every step holds.
    steps: Vec<FnId>,
    /// Each function or definition with a body that reaches itself through
    /// calls: its calls are read by its body as a law of them.
    recursive: Vec<Callable>,
    /// Each of `recursive` that its own body does not come back to: a rule under it
    /// speaks of its other calls.
    called_again: Vec<Callable>,
    /// Each callable whose body leads to one that comes back to itself: reading the
    /// bodies does not end at what it gives.
    unending: BTreeSet<Callable>,
    /// Each function, inherent op, definition and op of an interface whose value rests on a place.
    reading: BTreeSet<ReadBy>,
    /// Each callable whose value rests on what its type parameters stand for,
    /// and not on its arguments alone.
    typed: BTreeSet<Callable>,
    /// Each of `typed` that comes back to itself at types that grow without end.
    growing: BTreeSet<Callable>,
    /// Each function and op of a type whose value rests on the design's declarations alone.
    declarative: BTreeSet<Callable>,
    /// Each callable of the layer the world gives a value of: `via observed`.
    observed: Vec<Callable>,
    /// Each op of an interface that a provider of the design defines.
    provided: BTreeSet<OpId>,
    /// Each function and op a rule outside it states something of.
    stated_outside: BTreeSet<Sym>,
}

impl LawTable {
    /// The laws of `layer` and of std under it.
    pub(super) fn of(layer: &Modelled) -> LawTable {
        let observed: Vec<Callable> = layer.observed_callables().collect();
        let bodies = layer.bodies();
        let mut laws = Vec::new();
        let mut steps = Vec::new();
        for &of in layer.law_marked_fns() {
            let owner = of.symbol();
            let Some(callable) = bodies.sound(of) else {
                continue;
            };
            let locals = callable.params();
            // A law over a step, which no term of a goal matches, holds of every step.
            let stepped = !callable.root().reads_one_state();
            if locals.is_empty() && stepped {
                steps.push(of);
                continue;
            }
            // A law with no trigger, such as one over states, holds no
            // term a goal could match.
            let Some(covers) = covers(callable.root().law_triggers(&locals), locals.len()) else {
                continue;
            };
            let design = layer.signed().names().symbols().is_design(owner);
            laws.push(Law {
                of,
                design,
                rests_on_a_promise: design && layer.handle::<kind::Fn>(of).rests_on_a_promise(),
                covers,
            });
        }
        let promises = promises_of_others(layer);
        let mut stated = stated(layer);
        // Nothing else says anything of what the rule says something of.
        let is_free = |of: Sym| {
            let laws = stated.iter().filter(|law| law.of.contains(&of));
            let mut others = promises.iter();
            laws.count() == 1
                && !others.any(|promise| promise.of.contains(&of) || promise.by.symbol() == of)
                && states_a_type_alone(layer, of)
        };
        let free = stated.iter().flat_map(|law| law.of.iter().copied());
        let free: BTreeSet<Sym> = free.filter(|of| is_free(*of)).collect();
        for law in &mut stated {
            law.reads.keep_fresh(layer, &free);
        }
        let through = read_through(layer);
        let back = coming_back(layer, &through);
        let recursive = recursive(layer, &back);
        let called_again = (recursive.iter().copied())
            .filter(|of| !back.contains(of))
            .collect();
        let reading = layer.resting_on_a_place().clone();
        let declarative = declarative(layer, &reading, &observed);
        let typed = typed(layer);
        LawTable {
            matched: laws,
            stated,
            promises,
            steps,
            recursive,
            called_again,
            unending: unending(layer, &through, &back),
            reading,
            growing: growing(layer, &typed),
            typed,
            declarative,
            observed,
            provided: provided(layer),
            stated_outside: layer.stated_outside(),
        }
    }

    /// Whether `of`'s value at given arguments rests on the design's
    /// declarations alone, so one call at those arguments is every call's
    /// value, in every goal.
    pub(super) fn declarative(&self, of: Callable) -> bool {
        self.declarative.contains(&of)
    }

    /// Whether `of`'s value rests on a place, so two calls at one moment and
    /// arguments are one value and calls at two moments need not be.
    pub(super) fn reads_state(&self, of: impl Into<ReadBy>) -> bool {
        self.reading.contains(&of.into())
    }

    /// Whether the value of `of` rests on what its type parameters stand
    /// for, so calls of it at the same arguments may differ.
    pub(super) fn reads_its_types(&self, of: Callable) -> bool {
        self.typed.contains(&of)
    }

    /// Whether `of` is read by its contracts rather than a body: an op, a
    /// definition with no body, a `via observed` callable, a given-arguments
    /// function, or one with a promised contract.
    pub(super) fn read_by_contract(&self, model: &Modelled, of: ReadBy) -> bool {
        of.fn_id().is_none_or(|of| {
            let given = model.vocab().given_fn(of);
            model.bodies().defines(of)
                || given
                    .is_some_and(|given| matches!(given, fair_sema::std_items::GivenFn::Arguments))
                || self.observed.contains(&Callable::Fn(of))
                || (model.promised(ReadBy::Fn(of))).any(|(_, kept)| kept.is_contract())
        })
    }

    /// Whether a goal of the design has to show what `of` promises of the value it
    /// gives: by its own body, or by each provider's definition of the op.
    pub(super) fn owes(&self, model: &Modelled, of: ReadBy) -> bool {
        match (of, of.callable()) {
            (ReadBy::Op(op), _) => self.provided.contains(&op),
            (_, Some(Callable::Answer(_))) => true,
            (_, Some(of)) => {
                let names = model.signed().names();
                let is_asked = names.symbols().is_design(of.symbol()) || !names.is_design();
                is_asked && gives_value(model.bodies(), of)
            }
            (_, None) => false,
        }
    }

    /// Whether the body of `of` leads to one that comes back to itself.
    pub(super) fn is_unending(&self, of: Callable) -> bool {
        self.unending.contains(&of)
    }

    /// Whether the goals of the body of `of` say of what type each call of it gives: a function
    /// or an op with a body, whose value turns on nothing but what it takes.
    pub(super) fn typed_by_body(&self, of: Callable) -> bool {
        !matches!(of, Callable::Answer(_)) && !self.reads_state(of) && !self.observed(of)
    }

    /// Whether `of` reaches itself through calls, so its calls are read by
    /// the law of its body.
    pub(super) fn recursive(&self, of: Callable) -> bool {
        self.recursive.contains(&of)
    }

    /// Whether the calls of `of` are read by the law of its body for a rule under it
    /// alone, so its body can be read in place where no such rule is given.
    pub(super) fn called_again(&self, of: Callable) -> bool {
        self.called_again.contains(&of)
    }

    /// The functions and ops the design's rule `rule` states something of.
    pub(super) fn stated_of(&self, rule: RuleId) -> &[Sym] {
        let own = self.stated.iter().find(|law| law.rule == rule);
        own.map_or(&[], |law| &law.of)
    }

    /// The rules of the design that state something of one of `of`.
    pub(super) fn stating<'l>(&'l self, of: &'l [Sym]) -> impl Iterator<Item = RuleId> + 'l {
        let stating = self.stated.iter();
        let stating = stating.filter(|law| law.of.iter().any(|one| of.contains(one)));
        stating.map(|law| law.rule)
    }

    /// All that is stated of the functions and ops `of`, and of those it says
    /// something of in turn, but for the rule `but`. What says something of
    /// fewer calls is first, so what it rules out is not tried in the rest.
    /// None where a part of it is of no form that is read at values.
    pub(super) fn linked(
        &self,
        of: &[Sym],
        beside: Beside<'_>,
        symbols: &Symbols,
    ) -> Option<Vec<Linked<'_>>> {
        let (laws, promises) = self.bound(of, beside, symbols);
        if promises.iter().any(|promise| !promise.is_read) {
            return None;
        }
        let laws = laws.into_iter().map(|law| (law.of.len(), Linked::Law(law)));
        let promises = promises.into_iter().map(|promise| {
            let by = Linked::Promise(AtTypes::any(promise.by));
            (promise.of.len() + 1, by)
        });
        let mut linked: Vec<_> = laws.chain(promises).collect();
        linked.sort_by_key(|(many, _)| *many);
        Some(linked.into_iter().map(|(_, one)| one).collect())
    }

    /// The laws and the promises that say something of the functions and ops `of`, and of
    /// those they say something of in turn, but for what `beside` leaves out.
    fn bound(
        &self,
        of: &[Sym],
        beside: Beside<'_>,
        symbols: &Symbols,
    ) -> (Vec<&StatedLaw>, Vec<&PromiseOfOthers>) {
        let mut of: BTreeSet<Sym> = of.iter().copied().collect();
        loop {
            let known = of.len();
            // One that can always be given a value rules nothing out of what it reads.
            let is_free = |by: Sym, of: &BTreeSet<Sym>| {
                beside.unsaid.contains(&by) || !of.contains(&by) && (beside.is_apart)(by)
            };
            let laws = self.stated.iter().filter(|law| {
                Some(law.rule) != beside.but
                    && beside.asker.sees(symbols, law.rule.symbol())
                    && law.reads.named().any(|one| of.contains(&one))
            });
            let laws: Vec<_> = laws
                .filter(|law| !law.under.is_some_and(|under| is_free(under, &of)))
                .collect();
            let promises = self.promises.iter().filter(|promise| {
                let by = promise.by.symbol();
                let is_of_one = promise.reads.named().any(|one| of.contains(&one));
                beside.asker.sees(symbols, by)
                    && (of.contains(&by) || is_of_one)
                    && !is_free(by, &of)
            });
            let promises: Vec<_> = promises.collect();
            for law in &laws {
                of.extend(law.reads.named());
            }
            for promise in &promises {
                of.extend(promise.reads.named());
                of.insert(promise.by.symbol());
            }
            if of.len() == known {
                return (laws, promises);
            }
        }
    }

    /// A function that promises something of `of`, or of what is linked to those, that none
    /// of them reads or that reads its own calls, and of which `told` does not say whether
    /// it is apart: where it is, `beside` leaves out what it promises.
    pub(super) fn waits_on(
        &self,
        of: &[Sym],
        beside: Beside<'_>,
        told: &Told,
        symbols: &Symbols,
    ) -> Option<Callable> {
        let mut read: BTreeSet<Sym> = of.iter().copied().collect();
        let mut todo = of.to_vec();
        while let Some(one) = todo.pop() {
            let promised = self
                .promises
                .iter()
                .filter(|by| by.by.symbol() == one && beside.asker.sees(symbols, by.by.symbol()));
            let stated = (self.stated.iter()).filter(|law| {
                beside.asker.sees(symbols, law.rule.symbol())
                    && law.reads.named().any(|of| of == one)
            });
            let next = (promised.map(|by| &by.reads)).chain(stated.map(|law| &law.reads));
            todo.extend(
                next.flat_map(Reads::named)
                    .filter(|next| read.insert(*next)),
            );
        }
        let (_, promises) = self.bound(of, beside, symbols);
        let asks = |promise: &&&PromiseOfOthers| {
            let by = promise.by.symbol();
            (!read.contains(&by) || promise.is_of_itself) && !told.has(by)
        };
        promises.iter().find(asks).map(|promise| promise.by)
    }

    /// Each function that promises something of its own calls, among those linked to `of`.
    pub(super) fn of_themselves(
        &self,
        of: &[Sym],
        asker: Asker,
        symbols: &Symbols,
    ) -> impl Iterator<Item = Callable> {
        let (_, promises) = self.bound(of, Beside::rule(None, asker), symbols);
        let of_themselves = promises.into_iter().filter(|promise| promise.is_of_itself);
        of_themselves.map(|promise| promise.by)
    }

    /// Whether anything is stated of `of`, but for what `beside` leaves out and what each
    /// promises of its call alone.
    pub(super) fn are_stated(&self, of: &[Sym], beside: Beside<'_>, symbols: &Symbols) -> bool {
        let (laws, promises) = self.bound(of, beside, symbols);
        !laws.is_empty() || !promises.is_empty()
    }

    /// The values at which `linked` says something of one of `calls`: none where it says
    /// it in a form that does not tell those, or at `most` or more. A function that reads
    /// its own calls, as `apart` knows it, says nothing more of them at another call only
    /// where that can be given a value whatever they give.
    pub(super) fn values_read(
        &self,
        linked: Linked<'_>,
        calls: &[CallGiven],
        apart: &dyn Fn(Sym) -> Option<Apart>,
        most: usize,
    ) -> Option<Vec<Vec<EvalValue>>> {
        let each = match linked {
            Linked::Law(law) => law.reads.values_at(law.binds, calls)?,
            Linked::Promise(AtTypes { of: by, .. }) => {
                let own = calls.iter().filter(|(of, _)| of.of.callable() == Some(by));
                let mut each: Vec<_> = own.map(|(_, args)| args.to_vec()).collect();
                if let Some(of) = self.promises.iter().find(|promise| promise.by == by) {
                    let is_told = !of.is_of_itself || apart(by.symbol()) == Some(Apart::EachCall);
                    if !each.is_empty() && !is_told {
                        return None;
                    }
                    each.extend(of.reads.values_at(of.binds, calls)?);
                }
                each
            }
        };
        (each.len() < most).then_some(each)
    }

    /// Whether the rules `given` at a call of `of`, each of which says
    /// something of that call alone, are all that is stated of what it gives.
    fn states_no_more(&self, of: ReadBy, given: &[RuleId]) -> bool {
        let of = Sym::from(of);
        (self.stated.iter().filter(|law| law.of.contains(&of))).all(|law| given.contains(&law.rule))
            && self.promising(of).next().is_none()
    }

    /// Whether some rule outside `of`, or what no body gives by a promise of
    /// its own, states something of what it gives.
    pub(super) fn states(&self, of: ReadBy) -> bool {
        let of = Sym::from(of);
        self.stated_outside.contains(&of) || self.promising(of).next().is_some()
    }

    /// Each other function or definition no body gives that promises something of `of`.
    pub(super) fn promising(&self, of: Sym) -> impl Iterator<Item = Callable> {
        let promises = self.promises.iter().filter(move |one| one.of.contains(&of));
        promises.map(|one| one.by)
    }

    /// Whether the contract of `of` leaves what it reads free: some value of it
    /// always meets the contract, and nothing else says anything of it but the
    /// contracts of others that are so too, and rules that bodies and contracts
    /// show. So whatever the rest gives, `of` can be given a value. `asks`
    /// answers of a function whether some value always meets its contract, and
    /// of a rule whether it is shown. `found` holds what is known.
    pub(super) fn apart(
        &self,
        of: Callable,
        found: &mut BTreeMap<Sym, Apart>,
        asks: &mut dyn FnMut(Sym) -> bool,
    ) -> bool {
        let own = of.symbol();
        if let Some(known) = found.get(&own) {
            return *known == Apart::Yes;
        }
        // One that is asked again while it is asked reads itself through others.
        found.insert(own, Apart::No);
        // A value of each call that meets it may still conflict with that of another call.
        if (self.promises.iter()).any(|one| one.by == of && one.is_of_itself) {
            if asks(own) {
                found.insert(own, Apart::EachCall);
            }
            return false;
        }
        let reads_own = |reads: &Reads| reads.named().any(|one| one == own);
        let promises = (self.promises.iter()).filter(|one| reads_own(&one.reads));
        let is_apart = promises
            .map(|one| one.by)
            .all(|by| self.apart(by, found, asks))
            && (self.stated.iter())
                .filter(|law| law.under != Some(own) && reads_own(&law.reads))
                .all(|law| {
                    let under = law.under.and_then(Callable::of);
                    under.is_some_and(|under| self.apart(under, found, asks))
                        || asks(law.rule.symbol())
                })
            && asks(own);
        if is_apart {
            found.insert(own, Apart::Yes);
        }
        is_apart
    }

    /// Each function whose promise turns on what `of` gives while that of `of` turns on what
    /// it gives, `of` among them: none where its promise turns on no call of its own. A
    /// value of each may then meet its own promise while no values meet them together.
    pub(super) fn round_of(&self, of: Callable) -> Vec<Callable> {
        let turns_on = |of: Sym| {
            let mut met = BTreeSet::new();
            let mut todo = vec![of];
            while let Some(one) = todo.pop() {
                for promise in self.promises.iter().filter(|by| by.by.symbol() == one) {
                    let own = promise.is_of_itself.then_some(one);
                    let next = promise.reads.named().chain(own);
                    todo.extend(next.filter(|next| met.insert(*next)));
                }
            }
            met
        };
        let own = of.symbol();
        let mut round = turns_on(own);
        if !round.contains(&own) {
            return Vec::new();
        }
        round.retain(|one| turns_on(*one).contains(&own));
        round.into_iter().filter_map(Callable::of).collect()
    }

    /// Whether `of` is marked `via observed`.
    pub(super) fn observed(&self, of: Callable) -> bool {
        self.observed.contains(&of)
    }

    /// Whether something stated of one of `applied` reads two calls of one function.
    pub(super) fn ties(&self, applied: &HashSet<Sym>) -> bool {
        let reads_two = |reads: &Reads| {
            let mut seen = BTreeSet::new();
            reads.named().any(|of| !seen.insert(of))
        };
        let laws = self.stated.iter().filter(|law| reads_two(&law.reads));
        let mut of = laws.flat_map(|law| law.of.iter());
        let mut promises = self.promises.iter();
        of.any(|of| applied.contains(of))
            || promises.any(|by| {
                applied.contains(&by.by.symbol()) && (by.is_of_itself || reads_two(&by.reads))
            })
    }

    /// The laws every step holds.
    pub(super) fn steps(&self) -> &[FnId] {
        &self.steps
    }

    /// Whether some law a goal is given, of the design's own only one it assumes
    /// where `std_alone`, has a trigger of `head`.
    pub(super) fn wants(&self, head: Head, std_alone: bool) -> bool {
        let stated = self.stated.iter();
        let covers =
            (self.given(std_alone).map(|law| &*law.covers)).chain(stated.map(StatedLaw::covers));
        covers
            .flat_map(|covers| covers.iter())
            .any(|cover| cover.iter().any(|one| one.head == head))
    }

    /// Every law a goal is given: std's alone where `std_alone`.
    pub(super) fn given(&self, std_alone: bool) -> impl Iterator<Item = &Law> {
        (self.matched.iter()).filter(move |law| !(std_alone && law.design))
    }
}

impl<'m, W: super::theory::World<'m>> super::session::Session<'m, W> {
    /// Gives the domain each law the goal may rest on, once and at every
    /// sort of its type parameters: each recursive function's or
    /// definition's body a call read asked for, then each law std or the
    /// design states that some cover of triggers the goal, or a law given,
    /// met, with the bodies those asked for. A law that has no meaning is a
    /// doubt only where the goal itself met each head of one of its covers.
    pub(super) fn laws_given(&mut self, w: &mut W) {
        let Some(std_only) = self.std_only() else {
            return;
        };
        self.laws_defined(w);
        while self.met_laws_given(std_only, w) {
            self.laws_defined(w);
        }
        if let Some(trusted) = self.trusted {
            self.stated_laws_given(trusted, w);
        }
    }

    /// Gives the domain each law not given yet that some cover of triggers is met of, and
    /// whether one was given, which may meet those of another.
    fn met_laws_given(&mut self, std_only: bool, w: &mut W) -> bool {
        let mut any = false;
        for law in self.within.laws().given(std_only) {
            let defined = Defined::Stated(law.of);
            let is_read = law.covers.is_empty()
                || (law.covers.iter())
                    .any(|cover| (cover.iter()).all(|one| self.is_formed(one.head)));
            let is_taken = self.takes_law(law.rests_on_a_promise);
            if !is_read || !is_taken || self.memo.laws.contains(&defined) {
                continue;
            }
            let met = law.covers.iter().any(|cover| {
                cover.iter().all(|trigger| {
                    self.layers()
                        .any(|layer| layer.seen.iter().any(|one| one.head == trigger.head))
                })
            });
            self.law_given(defined, Some(&law.covers), met, w);
            any |= self.memo.laws.contains(&defined);
        }
        any
    }

    /// Whether the domain has a term of the form `head`: one the goal or a law given met, or
    /// the union it makes of the members of a joined list, the one such form it makes itself.
    fn is_formed(&self, head: Head) -> bool {
        let met = |head| self.memo.met.contains(&head);
        let is_union = head == Head::Set(SetMade::Union);
        met(head) || is_union && met(Head::Concat) && met(Head::Computed(Op::SetOf))
    }

    /// Gives the domain each law of std a goal may be given.
    pub(super) fn std_laws_given(&mut self, w: &mut W) {
        for law in self.within.laws().given(true) {
            self.law_given(Defined::Stated(law.of), Some(&law.covers), true, w);
        }
        self.laws_defined(w);
    }

    /// Gives the domain each law the design states of a function or an op
    /// the goal applies, and each it states of what those laws apply in
    /// turn. One the goal cannot be given is a doubt: what the domain finds
    /// without it may be what the design rules out.
    fn stated_laws_given(&mut self, trusted: Trusted, w: &mut W) {
        let within = self.within;
        // What is stated of a function is no reason for an answer stated of it.
        let answered = self.answers_asked();
        let unsaid = self.unsaid.clone();
        let who = self.asker;
        let symbols = self.model.signed().names().symbols();
        let asked = |law: &&StatedLaw| {
            let is_of_it = law.of.iter().any(|of| answered.contains(of));
            let is_unsaid = law.under.is_some_and(|under| unsaid.contains(&under));
            trusted != Trusted::Besides(law.rule)
                && who.sees(symbols, law.rule.symbol())
                && !is_of_it
                && !is_unsaid
        };
        let is_silent =
            |by: Sym| answered.contains(&by) || unsaid.contains(&by) || !who.sees(symbols, by);
        if let Some(case) = self.case.clone() {
            if trusted != Trusted::Shown {
                self.stated_laws_at(&case, trusted, w);
            }
            return;
        }
        loop {
            let mut any = false;
            for law in within.laws().stated.iter().filter(asked) {
                if trusted.gives_stated(law)
                    && self.takes_law(law.rests_on_a_promise)
                    && !self.shown.contains(&law.rule)
                    && !self.memo.laws.contains(&Defined::Rule(law.rule))
                    && self.applies(&law.of)
                    && (w.reads_by_law() || self.meets_one(law))
                {
                    any |= self.stated_given(law, w);
                }
            }
            let promises = within.laws().promises.iter();
            for promise in promises.filter(|one| !is_silent(one.by.symbol())) {
                let gives =
                    w.reads_by_law() || matches!(trusted, Trusted::Promises | Trusted::Besides(_));
                let by = AtTypes::any(promise.by);
                let defined = Defined::Promised(by);
                if gives && self.applies(&promise.of) && !self.memo.laws.contains(&defined) {
                    any |= if w.reads_by_law() {
                        self.ask_law(defined);
                        true
                    } else {
                        promise.used.is_some() && self.promise_given_at_calls(by, w)
                    };
                }
            }
            for course in self.courses.clone() {
                let defined = Defined::Course(course);
                if self.applies(&[course.of().symbol()]) && !self.memo.laws.contains(&defined) {
                    self.ask_law(defined);
                    any = true;
                }
            }
            if !any {
                break;
            }
            self.laws_defined(w);
        }
        // Whether a stated law follows from what bodies show is asked without the rest.
        if trusted == Trusted::Shown {
            return;
        }
        // What is said of a function found apart, which the goal does not read, rules nothing out.
        let (told, applied) = (&self.told, &self.memo.applied);
        let is_free = |of: Sym| told.is_apart(of) && !applied.contains(&of);
        let laws = within.laws().stated.iter().filter(asked);
        let laws = laws.filter(|law| !law.under.is_some_and(is_free));
        let laws: Vec<_> = laws.collect();
        let promises = within.laws().promises.iter();
        let promises = promises.filter(|promise| {
            let by = promise.by.symbol();
            !is_free(by) && !is_silent(by)
        });
        let promises: Vec<_> = promises.collect();
        for law in laws {
            let defined = Defined::Rule(law.rule);
            let is_shown = self.shown.contains(&law.rule);
            if !is_shown && !self.memo.laws.contains(&defined) && self.applies(&law.of) {
                let given = Given::new(GivenOf::Law(defined), None, self.model);
                self.assume(Err(Why::Unused(law.rule)), given, w);
            }
        }
        for promise in promises {
            let defined = Defined::Promised(AtTypes::any(promise.by));
            let given = self.memo.laws.contains(&defined) && promise.used.is_some();
            if !given && self.applies(&promise.of) {
                let given = Given::new(GivenOf::Law(defined), None, self.model);
                self.assume(Err(Why::LeftOut(promise.by)), given, w);
            }
        }
    }

    /// Gives the domain what `of`, which no body gives, promises of its calls,
    /// once: at each, and at those of the others it promises something of.
    /// Whether it is given.
    fn promise_given_at_calls(&mut self, at_types: AtTypes<Callable>, w: &mut W) -> bool {
        let (defined, of) = (Defined::Promised(at_types), at_types.of);
        if self.memo.laws.contains(&defined) {
            return true;
        }
        let symbols = self.model.signed().names().symbols();
        let (Some(call), Some(at)) = (self.promised_call(of), symbols.node(of.symbol())) else {
            return false;
        };
        let own = Trigger {
            head: Head::Call(of),
            params: (0..call.takes.len()).collect(),
        };
        let mut promises = self.within.laws().promises.iter();
        let of_others = promises.find(|one| one.by == of);
        let mut covers: Vec<Box<[Trigger]>> = Vec::new();
        if let Some(Used::At(others)) = of_others.and_then(|one| one.used.as_ref()) {
            covers.extend(others.iter().cloned());
        }
        if !call.takes.is_empty() {
            covers.push([own].into());
        }
        let mut head = self.head().under(Opens::Law);
        head.gives = Some(ReadBy::from(of));
        head.types = self.types_at(at_types);
        let sorts = self.framed(head.clone(), Vec::new(), |s| {
            (call.takes.iter())
                .map(|ty| s.sort_of(*ty, w))
                .collect::<Result<Vec<_>, Why>>()
        });
        let Ok(sorts) = sorts else {
            return false;
        };
        self.memo.laws.insert(defined);
        let given = Given::new(GivenOf::Law(defined), None, self.model);
        let failed = Cell::new(false);
        let mut quantified = |w: &mut W, vars: &[W::Value]| -> LawRead<'m, W> {
            let frame = (head.clone(), Vec::new());
            let read = self.within(frame, Keeps::Reads, at, w, |s, w| {
                let args = (vars.iter().zip(&call.takes))
                    .map(|(var, ty)| Meant::answer(var.clone(), *ty, w))
                    .collect::<Result<Vec<_>, Why>>()?;
                let (typed, holds) = s.where_stated((vars, &call.takes), &[], at, w, |s, w| {
                    s.promised_at(&call, &args, at, w)
                })?;
                let mut triggers = Vec::with_capacity(covers.len());
                for cover in &covers {
                    let mut met = Vec::with_capacity(cover.len());
                    for trigger in cover {
                        met.push(s.call_of_trigger(trigger, vars, at, w)?);
                    }
                    triggers.push(met);
                }
                Ok((w.implies(typed, holds), triggers))
            });
            read.unwrap_or_else(|_: Why| {
                failed.set(true);
                (w.truth_of(true), Vec::new())
            })
        };
        let given = w.law(&[], &sorts, &mut quantified, false, given) && !failed.get();
        if !given {
            self.memo.laws.remove(&defined);
        }
        given
    }

    /// The call `trigger` matches, at the values `vars` of a law's variables.
    fn call_of_trigger(
        &mut self,
        trigger: &Trigger,
        vars: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let unread = || Why::Fault(fair_value::CheckerFault::MalformedTerm);
        let Head::Call(of) = trigger.head else {
            return Err(unread());
        };
        let call = self.promised_call(of).ok_or_else(unread)?;
        let args = trigger.params.iter().filter_map(|at| vars.get(*at));
        let args: Vec<W::Value> = args.cloned().collect();
        let applied = self.applied_at(&call, &args, at, w)?;
        self.value(applied, w)
    }

    /// Gives the domain the laws the design states of what `case` gives a
    /// call of, at the calls made there. They rule values out, and may not
    /// rule out each they could, so what rests on such a value is none of the
    /// design's. One that reads a call not made says nothing.
    fn stated_laws_at(&mut self, case: &Case<'m>, trusted: Trusted, w: &mut W) {
        /// The most ways the calls made give one law at.
        const MOST: usize = 128;
        let calls = case.calls_given();
        case.makes_calls(false);
        // The rules given at each call that say something of it alone.
        let mut alone: Vec<Vec<RuleId>> = vec![Vec::new(); calls.len()];
        let asker = self.asker;
        let symbols = self.model.signed().names().symbols();
        for law in (self.within.laws().stated.iter())
            .filter(|law| trusted.gives_stated(law) && asker.sees(symbols, law.rule.symbol()))
        {
            let of_it = |(of, _): &CallGiven| law.of.contains(&of.of.symbol());
            if !calls.iter().any(of_it) {
                continue;
            }
            let mut each = Vec::new();
            if law.of_one_call {
                for (call, given) in calls.iter().zip(&mut alone).filter(|(call, _)| of_it(call)) {
                    for values in law.values_at(std::slice::from_ref(call), 1) {
                        given.push(law.rule);
                        each.push(values);
                    }
                }
            } else {
                each = law.values_at(&calls, MOST);
            }
            for values in each {
                case.step(1);
                let holds = self.stated_at_values(law, &values, w);
                let from = Given::new(GivenOf::Law(Defined::Rule(law.rule)), None, self.model);
                self.assume(holds, from, w);
            }
        }
        for ((of, args), given) in calls.into_iter().zip(&alone) {
            if self.within.laws().states_no_more(of.of, given) {
                case.stated(of, args.into());
            }
        }
        case.makes_calls(true);
    }

    /// The type of each value `linked` is read at.
    pub(super) fn types_of(&self, linked: Linked<'_>) -> Option<Vec<TyId>> {
        let law = match linked {
            Linked::Law(law) => law,
            Linked::Promise(of) => {
                let takes = self.promised_call(of.of)?.takes.into_iter();
                return Some(takes.map(|ty| self.filled_at(ty, of)).collect());
            }
        };
        let contract = self.model.handle::<kind::Rule>(law.rule).given_law()?;
        let plan = super::forms::law_plan_of(contract, law.binds);
        Some(
            plan.vars
                .iter()
                .map(|(_, ty, _)| self.resolved(*ty))
                .collect(),
        )
    }

    /// What `linked` says at `values`, where a case gives each call no body
    /// gives its result.
    pub(super) fn said_at(
        &mut self,
        linked: Linked<'_>,
        values: &[EvalValue],
        w: &mut W,
    ) -> Truthful<'m, W> {
        let of = match linked {
            Linked::Law(law) => return self.stated_at_values(law, values, w),
            Linked::Promise(of) => of,
        };
        let unread = || Why::Fault(fair_value::CheckerFault::MalformedTerm);
        let call = self.promised_call(of.of).ok_or_else(unread)?;
        let at = (self.model.signed().names().symbols().node(of.of.symbol())).ok_or_else(unread)?;
        let gives = self.filled_at(call.gives, of);
        let gave = (self.case.as_ref())
            .and_then(|case| case.called(of.map(ReadBy::from), values.to_vec(), gives));
        let known = |value: EvalValue, ty| Meant::known(Interim::from(value), ty);
        let applied = known(
            gave.ok_or(Why::from(fair_value::NoValue::Undecided(at)))?,
            gives,
        );
        let args: Vec<_> = (values.iter().zip(&call.takes))
            .map(|(value, ty)| known(value.clone(), self.filled_at(*ty, of)))
            .collect();
        let mut head = self.head().under(Opens::Law);
        head.types = self.types_at(of);
        self.within((head, Vec::new()), Keeps::Reads, at, w, |s, w| {
            s.promised_of(&call, &args, &applied, at, w)
        })
    }

    /// What `law` says where its variables have `values`.
    pub(super) fn stated_at_values(
        &mut self,
        law: &StatedLaw,
        values: &[EvalValue],
        w: &mut W,
    ) -> Truthful<'m, W> {
        let rule = self.model.handle::<kind::Rule>(law.rule);
        let Some(contract) = rule.given_law() else {
            return Err(Why::Unused(law.rule));
        };
        let plan = super::forms::law_plan_of(contract, law.binds);
        let at = plan.body.at();
        let mut bound: BoundLocals<'m, W> = Vec::with_capacity(values.len());
        let mut vars = Vec::with_capacity(values.len());
        let mut tys = Vec::with_capacity(values.len());
        for ((local, ty, _), value) in plan.vars.iter().zip(values) {
            let meant = Meant::known(Interim::from(value.clone()), self.resolved(*ty));
            vars.push(self.value(meant.clone(), w)?);
            tys.push(*ty);
            bound.push((*local, LocalBound::Value(meant)));
        }
        let head = self.head().under(Opens::Law);
        self.within((head, bound), Keeps::Reads, at, w, |s, w| {
            let (premise, body) = s.where_stated((&vars, &tys), &plan.guards, at, w, |s, w| {
                s.stated_body_truth(rule.is_assumed(), plan.body, w)
            })?;
            Ok(w.implies(premise, body))
        })
    }

    /// Evaluates the body of a stated law, dropping any conjunct of a plain
    /// rule that reads an observed function and no unbuilt open function.
    fn stated_body_truth(
        &mut self,
        is_assumed: bool,
        body: TermRef<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        if !is_assumed {
            let conjuncts = body.conjuncts();
            if conjuncts.len() > 1 {
                let model = self.model;
                let kept: Vec<_> = conjuncts
                    .into_iter()
                    .filter(|&c| model.calls_unbuilt_open([c]) || !model.reads_observed([c]))
                    .collect();
                let mut all = Vec::with_capacity(kept.len());
                for c in kept {
                    all.push(self.truth_term(c, w)?);
                }
                return Ok(super::truths::all(all, w));
            }
        }
        self.truth_term(body, w)
    }

    /// What `read` gives of what is stated of `vars`, where each is of its type of `tys` and
    /// each of `guards` holds, and that this is so. What is stated of a call made there is
    /// given where that holds which shows that its arguments are of their types.
    pub(super) fn where_stated<T>(
        &mut self,
        (vars, tys): (&[W::Value], &[TyId]),
        guards: &[TermRef<'m>],
        at: NodeRef,
        w: &mut W,
        read: impl FnOnce(&mut Self, &mut W) -> Result<T, Why>,
    ) -> Result<(W::Truth, T), Why> {
        let typed = self.each_of_its_type(vars, tys, at, w)?;
        let mut head = self.head().clone();
        head.rests.reach.push(self.reaches);
        head.entered = self.reaches + 1;
        self.reached_by(Reach::Opening(typed.clone()), w, |s, w| {
            s.reheaded(head, |s| {
                let mut premise = typed;
                for guard in guards {
                    let there = Reach::Opening(premise.clone());
                    let holds = s.reached_by(there, w, |s, w| s.truth_term(*guard, w))?;
                    premise = super::truths::all(vec![premise, holds], w);
                }
                let read = s.reached_by(Reach::Opening(premise.clone()), w, read)?;
                Ok((premise, read))
            })
        })
    }

    /// Whether the goal, or a law it is given, applies one of the functions
    /// and ops `of`, which a law states something of.
    fn applies(&self, of: &[Sym]) -> bool {
        of.iter().any(|of| self.memo.applied.contains(of))
    }

    /// Whether the goal, or a law it is given, met each call of one of the
    /// sets `law` is given at.
    fn meets_one(&self, law: &StatedLaw) -> bool {
        match &law.used {
            None => false,
            Some(Used::Whole) => true,
            Some(Used::At(covers)) => (covers.iter())
                .any(|cover| (cover.iter()).all(|trigger| self.memo.met.contains(&trigger.head))),
        }
    }
}

/// What a law's body gives: its truth, and for each cover of triggers the
/// terms it matched.
pub(super) type LawRead<'m, W> = (<W as Theory<'m>>::Truth, Vec<Vec<<W as Theory<'m>>::Value>>);

/// What a call of a function or a definition takes and gives, in order, as
/// its own line states the types.
pub(super) struct PromisedCall {
    pub(super) of: Callable,
    pub(super) takes: Vec<TyId>,
    pub(super) gives: TyId,
    /// Whether its value is the domain's own operation, where the language computes it.
    computed: bool,
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Gives the domain what `of`, which no body gives, promises of every call of it, of the
    /// value the language computes where it computes `of`.
    pub fn give_promise(&mut self, of: Callable, w: &mut W) {
        self.promise_given(AtTypes::any(of), self.computed_call(of), w);
        self.laws_defined(w);
    }

    /// Gives the law of each recursive function a term read, and of each
    /// such function a law read asks for in turn.
    fn laws_defined(&mut self, w: &mut W) {
        let mut next = 0;
        while let Some(defined) = self.memo.defines.get(next).copied() {
            next += 1;
            match defined {
                // Each law of it would ask for one at the next type, without end.
                Defined::Call(of, _) | Defined::Promised(of)
                    if self.within.laws().growing.contains(&of.of) =>
                {
                    self.memo.laws.insert(defined);
                    let given = Given::new(GivenOf::Law(defined), None, self.model);
                    self.assume(Err(Why::Grows(Generic::from(of.of))), given, w);
                }
                // A call held to a value keeps its promise or not: it is asked, not given.
                Defined::Promised(of) if w.reads_by_law() && !self.is_held(of.of.into()) => {
                    self.promise_given(of, self.promised_call(of.of), w);
                }
                Defined::Promised(of) => {
                    if !self.promise_given_at_calls(of, w) {
                        let given = Given::new(GivenOf::Law(defined), None, self.model);
                        self.assume(Err(Why::LeftOut(of.of)), given, w);
                    }
                }
                Defined::Stated(_)
                | Defined::Call(..)
                | Defined::Through(..)
                | Defined::Rule(_) => self.law_given(defined, None, true, w),
                Defined::Course(course) => self.course_given(course, w),
                Defined::Typed(ty) => self.type_given(ty, w),
            }
        }
    }

    /// Gives the domain what `ty` says of a value of it, once for every value: the test
    /// that a value is of it holds just where that does. What it says of the value
    /// itself is given wherever the test is met, and what it says of a part of a type
    /// that holds itself wherever the goal reads that part too.
    fn type_given(&mut self, ty: TyId, w: &mut W) {
        let defined = Defined::Typed(ty);
        if !self.memo.laws.insert(defined) {
            return;
        }
        let given = Given::new(GivenOf::Law(defined), None, self.model);
        let read = said_at(ty, self.model);
        let at = match read.ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm)) {
            Ok(at) => at,
            Err(why) => return self.assume(Err(why), given, w),
        };
        self.type_law((ty, at), None, given, w);
        let given = Given::new(GivenOf::Typed, None, self.model);
        let (parts, own): (Vec<Says>, Vec<Says>) =
            (self.says(ty).into_iter()).partition(|says| matches!(says, Says::Again(_)));
        for said in std::iter::once(&own[..]).chain(parts.chunks(1)) {
            self.type_law((ty, at), Some(said), given.clone(), w);
        }
    }

    /// Gives the domain the law that a value of `ty`, by the test, meets each of `said`,
    /// some of what `ty` says, met where the parts it names are read. Where `said` is
    /// none, that the test holds just where all that `ty` says does.
    fn type_law(
        &mut self,
        (ty, at): (TyId, NodeRef),
        said: Option<&[Says]>,
        given: Given<'m>,
        w: &mut W,
    ) {
        let sort = match self.sort_of(ty, w) {
            Ok(sort) => sort,
            Err(why) => return self.assume(Err(why), given, w),
        };
        let head = self.head().under(Opens::Law);
        let mut law = |w: &mut W, vars: &[W::Value]| -> LawRead<'m, W> {
            let read = self.within((head.clone(), Vec::new()), Keeps::Reads, at, w, |s, w| {
                let one = vars
                    .first()
                    .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
                let value = Meant::answer(one.clone(), ty, w)?;
                let test = s.type_test(one.clone(), ty, at, w)?;
                let is_one = w.as_truth(test.clone());
                let mut met = vec![test];
                let Some(said) = said else {
                    let all = s.says_all(&value, ty, at, w)?.into_truth(w)?;
                    return Ok((w.iff(is_one, all), vec![met]));
                };
                let mut all = Vec::new();
                for says in said {
                    for (part, holds) in s.says_parts(&value, ty, says, at, w)? {
                        if matches!(says, Says::Again(_)) {
                            met.push(s.value(part, w)?);
                        }
                        all.push(holds);
                    }
                }
                let all = super::truths::all(all, w);
                Ok((w.implies(is_one, all), vec![met]))
            });
            read.unwrap_or_else(|why| (self.truth_or_failed(Err(why), w), Vec::new()))
        };
        w.law(&[], &[sort], &mut law, true, given);
    }

    /// The test that `value` is of `ty`, a type that holds itself: a call that the law of
    /// the type, which it asks for, says what gives.
    pub(super) fn type_test(
        &mut self,
        value: W::Value,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        self.ask_law(Defined::Typed(ty));
        let of = CallingOf::Typed(ty);
        let func = self.func(of, &[ty], self.truth_ty()?, w)?;
        Ok(w.apply(
            &func,
            CallAt::new(Calling::new(of, self.model), at),
            &[value],
        ))
    }

    /// Whether calls of `of` are held to something.
    pub(super) fn is_held(&self, of: ReadBy) -> bool {
        self.pins.iter().any(|(by, _)| by.of == of)
    }

    /// Asks that the goal be given the law `defined`, once.
    pub(super) fn ask_law(&mut self, defined: Defined) {
        let is_asked = matches!(defined, Defined::Promised(of)
            if self.answers_asked().contains(&of.of.symbol()));
        if !is_asked && !self.memo.defines.contains(&defined) {
            self.memo.defines.push(defined);
        }
    }

    /// The frame the law `defined`, of `of`, is read in, at the moments and the
    /// types it is of. Each type parameter it holds at every type of is an opaque
    /// sort unlike every other, which it gives too. It says nothing of a type that
    /// may share a value with one that the parameter's own are told apart from.
    pub(super) fn law_frame(
        &mut self,
        defined: Defined,
        of: Callable,
        w: &mut W,
    ) -> (Opening<'m, W>, Vec<W::Sort>) {
        let mut head = match defined {
            Defined::Call(_, Some(moments)) | Defined::Through(_, _, Some(moments)) => {
                self.head().over(Opens::Law, moments)
            }
            Defined::Call(_, None)
            | Defined::Through(_, _, None)
            | Defined::Stated(_)
            | Defined::Rule(_)
            | Defined::Promised(_)
            | Defined::Course(_)
            | Defined::Typed(_) => self.head().under(Opens::Law),
        };
        let mut params = Vec::new();
        let types = defined.types();
        if types.is_some() {
            head.types = self.types_at(AtTypes { of, types });
            return (head, params);
        }
        head.sorts_by = Some(SortsBy::Law(self.law_number()));
        // The law of one injection is of the one type it injects.
        if let Defined::Through(answer, through, _) = defined {
            head.types = self.types_provided(answer, through.from);
            return (head, params);
        }
        let symbols = self.model.signed().names().symbols();
        let own = symbols.type_params_of(of.into());
        for (nth, param) in own.iter().enumerate() {
            let sort = self.opaque_sort(OpaqueOf::LawParam(defined, nth, *param), w);
            params.push(sort.clone());
            head.types.push((*param, TypeIs::Sort(sort)));
        }
        let types = self.model.signed().types();
        for (param, sort) in own.iter().zip(&params) {
            // The sort of a law's type parameter tells `none` apart by itself.
            let told = self.model.told_apart(*param);
            for told in told.filter(|told| *told != types.none_alone()) {
                // A type parameter of another declaration may stand for any type.
                let read = types.ty(told).params();
                let is_own = read.iter().all(|read| own.contains(read));
                let told = is_own
                    .then(|| self.framed(head.clone(), Vec::new(), |s| s.sort_of(told, w).ok()));
                w.tell_apart(sort, told.flatten().as_ref());
            }
        }
        (head, params)
    }

    /// Gives the domain what `at_types`, which no body gives, promises of every
    /// call of it, once, at every sort of its type parameters where it is of no
    /// types: where each argument is a value of its parameter's type, what the
    /// call gives is a value of its own, and keeps each rule a call of it is given.
    fn promise_given(
        &mut self,
        at_types: AtTypes<Callable>,
        call: Option<PromisedCall>,
        w: &mut W,
    ) {
        let (defined, of) = (Defined::Promised(at_types), at_types.of);
        if !self.memo.laws.insert(defined) {
            return;
        }
        let model = self.model;
        let given = Given::new(GivenOf::Law(defined), None, model);
        let (Some(call), Some(at)) = (call, model.signed().names().symbols().node(of.symbol()))
        else {
            // A line that did not read is an error of its own.
            return;
        };
        let (mut head, params) = self.law_frame(defined, of, w);
        head.gives = Some(ReadBy::from(of));
        let mut said = |w: &mut W, _: &[W::Value]| -> LawRead<'m, W> {
            let frame = (head.clone(), Vec::new());
            let holds = self.within(frame, Keeps::Reads, at, w, |s, w| {
                s.promised_at(&call, &[], at, w)
            });
            (self.truth_or_failed(holds, w), Vec::new())
        };
        w.law(&params, &[], &mut said, true, given);
    }

    /// Tells the domain the function that `calling`, a call of `of`, is of, as the line of
    /// `of` states it: one at every sort of its type parameters, or at the types it is of.
    pub(super) fn line_given(&mut self, calling: CallingOf, of: Callable, w: &mut W) {
        // A line that did not read is an error of its own.
        let Some(call) = self.promised_call(of) else {
            return;
        };
        let types = calling.types();
        let (head, params) = self.law_frame(Defined::Promised(AtTypes { of, types }), of, w);
        let func = self.framed(head, Vec::new(), |s| {
            s.func(calling, &call.takes, call.gives, w)
        });
        if let Ok(func) = func {
            w.declared(&params, &func);
        }
    }

    /// What a call of `of` takes and gives, none where its line did not read.
    pub(super) fn promised_call(&self, of: Callable) -> Option<PromisedCall> {
        let signed = self.model.signed();
        let (mut takes, gives) = stated_types(self.model, of)?;
        if let Callable::Answer(answer) = of {
            let provision = signed.names().symbols().owner(answer);
            takes.insert(0, signed.sigs().of(provision).ok()?.provider);
        }
        // A function with no result says whether something holds.
        let gives = gives.or_else(|| signed.types().truth_ty())?;
        Some(PromisedCall {
            of,
            takes,
            gives,
            computed: false,
        })
    }

    /// The same, with the value the language computes where it computes `of`.
    fn computed_call(&self, of: Callable) -> Option<PromisedCall> {
        let call = self.promised_call(of)?;
        Some(PromisedCall {
            computed: true,
            ..call
        })
    }

    /// What `call` gives at `values`, as the domain's application of it, or its operation.
    pub(super) fn applied_at(
        &mut self,
        call: &PromisedCall,
        values: &[W::Value],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if call.computed
            && let Some(of) = ReadBy::from(call.of).fn_id()
            && let Some(op) = self.model.vocab().fn_op(of)
        {
            let sort = self.sort_of(call.gives, w)?;
            if let Some(value) = by_theory(op, values, &sort, w) {
                return Meant::answer(value, call.gives, w);
            }
        }
        let by = self.calling_of(ReadBy::from(call.of), None, call.gives);
        let func = self.func(by, &call.takes, call.gives, w)?;
        let applied = w.apply(&func, CallAt::new(Calling::new(by, self.model), at), values);
        Meant::answer(applied, call.gives, w)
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
        let mut head = self.head().under(Opens::Callee);
        let signed = self.model.signed();
        let params = signed.names().symbols().type_params_of(of.into());
        if let Some(int) = signed.types().int_ty() {
            let ints = params.into_iter().map(|param| (param, TypeIs::Ty(int)));
            head.types = ints.collect();
        }
        self.framed(head, Vec::new(), |s| {
            let holds = s.call_given(of, args, gives, w);
            s.truth_or_failed(holds, w)
        })
    }

    fn call_given(
        &mut self,
        of: Callable,
        args: &[EvalValue],
        gives: &EvalValue,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let model = self.model;
        let unread = || Why::Fault(fair_value::CheckerFault::MalformedTerm);
        let call = self.computed_call(of).ok_or_else(unread)?;
        let node = model.signed().names().symbols().node(of.symbol());
        let at = node.ok_or_else(unread)?;
        if model.bodies().sound(of).is_some() {
            self.ask_law(Defined::Call(self.at_types(of, None), None));
        }
        let mut values = Vec::with_capacity(args.len());
        for (arg, ty) in args.iter().zip(&call.takes) {
            values.push(self.write(arg, *ty, w)?);
        }
        let applied = self.applied_at(&call, &values, at, w)?;
        let gives = self.write(gives, call.gives, w)?;
        let gives = Meant::answer(gives, call.gives, w)?;
        self.equal(applied, gives, at, w)
    }

    /// What `call` promises at `args` and any further arguments of the types
    /// it takes.
    fn promised_at(
        &mut self,
        call: &PromisedCall,
        args: &[Meant<'m, W>],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        if let Some(ty) = call.takes.get(args.len()).copied() {
            let over = self.over_values(ty, at, w)?;
            let scope = self.plain_scope(at);
            let mut holds = |w: &mut W, member: &[W::Value]| -> W::Truth {
                self.in_member_truth(&scope, &[], w, |s, w| {
                    let mut args = args.to_vec();
                    for one in member {
                        args.push(Meant::answer(one.clone(), ty, w)?);
                    }
                    s.promised_at(call, &args, at, w)
                })
            };
            return Ok(w.every(over, 1, &mut holds));
        }
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.value(arg.clone(), w)?);
        }
        let applied = self.applied_at(call, &values, at, w)?;
        self.promised_of(call, args, &applied, at, w)
    }

    /// What `call` promises of `applied`, what it gives at `args`.
    fn promised_of(
        &mut self,
        call: &PromisedCall,
        args: &[Meant<'m, W>],
        applied: &Meant<'m, W>,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        let model = self.model;
        let of = ReadBy::from(call.of);
        let typed = self.of_type(applied, call.gives, at, w)?;
        let mut all = vec![typed.into_truth(w)?];
        for (rule, _) in model.promised(of) {
            let contract = opened_rule(model, rule)?;
            let bound = called_bounds(contract, args.iter().cloned(), applied);
            all.push(self.callee(bound, |s| s.implied(contract, w))?);
        }
        all.extend(self.limits_hold(call, args, applied, w)?);
        Ok(super::truths::all(all, w))
    }

    /// That `applied`, what `call` gives at `args`, is within each limit its
    /// own line states. A limit to the values of the type the line gives says no more
    /// than the type, which is asked or given beside it.
    pub(super) fn limits_hold(
        &mut self,
        call: &PromisedCall,
        args: &[Meant<'m, W>],
        applied: &Meant<'m, W>,
        w: &mut W,
    ) -> Result<Vec<W::Truth>, Why> {
        let Ok(Some(body)) = self.model.bodies().open(call.of) else {
            return Ok(Vec::new());
        };
        let Some(limits) = undecided_limits(body.root()) else {
            return Ok(Vec::new());
        };
        let bound = (body.params().into_iter().zip(args))
            .map(|(local, arg)| (local, LocalBound::Value(arg.clone())))
            .collect();
        let gives = self.resolved(call.gives);
        let is_type =
            |of: &Domain<_>| matches!(of, Domain::Type(ty) if self.resolved(*ty) == gives);
        let domain = limits.domain.filter(|of| !is_type(of));
        let (at, limits) = (
            body.root().at(),
            super::forms::UndecidedBounds { domain, ..limits },
        );
        let value = (applied.clone(), call.gives);
        let each = self.callee(bound, |s| s.bounded(at, value, limits, w));
        each.into_iter().collect()
    }

    /// The place the next law opened has among the laws, which its type
    /// parameters' sorts are kept apart by.
    fn law_number(&self) -> u32 {
        let used = (self.memo.sorts.keys()).filter_map(|(_, by)| match by {
            Some(SortsBy::Law(nth)) => Some(*nth),
            Some(SortsBy::Family(_)) | None => None,
        });
        used.max().map_or(0, |nth| nth + 1)
    }

    /// Gives the domain the law `defined`, once, at the types it is of, or else at every
    /// sort of its type parameters. A law that has no meaning is a doubt only where `met`.
    fn law_given(
        &mut self,
        defined: Defined,
        covers: Option<&[Box<[Trigger]>]>,
        met: bool,
        w: &mut W,
    ) {
        let Some(of) = defined.callable() else {
            return;
        };
        if !self.memo.laws.insert(defined) {
            return;
        }
        let model = self.model;
        let ends = matches!(defined, Defined::Call(..) if !self.within.laws().recursive(of));
        let given = Given::new(GivenOf::Law(defined), None, self.model).ending(ends);
        let callable = match opened_body(model.bodies().open(of), of.symbol()) {
            Ok(callable) => callable,
            Err(why) => return self.law_unread(defined, why, met, given, w),
        };
        let locals = callable.params();
        let root = callable.root();
        let (at, root_ty) = (root.at(), root.ty());
        let tys: Vec<TyId> = locals.iter().map(|local| local.ty()).collect();
        let (head, params) = self.law_frame(defined, of, w);
        let sorted = self.framed(head.clone(), Vec::new(), |s| {
            let mut sorts = Vec::with_capacity(tys.len());
            for ty in &tys {
                sorts.push(s.sort_of(*ty, w)?);
            }
            s.sort_of(root_ty, w)?;
            Ok::<_, Why>(sorts)
        });
        let sorts = match sorted {
            Ok(sorts) => sorts,
            Err(why) => return self.law_unread(defined, why, met, given, w),
        };
        let failed = Cell::new(false);
        let mut quantified = |w: &mut W, vars: &[W::Value]| -> LawRead<'m, W> {
            let each = locals.iter().zip(vars).zip(&tys);
            let read = each
                .map(|((local, var), ty)| {
                    Ok((
                        *local,
                        LocalBound::Value(Meant::answer(var.clone(), *ty, w)?),
                    ))
                })
                .collect::<Result<BoundLocals<'m, W>, Why>>()
                .and_then(|bound| {
                    self.within((head.clone(), bound), Keeps::Reads, at, w, |s, w| {
                        let read = |s: &mut Self, w: &mut W| {
                            s.law_read(defined, covers, (root, &tys, root_ty), vars, w)
                        };
                        // A body is what a call gives whatever it is of. What
                        // else is stated is of the values of its types.
                        if defined.is_body() {
                            return read(s, w);
                        }
                        let (typed, (holds, triggers)) =
                            s.where_stated((vars, &tys), &[], at, w, read)?;
                        Ok((w.implies(typed, holds), triggers))
                    })
                });
            match read {
                Ok(read) => read,
                Err(why) if met => (self.truth_or_failed(Err(why), w), Vec::new()),
                // A law no goal term met that does not read is no law of the goal.
                Err(_) => {
                    failed.set(true);
                    (w.truth_of(true), Vec::new())
                }
            }
        };
        let given_law = w.law(&params, &sorts, &mut quantified, met, given);
        if failed.get() || !given_law {
            self.memo.laws.remove(&defined);
            let types = model.signed().types();
            let generic = |ty: &TyId| types.ty(*ty).reads_param();
            (self.memo.funcs)
                .retain(|made| !(made.takes.iter().any(generic) || generic(&made.gives)));
        }
    }

    /// That each of `vars` is a value of its type of `tys`.
    pub(super) fn each_of_its_type(
        &mut self,
        vars: &[W::Value],
        tys: &[TyId],
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        let mut all = Vec::with_capacity(vars.len());
        for (var, ty) in vars.iter().zip(tys) {
            let value = Meant::answer(var.clone(), *ty, w)?;
            all.push(self.of_type(&value, *ty, at, w)?.into_truth(w)?);
        }
        Ok(super::truths::all(all, w))
    }

    /// Gives the domain the law the design states as the rule of `law`,
    /// once: at each value of its variables' types, its guards imply its
    /// body. Whether it was given: not where it does not read, or where the
    /// domain met no call it is given at.
    fn stated_given(&mut self, law: &StatedLaw, w: &mut W) -> bool {
        let defined = Defined::Rule(law.rule);
        if !self.memo.laws.insert(defined) {
            return false;
        }
        let given = self.stated_as(law, defined, w);
        if !given {
            self.memo.laws.remove(&defined);
        }
        given
    }

    fn stated_as(&mut self, law: &StatedLaw, defined: Defined, w: &mut W) -> bool {
        let model = self.model;
        let rule = model.handle::<kind::Rule>(law.rule);
        let Some(contract) = rule.given_law() else {
            return false;
        };
        let plan = super::forms::law_plan_of(contract, law.binds);
        let locals: Vec<_> = plan.vars.iter().map(|(local, ..)| *local).collect();
        let tys: Vec<TyId> = plan.vars.iter().map(|(_, ty, _)| *ty).collect();
        let at = plan.body.at();
        let head = self.head().under(Opens::Law);
        let sorted = self.framed(head.clone(), Vec::new(), |s| {
            (tys.iter())
                .map(|ty| s.sort_of(*ty, w))
                .collect::<Result<Vec<_>, Why>>()
        });
        let Ok(sorts) = sorted else {
            return false;
        };
        let given = Given::new(GivenOf::Law(defined), None, model);
        let failed = Cell::new(false);
        let mut quantified = |w: &mut W, vars: &[W::Value]| -> LawRead<'m, W> {
            let each = locals.iter().zip(vars).zip(&tys);
            let read = each
                .map(|((local, var), ty)| {
                    let meant = Meant::answer(var.clone(), *ty, w)?;
                    Ok((*local, LocalBound::Value(meant)))
                })
                .collect::<Result<BoundLocals<'m, W>, Why>>()
                .and_then(|bound| {
                    self.within((head.clone(), bound), Keeps::Reads, at, w, |s, w| {
                        let (premise, body) =
                            s.where_stated((vars, &tys), &plan.guards, at, w, |s, w| {
                                s.stated_body_truth(rule.is_assumed(), plan.body, w)
                            })?;
                        let holds = w.implies(premise, body);
                        let met = |trigger: &Trigger| s.law_trigger(trigger, vars);
                        let triggers: Vec<Vec<W::Value>> = (law.covers().iter())
                            .filter_map(|cover| cover.iter().map(met).collect::<Option<Vec<_>>>())
                            .collect();
                        // A domain that matches calls never reads a law of variables no call of it binds.
                        if triggers.is_empty() && !vars.is_empty() && !w.reads_by_law() {
                            return Err(Why::Unused(law.rule));
                        }
                        Ok((holds, triggers))
                    })
                });
            read.unwrap_or_else(|_| {
                failed.set(true);
                (w.truth_of(true), Vec::new())
            })
        };
        w.law(&[], &sorts, &mut quantified, false, given) && !failed.get()
    }

    /// Where the law `defined` has no body to read: a doubt where `met`,
    /// and no law given otherwise.
    fn law_unread(&mut self, defined: Defined, why: Why, met: bool, given: Given<'m>, w: &mut W) {
        if met {
            self.assume(Err(why), given, w);
        } else {
            self.memo.laws.remove(&defined);
        }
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
        let (holds, applied) = match defined {
            Defined::Stated(_)
            | Defined::Rule(_)
            | Defined::Promised(_)
            | Defined::Course(_)
            | Defined::Typed(_) => (self.truth_term(root, w)?, None),
            Defined::Call(..) | Defined::Through(..) => {
                let value = self.meant(root, w)?;
                let ty = value.ty;
                let applied = self.law_applied(defined, (tys, root_ty), vars, root.at(), w)?;
                let applied_as = Meant::answer(applied.clone(), ty, w)?;
                let same = self.equal(applied_as, value, root.at(), w)?;
                (same, Some(applied))
            }
        };
        let triggers = match covers {
            None => applied.into_iter().map(|one| vec![one]).collect(),
            Some(covers) => (covers.iter())
                .filter_map(|cover| {
                    let met = |trigger: &Trigger| self.law_trigger(trigger, vars);
                    cover.iter().map(met).collect::<Option<Vec<_>>>()
                })
                .collect(),
        };
        Ok((holds, triggers))
    }

    /// The term of the law's body that `trigger` matches, at the law's
    /// variables, where the body met one.
    fn law_trigger(&self, trigger: &Trigger, vars: &[W::Value]) -> Option<W::Value> {
        let operands: Vec<W::Value> = (trigger.params.iter())
            .filter_map(|at| vars.get(*at).cloned())
            .collect();
        let seen = self.innermost().seen.iter();
        let met = seen
            .into_iter()
            .find(|met| met.head == trigger.head && met.operands == operands);
        met.and_then(|met| met.made.clone())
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
        match defined {
            Defined::Stated(_)
            | Defined::Rule(_)
            | Defined::Promised(_)
            | Defined::Course(_)
            | Defined::Typed(_) => Err(Why::Fault(fair_value::CheckerFault::MalformedTerm)),
            Defined::Call(of, _) => {
                let by = self.calling_of(ReadBy::from(of.of), None, root_ty);
                let func = self.func(by, tys, root_ty, w)?;
                let call = CallAt::new(Calling::new(by, self.model), at);
                Ok(w.apply(&func, call, vars))
            }
            Defined::Through(answer, through, _) => {
                self.answered_on((answer, through), (tys, root_ty), vars, at, w)
            }
        }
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
        let op = (self.model.signed().sigs().of(answer))
            .map_err(|why| Why::Error(why.clone()))?
            .op;
        let interface = self.sort_of(through.to, w)?;
        let (Some((this, rest)), Some((this_ty, rest_tys))) =
            (members.split_first(), tys.split_first())
        else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let this_sort = self.sort_of(*this_ty, w)?;
        let provisions = (self.model.signed().provided(through.from, through.to))
            .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
        let read_at = self.provider_at(through.from, &provisions)?;
        let injected = w.provide(this.clone(), &this_sort, &interface, read_at);
        let mut takes = vec![through.to];
        takes.extend(rest_tys);
        let by = self.calling_of(ReadBy::Op(op), None, result);
        let func = self.func(by, &takes, result, w)?;
        let mut args = vec![injected];
        args.extend(rest.iter().cloned());
        let call = CallAt::new(Calling::new(by, self.model), at);
        Ok(w.apply(&func, call, &args))
    }
}

/// Each function and definition of `layer` with a body that gives its value
/// whose calls are read by name: one whose body comes back to it, so no
/// reading in place ends, and one with a rule about its other calls, which
/// needs them to stay calls. One that a contract alone states is none,
/// whatever the contract calls.
fn recursive(layer: &Modelled, back: &BTreeSet<Callable>) -> Vec<Callable> {
    let again = |of: &Callable| back.contains(of) || layer.calls_itself(*of);
    (bodied(layer).into_iter())
        .filter(|of| gives_value(layer.bodies(), *of) && again(of))
        .collect()
}

/// Of each definition of `layer`, those by which its body, or one that reading it leads to,
/// reads a value as an interface's.
fn read_through(layer: &Modelled) -> BTreeMap<Callable, BTreeSet<Callable>> {
    let through = |of: Callable| {
        let (mut read, mut left, mut through) = (BTreeSet::new(), vec![of], BTreeSet::new());
        while let Some(from) = left.pop() {
            for one in layer.bodies_reached(from).filter(|one| read.insert(*one)) {
                let by = provided_by(layer, one).map(|(_, by)| by);
                left.extend(by.filter(|by| through.insert(*by)));
            }
        }
        through
    };
    let answers = (bodied(layer).into_iter()).filter(|of| matches!(of, Callable::Answer(_)));
    answers.map(|of| (of, through(of))).collect()
}

/// Each callable of `layer` whose body comes back to it through the bodies it calls, or
/// `through` a definition of an op of an interface.
fn coming_back(
    layer: &Modelled,
    through: &BTreeMap<Callable, BTreeSet<Callable>>,
) -> BTreeSet<Callable> {
    let is_through = |of: &Callable| through.get(of).is_some_and(|by| by.contains(of));
    (bodied(layer).into_iter())
        .filter(|of| layer.comes_back(*of) || is_through(of))
        .collect()
}

/// The definitions by which the body of `of` reads a value as an interface's, each with the
/// type of the value.
fn provided_by(layer: &Modelled, of: Callable) -> impl Iterator<Item = (TyId, Callable)> + '_ {
    let symbols = layer.signed().names().symbols();
    let said = layer.bodies().sound(of).map(|body| body.root().body());
    (said.into_iter().flat_map(Terms::coerced)).flat_map(move |(ty, how)| {
        let answers = (how.provided().into_iter()).flat_map(|by| by.answers(symbols));
        answers.map(move |answer| (ty, Callable::Answer(answer)))
    })
}

/// Each op of an interface that a definition of `layer` gives.
fn provided(layer: &Modelled) -> BTreeSet<OpId> {
    let sigs = layer.signed().sigs();
    let answers = (layer.signed().names().symbols().ids()).filter_map(AnswerId::of);
    answers
        .filter_map(|answer| sigs.of(answer).ok().map(|sig| sig.op))
        .collect()
}

/// Each callable of `layer` with a type parameter whose value rests on what that stands for:
/// what says what it gives, or what a callable it calls gives, tests a value for a type that
/// reads one, ranges over every value of such a type or gives it to a call. One that no body
/// gives is one of these too, since its contract promises no more than it says. So is one that
/// reads a value of such a type as an interface's by a definition that is one of these.
fn typed(layer: &Modelled) -> BTreeSet<Callable> {
    let bodies = layer.bodies();
    let types = layer.signed().types();
    let symbols = layer.signed().names().symbols();
    let is_generic = |of: &Callable| !symbols.type_params_of(Generic::from(*of)).is_empty();
    let asks = |of: Callable| {
        if let Callable::Fn(of) = of
            && layer.vocab().gives_at_any_type(of)
        {
            return false;
        }
        let Some(body) = bodies.sound(of).filter(|_| gives_value(bodies, of)) else {
            return is_generic(&of);
        };
        let said = body.root().body();
        let mut asked = said.types_tested().chain(said.types_written());
        asked.any(|ty| types.ty(ty).reads_param())
    };
    // The definitions by which a body reads a value of such a type as an interface's.
    let reads_by = |of: Callable| {
        let by = provided_by(layer, of).filter(|(ty, _)| types.ty(*ty).reads_param());
        by.map(|(_, by)| by)
    };
    let rests = |of: &Callable| {
        let (mut read, mut left) = (BTreeSet::new(), vec![*of]);
        while let Some(of) = left.pop() {
            for one in layer.callables_reached(of) {
                if asks(one) {
                    return true;
                }
                if read.insert(one) {
                    left.extend(reads_by(one));
                }
            }
        }
        false
    };
    let functions = (layer.every::<kind::Fn>()).map(|of| Callable::Fn(of.id()));
    let methods = (layer.every::<kind::Method>()).map(|of| Callable::Method(of.id()));
    let answers = (symbols.ids())
        .filter_map(AnswerId::of)
        .map(Callable::Answer);
    (functions.chain(methods).chain(answers))
        .filter(is_generic)
        .filter(rests)
        .collect()
}

/// Each of `typed`, the callables of `layer` whose value rests on their types, that what it
/// says calls again at a type that is more than the one it is called at, as `deep[T]` does
/// that calls `deep[list[T]]`.
fn growing(layer: &Modelled, typed: &BTreeSet<Callable>) -> BTreeSet<Callable> {
    let (bodies, signed) = (layer.bodies(), layer.signed());
    let symbols = signed.names().symbols();
    let mut given = ParamsGiven::default();
    for of in typed {
        let body = bodies.sound(*of).into_iter().flat_map(|body| body.roots());
        let rules = layer.promised(ReadBy::from(*of));
        let rules = rules.filter_map(|(rule, _)| bodies.sound(rule));
        let said = body.chain(rules.flat_map(|rule| rule.roots()));
        let said = layer.with_conditions(said).into_iter();
        for call in said.flat_map(TermRef::calls) {
            let (Some(callee), Form::Call(_, args, _)) = (call.callee.callable(), call.term.form())
            else {
                continue;
            };
            let params = symbols.type_params_of(Generic::from(callee));
            for (param, arg) in params.into_iter().zip(args.iter()) {
                if let Some(ty) = arg.ty() {
                    given.give(signed.types(), param, ty);
                }
            }
        }
    }
    let grows = given.growing();
    let is_growing = |of: &Callable| {
        let params = symbols.type_params_of(Generic::from(*of));
        params.iter().any(|param| grows.contains(param))
    };
    typed.iter().copied().filter(is_growing).collect()
}

/// Each callable (`fn`, inherent `op`, or `provides` answer) of `layer` with
/// a body that reads.
fn bodied(layer: &Modelled) -> Vec<Callable> {
    let bodies = layer.bodies();
    let functions = (layer.every::<kind::Fn>())
        .map(|of| of.id())
        .filter(|of| bodies.defines(*of))
        .map(Callable::Fn);
    let methods = (layer.every::<kind::Method>())
        .map(|of| Callable::Method(of.id()))
        .filter(|of| bodies.sound(*of).is_some());
    let answers = (layer.signed().names().symbols().ids())
        .filter_map(AnswerId::of)
        .map(Callable::Answer)
        .filter(|of| bodies.sound(*of).is_some());
    functions.chain(methods).chain(answers).collect()
}

/// Where the declarations say what `ty` asks of a value: its condition, or the record or
/// enum it is.
pub(super) fn said_at(ty: TyId, model: &Modelled) -> Option<NodeRef> {
    let signed = model.signed();
    match signed.types().kind(ty) {
        TyForm::Refined(kinds::Refined { by, .. }) => Some(signed.shapes().refine_site(*by).0),
        _ => (signed.types().ty(ty).holder()).and_then(|of| signed.names().symbols().node(of)),
    }
}

/// Each callable of `layer` with a body that leads, itself or `through` a definition of an op
/// of an interface, to one of `back`, which come back to themselves.
fn unending(
    layer: &Modelled,
    through: &BTreeMap<Callable, BTreeSet<Callable>>,
    back: &BTreeSet<Callable>,
) -> BTreeSet<Callable> {
    let leads = |of: Callable| layer.bodies_reached(of).any(|one| back.contains(&one));
    let is_through = |of: &Callable| {
        let mut by = through.get(of).into_iter().flatten();
        by.any(|by| leads(*by))
    };
    (bodied(layer).into_iter())
        .filter(|of| leads(*of) || is_through(of))
        .collect()
}

/// Each function of `layer`, and each op of a type, with a body and no type
/// parameter whose value rests on the design's declarations alone: neither it nor a
/// callable it reaches reads a place, a step or a run, calls an op of an
/// interface, reaches itself, or is one whose value the world or the run gives.
fn declarative(
    layer: &Modelled,
    reading: &BTreeSet<ReadBy>,
    observed: &[Callable],
) -> BTreeSet<Callable> {
    let bodies = layer.bodies();
    let symbols = layer.signed().names().symbols();
    let functions = (layer.every::<kind::Fn>()).map(|of| Callable::Fn(of.id()));
    let methods = (layer.every::<kind::Method>()).map(|of| Callable::Method(of.id()));
    let reads_declared = |of: &Callable| {
        let of = *of;
        let given = match of {
            Callable::Fn(of) => layer.vocab().given_fn(of),
            Callable::Method(_) | Callable::Answer(_) => None,
        };
        let body_declared = bodies.sound(of).is_none_or(|opened| {
            let mut said = layer.with_conditions(opened.roots()).into_iter();
            said.all(|root| {
                root.reads_one_state()
                    && root
                        .calls()
                        .all(|call| matches!(call.callee, Callee::Fn(_) | Callee::Method(_)))
            })
        });
        !reading.contains(&of.into())
            && !observed.contains(&of)
            && !layer.comes_back(of)
            && !matches!(given, Some(GivenFn::Arguments | GivenFn::History(_)))
            && body_declared
    };
    let declared: BTreeSet<Callable> = (functions.chain(methods)).filter(reads_declared).collect();
    (declared.iter().copied())
        .filter(|of| {
            bodies.sound(*of).is_some()
                && symbols.type_params_of(Generic::from(*of)).is_empty()
                && (layer.bodies_reached(*of)).all(|of| declared.contains(&of))
        })
        .collect()
}
