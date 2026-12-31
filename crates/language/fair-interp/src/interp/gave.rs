//! What the calls of a step gave: each has a result of its own, and a read
//! of one names it by its callee and its arguments alone. A rule asked of the
//! step has to hold whichever call with those arguments the read is of, and
//! a rule the step assumes holds of each.

use std::rc::Rc;

use fair_terms::{Callee, Form, TermRef};

use super::atom::{Atom, AtomOf, Run, Site};
use super::calls::calling_of;
use super::handles::{AtTypes, CallAt, Entity, Given, GivenOf, Why};
use super::machine::opened_rule;
use super::session::{
    GaveRead, MadeAt, Meaning, Meant, Opening, Opens, Session, StepGiven, Truthful,
};
use super::step::{Called, Parts};
use super::theory::{Readout, Theory, World};
use super::truths::{Reach, both, is_known, then};

/// Which of the calls made with the arguments a read gives the read is of.
#[derive(Clone, Debug)]
pub(super) enum OfCall {
    /// Any of them, one for all that the goal reads.
    Any,
    /// Any of those made before the call at this site, which is given it.
    Before(Site),
    /// Any of them, one for the arguments of the call at this site that a rule names.
    Named(Site),
    /// The first of them, counted from the call at one of these sites, or
    /// from the first made.
    From(Rc<[Site]>),
}

impl OfCall {
    /// The first of them.
    pub(super) fn first() -> OfCall {
        OfCall::From(Rc::new([]))
    }
}

/// Each call a read may be of, by where the read is of it, with what it gave.
type GaveBy<'m, W> = Vec<(<W as Theory<'m>>::Truth, Meant<'m, W>)>;

