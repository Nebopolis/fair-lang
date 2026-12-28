//! What each term of a question means, over the values and truths of a
//! reading. A form with no meaning here gives any value of its sort.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use batsat::Lit;
use fair_core::question::{Choice, Function, LoopKind, Over, Questions, Sort, Term};
use fair_lang_base::Rational;

use crate::candidate::Candidate;
use crate::facts::{Facts, Said};
use crate::leaves::Leaves;
use crate::numbers::Numbers;
use crate::search::Alike;
use crate::truths::{Stands, Truths};
use crate::values::{Form, Giver, Kind, LoopId, SOME, SortId, SortNames, Val, Values};

/// The most terms deep one is read, which is what the stack takes.
const NESTED: usize = 64;

/// The most members a collection the question writes has where it is read.
pub(crate) const WRITTEN: usize = 512;

/// How many calls of one function deep its body is read.
const DEEP: usize = 3;

/// The most members of a collection written out that are counted.
const COUNTED: usize = 40;

/// What the names a term reads stand for.
#[derive(Clone)]
pub(crate) struct Names<'q> {
    values: Option<Rc<Bound<'q>>>,
    pub(crate) sorts: Rc<SortNames>,
}

struct Bound<'q> {
    name: &'q str,
    value: Val,
    outer: Option<Rc<Bound<'q>>>,
}

impl<'q> Names<'q> {
    pub(crate) fn of(sorts: SortNames, values: impl IntoIterator<Item = (&'q str, Val)>) -> Self {
        let names = Names {
            values: None,
            sorts: Rc::new(sorts),
        };
        (values.into_iter()).fold(names, |names, (name, value)| names.with(name, value))
    }

    pub(crate) fn with(&self, name: &'q str, value: Val) -> Names<'q> {
        let outer = self.values.clone();
        Names {
            values: Some(Rc::new(Bound { name, value, outer })),
            sorts: Rc::clone(&self.sorts),
        }
    }

    fn get(&self, name: &str) -> Option<Val> {
        let mut at = self.values.as_deref();
        while let Some(bound) = at {
            if bound.name == name {
                return Some(bound.value);
            }
            at = bound.outer.as_deref();
        }
        None
    }
}

/// A term, with what its names stand for.
#[derive(Clone)]
pub(crate) struct Later<'q> {
    pub(crate) term: &'q Term,
    pub(crate) names: Names<'q>,
    /// How far from the question it was met.
    pub(crate) far: u32,
}

/// A loop, with what its names stand for.
#[derive(Clone)]
pub(crate) struct Loop<'q> {
    /// It, then for a claim of every value the loops right inside it.
    pub(crate) nest: Vec<LoopTerm<'q>>,
    pub(crate) names: Names<'q>,
}

/// A loop as the question writes it.
#[derive(Clone, Copy)]
pub(crate) struct LoopTerm<'q> {
    pub(crate) what: LoopKind,
    pub(crate) vars: &'q [fair_core::question::Named],
    pub(crate) over: &'q Over,
    pub(crate) when: &'q [Term],
    pub(crate) then: &'q [Term],
}

impl<'q> LoopTerm<'q> {
    pub(crate) const fn of(term: &'q Term) -> Option<LoopTerm<'q>> {
        match term {
            Term::Loop {
                what,
                vars,
                over,
                when,
                then,
                ..
            } => Some(LoopTerm {
                what: *what,
                vars: vars.as_slice(),
                over,
                when: when.as_slice(),
                then: then.as_slice(),
            }),
            _ => None,
        }
    }

    /// The one name it binds and what it gives, where both are one.
    pub(crate) const fn single(&self) -> Option<(&'q str, &'q Term)> {
        match (self.vars, self.then) {
            ([var], [then]) => Some((var.name.as_str(), then)),
            _ => None,
        }
    }
}

/// A term under the values of the names it reads, by which it is read once.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    term: *const Term,
    sorts: Rc<SortNames>,
    values: Vec<Option<Val>>,
}

/// A call, by which a body is read once.
type CallKey = (Rc<str>, Vec<SortId>, Rc<[Val]>);

/// What a call in a fact is of.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Called {
    Giver(Giver),
    /// This operation, of values of any sorts.
    Op(Rc<str>),
}

/// A call in a fact, with the place among the names it binds of each argument
/// that is one.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Named {
    pub(crate) of: Called,
    pub(crate) args: Vec<Option<usize>>,
}

/// Each call of something nothing computes, with what it gives.
pub(crate) type Calls = std::collections::BTreeMap<Giver, Vec<(Rc<[Val]>, Val)>>;

