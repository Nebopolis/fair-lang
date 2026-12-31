//! What the rules of a call ask where it is made: that the state before meets what they
//! say of it, and that some outcome meets all else.
//!
//! No outcome is searched for. The rules state it: what a rule says a primed place or the
//! result is (`x' = e`, `x'`, `¬ x'`, `x' ⇔ p`) is what the call leaves there, and a place
//! no rule says that of stays as it was. The rules then have to hold of it. Where they
//! leave a choice, a rule graded `may` states one of the outcomes they allow, which is
//! asked once for the effect and serves each call its `when` holds at.

use std::rc::Rc;

use fair_names::symbols::{Callable, FieldId, Generic, RuleId};
use fair_sema::model::place::{Place, Root};
use fair_sema::std_items::GivenFn;
use fair_syntax::NodeRef;
use fair_terms::{Binder, Binding, Callee, Form, Logic, Operation, PlaceRoot, TermRef, Viewed};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim, Value};

use crate::moment::Moment;

use super::atom::{Atom, AtomOf};
use super::calls::CallTarget;
use super::handles::{Given, GivenOf, Why};
use super::precondition::{CallRule, Post, names_calls, term_touches_post};
use super::session::{BoundLocals, LocalBound, MadeAt, Meaning, Meant, Session, Truthful};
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

/// What the outcome of a call is read from beside its rules.
pub(super) struct Outcome<'m, W: Theory<'m>> {
    /// The moment the call leaves.
    pub(super) to: Moment,
    /// What stands where no rule says what a place holds, in place of what it held before.
    pub(super) otherwise: Vec<(Atom, W::Value)>,
    pub(super) typing: Typing,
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

/// How the walk of one rule stands.
#[derive(Clone)]
struct Walk<'m> {
    rule: RuleId,
    post: Post<'m>,
    /// How many truths reached the rule as a whole.
    around: usize,
    is_after: bool,
    depth: usize,
}

/// What a condition says one place holds.
#[derive(Clone, Copy)]
enum Stated<'m> {
    /// The value of the term.
    Value(TermRef<'m>),
    /// This truth.
    Truth(bool),
}

