//! The operations on the solver's values: one theory operation each, at
//! the sort the interpreter hands it, a value whose term failed giving its reason on.

use fair_interp::interp::handles::{ArmAt, PartAt, ProvidedAt, Token, Unmeant};
use fair_interp::interp::theory::{Readout, Sorts, Theory};
use fair_lang_base::Rational;
use fair_solve::{
    AnyS, AnySort, BoolS, Collection, Engine, FnSym, MapS, MapSort, Number, SearchTrace, SeqS,
    SeqSort, SetS, SetSort, Sort as SolverSort, Sorted, Stated, Sx, Term, Unfolds,
};
use fair_value::EvalValue;

use super::{Lowered, NoTerm, SolverKey, Solving, Sort, Source, Truth, Value};
use crate::verdict::{Blocker, SolverTrace};

/// A value of an opaque sort the interpreter wrote: one constant of the sort, distinct
/// from every other the domain wrote of it, read back as the token it is.
#[derive(Debug)]
pub(crate) struct Reflected<'m, 's> {
    /// The solver's sort it is of.
    pub(crate) sort: AnySort<'s>,
    /// What the interpreter wrote.
    pub(crate) token: Token<'m>,
    /// Its constant.
    pub(crate) term: Sx<'s, AnyS>,
}

impl<'m, 's> Solving<'m, '_, 's> {
    /// Each value's term, or the first reason one has none.
    pub(super) fn lowered(values: Vec<Value<'m, 's>>) -> Result<Vec<Lowered<'m, 's>>, NoTerm<'m>> {
        values.into_iter().collect()
    }

    /// A term of `sort` the domain makes of its own: an application of a
    /// function made for it alone to the members the binders around bind,
    /// none outside a binder.
    pub(super) fn own_term(&mut self, sort: SolverSort<'s>) -> Result<Term<'s>, NoTerm<'m>> {
        let (made, members) = self.own_function(&[], sort);
        Ok(self.engine.apply(made, &members)?)
    }

    /// A function of `sort` made for the domain alone, which takes the
    /// members the binders around bind and then arguments of the sorts
    /// `more`, with those members.
    pub(super) fn own_function(
        &mut self,
        more: &[SolverSort<'s>],
        sort: SolverSort<'s>,
    ) -> (FnSym<'s>, Vec<Term<'s>>) {
        let family = self.engine.family();
        let (mut takes, members): (Vec<SolverSort<'s>>, Vec<Term<'s>>) = self
            .members
            .iter()
            .map(|&(term, sort)| (sort, term))
            .unzip();
        takes.extend_from_slice(more);
        (self.engine.function(family, &takes, sort), members)
    }

    /// A value of `sort` the domain makes of its own.
    pub(super) fn own(&mut self, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let solver = sort.solver(self.engine)?;
        Ok(Lowered::of(self.own_term(solver)?, sort))
    }

    /// The members of a collection value, as a set.
    pub(super) fn members_of(&mut self, of: &Lowered<'m, 's>) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        let collection: Collection<'s> = of.narrow()?;
        Ok(self.engine.member_set(collection))
    }

    /// Two numbers, or the first reason one has none.
    fn pair(a: Value<'m, 's>, b: Value<'m, 's>) -> Result<(Number<'s>, Number<'s>), NoTerm<'m>> {
        Ok((a?.narrow()?, b?.narrow()?))
    }

    /// The whole numbers from `low` to `high`, a set of members of `member`:
    /// the solver's range of ints, else a fresh set each member of which
    /// lies between the ends.
    pub(super) fn range_set(
        &mut self,
        low: &Lowered<'m, 's>,
        high: &Lowered<'m, 's>,
        member: &Sort<'m, 's>,
    ) -> Result<Sx<'s, SetS>, NoTerm<'m>> {
        let numbers = member.solver(self.engine)?;
        if numbers == SolverSort::INT {
            return Ok(self.engine.range(low.narrow()?, high.narrow()?));
        }
        let sets = self.engine.set_sort(numbers);
        let set: Sx<'s, SetS> = self.own_term(sets.sort())?.narrow()?;
        let within = self.binding(set, numbers, |w, m| {
            let at = Lowered::of(m, member);
            let above = member.at_most(w, low, &at)?;
            let below = member.at_most(w, &at, high)?;
            Ok(w.engine.and(&[above, below]))
        })?;
        self.give(Source::Built, Ok(within));
        Ok(set)
    }
}

impl<'m, 's> Theory<'m> for Solving<'m, '_, 's> {
    type Value = Value<'m, 's>;
    type Truth = Truth<'m, 's>;

