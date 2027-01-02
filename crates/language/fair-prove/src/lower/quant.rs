//! What the solver's domain answers of the run and the design: fresh
//! values for what the interpreter's entities stand for, givens with their source,
//! reads the design leaves open, calls inlined or read by contract, and
//! binders and laws, each body in a scope of its own.

use std::rc::Rc;

use fair_interp::interp::handles::{AskedOfText, CallAt, Calling, Entity, Given, ReadOpen};
use fair_interp::interp::interpreted::Told;
use fair_interp::interp::theory::{Theory, World};
use fair_solve::{
    AnySort, BoolS, Collection, Data, Engine, FnSym, IntS, ReadsOf, SeqS, SeqSort, SetFiltered,
    SetS, Sort as SolverSort, Sorted, Stated, Sx, Term, Unfolds,
};

use super::natives::{Callee, Func, Function, Native};
use super::{
    Case, Fault, Lowered, NoTerm, Pass, Scope, SolverKey, Solving, Sort, Source, Tells, Texts,
    Truth, Value,
};

/// What a binder ranges over: members written out one by one, the members
/// of a set, or the places of a list, which a count counts.
#[derive(Clone, Debug)]
pub(crate) enum Ranging<'m, 's> {
    /// Each member, written out.
    Items(Vec<Lowered<'m, 's>>),
    /// The members of a set, each of the sort `of`.
    Members { set: Sx<'s, SetS>, of: Sort<'m, 's> },
    /// The members of a list, each of the sort `of`, counted by place.
    Places {
        list: Sx<'s, SeqS>,
        of: Sort<'m, 's>,
    },
}

/// What a law's body gives: its truth, and its triggers.
type Laid<'m, 's> = (Truth<'m, 's>, Vec<Vec<Value<'m, 's>>>);

/// What a binder ranges over, or why it has no meaning.
pub(crate) type Ranges<'m, 's> = Result<Ranging<'m, 's>, NoTerm<'m>>;

/// A binder's members as one set the solver binds a variable over.
struct Ranged<'m, 's> {
    /// The members, or the places of `list` where a count counts them.
    set: Sx<'s, SetS>,
    /// The sort of a member.
    of: Sort<'m, 's>,
    /// The list the members are of, where they are of one.
    list: Option<Sx<'s, SeqS>>,
    /// Whether `set` holds the places of `list`, so a member is the
    /// element at its place.
    by_place: bool,
}

/// What a binder body says of one member, which its filter takes: the
/// filter, or none where every member counts, and the value it gives.
type Taken<'m, 's> = (Option<Truth<'m, 's>>, Value<'m, 's>);

/// What a filtered list's image reads at a place of its source, each a
/// function of the members around and the place, so the body is read once
/// at a place however many laws read it there.
struct Picks<'m, 's> {
    /// Whether the filter takes the element at the place.
    taken: FnSym<'s>,
    /// What the body gives of the element at the place.
    gives: FnSym<'s>,
    /// The members around the image, which each function reads first.
    around: Vec<Term<'s>>,
    /// The sort of what the body gives.
    element: Sort<'m, 's>,
}

/// What the body of a binder was given, its core and its nested asks, each with what it
/// is where it is given around.
type Gathered<'m, 's> = ([Sx<'s, BoolS>; 2], [Source<'m>; 2]);

/// Accumulator for guarded tuple expansion over a finite superset.
struct GuardedTuples<'m, 's> {
    bound: Vec<Value<'m, 's>>,
    guards: Vec<Sx<'s, BoolS>>,
    out: Vec<Sx<'s, BoolS>>,
}

/// The data sort of a tuple of values of one sort, and the function that
/// reads the value at each place of it.
pub(super) type TupleSort<'s> = (AnySort<'s>, Rc<[FnSym<'s>]>);

/// What a binder's finite superset lookup is bounded to.
const MAX_SUPERSET: usize = 16;

/// The most tuples a count over a collection of few members is stated to be
/// within.
const FEW_TUPLES: i128 = 16;

/// The most members of a range of an end not known whose tuples a count over
/// several variables gives the solver one by one.
const FEW_MEMBERS: i128 = 16;

/// The most tuples a count over several variables gives the solver one by
/// one: the pairs of the longest range a binder writes out.
const MOST_TUPLES: usize = 64 * 64;

impl<'m, 's> Solving<'m, '_, 's> {
    /// That `body` holds of every member of `set`, built once with the
    /// member bound, in a scope of its own: what the body was given holds of
    /// every member too, and is given around. A body whose scope lost a
    /// given has no meaning, since without it the binder says more than the
    /// design.
    pub(super) fn binding(
        &mut self,
        set: Sx<'s, SetS>,
        of: SolverSort<'s>,
        body: impl FnOnce(&mut Self, Term<'s>) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        let ([core_given, nested_given, holds], from) =
            Engine::<SolverKey>::every_each(self, set, |w, member| {
                w.bodies.push(Scope::default());
                w.members.push((member, of));
                let holds = body(w, member);
                w.members.pop();
                let inner = w.bodies.pop().unwrap_or_default();
                let holds = holds?;
                let ([core_given, nested_given], from) = w.gathered(inner)?;
                Ok::<_, NoTerm<'m>>(([core_given, nested_given, holds], from))
            })?;
        self.give_gathered([core_given, nested_given], from);
        Ok(holds)
    }

    /// What the body of a binder was given in `inner`.
    fn gathered(&mut self, inner: Scope<'m, 's>) -> Result<Gathered<'m, 's>, NoTerm<'m>> {
        let [(core, from), (nested, nested_from)] = inner.premises(self.scope())?;
        let givens = [self.engine.and(&core), self.engine.and(&nested)];
        Ok((givens, [from, nested_from]))
    }

    /// Gives around a binder what its body was given.
    fn give_gathered(&mut self, givens: [Sx<'s, BoolS>; 2], from: [Source<'m>; 2]) {
        for (given, from) in givens.into_iter().zip(from) {
            if self.engine.const_truth(given) != Some(true) {
                self.give(from, Ok(given));
            }
        }
    }

    /// The places of `list`: the ints from 0 to its length less one.
    pub(super) fn places(&mut self, list: Sx<'s, SeqS>) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        let length = self.engine.length(list);
        let (first, back) = (self.engine.int(0), self.engine.int(-1));
        let end = self.engine.add(length, back)?;
        Ok(self.engine.range(first, end))
    }

    /// What `over` ranges over as one set, none where it writes no member.
    fn ranged(
        &mut self,
        over: Ranging<'m, 's>,
        by_place: bool,
    ) -> Result<Option<Ranged<'m, 's>>, NoTerm<'m>> {
        Ok(Some(match over {
            Ranging::Items(items) => {
                let Some(first) = items.first() else {
                    return Ok(None);
                };
                let of = Rc::clone(first.sort());
                let member = of.solver(self.engine)?;
                let sets = self.engine.set_sort(member);
                let terms: Vec<Term<'s>> = items.iter().map(Lowered::term).collect();
                let set = self.engine.set_of(sets, &terms)?;
                Ranged {
                    set,
                    of,
                    list: None,
                    by_place: false,
                }
            }
            Ranging::Members { set, of } => Ranged {
                set,
                of,
                list: None,
                by_place: false,
            },
            Ranging::Places { list, of } => {
                let set = if by_place {
                    self.places(list)?
                } else {
                    self.engine.members(list)
                };
                Ranged {
                    set,
                    of,
                    list: Some(list),
                    by_place,
                }
            }
        }))
    }

    /// The value a member of `ranged` stands for: the member, or the element
    /// of its list at the member where it is a place.
    fn member_value(&mut self, ranged: &Ranged<'m, 's>, member: Term<'s>) -> Value<'m, 's> {
        let Some(list) = ranged.list.filter(|_| ranged.by_place) else {
            return Ok(Lowered::of(member, &ranged.of));
        };
        let place: Sx<'s, IntS> = member.narrow()?;
        Ok(Lowered::of(self.engine.at(list, place), &ranged.of))
    }

