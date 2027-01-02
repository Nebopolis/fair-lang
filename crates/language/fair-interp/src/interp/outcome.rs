//! What the rules of a call ask where it is made: that the state before meets what they
//! say of it, and that some outcome meets all else.
//!
//! No outcome is searched for. The rules state it: what a rule says a primed place or the
//! result is (`x' := e`, `x' :∈ T`) is what the call leaves there, and a place no rule says
//! that of stays as it was. The rules then have to hold of it. Where they leave a choice, a
//! rule graded `may` states one of the outcomes they allow, which is asked once for the effect
//! and serves each call its `when` holds at.

use std::rc::Rc;

use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{AnswerId, Callable, FieldId, Generic, OpId, RuleId};
use fair_sema::model::effects::Site as EffectSite;
use fair_sema::model::lone::ServedCall;
use fair_sema::model::place::{Part as PlacePart, Place, Reach as PlaceReach, Root};
use fair_syntax::NodeRef;
use fair_terms::{
    Becomes, Binder, Binding, Callee, Form, Logic, Operation, PlaceRoot, ReadBy, StepMade, TermRef,
    Viewed,
};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim, Value};

use crate::moment::Moment;

use super::atom::{Atom, AtomOf};
use super::case::Case;
use super::forms::known_of;
use super::handles::{Given, GivenOf, Why};
use super::machine::opened_rule;
use super::precondition::{CallRule, Post, domain_touches_post, term_touches_post};
use super::session::{
    BoundLocals, LocalBound, MadeAt, Meaning, Meant, Opening, Opens, Session, Truthful,
};
use super::theory::{Theory, World};
use super::truths::{self, Reach, both, either, is_known, then};

/// How deep the calls that rules name may be nested.
const MAX_NAMED_DEPTH: usize = 8;

/// What one part of the question about a call asks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AskedOf {
    /// What the rule says of the state the call is made in.
    Before(RuleId),
    /// That the rule holds of the outcome the rules state.
    Rule(RuleId),
    /// That what the call gives, or leaves, is of its type.
    Typed,
    /// That the outcome is one the step has.
    Step,
}

impl AskedOf {
    /// The rule that asks it.
    pub(super) const fn rule(self) -> Option<RuleId> {
        match self {
            Self::Before(rule) | Self::Rule(rule) => Some(rule),
            Self::Typed | Self::Step => None,
        }
    }

    /// What says it, where it is taken as given: whoever makes the call meets it.
    pub(super) const fn given(self) -> GivenOf {
        match self.rule() {
            Some(rule) => GivenOf::Rule(rule, None),
            None => GivenOf::Step,
        }
    }
}

/// One part of the question about a call.
#[derive(Clone)]
pub(super) struct Asks<T> {
    pub(super) of: AskedOf,
    pub(super) holds: T,
}

/// Which places that the rules say something of are asked to be left within their types.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Typing {
    /// Each: nothing else asks it.
    Every,
    /// Those that a later call of the step writes again: what the step leaves in any other
    /// is asked of the step.
    WrittenAgain,
}

/// A place that something which ends at a moment states or leaves open.
pub(super) struct StatedPlace<T> {
    /// The place, after that moment.
    atom: Atom,
    /// The parts of it that the same call states in some state, so that it leaves none of
    /// them open.
    but: Vec<Place>,
    /// Where it is stated or left open.
    there: T,
}

/// What the outcome of a call is read from beside its rules.
pub(super) struct Outcome<'m, W: Theory<'m>> {
    /// The moment the call leaves.
    pub(super) to: Moment,
    /// What stands where no rule says what a place holds, in place of what it held before.
    pub(super) otherwise: Vec<(Atom, W::Value)>,
    pub(super) typing: Typing,
    /// Places stated by some rule of the call in some state (static fact from `fair-sema`).
    pub(super) ever_stated: PlaceReach,
}

/// What else holds of an outcome, asked once its places are told.
pub(super) type Beside<'x, 'm, W> =
    &'x mut dyn FnMut(&mut Session<'m, W>, &mut W) -> Vec<Truthful<'m, W>>;

/// The rules of the call asked about, while what it leaves is read from them.
pub(super) struct Telling<'m, W: World<'m>> {
    rules: Rc<[CallRule<'m, W>]>,
    outcome: Rc<Outcome<'m, W>>,
    /// What each rule read so far calls the result or the answer of its call.
    gives: Vec<(Atom, TyId, NodeRef)>,
    /// The whole of each thing a rule primes a part of, with its type.
    wholes: Vec<(Atom, TyId, NodeRef)>,
    /// Each atom whose value is being read from the rules, the outermost first.
    open: Vec<Atom>,
    /// Whether a read asked for one of those: what it is part of says no value.
    is_circle: bool,
    /// The outermost of those that a read asked for since the innermost was opened.
    turns_on: Option<usize>,
    /// Each atom that the rules say the value of, or that is a place they say nothing of.
    said: Vec<Atom>,
    /// Each atom that was read and that no rule says the value of in any state.
    unsaid: Vec<Atom>,
    /// Each atom whose every stated value is of its type by the type of the term that says it.
    typed: Vec<Atom>,
}

/// What the rules of a call say of one atom.
struct Said<'m, W: World<'m>> {
    /// Each value it is said to have, with where.
    cases: Vec<(W::Truth, W::Value)>,
    /// Where a pattern is said to take it, or a function of the run to give something of it,
    /// each with that.
    reads: Vec<(Option<Callable>, W::Truth, W::Truth)>,
    is_in_parts: bool,
    /// Whether each value is of its type by the type of the term that says it.
    is_typed: bool,
    /// What it is a part of, where one of those is said to give something of it.
    whole: Option<(Atom, TyId)>,
}

/// One condition a rule states, in the frame it is read in.
struct Part<'m, T> {
    rule: RuleId,
    term: TermRef<'m>,
    /// Whether it, or what it stands under, reads what the call leaves.
    is_after: bool,
    /// Where the rule states it.
    there: T,
    /// Its truth, where the walk read it.
    truth: Option<T>,
}

/// What a walk of a rule is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reads {
    /// What it says of the state before, as what the call leaves is not told yet.
    Before,
    /// What it states the call leaves: of an `∨`, the first side whose conditions on the state
    /// before hold.
    Stated,
    /// Each condition that is to hold.
    Asked,
}

/// How the walk of one rule stands.
#[derive(Clone)]
struct Walk<'m> {
    rule: RuleId,
    post: Post<'m>,
    /// How many truths reached the rule as a whole.
    around: usize,
    reads: Reads,
    is_after: bool,
    depth: usize,
}

impl<'m> Walk<'m> {
    /// The walk under a condition, which `is_left` says whether it reads what the call
    /// leaves. None where it does and that is not told yet: a read of it now would stand for
    /// what the rules say of it.
    fn under(&self, is_left: bool) -> Option<Walk<'m>> {
        let is_after = self.is_after || is_left;
        (!is_after || self.reads != Reads::Before).then(|| Walk {
            is_after,
            ..self.clone()
        })
    }
}

/// How a place that a rule says something of stands to the one asked about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    Same,
    /// The one asked about is a part of it.
    Whole,
    /// It is a part of the one asked about.
    Part,
    Apart,
}

impl Stands {
    /// How `one` stands to `asked`.
    fn of(one: &Atom, asked: &Atom) -> Stands {
        if one == asked {
            Stands::Same
        } else if one.root != asked.root {
            Stands::Apart
        } else if asked.parts.starts_with(&one.parts) {
            Stands::Whole
        } else if one.parts.starts_with(&asked.parts) {
            Stands::Part
        } else {
            Stands::Apart
        }
    }
}

/// `t` at the type it was written of: the same value read at another type is the same
/// place.
fn as_written(t: TermRef<'_>) -> TermRef<'_> {
    match t.form() {
        Form::Narrowed(inner) => as_written(inner),
        Form::Op(Operation::Coerce(how, inner)) if !how.changes_value() => as_written(inner),
        _ => t,
    }
}

/// Whether `t` reads what the call of its rule leaves: what that gives or writes, or whether
/// some call is made, which rests on what this one leaves where that one comes later.
fn reads_left(t: TermRef<'_>, post: &Post<'_>) -> bool {
    let names_one = |one: TermRef<'_>| matches!(one.form(), Form::Call(Callee::Made(_), ..));
    term_touches_post(t, post, false) || t.descendants().into_iter().any(names_one)
}

/// Whether `t` takes apart what the call of its rule leaves, so that what is beside it
/// reads that by the names it binds.
fn takes_left(t: TermRef<'_>, post: &Post<'_>) -> bool {
    let mut each = t.descendants().into_iter();
    each.any(|one| matches!(one.form(), Form::Takes(_)) && reads_left(one, post))
}

/// Reads one condition a rule states. It gives the truth of one that the walk left unread,
/// where it reads that.
type EachPart<'x, 'm, W> = &'x mut dyn FnMut(
    &mut Session<'m, W>,
    Part<'m, <W as Theory<'m>>::Truth>,
    &mut W,
) -> Result<Option<<W as Theory<'m>>::Truth>, Why>;