/// Each side of `t`, a condition that holds, with what that says it is.
fn sides_of(t: TermRef<'_>) -> Vec<(TermRef<'_>, Stated<'_>)> {
    match t.form() {
        Form::Narrowed(inner) => sides_of(inner),
        Form::Op(Operation::Equal(_, _, [a, b]) | Operation::Logic(Logic::Iff, [a, b])) => {
            vec![(a, Stated::Value(b)), (b, Stated::Value(a))]
        }
        Form::Op(Operation::Not { of, .. }) => vec![(of, Stated::Truth(false))],
        _ => vec![(t, Stated::Truth(true))],
    }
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
        let mut asks = self.asked_before(&must, w)?;
        let mut allowed = Vec::with_capacity(may.len());
        for rule in may {
            allowed.extend(self.allowed_where(rule, w)?);
        }
        let allowed = truths::any(allowed, w);
        if is_known(&allowed, true, w) {
            return Ok(asks);
        }
        let stands = self.outcome_stands(must, outcome, beside, w)?;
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
    ) -> Result<Vec<Asks<W::Truth>>, Why> {
        let mut asks = Vec::new();
        for rule in rules {
            let mut each = |_: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                if let Some(truth) = part.truth.filter(|_| !part.is_after) {
                    asks.push(Asks {
                        of: AskedOf::Before(part.rule),
                        holds: then(part.there, &truth, w),
                    });
                }
                Ok(None)
            };
            self.each_part(rule, &mut each, w)?;
        }
        Ok(asks)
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
            if term_touches_post(when, &rule.post, false) {
                return Ok(None);
            }
            let (frame, bound) = (rule.frame.clone(), rule.bound.clone());
            all.push(self.framed(frame, bound, |s| s.truth_term(when, w))?);
        }
        let before = self.asked_before(std::slice::from_ref(rule), w)?;
        all.extend(before.into_iter().map(|one| one.holds));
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
        self.register_deterministic_made_calls(&rules, w);
        self.telling = Some(Telling {
            rules: Rc::clone(&rules),
            outcome: Rc::new(outcome),
            gives: Vec::new(),
            wholes: Vec::new(),
            open: Vec::new(),
            is_circle: false,
            turns_on: None,
            said: Vec::new(),
        });
        let mut asks = self.rules_hold(&rules, w);
        if let Ok(asks) = &mut asks {
            for holds in beside(self, w) {
                asks.push(Asks {
                    of: AskedOf::Step,
                    holds: self.truth_or_failed(holds, w),
                });
            }
        }
        let typed = asks.and_then(|asks| self.asks_types(asks, typing, w));
        self.telling = None;
        typed
    }

    /// That each of `rules` holds of what they say their call leaves.
    fn rules_hold(
        &mut self,
        rules: &[CallRule<'m, W>],
        w: &mut W,
    ) -> Result<Vec<Asks<W::Truth>>, Why> {
        // Each place is told outside every binder, so that all reads of it are one value.
        for rule in rules {
            let mut each = |s: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                s.tell(part.term, w)?;
                Ok(None)
            };
            self.each_part(rule, &mut each, w)?;
        }
        let mut asks = Vec::new();
        for rule in rules {
            let mut each = |s: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                if !part.is_after {
                    return Ok(None);
                }
                let truth = match part.truth {
                    Some(truth) => truth,
                    None => s.truth_term(part.term, w)?,
                };
                asks.push(Asks {
                    of: AskedOf::Rule(part.rule),
                    holds: then(part.there, &truth, w),
                });
                Ok(Some(truth))
            };
            self.each_part(rule, &mut each, w)?;
        }
        Ok(asks)
    }

    /// `asks`, then the types of what the call gives and leaves.
    fn asks_types(
        &mut self,
        mut asks: Vec<Asks<W::Truth>>,
        typing: Typing,
        w: &mut W,
    ) -> Result<Vec<Asks<W::Truth>>, Why> {
        let Some(telling) = &self.telling else {
            return Ok(asks);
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
        for (atom, ty, at) in typed {
            let value = self.atom(&atom, ty, at, w)?;
            let holds = self.of_type(&value, ty, at, w)?.into_truth(w)?;
            asks.push(Asks {
                of: AskedOf::Typed,
                holds,
            });
        }
        Ok(asks)
    }

    /// Whether the step writes `place` after `to`.
    fn is_written_after(&self, to: Moment, place: &Place) -> bool {
        !self.kept_between(to, Moment::After, place)
    }

    /// Reads each thing `t` reads that its call leaves or gives.
    fn tell(&mut self, t: TermRef<'m>, w: &mut W) -> Result<(), Why> {
        for one in t.descendants() {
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

    /// The whole of what `t`, a primed place, is a part of, with its type.
    fn whole_left(&mut self, t: TermRef<'m>) -> Option<(Atom, TyId)> {
        let Form::Primed(place) = t.form() else {
            return None;
        };
        let next = self.moments().1?;
        match place.root {
            PlaceRoot::Held(held) => {
                let atom = Atom::of(AtomOf::Held(Root::of(held), next));
                let ty = self.place_ty(&atom)?;
                Some((atom, ty))
            }
            PlaceRoot::Local(local) => {
                Some((self.local_left(local, next)?, self.resolved(local.ty())))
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
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        self.parts_in(rule, (self.reach.len(), false, 0), each, w)
    }

    /// The same of a rule that the truths after the first `around` reach, `is_after` whether
    /// one of them reads what the call leaves, `depth` calls down.
    fn parts_in(
        &mut self,
        rule: &CallRule<'m, W>,
        (around, is_after, depth): (usize, bool, usize),
        each: EachPart<'_, 'm, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        let contract = rule.contract;
        let walk = Walk {
            rule: rule.rule,
            post: rule.post.clone(),
            around,
            is_after,
            depth,
        };
        self.framed(rule.frame.clone(), rule.bound.clone(), |s| {
            s.note_given(&walk.post);
            match contract.when() {
                Some(when) => s.parts_where(&walk, (when, contract.then()), each, w),
                None => s.parts_of(&walk, contract.then(), each, w).map(drop),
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
        let there = match self.truth_term(when, w) {
            Ok(there) => there,
            Err(_) if self.is_circle() => return Ok(()),
            Err(why) => return Err(why),
        };
        if is_known(&there, false, w) {
            return Ok(());
        }
        let walk = Walk {
            is_after: walk.is_after || term_touches_post(when, &walk.post, false),
            ..walk.clone()
        };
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
            Form::Op(Operation::Logic(Logic::And, [a, b])) => {
                let left = self.parts_of(walk, a, &mut *each, w)?;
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
                return Ok(right.map(|right| both(left, &right, w)));
            }
            Form::Op(Operation::Logic(Logic::Implies, [when, then])) => {
                self.parts_where(walk, (when, then), each, w)?;
                return Ok(None);
            }
            Form::Match(subjects, arms) => {
                let guards = arms.iter().filter_map(|arm| arm.when);
                let mut read = subjects.iter().copied().chain(guards);
                let walk = Walk {
                    is_after: walk.is_after
                        || read.any(|t| term_touches_post(t, &walk.post, false)),
                    ..walk.clone()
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
            Form::Binder(binder) => {
                if self.parts_of_members(walk, (t, &binder), &mut *each, w)? {
                    return Ok(None);
                }
            }
            Form::Call(callee, _, args) if walk.post.makes_calls() => {
                if matches!(callee, Callee::Made(_)) {
                    self.parts_of_call(walk, (t, callee, &args), each, w)?;
                    return Ok(None);
                }
                if names_calls(self.model, t) {
                    self.parts_of_body(walk, (t, callee, &args), each, w)?;
                    return Ok(None);
                }
            }
            _ => {}
        }
        let is_after = walk.is_after || term_touches_post(t, &walk.post, walk.post.makes_calls());
        // What a pattern binds is read by the parts beside it.
        let truth = if !is_after || matches!(t.form(), Form::Takes(_)) {
            match self.truth_term(t, w) {
                Ok(truth) => Some(truth),
                Err(_) if self.is_circle() => return Ok(Some(w.truth_of(false))),
                Err(why) => return Err(why),
            }
        } else {
            None
        };
        let reached = self.reach.get(walk.around..).unwrap_or_default();
        let reached: Vec<W::Truth> = reached.iter().map(|(_, by)| by.truth().clone()).collect();
        let part = Part {
            rule: walk.rule,
            term: t,
            is_after,
            there: truths::all(reached, w),
            truth: truth.clone(),
        };
        let read = each(self, part, w)?;
        Ok(truth.or(read))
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
    ) -> Result<(), Why> {
        let (now, Some(next)) = self.moments() else {
            return Ok(());
        };
        // What the calls of its own list leave is read where a `do` makes it.
        let lists = (callee.doer()).is_some_and(|doer| self.model.lists_calls(doer));
        if lists || walk.depth >= MAX_NAMED_DEPTH {
            return Err(Why::Unlisted(callee.symbol()));
        }
        let mut places = Vec::with_capacity(args.len());
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            places.push(arg.place().and_then(|path| self.place_at(&path, now)));
            let value = self.meant(*arg, w);
            if value.is_err() && self.is_circle() {
                return Ok(());
            }
            values.push(value);
        }
        let types = self.call_types(callee, t);
        let made = MadeAt {
            callee,
            taken: None,
            args: values,
            types: args.iter().map(|arg| arg.ty()).collect(),
            gives_at: self.gives_at(callee, &types).types,
            site: self.head().site(t.at()),
        };
        let always = w.truth_of(true);
        let one = self.named_call(made, (always, types), places, (now, next));
        let argued = self.argued(&one);
        let rules = self.model.footprint(callee).rules();
        let call = ((callee, &one.made.site), rules);
        let rules = self.build_call_rules(call, (&argued, &one.types), (now, next), w)?;
        for rule in &rules {
            let stands = (walk.around, walk.is_after, walk.depth + 1);
            self.parts_in(rule, stands, &mut *each, w)?;
        }
        Ok(())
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
        let mut cases: Vec<(W::Truth, W::Value)> = Vec::new();
        // Where the run's own functions of it are said to give something, each with that.
        let mut reads: Vec<(Callable, W::Truth, W::Truth)> = Vec::new();
        let mut is_in_parts = false;
        for rule in rules.iter() {
            let mut each = |s: &mut Self, part: Part<'m, W::Truth>, w: &mut W| {
                // What is said wherever the call is made leaves what follows it unread.
                if (cases.last()).is_some_and(|(there, _)| is_known(there, true, w)) {
                    return Ok(None);
                }
                for (side, stated) in sides_of(part.term) {
                    let Some((of, args)) = s.reads_left(side, atom) else {
                        continue;
                    };
                    match s.left_reads((side, of, &args), stated, (atom, ty), w) {
                        Ok(gives) => reads.push((of, part.there.clone(), gives)),
                        Err(_) if s.is_circle() => {}
                        Err(why) => return Err(why),
                    }
                }
                for (of, stated) in s.stated_by(part.term) {
                    if of.root != atom.root {
                        continue;
                    }
                    let Some(path) = atom.fields.strip_prefix(&*of.fields) else {
                        is_in_parts |= of.fields.starts_with(&atom.fields);
                        continue;
                    };
                    match s.stated_part(stated, path, ty, w) {
                        Ok(value) => cases.push((part.there.clone(), value)),
                        // It says what the place is by the place itself.
                        Err(_) if s.is_circle() => {}
                        Err(why) => return Err(why),
                    }
                }
                Ok(None)
            };
            self.each_part(rule, &mut each, w)?;
        }
        if is_in_parts && let Ok(fields) = self.fields_of(ty) {
            return self.told_in_parts(atom, (ty, fields), at, w);
        }
        if (cases.last()).is_some_and(|(there, _)| is_known(there, true, w)) {
            return Ok((self.first_of(cases, ty, w)?, true));
        }
        // What is said by a value that is not told yet may be another once that is.
        let is_settled = (self.telling.as_ref()).is_some_and(|telling| telling.turns_on.is_none());
        if is_settled && !reads.is_empty() {
            let there = self.read_as_said(reads, (atom, ty), at, w)?;
            cases.push((there, self.fresh(atom, ty, at, w)?));
        }
        let is_said = !cases.is_empty();
        let other = outcome.otherwise.iter().find(|(one, _)| one == atom);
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

    /// Gives that `atom` is a value of the type `ty` that each function of `reads` gives what
    /// the first said of it says, and where some is said. A place may hold any value that one
    /// of these gives.
    fn read_as_said(
        &mut self,
        reads: Vec<(Callable, W::Truth, W::Truth)>,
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
        let left = self.fresh(atom, ty, at, w)?;
        let left = Meant::answer(left, self.resolved(ty), w)?;
        all.push(self.of_type(&left, ty, at, w)?.into_truth(w)?);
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
            made.push((field, self.atom(&atom.with(field), part_ty, at, w)?));
        }
        let whole = self.record_made(ty, made, w)?;
        Ok((Some(self.value(whole, w)?), true))
    }

    /// What `stated` says the part at `path` of its place is, as a value of the type `ty`.
    fn stated_part(
        &mut self,
        stated: Stated<'m>,
        path: &[FieldId],
        ty: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let mut value = self.stated_value(stated, w)?;
        for field in path {
            let holder = value.ty;
            value = self.read_field(value, *field, holder, w)?;
        }
        self.value(value.retyped(self.resolved(ty)), w)
    }

    fn stated_value(&mut self, stated: Stated<'m>, w: &mut W) -> Meaning<'m, W> {
        match stated {
            Stated::Value(of) => self.meant(of, w),
            Stated::Truth(holds) => {
                let ty = self.truth_ty()?;
                Ok(Meant::known(Interim::from(Value::Truth(holds)), ty))
            }
        }
    }

    /// Each thing that `t`, a condition that holds, says the value of, with that value.
    fn stated_by(&self, t: TermRef<'m>) -> Vec<(Atom, Stated<'m>)> {
        let sides = sides_of(t).into_iter();
        sides
            .filter_map(|(side, stated)| Some((self.left_at(side)?, stated)))
            .collect()
    }

    /// The function that the run gives the values of and that `t` calls on `atom`, as one
    /// that says what a file holds is, with what the call takes.
    fn reads_left(&self, t: TermRef<'m>, atom: &Atom) -> Option<(Callable, Vec<TermRef<'m>>)> {
        let Form::Call(Callee::Fn(of), _, args) = t.form() else {
            return None;
        };
        let given = self.model.vocab().given_fn(of);
        let is_given = matches!(given, Some(GivenFn::Arguments));
        let mut each = args.iter().filter_map(|arg| self.left_at(*arg));
        (is_given && each.any(|one| one == *atom)).then(|| (Callable::Fn(of), args.to_vec()))
    }

    /// That `of`, called by `t` on `args`, gives what `stated` says, where `atom`, one of
    /// those, is any value of the type `ty`.
    fn left_reads(
        &mut self,
        (t, of, args): (TermRef<'m>, Callable, &[TermRef<'m>]),
        stated: Stated<'m>,
        (atom, ty): (&Atom, TyId),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let left = self.fresh(atom, ty, t.at(), w)?;
        let mut passed = Vec::with_capacity(args.len());
        for arg in args {
            let value = if self.left_at(*arg).as_ref() == Some(atom) {
                Meant::answer(left.clone(), self.resolved(arg.ty()), w)?
            } else {
                self.meant(*arg, w)?
            };
            passed.push((*arg, value));
        }
        let gives = self.call_at(t, (CallTarget::Callable(of), of), &passed, w)?;
        let is = self.stated_value(stated, w)?;
        self.equal(gives, is, t.at(), w)
    }

    /// What stands for `t` where that is a primed place or what the call of its rule gives.
    fn left_at(&self, t: TermRef<'m>) -> Option<Atom> {
        match t.form() {
            Form::Narrowed(inner) => self.left_at(inner),
            // One read at a type that asks less, or more, is the same place.
            Form::Op(Operation::Coerce(how, inner)) if how.keeps_form() => self.left_at(inner),
            Form::Op(Operation::Field(field, base)) => Some(self.left_at(base)?.with(field)),
            Form::Primed(place) => {
                let next = self.moments().1?;
                let root = match place.root {
                    PlaceRoot::Held(held) => Atom::of(AtomOf::Held(Root::of(held), next)),
                    PlaceRoot::Local(local) => self.local_left(local, next)?,
                };
                Some(root.under(&place.fields))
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
            Ok(LocalBound::Place(atom)) => Some(atom.at(next)),
            Ok(LocalBound::Value(_) | LocalBound::Provided(..)) => None,
            Err(_) => self.held_atom(local, next),
        }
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
            for (atom, stated) in s.stated_by(part.term) {
                let value = s.stated_value(stated, w)?;
                let value = value.whole().and_then(|value| value.clone().leave().ok());
                said.extend(value.map(|value| (atom, value)));
            }
            Ok(None)
        };
        // What it says beside a part that does not read stands.
        let _ = self.each_part(rule, &mut each, w);
        said
    }
}