/// One reading of a question.
pub(crate) struct Reader<'q> {
    functions: HashMap<&'q str, &'q Function>,
    pub(crate) values: Values<'q>,
    pub(crate) truths: Truths<'q>,
    pub(crate) numbers: Numbers,
    pub(crate) leaves: Leaves,
    pub(crate) facts: Facts,
    pub(crate) loops: Vec<Loop<'q>>,
    pub(crate) calls: Calls,
    /// The truth each call that gives one is.
    said: HashMap<(Giver, Rc<[Val]>), Val>,
    pub(crate) equal: HashMap<(Val, Val), Lit>,
    /// Whether the one number is under the other, and whether a value is at
    /// an arm, of each pair asked about that a choice is in.
    pub(crate) under: HashMap<(Val, Val), Lit>,
    pub(crate) at_arm: HashMap<(Val, usize), Lit>,
    /// Each whole number read as a ratio.
    ratios: HashMap<Val, Val>,
    /// The sorts of the data being compared, each inside the last.
    pub(crate) comparing: Vec<SortId>,
    /// The parts and the arms read of data nothing builds.
    pub(crate) parts: HashMap<(Val, usize, usize), Val>,
    pub(crate) arms: HashMap<Val, Rc<[Lit]>>,
    pub(crate) members: crate::collections::Members,
    pub(crate) candidate: Candidate,
    /// What was said already of equal values.
    pub(crate) told: HashSet<Alike>,
    /// The terms read, and the truths left for later.
    read: HashMap<Key, Val>,
    later: HashMap<Key, Lit>,
    loop_at: HashMap<Key, LoopId>,
    called: HashMap<CallKey, Val>,
    deep: HashMap<Rc<str>, usize>,
    /// The names each term reads from around it, and whether it calls a body
    /// or holds a loop.
    free: HashMap<*const Term, Rc<[&'q str]>>,
    heavy: HashMap<*const Term, bool>,
    /// How many terms deep the one being read is.
    nested: usize,
    /// Whether a term was met that has no sort to give a value of, or that is
    /// too deep to read.
    pub(crate) unread: bool,
    /// The most steps the reading takes.
    most: usize,
}

