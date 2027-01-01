//! What the goals of each declaration rest on. That what a text passes on and gives is of its
//! type, and what a rule, a law or a definition says, are each shown by goals of their own, so
//! another goal may take one as shown, but for one that rests on what that goal shows.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use fair_names::symbols::{Callable, Group as _, OfHolder as _, OpId, RuleId, Sym};
use fair_terms::{
    Atom, Callee, FieldSource, Form, LawHead, LocalRef, Operation, ReadBy, TermRef, Terms,
};
use fair_types::kind::TyId;

use super::Modelled;
use super::applied::HasAttrs as _;
use super::declared::kind;
use crate::form::{BodyKey, Valued};

/// What a goal of a declaration shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GoalOf {
    /// That a value its text passes on or gives is of its type.
    Types(Sym),
    /// That it, a definition, keeps what the op it defines promises.
    Promise(Sym),
    /// What it says, a rule or a law, or that some value meets what is stated of it.
    Claim(Sym),
}

impl GoalOf {
    /// The declaration symbol this goal belongs to.
    #[must_use]
    pub const fn sym(self) -> Sym {
        match self {
            GoalOf::Types(sym) | GoalOf::Promise(sym) | GoalOf::Claim(sym) => sym,
        }
    }
}

/// A declaration, as what a goal rests on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum On {
    /// That each value its text passes on and gives is of its type.
    Types(Sym),
    /// What it says, or promises, that a goal shows.
    Says(Sym),
    /// All that a goal is given where it reads it. What is only stated, as a contract is,
    /// comes with it, and is none of what a goal shows.
    Read(Sym),
}

/// The circles of what rests on each other, each before all that it rests on.
#[derive(Debug, Default)]
pub(super) struct Circles {
    /// The place of the circle that each is in.
    places: BTreeMap<On, usize>,
    /// The places of the circles that each circle rests on itself.
    next: Vec<BTreeSet<usize>>,
    /// The places of the circles that rest on each, at any depth.
    resting: Vec<OnceLock<BTreeSet<usize>>>,
    /// The places of the circles that a const, a declared value or a default is in.
    by_values: BTreeSet<usize>,
    /// The declarations that rest on each other in any way.
    beside: Vec<Vec<Sym>>,
    /// The place in `beside` of each.
    besides: BTreeMap<Sym, usize>,
}

impl Circles {
    pub(super) fn of(model: &Modelled) -> Circles {
        let on = Edges::of(model).0;
        let mut circles = Circles::default();
        for (place, circle) in on.circles().into_iter().enumerate() {
            if circle.iter().any(|one| Valued::of(one.sym()).is_some()) {
                circles.by_values.insert(place);
            }
            circles
                .places
                .extend(circle.into_iter().map(|one| (one, place)));
        }
        let of = |one: &On| circles.places.get(one).copied();
        let count = circles.places.values().max().map_or(0, |last| last + 1);
        let mut next = vec![BTreeSet::new(); count];
        for (from, each) in &on.0 {
            if let Some(from) = of(from)
                && let Some(next) = next.get_mut(from)
            {
                next.extend(each.iter().filter_map(of).filter(|to| *to != from));
            }
        }
        circles.next = next;
        circles.resting = vec![OnceLock::new(); count];
        let mut whole = Graph::default();
        for (from, each) in &on.0 {
            for to in each {
                whole.add(from.sym(), to.sym());
            }
        }
        circles.beside = whole.circles();
        let each = circles.beside.iter().enumerate();
        circles.besides = each
            .flat_map(|(place, circle)| circle.iter().map(move |of| (*of, place)))
            .collect();
        circles
    }

    /// Whether that each value of the text of `of` is of its type rests on nothing that `goal`
    /// shows.
    pub(super) fn are_types_apart(&self, of: Sym, goal: GoalOf) -> bool {
        let on = match goal {
            GoalOf::Types(on) => On::Types(on),
            GoalOf::Promise(on) => On::Says(on),
            // What is stated is asked where it is read, and what a goal shows is read there too.
            GoalOf::Claim(on) => On::Read(on),
        };
        let place = |one| self.places.get(&one).copied();
        let (Some(of), Some(on)) = (place(On::Types(of)), place(on)) else {
            return false;
        };
        // Each circle is before all that it rests on.
        of > on || (of != on && !self.resting_on(on).contains(&of))
    }