impl<'m, W: World<'m>> Session<'m, W> {
    /// What the rules `must` of a call ask where it is made, with `may` those that state an
    /// outcome they allow: first what each says of the state before.
    pub(super) fn call_asks(
        &mut self,
        (must, may): (Vec<CallRule<'m, W>>, &[CallRule<'m, W>]),
        outcome: Outcome<'m, W>,
        beside: Beside<'_, 'm, W>,
        w: &mut W,
    ) -> Result<Vec<Asks<W::Truth>>, Why> {
        let before = self.asked_before(&must, w);
        let mut asks = self.read_or_failed(before, w);
        let mut allowed = Vec::with_capacity(may.len());
        for rule in may {
            allowed.extend(self.allowed_where(rule, w)?);
        }
        let allowed = truths::any(allowed, w);
        if is_known(&allowed, true, w) {
            return Ok(asks);
        }
        let stands = match self.outcome_stands(must, outcome, beside, w) {
            // The others state no outcome, so the rules that allow one have to in each state.
            Err(Why::Unsaid(_)) if !may.is_empty() => vec![Asks {
                of: AskedOf::Step,
                holds: w.truth_of(false),
            }],
            stands => stands?,
        };
        asks.extend(stands.into_iter().map(|one| Asks {
            holds: either(allowed.clone(), &one.holds, w),
            ..one
        }));
        Ok(asks)
    }

    /// What each of `rules` says of the state the call is made in.
    pub(super) fn asked_before(
        &mut self,
        rules: &[CallRule<'m, W>],
        w: &mut W,
    ) -> Vec<Asks<Truthful<'m, W>>> {
        let mut asks = Vec::new();
        for rule in rules {
            let mut each = |_: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                if let Some(truth) = part.truth.filter(|_| !part.is_after) {
                    asks.push(Asks {
                        of: AskedOf::Before(part.rule),
                        holds: Ok(then(part.there, &truth, w)),
                    });
                }
                Ok(None)
            };
            if let Err(why) = self.each_part(rule, Reads::Before, &mut each, w) {
                asks.push(Asks {
                    of: AskedOf::Before(rule.rule),
                    holds: Err(why),
                });
            }
        }
        asks
    }

    /// `asks`, each that does not read as one that nothing decides: the others are asked.
    fn read_or_failed(
        &mut self,
        asks: Vec<Asks<Truthful<'m, W>>>,
        w: &mut W,
    ) -> Vec<Asks<W::Truth>> {
        let each = asks.into_iter().map(|one| Asks {
            of: one.of,
            holds: self.truth_or_failed(one.holds, w),
        });
        each.collect()
    }

    /// Where `rule`, graded `may`, allows its outcome: where its `when` holds, and what it
    /// says of the state before. None where its `when` reads what the call leaves.
    pub(super) fn allowed_where(
        &mut self,
        rule: &CallRule<'m, W>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let mut all = Vec::new();
        if let Some(when) = rule.contract.when() {
            if reads_left(when, &rule.post) {
                return Ok(None);
            }
            let (frame, bound) = (rule.frame.clone(), rule.bound.clone());
            all.push(self.framed(frame, bound, |s| s.truth_term(when, w))?);
        }
        for one in self.asked_before(std::slice::from_ref(rule), w) {
            all.push(one.holds?);
        }
        Ok(Some(truths::all(all, w)))
    }

    /// That the outcome `rules` state is one they allow, and what `beside` says of it. Of
    /// two values said of one place, the first stands.
    pub(super) fn outcome_stands(
        &mut self,
        rules: Vec<CallRule<'m, W>>,
        outcome: Outcome<'m, W>,
        beside: Beside<'_, 'm, W>,
        w: &mut W,
    ) -> Result<Vec<Asks<W::Truth>>, Why> {
        let rules: Rc<[CallRule<'m, W>]> = rules.into();
        let typing = outcome.typing;
        self.telling = Some(Telling {
            rules: Rc::clone(&rules),
            outcome: Rc::new(outcome),
            gives: Vec::new(),
            wholes: Vec::new(),
            open: Vec::new(),
            is_circle: false,
            turns_on: None,
            said: Vec::new(),
            unsaid: Vec::new(),
            typed: Vec::new(),
        });
        let mut asks = self.rules_hold(&rules, w);
        let mut each = asks.iter().map(|one| one.holds.as_ref().err());
        if let Some(why) = each.find_map(|why| why.filter(|why| matches!(why, Why::Unsaid(_)))) {
            let why = why.clone();
            self.telling = None;
            return Err(why);
        }
        asks.extend(beside(self, w).into_iter().map(|holds| Asks {
            of: AskedOf::Step,
            holds,
        }));
        asks.extend(self.typed_left(typing, w).into_iter().map(|holds| Asks {
            of: AskedOf::Typed,
            holds,
        }));
        self.telling = None;
        Ok(self.read_or_failed(asks, w))
    }

    /// That each of `rules` holds of what they say their call leaves.
    fn rules_hold(&mut self, rules: &[CallRule<'m, W>], w: &mut W) -> Vec<Asks<Truthful<'m, W>>> {
        // Each place is told outside every binder, so that all reads of it are one value.
        // What does not read is asked below, and does not there.
        for rule in rules {
            let mut each = |s: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                let _ = s.tell(part.term, w);
                Ok(None)
            };
            let _ = self.each_part(rule, Reads::Stated, &mut each, w);
        }
        let mut asks = Vec::new();
        for rule in rules {
            let mut each = |s: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                if !part.is_after {
                    return Ok(None);
                }
                let truth = match (part.truth, s.unsaid_in(part.term)) {
                    (_, Some(left)) => Err(Why::Unsaid(left)),
                    (Some(truth), None) => Ok(truth),
                    (None, None) => s.truth_term(part.term, w),
                };
                let read = truth.as_ref().ok().cloned();
                asks.push(Asks {
                    of: AskedOf::Rule(part.rule),
                    holds: truth.map(|truth| then(part.there, &truth, w)),
                });
                Ok(read)
            };
            if let Err(why) = self.each_part(rule, Reads::Asked, &mut each, w) {
                asks.push(Asks {
                    of: AskedOf::Rule(rule.rule),
                    holds: Err(why),
                });
            }
        }
        asks
    }

    /// What the condition `t` limits of what the call leaves or gives, where no rule says what
    /// that is. A condition that says itself what one is limits none.
    fn unsaid_in(&self, t: TermRef<'m>) -> Option<Atom> {
        let telling = self.telling.as_ref()?;
        // Of the values of one case, a rule may say what one is in others.
        if telling.unsaid.is_empty() || self.case.is_some() {
            return None;
        }
        if let Some((left, becomes)) = t.outcome() {
            let valid_any = match becomes {
                Becomes::Value(_) => true,
                Becomes::Any(of_ty) => self.model.signed().asks(self.resolved(of_ty)).is_empty(),
            };
            let states = valid_any && self.left_at(left).is_some();
            if states {
                return None;
            }
        }
        let mut each = t.descendants().into_iter().map(as_written);
        each.find_map(|one| self.left_at(one).filter(|at| telling.unsaid.contains(at)))
    }

    /// That what the call gives and leaves is of its types, where the terms that say it do not
    /// show that by their own.
    fn typed_left(&mut self, typing: Typing, w: &mut W) -> Vec<Truthful<'m, W>> {
        let Some(telling) = &self.telling else {
            return Vec::new();
        };
        let to = telling.outcome.to;
        // What the rules say nothing of is any value of its type.
        let gives = telling.gives.iter();
        let mut typed: Vec<_> = gives
            .filter(|(atom, ..)| telling.said.contains(atom))
            .cloned()
            .collect();
        for (whole, ty, at) in &telling.wholes {
            let is_asked = match typing {
                Typing::Every => true,
                Typing::WrittenAgain => {
                    let of = whole.place();
                    let mut left = telling.said.iter().filter_map(Atom::place);
                    left.any(|place| {
                        of.as_ref().is_some_and(|of| of.holds(&place))
                            && self.is_written_after(to, &place)
                    })
                }
            };
            if is_asked {
                typed.push((whole.clone(), *ty, *at));
            }
        }
        typed.retain(|(atom, ..)| !telling.typed.contains(atom));
        let each = typed.into_iter().map(|(atom, ty, at)| {
            let value = self.atom(&atom, ty, at, w)?;
            self.of_type(&value, ty, at, w)?.into_truth(w)
        });
        each.collect()
    }

    /// Whether the step writes `place` after `to`.
    fn is_written_after(&self, to: Moment, place: &Place) -> bool {
        !self.kept_between(to, Moment::After, place)
    }

    /// Reads each thing `t` reads that its call leaves or gives.
    fn tell(&mut self, t: TermRef<'m>, w: &mut W) -> Result<(), Why> {
        for one in t.descendants().into_iter().map(as_written) {
            let Some(atom) = self.left_at(one) else {
                continue;
            };
            let at = one.at();
            if let Some(whole) = self.whole_left(one)
                && let Some(telling) = &mut self.telling
                && !telling.wholes.iter().any(|(one, ..)| *one == whole.0)
            {
                telling.wholes.push((whole.0, whole.1, at));
            }
            let ty = match atom.held_at() {
                Some(_) => self.place_ty(&atom),
                None => None,
            };
            self.atom(&atom, ty.unwrap_or_else(|| self.resolved(one.ty())), at, w)?;
        }
        Ok(())
    }

    /// The whole of what `t`, a primed place or a single-argument `reads_held`
    /// call on a primed held thing, is a part of, with its type.
    fn whole_left(&mut self, t: TermRef<'m>) -> Option<(Atom, TyId)> {
        if let Form::Call(Callee::Fn(of), _, args) = t.form()
            && self.model.reads_held(of)
            && args.len() == 1
        {
            let (root, next) = self.primed_held_at(args[0])?;
            let atom = Atom::of(AtomOf::Held(root, next)).with(PlacePart::Read(of));
            let ty = self
                .place_ty(&atom)
                .unwrap_or_else(|| self.resolved(t.ty()));
            return Some((atom, ty));
        }
        let Form::Primed(place) = t.form() else {
            return None;
        };
        let next = self.moments().1?;
        match place.root {
            PlaceRoot::Held(StatePlace::Store(_)) => None,
            PlaceRoot::Held(held) => {
                let atom = Atom::of(AtomOf::Held(self.model.root(held), next));
                let ty = self.place_ty(&atom)?;
                Some((atom, ty))
            }
            PlaceRoot::Local(local) => {
                if self.model.is_held_ty(local.ty()) {
                    return None;
                }
                let atom = self.local_left(local, next)?;
                if atom.held_at().is_some_and(|(r, _)| r.store().is_some()) {
                    return None;
                }
                Some((atom, self.resolved(local.ty())))
            }
        }
    }

    /// Whether a read just failed as it asked for a value that is being read from the rules.
    fn is_circle(&mut self) -> bool {
        (self.telling.as_mut()).is_some_and(|telling| std::mem::take(&mut telling.is_circle))
    }
}