    fn answered(&self, _: &Value<'m, 's>) -> Readout<EvalValue> {
        Readout::Own
    }

    fn answered_truth(&self, truth: &Truth<'m, 's>) -> Readout<bool> {
        match truth {
            Ok(t) => match self.engine.const_truth(*t) {
                Some(holds) => Readout::Known(holds),
                None => Readout::Own,
            },
            Err(_) => Readout::Own,
        }
    }

    fn truth_of(&mut self, holds: bool) -> Truth<'m, 's> {
        Ok(self.engine.truth(holds))
    }

    fn number(&mut self, n: Rational, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        sort.whole_number(self, n)
    }

    fn text(&mut self, text: &str, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        sort.solver(self.engine)?;
        Ok(Lowered::of(self.engine.text(text), sort))
    }

    fn finite(&mut self, sort: &Sort<'m, 's>, arm: ArmAt<'m>) -> Value<'m, 's> {
        sort.make(self, arm, &[])
    }

    fn opaque(&mut self, sort: &Sort<'m, 's>, token: Token<'m>) -> Value<'m, 's> {
        sort.opaque_token(self, token)
    }

    fn as_value(&mut self, t: Truth<'m, 's>) -> Value<'m, 's> {
        Ok(Lowered::of(t?, &self.truth_sort()))
    }

    fn as_truth(&mut self, v: Value<'m, 's>) -> Truth<'m, 's> {
        v?.narrow::<Sx<'s, BoolS>>()
    }

    fn not(&mut self, a: Truth<'m, 's>) -> Truth<'m, 's> {
        Ok(self.engine.not(a?))
    }

    fn and(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        Ok(self.engine.and(&[a?, b?]))
    }

    fn or(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        Ok(self.engine.or(&[a?, b?]))
    }

    fn implies(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        Ok(self.engine.implies(a?, b?))
    }

    fn iff(&mut self, a: Truth<'m, 's>, b: Truth<'m, 's>) -> Truth<'m, 's> {
        Ok(self.engine.same(a?, b?)?)
    }