impl<'q> Reader<'q> {
    /// A reading of a question that calls `functions` besides the design's.
    pub(crate) fn new(design: &'q Questions, functions: &'q [Function], most: usize) -> Reader<'q> {
        let all = design.functions.iter().chain(functions);
        Reader {
            functions: all.map(|f| (f.name.as_str(), f)).collect(),
            values: Values::over(&design.families),
            truths: Truths::new(),
            numbers: Numbers::default(),
            leaves: Leaves::default(),
            facts: Facts::default(),
            loops: Vec::new(),
            calls: Calls::new(),
            said: HashMap::new(),
            equal: HashMap::new(),
            under: HashMap::new(),
            at_arm: HashMap::new(),
            ratios: HashMap::new(),
            comparing: Vec::new(),
            parts: HashMap::new(),
            arms: HashMap::new(),
            members: crate::collections::Members::default(),
            candidate: Candidate::default(),
            told: HashSet::new(),
            read: HashMap::new(),
            later: HashMap::new(),
            loop_at: HashMap::new(),
            called: HashMap::new(),
            deep: HashMap::new(),
            free: HashMap::new(),
            heavy: HashMap::new(),
            nested: 0,
            unread: false,
            most,
        }
    }

    // Values.

    pub(crate) fn value(&mut self, form: Form, sort: SortId) -> Val {
        self.values.value(form, sort).0
    }

    pub(crate) fn truth(&mut self, lit: Lit) -> Val {
        let sort = self.values.sort(Kind::Truth);
        self.value(Form::Truth(lit), sort)
    }

    /// Any value of `sort`, which has to have one.
    pub(crate) fn any(&mut self, sort: SortId) -> Val {
        if !self.values.has_value(sort) {
            self.unread = true;
        }
        if *self.values.kind(sort) == Kind::Truth {
            let lit = self.truths.open();
            return self.truth(lit);
        }
        let nth = self.values.len();
        self.value(Form::Any(nth), sort)
    }

    /// Any value, where the question asks what no value of its sorts can.
    fn lost(&mut self) -> Val {
        self.unread = true;
        let lit = self.truths.open();
        self.truth(lit)
    }

    pub(crate) fn lit(&mut self, value: Val) -> Lit {
        if let Form::Truth(lit) = *self.values.form(value) {
            return lit;
        }
        self.unread = true;
        self.truths.open()
    }

    /// `then` where `test` holds, else `other`.
    pub(crate) fn either(&mut self, test: Lit, then: Val, other: Val) -> Val {
        match self.truths.known(test) {
            Some(true) => return then,
            Some(false) => return other,
            None if then == other => return then,
            None => {}
        }
        let (then, other) = self.alike(then, other);
        let sort = self.values.sort_of(then);
        match (
            self.values.form(then).clone(),
            self.values.form(other).clone(),
        ) {
            (Form::Truth(then), Form::Truth(other)) => {
                let lit = self.truths.either(test, then, other);
                self.truth(lit)
            }
            (Form::Made(arm, a), Form::Made(also, b)) if arm == also => {
                let parts = (a.iter().zip(&*b)).map(|(a, b)| self.either(test, *a, *b));
                let parts = parts.collect();
                self.value(Form::Made(arm, parts), sort)
            }
            _ => self.value(Form::Either(test, then, other), sort),
        }
    }

    /// What `giver` gives of `args`, a value of `sort`.
    fn given(&mut self, giver: Giver, args: Rc<[Val]>, sort: SortId) -> Val {
        let (value, is_new) = if *self.values.kind(sort) == Kind::Truth {
            // A truth is its literal, which does not say what gave it.
            let call = (giver.clone(), Rc::clone(&args));
            if let Some(value) = self.said.get(&call) {
                return *value;
            }
            let value = self.any(sort);
            self.said.insert(call, value);
            (value, true)
        } else {
            let form = Form::Given(giver.clone(), Rc::clone(&args));
            self.values.value(form, sort)
        };
        if is_new {
            self.calls.entry(giver).or_default().push((args, value));
        }
        value
    }

    fn op_gives(&mut self, op: &str, args: &[Val], sort: SortId) -> Val {
        let sorts = args.iter().map(|arg| self.values.sort_of(*arg));
        let giver = Giver::Op(op.into(), sorts.chain([sort]).collect());
        self.given(giver, args.into(), sort)
    }

    // Terms.

    /// The names `term` reads from around it.
    fn free(&mut self, term: &'q Term) -> Rc<[&'q str]> {
        let at = std::ptr::from_ref(term);
        if let Some(free) = self.free.get(&at) {
            return Rc::clone(free);
        }
        let mut names: BTreeSet<&'q str> = BTreeSet::new();
        match term {
            Term::Var { name } => {
                names.insert(name);
            }
            Term::Let { name, value, then } => {
                names.extend(self.free(then).iter().filter(|free| *free != name));
                names.extend(self.free(value).iter());
            }
            Term::Loop {
                vars,
                over,
                when,
                then,
                ..
            } => {
                for inner in when.iter().chain(then) {
                    let bound = |free: &&&str| vars.iter().any(|var| var.name == **free);
                    names.extend(self.free(inner).iter().filter(|free| !bound(free)));
                }
                match over {
                    Over::Values { value, holds } => {
                        let free = self.free(holds);
                        names.extend(free.iter().filter(|free| **free != value.name));
                    }
                    Over::Members { of } => names.extend(self.free(of).iter()),
                    Over::Range { low, high } => {
                        names.extend(self.free(low).iter());
                        names.extend(self.free(high).iter());
                    }
                }
            }
            _ => {
                for inner in term.inside() {
                    names.extend(self.free(inner).iter());
                }
            }
        }
        let free: Rc<[&'q str]> = names.into_iter().collect();
        self.free.insert(at, Rc::clone(&free));
        free
    }

    fn key(&mut self, term: &'q Term, names: &Names<'q>) -> Key {
        let free = self.free(term);
        Key {
            term: std::ptr::from_ref(term),
            sorts: Rc::clone(&names.sorts),
            values: free.iter().map(|name| names.get(name)).collect(),
        }
    }

    /// The value of `term`.
    pub(crate) fn eval(&mut self, term: &'q Term, names: &Names<'q>) -> Val {
        if let Term::Var { name } = term {
            return names.get(name).unwrap_or_else(|| self.lost());
        }
        let key = self.key(term, names);
        if let Some(value) = self.read.get(&key) {
            return *value;
        }
        if self.nested >= NESTED {
            return self.lost();
        }
        self.nested += 1;
        let value = self.reads(term, names);
        self.nested -= 1;
        self.read.insert(key, value);
        value
    }

    /// The truth `term` is.
    pub(crate) fn holds(&mut self, term: &'q Term, names: &Names<'q>) -> Lit {
        let value = self.eval(term, names);
        self.lit(value)
    }

    /// The truth `term` is, which is read where a candidate rests on it.
    pub(crate) fn holds_later(&mut self, term: &'q Term, names: &Names<'q>) -> Lit {
        if !self.is_heavy(term) {
            return self.holds(term, names);
        }
        if let Term::Op { op, args } = term
            && let ("not", [inner]) = (op.as_str(), args.as_slice())
        {
            return !self.holds_later(inner, names);
        }
        let key = self.key(term, names);
        if self.read.contains_key(&key) {
            return self.holds(term, names);
        }
        if let Some(lit) = self.later.get(&key) {
            return *lit;
        }
        let lit = self.truths.open();
        let names = names.clone();
        let far = self.values.now;
        let later = Later { term, names, far };
        self.truths.stands_for(lit.var(), Stands::Later(later));
        self.later.insert(key, lit);
        lit
    }

    /// Whether reading `term` reads a body or a loop.
    fn is_heavy(&mut self, term: &'q Term) -> bool {
        let at = std::ptr::from_ref(term);
        if let Some(heavy) = self.heavy.get(&at) {
            return *heavy;
        }
        let heavy = match term {
            Term::Loop { .. } => true,
            Term::Call { of, .. } if self.has_body(of) => true,
            _ => term.inside().into_iter().any(|inner| self.is_heavy(inner)),
        };
        self.heavy.insert(at, heavy);
        heavy
    }

    fn has_body(&self, function: &str) -> bool {
        (self.functions.get(function)).is_some_and(|function| !function.is.is_empty())
    }

    /// The loop `term` is, under `names`, one with the loops right inside it
    /// where it says a thing `of_every` value.
    fn loop_of(
        &mut self,
        term: &'q Term,
        first: LoopTerm<'q>,
        names: &Names<'q>,
        of_every: bool,
    ) -> LoopId {
        let key = self.key(term, names);
        if let Some(at) = self.loop_at.get(&key) {
            return *at;
        }
        let mut nest = vec![first];
        let mut last = first;
        while of_every
            && let [then] = last.then
            && let Some(inner) = LoopTerm::of(then)
            && inner.what == LoopKind::Every
        {
            nest.push(inner);
            last = inner;
        }
        let at = LoopId(self.loops.len());
        let names = names.clone();
        self.loops.push(Loop { nest, names });
        self.loop_at.insert(key, at);
        at
    }

    fn reads(&mut self, term: &'q Term, names: &Names<'q>) -> Val {
        match term {
            Term::Truth { v } => {
                let lit = self.truths.always(*v);
                self.truth(lit)
            }
            Term::Num { v } => self.number(v),
            Term::Text { v } => {
                let sort = self.values.sort(Kind::Text);
                self.value(Form::Written(v.as_str().into()), sort)
            }
            Term::Atom { of, id } => {
                let sort = Sort::Opaque { name: of.clone() };
                let sort = self.values.read_sort(&sort, &names.sorts);
                self.value(Form::Written(id.as_str().into()), sort)
            }
            Term::Var { .. } => self.lost(),
            Term::Written { args, .. } if args.len() > WRITTEN => self.lost(),
            Term::Written { sort, args } => {
                let sort = self.values.read_sort(sort, &names.sorts);
                let of: Vec<SortId> = match *self.values.kind(sort) {
                    Kind::Map(key, held) => vec![key, held],
                    Kind::List(of) | Kind::Set(of) => vec![of],
                    _ => return self.lost(),
                };
                let step = of.len();
                let each = args.iter().zip(of.into_iter().cycle()).map(|(arg, of)| {
                    let member = self.eval(arg, names);
                    self.as_sort(member, of)
                });
                let each: Rc<[Val]> = each.collect();
                for member in each.iter().step_by(step) {
                    self.members.meet(self.values.sort_of(*member), *member);
                }
                self.value(Form::Members(each), sort)
            }
            Term::Make { arm, sort, args } => {
                let sort = self.values.read_sort(sort, &names.sorts);
                let of = self.values.part_sorts(sort, arm.nth as usize);
                if of.len() != args.len() {
                    return self.lost();
                }
                let parts = args.iter().zip(of).map(|(arg, of)| {
                    let part = self.eval(arg, names);
                    self.as_sort(part, of)
                });
                let parts = parts.collect();
                self.value(Form::Made(arm.nth as usize, parts), sort)
            }
            Term::Part { arm, nth, of, .. } => {
                let of = self.eval(of, names);
                self.part(of, arm.nth as usize, *nth)
                    .unwrap_or_else(|| self.lost())
            }
            Term::Is { arm, of } => {
                let of = self.eval(of, names);
                let lit = self.is_at(of, arm.nth as usize);
                self.truth(lit)
            }
            Term::Let { name, value, then } => {
                let value = self.eval(value, names);
                self.eval(then, &names.with(name, value))
            }
            Term::Choose { cases, .. } => self.choose(cases, names),
            Term::Call { of, sorts, args } => {
                let args: Rc<[Val]> = args.iter().map(|arg| self.eval(arg, names)).collect();
                let sorts = (sorts.iter())
                    .map(|sort| self.values.read_sort(sort, &names.sorts))
                    .collect();
                self.call(of, sorts, args)
            }
            Term::Loop { .. } => {
                let Some(one) = LoopTerm::of(term) else {
                    return self.lost();
                };
                self.loops(term, one, names)
            }
            Term::Op { op, args } => self.op(op, args, names),
        }
    }

    fn number(&mut self, written: &str) -> Val {
        let (over, under) = written.split_once('/').unwrap_or((written, "1"));
        let parts = over.parse().ok().zip(under.parse().ok());
        let Some(number) = parts.and_then(|(n, d)| Rational::of(n, d).ok()) else {
            return self.lost();
        };
        let kind = if written.contains('/') {
            Kind::Ratio
        } else {
            Kind::Int
        };
        let sort = self.values.sort(kind);
        self.value(Form::Number(number), sort)
    }

    /// The first of `cases` whose test holds, any value where none does.
    fn choose(&mut self, cases: &'q [Choice], names: &Names<'q>) -> Val {
        let is_truth = cases.iter().any(|case| self.says_truth(&case.then));
        let mut taken = Vec::new();
        let mut none_yet = self.truths.always(true);
        let mut last = None;
        for case in cases {
            let when = self.holds(&case.when, names);
            if self.truths.is_never(when) {
                continue;
            }
            let then = if is_truth {
                let lit = self.holds_later(&case.then, names);
                self.truth(lit)
            } else {
                self.eval(&case.then, names)
            };
            none_yet = self.truths.and(none_yet, !when);
            if self.truths.is_never(none_yet) {
                last = Some(then);
                break;
            }
            taken.push((when, then));
        }
        let last = match (last, taken.last()) {
            (Some(last), _) => last,
            (None, Some((_, then))) => {
                let sorts = taken.iter().map(|(_, then)| self.values.sort_of(*then));
                let ratio = |sort: &SortId| *self.values.kind(*sort) == Kind::Ratio;
                let sort = sorts.into_iter().find(ratio);
                self.any(sort.unwrap_or(self.values.sort_of(*then)))
            }
            (None, None) => self.lost(),
        };
        (taken.into_iter().rev()).fold(last, |other, (when, then)| self.either(when, then, other))
    }

    /// Whether `term` is a truth, by its form alone.
    fn says_truth(&self, term: &Term) -> bool {
        match term {
            Term::Truth { .. } | Term::Is { .. } => true,
            Term::Loop { what, .. } => matches!(what, LoopKind::Every | LoopKind::Some),
            Term::Op { op, .. } => matches!(
                op.as_str(),
                "and" | "or" | "implies" | "iff" | "not" | "eq" | "lt" | "le" | "member" | "subset"
            ),
            Term::Call { of, .. } => {
                (self.functions.get(of.as_str())).is_some_and(|of| of.gives == Sort::Truth)
            }
            Term::Let { then, .. } => self.says_truth(then),
            Term::Choose { cases, .. } => cases.iter().any(|case| self.says_truth(&case.then)),
            _ => false,
        }
    }

    fn call(&mut self, of: &str, sorts: Vec<SortId>, args: Rc<[Val]>) -> Val {
        let Some(function) = self.functions.get(of).copied() else {
            return self.lost();
        };
        let key = (Rc::from(of), sorts, args);
        if let Some(value) = self.called.get(&key) {
            return *value;
        }
        if self.steps() > self.most {
            return self.lost();
        }
        let (of, sorts, args) = key.clone();
        let with: SortNames = (function.sorts.iter().cloned())
            .zip(sorts.iter().copied())
            .collect();
        let args: Rc<[Val]> = (args.iter().zip(&function.takes))
            .map(|(arg, take)| {
                let sort = self.values.read_sort(&take.sort, &with);
                self.as_sort(*arg, sort)
            })
            .collect();
        let gives = self.values.read_sort(&function.gives, &with);
        let deep = self.deep.get(&of).copied().unwrap_or(0);
        let value = match function.is.as_slice() {
            [body] if deep < DEEP => {
                let takes = function.takes.iter().map(|take| take.name.as_str());
                let names = Names::of(with, takes.zip(args.iter().copied()));
                self.deep.insert(Rc::clone(&of), deep + 1);
                let value = self.eval(body, &names);
                self.deep.insert(of, deep);
                self.as_sort(value, gives)
            }
            _ => {
                for arg in &*args {
                    self.members.meet(self.values.sort_of(*arg), *arg);
                }
                let value = self.given(Giver::Function(of, sorts.into()), args, gives);
                self.members.meet(gives, value);
                value
            }
        };
        self.called.insert(key, value);
        value
    }

    // Loops.

    fn loops(&mut self, term: &'q Term, one: LoopTerm<'q>, names: &Names<'q>) -> Val {
        match one.what {
            LoopKind::Every | LoopKind::Some => {
                let lit = self.quantified(term, one, names);
                self.truth(lit)
            }
            LoopKind::Set | LoopKind::List => {
                let Some(of) = self.gives(one, names) else {
                    return self.lost();
                };
                let sort = self.values.sort(if one.what == LoopKind::Set {
                    Kind::Set(of)
                } else {
                    Kind::List(of)
                });
                let at = self.loop_of(term, one, names, false);
                self.value(Form::Image(at), sort)
            }
            LoopKind::Count => self.count(one, names).unwrap_or_else(|| {
                let sort = self.values.sort(Kind::Int);
                let many = self.comes_to(term, one, names, sort);
                self.is_tally(many);
                many
            }),
            LoopKind::Sum => match self.gives(one, names) {
                Some(sort) => self.comes_to(term, one, names, sort),
                None => self.lost(),
            },
            // One of no values has no value.
            LoopKind::Least | LoopKind::Greatest | LoopKind::First | LoopKind::Last => self.lost(),
        }
    }

    /// Whether what `one` says holds of every value, or of some.
    fn quantified(&mut self, term: &'q Term, one: LoopTerm<'q>, names: &Names<'q>) -> Lit {
        let some = one.what == LoopKind::Some;
        if let (Some((name, then)), Over::Members { of }) = (one.single(), one.over) {
            let over = self.eval(of, names);
            if let Some(each) = self.listed(over) {
                let mut said = Vec::with_capacity(each.len());
                for (there, member) in each {
                    let names = names.with(name, member);
                    let there = self.all_hold(there, one.when, &names);
                    if self.truths.is_never(there) {
                        continue;
                    }
                    let then = self.holds(then, &names);
                    said.push(if some {
                        self.truths.and(there, then)
                    } else {
                        self.truths.implies(there, then)
                    });
                }
                return if some {
                    self.truths.any(said)
                } else {
                    self.truths.all(said)
                };
            }
        }
        let at = self.loop_of(term, one, names, !some);
        let lit = self.fact(if some {
            Said::None(at)
        } else {
            Said::Every(at)
        });
        if some { !lit } else { lit }
    }

    /// `there`, and each of `when` too.
    pub(crate) fn all_hold(&mut self, there: Lit, when: &'q [Term], names: &Names<'q>) -> Lit {
        when.iter().fold(there, |there, one| {
            if self.truths.is_never(there) {
                return there;
            }
            let one = self.holds(one, names);
            self.truths.and(there, one)
        })
    }

    /// How many of the members of what `one` ranges over it counts, where
    /// they are written out.
    fn count(&mut self, one: LoopTerm<'q>, names: &Names<'q>) -> Option<Val> {
        let ((name, then), Over::Members { of }) = (one.single()?, one.over) else {
            return None;
        };
        let over = self.eval(of, names);
        let each = self.counted(over)?;
        let each = (each.into_iter())
            .map(|(there, member)| {
                let names = names.with(name, member);
                let there = self.all_hold(there, one.when, &names);
                let then = self.holds(then, &names);
                self.truths.and(there, then)
            })
            .collect::<Vec<Lit>>();
        Some(self.how_many(&each))
    }

    /// The members of `of` with where each is one, as often as `of` has it,
    /// where they are written out and few.
    fn counted(&mut self, of: Val) -> Option<Vec<(Lit, Val)>> {
        let has_once = matches!(self.values.kind_of(of), Kind::Set(_))
            || matches!(self.values.form(of), Form::Op(op, _) if &**op == "dedupe");
        if !has_once && !self.repeats(of) {
            return None;
        }
        let each = self.listed(of).filter(|each| each.len() <= COUNTED)?;
        if !has_once {
            return Some(each);
        }
        let mut once: Vec<(Lit, Val)> = Vec::with_capacity(each.len());
        for (there, member) in each {
            let mut first = there;
            for (before, other) in once.clone() {
                let same = self.same(member, other);
                let again = self.truths.and(before, same);
                first = self.truths.and(first, !again);
            }
            once.push((first, member));
        }
        Some(once)
    }

    /// Whether a list written out as `of` is has each member as often as it
    /// is written.
    fn repeats(&self, of: Val) -> bool {
        let (mut seen, mut todo) = (HashSet::new(), vec![of]);
        while let Some(of) = todo.pop() {
            if !seen.insert(of) {
                continue;
            }
            match self.values.form(of) {
                Form::Members(_) => {}
                Form::Op(op, args) if &**op == "concat" => todo.extend(args.iter()),
                Form::Either(_, then, other) => todo.extend([*then, *other]),
                _ => return false,
            }
        }
        true
    }

    /// Says that `many`, which is how many things there are, is not under
    /// nought: whether that is new of it.
    fn is_tally(&mut self, many: Val) -> bool {
        let sort = self.values.sort_of(many);
        let nought = self.value(Form::Number(Rational::from(0)), sort);
        let under = self.is_under(many, nought);
        let is_new = self.truths.known(under).is_none();
        if is_new {
            self.truths.state(&[!under]);
        }
        is_new
    }

    /// How many of `each` hold.
    fn how_many(&mut self, each: &[Lit]) -> Val {
        // Whether just so many of those passed hold, by how many.
        let mut just = vec![self.truths.always(true)];
        for one in each {
            let never = self.truths.always(false);
            let mut next = Vec::with_capacity(just.len() + 1);
            for many in 0..=just.len() {
                let here = just.get(many).copied().unwrap_or(never);
                let before = many.checked_sub(1).map_or(never, |many| just[many]);
                next.push(self.truths.either(*one, before, here));
            }
            just = next;
        }
        let int = self.values.sort(Kind::Int);
        let mut found = None;
        for (many, is) in (0_i128..).zip(just) {
            let many = self.value(Form::Number(Rational::from(many)), int);
            found = Some(match found {
                None => many,
                Some(other) => self.either(is, many, other),
            });
        }
        found.unwrap_or_else(|| self.lost())
    }

    /// The sort of what `one` gives of each value.
    fn gives(&mut self, one: LoopTerm<'q>, names: &Names<'q>) -> Option<SortId> {
        let mut names = names.clone();
        for var in one.vars {
            let sort = self.values.read_sort(&var.sort, &names.sorts);
            let any = self.any(sort);
            names = names.with(&var.name, any);
        }
        let value = self.eval(one.then.first()?, &names);
        Some(self.values.sort_of(value))
    }

    /// What the loop `one` comes to, of which only that it is one value of
    /// `sort` is known.
    fn comes_to(
        &mut self,
        term: &'q Term,
        one: LoopTerm<'q>,
        names: &Names<'q>,
        sort: SortId,
    ) -> Val {
        let at = self.loop_of(term, one, names, false);
        let of = self.values.sort(Kind::Opaque("a loop".into()));
        let read = self.value(Form::Image(at), of);
        self.op_gives(&format!("the {:?} of", one.what), &[read], sort)
    }

    // Operations.

    fn op(&mut self, op: &str, args: &'q [Term], names: &Names<'q>) -> Val {
        if let ("and" | "or" | "implies", [a, b]) = (op, args) {
            let first = self.holds_later(a, names);
            // Each is a truth that one side can settle alone.
            let (first, settles) = match op {
                "and" => (first, false),
                "or" => (first, true),
                _ => (!first, true),
            };
            if self.truths.known(first) == Some(settles) {
                return self.truth(first);
            }
            let second = self.holds_later(b, names);
            let lit = if settles {
                self.truths.or(first, second)
            } else {
                self.truths.and(first, second)
            };
            return self.truth(lit);
        }
        let args: Vec<Val> = args.iter().map(|arg| self.eval(arg, names)).collect();
        // A quotient by nought has no value.
        let nought = Rational::from(0);
        let is_sure = |by: &Val| matches!(self.values.form(*by), Form::Number(by) if *by != nought);
        if op == "div" && !args.get(1).is_some_and(is_sure) {
            return self.lost();
        }
        if let Some(lit) = self.says(op, &args) {
            return self.truth(lit);
        }
        if let Some(made) = self.makes(op, &args) {
            return made;
        }
        match self.op_sort(op, &args) {
            Some(sort) => self.op_gives(op, &args, sort),
            None => self.lost(),
        }
    }

    /// The truth `op` is of `args`, where it is one that is read.
    fn says(&mut self, op: &str, args: &[Val]) -> Option<Lit> {
        Some(match (op, args) {
            ("not", [a]) => !self.lit(*a),
            ("iff", [a, b]) => {
                let (a, b) = (self.lit(*a), self.lit(*b));
                self.truths.iff(a, b)
            }
            ("eq", [a, b]) => {
                let (a, b) = self.alike(*a, *b);
                self.same(a, b)
            }
            ("member", [member, of]) => self.is_member(*member, *of),
            ("subset", [a, b]) if self.member_sort(*a).is_some() => self.is_within(*a, *b),
            ("lt" | "le", [a, b]) if self.is_number(*a) && self.is_number(*b) => {
                let (a, b) = self.alike(*a, *b);
                if op == "lt" {
                    self.is_under(a, b)
                } else {
                    !self.is_under(b, a)
                }
            }
            _ => return None,
        })
    }

    fn is_number(&self, value: Val) -> bool {
        self.values.kind_of(value).is_number()
    }

    /// The value `op` makes of `args`, where it is one read by its parts or
    /// its members.
    fn makes(&mut self, op: &str, args: &[Val]) -> Option<Val> {
        let first = *args.first()?;
        let sort = match (op, self.values.kind_of(first).clone()) {
            ("lookup", Kind::Map(..)) => {
                let (there, held) = self.held_at(first, *args.get(1)?);
                let sort = self.values.sort_of(held);
                let sort = self.values.optional(sort);
                let none = self.value(Form::Made(0, [].into()), sort);
                let some = self.value(Form::Made(SOME, [held].into()), sort);
                return Some(self.either(there, some, none));
            }
            ("length", _) => {
                // A collection's length is asked of an arm that holds it.
                let of = match self.values.form(first) {
                    Form::Made(_, parts) if parts.len() == 1 => parts[0],
                    _ => first,
                };
                if let Some(each) = self.counted(of) {
                    let each: Vec<Lit> = each.into_iter().map(|(there, _)| there).collect();
                    return Some(self.how_many(&each));
                }
                let int = self.values.sort(Kind::Int);
                let length = self.op_gives(op, &[of], int);
                if self.is_tally(length) && self.member_sort(of).is_some() {
                    let none = self.fact(Said::NoMembers(of));
                    let nought = self.value(Form::Number(Rational::from(0)), int);
                    let is_nought = self.same(length, nought);
                    self.truths.ask(vec![!none, is_nought]);
                    self.truths.ask(vec![none, !is_nought]);
                }
                return Some(length);
            }
            ("inter" | "without", Kind::Set(_)) | ("dedupe" | "take" | "drop", Kind::List(_)) => {
                self.values.sort_of(first)
            }
            ("union", Kind::Set(_)) | ("concat", Kind::List(_)) => {
                let sorts = (
                    self.values.sort_of(first),
                    self.values.sort_of(*args.get(1)?),
                );
                match self.values.wider(sorts.0, sorts.1) {
                    Some(sort) => sort,
                    None => return Some(self.lost()),
                }
            }
            ("keys", Kind::Map(key, _)) => self.values.sort(Kind::Set(key)),
            ("values", Kind::Map(_, held)) => self.values.sort(Kind::List(held)),
            ("entries", Kind::Map(key, held)) => {
                let pair = self.values.pair(key, held);
                self.values.sort(Kind::Set(pair))
            }
            ("set_of", Kind::List(of)) => self.values.sort(Kind::Set(of)),
            ("union_all" | "flatten", Kind::List(of) | Kind::Set(of)) => {
                let (Kind::List(of) | Kind::Set(of)) = *self.values.kind(of) else {
                    return None;
                };
                self.values.sort(if op == "flatten" {
                    Kind::List(of)
                } else {
                    Kind::Set(of)
                })
            }
            _ => return None,
        };
        Some(self.value(Form::Op(op.into(), args.into()), sort))
    }

    /// Two values of one sort: a whole number is read as a ratio where the
    /// other is one.
    pub(crate) fn alike(&mut self, a: Val, b: Val) -> (Val, Val) {
        let (left, right) = (self.values.sort_of(a), self.values.sort_of(b));
        let (a, b) = (self.as_sort(a, right), self.as_sort(b, left));
        if self.values.sort_of(a) != self.values.sort_of(b) {
            self.unread = true;
        }
        (a, b)
    }

    /// `value`, read as a ratio where it is a whole number that stands for
    /// one of `sort`.
    pub(crate) fn as_sort(&mut self, value: Val, sort: SortId) -> Val {
        if *self.values.kind_of(value) != Kind::Int || *self.values.kind(sort) != Kind::Ratio {
            return value;
        }
        if let Some(ratio) = self.ratios.get(&value) {
            return *ratio;
        }
        let ratio = match *self.values.form(value) {
            Form::Number(number) => self.value(Form::Number(number), sort),
            Form::Either(test, then, other) => {
                let (then, other) = (self.as_sort(then, sort), self.as_sort(other, sort));
                self.either(test, then, other)
            }
            _ => self.op_gives(crate::equal::RATIO, &[value], sort),
        };
        self.ratios.insert(value, ratio);
        ratio
    }

    /// The sort of what `op` gives of `args`, of which nothing else is read.
    fn op_sort(&mut self, op: &str, args: &[Val]) -> Option<SortId> {
        let first = args.first().map(|first| self.values.sort_of(*first));
        let kind = match op {
            "lines" | "whole_part" => Kind::Int,
            "add" | "sub" | "mul" | "neg" | "abs" => {
                let is_ratio = |arg: &Val| *self.values.kind_of(*arg) == Kind::Ratio;
                if args.iter().any(is_ratio) {
                    Kind::Ratio
                } else {
                    Kind::Int
                }
            }
            "div" => Kind::Ratio,
            "lt" | "le" | "starts_with" | "ends_with" | "contains" | "under" | "plain"
            | "absolute" => Kind::Truth,
            "concat" | "trim" | "trim_end" | "head" | "tail" | "lower" | "decimal"
            | "path_text" | "parent" | "extension" | "base_name" | "stem" | "join_path" => {
                Kind::Text
            }
            "split" | "split_lines" | "paragraphs" | "words" | "chars" => {
                Kind::List(self.values.sort(Kind::Text))
            }
            "range" => Kind::Set(self.values.sort(Kind::Int)),
            "insert_at" | "replace_at" => {
                let of = self.member_sort(*args.first()?);
                return first.filter(|_| of == args.get(2).map(|put| self.values.sort_of(*put)));
            }
            "ordered_union" => {
                let other = args.get(1).map(|other| self.values.sort_of(*other));
                return first.filter(|_| first == other);
            }
            "zip" => {
                let of = |value: Option<&Val>| match self.values.kind_of(*value?) {
                    Kind::List(of) => Some(*of),
                    _ => None,
                };
                let (a, b) = (of(args.first())?, of(args.get(1))?);
                Kind::List(self.values.pair(a, b))
            }
            "split_once" => {
                let text = self.values.sort(Kind::Text);
                let pair = self.values.pair(text, text);
                return Some(self.values.optional(pair));
            }
            "parse_decimal" | "index" => {
                let of = if op == "index" {
                    Kind::Int
                } else {
                    Kind::Ratio
                };
                let of = self.values.sort(of);
                return Some(self.values.optional(of));
            }
            "first" | "nth" | "median" => {
                let Kind::List(of) = *self.values.kind(first?) else {
                    return None;
                };
                return Some(self.values.optional(of));
            }
            _ => return None,
        };
        Some(self.values.sort(kind))
    }

    /// The calls in what `one` says whose arguments are names it binds, by
    /// which of `bound` each is: those of functions with no body, and where
    /// `one` is of any value of a sort those of operations nothing is read of.
    pub(crate) fn calls_in(
        &mut self,
        one: LoopTerm<'q>,
        bound: &[&'q str],
        sorts: &SortNames,
    ) -> Vec<Named> {
        let of_any = matches!(one.over, Over::Values { .. });
        let mut found: Vec<Named> = Vec::new();
        let mut todo: Vec<&Term> = one.when.iter().chain(one.then).collect();
        while let Some(term) = todo.pop() {
            let call = match term {
                Term::Call {
                    of,
                    sorts: at,
                    args,
                } if !self.has_body(of) => {
                    let at = at.iter().map(|sort| self.values.read_sort(sort, sorts));
                    Some((
                        Called::Giver(Giver::Function(of.as_str().into(), at.collect())),
                        args,
                    ))
                }
                Term::Op { op, args } if of_any && is_open(op) => {
                    Some((Called::Op(op.as_str().into()), args))
                }
                _ => None,
            };
            if let Some((of, args)) = call {
                let named = |arg: &Term| match arg {
                    Term::Var { name } => bound.iter().position(|bound| bound == name),
                    // A length is asked of an arm that holds its collection.
                    Term::Make { args, .. } => match args.as_slice() {
                        [Term::Var { name }] => bound.iter().position(|bound| bound == name),
                        _ => None,
                    },
                    _ => None,
                };
                let args: Vec<Option<usize>> = args.iter().map(named).collect();
                let one = Named { of, args };
                if one.args.iter().any(Option::is_some) && !found.contains(&one) {
                    found.push(one);
                }
            }
            todo.extend(term.inside());
        }
        found
    }
}

/// Whether `op` gives a value of which nothing is read but what it is of.
fn is_open(op: &str) -> bool {
    !matches!(
        op,
        "and"
            | "or"
            | "implies"
            | "iff"
            | "not"
            | "eq"
            | "lt"
            | "le"
            | "add"
            | "sub"
            | "member"
            | "subset"
            | "lookup"
            | "union"
            | "inter"
            | "without"
            | "concat"
            | "dedupe"
            | "take"
            | "drop"
            | "keys"
            | "values"
            | "entries"
            | "set_of"
            | "union_all"
            | "flatten"
    )
}