/// The walk of the conditions a rule states.
impl<'m, W: World<'m>> Session<'m, W> {
    /// Gives `each` each condition `rule` states, in order, in the frame it is read in.
    fn each_part(
        &mut self,
        rule: &CallRule<'m, W>,
        reads: Reads,
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        let walk = Walk {
            rule: rule.rule,
            post: rule.post.clone(),
            around: self.reach.len(),
            reads,
            is_after: false,
            depth: 0,
        };
        self.parts_in(rule, &walk, each, w)
    }

    /// Gives `each` each condition `rule` states where `walk` stands.
    fn parts_in(
        &mut self,
        rule: &CallRule<'m, W>,
        walk: &Walk<'m>,
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        let contract = rule.contract;
        self.framed(rule.frame.clone(), rule.bound.clone(), |s| {
            s.note_given(&walk.post);
            match contract.when() {
                Some(when) => s.parts_where(walk, (when, contract.then()), each, w),
                None => s.parts_of(walk, contract.then(), each, w).map(drop),
            }
        })
    }

    /// Notes what stands for each value the rule in the frame on top says its call gives.
    fn note_given(&mut self, post: &Post<'m>) {
        for local in post.given() {
            let Ok(LocalBound::Place(atom)) = self.stands(*local) else {
                continue;
            };
            let ty = self.resolved(local.ty());
            if let Some(telling) = &mut self.telling
                && !telling.gives.iter().any(|(one, ..)| *one == atom)
            {
                telling.gives.push((atom, ty, local.at()));
            }
        }
    }

    /// The parts of `then`, stated where `when` holds.
    fn parts_where(
        &mut self,
        walk: &Walk<'m>,
        (when, then): (TermRef<'m>, TermRef<'m>),
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        let is_left = reads_left(when, &walk.post);
        let Some(walk) = walk.under(is_left) else {
            return Ok(());
        };
        let there = match self.truth_term(when, w) {
            Ok(there) => there,
            Err(_) if self.is_circle() => return Ok(()),
            Err(why) => return Err(why),
        };
        if is_known(&there, false, w) {
            return Ok(());
        }
        self.reached_by(Reach::Opening(there), w, |s, w| {
            s.parts_of(&walk, then, each, w).map(drop)
        })
    }

    /// The parts of `t`, which holds. Its truth, where all of it is read, is what the parts
    /// beside it are stated under.
    fn parts_of(
        &mut self,
        walk: &Walk<'m>,
        t: TermRef<'m>,
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        match t.form() {
            Form::Narrowed(inner) => return self.parts_of(walk, inner, each, w),
            Form::Op(Operation::Logic(Logic::And, sides)) => {
                return self.parts_of_both(walk, sides, each, w);
            }
            Form::Op(Operation::Logic(Logic::Or, sides)) if self.model.names_calls(t) => {
                self.parts_of_either(walk, (t, sides), each, w)?;
                return Ok(None);
            }
            Form::Op(Operation::Logic(Logic::Implies, [when, then])) => {
                self.parts_where(walk, (when, then), each, w)?;
                return Ok(None);
            }
            Form::Match(subjects, arms) => {
                let guards = arms.iter().filter_map(|arm| arm.when);
                let mut read = subjects.iter().copied().chain(guards);
                let is_left = read.any(|t| reads_left(t, &walk.post));
                let Some(walk) = walk.under(is_left) else {
                    return Ok(None);
                };
                let truth_ty = self.truth_ty()?;
                let read_arm = |s: &mut Self, body: TermRef<'m>, w: &mut W| {
                    s.parts_of(&walk, body, &mut *each, w)?;
                    Ok(Meant::known(Interim::from(Value::Truth(true)), truth_ty))
                };
                return match self.matched_with(&subjects, &arms, truth_ty, read_arm, w) {
                    Ok(_) => Ok(None),
                    Err(_) if self.is_circle() => Ok(None),
                    Err(why) => Err(why),
                };
            }
            Form::Binder(binder) if self.model.names_calls(t) => {
                if self.parts_of_members(walk, (t, &binder), &mut *each, w)? {
                    return Ok(None);
                }
            }
            Form::Call(callee, _, args) if walk.post.makes_calls() => {
                let is_made = matches!(callee, Callee::Made(_));
                if is_made || self.model.names_calls(t) {
                    let mut args_of = args.iter();
                    let is_left = args_of.any(|t| reads_left(*t, &walk.post));
                    let Some(walk) = &walk.under(is_left) else {
                        return Ok(None);
                    };
                    let call = (t, callee, &*args);
                    if is_made {
                        return self.parts_of_call(walk, call, each, w);
                    }
                    self.parts_of_body(walk, call, each, w)?;
                    return Ok(None);
                }
            }
            _ => {}
        }
        let is_after = walk.is_after || reads_left(t, &walk.post);
        // What a pattern binds is read by the parts beside it, and binds nothing while what it
        // is said to take is being told.
        let taken = match as_written(t).form() {
            Form::Takes(each) => Some(each),
            _ => None,
        };
        let binds = walk.reads != Reads::Before
            && taken
                .as_ref()
                .is_some_and(|each| each.iter().any(|(_, pat)| !pat.binds().is_empty()));
        let is_open = binds
            && taken
                .as_ref()
                .is_some_and(|each| each.iter().any(|(subject, _)| self.is_open(*subject)));
        let truth = if (!is_after || binds) && !is_open {
            match self.truth_term(t, w) {
                Ok(truth) => Some(truth),
                Err(_) if self.is_circle() => return Ok(Some(w.truth_of(false))),
                Err(why) => return Err(why),
            }
        } else {
            None
        };
        let part = Part {
            rule: walk.rule,
            term: t,
            is_after,
            there: self.reached_after(walk.around, w),
            truth: truth.clone(),
        };
        let read = each(self, part, w)?;
        Ok(if is_open {
            Some(w.truth_of(false))
        } else {
            truth.or(read)
        })
    }

    /// The parts of `a ∧ b`, those of `b` stated where `a` holds.
    fn parts_of_both(
        &mut self,
        walk: &Walk<'m>,
        [a, b]: [TermRef<'m>; 2],
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let left = self.parts_of(walk, a, &mut *each, w)?;
        let Some(walk) = &walk.under(takes_left(a, &walk.post)) else {
            return Ok(None);
        };
        let Some(left) = left else {
            // A value on the right may be of its type by the left alone, which is asked.
            let mut head = self.head().clone();
            head.rests.is_unshown = true;
            self.reheaded(head, |s| s.parts_of(walk, b, each, w))?;
            return Ok(None);
        };
        if is_known(&left, false, w) {
            return Ok(Some(left));
        }
        let right = self.reached_by(Reach::Opening(left.clone()), w, |s, w| {
            s.parts_of(walk, b, each, w)
        })?;
        Ok(right.map(|right| both(left, &right, w)))
    }

    /// The parts of the first of `sides`, those of the `∨` `t`, whose conditions on the state
    /// before hold. That one of them has such, where only those are read.
    fn parts_of_either(
        &mut self,
        walk: &Walk<'m>,
        (t, sides): (TermRef<'m>, [TermRef<'m>; 2]),
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        let mut met = Vec::with_capacity(sides.len());
        for side in sides {
            let mut all = Vec::new();
            let mut note = |_: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                if let Some(truth) = part.truth.filter(|_| !part.is_after) {
                    all.push(then(part.there, &truth, w));
                }
                Ok(None)
            };
            let before = Walk {
                reads: Reads::Before,
                is_after: false,
                ..walk.clone()
            };
            self.parts_of(&before, side, &mut note, w)?;
            met.push(truths::all(all, w));
        }
        if walk.reads == Reads::Before {
            let part = Part {
                rule: walk.rule,
                term: t,
                is_after: walk.is_after,
                there: self.reached_after(walk.around, w),
                truth: Some(truths::any(met, w)),
            };
            return each(self, part, w).map(drop);
        }
        let mut sooner: Option<W::Truth> = None;
        for (side, met) in sides.into_iter().zip(met) {
            let there = match sooner.clone() {
                Some(sooner) => both(w.not(sooner), &met, w),
                None => met.clone(),
            };
            sooner = Some(match sooner {
                Some(sooner) => either(sooner, &met, w),
                None => met,
            });
            if is_known(&there, false, w) {
                continue;
            }
            self.reached_by(Reach::Opening(there), w, |s, w| {
                s.parts_of(walk, side, &mut *each, w).map(drop)
            })?;
        }
        Ok(())
    }

    /// Whether what stands for `t` is being read from the rules.
    fn is_open(&self, t: TermRef<'m>) -> bool {
        let telling = self.telling.as_ref();
        self.left_at(t)
            .is_some_and(|left| telling.is_some_and(|telling| telling.open.contains(&left)))
    }

    /// The parts of the body of the `∀` `t` for each member it lists. False where it lists
    /// none that is known.
    fn parts_of_members(
        &mut self,
        walk: &Walk<'m>,
        (t, binder): (TermRef<'m>, &Binder<Viewed<'m>>),
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<bool, Why> {
        let Binder::Value {
            quant: Binding::Every,
            over,
            filter,
            body,
            ..
        } = binder
        else {
            return Ok(false);
        };
        if t.quantified_collection(self.model.signed()).is_some() {
            return Ok(false);
        }
        let is_left = domain_touches_post(over, &walk.post);
        let Some(walk) = &walk.under(is_left) else {
            return Ok(true);
        };
        let frames = match self.listed_frames(t, binder, w) {
            Ok(Some(frames)) => frames,
            Ok(None) => return Ok(false),
            Err(_) if self.is_circle() => return Ok(true),
            Err(why) => return Err(why),
        };
        for (head, bound) in frames {
            self.framed(head, bound, |s| match filter {
                Some(filter) => s.parts_where(walk, (*filter, *body), &mut *each, w),
                None => s.parts_of(walk, *body, &mut *each, w).map(drop),
            })?;
        }
        Ok(true)
    }

    /// The parts of the rules of the call `t` of `callee`, which a rule names and so says is
    /// made: it finds what the body finds and leaves what the body leaves.
    fn parts_of_call(
        &mut self,
        walk: &Walk<'m>,
        (t, callee, args): (TermRef<'m>, Callee, &[TermRef<'m>]),
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let (now, Some(next)) = self.moments() else {
            return Ok(None);
        };
        let lists = (callee.doer()).is_some_and(|doer| self.model.lists_calls(doer));
        // What the calls of its own list leave is read where a `do` makes it.
        if lists || walk.depth >= MAX_NAMED_DEPTH {
            return Err(Why::Unlisted(callee.symbol()));
        }
        let mut places = Vec::with_capacity(args.len());
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            places.push(self.arg_place_at(*arg, now));
            let value = self.meant(*arg, w);
            if value.is_err() && self.is_circle() {
                return Ok(None);
            }
            values.push(value);
        }
        let types = self.call_types(callee, t);
        let site = self.head().site(t.at());
        let mut arg_types: Vec<TyId> = args.iter().map(|arg| arg.ty()).collect();
        for (one, ty) in self.omitted_args((callee, &site, t.at()), &types, values.len(), w)? {
            values.push(one.value);
            arg_types.push(ty);
            places.push(one.place);
        }
        let made = MadeAt {
            callee,
            taken: None,
            args: values,
            types: arg_types,
            gives_at: self.gives_at(callee, &types).types,
            site,
        };
        let always = w.truth_of(true);
        let one = self.named_call(made, (always, types), places, (now, next));
        self.note_made(&one.made, walk.around, w);
        let argued = self.argued(&one);
        let rules = self.model.footprint(callee).rules();
        let call = ((callee, &one.made.site), rules);
        let rules = self.build_call_rules(call, (&argued, &one.types), (now, next), w)?;
        for rule in &rules {
            let stands = Walk {
                rule: rule.rule,
                post: rule.post.clone(),
                depth: walk.depth + 1,
                ..walk.clone()
            };
            self.parts_in(rule, &stands, &mut *each, w)?;
        }
        Ok(None)
    }

    /// Records that the call `made`, which a rule names, is made where the truths after the
    /// first `around` hold, once each value that this is read by is told.
    fn note_made(&mut self, made: &MadeAt<'m, W>, around: usize, w: &mut W) {
        let telling = self.telling.as_ref();
        let is_told = telling.is_some_and(|telling| telling.turns_on.is_none());
        let is_noted = (self.layers())
            .flat_map(|layer| layer.made.iter())
            .any(|one| one.site == made.site);
        if !is_told || is_noted {
            return;
        }
        let there = self.reached_after(around, w);
        self.innermost_mut().made.push(MadeAt {
            taken: Some(there),
            ..made.clone()
        });
        self.tie_gaves(w);
    }

    /// Where the truths after the first `around` hold.
    fn reached_after(&self, around: usize, w: &mut W) -> W::Truth {
        let reached = self.reach.get(around..).unwrap_or_default();
        let reached = reached.iter().map(|(_, by)| by.truth().clone()).collect();
        truths::all(reached, w)
    }

    /// The parts of the body of the function that `t` calls, which names a call.
    fn parts_of_body(
        &mut self,
        walk: &Walk<'m>,
        (t, callee, args): (TermRef<'m>, Callee, &[TermRef<'m>]),
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        let bodies = self.model.bodies();
        let of = callee.fn_id().filter(|_| walk.depth < MAX_NAMED_DEPTH);
        let body = of.and_then(|of| Some((of, bodies.sound(Callable::Fn(of))?)));
        let Some((of, body)) = body else {
            return Err(Why::Unlisted(callee.symbol()));
        };
        let mut bound: BoundLocals<'m, W> = Vec::with_capacity(args.len());
        for (param, arg) in body.params().iter().zip(args) {
            match self.meant(*arg, w) {
                Ok(value) => bound.push((*param, LocalBound::Value(value))),
                Err(_) if self.is_circle() => return Ok(()),
                Err(why) => return Err(why),
            }
        }
        let walk = Walk {
            post: Post::default(),
            depth: walk.depth + 1,
            ..walk.clone()
        };
        self.call_frame((Generic::Fn(of), t), None, bound, |s| {
            s.parts_of(&walk, body.root(), each, w).map(drop)
        })
    }
}