    /// That `per` holds of every member of `ranged`.
    fn each_member(
        &mut self,
        ranged: &Ranged<'m, 's>,
        per: impl FnOnce(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        let of = self.bound_sort(ranged)?;
        self.binding(ranged.set, of, |w, member| {
            let member = w.member_value(ranged, member);
            per(w, &member)
        })
    }

    /// The solver's sort of the variable a binder over `ranged` binds.
    fn bound_sort(&mut self, ranged: &Ranged<'m, 's>) -> Result<SolverSort<'s>, NoTerm<'m>> {
        if ranged.by_place {
            return Ok(SolverSort::INT);
        }
        ranged.of.solver(self.engine)
    }

    /// That `per` holds of some member of `ranged`.
    fn some_member(
        &mut self,
        ranged: &Ranged<'m, 's>,
        per: impl FnOnce(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        let never = self.each_member(ranged, |w, member| {
            let holds = per(w, member);
            w.not(holds)
        })?;
        Ok(self.engine.not(never))
    }

    /// That a member is taken: its filter, or true where there is none.
    fn taken(&mut self, filter: Option<Truth<'m, 's>>) -> Truth<'m, 's> {
        filter.unwrap_or_else(|| Ok(self.engine.truth(true)))
    }

    /// What `body` holds of each tuple of `vars` members written out.
    ///
    /// # Errors
    /// The body of a tuple has no truth: the first such, and no tuple
    /// after it is read.
    fn tuples(
        &mut self,
        items: &[Lowered<'m, 's>],
        vars: usize,
        bound: &mut Vec<Value<'m, 's>>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        out: &mut Vec<Sx<'s, BoolS>>,
    ) -> Result<(), NoTerm<'m>> {
        if vars == 0 {
            out.push(body(self, bound)?);
            return Ok(());
        }
        for item in items {
            bound.push(Ok(item.clone()));
            let read = self.tuples(items, vars - 1, bound, body, out);
            bound.pop();
            read?;
        }
        Ok(())
    }

    /// What `body` holds of each tuple of `vars` candidate members of `set`,
    /// each tuple guarded by every element's membership in `set`.
    fn tuples_in(
        &mut self,
        (set, items, vars): (Sx<'s, SetS>, &[Lowered<'m, 's>], usize),
        acc: &mut GuardedTuples<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        if vars == 0 {
            let guard = self.engine.and(&acc.guards);
            if self.engine.const_truth(guard) == Some(false) {
                return Ok(());
            }
            let holds = self.under(Ok(guard), |w| body(w, &acc.bound))?;
            acc.out.push(self.engine.implies(guard, holds));
            return Ok(());
        }
        for item in items {
            let mem = self.engine.member(item.term(), set)?;
            if self.engine.const_truth(mem) == Some(false) {
                continue;
            }
            acc.bound.push(Ok(item.clone()));
            acc.guards.push(mem);
            let read = self.tuples_in((set, items, vars - 1), acc, body);
            acc.guards.pop();
            acc.bound.pop();
            read?;
        }
        Ok(())
    }

    /// Recorded finite candidate superset for `set` if its case guard holds here.
    pub(super) fn superset_of(&self, set: Sx<'s, SetS>) -> Option<Vec<Term<'s>>> {
        let (case, cands) = self.set_superset.get(&set)?;
        if let Some(req) = case
            && !self.is_under(*req)
        {
            return None;
        }
        Some(cands.clone())
    }

    /// Finite candidate superset for `set`, from either a literal set or recorded superset.
    fn finite_superset(&self, set: Sx<'s, SetS>) -> Option<Vec<Term<'s>>> {
        self.engine.set_items(set).or_else(|| self.superset_of(set))
    }

    /// Records a bounded finite superset for a ground set term `out`.
    fn record_superset(&mut self, out: Sx<'s, SetS>, cands: Vec<Term<'s>>) {
        if self.members.is_empty()
            && cands.len() <= MAX_SUPERSET
            && self.engine.set_items(out).is_none()
        {
            let case = self.cases.last().map(|case| case.whole);
            self.set_superset.insert(out, (case, cands));
        }
    }

    /// Propagates finite supersets across set union `out = a ∪ b`.
    pub(super) fn record_superset_union(
        &mut self,
        out: Sx<'s, SetS>,
        a: Sx<'s, SetS>,
        b: Sx<'s, SetS>,
    ) {
        if !self.members.is_empty() || self.engine.set_items(out).is_some() {
            return;
        }
        let (Some(mut merged), Some(right)) = (self.finite_superset(a), self.finite_superset(b))
        else {
            return;
        };
        for term in right {
            if !merged.contains(&term) {
                merged.push(term);
            }
        }
        self.record_superset(out, merged);
    }

    /// Propagates finite supersets across set intersection `out = a ∩ b`.
    pub(super) fn record_superset_inter(
        &mut self,
        out: Sx<'s, SetS>,
        a: Sx<'s, SetS>,
        b: Sx<'s, SetS>,
    ) {
        if !self.members.is_empty() || self.engine.set_items(out).is_some() {
            return;
        }
        let picked = match (self.finite_superset(a), self.finite_superset(b)) {
            (Some(left), Some(right)) => Some(if left.len() <= right.len() {
                left
            } else {
                right
            }),
            (Some(left), None) => Some(left),
            (None, Some(right)) => Some(right),
            (None, None) => None,
        };
        if let Some(cands) = picked {
            self.record_superset(out, cands);
        }
    }

    /// Propagates a finite superset from `src` to a subset `out` (such as `src \ b`).
    pub(super) fn record_superset_from(&mut self, out: Sx<'s, SetS>, src: Sx<'s, SetS>) {
        if !self.members.is_empty() || self.engine.set_items(out).is_some() {
            return;
        }
        if let Some(cands) = self.finite_superset(src) {
            self.record_superset(out, cands);
        }
    }

    /// Propagates finite supersets across a covering `ite` chain of sets.
    pub(super) fn record_superset_choose(
        &mut self,
        out: Sx<'s, SetS>,
        branches: &[(Sx<'s, BoolS>, Lowered<'m, 's>)],
    ) {
        if !self.members.is_empty() || self.engine.set_items(out).is_some() || branches.is_empty() {
            return;
        }
        let outer_case = self.cases.last().map(|case| case.whole);
        let mut merged: Vec<Term<'s>> = Vec::new();
        for (when, value) in branches {
            let Ok(branch_set) = value.narrow::<Sx<'s, SetS>>() else {
                return;
            };
            let cands = if let Some(items) = self.engine.set_items(branch_set) {
                items
            } else if let Some((req, cands)) = self.set_superset.get(&branch_set) {
                let branch_case = match outer_case {
                    Some(around) => self.engine.and(&[around, *when]),
                    None => *when,
                };
                let valid = match req {
                    None => true,
                    Some(req) => self.is_under(*req) || *req == branch_case,
                };
                if !valid {
                    return;
                }
                cands.clone()
            } else {
                return;
            };
            for term in cands {
                if !merged.contains(&term) {
                    merged.push(term);
                }
            }
            if merged.len() > MAX_SUPERSET {
                return;
            }
        }
        self.record_superset(out, merged);
    }

    /// That `body` holds of every tuple of `vars` members of `ranged`, each
    /// variable bound over it in turn. A member is a place where `ranged` is
    /// of places, and [`Self::member_value`] gives the value it stands for.
    fn quantified(
        &mut self,
        ranged: &Ranged<'m, 's>,
        vars: usize,
        bound: &mut Vec<Term<'s>>,
        body: &mut dyn FnMut(&mut Self, &[Term<'s>]) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        if vars == 0 {
            return body(self, bound);
        }
        let of = self.bound_sort(ranged)?;
        self.binding(ranged.set, of, |w, member| {
            bound.push(member);
            let inner = w.quantified(ranged, vars - 1, bound, body);
            bound.pop();
            inner
        })
    }

    /// The collection `sort` with no member, as what a binder over no
    /// member gives.
    fn emptied(&mut self, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let made = self.own(sort)?;
        let collection: Collection<'s> = made.narrow()?;
        let members = self.engine.member_set(collection);
        let (size, zero) = (self.engine.size(members), self.engine.int(0));
        let empty = self.engine.same(size, zero)?;
        self.give(Source::Built, Ok(empty));
        Ok(made)
    }

    /// The collection of the sort `to` that stands for the image of what `ranged` is of
    /// through `body`, with nothing yet stated of it. Outside a binder one body over two
    /// equal collections gives one. A body with no term gives one of its own, of which
    /// nothing can be stated.
    fn image_named(
        &mut self,
        ranged: &Ranged<'m, 's>,
        to: SolverSort<'s>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
    ) -> Result<Term<'s>, NoTerm<'m>> {
        if !self.members.is_empty() || self.engine.is_open() {
            return self.own_term(to);
        }
        let from = (ranged.list).map_or_else(|| Term::from(ranged.set), Term::from);
        let member = ranged.of.solver(self.engine)?;
        let named = Engine::<SolverKey>::image_named(self, (from, member), to, |w, item| {
            w.bodies.push(Scope::default());
            w.members.push((item, member));
            let (filter, value) = body(w, &Ok(Lowered::of(item, &ranged.of)));
            let taken = w.taken(filter);
            w.members.pop();
            w.bodies.pop();
            Ok::<_, NoTerm<'m>>((taken?, value?.term()))
        });
        named.or_else(|_| self.own_term(to))
    }

    /// Whether what `image` holds is still to be given here.
    fn is_ungiven(&mut self, image: Term<'s>) -> bool {
        if self.is_top_level() {
            self.images_given.insert(image)
        } else {
            !self.images_given.contains(&image)
        }
    }

    /// That the list `to` holds the image of `from` through `body`, which
    /// gives an `element`: place by place where the body has no filter.
    /// Where it has one, the body is read once, at each place of `from`, into
    /// whether the place is taken and what it gives, and `to` holds what the
    /// taken places give, in their order, and those alone.
    fn list_image(
        &mut self,
        (from, to): (Sx<'s, SeqS>, Sx<'s, SeqS>),
        (of, element): (&Sort<'m, 's>, &Sort<'m, 's>),
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        let places = self.places(from)?;
        let picks = self.picks(element)?;
        let mut filtered = false;
        let each = self.binding(places, SolverSort::INT, |w, place| {
            let place: Sx<'s, IntS> = place.narrow()?;
            let item = Ok(Lowered::of(w.engine.at(from, place), of));
            let (filter, value) = body(w, &item);
            let value = value?;
            let Some(filter) = filter else {
                let there = Lowered::of(w.engine.at(to, place), element);
                return element.equal(w, &there, &value);
            };
            filtered = true;
            let (taken, gives) = w.picked(&picks, place)?;
            let filters = w.engine.same(taken, filter?)?;
            let same = element.equal(w, &gives, &value)?;
            Ok(w.engine.and(&[filters, same]))
        })?;
        let (old, new) = (self.engine.length(from), self.engine.length(to));
        let long = self.engine.same(old, new)?;
        if !filtered {
            let holds = self.engine.and(&[long, each]);
            self.give(Source::Built, Ok(holds));
            return Ok(());
        }
        self.give(Source::Built, Ok(each));
        let bounded = self.engine.le(new, old)?;
        let all_pass = self.binding(places, SolverSort::INT, |w, place| {
            Ok(w.picked(&picks, place.narrow()?)?.0)
        })?;
        let none_pass = self.binding(places, SolverSort::INT, |w, place| {
            let (taken, _) = w.picked(&picks, place.narrow()?)?;
            Ok(w.engine.not(taken))
        })?;
        let zero = self.engine.int(0);
        let empty = self.engine.same(new, zero)?;
        let none_empty = self.engine.implies(none_pass, empty);
        let alike = self.binding(places, SolverSort::INT, |w, place| {
            let place: Sx<'s, IntS> = place.narrow()?;
            let (_, gives) = w.picked(&picks, place)?;
            let there = Lowered::of(w.engine.at(to, place), element);
            element.equal(w, &there, &gives)
        })?;
        let full = self.engine.and(&[long, alike]);
        let all_same = self.engine.implies(all_pass, full);
        if self.members.is_empty() {
            self.filtered_pos_laws(to, (old, new, places), &picks)?;
        }
        let members = self.engine.member_set(Collection::Seq(to));
        let into = self.binding(places, SolverSort::INT, |w, place| {
            let (taken, gives) = w.picked(&picks, place.narrow()?)?;
            let inside = w.engine.member(gives.term(), members)?;
            Ok(w.engine.implies(taken, inside))
        })?;
        let member = element.solver(self.engine)?;
        let back = self.binding(members, member, |w, there| {
            let there = Lowered::of(there, element);
            let never = w.binding(places, SolverSort::INT, |w, place| {
                let (taken, gives) = w.picked(&picks, place.narrow()?)?;
                let same = element.equal(w, &gives, &there)?;
                let both = w.engine.and(&[taken, same]);
                Ok(w.engine.not(both))
            })?;
            Ok(w.engine.not(never))
        })?;
        let holds = self
            .engine
            .and(&[bounded, none_empty, all_same, into, back]);
        self.give(Source::Built, Ok(holds));
        Ok(())
    }

    /// What a filtered image of `element`s reads at each place of its
    /// source, each a function of its own of the members around and the
    /// place.
    fn picks(&mut self, element: &Sort<'m, 's>) -> Result<Picks<'m, 's>, NoTerm<'m>> {
        let result = element.solver(self.engine)?;
        let (taken, around) = self.own_function(&[SolverSort::INT], SolverSort::BOOL);
        let (gives, _) = self.own_function(&[SolverSort::INT], result);
        Ok(Picks {
            taken,
            gives,
            around,
            element: Rc::clone(element),
        })
    }

    /// Whether `picks` takes the element at `place`, and what it gives.
    fn picked(
        &mut self,
        picks: &Picks<'m, 's>,
        place: Sx<'s, IntS>,
    ) -> Result<(Sx<'s, BoolS>, Lowered<'m, 's>), NoTerm<'m>> {
        let args: Vec<Term<'s>> = picks.around.iter().copied().chain([place.into()]).collect();
        let taken = self.engine.apply(picks.taken, &args)?.narrow()?;
        let gives = self.engine.apply(picks.gives, &args)?;
        Ok((taken, Lowered::of(gives, &picks.element)))
    }

    /// Emits the strictly increasing index map from filtered list `to` back into
    /// the places of its source that `picks` takes, triggered on `to[k]` so
    /// symbolic indices instantiate without enumerating concrete positions.
    fn filtered_pos_laws(
        &mut self,
        to: Sx<'s, SeqS>,
        (old, new, places): (Sx<'s, IntS>, Sx<'s, IntS>, Sx<'s, SetS>),
        picks: &Picks<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        let zero = self.engine.int(0);
        let pos_family = self.engine.family();
        let pos_fn = self
            .engine
            .function(pos_family, &[SolverSort::INT], SolverSort::INT);
        let mapped = self.scoped_law((&[], Unfolds::Reached, &[SolverSort::INT]), |w, vars| {
            let k = vars[0];
            let k_int: Sx<'s, IntS> = k.narrow()?;
            let at_to = w.engine.at(to, k_int);
            let k_lo = w.engine.le(zero, k_int)?;
            let k_hi = w.engine.lt(k_int, new)?;
            let in_to = w.engine.and(&[k_lo, k_hi]);
            let p_term = w.engine.apply(pos_fn, &[k])?;
            let p_int: Sx<'s, IntS> = p_term.narrow()?;
            let lo = w.engine.le(zero, p_int)?;
            let hi = w.engine.lt(p_int, old)?;
            let in_from = w.engine.member(p_term, places)?;
            let (taken, gives) = w.picked(picks, p_int)?;
            let dst = Lowered::of(at_to, &picks.element);
            let eq = picks.element.equal(w, &dst, &gives)?;
            let conc = w.engine.and(&[lo, hi, in_from, taken, eq]);
            let holds = w.engine.implies(in_to, conc);
            Ok(Stated {
                holds,
                triggers: vec![vec![at_to]],
            })
        })?;
        let (monotone, ()) = Engine::<SolverKey>::law(
            self,
            &[],
            Unfolds::Every,
            &[SolverSort::INT, SolverSort::INT],
            |w, vars| {
                let (k1_int, k2_int): (Sx<'s, IntS>, Sx<'s, IntS>) =
                    (vars[0].narrow()?, vars[1].narrow()?);
                let p1_term = w.engine.apply(pos_fn, &[vars[0]])?;
                let p1: Sx<'s, IntS> = p1_term.narrow()?;
                let p2_term = w.engine.apply(pos_fn, &[vars[1]])?;
                let p2: Sx<'s, IntS> = p2_term.narrow()?;
                let lo = w.engine.le(zero, k1_int)?;
                let ord = w.engine.lt(k1_int, k2_int)?;
                let hi = w.engine.lt(k2_int, new)?;
                let prem = w.engine.and(&[lo, ord, hi]);
                let conc = w.engine.lt(p1, p2)?;
                let holds = w.engine.implies(prem, conc);
                Ok::<_, NoTerm<'m>>((
                    Stated {
                        holds,
                        triggers: vec![vec![p1_term, p2_term]],
                    },
                    (),
                ))
            },
        )?;
        self.give(Source::Built, Ok(mapped));
        self.give(Source::Built, Ok(monotone));
        Ok(())
    }

    /// Exact list comprehension over a literal sequence's items without
    /// quantified sequence laws.
    fn list_image_items(
        &mut self,
        items: Vec<Term<'s>>,
        seq: fair_solve::SeqSort<'s>,
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let mut evaluated = Vec::with_capacity(items.len());
        let mut any_filter = false;
        for item in items {
            let arg = Ok(Lowered::of(item, of));
            let (filter, val) = body(self, &arg);
            let taken = match filter {
                Some(cond) => {
                    any_filter = true;
                    Some(self.taken(Some(cond))?)
                }
                None => None,
            };
            evaluated.push((taken, val?.term()));
        }
        if !any_filter {
            let terms: Vec<Term<'s>> = evaluated.into_iter().map(|(_, term)| term).collect();
            return Ok(Lowered::of(
                Term::from(self.engine.list(seq, &terms)?),
                sort,
            ));
        }
        let mut acc: Sx<'s, SeqS> = self.engine.list(seq, &[])?;
        for (taken, term) in evaluated {
            let single: Sx<'s, SeqS> = self.engine.list(seq, &[term])?;
            let joined = self.engine.join(acc, single)?;
            acc = match taken {
                Some(cond) => self
                    .engine
                    .ite(cond, Term::from(joined), Term::from(acc))?
                    .narrow()?,
                None => joined,
            };
        }
        Ok(Lowered::of(Term::from(acc), sort))
    }

    /// Exact linear sum over a literal sequence's items without set deduplication.
    fn list_sum_items(
        &mut self,
        items: Vec<Term<'s>>,
        of: &Sort<'m, 's>,
        zero: &Lowered<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let mut total = Ok(zero.clone());
        for item in items {
            let arg = Ok(Lowered::of(item, of));
            let (filter, val) = body(self, &arg);
            let contrib = if filter.is_some() {
                let taken = self.taken(filter)?;
                let not_taken = self.engine.not(taken);
                self.choose(
                    sort,
                    vec![(Ok(taken), val), (Ok(not_taken), Ok(zero.clone()))],
                    true,
                )
            } else {
                val
            };
            total = self.add(total, contrib, sort);
        }
        total
    }

    /// Congruent, additive symbolic sum over a list: maps `list` through `body`
    /// (reusing `list` directly for identity sums), applies the canonical
    /// `list_sum` function, and states empty, singleton, non-negativity, and
    /// `++` additivity axioms.
    fn list_sum(
        &mut self,
        (list, of): (Sx<'s, SeqS>, Sort<'m, 's>),
        zero: &Lowered<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        if let Some(items) = self.engine.seq_items(list) {
            return self.list_sum_items(items, &of, zero, body, sort);
        }
        let elem_sort = sort.solver(self.engine)?;
        let seq_sort = self.engine.seq_sort(elem_sort);
        let ranged_members = Ranged {
            set: self.engine.member_set(Collection::Seq(list)),
            of: Rc::clone(&of),
            list: Some(list),
            by_place: false,
        };
        let mut is_identity = elem_sort == of.solver(self.engine)?;
        if is_identity {
            let places = self.places(list)?;
            let _ = self.binding(places, SolverSort::INT, |w, place| {
                let place: Sx<'s, IntS> = place.narrow()?;
                let elem = w.engine.at(list, place);
                let arg = Ok(Lowered::of(elem, &of));
                let (filter, value) = body(w, &arg);
                if filter.is_some() || value.ok().is_none_or(|v| v.term() != elem) {
                    is_identity = false;
                }
                Ok(w.engine.truth(true))
            })?;
        }
        let vals: Sx<'s, SeqS> = if is_identity {
            list
        } else {
            let vals: Sx<'s, SeqS> = self.own_term(seq_sort.sort())?.narrow()?;
            self.list_image((list, vals), (&of, sort), body)?;
            vals
        };
        let family = *self.families.list_sum.get_or_init(|| self.engine.family());
        let sum_fn = self.engine.function(family, &[seq_sort.sort()], elem_sort);
        let (add_law, ()) = Engine::<SolverKey>::law(
            self,
            &[],
            Unfolds::Reached,
            &[seq_sort.sort(), seq_sort.sort()],
            |w, vars| {
                let (a, b): (Sx<'s, SeqS>, Sx<'s, SeqS>) = (vars[0].narrow()?, vars[1].narrow()?);
                let joined = w.engine.join(a, b)?;
                let lhs = Lowered::of(w.engine.apply(sum_fn, &[Term::from(joined)])?, sort);
                let sa = Lowered::of(w.engine.apply(sum_fn, &[vars[0]])?, sort);
                let sb = Lowered::of(w.engine.apply(sum_fn, &[vars[1]])?, sort);
                let rhs = w.add(Ok(sa), Ok(sb), sort)?;
                let eq = sort.equal(w, &lhs, &rhs)?;
                Ok::<_, NoTerm<'m>>((
                    Stated {
                        holds: eq,
                        triggers: vec![vec![lhs.term()]],
                    },
                    (),
                ))
            },
        )?;
        self.goal.give(Source::Built, Ok(add_law));
        let total = Lowered::of(self.engine.apply(sum_fn, &[Term::from(vals)])?, sort);
        let len = self.engine.length(vals);
        let (zero_len, one_len) = (self.engine.int(0), self.engine.int(1));
        let is_empty = self.engine.same(len, zero_len)?;
        let total_is_zero = sort.equal(self, &total, zero)?;
        let empty_law = self.engine.implies(is_empty, total_is_zero);
        let is_single = self.engine.same(len, one_len)?;
        let first = Lowered::of(self.engine.at(vals, zero_len), sort);
        let total_is_first = sort.equal(self, &total, &first)?;
        let single_law = self.engine.implies(is_single, total_is_first);
        let all_nonneg = self.each_member(&ranged_members, |w, member| {
            let (filter, value) = body(w, member);
            let taken = w.taken(filter)?;
            let ge = sort.at_most(w, zero, &value?)?;
            Ok(w.engine.implies(taken, ge))
        })?;
        let each_at_most = self.each_member(&ranged_members, |w, member| {
            let (filter, value) = body(w, member);
            let taken = w.taken(filter)?;
            let le = sort.at_most(w, &value?, &total)?;
            Ok(w.engine.implies(taken, le))
        })?;
        let nonneg_total = sort.at_most(self, zero, &total)?;
        let nonneg_conseq = self.engine.and(&[nonneg_total, each_at_most]);
        let nonneg_law = self.engine.implies(all_nonneg, nonneg_conseq);
        let holds = self.engine.and(&[empty_law, single_law, nonneg_law]);
        self.give(Source::Built, Ok(holds));
        Ok(total)
    }

    /// Exact indicator sum over a finite set of known items, deduplicating equal members.
    fn count_set_items(
        &mut self,
        items: &[Lowered<'m, 's>],
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let zero = sort.whole_number(self, fair_lang_base::Rational::from(0))?;
        let one = sort.whole_number(self, fair_lang_base::Rational::from(1))?;
        let mut total = Ok(zero.clone());
        for (idx, item) in items.iter().enumerate() {
            let mut taken = body(self, &[Ok(item.clone())])?;
            for prev in &items[..idx] {
                let same = item.sort().equal(self, prev, item)?;
                let diff = self.engine.not(same);
                taken = self.engine.and(&[taken, diff]);
            }
            let not_taken = self.engine.not(taken);
            let contrib = self.choose(
                sort,
                vec![
                    (Ok(taken), Ok(one.clone())),
                    (Ok(not_taken), Ok(zero.clone())),
                ],
                true,
            );
            total = self.add(total, contrib, sort);
        }
        total
    }

    /// Exact indicator sum over a literal list's items without set deduplication.
    fn count_list_items(
        &mut self,
        items: &[Term<'s>],
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let zero = sort.whole_number(self, fair_lang_base::Rational::from(0))?;
        let one = sort.whole_number(self, fair_lang_base::Rational::from(1))?;
        let mut total = Ok(zero.clone());
        for &item in items {
            let taken = body(self, &[Ok(Lowered::of(item, of))])?;
            let not_taken = self.engine.not(taken);
            let contrib = self.choose(
                sort,
                vec![
                    (Ok(taken), Ok(one.clone())),
                    (Ok(not_taken), Ok(zero.clone())),
                ],
                true,
            );
            total = self.add(total, contrib, sort);
        }
        total
    }

    /// Whether `self.give(Source::Built, ...)` writes unconditionally into `self.goal`
    /// without case guards, held-body deferral, binder scoping, or nested-ask deferral.
    const fn is_top_level(&self) -> bool {
        self.cases.is_empty()
            && self.held.is_empty()
            && self.bodies.is_empty()
            && self.nested_depth == 0
    }

    /// Congruent, algebraic symbolic count over a list via `Engine::seq_count`.
    fn count_list(
        &mut self,
        list: Sx<'s, SeqS>,
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let elem_sort = of.solver(self.engine)?;
        let counted = Engine::<SolverKey>::seq_count(self, list, |w, elem| {
            w.bodies.push(Scope::default());
            w.members.push((elem, elem_sort));
            let arg = Ok(Lowered::of(elem, of));
            let pred = body(w, &[arg]);
            w.members.pop();
            let inner = w.bodies.pop().unwrap_or_default();
            let pred = pred?;
            let ([core_given, nested_given], from) = w.gathered(inner)?;
            Ok::<_, NoTerm<'m>>(([core_given, nested_given, pred], from))
        })?;
        self.give_gathered([counted.core_given, counted.nested_given], counted.rest);
        self.give(Source::Built, Ok(counted.alike));
        Ok(Lowered::of(counted.count, sort))
    }

    /// The members of `set`, each of the sort `of`, that `body` holds of,
    /// as `Engine::set_filter` builds them, with the body in a scope of its
    /// own.
    fn filtered(
        &mut self,
        set: Sx<'s, SetS>,
        of: SolverSort<'s>,
        body: impl FnOnce(&mut Self, Term<'s>) -> Truth<'m, 's>,
    ) -> Result<SetFiltered<'s, [Source<'m>; 2]>, NoTerm<'m>> {
        Engine::<SolverKey>::set_filter(self, set, |w, elem| {
            w.bodies.push(Scope::default());
            w.members.push((elem, of));
            let pred = body(w, elem);
            w.members.pop();
            let inner = w.bodies.pop().unwrap_or_default();
            let pred = pred?;
            let ([core_given, nested_given], from) = w.gathered(inner)?;
            Ok::<_, NoTerm<'m>>(([core_given, nested_given, pred], from))
        })
    }

    /// Congruent symbolic count over a set via `Engine::set_filter`.
    fn count_set(
        &mut self,
        set: Sx<'s, SetS>,
        of: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let elem_sort = of.solver(self.engine)?;
        let built = self.filtered(set, elem_sort, |w, elem| {
            body(w, &[Ok(Lowered::of(elem, of))])
        })?;
        self.give_gathered([built.core_given, built.nested_given], built.rest);
        let trivial = self.engine.const_truth(built.within) == Some(true)
            && self.engine.const_truth(built.exact) == Some(true);
        if !trivial {
            let emit = if self.is_top_level() {
                self.set_filters_given.insert(built.filtered)
            } else {
                !self.set_filters_given.contains(&built.filtered)
            };
            if emit {
                let holds = self.engine.and(&[built.within, built.exact]);
                self.give(Source::Built, Ok(holds));
            }
        }
        Ok(Lowered::of(self.engine.size(built.filtered), sort))
    }

    /// Filtered-set count of the members of one variable, or of the places
    /// of a list, for a count inside a binder.
    fn count_fallback(
        &mut self,
        over: Ranging<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let Some(ranged) = self.ranged(over, true)? else {
            return sort.whole_number(self, fair_lang_base::Rational::from(0));
        };
        let set = ranged.set;
        let counted: Sx<'s, SetS> = self.own_term(set.sorted().sort())?.narrow()?;
        let within =
            Engine::<SolverKey>::every(&mut *self.engine, counted, |e, m| e.member(m, set))?;
        let of = self.bound_sort(&ranged)?;
        let exact = self.binding(set, of, |w, member| {
            let value = w.member_value(&ranged, member);
            let holds = body(w, &[value])?;
            let within = w.engine.member(member, counted)?;
            Ok(w.engine.same(within, holds)?)
        })?;
        let holds = self.engine.and(&[within, exact]);
        self.give(Source::Built, Ok(holds));
        Ok(Lowered::of(self.engine.size(counted), sort))
    }

    /// The count of the tuples of `vars` members `body` holds of, two or
    /// more. Over members written out, it is the total over the first member
    /// of the count of the rest. Else it is the size of the set of those
    /// tuples, each of members, or of places of a list.
    fn count_tuples(
        &mut self,
        over: Ranging<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let over = match over {
            Ranging::Members { set, of } => match self.engine.set_items(set) {
                Some(items) => {
                    let lowered = items.into_iter().map(|term| Lowered::of(term, &of));
                    Ranging::Items(lowered.collect())
                }
                None => Ranging::Members { set, of },
            },
            other => other,
        };
        let written = match &over {
            Ranging::Items(_) => true,
            Ranging::Places { list, .. } => self.engine.seq_items(*list).is_some(),
            Ranging::Members { .. } => false,
        };
        let size = match &over {
            Ranging::Items(items) => Some((items.len(), false)),
            Ranging::Places { list, .. } => {
                let items = self.engine.seq_items(*list);
                items.map(|items| (items.len(), true))
            }
            Ranging::Members { set, .. } => {
                let size = self.long_ranges.get(set).copied().flatten();
                size.map(|size| (size, true))
            }
        };
        if let Some((size, exact)) = size
            && u32::try_from(vars)
                .ok()
                .and_then(|n| size.checked_pow(n))
                .is_none_or(|tuples| tuples > MOST_TUPLES)
        {
            return self.count_many(over, (vars, size, exact), body, sort);
        }
        if written {
            let rest = over.clone();
            let mut count_rest = |w: &mut Self, first: &Value<'m, 's>| {
                let mut holds = |w: &mut Self, others: &[Value<'m, 's>]| {
                    let tuple: Vec<_> = std::iter::once(first).chain(others).cloned().collect();
                    body(w, &tuple)
                };
                (None, w.count(Ok(rest.clone()), vars - 1, &mut holds, sort))
            };
            return self.sum(Ok(over), &mut count_rest, sort);
        }
        let Some(ranged) = self.ranged(over, true)? else {
            return sort.whole_number(self, fair_lang_base::Rational::from(0));
        };
        let member = self.bound_sort(&ranged)?;
        let (tuple, reads) = self.tuple_sort(member, vars)?;
        let counted = self.tuples_counted(&ranged, vars, tuple, body)?;
        // Each tuple counted is read through its parts, so a model gives it no
        // part that is not a member and none the body does not hold of.
        let within = self.binding(counted, tuple.into(), |w, made| {
            let mut all = Vec::with_capacity(vars + 1);
            let mut values = Vec::with_capacity(vars);
            for read in &*reads {
                let part = w.engine.apply(*read, &[made])?;
                all.push(w.engine.member(part, ranged.set)?);
                values.push(w.member_value(&ranged, part));
            }
            all.push(body(w, &values)?);
            Ok(w.engine.and(&all))
        })?;
        let each = self.quantified(&ranged, vars, &mut Vec::new(), &mut |w, members| {
            let values: Vec<_> = (members.iter())
                .map(|member| w.member_value(&ranged, *member))
                .collect();
            let holds = body(w, &values)?;
            let made = w.engine.make(tuple, 0, members)?;
            let inside = w.engine.member(made.into(), counted)?;
            Ok(w.engine.implies(holds, inside))
        })?;
        let (count, members) = (self.engine.size(counted), self.engine.size(ranged.set));
        // The ends of a range can force many members on every model. A model
        // of a long one is not given each of its tuples, and evaluation
        // confirms the count it gives.
        let each = if self.long_ranges.contains_key(&ranged.set) {
            let few = self.engine.int(FEW_MEMBERS);
            let few = self.engine.le(members, few)?;
            self.engine.implies(few, each)
        } else {
            each
        };
        let mut holds = vec![within, each];
        let most_of = |few: i128| Some((few, few.checked_pow(u32::try_from(vars).ok()?)?));
        for (few, most) in (1..)
            .map_while(most_of)
            .take_while(|(_, n)| *n <= FEW_TUPLES)
        {
            let (few, most) = (self.engine.int(few), self.engine.int(most));
            let (few, most) = (self.engine.le(members, few)?, self.engine.le(count, most)?);
            holds.push(self.engine.implies(few, most));
        }
        let holds = self.engine.and(&holds);
        self.give(Source::Built, Ok(holds));
        Ok(Lowered::of(count, sort))
    }

    /// A count of more tuples than the solver is given one by one, over a
    /// collection of at most `size` members, or of that many where `exact`:
    /// a number between 0 and the count of all tuples, 0 where `body` holds
    /// of none and that count where it holds of all. Evaluation computes the
    /// count a model gives, so no goal is decided by any other value of it.
    fn count_many(
        &mut self,
        over: Ranging<'m, 's>,
        (vars, size, exact): (usize, usize, bool),
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let total = self.own(sort)?;
        let count: Sx<'s, IntS> = total.narrow()?;
        let zero = self.engine.int(0);
        let mut holds = vec![self.engine.le(zero, count)?];
        let some = World::some(self, Ok(over.clone()), vars, body)?;
        let positive = self.engine.lt(zero, count)?;
        holds.push(self.engine.same(some, positive)?);
        let most = i128::try_from(size).ok();
        let most = most.and_then(|size| size.checked_pow(u32::try_from(vars).ok()?));
        if let Some(most) = most {
            let most = self.engine.int(most);
            holds.push(self.engine.le(count, most)?);
            if exact {
                let every = World::every(self, Ok(over), vars, body)?;
                let all = self.engine.same(count, most)?;
                holds.push(self.engine.same(every, all)?);
            }
        }
        let holds = self.engine.and(&holds);
        self.give(Source::Built, Ok(holds));
        Ok(total)
    }

    /// The data sort of a tuple of `vars` values of `member`, with the
    /// function that reads each: one for all counts of such tuples.
    fn tuple_sort(
        &mut self,
        member: SolverSort<'s>,
        vars: usize,
    ) -> Result<TupleSort<'s>, NoTerm<'m>> {
        if let Some(made) = self.tuple_sorts.get(&(member, vars)) {
            return Ok(made.clone());
        }
        let key = self.own_key();
        let tuple = self.engine.data_family(key, &[])?;
        let mut reads = Vec::with_capacity(vars);
        for _ in 0..vars {
            let family = self.engine.family();
            reads.push(self.engine.function(family, &[tuple.into()], member));
        }
        self.engine.data(tuple, &Data::Record(reads.clone()))?;
        let made: TupleSort<'s> = (tuple, reads.into());
        self.tuple_sorts.insert((member, vars), made.clone());
        Ok(made)
    }

    /// The set that stands for the tuples of `vars` members of `ranged` that
    /// `body` holds of, each a value of `tuple`, with nothing yet stated of
    /// it. Outside a binder it is a function of the collection for each
    /// body, so two equal collections give one set.
    fn tuples_counted(
        &mut self,
        ranged: &Ranged<'m, 's>,
        vars: usize,
        tuple: AnySort<'s>,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        let counted = self.engine.set_sort(tuple.into());
        if !self.members.is_empty() || self.engine.is_open() {
            return Ok(self.own_term(counted.sort())?.narrow()?);
        }
        let element = ranged.of.solver(self.engine)?;
        let (held, reads) = self.tuple_sort(element, vars)?;
        let held_sets = self.engine.set_sort(held.into());
        let (from, from_sort) = match ranged.list {
            Some(list) => (Term::from(list), list.sorted().sort()),
            None => (Term::from(ranged.set), ranged.set.sorted().sort()),
        };
        let family = *(self.families.all_tuples).get_or_init(|| self.engine.family());
        let every_tuple = (self.engine).function(family, &[from_sort], held_sets.sort());
        let every_tuple = self.engine.apply(every_tuple, &[from])?.narrow()?;
        let built = self.filtered(every_tuple, held.into(), |w, made| {
            let mut values = Vec::with_capacity(vars);
            for read in &*reads {
                let part = w.engine.apply(*read, &[made])?;
                values.push(Ok(Lowered::of(part, &ranged.of)));
            }
            body(w, &values)
        })?;
        if ranged.list.is_none() {
            return Ok(built.filtered);
        }
        let family = *(self.families.placed_tuples).get_or_init(|| self.engine.family());
        let takes = [held_sets.sort(), from_sort];
        let placed = (self.engine).function(family, &takes, counted.sort());
        let args = [built.filtered.into(), from];
        Ok(self.engine.apply(placed, &args)?.narrow()?)
    }

    /// Exact set comprehension over a finite list of known items using flat
    /// per-candidate membership biconditionals and a single finite-superset
    /// bound instead of nested `ite`/`union` chains. When `guard_set` is
    /// `Some(src)`, each item is only taken if it belongs to `src`.
    fn set_image_items(
        &mut self,
        (items, guard_set): (&[Lowered<'m, 's>], Option<Sx<'s, SetS>>),
        set_sort: fair_solve::SetSort<'s>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let mut evaluated = Vec::with_capacity(items.len());
        let mut any_filter = false;
        for item in items {
            let in_guard = match guard_set {
                Some(src) => {
                    let mem = self.engine.member(item.term(), src)?;
                    if self.engine.const_truth(mem) == Some(false) {
                        continue;
                    }
                    Some(mem)
                }
                None => None,
            };
            let (filter, val) = match in_guard {
                Some(mem) => self.under(Ok(mem), |w| body(w, &Ok(item.clone()))),
                None => body(self, &Ok(item.clone())),
            };
            let mut taken = match (in_guard, filter) {
                (None, None) => None,
                (Some(mem), None) => Some(mem),
                (None, Some(cond)) => Some(self.taken(Some(cond))?),
                (Some(mem), Some(cond)) => {
                    let cond = self.taken(Some(cond))?;
                    Some(self.engine.and(&[mem, cond]))
                }
            };
            if let Some(cond) = taken {
                match self.engine.const_truth(cond) {
                    Some(false) => continue,
                    Some(true) => taken = None,
                    None => any_filter = true,
                }
            }
            evaluated.push((taken, val?.term()));
        }
        if !any_filter {
            let terms: Vec<Term<'s>> = evaluated.into_iter().map(|(_, term)| term).collect();
            return Ok(Lowered::of(
                Term::from(self.engine.set_of(set_sort, &terms)?),
                sort,
            ));
        }
        let mut cands: Vec<Term<'s>> = Vec::with_capacity(evaluated.len());
        for &(_, term) in &evaluated {
            if !cands.contains(&term) {
                cands.push(term);
            }
        }
        let out: Sx<'s, SetS> = self.own_term(set_sort.sort())?.narrow()?;
        for &cand in &cands {
            let mut disj = Vec::new();
            let mut always = false;
            for &(taken, term) in &evaluated {
                let cond = if term == cand {
                    match taken {
                        None => {
                            always = true;
                            break;
                        }
                        Some(cond) => cond,
                    }
                } else {
                    let eq = self.engine.same(cand, term)?;
                    if self.engine.const_truth(eq) == Some(false) {
                        continue;
                    }
                    match taken {
                        None => eq,
                        Some(cond) => self.engine.and(&[cond, eq]),
                    }
                };
                disj.push(cond);
            }
            let rhs = if always {
                self.engine.truth(true)
            } else {
                self.engine.or(&disj)
            };
            let mem = self.engine.member(cand, out)?;
            let iff = self.engine.same(mem, rhs)?;
            self.give(Source::Built, Ok(iff));
        }
        let upper = Engine::<SolverKey>::every(&mut *self.engine, out, |e, m| {
            let mut eqs = Vec::with_capacity(cands.len());
            for &cand in &cands {
                eqs.push(e.same(m, cand)?);
            }
            Ok::<_, NoTerm<'m>>(e.or(&eqs))
        })?;
        self.give(Source::Built, Ok(upper));
        self.record_superset(out, cands);
        Ok(Lowered::of(Term::from(out), sort))
    }

    /// That `image` is exactly the values `body` gives of the members of
    /// `ranged` its filter takes.
    fn set_image(
        &mut self,
        ranged: &Ranged<'m, 's>,
        (image, element): (Sx<'s, SetS>, SolverSort<'s>),
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
    ) -> Result<(), NoTerm<'m>> {
        let mut is_identity = !ranged.by_place && element == ranged.of.solver(self.engine)?;
        let mut has_filter = false;
        let into = self.each_member(ranged, |w, member| {
            let (filter, value) = body(w, member);
            if filter.is_some() {
                has_filter = true;
            }
            let taken = w.taken(filter)?;
            let value = value?;
            if member.as_ref().is_err_and(|_| true)
                || member.as_ref().is_ok_and(|src| value.term() != src.term())
            {
                is_identity = false;
            }
            let inside = w.engine.member(value.term(), image)?;
            Ok(w.engine.implies(taken, inside))
        })?;
        if is_identity {
            let subset = Engine::<SolverKey>::every(&mut *self.engine, image, |e, m| {
                e.member(m, ranged.set)
            })?;
            self.give(Source::Built, Ok(subset));
            if has_filter {
                let filtered = self.binding(image, element, |w, gives| {
                    let member = Ok(Lowered::of(gives, &ranged.of));
                    let (filter, _) = body(w, &member);
                    w.taken(filter)
                })?;
                self.give(Source::ImageFilter, Ok(filtered));
            }
            self.give(Source::ImageInto, Ok(into));
            return Ok(());
        }
        let mut of_member = None;
        let back = self.binding(image, element, |w, gives| {
            let some = w.some_member(ranged, |w, member| {
                let (filter, value) = body(w, member);
                let taken = w.taken(filter)?;
                if let Ok(member) = member
                    && !ranged.by_place
                {
                    of_member = Some((member.term(), taken));
                }
                let value = value?;
                let image = Lowered::of(gives, value.sort());
                let same = value.sort().equal(w, &value, &image)?;
                Ok(w.engine.and(&[taken, same]))
            })?;
            Ok(some)
        })?;
        self.engine.image_of(back, (image, ranged.set), of_member)?;
        self.give(Source::Built, Ok(into));
        self.give(Source::Built, Ok(back));
        Ok(())
    }

    /// Evaluates `read` without the enclosing case-branch path, while staying
    /// in the current binder and held-call scope.
    fn uncased<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let cases = std::mem::take(&mut self.cases);
        let around = self.around.len();
        self.around.extend(cases.last().map(|case| case.whole));
        let read = read(self);
        self.around.truncate(around);
        self.cases = cases;
        read
    }

    /// The truth `stated` says of a law: its body, with what the body was
    /// given, and its triggers, unfolded as `unfolds` says.
    fn stated(
        &mut self,
        (params, vars): (&[Sort<'m, 's>], &[Sort<'m, 's>]),
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Laid<'m, 's>,
        unfolds: Unfolds,
    ) -> Truth<'m, 's> {
        let mut opaque = Vec::with_capacity(params.len());
        for param in params {
            opaque.push(AnySort::try_from(param.solver(self.engine)?)?);
        }
        let mut sorts = Vec::with_capacity(vars.len());
        for var in vars {
            sorts.push(var.solver(self.engine)?);
        }
        self.scoped_law((&opaque, unfolds, &sorts), |w, locals| {
            let values: Vec<Value<'m, 's>> = (locals.iter().zip(vars))
                .map(|(local, sort)| Ok(Lowered::of(*local, sort)))
                .collect();
            let (holds, triggers) = body(w, &values);
            let triggers = triggers
                .into_iter()
                .filter_map(|set| {
                    set.into_iter()
                        .map(|one| one.ok().map(|one| one.term()))
                        .collect::<Option<Vec<_>>>()
                })
                .collect();
            Ok(Stated {
                holds: holds?,
                triggers,
            })
        })
    }

    /// The law over `sorts` that `body` states, built in a scope of its own
    /// with the law's variables the members it binds: what the body was
    /// given holds inside the law, beside what it states.
    fn scoped_law(
        &mut self,
        (params, unfolds, sorts): (&[AnySort<'s>], Unfolds, &[SolverSort<'s>]),
        body: impl FnOnce(&mut Self, &[Term<'s>]) -> Result<Stated<'s>, NoTerm<'m>>,
    ) -> Truth<'m, 's> {
        // A law's body is closed: it reads no member of a scope around.
        let outer = std::mem::take(&mut self.members);
        let was_in_law = std::mem::replace(&mut self.in_law, true);
        let built = Engine::<SolverKey>::law(self, params, unfolds, sorts, |w, locals| {
            w.bodies.push(Scope::default());
            w.members = locals.iter().copied().zip(sorts.iter().copied()).collect();
            let stated = body(w, locals);
            w.members.clear();
            let inner = w.bodies.pop().unwrap_or_default();
            let Stated { holds, triggers } = stated?;
            let (premise, _) = inner.premise(w.scope())?;
            let given = w.engine.and(&premise);
            let holds = w.engine.and(&[given, holds]);
            Ok::<_, NoTerm<'m>>((Stated { holds, triggers }, ()))
        });
        self.in_law = was_in_law;
        self.members = outer;
        Ok(built?.0)
    }

    /// States that the truth `applied` is what its body `read` says: each part of it where
    /// the application holds, and the application where they all do.
    fn define_by_parts(&mut self, applied: Sx<'s, BoolS>, read: Sx<'s, BoolS>) {
        let mut says: Vec<_> = (self.engine.conjuncts(read).into_iter())
            .map(|part| self.engine.implies(applied, part))
            .collect();
        says.push(self.engine.implies(read, applied));
        for holds in says {
            self.engine.note_definition(applied.into(), holds);
            self.give(Source::Built, Ok(holds));
        }
    }
}

impl<'m, 's> World<'m> for Solving<'m, '_, 's> {
    type Ranges = Ranges<'m, 's>;
    type Callee = Callee<'m, 's>;
    type Func = Func<'m, 's>;
    const TESTS_TYPES: bool = true;

    fn fresh(&mut self, sort: &Sort<'m, 's>, of: Entity<'m>) -> Value<'m, 's> {
        let solver = sort.solver(self.engine)?;
        let nth = u32::try_from(self.entities.len()).map_err(|_| Fault::Misformed)?;
        let var = self.engine.var(solver, SolverKey::Entity(nth));
        self.entities.push((of, var));
        Ok(Lowered::of(var, sort))
    }

    fn assume(&mut self, holds: Truth<'m, 's>, from: Given<'m>) {
        self.give(Source::Given(from), holds);
    }

    fn samples_texts(&mut self) -> bool {
        self.share.has_text = true;
        self.share.texts == Texts::Sampled
    }

    fn written_text(&self, value: &Value<'m, 's>) -> Option<Box<str>> {
        let term = value.as_ref().ok()?.term();
        self.engine.written_text(term).map(String::into_boxed_str)
    }

    fn text_meets(&mut self, asked: AskedOfText, text: &Value<'m, 's>) -> Option<Truth<'m, 's>> {
        self.share.has_text = true;
        if self.share.texts != Texts::Opaque {
            return None;
        }
        Some(text.clone().and_then(|text| {
            let sort = text.sort().solver(self.engine)?;
            let meets = *self.unread.entry(asked).or_insert_with(|| {
                let family = self.engine.family();
                self.engine.function(family, &[sort], BoolS)
            });
            Ok(self.engine.apply(meets, &[text.term()])?)
        }))
    }

    fn where_taken(&mut self, holds: Truth<'m, 's>) -> Truth<'m, 's> {
        holds.map(|holds| {
            let mut holds = self.cased(holds);
            for path in self.around.iter().rev() {
                holds = self.engine.implies(*path, holds);
            }
            holds
        })
    }

    /// A case's test joins the tests around it while its value is read.
    fn under<T>(&mut self, test: Truth<'m, 's>, read: impl FnOnce(&mut Self) -> T) -> T {
        let Ok(test) = test else {
            return read(self);
        };
        let around = self.cases.last().copied();
        let reads_sought = self.reads_sought(test.into()) == Some(true);
        let mut joined = |around| match around {
            Some(around) => self.engine.and(&[around, test]),
            None => test,
        };
        let whole = joined(around.map(|around| around.whole));
        let own = if reads_sought {
            around.and_then(|around| around.own)
        } else {
            Some(joined(around.and_then(|around| around.own)))
        };
        self.cases.push(Case { whole, own });
        let read = read(self);
        self.cases.pop();
        read
    }

    /// What the domain defines while it reads what is asked of a value is so whatever
    /// that value is, and so is what it is given that reads nothing of it.
    fn under_asked<T>(
        &mut self,
        (test, value): (Truth<'m, 's>, &Value<'m, 's>),
        read: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let Ok(test) = test else {
            return read(self);
        };
        let sought = value.as_ref().ok().map(Lowered::term);
        let sought = sought.and_then(|value| ReadsOf::variable(self.engine, value));
        let sought = std::mem::replace(&mut self.sought, sought);
        let around = self.cases.last().copied();
        let whole = match around {
            Some(around) => self.engine.and(&[around.whole, test]),
            None => test,
        };
        let own = around.and_then(|around| around.own);
        self.cases.push(Case { whole, own });
        let read = read(self);
        self.cases.pop();
        self.sought = sought;
        read
    }

    fn is_stated(&mut self, value: &Value<'m, 's>) -> bool {
        let term = value.as_ref().ok().map(Lowered::term);
        term.and_then(|term| self.reads_sought(term)) == Some(false)
    }

    /// A place's own facts hold at goal level, outside any case test,
    /// enclosing binder, or held call body.
    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let cases = std::mem::take(&mut self.cases);
        let around = std::mem::take(&mut self.around);
        let bodies = std::mem::take(&mut self.bodies);
        let members = std::mem::take(&mut self.members);
        let held = std::mem::take(&mut self.held);
        let in_law = std::mem::replace(&mut self.in_law, false);
        let nested_depth = std::mem::replace(&mut self.nested_depth, 0);
        let read = read(self);
        self.nested_depth = nested_depth;
        self.in_law = in_law;
        self.held = held;
        self.members = members;
        self.bodies = bodies;
        self.around = around;
        self.cases = cases;
        read
    }

    fn told(&self) -> Told {
        self.told.clone()
    }

    fn is_spent(&self) -> bool {
        self.engine.built() > self.share.building
    }

    fn nested_ask<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        self.nested_depth += 1;
        let out = read(self);
        self.nested_depth -= 1;
        out
    }

    fn read_open(&mut self, why: ReadOpen<'m>, pin: Option<Truth<'m, 's>>) {
        let pin = if self.inside() {
            None
        } else {
            pin.and_then(Result::ok)
        };
        self.scope().open(why, pin);
    }

    fn callee(&mut self, of: Calling<'m>) -> Callee<'m, 's> {
        Callee {
            of,
            family: self.engine.family(),
            computed: false,
        }
    }

    fn computed_callee(&mut self, of: Calling<'m>) -> Callee<'m, 's> {
        Callee {
            of,
            family: self.engine.family(),
            computed: true,
        }
    }

    fn function(
        &mut self,
        of: &Callee<'m, 's>,
        takes: &[Sort<'m, 's>],
        gives: &Sort<'m, 's>,
    ) -> Func<'m, 's> {
        let mut sorts = Vec::with_capacity(takes.len());
        for take in takes {
            sorts.push(take.solver(self.engine)?);
        }
        let result = gives.solver(self.engine)?;
        let f = self.engine.function(of.family, &sorts, result);
        let function = Rc::new(Function {
            of: of.of,
            f,
            takes: takes.to_vec(),
            gives: Rc::clone(gives),
        });
        if of.computed {
            self.engine.computed(f);
            self.natives
                .entry(f)
                .or_insert_with(|| Native::Call(Rc::clone(&function)));
        }
        Ok(function)
    }

    fn apply(&mut self, f: &Func<'m, 's>, _: CallAt<'m>, args: &[Value<'m, 's>]) -> Value<'m, 's> {
        let function = f.as_ref().map_err(Clone::clone)?;
        let mut terms = Vec::with_capacity(args.len());
        for arg in args {
            terms.push(arg.as_ref().map_err(Clone::clone)?.term());
        }
        Ok(Lowered::of(
            self.engine.apply(function.f, &terms)?,
            &function.gives,
        ))
    }

    fn takes_types(&self) -> bool {
        // Bodies read in place say of what type each value is.
        self.pass == Pass::Held
    }

    fn holds_back(&self) -> bool {
        !self.inside()
    }

    fn keeps_call(&mut self, f: &Func<'m, 's>, _: &Sort<'m, 's>) -> bool {
        let keeps = self.pass == Pass::Held
            && self.share.tells == Tells::Fitting
            && self.inside()
            && !self.in_law
            && matches!(f, Ok(function) if function.of.evaluates_body());
        if keeps {
            self.holding = super::Holding::Held;
            self.inside_held = true;
        }
        keeps
    }

    fn hold_meaning(
        &mut self,
        applied: &Value<'m, 's>,
        means: &Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) {
        let Ok(application) = applied else {
            return;
        };
        let same = match means {
            Ok(means) => sort.equal(self, application, means),
            Err(why) => Err(why.clone()),
        };
        self.tried_holding();
        self.hold_back(Scope::default(), application.term(), same);
    }

    fn call(
        &mut self,
        f: &Func<'m, 's>,
        at: CallAt<'m>,
        args: Vec<Value<'m, 's>>,
        sort: &Sort<'m, 's>,
        body: &mut dyn FnMut(&mut Self) -> Value<'m, 's>,
        contract: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Value<'m, 's> {
        let application = self.apply(f, at, &args);
        // In the pass that holds bodies, a call of a function evaluation
        // computes is its application, and what its body gives, which holds
        // at every call at these arguments, is held back until a model needs
        // it. The other pass reads every body in place.
        let holds_back = self.pass == Pass::Held
            && matches!(f, Ok(function) if function.of.evaluates_body())
            && application.is_ok()
            && !self.inside();
        let holds_inside = self.pass == Pass::Held
            && matches!(f, Ok(function) if function.of.evaluates_body())
            && application.is_ok()
            && self.inside()
            && !self.in_law
            && sort.solver(self.engine).ok() != Some(SolverSort::BOOL);
        let (read, held, inside_held) = if holds_back {
            self.held.push(Scope::default());
            let read = self.uncased(|w| body(w));
            (read, self.held.pop(), None)
        } else if holds_inside {
            self.tried_holding();
            self.bodies.push(Scope::default());
            let read = self.uncased(|w| body(w));
            (read, None, self.bodies.pop())
        } else {
            (body(self), None, None)
        };
        match read {
            Ok(read) => {
                let same = match &application {
                    Ok(application) => sort.equal(self, application, &read),
                    Err(why) => Err(why.clone()),
                };
                if let (Some(held), Ok(applied), Ok(function)) = (held, &application, f) {
                    if held.is_pure_structural(self.engine)
                        && self.engine.is_constructed(read.term())
                        && self.engine.is_pure_structural(read.term())
                    {
                        self.release(Some(held));
                        self.give(Source::Built, same);
                        return Ok(read);
                    }
                    self.tried_holding();
                    if self.hold_back(held, applied.term(), same) {
                        // The model's search computes it where the body is held.
                        self.natives
                            .entry(function.f)
                            .or_insert_with(|| Native::Call(Rc::clone(function)));
                        return Ok(applied.clone());
                    }
                } else if let (Some(inner), Ok(applied), Ok(_function)) =
                    (inside_held, &application, f)
                {
                    let given = inner.release(self.scope());
                    for (from, holds) in given {
                        if !from.holds_back() {
                            self.give(from, Ok(holds));
                        }
                    }
                    self.holding = super::Holding::Held;
                    self.inside_held = true;
                    return Ok(applied.clone());
                } else {
                    if let Ok(applied) = &application
                        && let (Ok(applied_bool), Ok(read_bool)) = (
                            applied.narrow::<Sx<'s, BoolS>>(),
                            read.narrow::<Sx<'s, BoolS>>(),
                        )
                        && self.engine.has_quantifier(read_bool)
                        && self.reads_sought(applied.term()) != Some(true)
                    {
                        self.define_by_parts(applied_bool, read_bool);
                        return Ok(applied.clone());
                    }
                    if let (Ok(applied), Ok(same)) = (&application, &same) {
                        self.engine.note_definition(applied.term(), *same);
                    }
                    self.give(Source::Built, same);
                }
                return Ok(read);
            }
            Err(failed @ NoTerm::Failed(_)) => {
                if held.is_some() {
                    self.tried_holding();
                }
                self.release(held);
                self.release(inside_held);
                return Err(failed);
            }
            Err(_) => {
                if held.is_some() {
                    self.tried_holding();
                }
                self.release(held);
                self.release(inside_held);
                self.scope().loosen();
            }
        }
        // The readback takes a contract's application as the model gives it,
        // whatever case read it, so the contract holds under no case's test.
        self.uncased(|w| {
            let promised = contract(w, &application);
            w.give(Source::Built, promised);
        });
        application
    }

    fn made(&mut self, _: CallAt<'m>, _: Vec<(Value<'m, 's>, Sort<'m, 's>)>) -> Truth<'m, 's> {
        Ok(self
            .own_term(fair_solve::Sort::BOOL)?
            .narrow::<Sx<'s, BoolS>>()?)
    }

    fn gave(
        &mut self,
        _: CallAt<'m>,
        _: Vec<(Value<'m, 's>, Sort<'m, 's>)>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        self.own(sort)
    }

    fn over_items(&mut self, items: Vec<Value<'m, 's>>, _: &Sort<'m, 's>) -> Ranges<'m, 's> {
        Ok(Ranging::Items(Self::lowered(items)?))
    }

    fn over_collection(&mut self, of: Value<'m, 's>, sort: &Sort<'m, 's>) -> Ranges<'m, 's> {
        let of = of?;
        let member = sort.element()?;
        Ok(match of.narrow::<Collection<'s>>()? {
            Collection::Seq(list) => Ranging::Places { list, of: member },
            Collection::Set(set) => Ranging::Members { set, of: member },
        })
    }

    fn over_sort(
        &mut self,
        sort: &Sort<'m, 's>,
        _: fair_interp::interp::handles::Unmeant<'m>,
        holds: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Truth<'m, 's>,
    ) -> Ranges<'m, 's> {
        let member = sort.solver(self.engine)?;
        let sets = self.engine.set_sort(member);
        // A type universe depends only on the type, never on outer binder variables.
        let key = self.own_key();
        let set = self.engine.var(sets, key);
        self.scope().mark_sort_universe();
        let outer_members = std::mem::take(&mut self.members);
        let outer_cases = std::mem::take(&mut self.cases);
        let built = Engine::<SolverKey>::sort_universe(self, set, |w, var| {
            w.bodies.push(Scope::default());
            w.members.push((var, member));
            let res = holds(w, &Ok(Lowered::of(var, sort)));
            w.members.pop();
            let inner = w.bodies.pop().unwrap_or_default();
            let res = res?;
            let (premise, from) = inner.premise(w.scope())?;
            let given = w.engine.and(&premise);
            Ok::<_, NoTerm<'m>>(([given, res], from))
        });
        self.cases = outer_cases;
        self.members = outer_members;
        let (set, [all_given, all_holds], from) = built?;
        self.give(from, Ok(all_given));
        self.give(Source::Built, Ok(all_holds));
        Ok(Ranging::Members {
            set,
            of: Rc::clone(sort),
        })
    }

    fn over_range(
        &mut self,
        (low, high): (Value<'m, 's>, Value<'m, 's>),
        count: Option<usize>,
        sort: &Sort<'m, 's>,
    ) -> Ranges<'m, 's> {
        let (low, high) = (low?, high?);
        let set = self.range_set(&low, &high, sort)?;
        self.long_ranges.insert(set, count);
        Ok(Ranging::Members {
            set,
            of: Rc::clone(sort),
        })
    }

    fn every(
        &mut self,
        over: Ranges<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        match over? {
            Ranging::Items(items) => {
                let mut each = Vec::new();
                self.tuples(&items, vars, &mut Vec::new(), body, &mut each)?;
                Ok(self.engine.and(&each))
            }
            Ranging::Places { list, of }
                if let Some(cands) = self.engine.seq_items(list)
                    && u32::try_from(vars)
                        .ok()
                        .and_then(|v| cands.len().checked_pow(v))
                        .is_some_and(|n| n <= MAX_SUPERSET) =>
            {
                let items: Vec<Lowered<'m, 's>> = cands
                    .into_iter()
                    .map(|term| Lowered::of(term, &of))
                    .collect();
                let mut each = Vec::new();
                self.tuples(&items, vars, &mut Vec::new(), body, &mut each)?;
                Ok(self.engine.and(&each))
            }
            Ranging::Members { set, of }
                if let Some(cands) = self.engine.set_items(set)
                    && u32::try_from(vars)
                        .ok()
                        .and_then(|v| cands.len().checked_pow(v))
                        .is_some_and(|n| n <= MAX_SUPERSET) =>
            {
                let items: Vec<Lowered<'m, 's>> = cands
                    .into_iter()
                    .map(|term| Lowered::of(term, &of))
                    .collect();
                let mut each = Vec::new();
                self.tuples(&items, vars, &mut Vec::new(), body, &mut each)?;
                Ok(self.engine.and(&each))
            }
            Ranging::Members { set, of }
                if let Some(cands) = self.superset_of(set)
                    && u32::try_from(vars)
                        .ok()
                        .and_then(|v| cands.len().checked_pow(v))
                        .is_some_and(|n| n <= MAX_SUPERSET) =>
            {
                let items: Vec<Lowered<'m, 's>> = cands
                    .into_iter()
                    .map(|term| Lowered::of(term, &of))
                    .collect();
                let mut acc = GuardedTuples {
                    bound: Vec::new(),
                    guards: Vec::new(),
                    out: Vec::new(),
                };
                self.tuples_in((set, &items, vars), &mut acc, body)?;
                Ok(self.engine.and(&acc.out))
            }
            other => {
                let ranged = self.ranged(other, false)?.ok_or(Fault::Misformed)?;
                self.quantified(&ranged, vars, &mut Vec::new(), &mut |w, members| {
                    let values: Vec<_> = (members.iter())
                        .map(|member| w.member_value(&ranged, *member))
                        .collect();
                    body(w, &values)
                })
            }
        }
    }

    fn some(
        &mut self,
        over: Ranges<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
    ) -> Truth<'m, 's> {
        let never = self.every(over, vars, &mut |w, values| {
            let holds = body(w, values);
            w.not(holds)
        })?;
        Ok(self.engine.not(never))
    }

    /// Counts elements matching `body`:
    /// - finite sets and literal lists fold to exact indicator sums,
    /// - single-variable symbolic lists use canonical `Engine::seq_count` symbols
    ///   (congruent across equal lists with algebraic sequence laws),
    /// - single-variable symbolic sets use canonical `Engine::set_filter` symbols
    ///   (congruent across equal sets),
    /// - single-variable counts inside a binder fall back to a fresh filtered set,
    /// - counts over several variables count tuples, as [`Self::count_tuples`] says.
    fn count(
        &mut self,
        over: Ranges<'m, 's>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Value<'m, 's>]) -> Truth<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let over = over?;
        if vars > 1 {
            return self.count_tuples(over, vars, body, sort);
        }
        match over {
            Ranging::Items(items) => self.count_set_items(&items, body, sort),
            Ranging::Places { list, of } => {
                if let Some(items) = self.engine.seq_items(list) {
                    return self.count_list_items(&items, &of, body, sort);
                }
                if self.members.is_empty() && !self.engine.is_open() {
                    return self.count_list(list, &of, body, sort);
                }
                self.count_fallback(Ranging::Places { list, of }, body, sort)
            }
            Ranging::Members { set, of } => {
                if let Some(items) = self.engine.set_items(set) {
                    let lowered: Vec<Lowered<'m, 's>> = items
                        .into_iter()
                        .map(|term| Lowered::of(term, &of))
                        .collect();
                    return self.count_set_items(&lowered, body, sort);
                }
                if self.members.is_empty() && !self.engine.is_open() {
                    return self.count_set(set, &of, body, sort);
                }
                self.count_fallback(Ranging::Members { set, of }, body, sort)
            }
        }
    }

    /// Exact linear sum for finite item lists (guarding distinctness for set
    /// literals), and uninterpreted total with sound empty, non-negativity,
    /// per-element bound, and singleton axioms for unbounded collections.
    fn sum(
        &mut self,
        over: Ranges<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let over = over?;
        let zero = sort.whole_number(self, fair_lang_base::Rational::from(0))?;
        if let Ranging::Items(items) = over {
            let mut total = Ok(zero.clone());
            for (idx, item) in items.iter().enumerate() {
                let (filter, val) = body(self, &Ok(item.clone()));
                let mut taken = self.taken(filter)?;
                for prev in &items[..idx] {
                    let same = item.sort().equal(self, prev, item)?;
                    let diff = self.engine.not(same);
                    taken = self.engine.and(&[taken, diff]);
                }
                let not_taken = self.engine.not(taken);
                let contrib = self.choose(
                    sort,
                    vec![(Ok(taken), val), (Ok(not_taken), Ok(zero.clone()))],
                    true,
                );
                total = self.add(total, contrib, sort);
            }
            return total;
        }
        if let Ranging::Places { list, of } = over {
            return self.list_sum((list, of), &zero, body, sort);
        }
        let Some(ranged_places) = self.ranged(over.clone(), true)? else {
            return Ok(zero);
        };
        let Some(ranged_members) = self.ranged(over, false)? else {
            return Ok(zero);
        };
        let total = self.own(sort)?;
        let any = self.some_member(&ranged_members, |w, member| {
            let (filter, _) = body(w, member);
            w.taken(filter)
        })?;
        let no_any = self.engine.not(any);
        let total_is_zero = sort.equal(self, &total, &zero)?;
        let none_is_zero = self.engine.implies(no_any, total_is_zero);
        let all_nonneg = self.each_member(&ranged_members, |w, member| {
            let (filter, value) = body(w, member);
            let taken = w.taken(filter)?;
            let ge = sort.at_most(w, &zero, &value?)?;
            Ok(w.engine.implies(taken, ge))
        })?;
        let each_at_most = self.each_member(&ranged_members, |w, member| {
            let (filter, value) = body(w, member);
            let taken = w.taken(filter)?;
            let le = sort.at_most(w, &value?, &total)?;
            Ok(w.engine.implies(taken, le))
        })?;
        let nonneg_total = sort.at_most(self, &zero, &total)?;
        let nonneg_conseq = self.engine.and(&[nonneg_total, each_at_most]);
        let nonneg_law = self.engine.implies(all_nonneg, nonneg_conseq);
        let size = self.engine.size(ranged_places.set);
        let one = self.engine.int(1);
        let is_one = self.engine.same(size, one)?;
        let single_eq = self.each_member(&ranged_places, |w, member| {
            let (filter, value) = body(w, member);
            let taken = w.taken(filter)?;
            let eq = sort.equal(w, &total, &value?)?;
            Ok(w.engine.implies(taken, eq))
        })?;
        let single_law = self.engine.implies(is_one, single_eq);
        let holds = self.engine.and(&[none_is_zero, nonneg_law, single_law]);
        self.give(Source::Built, Ok(holds));
        Ok(total)
    }

    /// A list mapped place by place is the list of what each element gives.
    /// Any other image is a collection of its own whose members are exactly
    /// the values the taken members give.
    fn image(
        &mut self,
        over: Ranges<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let over = over?;
        if let Ranging::Items(ref items) = over
            && let Ok(set_sort) = fair_solve::SetSort::try_from(sort.solver(self.engine)?)
        {
            return self.set_image_items((items, None), set_sort, body, sort);
        }
        // What two lists joined give is what each gives, joined.
        if let Ranging::Places { list, ref of } = over
            && SeqSort::try_from(sort.solver(self.engine)?).is_ok()
            && let Some(sides) = self.engine.seq_joins(list)
        {
            let [first, rest] = sides.map(|list| {
                let of = Rc::clone(of);
                self.image(Ok(Ranging::Places { list, of }), body, sort)
            });
            return self.concat(first, rest, sort);
        }
        let Some(ranged) = self.ranged(over, false)? else {
            return self.emptied(sort);
        };
        let item = sort.element()?;
        if let Some(from) = ranged.list
            && let Some(items) = self.engine.seq_items(from)
        {
            if let Ok(seq) = fair_solve::SeqSort::try_from(sort.solver(self.engine)?) {
                return self.list_image_items(items, seq, &ranged.of, body, sort);
            }
            if let Ok(set_sort) = fair_solve::SetSort::try_from(sort.solver(self.engine)?) {
                let lowered: Vec<Lowered<'m, 's>> = items
                    .into_iter()
                    .map(|term| Lowered::of(term, &ranged.of))
                    .collect();
                return self.set_image_items((&lowered, None), set_sort, body, sort);
            }
        }
        if ranged.list.is_none()
            && let Ok(set_sort) = fair_solve::SetSort::try_from(sort.solver(self.engine)?)
        {
            if let Some(items) = self.engine.set_items(ranged.set) {
                let lowered: Vec<Lowered<'m, 's>> = items
                    .into_iter()
                    .map(|term| Lowered::of(term, &ranged.of))
                    .collect();
                return self.set_image_items((&lowered, None), set_sort, body, sort);
            }
            if let Some(cands) = self.superset_of(ranged.set)
                && cands.len() <= MAX_SUPERSET
            {
                let lowered: Vec<Lowered<'m, 's>> = cands
                    .into_iter()
                    .map(|term| Lowered::of(term, &ranged.of))
                    .collect();
                return self.set_image_items((&lowered, Some(ranged.set)), set_sort, body, sort);
            }
        }
        if let Some(from) = ranged.list
            && let Ok(seq) = SeqSort::try_from(sort.solver(self.engine)?)
        {
            let to = self.image_named(&ranged, seq.sort(), body)?;
            if self.is_ungiven(to) {
                self.list_image((from, to.narrow()?), (&ranged.of, &item), body)?;
            }
            return Ok(Lowered::of(to, sort));
        }
        let to = sort.solver(self.engine)?;
        let made = Lowered::of(self.image_named(&ranged, to, body)?, sort);
        if self.is_ungiven(made.term()) {
            let collection: Collection<'s> = made.narrow()?;
            let element = item.solver(self.engine)?;
            let members = self.engine.member_set(collection);
            self.set_image(&ranged, (members, element), body)?;
        }
        Ok(made)
    }

    fn image_unsaid(
        &mut self,
        over: Ranges<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let Some(ranged) = self.ranged(over?, false)? else {
            return self.own(sort);
        };
        let to = sort.solver(self.engine)?;
        Ok(Lowered::of(self.image_named(&ranged, to, body)?, sort))
    }

    /// The value chosen is one of the taken members' values, and no taken
    /// member's value comes before it.
    fn extreme(
        &mut self,
        over: Ranges<'m, 's>,
        body: &mut dyn FnMut(&mut Self, &Value<'m, 's>) -> Taken<'m, 's>,
        greatest: bool,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let Some(ranged) = self.ranged(over?, false)? else {
            return self.own(sort);
        };
        let chosen = self.own(sort)?;
        let reached = self.some_member(&ranged, |w, member| {
            let (filter, value) = body(w, member);
            let taken = w.taken(filter)?;
            let same = sort.equal(w, &chosen, &value?)?;
            Ok(w.engine.and(&[taken, same]))
        })?;
        let first = self.each_member(&ranged, |w, member| {
            let (filter, value) = body(w, member);
            let taken = w.taken(filter)?;
            let value = value?;
            let no_later = if greatest {
                sort.at_most(w, &value, &chosen)?
            } else {
                sort.at_most(w, &chosen, &value)?
            };
            Ok(w.engine.implies(taken, no_later))
        })?;
        let any = self.some_member(&ranged, |w, member| {
            let (filter, _) = body(w, member);
            w.taken(filter)
        })?;
        let both = self.engine.and(&[reached, first]);
        let holds = self.engine.implies(any, both);
        self.give(Source::Built, Ok(holds));
        Ok(chosen)
    }

    /// The member chosen is one of the taken members, and no taken member is
    /// ahead of it by the keys in turn.
    fn first_by(
        &mut self,
        over: Ranges<'m, 's>,
        keys: &mut dyn FnMut(
            &mut Self,
            &Value<'m, 's>,
        ) -> (Option<Truth<'m, 's>>, Vec<(Value<'m, 's>, bool)>),
        greatest: bool,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let Some(ranged) = self.ranged(over?, false)? else {
            return self.own(sort);
        };
        let chosen = self.own(sort)?;
        let reached = self.some_member(&ranged, |w, member| {
            let (filter, _) = keys(w, member);
            let taken = w.taken(filter)?;
            let same = sort.equal(w, &chosen, &member.clone()?)?;
            Ok(w.engine.and(&[taken, same]))
        })?;
        let first = self.each_member(&ranged, |w, member| {
            let (filter, theirs) = keys(w, member);
            let taken = w.taken(filter)?;
            let (_, mine) = keys(w, &Ok(chosen.clone()));
            let mut first = w.engine.truth(true);
            for ((mine, _), (theirs, flag)) in mine.into_iter().zip(theirs).rev() {
                let (mine, theirs) = (mine?, theirs?);
                let (before, after) = if flag == greatest {
                    (&mine, &theirs)
                } else {
                    (&theirs, &mine)
                };
                let ahead = before.sort().less(w, before, after)?;
                let same = mine.sort().equal(w, &mine, &theirs)?;
                let tied = w.engine.and(&[same, first]);
                first = w.engine.or(&[ahead, tied]);
            }
            Ok(w.engine.implies(taken, first))
        })?;
        let any = self.some_member(&ranged, |w, member| {
            let (filter, _) = keys(w, member);
            w.taken(filter)
        })?;
        let both = self.engine.and(&[reached, first]);
        let holds = self.engine.implies(any, both);
        self.give(Source::Built, Ok(holds));
        Ok(chosen)
    }

    fn law(
        &mut self,
        params: &[Sort<'m, 's>],
        vars: &[Sort<'m, 's>],
        body: &mut dyn FnMut(
            &mut Self,
            &[Value<'m, 's>],
        ) -> (Truth<'m, 's>, Vec<Vec<Value<'m, 's>>>),
        met: bool,
        from: Given<'m>,
    ) -> bool {
        let unfolds = if from.tests() {
            Unfolds::Tested
        } else if from.ends() {
            Unfolds::Ending
        } else if from.defines() {
            Unfolds::Reached
        } else if from.assumes() {
            Unfolds::Kept
        } else {
            Unfolds::Every
        };
        let stated = self.stated((params, vars), body, unfolds);
        if stated.is_err() && !met {
            return false;
        }
        self.give(Source::Given(from), stated);
        true
    }
}
