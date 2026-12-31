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
use fair_terms::{
    Binder, Binding, Callee, Form, Logic, MemberIn, Operation, Pat, PatRef, PlaceRoot, TermRef,
    Test, Viewed,
};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim, Value};

use crate::moment::Moment;

use super::atom::{Atom, AtomOf};
use super::binders::Against;
use super::calls::CallTarget;
use super::handles::{Given, GivenOf, Why};
use super::precondition::{CallRule, Post, domain_touches_post, names_calls, term_touches_post};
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

/// What a condition says one place holds.
#[derive(Clone, Copy)]
enum Stated<'m> {
    /// The value of the term.
    Value(TermRef<'m>),
    /// This truth.
    Truth(bool),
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
        } else if asked.fields.starts_with(&one.fields) {
            Stands::Whole
        } else if one.fields.starts_with(&asked.fields) {
            Stands::Part
        } else {
            Stands::Apart
        }
    }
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

/// What a condition says a place holds some value of, and not which.
#[derive(Clone, Copy)]
enum SomeOf<'m> {
    /// The values the pattern takes, as `x' is busy` says.
    Taken(PatRef<'m>),
    /// The values of the type, as `x' ∈ T` says.
    Typed(TyId),
}

impl SomeOf<'_> {
    /// Whether it asks only which kind of value it is given, so some value of each type that
    /// has that kind is one.
    fn is_of_kind_alone(self) -> bool {
        match self {
            SomeOf::Taken(pat) => tests_kind_alone(pat),
            SomeOf::Typed(_) => true,
        }
    }

    /// Whether it gives a name to the value or to a part of it.
    fn binds(self) -> bool {
        match self {
            SomeOf::Taken(pat) => !pat.binds().is_empty(),
            SomeOf::Typed(_) => false,
        }
    }
}

/// Each term that `t`, a condition that holds, says is some value of a kind, with the kind.
fn some_by(t: TermRef<'_>) -> Vec<(TermRef<'_>, SomeOf<'_>)> {
    match t.form() {
        Form::Narrowed(inner) => some_by(inner),
        Form::Takes(each) => (each.iter())
            .map(|(subject, pat)| (*subject, SomeOf::Taken(*pat)))
            .collect(),
        Form::Op(Operation::Member {
            elem,
            of: MemberIn::Type(ty, _),
            ..
        }) => vec![(elem, SomeOf::Typed(ty))],
        _ => Vec::new(),
    }
}