/// What the rules say a place holds.
impl<'m, W: World<'m>> Session<'m, W> {
    /// What the rules of the call asked about say `atom`, of the type `ty`, is: what it was
    /// before where they say nothing of a place. None where no call is asked about, or
    /// `atom` is nothing that it leaves or gives.
    pub(super) fn told_of(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<Option<Meant<'m, W>>, Why> {
        let Some(telling) = &mut self.telling else {
            return Ok(None);
        };
        let is_left = match &atom.root {
            AtomOf::Held(_, moment) => *moment == telling.outcome.to,
            root => root.is_given(),
        };
        if !is_left {
            return Ok(None);
        }
        if let Some(under) = telling.open.iter().position(|one| one == atom) {
            telling.is_circle = true;
            telling.turns_on = Some(telling.turns_on.map_or(under, |on| on.min(under)));
            return Err(Why::Nested(at));
        }
        let nth = telling.open.len();
        let around = telling.turns_on.take();
        telling.open.push(atom.clone());
        let told = self.whole(w, |s, w| s.told_as(atom, ty, at, w));
        let Some(telling) = &mut self.telling else {
            return Ok(None);
        };
        telling.open.pop();
        let turns_on = telling.turns_on.filter(|on| *on < nth);
        telling.turns_on = [around, turns_on].into_iter().flatten().min();
        let (value, is_said) = told?;
        // What was left out as it reads one that is open still may say more once that is told.
        if turns_on.is_some() && !is_said {
            telling.is_circle = true;
            return Err(Why::Nested(at));
        }
        if !is_said && !telling.unsaid.contains(atom) {
            telling.unsaid.push(atom.clone());
        }
        let Some(value) = value else {
            return Ok(None);
        };
        if turns_on.is_none() {
            telling.said.push(atom.clone());
            self.keep(atom, value.clone(), ty, at, w);
        }
        Meant::answer(value, self.resolved(ty), w).map(Some)
    }

    /// The value the rules say `atom` has, or that it had before, with whether some rule
    /// says one. Where they say one in some states alone, it is any value in the others if
    /// nothing held one before.
    fn told_as(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<(Option<W::Value>, bool), Why> {
        let always = w.truth_of(true);
        let Some(telling) = &self.telling else {
            return Ok((None, false));
        };
        let (rules, outcome) = (Rc::clone(&telling.rules), Rc::clone(&telling.outcome));
        let Said {
            mut cases,
            reads,
            is_in_parts,
            is_typed,
            whole,
        } = self.said_by(&rules, (atom, ty), at, w)?;
        if is_in_parts && let Ok(fields) = self.fields_of(ty) {
            return self.told_in_parts(atom, (ty, fields), at, w);
        }
        if (cases.last()).is_some_and(|(there, _)| is_known(there, true, w)) {
            self.told_typed(atom, is_typed);
            return Ok((self.first_of(cases, ty, w)?, true));
        }
        if let Some((whole, whole_ty)) = whole {
            let whole_ty = self.place_ty(&whole).unwrap_or(whole_ty);
            if let Some(mut value) = self.told_of(&whole, whole_ty, at, w)? {
                for part in &atom.parts[whole.parts.len()..] {
                    let Some(field) = part.field() else {
                        return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
                    };
                    let holder = value.ty;
                    value = self.read_field(value, field, holder, w)?;
                }
                return Ok((Some(self.value(value, w)?), true));
            }
        }
        // What is said by a value that is not told yet may be another once that is.
        let is_settled = (self.telling.as_ref()).is_some_and(|telling| telling.turns_on.is_none());
        if is_settled && !reads.is_empty() {
            let any_only = reads.iter().all(|(of, ..)| of.is_none());
            let there = self.read_as_said(reads, (atom, ty), at, w)?;
            let value = if any_only {
                self.fresh_unasked(atom, ty, at, w)?
            } else {
                self.fresh(atom, ty, at, w)?
            };
            cases.push((there, value));
        }
        let other = outcome.otherwise.iter().find(|(one, _)| one == atom);
        self.told_typed(atom, is_typed && other.is_none());
        let is_said = !cases.is_empty()
            || other.is_some()
            || atom
                .place()
                .is_some_and(|place| outcome.ever_stated.touches(|one| one.holds(&place)));
        let before = atom.held_at().map(|(_, to)| self.moment_before(to));
        let other = match (other, before) {
            (Some((_, value)), _) => Some(value.clone()),
            (None, Some(before)) => {
                let was = self.atom(&atom.at(before), ty, at, w)?;
                Some(self.value(was, w)?)
            }
            (None, None) if is_said => Some(self.fresh(atom, ty, at, w)?),
            (None, None) => None,
        };
        cases.extend(other.map(|value| (always, value)));
        Ok((self.first_of(cases, ty, w)?, is_said))
    }

    /// What `rules` say of `atom`, of the type `ty`.
    fn said_by(
        &mut self,
        rules: &[CallRule<'m, W>],
        (atom, ty): (&Atom, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Result<Said<'m, W>, Why> {
        let mut said = Said {
            cases: Vec::new(),
            reads: Vec::new(),
            is_in_parts: false,
            is_typed: true,
            whole: None,
        };
        for rule in rules {
            let mut each = |s: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                // What is said wherever the call is made leaves what follows it unread.
                if (said.cases.last()).is_some_and(|(there, _)| is_known(there, true, w))
                    || said
                        .reads
                        .iter()
                        .any(|(of, there, _)| of.is_none() && is_known(there, true, w))
                {
                    return Ok(None);
                }
                let Some((left, becomes)) = part.term.outcome() else {
                    return Ok(None);
                };
                if let Some(of) = s.left_at(left) {
                    match becomes {
                        Becomes::Value(value) => match Stands::of(&of, atom) {
                            Stands::Same | Stands::Whole => {
                                let path = &atom.parts[of.parts.len()..];
                                let val = s.stated_part(value, path, (ty, at), w);
                                if let Some(val) = s.unless_circle(val)? {
                                    said.is_typed &= path.is_empty() && s.is_typed(value, ty);
                                    said.cases.push((part.there.clone(), val));
                                }
                            }
                            Stands::Part => said.is_in_parts = true,
                            Stands::Apart => {}
                        },
                        Becomes::Any(of_ty) => {
                            let of_ty = s.resolved(of_ty);
                            if !s.model.signed().asks(of_ty).is_empty() {
                                return Ok(None);
                            }
                            match Stands::of(&of, atom) {
                                Stands::Same => {
                                    let is_one = s.left_is_any((left, of_ty), (atom, ty), w);
                                    if let Some(is_one) = s.unless_circle(is_one)? {
                                        said.is_typed &=
                                            s.model.signed().fits(of_ty, s.resolved(ty));
                                        said.reads.push((None, part.there.clone(), is_one));
                                    }
                                }
                                Stands::Whole => said.whole = Some((of, as_written(left).ty())),
                                Stands::Part => said.is_in_parts = true,
                                Stands::Apart => {}
                            }
                        }
                    }
                }
                Ok(None)
            };
            self.each_part(rule, Reads::Stated, &mut each, w)?;
        }
        Ok(said)
    }

    /// Keeps whether each value said of `atom` is of its type by the term that says it.
    fn told_typed(&mut self, atom: &Atom, is_typed: bool) {
        if let Some(telling) = self.telling.as_mut().filter(|_| is_typed) {
            telling.typed.push(atom.clone());
        }
    }

    /// Whether what `of` says is a value of the type `ty` by the type of its own term,
    /// which reads nothing that the call leaves or gives.
    fn is_typed(&self, of: TermRef<'m>, ty: TyId) -> bool {
        let is_left = |one: TermRef<'m>| self.left_at(as_written(one)).is_some();
        of.reads_one_state()
            && !of.descendants().into_iter().any(is_left)
            && (self.model.signed()).fits(self.resolved(of.own_ty()), self.resolved(ty))
    }

    /// What was read, or none where it asked for a value that is being read from the rules: it
    /// says what a place is by the place itself.
    fn unless_circle<T>(&mut self, read: Result<T, Why>) -> Result<Option<T>, Why> {
        match read {
            Ok(read) => Ok(Some(read)),
            Err(_) if self.is_circle() => Ok(None),
            Err(why) => Err(why),
        }
    }

    /// Gives that `atom` is a value of the type `ty` that the first `:∈` of `reads` allows
    /// and each function of `reads` gives what the first said of it says, and where some is
    /// said. A place may hold any such value.
    fn read_as_said(
        &mut self,
        reads: Vec<(Option<Callable>, W::Truth, W::Truth)>,
        (atom, ty): (&Atom, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        let mut all = Vec::with_capacity(reads.len());
        for (nth, (of, there, gives)) in reads.iter().enumerate() {
            let sooner = reads.iter().take(nth).filter(|(one, ..)| one == of);
            let sooner = sooner.map(|(_, there, _)| there.clone()).collect();
            let sooner = truths::any(sooner, w);
            all.push(then(there.clone(), &either(sooner, gives, w), w));
        }
        if reads.iter().any(|(of, ..)| of.is_some()) {
            let left = self.fresh(atom, ty, at, w)?;
            let left = Meant::answer(left, self.resolved(ty), w)?;
            all.push(self.of_type(&left, ty, at, w)?.into_truth(w)?);
        }
        for holds in all {
            let given = Given::new(GivenOf::Built, None, self.model);
            self.assume(Ok(holds), given, w);
        }
        let there = reads.into_iter().map(|(_, there, _)| there).collect();
        Ok(truths::any(there, w))
    }

    /// The value of the first of `cases` that holds, of which the last always does.
    fn first_of(
        &mut self,
        mut cases: Vec<(W::Truth, W::Value)>,
        ty: TyId,
        w: &mut W,
    ) -> Result<Option<W::Value>, Why> {
        if cases.len() < 2 {
            return Ok(cases.pop().map(|(_, value)| value));
        }
        let sort = self.sort_of(ty, w)?;
        Ok(Some(w.choose(&sort, cases, true)))
    }

    /// The same where the rules say what fields of it are: it is made of what each field is
    /// told to be.
    fn told_in_parts(
        &mut self,
        atom: &Atom,
        (ty, fields): (TyId, Vec<FieldId>),
        at: NodeRef,
        w: &mut W,
    ) -> Result<(Option<W::Value>, bool), Why> {
        let mut made = Vec::with_capacity(fields.len());
        for field in fields {
            let part_ty = self.field_ty(field, ty)?;
            made.push((field, self.atom(&atom.with_field(field), part_ty, at, w)?));
        }
        let whole = self.record_made(ty, made, w)?;
        Ok((Some(self.value(whole, w)?), true))
    }

    /// What `of` says the part at `path` of its place is, as a value of the type `ty`. That
    /// it is one is asked, and one that is none is another value there.
    fn stated_part(
        &mut self,
        of: TermRef<'m>,
        path: &[fair_sema::model::place::Part],
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let mut value = self.meant(of, w)?;
        for part in path {
            let field = part
                .field()
                .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
            let holder = value.ty;
            value = self.read_field(value, field, holder, w)?;
        }
        let value = self.narrowed(value, ty, at, w)?;
        self.value(value, w)
    }

    /// That `atom`, any value of `ty`'s form, is of `of_ty`, as `subject :∈ T` says.
    fn left_is_any(
        &mut self,
        (subject, of_ty): (TermRef<'m>, TyId),
        (atom, ty): (&Atom, TyId),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let left = self.fresh_unasked(atom, ty, subject.at(), w)?;
        let left = Meant::answer(left, self.resolved(ty), w)?;
        let left = self.read_at(left, subject.ty())?;
        self.in_type(&left, of_ty, subject.at(), w)?.into_truth(w)
    }

    /// The primed held root and moment `t` names, when `t` primes a held thing.
    fn primed_held_at(&self, t: TermRef<'m>) -> Option<(Root, Moment)> {
        let Form::Primed(place) = as_written(t).form() else {
            return None;
        };
        if !place.fields.is_empty() {
            return None;
        }
        let next = self.moments().1?;
        match place.root {
            PlaceRoot::Held(StatePlace::Store(id)) => Some((self.model.root(id), next)),
            PlaceRoot::Local(local) => {
                let atom = self.local_left(local, next)?;
                let (root, moment) = atom.held_at()?;
                (atom.parts.is_empty()
                    && (root.store().is_some() || self.model.is_held_ty(local.ty())))
                .then_some((root, moment))
            }
            PlaceRoot::Held(_) => None,
        }
    }

    /// What stands for `t` where that is a primed place, a single-argument
    /// `reads_held` call on a primed held thing, or what the call of its rule gives.
    fn left_at(&self, t: TermRef<'m>) -> Option<Atom> {
        match as_written(t).form() {
            Form::Call(Callee::Fn(of), _, args) if self.model.reads_held(of) && args.len() == 1 => {
                let (root, next) = self.primed_held_at(args[0])?;
                Some(Atom::of(AtomOf::Held(root, next)).with(PlacePart::Read(of)))
            }
            Form::Op(Operation::Field(field, base)) => {
                // What may be of another type, or none, has no field that is a place.
                let holder = self.resolved(as_written(base).ty());
                let types = self.model.signed().types();
                types.ty(holder).laid_out_by()?;
                Some(self.left_at(base)?.with_field(field))
            }
            Form::Primed(place) => {
                if self.primed_held_at(t).is_some() {
                    return None;
                }
                let next = self.moments().1?;
                let root = match place.root {
                    PlaceRoot::Held(held) => Atom::of(AtomOf::Held(self.model.root(held), next)),
                    PlaceRoot::Local(local) => self.local_left(local, next)?,
                };
                Some(root.under_fields(&place.fields))
            }
            Form::Local(local) => match self.stands(local) {
                Ok(LocalBound::Place(atom)) if atom.root.is_given() => Some(atom),
                Ok(_) | Err(_) => None,
            },
            _ => None,
        }
    }

    /// What stands for the place `local` names at `next`.
    fn local_left(&self, local: fair_terms::LocalRef<'m>, next: Moment) -> Option<Atom> {
        match self.stands(local) {
            Ok(LocalBound::Place(atom) | LocalBound::Provided(atom, ..)) => Some(atom.at(next)),
            Ok(LocalBound::Value(_)) => None,
            Err(_) => self.held_atom(local, next),
        }
    }

    /// Where one of `rules`, those of the calls a step makes, says what `place` or a part of it
    /// holds after the step. What a call writes there that no rule says is a value of its type.
    /// It is said everywhere where more than the calls change it, as the step's target does.
    pub(super) fn said_where(
        &mut self,
        place: &Place,
        rules: Result<Vec<CallRule<'m, W>>, Why>,
        w: &mut W,
    ) -> W::Truth {
        if !self.plan().is_some_and(|plan| plan.is_of_calls(place)) {
            return w.truth_of(true);
        }
        let mut said = Vec::new();
        let mut each = |s: &mut Self, part: Part<'m, W::Truth>, _: &mut W| {
            if s.is_said(part.term, place) {
                said.push(part.there);
            }
            Ok(None)
        };
        let read = rules.and_then(|rules| {
            let mut rules = rules.iter();
            rules.try_for_each(|rule| self.each_part(rule, Reads::Stated, &mut each, w))
        });
        if read.is_err() {
            return w.truth_of(true);
        }
        truths::any(said, w)
    }

    /// Whether the condition `t` says what `place` or a part of it holds after the step.
    fn is_said(&self, t: TermRef<'m>, place: &Place) -> bool {
        let Some((left, _)) = t.outcome() else {
            return false;
        };
        let is_of_place = |left: Atom| {
            let at = left.held_at().map(|(_, at)| at);
            at.zip(left.place()).is_some_and(|(at, of)| {
                Stands::of(&left, &Atom::held(place, at)) != Stands::Apart
                    && self.kept_between(at, Moment::After, &of)
            })
        };
        self.left_at(left).is_some_and(is_of_place)
    }

    /// Each thing that `rule`, a rule of a call the step makes, says the value of where it
    /// holds, with that value where it is known.
    pub(super) fn left_said(
        &mut self,
        rule: &CallRule<'m, W>,
        w: &mut W,
    ) -> Vec<(Atom, EvalValue)> {
        let mut said = Vec::new();
        let mut each = |s: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
            if !is_known(&part.there, true, w) {
                return Ok(None);
            }
            if let Some((left, Becomes::Value(value))) = part.term.outcome()
                && let Some(atom) = s.left_at(left)
            {
                let value = s.meant(value, w)?;
                let value = value.whole().and_then(|value| value.clone().leave().ok());
                said.extend(value.map(|value| (atom, value)));
            }
            Ok(None)
        };
        // What it says beside a part that does not read stands.
        let _ = self.each_part(rule, Reads::Asked, &mut each, w);
        said
    }
}

/// Recording stated places while the evaluator reads a step's calls and rules,
/// and emitting one stay sentence per place and moment:
/// `(something that ends at this moment states p, here) ∨ p' = p`.
impl<'m, W: World<'m>> Session<'m, W> {
    /// Carries `reach` from `callee`'s parameter space into the caller's places for `places`.
    pub(super) fn carry_reach(
        &self,
        callee: Callee,
        at: NodeRef,
        places: &[Option<Atom>],
        reach: &PlaceReach,
    ) -> PlaceReach {
        let Ok(passes) = callee.passes(self.model.signed().sigs()) else {
            return PlaceReach::NOTHING;
        };
        let args = passes
            .into_iter()
            .zip(places)
            .map(|(passed, atom)| (passed, atom.as_ref().and_then(Atom::place)))
            .collect();
        let site = EffectSite::given((callee, at), self.head().instance.place.clone(), args);
        site.carry(reach, true)
    }

    /// Carries `callee`'s static stated places into the caller's places for `places`.
    pub(super) fn carried_stated(
        &self,
        callee: Callee,
        at: NodeRef,
        places: &[Option<Atom>],
    ) -> PlaceReach {
        let mut stated = self.carry_reach(callee, at, places, &self.model.call_stated(callee));
        if let Some(served) = self.served_call(callee) {
            stated.join(served.stated);
        }
        stated
    }

    /// What a call of `callee` does where it is served, for an op that a flow carries.
    pub(super) fn served_call(&self, callee: Callee) -> Option<ServedCall> {
        let Callee::Made(StepMade::Op(op)) = callee else {
            return None;
        };
        let from = self
            .plan()
            .and_then(|plan| plan.caller_component(self.model));
        Some(self.model.served_call(from, op))
    }

    /// Notes what the call of `callee` leaves at `to`, made where `there` holds: the places that
    /// one of its rules states in some state, and those of `writes` that it leaves open.
    pub(super) fn note_call_ends(
        &mut self,
        to: Moment,
        (callee, at, places): (Callee, NodeRef, &[Option<Atom>]),
        writes: &PlaceReach,
        there: &W::Truth,
    ) {
        let ever_stated = self.carried_stated(callee, at, places);
        self.note_moment_stated(to, &ever_stated);
        self.note_open_writes(to, writes, &ever_stated, there);
        if let Some(served) = self.served_call(callee) {
            self.note_unsettled(to, &served.open);
        }
    }

    /// The `may` rule ids of `callee` (an effect's/definition's `allows`, or an op's `allowed_on_op`).
    pub(super) fn may_rule_ids(&self, callee: Callee) -> Vec<RuleId> {
        let mut ids: Vec<RuleId> = self.model.footprint(callee).allows().to_vec();
        if let Some((op, None)) = callee.stepped_on_value(self.model.signed().sigs()) {
            ids.extend(self.model.allowed_on_op(op).iter().copied());
        }
        ids
    }

    /// Records the static stated places for something ending at `to`.
    pub(super) fn note_moment_stated(&mut self, to: Moment, reach: &PlaceReach) {
        if reach
            .places()
            .is_some_and(std::collections::BTreeSet::is_empty)
        {
            return;
        }
        self.moment_stated
            .entry(to)
            .or_insert_with(|| PlaceReach::NOTHING)
            .join(reach.clone());
    }

    /// Notes a place stated directly (by a machine target, `step_of`, `do`-list,
    /// collection replacement, or an open write) at its moment.
    pub(super) fn note_stated_place(&mut self, atom: Atom, there: W::Truth) {
        if atom.held_at().is_some() {
            let but = Vec::new();
            self.stated_places.push(StatedPlace { atom, but, there });
        }
    }

    /// Notes places written at `to` that `ever_stated` states in no state, with `there`
    /// (the truth that the writer is made). Each is left open but for the parts of it that
    /// `ever_stated` states.
    pub(super) fn note_open_writes(
        &mut self,
        to: Moment,
        writes: &PlaceReach,
        ever_stated: &PlaceReach,
        there: &W::Truth,
    ) {
        let Some(places) = writes.places() else {
            self.no_stay_all.insert(to);
            return;
        };
        for place in places {
            if !ever_stated.touches(|s| s.holds(place)) {
                let stated = ever_stated.places().into_iter().flatten();
                self.stated_places.push(StatedPlace {
                    atom: Atom::held(place, to),
                    but: stated.filter(|s| place.holds(s)).cloned().collect(),
                    there: there.clone(),
                });
            }
        }
    }

    /// Marks the roots of all places in `reach` at `moment` as having no stay sentence.
    pub(super) fn note_unsettled(&mut self, moment: Moment, reach: &PlaceReach) {
        if let Some(places) = reach.places() {
            for place in places {
                self.no_stay.insert((moment, place.root()));
            }
        } else {
            self.no_stay_all.insert(moment);
        }
    }

    /// Marks the roots of all places that `rules` (in `doer`'s frame) state in some
    /// state at `moment` as having no stay sentence.
    pub(super) fn note_unread_rules(
        &mut self,
        moment: Moment,
        doer: &Place,
        rules: impl IntoIterator<Item = RuleId>,
    ) {
        let reach = self.model.stated_by_rules(doer, rules);
        self.note_unsettled(moment, &reach);
    }

    /// Marks the roots of all places that `rules` of `callee` (called with `places`)
    /// state in some state at `moment` as having no stay sentence.
    pub(super) fn note_unread_call_rules(
        &mut self,
        moment: Moment,
        (callee, at, places): (Callee, NodeRef, &[Option<Atom>]),
        rules: impl IntoIterator<Item = RuleId>,
    ) {
        let reach = if let Some(served) = self.served_call(callee) {
            served.stated
        } else {
            let raw = self.model.stated_by_rules(&Place::doer(), rules);
            self.carry_reach(callee, at, places, &raw)
        };
        self.note_unsettled(moment, &reach);
    }

    /// Marks the roots of all places stated by an unread [`CallRule`] as having no stay sentence.
    fn note_unread_call_rule(&mut self, rule: &CallRule<'m, W>) {
        let Some(to) = rule.frame.next else {
            return;
        };
        let reach = self
            .model
            .stated_by_rules(&rule.frame.instance.place, [rule.rule]);
        let Some(places) = reach.places() else {
            self.no_stay_all.insert(to);
            return;
        };
        for place in places {
            if place.root().given_by_call() {
                let mut found = false;
                for (_, bound) in &rule.bound {
                    if let LocalBound::Place(atom) | LocalBound::Provided(atom, ..) = bound
                        && let Some((root, _)) = atom.held_at()
                    {
                        self.no_stay.insert((to, root));
                        found = true;
                    }
                }
                if !found {
                    self.no_stay_all.insert(to);
                }
            } else {
                self.no_stay.insert((to, place.root()));
            }
        }
    }

    /// Whether some rule ending at `moment` states `place` (or a place holding it)
    /// in some state, and its root is not marked unsettled.
    pub(super) fn is_ever_stated(&self, moment: Moment, place: &Place) -> bool {
        !self.no_stay_all.contains(&moment)
            && !self.no_stay.contains(&(moment, place.root()))
            && self
                .moment_stated
                .get(&moment)
                .is_some_and(|reach| reach.touches(|one| one.holds(place)))
    }

    /// Whether the evaluator is currently reading a callee's or serving step's rules.
    fn in_callee_rules(&self) -> bool {
        let body = (self.env.heads().map(|head| head.opens)).find(|opens| opens.is_body());
        body == Some(Opens::Callee)
    }

    /// The whole of what has been reached since the step began.
    pub(super) fn reached_here(&self, w: &mut W) -> W::Truth {
        self.reached_after(0, w)
    }

    /// Called by the evaluator on `:=` and `:∈` terms while reading callee rules:
    /// records each stated place with the whole reach truth, or marks its root
    /// unsettled when inside an unexpanded binder or when `left_at` gives no atom.
    /// In `may` mode returns `true` so the outcome is not assumed or pushed onto `reach`.
    pub(super) fn note_outcome(&mut self, t: TermRef<'m>, w: &mut W) -> Option<Meaning<'m, W>> {
        let (left, becomes) = t.outcome()?;
        if self.telling.is_some() || !self.in_callee_rules() {
            return None;
        }
        let valid = match becomes {
            Becomes::Value(_) => true,
            Becomes::Any(of_ty) => self.model.signed().asks(self.resolved(of_ty)).is_empty(),
        };
        if valid {
            let direct = self.left_at(left);
            if let Some(atom) = direct.as_ref().filter(|atom| atom.held_at().is_some()) {
                if self.inside() {
                    if let Some((root, moment)) = atom.held_at() {
                        self.no_stay.insert((moment, root));
                    }
                } else {
                    let there = self.reached_here(w);
                    self.note_stated_place(atom.clone(), there);
                }
            } else if direct.is_none()
                && !matches!(
                    as_written(left).form(),
                    Form::Call(Callee::Fn(of), ..) if !self.model.reads_held(of)
                )
                && let Some(to) = self.moments().1
            {
                let mut any = false;
                for desc in left.descendants() {
                    if let Form::Primed(place) = desc.form() {
                        let root = match place.root {
                            PlaceRoot::Held(held) => Some(self.model.root(held)),
                            PlaceRoot::Local(local) => self
                                .local_left(local, to)
                                .and_then(|a| a.held_at())
                                .map(|(r, _)| r),
                        };
                        if let Some(root) = root {
                            self.no_stay.insert((to, root));
                            any = true;
                        }
                    }
                }
                if !any {
                    self.no_stay_all.insert(to);
                }
            }
        }
        self.in_may
            .is_some()
            .then(|| Ok(known_of(Value::Truth(true), t.ty())))
    }

    /// Reads `rule` in `may` mode solely to collect its stated places and their reach
    /// truths, without assuming its body. Marks stated roots unsettled on any read error.
    pub(super) fn collect_may_rule(&mut self, rule: &CallRule<'m, W>, w: &mut W) {
        let prev = self.in_may.replace(self.in_may.unwrap_or(0));
        let mut frame = rule.frame.clone();
        if !matches!(frame.reading, super::session::CallReading::Listed(_)) {
            frame.reading = super::session::CallReading::Make;
        }
        let read = self.rule_in(rule.contract, (frame, rule.bound.clone()), w);
        self.in_may = prev;
        if read.is_err() {
            self.note_unread_call_rule(rule);
        }
    }

    /// Collects stated places from a call named inside a `may` rule without recording
    /// the call as made.
    pub(super) fn collect_may_call(
        &mut self,
        (t, callee, args): (TermRef<'m>, Callee, &[TermRef<'m>]),
        w: &mut W,
    ) -> Result<(), Why> {
        let (now, Some(next)) = self.moments() else {
            return Ok(());
        };
        let Some(depth) = self.in_may else {
            return Ok(());
        };
        let mut places: Vec<Option<Atom>> =
            args.iter().map(|a| self.arg_place_at(*a, now)).collect();
        if depth >= MAX_NAMED_DEPTH {
            let ever = self.carried_stated(callee, t.at(), &places);
            self.note_unsettled(next, &ever);
            return Ok(());
        }
        let mut values: Vec<Meaning<'m, W>> = args.iter().map(|a| self.meant(*a, w)).collect();
        let types = self.call_types(callee, t);
        let site = self.head().site(t.at());
        let mut arg_types: Vec<TyId> = args.iter().map(|a| a.ty()).collect();
        for (one, ty) in self.omitted_args((callee, &site, t.at()), &types, values.len(), w)? {
            values.push(one.value);
            arg_types.push(ty);
            places.push(one.place);
        }
        let made = MadeAt {
            callee,
            taken: None,
            args: values,
            types: arg_types,
            gives_at: self.gives_at(callee, &types).types,
            site: site.clone(),
        };
        let one = self.named_call(made, (w.truth_of(true), types), places.clone(), (now, next));
        let argued = self.argued(&one);
        let rules = self.model.footprint(callee).rules();
        let must = match self.build_call_rules(
            ((callee, &site), rules),
            (&argued, &one.types),
            (now, next),
            w,
        ) {
            Ok(must) => must,
            Err(why) => {
                let ever = self.carried_stated(callee, t.at(), &places);
                self.note_unsettled(next, &ever);
                return Err(why);
            }
        };
        let may = match self.build_may_rules((callee, &site), (&argued, &one.types), (now, next), w)
        {
            Ok(may) => may,
            Err(why) => {
                let ever = self.carried_stated(callee, t.at(), &places);
                self.note_unsettled(next, &ever);
                return Err(why);
            }
        };
        self.in_may = Some(depth + 1);
        for rule in must.iter().chain(&may) {
            self.collect_may_rule(rule, w);
        }
        self.in_may = Some(depth);
        Ok(())
    }

    /// Whether something ending at `atom`'s moment states a strict part (field) of `atom`.
    fn has_stated_part(&self, atom: &Atom, place: &Place) -> bool {
        let Some((_, to)) = atom.held_at() else {
            return false;
        };
        let in_places = self
            .stated_places
            .iter()
            .any(|one| Stands::of(&one.atom, atom) == Stands::Part);
        let in_ever = self
            .moment_stated
            .get(&to)
            .is_some_and(|reach| reach.touches(|one| *one != *place && place.holds(one)));
        in_places || in_ever
    }

    /// Where something ending at `atom`'s moment stated `atom` (or a place holding it),
    /// returning `None` if an unsettled rule prevented tracking or a rule stated it
    /// unconditionally.
    pub(super) fn stated_truth(&self, atom: &Atom, w: &mut W) -> Option<W::Truth> {
        let (root, to) = atom.held_at()?;
        if self.no_stay_all.contains(&to) || self.no_stay.contains(&(to, root)) {
            return None;
        }
        let place = Place::at(root, &atom.parts);
        let mut matched = Vec::new();
        for one in &self.stated_places {
            if matches!(Stands::of(&one.atom, atom), Stands::Same | Stands::Whole)
                && !one.but.iter().any(|but| but.holds(&place))
            {
                if is_known(&one.there, true, w) {
                    return None;
                }
                matched.push(one.there.clone());
            }
        }
        Some(truths::any(matched, w))
    }

    /// Where any of `rules` states `target` (or a place holding it), evaluated in each
    /// rule's own frame (including when `instance.value` is bound to a member).
    pub(super) fn rules_state_place(
        &mut self,
        rules: &[CallRule<'m, W>],
        doer: &Place,
        target: &Place,
        w: &mut W,
    ) -> Result<W::Truth, Why> {
        let mut matched = Vec::new();
        for rule in rules {
            let mut each = |s: &mut Self, part: Part<'m, W::Truth>, _: &mut W| {
                if let Some((left, becomes)) = part.term.outcome() {
                    let valid = match becomes {
                        Becomes::Value(_) => true,
                        Becomes::Any(of_ty) => s.model.signed().asks(s.resolved(of_ty)).is_empty(),
                    };
                    if valid
                        && let Some((place_ref, _)) = as_written(left).place_after()
                        && let Some((rooted, fields)) = place_ref.rooted()
                    {
                        let place = match rooted {
                            fair_terms::Rooted::Instance => Some(doer.under_fields(fields)),
                            fair_terms::Rooted::Held(held) => {
                                Some(Place::at_fields(s.model.root(held), fields))
                            }
                            _ => None,
                        };
                        if place.is_some_and(|place| place.holds(target)) {
                            matched.push(part.there);
                        }
                    }
                }
                Ok(None)
            };
            match self.each_part(rule, Reads::Stated, &mut each, w) {
                Ok(()) | Err(Why::NoInstanceBefore(_)) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(truths::any(matched, w))
    }

    /// The one stay sentence for `atom` at its moment:
    /// `(something that ends at this moment states atom, here) ∨ atom = before`.
    pub(super) fn stay_for(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<Option<W::Truth>, Why> {
        let Some((root, to)) = atom.held_at() else {
            return Ok(None);
        };
        if root.is_var(self.model.vocab().now()) {
            return Ok(None);
        }
        let place = Place::at(root, &atom.parts);
        if !self
            .moment_stated
            .get(&to)
            .is_some_and(|reach| reach.touches(|one| one.holds(&place)))
        {
            return Ok(None);
        }
        let Some(stated) = self.stated_truth(atom, w) else {
            return Ok(None);
        };
        let was = self.atom(&atom.at(self.moment_before(to)), ty, at, w)?;
        if let Some(case) = self.case.clone().filter(Case::finds)
            && is_known(&stated, false, w)
            && let Some(value) = was.whole().and_then(|v| v.clone().leave().ok())
        {
            case.leaves(vec![(atom.clone(), value)]);
        }
        let is = self.atom(atom, ty, at, w)?;
        Ok(Some(either(stated, &self.equal(is, was, at, w)?, w)))
    }

    /// Emits `stay_for` once per written place and moment, repeating until no new
    /// written place is read.
    pub(super) fn give_stays(&mut self, w: &mut W) {
        if self.moment_stated.is_empty() || self.in_may.is_some() || self.telling.is_some() {
            return;
        }
        let Some(plan) = self.plan() else {
            return;
        };
        let at = match plan.of {
            super::plan::Planned::Step(step) => step.at(),
            super::plan::Planned::Lone(lone) => lone.at(),
            super::plan::Planned::End(end) => end.at(),
            super::plan::Planned::Settle(ref settle) => settle.root.at(),
        };
        let was_recording = std::mem::replace(&mut self.recording, false);
        loop {
            let emitted_before = self.emitted_stays.len();
            let atoms: Vec<(Atom, TyId)> = self
                .layers()
                .flat_map(|layer| layer.atoms.iter())
                .filter_map(|(a, _, ty)| {
                    a.held_at()
                        .filter(|(_, m)| !m.is_before())
                        .map(|_| (a.clone(), *ty))
                })
                .collect();
            for (atom, ty) in atoms {
                let Some((root, to)) = atom.held_at().filter(|_| self.is_left(&atom)) else {
                    continue;
                };
                if !self.moment_stated.contains_key(&to) || !self.emitted_stays.insert(atom.clone())
                {
                    continue;
                }
                let place = Place::at(root, &atom.parts);
                if self.has_stated_part(&atom, &place) {
                    if let Ok(fields) = self.fields_of(ty) {
                        for field in fields {
                            if let Ok(field_ty) = self.field_ty(field, ty) {
                                let _ = self.atom(&atom.with_field(field), field_ty, at, w);
                            }
                        }
                    }
                    continue;
                }
                match self.stay_for(&atom, ty, at, w) {
                    Ok(Some(truth)) => {
                        self.stays.push(truth.clone());
                        self.assume(Ok(truth), Given::new(GivenOf::Step, None, self.model), w);
                    }
                    Ok(None) => {}
                    Err(why) => {
                        self.assume(Err(why), Given::new(GivenOf::Step, None, self.model), w);
                    }
                }
            }
            if self.emitted_stays.len() == emitted_before {
                break;
            }
        }
        self.recording = was_recording;
    }

    /// Locals of an interface op contract rule `contract` bound for provider definition `answer`.
    pub(super) fn op_contract_bound(
        &mut self,
        op: OpId,
        answer: AnswerId,
        contract: fair_sema::term::Contract<'m>,
        w: &mut W,
    ) -> Result<BoundLocals<'m, W>, Why> {
        let ans = contract.answering();
        let mut bound: BoundLocals<'m, W> = ans
            .inputs
            .into_iter()
            .enumerate()
            .filter_map(|(at, one)| {
                let atom = Atom::held(
                    &Place::passed(fair_terms::Passed::Input(at)),
                    Moment::Before,
                );
                Some((one?, LocalBound::Place(atom)))
            })
            .collect();
        if let Some(this) = ans.this {
            let at = Atom::held(
                &Place::passed(fair_terms::Passed::Answering),
                Moment::Before,
            );
            bound.push((
                this,
                self.as_interface(LocalBound::Place(at), (answer, this.ty()), w)?,
            ));
        }
        if let Some(answer_local) = ans.answer {
            bound.push((
                answer_local,
                LocalBound::Place(Atom::of(AtomOf::Answer(op))),
            ));
        }
        Ok(bound)
    }

    /// Stay obligations that `op`'s contract places on provider definition `answer`.
    /// Returns an undecided error naming the rule and place when a contract rule cannot
    /// be read or a stay sentence cannot be formed for a written place.
    pub(super) fn op_contract_stays(
        &mut self,
        op: OpId,
        answer: AnswerId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<Vec<W::Truth>, Why> {
        if self
            .model
            .signed()
            .sigs()
            .of(op)
            .is_ok_and(|sig| sig.writes.is_empty())
        {
            return Ok(Vec::new());
        }
        let rules: Vec<RuleId> = self
            .model
            .promised(ReadBy::Op(op))
            .map(|(rule, _)| rule)
            .chain(self.model.allowed_on_op(op).iter().copied())
            .collect();
        if rules.is_empty() {
            return Ok(Vec::new());
        }
        let ever_stated = self.model.op_contract_stated(op);
        let saved_places = std::mem::take(&mut self.stated_places);
        let saved_moment = std::mem::take(&mut self.moment_stated);
        let saved_no_stay = std::mem::take(&mut self.no_stay);
        let saved_no_stay_all = std::mem::take(&mut self.no_stay_all);
        let result = self.collect_op_contract_stays(op, answer, &rules, &ever_stated, at, w);
        self.stated_places = saved_places;
        self.moment_stated = saved_moment;
        self.no_stay = saved_no_stay;
        self.no_stay_all = saved_no_stay_all;
        result
    }

    fn collect_op_contract_stays(
        &mut self,
        op: OpId,
        answer: AnswerId,
        rules: &[RuleId],
        ever_stated: &PlaceReach,
        at: NodeRef,
        w: &mut W,
    ) -> Result<Vec<W::Truth>, Why> {
        self.note_moment_stated(Moment::After, ever_stated);
        let mut rule_for_root: std::collections::HashMap<Root, RuleId> =
            std::collections::HashMap::new();
        let mut any_rule: Option<RuleId> = None;
        let saved_telling = self.telling.take();
        let collected: Result<(), Why> = self.whole(w, |s, w| {
            for &rule in rules {
                let contract = opened_rule(s.model, rule)?;
                let bound = s.op_contract_bound(op, answer, contract, w)?;
                let frame = Opening {
                    instance: s.standing_of(contract),
                    types: s.interface_types(answer, &[]),
                    mentions: true,
                    ..(s.head()).over(Opens::Callee, (Moment::Before, Some(Moment::After)))
                };
                let call_rule = s.rule_of_call((rule, contract), frame, bound);
                let prev_all = s.no_stay_all.len();
                s.collect_may_rule(&call_rule, w);
                for &(moment, root) in &s.no_stay {
                    if moment == Moment::After {
                        rule_for_root.entry(root).or_insert(rule);
                    }
                }
                if s.no_stay_all.len() > prev_all {
                    any_rule.get_or_insert(rule);
                }
            }
            Ok(())
        });
        self.telling = saved_telling;
        collected?;
        let signed = self.model.signed();
        let provider_ty = signed
            .sigs()
            .of(signed.names().symbols().owner(answer))
            .ok()
            .map(|sig| sig.provider);
        let frame = Opening {
            types: self.interface_types(answer, &[]),
            ..(self.head()).over(Opens::Goal, (Moment::Before, Some(Moment::After)))
        };
        let first_rule = rules[0];
        self.framed(frame, Vec::new(), |s| {
            let mut out = Vec::new();
            let mut work = op_written_places(s, op, provider_ty, first_rule)?;
            while let Some((atom, ty)) = work.pop() {
                let Some(place) = atom.place() else { continue };
                if s.no_stay_all.contains(&Moment::After)
                    || s.no_stay.contains(&(Moment::After, place.root()))
                {
                    let culprit = rule_for_root
                        .get(&place.root())
                        .copied()
                        .or(any_rule)
                        .unwrap_or(first_rule);
                    return Err(Why::UnsettledContract(culprit, atom));
                }
                if s.has_stated_part(&atom, &place) {
                    let fields = s
                        .fields_of(ty)
                        .map_err(|_| Why::UnsettledContract(first_rule, atom.clone()))?;
                    for field in fields {
                        work.push((atom.with_field(field), s.field_ty(field, ty)?));
                    }
                    continue;
                }
                if let Some(stay) = s.stay_for(&atom, ty, at, w)? {
                    out.push(stay);
                }
            }
            Ok(out)
        })
    }
}

/// Places an op's signature writes, paired with their resolved types under the current frame.
fn op_written_places<'m, W: World<'m>>(
    s: &mut Session<'m, W>,
    op: OpId,
    provider_ty: Option<TyId>,
    first_rule: RuleId,
) -> Result<Vec<(Atom, TyId)>, Why> {
    let sig = s
        .model
        .signed()
        .sigs()
        .of(op)
        .map_err(|why| Why::Error(why.clone()))?;
    let mut places = Vec::with_capacity(sig.writes.len());
    for op_place in &sig.writes {
        let (passed, fields, root_ty) = match op_place.input() {
            None => (fair_terms::Passed::Answering, &[][..], provider_ty),
            Some((i, f)) => (
                fair_terms::Passed::Input(i),
                f,
                sig.inputs.get(i).map(|p| p.value.ty),
            ),
        };
        let atom = Atom::held(&Place::passed(passed), Moment::After).under_fields(fields);
        let Some(mut ty) = root_ty.map(|t| s.resolved(t)) else {
            return Err(Why::UnsettledContract(first_rule, atom));
        };
        for &f in fields {
            ty = s
                .field_ty(f, ty)
                .map(|next| s.resolved(next))
                .map_err(|_| Why::UnsettledContract(first_rule, atom.clone()))?;
        }
        places.push((atom, ty));
    }
    Ok(places)
}