    fn resting_on(&self, on: usize) -> &BTreeSet<usize> {
        static NONE: BTreeSet<usize> = BTreeSet::new();
        let found = || self.resting_on_any(BTreeSet::from([on]));
        (self.resting.get(on)).map_or(&NONE, |known| known.get_or_init(found))
    }

    /// Each of `found` and each circle that rests on one of them.
    fn resting_on_any(&self, mut found: BTreeSet<usize>) -> BTreeSet<usize> {
        let last = found.last().copied().unwrap_or_default();
        for (place, next) in self.next.iter().enumerate().take(last).rev() {
            if !next.is_disjoint(&found) {
                found.insert(place);
            }
        }
        found
    }

    /// Whether what a rule says rests on that each value of a text in `of` is of its type.
    pub(super) fn says_by_types(&self, of: &BTreeSet<Sym>) -> impl Fn(RuleId) -> bool + use<'_> {
        let of = of.iter().filter_map(|of| self.places.get(&On::Types(*of)));
        let resting = self.resting_on_any(of.copied().collect());
        move |rule| {
            let says = self.places.get(&On::Says(rule.symbol()));
            says.is_none_or(|says| resting.contains(says))
        }
    }

    /// Whether that each value of the text of `of` is of its type comes back to itself, where
    /// it does, through no value that is read with no call. A rule or a law on the way back is
    /// shown with none of it, as [`Self::are_types_apart`] says, so only calls are left.
    pub(super) fn are_types_by_calls(&self, of: Sym) -> bool {
        (self.places.get(&On::Types(of))).is_some_and(|place| !self.by_values.contains(place))
    }

    /// Each declaration that `of` rests on in some way and that rests on `of` in some way.
    pub(super) fn beside(&self, of: Sym) -> &[Sym] {
        let circle = self.besides.get(&of).and_then(|at| self.beside.get(*at));
        circle.map_or_default(Vec::as_slice)
    }
}

impl On {
    const fn sym(self) -> Sym {
        match self {
            On::Types(of) | On::Says(of) | On::Read(of) => of,
        }
    }
}

/// What each rests on, one step at a time.
#[derive(Debug)]
struct Graph<T>(BTreeMap<T, BTreeSet<T>>);

impl<T> Default for Graph<T> {
    fn default() -> Self {
        Graph(BTreeMap::new())
    }
}

impl<T: Copy + Ord> Graph<T> {
    fn add(&mut self, from: T, to: T) {
        self.0.entry(from).or_default().insert(to);
    }

    /// The circles of what rests on each other, each before all that it rests on.
    fn circles(&self) -> Vec<Vec<T>> {
        let mut by = Graph::default();
        for (from, each) in &self.0 {
            for to in each {
                by.add(*to, *from);
            }
        }
        let mut order = self.walked(self.0.keys().copied(), &mut BTreeSet::new());
        order.reverse();
        let mut seen = BTreeSet::new();
        let circles = order
            .into_iter()
            .map(|start| by.walked([start], &mut seen))
            .filter(|circle| !circle.is_empty());
        circles.collect()
    }

    /// Each of `starts` and all that it reaches, but for what is `seen`, each after what it
    /// reaches first.
    fn walked(&self, starts: impl IntoIterator<Item = T>, seen: &mut BTreeSet<T>) -> Vec<T> {
        let mut done = Vec::new();
        for start in starts {
            let mut open = vec![(start, false)];
            while let Some((one, is_left)) = open.pop() {
                if is_left {
                    done.push(one);
                } else if seen.insert(one) {
                    open.push((one, true));
                    let each = self.0.get(&one).into_iter().flatten();
                    open.extend(each.map(|next| (*next, false)));
                }
            }
        }
        done
    }
}

/// What each declaration rests on, as the goals of the design are asked.
#[derive(Default)]
struct Edges(
    Graph<On>,
    /// Each whose text owes that a value is of its type, which goals show.
    BTreeSet<Sym>,
);

impl Edges {
    fn of(model: &Modelled) -> Edges {
        let mut on = Edges::default();
        on.texts(model);
        on.promised(model);
        on.stated(model);
        on.laws(model);
        on
    }