/// Whether `pat` tests only which kind of value it is given.
fn tests_kind_alone(pat: PatRef<'_>) -> bool {
    match pat.form() {
        Pat::Wild | Pat::Bind(_) | Pat::Test(Test::InType(..), _) => true,
        Pat::Any(each) => each.iter().any(|one| tests_kind_alone(*one)),
        Pat::Test(Test::Arm(_, fields), _) => {
            (fields.iter()).all(|(_, field)| matches!(field.form(), Pat::Wild | Pat::Bind(_)))
        }
        Pat::Test(..) | Pat::Error(_) => false,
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
        let of_run = |(side, _): (TermRef<'m>, Stated<'m>)| self.reads_left(side);
        let read = sides_of(t).into_iter().filter_map(of_run);
        let read = read.flat_map(|(_, args)| args);
        let some = some_by(t).into_iter().map(|(subject, _)| subject);
        let states = !self.stated_by(t).is_empty()
            || read.chain(some).any(|one| self.left_at(one).is_some());
        if states {
            return None;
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
            Form::Op(Operation::Logic(Logic::Or, sides))
                if match walk.reads {
                    Reads::Before => reads_left(t, &walk.post),
                    Reads::Stated => true,
                    // What a call asks is asked where the call is made.
                    Reads::Asked => names_calls(self.model, t),
                } =>
            {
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
            Form::Binder(binder) => {
                if self.parts_of_members(walk, (t, &binder), &mut *each, w)? {
                    return Ok(None);
                }
            }
            Form::Call(callee, _, args) if walk.post.makes_calls() => {
                let is_made = matches!(callee, Callee::Made(_));
                if is_made || names_calls(self.model, t) {
                    let mut args_of = args.iter();
                    let is_left = args_of.any(|t| reads_left(*t, &walk.post));
                    let Some(walk) = &walk.under(is_left) else {
                        return Ok(None);
                    };
                    let call = (t, callee, &*args);
                    if is_made {
                        self.parts_of_call(walk, call, each, w)?;
                    } else {
                        self.parts_of_body(walk, call, each, w)?;
                    }
                    return Ok(None);
                }
            }
            _ => {}
        }
        let is_after = walk.is_after || reads_left(t, &walk.post);
        // What a pattern binds is read by the parts beside it, and binds nothing while what it
        // is said to take is being told.
        let some = some_by(t);
        let binds = walk.reads != Reads::Before && some.iter().any(|(_, kind)| kind.binds());
        let is_open = binds && some.iter().any(|(subject, _)| self.is_open(*subject));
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
        Ok(())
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
                for field in &atom.fields[whole.fields.len()..] {
                    let holder = value.ty;
                    value = self.read_field(value, *field, holder, w)?;
                }
                return Ok((Some(self.value(value, w)?), true));
            }
        }
        // What is said by a value that is not told yet may be another once that is.
        let is_settled = (self.telling.as_ref()).is_some_and(|telling| telling.turns_on.is_none());
        if is_settled && !reads.is_empty() {
            let there = self.read_as_said(reads, (atom, ty), at, w)?;
            cases.push((there, self.fresh(atom, ty, at, w)?));
        }
        let other = outcome.otherwise.iter().find(|(one, _)| one == atom);
        self.told_typed(atom, is_typed && other.is_none());
        let is_said = !cases.is_empty() || other.is_some();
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
                if (said.cases.last()).is_some_and(|(there, _)| is_known(there, true, w)) {
                    return Ok(None);
                }
                for (side, stated) in sides_of(part.term) {
                    let Some((of, args)) = s.reads_left(side) else {
                        continue;
                    };
                    let mut is_read = false;
                    for arg in &args {
                        let Some(left) = s.left_at(*arg) else {
                            continue;
                        };
                        match Stands::of(&left, atom) {
                            Stands::Same => is_read = true,
                            Stands::Whole => said.whole = Some((left, as_written(*arg).ty())),
                            Stands::Part => said.is_in_parts = true,
                            Stands::Apart => {}
                        }
                    }
                    if !is_read {
                        continue;
                    }
                    let gives = s.left_reads((side, of, &args), stated, (atom, ty), w);
                    if let Some(gives) = s.unless_circle(gives)? {
                        said.reads.push((Some(of), part.there.clone(), gives));
                    }
                }
                for (of, stated) in s.stated_by(part.term) {
                    match Stands::of(&of, atom) {
                        Stands::Same | Stands::Whole => {
                            let path = &atom.fields[of.fields.len()..];
                            let value = s.stated_part(stated, path, (ty, at), w);
                            if let Some(value) = s.unless_circle(value)? {
                                said.is_typed &= path.is_empty() && s.is_typed(stated, ty);
                                said.cases.push((part.there.clone(), value));
                            }
                        }
                        Stands::Part => said.is_in_parts = true,
                        Stands::Apart => {}
                    }
                }
                for (subject, kind) in some_by(part.term) {
                    let Some(of) = s.left_at(subject) else {
                        continue;
                    };
                    if !s.has_some(subject.ty(), kind) {
                        continue;
                    }
                    match Stands::of(&of, atom) {
                        Stands::Same => {
                            let is_one = s.left_is_some((subject, kind), (atom, ty), w);
                            if let Some(is_one) = s.unless_circle(is_one)? {
                                said.reads.push((None, part.there.clone(), is_one));
                            }
                        }
                        Stands::Whole => said.whole = Some((of, as_written(subject).ty())),
                        Stands::Part => said.is_in_parts = true,
                        Stands::Apart => {}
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

    /// Whether what `stated` says is a value of the type `ty` by the type of its own term,
    /// which reads nothing that the call leaves or gives.
    fn is_typed(&self, stated: Stated<'m>, ty: TyId) -> bool {
        let Stated::Value(of) = stated else {
            return false;
        };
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

    /// Gives that `atom` is a value of the type `ty` that the first pattern of `reads` takes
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

    /// What `stated` says the part at `path` of its place is, as a value of the type `ty`. That
    /// it is one is asked, and one that is none is another value there.
    fn stated_part(
        &mut self,
        stated: Stated<'m>,
        path: &[FieldId],
        (ty, at): (TyId, NodeRef),
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let mut value = self.stated_value(stated, w)?;
        for field in path {
            let holder = value.ty;
            value = self.read_field(value, *field, holder, w)?;
        }
        let value = self.narrowed(value, ty, at, w)?;
        self.value(value, w)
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

    /// Whether some value of `ty` is sure to be one of `kind`: where the type asks something of
    /// its values, those may be none that are.
    fn has_some(&self, ty: TyId, kind: SomeOf<'m>) -> bool {
        let (signed, ty) = (self.model.signed(), self.resolved(ty));
        let is_plain = signed.types().unrefined(ty) == ty && kind.is_of_kind_alone();
        is_plain || signed.asks(ty).is_empty()
    }

    /// That `atom`, any value of the type `ty`, is one of `kind`, as `subject` is said to be.
    fn left_is_some(
        &mut self,
        (subject, kind): (TermRef<'m>, SomeOf<'m>),
        (atom, ty): (&Atom, TyId),
        w: &mut W,
    ) -> Truthful<'m, W> {
        let left = self.fresh(atom, ty, subject.at(), w)?;
        let left = Meant::answer(left, self.resolved(ty), w)?;
        let left = self.read_at(left, subject.ty())?;
        let on = Against::of(subject);
        let is_one = match kind {
            SomeOf::Taken(pat) => self.tried(|s, binds| s.takes(on, left, pat, binds, w))?,
            SomeOf::Typed(of) => self.in_type(&left, of, subject.at(), w)?,
        };
        is_one.into_truth(w)
    }

    /// Each thing that `t`, a condition that holds, says the value of, with that value.
    fn stated_by(&self, t: TermRef<'m>) -> Vec<(Atom, Stated<'m>)> {
        let sides = sides_of(t).into_iter();
        sides
            .filter_map(|(side, stated)| Some((self.left_at(side)?, stated)))
            .collect()
    }

    /// The function that the run gives the values of and that `t` calls, as one that says
    /// what a file holds is, with what the call takes.
    fn reads_left(&self, t: TermRef<'m>) -> Option<(Callable, Vec<TermRef<'m>>)> {
        let Form::Call(Callee::Fn(of), _, args) = t.form() else {
            return None;
        };
        let given = self.model.vocab().given_fn(of);
        matches!(given, Some(GivenFn::Arguments)).then(|| (Callable::Fn(of), args.to_vec()))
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
                let left = Meant::answer(left.clone(), self.resolved(ty), w)?;
                self.read_at(left, arg.ty())?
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
        match as_written(t).form() {
            Form::Op(Operation::Field(field, base)) => {
                // What may be of another type, or none, has no field that is a place.
                let holder = self.resolved(as_written(base).ty());
                let types = self.model.signed().types();
                types.ty(holder).laid_out_by()?;
                Some(self.left_at(base)?.with(field))
            }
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
        let is_of_place = |left: Atom| {
            let at = left.held_at().map(|(_, at)| at);
            at.zip(left.place()).is_some_and(|(at, of)| {
                Stands::of(&left, &Atom::held(place, at)) != Stands::Apart
                    && self.kept_between(at, Moment::After, &of)
            })
        };
        // What a `∀` says of each member that it does not list may be said of this one.
        let is_of_member = |side: TermRef<'m>| {
            let Form::Primed(place) = as_written(side).form() else {
                return false;
            };
            matches!(place.root, PlaceRoot::Local(_)) && self.left_at(side).is_none()
        };
        let mut stated = self.stated_by(t).into_iter();
        let mut each = t.descendants().into_iter().flat_map(sides_of);
        stated.any(|(left, _)| is_of_place(left)) || each.any(|(side, _)| is_of_member(side))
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
        let _ = self.each_part(rule, Reads::Asked, &mut each, w);
        said
    }
}