impl<'m, W: World<'m>> Session<'m, W> {
    /// What the call `call_t` gave, read at `t`.
    pub(super) fn gave(
        &mut self,
        t: TermRef<'m>,
        call_t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let Form::Call(callee, _, args) = call_t.form() else {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        };
        let at = t.at();
        let written = self.call_args(&args, w)?;
        let sort = self.sort_of(t.ty(), w)?;
        let values = self.sorted_values(&written, w)?;
        let written: Vec<Meant<'m, W>> = written.into_iter().map(|(_, one)| one).collect();
        let callee = self.gives_at(callee, &self.call_types(callee, call_t));
        if !self.inside() && self.plan().is_some() {
            self.ensure_taking(w);
        }
        self.gave_reads += 1;
        let (of, body) = (self.head().gave_of.clone(), self.head().run.body().clone());
        let is_taking = matches!(self.given, StepGiven::Taking(_));
        // While the step is taken, not every call of it is known.
        let waits = is_taking && !matches!(of, OfCall::Before(_));
        let calls = self.may_have_given(callee, &body);
        let is_unmade = !waits && self.plan().is_some() && calls.is_empty();
        let calling = CallAt::new(calling_of(self.model, callee), at).unmade_where(is_unmade);
        let value = w.gave(calling, values, &sort);
        let read = GaveRead {
            callee,
            args: written,
            value: Meant::answer(value, self.resolved(t.ty()), w)?,
            at,
            of,
            body,
            is_tied: !waits,
        };
        let is_inside = self.inside();
        let gave = if waits && !is_inside {
            read.value.clone()
        } else {
            self.gave_one(&read, &calls, w)
        };
        if !is_inside {
            self.innermost_mut().gaves.push(read);
        }
        Ok(gave)
    }

    /// Ties each read that waited for the calls of the step to them.
    pub(super) fn tie_gaves(&mut self, w: &mut W) {
        for nth in 0..self.innermost().gaves.len() {
            let Some(read) = self.innermost_mut().gaves.get_mut(nth) else {
                return;
            };
            if std::mem::replace(&mut read.is_tied, true) {
                continue;
            }
            let read = read.clone();
            let calls = self.may_have_given(read.callee, &read.body);
            let each = self.gave_by(&read, &calls, w);
            self.assume_gave(&read, each, w);
        }
    }

    /// What `read`, which may be of each of `calls`, reads: what one of them
    /// gave where it is known to be of that one, else the value of its own, tied to them.
    fn gave_one(
        &mut self,
        read: &GaveRead<'m, W>,
        calls: &[MadeAt<'m, W>],
        w: &mut W,
    ) -> Meant<'m, W> {
        let each = self.gave_by(read, calls, w);
        let made = self.layers().flat_map(|layer| &layer.made);
        let is_of_several = made.filter(|made| made.may_give(read.callee)).count() > 1;
        if is_of_several
            && let Ok(each) = &each
            && let Some((_, gave)) = each.iter().find(|(is, _)| is_known(is, true, w))
        {
            return gave.clone();
        }
        self.assume_gave(read, each, w);
        read.value.clone()
    }

    /// Gives that `read` is what each call of `each` gave, where it is of that call.
    fn assume_gave(&mut self, read: &GaveRead<'m, W>, each: Result<GaveBy<'m, W>, Why>, w: &mut W) {
        let given = Given::new(GivenOf::Built, None, self.model);
        let each = match each {
            Ok(each) => each,
            Err(why) => return self.assume(Err(why), given, w),
        };
        for (is, gave) in each {
            let same = self.equal(read.value.clone(), gave, read.at, w);
            let tie = same.map(|same| then(is, &same, w));
            self.assume(tie, given.clone(), w);
        }
    }

    /// For each of `calls`, that `read` is of it, with what it gave: the step makes it with
    /// the arguments of `read`, and none of the others so made comes before it.
    fn gave_by(
        &mut self,
        read: &GaveRead<'m, W>,
        calls: &[MadeAt<'m, W>],
        w: &mut W,
    ) -> Result<GaveBy<'m, W>, Why> {
        let mut made = Vec::with_capacity(calls.len());
        for call in calls {
            made.push(self.made_with(call, &read.args, call.site.at, w)?);
        }
        let mut each = Vec::with_capacity(calls.len());
        for (nth, call) in calls.iter().enumerate() {
            let mut is = made[nth].clone();
            for (other, beside) in calls.iter().enumerate() {
                let is_unmade = |one: &W::Truth, w: &W| is_known(one, false, w);
                if is_unmade(&made[nth], w)
                    || is_unmade(&made[other], w)
                    || !self.may_share(call, beside, w)
                {
                    continue;
                }
                let before = self.comes_before((other, nth), &read.of, calls, w);
                let before = both(made[other].clone(), &before, w);
                let first = w.not(before);
                is = both(is, &first, w);
            }
            let gave = self.atom(&call.site.result(), read.value.ty, call.site.at, w)?;
            each.push((is, gave));
        }
        Ok(each)
    }

    /// That the first of two of `calls` comes before the second for a read of `of`.
    fn comes_before(
        &mut self,
        (one, other): (usize, usize),
        of: &OfCall,
        calls: &[MadeAt<'m, W>],
        w: &mut W,
    ) -> W::Truth {
        let by = match of {
            OfCall::From(sites) => {
                let from = calls.iter().position(|call| sites.contains(&call.site));
                let is_after = |nth: usize| from.is_some_and(|from| nth < from);
                return w.truth_of((is_after(one), one) < (is_after(other), other));
            }
            OfCall::Any => None,
            OfCall::Before(site) | OfCall::Named(site) => Some(site.clone()),
        };
        let sort = w.int_sort();
        let [first, second] = [one, other].map(|nth| {
            let site = calls[nth].site.clone();
            let read_at = (site.at, None);
            let atom = Atom::of(AtomOf::Rank(by.clone(), site));
            let entity = Entity::new(atom.clone(), true, None, read_at);
            let Ok(rank) = self.once(
                |memo| &mut memo.fresh,
                atom,
                |_, w| Ok::<_, std::convert::Infallible>(w.fresh(&sort, entity)),
                w,
            );
            rank
        });
        // Two of one rank come in the order they are made in.
        match (w.answered(&first), w.answered(&second)) {
            (Readout::Known(first), Readout::Known(second)) => {
                w.truth_of((first, one) < (second, other))
            }
            _ if one < other => w.at_most(first, second, &sort),
            _ => w.less(first, second, &sort),
        }
    }

    /// The calls that a read in `body` of what a call of `callee` gave may be
    /// of: those the body makes, at any depth, or where it makes none, each of the step's.
    fn may_have_given(&self, callee: AtTypes<Callee>, body: &Run) -> Vec<MadeAt<'m, W>> {
        let made = self.layers().flat_map(|layer| &layer.made);
        let (own, others): (Vec<_>, Vec<_>) = made
            .filter(|made| made.may_give(callee))
            .cloned()
            .partition(|made| made.site.run.is_within(body));
        if own.is_empty() { others } else { own }
    }

    /// Whether `one` and `other` are two calls that may be made with the same arguments.
    fn may_share(&mut self, one: &MadeAt<'m, W>, other: &MadeAt<'m, W>, w: &mut W) -> bool {
        // A call that two rules of one body name is one call.
        let is_named = |made: &MadeAt<'m, W>| {
            let mut named = self.layers().flat_map(|layer| &layer.named);
            named.any(|named| !named.by_do && named.made.site == made.site)
        };
        let is_one_body = one.site.run.body() == other.site.run.body();
        if one.site == other.site || is_one_body && is_named(one) && is_named(other) {
            return false;
        }
        one.args.iter().zip(&other.args).all(|args| {
            let (Ok(one_arg), Ok(other_arg)) = args else {
                return true;
            };
            let is_one_type = one_arg.ty == other_arg.ty;
            match self.equal(one_arg.clone(), other_arg.clone(), one.site.at, w) {
                Ok(same) => !is_known(&same, false, w),
                Err(_) => is_one_type,
            }
        })
    }

    /// Reads the rule of each of `calls`, and of each call that a rule names, again from each
    /// further call that a read in it may be of, then ties what waited for the step's calls.
    pub(super) fn settle_gaves(
        &mut self,
        (parts, calls): (&mut Parts<'m, W>, &mut Vec<Called<'m, W>>),
        w: &mut W,
    ) {
        let named = std::mem::take(&mut self.named_rules);
        if self.gave_reads > 0 {
            for nth in 0..calls.len() {
                for again in self.other_ways(&calls[nth], w) {
                    let holds = self.assumed_again(&again, w);
                    parts.push((again.given, holds));
                    calls.push(again);
                }
            }
            for (called, made) in &named {
                for again in self.other_ways(called, w) {
                    let there = Reach::Opening(made.clone());
                    let holds = self.reached_by(there, w, |s, w| s.assumed_again(&again, w));
                    let holds = holds.map(|holds| then(made.clone(), &holds, w));
                    parts.push((again.given, holds));
                }
            }
        }
        self.tie_gaves(w);
    }

    /// The truth of the rule of a call the step makes, read once more.
    fn assumed_again(&mut self, called: &Called<'m, W>, w: &mut W) -> Truthful<'m, W> {
        let contract = opened_rule(self.model, called.rule)?;
        let (now, next) = called.moments;
        let head = Opening {
            run: called.run.clone(),
            types: called.types.clone(),
            gave_of: called.gave_of.clone(),
            ..self.head().over(Opens::Callee, (now, Some(next)))
        };
        let rests = (self.rests_here(true), self.reaches);
        self.rule_in(contract, (head.resting(rests), called.bound.clone()), w)
    }

    /// `called` once for each further way its reads may each be of a call made with their
    /// arguments, where the callees whose results it reads are made more than once with some.
    fn other_ways(&mut self, called: &Called<'m, W>, w: &mut W) -> Vec<Called<'m, W>> {
        let Ok(contract) = opened_rule(self.model, called.rule) else {
            return Vec::new();
        };
        let mut callees: Vec<Callee> = Vec::new();
        for part in contract.when().into_iter().chain([contract.then()]) {
            for term in part.descendants() {
                if let Form::Gave(call) = term.form()
                    && let Form::Call(callee, ..) = call.form()
                    && !callees.contains(&callee)
                {
                    callees.push(callee);
                }
            }
        }
        let mut ways: Vec<Vec<Site>> = vec![Vec::new()];
        for callee in callees {
            let calls = self.may_have_given(AtTypes::any(callee), called.run.body());
            let mut from: Vec<Site> = Vec::new();
            for (nth, call) in calls.iter().enumerate() {
                let mut before = calls[..nth].iter();
                if nth == 0 || before.any(|beside| self.may_share(beside, call, w)) {
                    from.push(call.site.clone());
                }
            }
            if from.len() > 1 {
                let each = ways.iter().flat_map(|way| {
                    (from.iter()).map(|site| way.iter().chain([site]).cloned().collect())
                });
                ways = each.collect();
            }
        }
        // The first way is the one it was read in.
        let further = ways.into_iter().skip(1);
        further
            .map(|sites| Called {
                gave_of: OfCall::From(sites.into()),
                ..called.clone()
            })
            .collect()
    }
}