    fn add(&mut self, from: On, to: On) {
        self.0.add(from, to);
    }

    /// That the text of `of` reads `read`. Its goals are given what is stated and shown of
    /// `read`. A text with no goal rests on the types of what it reads alone.
    fn reads(&mut self, of: Sym, read: Sym) {
        self.add(On::Types(of), On::Types(read));
        self.add(On::Read(of), On::Read(read));
        if self.1.contains(&of) {
            self.add(On::Types(of), On::Read(read));
        }
    }

    /// What each text reads, with the conditions of the types in it and in each signature.
    fn texts(&mut self, model: &Modelled) {
        let signed = model.signed();
        let texts = model.bodies().every::<BodyKey>();
        let texts = texts.filter_map(|(key, body)| {
            let terms = body.built();
            let owner = owner_of(key, terms)?;
            // An answer stated of a function is read by the goal that asks it alone.
            let is_an_answer = matches!(key, BodyKey::Attribute(_)) && is_open(model, owner);
            // What it leaves in each place is asked too.
            let is_a_frame = matches!(
                key,
                BodyKey::Effect(_)
                    | BodyKey::MethodFrame(_)
                    | BodyKey::Frame(_)
                    | BodyKey::Transition(_)
            );
            if !is_an_answer && (is_a_frame || terms.owed().next().is_some()) {
                self.1.insert(owner);
            }
            Some((owner, terms, is_an_answer))
        });
        let texts: Vec<_> = texts.collect();
        let mut types: BTreeMap<Sym, BTreeSet<TyId>> = BTreeMap::new();
        for (owner, terms, is_an_answer) in texts {
            let (read, of) = read_in(model, terms);
            let owed = terms.owed();
            let owed = owed.map(|owed| signed.shapes().refine_owner(owed.ask.refine));
            for read in read.into_iter().chain(owed) {
                if is_an_answer {
                    self.add(On::Says(owner), On::Read(read));
                } else {
                    self.reads(owner, read);
                }
            }
            types.entry(owner).or_default().extend(of);
        }
        let sigs = signed.sigs();
        for sym in signed.names().symbols().every_id() {
            let of = types.entry(sym).or_default();
            let called = Callable::of(sym).map(Callee::from);
            if let Some(Ok(sig)) = called.map(|called| called.sig(sigs)) {
                of.extend(sig.takes(sigs).into_iter().chain(sig.gives()));
            } else if let Some(Ok(sig)) = OpId::of(sym).map(|op| sigs.of(op)) {
                of.extend(sig.inputs.iter().map(|input| input.value.ty));
                of.extend(sig.result.iter().map(|result| result.ty));
            }
        }
        let mut asked: BTreeMap<TyId, Vec<Sym>> = BTreeMap::new();
        for (of, types) in types {
            self.add(On::Read(of), On::Types(of));
            self.add(On::Says(of), On::Read(of));
            for ty in types {
                let each = asked.entry(ty).or_insert_with(|| {
                    let asks = signed.asks(ty).into_iter();
                    asks.map(|ask| signed.shapes().refine_owner(ask.refine))
                        .collect()
                });
                for read in each {
                    self.reads(of, *read);
                }
            }
        }
    }

    /// The rules that show each by its `via holds_by`, what an op promises with each definition
    /// that keeps it, and each rule that a call assumes.
    fn promised(&mut self, model: &Modelled) {
        let carrying = model.applied().carrying(model.vocab().holds_by);
        for of in carrying.filter_map(Sym::of_holder) {
            for rule in model.declaration(of).holds_by() {
                self.add(On::Says(of), On::Says(rule.sym()));
                // Beside a stated answer they show that answer.
                if self.1.contains(&of) && !is_open(model, of) {
                    self.add(On::Types(of), On::Says(rule.sym()));
                }
            }
        }
        for answer in model.every::<kind::Answer>() {
            if let Some(op) = answer.op() {
                self.add(On::Types(op.sym()), On::Types(answer.sym()));
                self.add(On::Read(op.sym()), On::Says(answer.sym()));
                self.add(On::Read(answer.sym()), On::Says(answer.sym()));
                self.add(On::Says(answer.sym()), On::Read(op.sym()));
            }
        }
        for (by, promises) in model.promises() {
            // An induction takes the rules of its recursion at shorter values.
            let recursion = (by.callable()).map_or_default(|of| model.recursion_scc(of));
            let recursion = recursion.into_iter().map(ReadBy::from);
            let beside: Vec<_> = recursion.flat_map(|of| model.inductive_rules(of)).collect();
            for one in promises {
                let rule = one.rule.symbol();
                self.reads(rule, Sym::from(*by));
                if one.at_calls().is_some() {
                    self.add(On::Read(Sym::from(*by)), On::Read(rule));
                }
                for beside in &beside {
                    self.add(On::Says(rule), On::Says(beside.symbol()));
                }
            }
        }
    }