    fn equal(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Truth<'m, 's> {
        let (a, b) = (a?, b?);
        sort.equal(self, &a, &b)
    }

    fn less(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Truth<'m, 's> {
        let (a, b) = (a?, b?);
        sort.less(self, &a, &b)
    }

    fn at_most(
        &mut self,
        a: Value<'m, 's>,
        b: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Truth<'m, 's> {
        let (a, b) = (a?, b?);
        sort.at_most(self, &a, &b)
    }

    fn add(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let (a, b) = Self::pair(a, b)?;
        Ok(Lowered::of(self.engine.add(a, b)?, sort))
    }

    fn sub(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let (a, b) = Self::pair(a, b)?;
        Ok(Lowered::of(self.engine.sub(a, b)?, sort))
    }

    fn mul(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let (a, b) = Self::pair(a, b)?;
        Ok(Lowered::of(self.engine.mul(a, b)?, sort))
    }

    /// A quotient by a divisor that is not known is a function of the two,
    /// which std's laws of quotients describe.
    fn div(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let (a, b) = (a?, b?);
        let family = *self.families.quotient.get_or_init(|| self.engine.family());
        let both = [SolverSort::RAT, SolverSort::RAT];
        let made = self.engine.function(family, &both, SolverSort::RAT);
        let quotient: Term<'s> = self.engine.apply(made, &[a.term(), b.term()])?;
        Ok(Lowered::of(quotient, sort))
    }

    fn neg(&mut self, a: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let a: Number<'s> = a?.narrow()?;
        Ok(Lowered::of(self.engine.scale(-1, a)?, sort))
    }

    fn union(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let (a, b) = (a?, b?);
        let (a, b) = (self.members_of(&a)?, self.members_of(&b)?);
        let out = self.engine.union(a, b)?;
        self.record_superset_union(out, a, b);
        Ok(Lowered::of(out, sort))
    }

    fn inter(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let (a, b) = (a?, b?);
        let (a, b) = (self.members_of(&a)?, self.members_of(&b)?);
        let out = self.engine.inter(a, b)?;
        self.record_superset_inter(out, a, b);
        Ok(Lowered::of(out, sort))
    }

    fn without(
        &mut self,
        a: Value<'m, 's>,
        b: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let (a, b) = (a?, b?);
        let (a, b) = (self.members_of(&a)?, self.members_of(&b)?);
        let out = self.engine.without(a, b)?;
        self.record_superset_from(out, a);
        Ok(Lowered::of(out, sort))
    }

    fn concat(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let (a, b): (Sx<'s, SeqS>, Sx<'s, SeqS>) = (a?.narrow()?, b?.narrow()?);
        Ok(Lowered::of(self.engine.join(a, b)?, sort))
    }

    fn subset(&mut self, a: Value<'m, 's>, b: Value<'m, 's>, _: &Sort<'m, 's>) -> Truth<'m, 's> {
        let (a, b) = (a?, b?);
        let (left, right) = (self.members_of(&a)?, self.members_of(&b)?);
        let within = Engine::<SolverKey>::every(&mut *self.engine, left, |e, m| e.member(m, right));
        Ok(within?)
    }

    fn member(&mut self, v: Value<'m, 's>, of: Value<'m, 's>, _: &Sort<'m, 's>) -> Truth<'m, 's> {
        let (v, of) = (v?, of?);
        let set = self.members_of(&of)?;
        Ok(self.engine.member(v.term(), set)?)
    }

    fn list(&mut self, sort: &Sort<'m, 's>, items: Vec<Value<'m, 's>>) -> Value<'m, 's> {
        let items = Self::lowered(items)?;
        let terms: Vec<Term<'s>> = items.iter().map(Lowered::term).collect();
        let seq = SeqSort::try_from(sort.solver(self.engine)?)?;
        Ok(Lowered::of(self.engine.list(seq, &terms)?, sort))
    }

    fn set(&mut self, sort: &Sort<'m, 's>, items: Vec<Value<'m, 's>>) -> Value<'m, 's> {
        let items = Self::lowered(items)?;
        let terms: Vec<Term<'s>> = items.iter().map(Lowered::term).collect();
        let set = SetSort::try_from(sort.solver(self.engine)?)?;
        Ok(Lowered::of(self.engine.set_of(set, &terms)?, sort))
    }

    /// A known map is one term of its own: it has exactly these keys and
    /// holds each pair's value at its key.
    fn map(
        &mut self,
        sort: &Sort<'m, 's>,
        pairs: Vec<(Value<'m, 's>, Value<'m, 's>)>,
    ) -> Value<'m, 's> {
        let mut kept = Vec::with_capacity(pairs.len());
        for (key, held) in pairs {
            kept.push((key?, held?));
        }
        let map_sort = MapSort::try_from(sort.solver(self.engine)?)?;
        let map: Sx<'s, MapS> = self.own_term(map_sort.sort())?.narrow()?;
        let keys = self.engine.keys(map);
        let mut each = Vec::with_capacity(kept.len());
        let mut all = Vec::with_capacity(kept.len().saturating_add(1));
        for (idx, (key, held)) in kept.iter().enumerate() {
            each.push(key.term());
            let there = self.engine.get(map, key.term())?;
            let binds = self.engine.same(there, held.term())?;
            if let Some(later) = kept.get(idx + 1..)
                && !later.is_empty()
            {
                let mut disjuncts = Vec::with_capacity(later.len().saturating_add(1));
                for (later_key, _) in later {
                    disjuncts.push(self.engine.same(later_key.term(), key.term())?);
                }
                disjuncts.push(binds);
                all.push(self.engine.or(&disjuncts));
            } else {
                all.push(binds);
            }
        }
        let listed = self.engine.set_of(keys.sorted(), &each)?;
        all.push(self.engine.same(keys, listed)?);
        let holds = self.engine.and(&all);
        self.give(Source::Built, Ok(holds));
        Ok(Lowered::of(map, sort))
    }

    fn empty_map(&mut self, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let map_sort = MapSort::try_from(sort.solver(self.engine)?)?;
        Ok(Lowered::of(self.engine.empty_map(map_sort), sort))
    }

    fn range(
        &mut self,
        low: Value<'m, 's>,
        high: Value<'m, 's>,
        sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let (low, high) = (low?, high?);
        let set = self.range_set(&low, &high, low.sort())?;
        Ok(Lowered::of(set, sort))
    }

    fn make(
        &mut self,
        sort: &Sort<'m, 's>,
        arm: ArmAt<'m>,
        parts: Vec<Value<'m, 's>>,
    ) -> Value<'m, 's> {
        let parts = Self::lowered(parts)?;
        sort.make(self, arm, &parts)
    }

    fn part(
        &mut self,
        v: Value<'m, 's>,
        part: PartAt<'m>,
        sort: &Sort<'m, 's>,
        part_sort: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let v = v?;
        sort.part(self, &v, part, part_sort)
    }

    fn is_arm(&mut self, v: Value<'m, 's>, arm: ArmAt<'m>, sort: &Sort<'m, 's>) -> Truth<'m, 's> {
        let v = v?;
        sort.is_arm(self, &v, arm)
    }

    /// An int as a ratio stands where a ratio is asked.
    fn inject(
        &mut self,
        v: Value<'m, 's>,
        _: &Sort<'m, 's>,
        ratio: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let whole = self.engine.fit(v?.term(), SolverSort::RAT)?;
        Ok(Lowered::of(whole, ratio))
    }

    /// The application of a function of its own, one for each way it is read.
    fn provide(
        &mut self,
        v: Value<'m, 's>,
        from: &Sort<'m, 's>,
        to: &Sort<'m, 's>,
        at: ProvidedAt,
    ) -> Value<'m, 's> {
        let v = v?;
        let (source, target) = (from.solver(self.engine)?, to.solver(self.engine)?);
        let family = self.families.provide.entry(at);
        let family = *family.or_insert_with(|| self.engine.family());
        let made = self.engine.function(family, &[source], target);
        Ok(Lowered::of(self.engine.apply(made, &[v.term()])?, to))
    }

    /// The whole part of a ratio is a function of it, given to be at most
    /// the ratio and less than one below it.
    fn whole_part(
        &mut self,
        v: Value<'m, 's>,
        ratio: &Sort<'m, 's>,
        int: &Sort<'m, 's>,
    ) -> Value<'m, 's> {
        let v = v?;
        let is_new = self.families.whole_part.get().is_none();
        let family = *self
            .families
            .whole_part
            .get_or_init(|| self.engine.family());
        let made = (self.engine).function(family, &[SolverSort::RAT], SolverSort::INT);
        let bounds = |w: &mut Self, x: &Lowered<'m, 's>, whole: &Lowered<'m, 's>| {
            let low = w.inject(Ok(whole.clone()), int, ratio);
            let one = w.number(Rational::from(1), ratio);
            let high = w.add(low.clone(), one, ratio);
            let above = w.at_most(low, Ok(x.clone()), ratio);
            let below = w.less(Ok(x.clone()), high, ratio);
            w.and(above, below)
        };
        if is_new {
            let (law, ()) = Engine::<SolverKey>::law(
                self,
                &[],
                Unfolds::Every,
                &[SolverSort::RAT],
                |w, vars| {
                    let x = Lowered::of(vars[0], ratio);
                    let w_x = Lowered::of(w.engine.apply(made, &[vars[0]])?, int);
                    let holds = bounds(w, &x, &w_x)?;
                    let triggers = vec![vec![w_x.term()]];
                    Ok::<_, NoTerm<'m>>((Stated { holds, triggers }, ()))
                },
            )?;
            self.goal.give(Source::Built, Ok(law));
        }
        let whole = self.engine.fit(v.term(), SolverSort::RAT)?;
        let whole = Lowered::of(self.engine.apply(made, &[whole])?, int);
        let holds = bounds(self, &v, &whole);
        self.give(Source::Built, holds);
        Ok(whole)
    }

    /// The first case that holds, as an `ite` chain over the cases in order,
    /// which ends in the last case where they cover and else in a value of
    /// its own.
    fn choose(
        &mut self,
        sort: &Sort<'m, 's>,
        cases: Vec<(Truth<'m, 's>, Value<'m, 's>)>,
        covers: bool,
    ) -> Value<'m, 's> {
        let mut each = Vec::with_capacity(cases.len());
        for (when, value) in cases {
            each.push((when?, value?));
        }
        let (mut chosen, rest) = match each.split_last() {
            Some(((_, last), rest)) if covers => (last.term(), rest),
            _ => (self.own(sort)?.term(), each.as_slice()),
        };
        for (when, value) in rest.iter().rev() {
            chosen = self.engine.ite(*when, value.term(), chosen)?;
        }
        if covers && let Ok(chosen_set) = chosen.narrow::<Sx<'s, SetS>>() {
            self.record_superset_choose(chosen_set, &each);
        }
        Ok(Lowered::of(chosen, sort))
    }

    fn failed(&mut self, why: Unmeant<'m>, sort: &Sort<'m, 's>) -> Value<'m, 's> {
        let _ = sort;
        Err(match NoTerm::from(why) {
            // Reading the goal took all the work of the pass, so nothing was searched.
            NoTerm::Undecided(Blocker::Solver(unknown, None)) => {
                let trace = SolverTrace {
                    pass: self.pass.label(),
                    stage: "reading",
                    trace: SearchTrace {
                        owing: "none",
                        budget_start: self.share.work,
                        work_spent: self.engine.built(),
                        ..SearchTrace::default()
                    },
                    top_givens: Vec::new(),
                };
                Blocker::Solver(unknown, Some(Box::new(trace))).into()
            }
            why => why,
        })
    }
}
