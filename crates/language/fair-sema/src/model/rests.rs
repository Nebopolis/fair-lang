//! What the goals of each declaration rest on. The type of what a body gives, a rule and a law
//! are each shown by goals of their own, so another goal may take one as shown, but for one that
//! rests on what that goal shows.

use std::collections::{BTreeMap, BTreeSet};

use fair_names::symbols::{Callable, Group as _, OfHolder as _, OpId, Sym};
use fair_terms::{
    Atom, Callee, FieldSource, Form, LawHead, LocalRef, Operation, ReadBy, TermRef, Terms,
};
use fair_types::kind::TyId;

use super::Modelled;
use super::applied::HasAttrs as _;
use super::declared::kind;
use crate::form::{BodyKey, Valued};

/// A declaration, as what a goal rests on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum On {
    /// What its own goals show, or what is stated of it that none does.
    Shown(Sym),
    /// A call or a read of it, which brings what is stated of it elsewhere too.
    Read(Sym),
}

/// The circles of declarations that rest on each other, each before all that it rests on.
#[derive(Debug, Default)]
pub(super) struct Circles {
    each: Vec<Vec<Sym>>,
    /// The place of the circle that each declaration is in.
    places: BTreeMap<Sym, usize>,
    /// The places of the circles that a const, a declared value or a default is in.
    by_values: BTreeSet<usize>,
}

impl Circles {
    pub(super) fn of(model: &Modelled) -> Circles {
        let on = Edges::of(model);
        let mut by = Edges::default();
        for (from, each) in &on.0 {
            for to in each {
                by.add(*to, *from);
            }
        }
        let mut order = on.walked(on.0.keys().copied(), &mut BTreeSet::new());
        order.reverse();
        let mut seen = BTreeSet::new();
        let mut circles = Circles::default();
        for start in order {
            let place = circles.each.len();
            let circle = by.walked([start], &mut seen).into_iter();
            let shown = circle.filter_map(|one| match one {
                On::Shown(of) => Some(of),
                On::Read(_) => None,
            });
            let circle: Vec<Sym> = shown.collect();
            circles.places.extend(circle.iter().map(|of| (*of, place)));
            if circle.iter().any(|of| Valued::of(*of).is_some()) {
                circles.by_values.insert(place);
            }
            circles.each.push(circle);
        }
        circles
    }

    /// Whether what the goals of `of` show rests on nothing that those of `on` show, where these
    /// read `of`.
    pub(super) fn are_apart(&self, of: Sym, on: Sym) -> bool {
        self.places.get(&of) > self.places.get(&on)
    }

    /// Whether what the goals of `of` show comes back to itself through no value that is read
    /// with no call. A rule or a law on the way back is shown with none of it, as
    /// [`Self::are_apart`] says, so only calls are left.
    pub(super) fn is_by_calls(&self, of: Sym) -> bool {
        (self.places.get(&of)).is_some_and(|place| !self.by_values.contains(place))
    }

    /// Each declaration in the circle of `of`.
    pub(super) fn beside(&self, of: Sym) -> &[Sym] {
        let circle = self.places.get(&of).and_then(|at| self.each.get(*at));
        circle.map_or_default(Vec::as_slice)
    }
}

/// What each rests on, one step at a time.
#[derive(Default)]
struct Edges(BTreeMap<On, BTreeSet<On>>);

impl Edges {
    fn of(model: &Modelled) -> Edges {
        let mut on = Edges::default();
        on.bodies(model);
        on.promised(model);
        on.stated(model);
        on.laws(model);
        on
    }

    fn add(&mut self, from: On, to: On) {
        self.0.entry(from).or_default().insert(to);
    }

    /// That what is shown of `of` rests on a read of `read`.
    fn reads(&mut self, of: Sym, read: Sym) {
        self.add(On::Shown(of), On::Read(read));
        self.add(On::Read(read), On::Shown(read));
    }

    /// Each of `starts` and all that it reaches, but for what is `seen`, each after what it
    /// reaches first.
    fn walked(&self, starts: impl IntoIterator<Item = On>, seen: &mut BTreeSet<On>) -> Vec<On> {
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

    /// What each body reads, with the conditions of the types in it and in each signature.
    fn bodies(&mut self, model: &Modelled) {
        let signed = model.signed();
        let mut types: BTreeMap<Sym, BTreeSet<TyId>> = BTreeMap::new();
        for (key, body) in model.bodies().every::<BodyKey>() {
            let terms = body.built();
            let owner = match key {
                BodyKey::Attribute(site) => Sym::of_holder(site.on),
                _ => Some(terms.owner()),
            };
            let Some(owner) = owner else {
                continue;
            };
            let (read, of) = read_in(model, terms);
            let owed = terms.owed();
            let owed = owed.map(|owed| signed.shapes().refine_owner(owed.ask.refine));
            for read in read.into_iter().chain(owed) {
                self.reads(owner, read);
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
            self.0.entry(On::Shown(of)).or_default();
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
                self.add(On::Shown(of), On::Shown(rule.sym()));
            }
        }
        for answer in model.every::<kind::Answer>() {
            if let Some(op) = answer.op() {
                self.add(On::Shown(op.sym()), On::Shown(answer.sym()));
                self.reads(answer.sym(), op.sym());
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
                    self.add(On::Read(Sym::from(*by)), On::Shown(rule));
                }
                for beside in &beside {
                    self.add(On::Shown(rule), On::Shown(beside.symbol()));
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
                    self.add(On::Read(of), On::Shown(rule.sym()));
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
                self.add(On::Read(of), On::Shown(by.symbol()));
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
            let law = On::Shown(law.symbol());
            for (head, _) in body.root().law_triggers(&body.params()) {
                if let LawHead::Call(of) = head {
                    self.add(On::Read(of.symbol()), law);
                } else {
                    always.insert(law);
                }
            }
        }
        for on in self.0.values_mut() {
            on.extend(&always);
        }
    }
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
                    matches!(from, FieldSource::Default).then_some(Sym::from(*field))
                };
                read.extend(fields.iter().filter_map(default));
            }
            _ => {}
        }
    }
    (read, types)
}