    /// What is stated of what no body gives, which a goal that reads it is given. What an op
    /// with no body promises is given at the calls of the op alone.
    fn stated(&mut self, model: &Modelled) {
        for rule in model.every::<kind::Rule>() {
            if rule.given_law().is_some() {
                for of in rule.says_of() {
                    self.add(On::Read(of), On::Read(rule.sym()));
                }
            }
        }
        let callables = model.signed().names().symbols().every_id();
        for by in callables.filter_map(Callable::of) {
            if matches!(by, Callable::Method(_)) || !model.is_left_open(by.symbol()) {
                continue;
            }
            let rules = (model.promised(ReadBy::from(by))).map(|(rule, _)| rule);
            let said = rules.flat_map(|rule| model.handle::<kind::Rule>(rule).says_of());
            let body = model.bodies().sound(by).into_iter();
            let read = model.given_reads(body.flat_map(|body| body.roots()), false);
            for of in said.chain(read) {
                self.add(On::Read(of), On::Read(by.symbol()));
            }
        }
    }

    /// Each law, which a goal is given where it reads a call that the law is found by.
    fn laws(&mut self, model: &Modelled) {
        let mut always = BTreeSet::new();
        for law in model.law_marked_fns() {
            let Some(body) = model.bodies().sound(*law) else {
                continue;
            };
            let law = On::Says(law.symbol());
            for (head, _) in body.root().law_triggers(&body.params()) {
                if let LawHead::Call(of) = head {
                    self.add(On::Read(of.symbol()), law);
                } else {
                    always.insert(law);
                }
            }
        }
        let owing = &self.1;
        for (from, on) in &mut self.0.0 {
            if !matches!(from, On::Types(of) if !owing.contains(of)) {
                on.extend(&always);
            }
        }
    }
}

/// The declaration that `terms`, the body `key`, is part of the text of.
pub(super) fn owner_of(key: BodyKey, terms: &Terms) -> Option<Sym> {
    match key {
        BodyKey::Attribute(site) => Sym::of_holder(site.on),
        _ => Some(terms.owner()),
    }
}

/// Whether `of` is a function or a definition whose value no body gives.
fn is_open(model: &Modelled, of: Sym) -> bool {
    Callable::of(of).is_some() && model.is_left_open(of)
}

/// Each declaration that `terms` call or read, and each type their terms and locals are of.
fn read_in(model: &Modelled, terms: &Terms) -> (BTreeSet<Sym>, BTreeSet<TyId>) {
    let sigs = model.signed().sigs();
    let mut read = BTreeSet::new();
    let mut types: BTreeSet<TyId> = terms.locals().map(LocalRef::ty).collect();
    for term in terms.roots().flat_map(TermRef::descendants) {
        types.extend(term.types());
        match term.form() {
            Form::Call(callee, ..) => {
                read.insert(callee.read_by(sigs).map_or(callee.symbol(), Sym::from));
            }
            Form::Atom(Atom::Const(of)) => {
                read.insert(of.symbol());
            }
            Form::Atom(Atom::Value(of)) => {
                read.insert(of.symbol());
            }
            Form::Op(Operation::Make { fields, .. }) => {
                let default = |(field, from): &(_, FieldSource<_>)| {
                    matches!(from, FieldSource::Default | FieldSource::Inherited(_))
                        .then_some(Sym::from(*field))
                };
                read.extend(fields.iter().filter_map(default));
            }
            _ => {}
        }
    }
    (read, types)
}
