//! `interpret`'s one match over a term's forms: each form's meaning stated
//! once over a domain. Where every operand of an operation is a value the
//! interpreter knows, it computes the result with the value's own method; where one
//! is not, it writes the known operands through the domain's leaf
//! constructors and asks the domain's operation.

use std::convert::Infallible;

use fair_base::OutOfRange;
use fair_lang_base::{NumError, Rational};
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{
    ConstId, FieldId, Group as _, Holder, RecordId, Sym, ValueId, VariantId,
};
use fair_syntax::{LiteralPart, NodeRef};
use fair_terms::{
    Arith, Atom as TermAtom, Binder, Binding, CallRef, Cond, Constructed, Domain, Fact,
    FieldSource, Form, HoleLimit, LocalRef, Logic, Op, Operation, Ordered, Owed,
    Place as PlacePath, PlaceRoot, ReadBy, SetMade, TermRef, Undecided, Viewed, Written,
};
use fair_types::kind::TyId;
use fair_value::{Bound as Limit, Common, Interim, NoValue, Value};

use crate::moment::Moment;
use fair_sema::form::Valued;
use fair_sema::model::Modelled;
use fair_sema::model::place::{Place, Root};
use fair_sema::term::Contract;

use super::atom::{Atom, AtomOf};
use super::calls::by_theory;
use super::fold::{Case, Fold, all_known};
use super::handles::PartOf;
use super::handles::{Given, GivenOf, Why};
use super::interpreted::{Kept, KnownAs, Once};
use super::laws::Head;
use super::machine::opened_body;
use super::session::{
    BoundLocals, CallReading, InstanceValue, LocalBound, Meaning, Meant, Opens, ReadAt, Repr,
    Session, Truthful,
};
use super::sorts::{FamilyOf, Shape};
use super::theory::{Theory, World};
use super::truths;

/// What `primed_held` reads the metadata record of: a declared store value or a held local.
#[derive(Clone, Copy)]
enum PrimedHeld<'a> {
    Store(ValueId),
    Local(Root, &'a Atom),
}

/// Two numbers as values of one number type, and that type's sort.
type CommonNumbers<V, S> = (V, V, S);

/// The known value `value`, of `ty`.
pub(super) fn known_of<'m, W: Theory<'m>>(value: Value, ty: TyId) -> Meant<'m, W> {
    Meant::known(Interim::Whole(value), ty)
}

/// Each int from `low` to `high`.
fn ints(low: Rational, high: Rational, at: NodeRef) -> Result<Vec<Value>, NoValue> {
    let (low, high) = (low.ceil(), high.floor());
    let count = high.checked_sub(low).unwrap_or(i128::MAX);
    if count >= i128::try_from(Limit::SIZE).unwrap_or(i128::MAX) {
        return Err(NoValue::Past(Limit::Size, at));
    }
    Ok((low..=high)
        .map(|n| Value::Num(Rational::from(n)))
        .collect())
}

/// Domain, condition, and keyed-extremum bounds stated on an undecided body.
#[derive(Clone, Copy)]
pub(super) struct UndecidedBounds<'m> {
    pub domain: Option<Domain<Viewed<'m>>>,
    pub holds: Option<Cond<Viewed<'m>>>,
    pub extreme: Option<TermRef<'m>>,
}

impl<'m> UndecidedBounds<'m> {
    /// Bounds stating only membership in `domain`.
    pub(super) const fn of_domain(domain: Domain<Viewed<'m>>) -> UndecidedBounds<'m> {
        UndecidedBounds {
            domain: Some(domain),
            holds: None,
            extreme: None,
        }
    }

    /// Whether any bound is stated.
    pub(super) const fn is_limited(self) -> bool {
        self.domain.is_some() || self.holds.is_some() || self.extreme.is_some()
    }
}

/// Domain, condition, and keyed-extremum bounds stated on `root` when it is `Form::Undecided`.
pub(super) fn undecided_limits(root: TermRef<'_>) -> Option<UndecidedBounds<'_>> {
    let Form::Undecided(undecided) = root.form() else {
        return None;
    };
    let (domain, holds, extreme) = match undecided {
        Undecided::Hole { bound, .. } => match bound {
            Some(HoleLimit::In(domain)) => (Some(domain), None, None),
            Some(HoleLimit::Where(cond)) => (None, Some(cond), None),
            None => (None, None, None),
        },
        Undecided::Among { of, holds } => (Some(of), holds, None),
        Undecided::Extreme(binder) => (None, None, Some(binder)),
    };
    Some(UndecidedBounds {
        domain,
        holds,
        extreme,
    })
}

/// Leading universal type quantifiers and implication guards peeled from a
/// pure rule so the solver proves and reads back ground goal-level atoms
/// instead of lowering the entire rule body inside a binder.
#[derive(Clone, Debug)]
pub struct SkolemPlan<'m> {
    /// The case of its function's definition that this part of the rule is of, for a
    /// rule under a function: none where it is of every case.
    pub(super) case: Option<InCase<'m>>,
    /// Universally quantified variables `(local, type, span)` peeled from the prefix.
    pub(super) vars: Vec<(LocalRef<'m>, TyId, NodeRef)>,
    /// Variables that range over a written set `(local, member, set type)`, each
    /// with the member it is in this part of the rule.
    pub(super) chosen: Vec<(LocalRef<'m>, TermRef<'m>, TyId)>,
    /// Implication premises and `where` filters peeled from the prefix.
    pub(super) guards: Vec<TermRef<'m>>,
    /// Remaining goal body under `vars` and `guards`.
    pub(super) body: TermRef<'m>,
}

/// The inputs of a function that take one case of its definition, or that take none.
#[derive(Clone, Debug)]
pub(super) struct InCase<'m> {
    /// That they take no case before it, and take it where there is one.
    pub(super) facts: Vec<Fact<Viewed<'m>>>,
    /// What the case gives. None where they take no case, so it gives any value.
    pub(super) gives: Option<TermRef<'m>>,
}

/// The inputs that take each case of `body`, where it is defined by cases, and after
/// them those that take none: of a case that gives a value by cases, those that take each
/// of these. An input takes some first case or takes none, so these leave no input out,
/// whether or not the cases cover each value.
pub(super) fn cases_of(body: TermRef<'_>) -> Vec<InCase<'_>> {
    let Form::Match(subjects, arms) = body.form() else {
        return Vec::new();
    };
    let mut passed = Vec::with_capacity(arms.len());
    let mut cases = Vec::with_capacity(arms.len() + 1);
    for arm in &arms {
        let takes: Box<[_]> = (subjects.iter().copied())
            .zip(arm.pats.iter().copied())
            .collect();
        let mut facts = passed.clone();
        facts.push(Fact::Takes(takes.clone()));
        facts.extend(arm.when.map(Fact::Holds));
        let within = cases_of(arm.value);
        cases.extend(within.iter().map(|case| InCase {
            facts: facts.iter().chain(&case.facts).cloned().collect(),
            gives: case.gives,
        }));
        if within.is_empty() {
            cases.push(InCase {
                facts,
                gives: Some(arm.value),
            });
        }
        passed.push(Fact::Passed(takes, arm.when));
    }
    cases.push(InCase {
        facts: passed,
        gives: None,
    });
    cases
}

impl SkolemPlan<'_> {
    /// Whether it peels a variable.
    #[must_use]
    pub fn binds(&self) -> bool {
        !self.vars.is_empty()
    }

    /// Whether this part reads an observed function and calls no unbuilt open
    /// function, so it is a claim asked like any other rather than stated.
    #[must_use]
    pub fn is_observed_claim(&self, model: &Modelled) -> bool {
        let terms = || self.guards.iter().copied().chain([self.body]);
        !model.calls_unbuilt_open(terms()) && model.reads_observed(terms())
    }
}

/// An equation of a stated law that defines what no body gives: what a call
/// of it gives, at each value of the variables the law binds.
#[derive(Clone, Debug)]
pub(super) struct Defines<'m> {
    /// What is called.
    pub(super) of: ReadBy,
    /// For each argument of the call, which of the law's variables it is.
    pub(super) takes: Box<[usize]>,
    /// What the call gives.
    pub(super) gives: TermRef<'m>,
}

impl<'m> SkolemPlan<'m> {
    /// Each equation of the law that defines what no body gives. The call
    /// takes each variable once, and neither what it gives nor a guard reads
    /// what no body gives, so some function meets the equation.
    pub(super) fn defines(&self, model: &'m Modelled) -> Vec<Defines<'m>> {
        let is_open = |term: TermRef<'m>| !model.open_reads([term]).is_empty();
        if self.guards.iter().any(|guard| is_open(*guard)) {
            return Vec::new();
        }
        let place = |arg: &TermRef<'m>| {
            let Form::Local(local) = arg.same_value().form() else {
                return None;
            };
            self.vars.iter().position(|(var, ..)| *var == local)
        };
        let defined = |call: TermRef<'m>, gives: TermRef<'m>| {
            let call = call.same_value();
            let Form::Call(callee, _, args) = call.form() else {
                return None;
            };
            let of = callee.read_by(model.signed().sigs())?;
            let takes: Box<[usize]> = args.iter().map(place).collect::<Option<_>>()?;
            let mut each = takes.to_vec();
            each.sort_unstable();
            let is_given = (model.open_reads([call]).iter()).any(|open| open.sym() == of.symbol());
            (is_given && each.into_iter().eq(0..self.vars.len()) && !is_open(gives))
                .then_some(Defines { of, takes, gives })
        };
        let equations = self.body.conjuncts().into_iter().filter_map(|one| {
            let Form::Op(
                Operation::Equal(_, _, [left, right]) | Operation::Logic(Logic::Iff, [left, right]),
            ) = one.form()
            else {
                return None;
            };
            defined(left, right).or_else(|| defined(right, left))
        });
        equations.collect()
    }
}

/// Peels leading `∀ vars ∈ Domain::Type(ty) [where filter]` and `P ⇒ ...`
/// prefixes from `rule`, returning `None` when the rule has no leading
/// type-domain universal quantifier.
pub(super) fn skolem_plan(rule: Contract<'_>) -> Option<SkolemPlan<'_>> {
    peeled(rule, usize::MAX)
}

/// The most parts a rule is asked in.
const MOST_PARTS: usize = 32;

/// A plan for each part of `rule`: each conjunct of it, at each member of a
/// written set that a leading `∀` ranges over, in each of `cases` where there are
/// some. The rule holds where each part does. Empty where it has one part, or more
/// than [`MOST_PARTS`].
pub(super) fn part_plans<'m>(rule: Contract<'m>, cases: Vec<InCase<'m>>) -> Vec<SkolemPlan<'m>> {
    let whole = peeled_on(unpeeled(rule), usize::MAX);
    // The next to split is the last.
    let mut open: Vec<_> = (cases.into_iter().rev())
        .map(|case| SkolemPlan {
            case: Some(case),
            ..whole.clone()
        })
        .collect();
    if open.is_empty() {
        open.push(whole);
    }
    let mut parts = Vec::new();
    while let Some(plan) = open.pop() {
        let split = split(&plan);
        if split.is_empty() {
            parts.push(plan);
        }
        let split = split.into_iter().rev();
        open.extend(split.map(|one| peeled_on(one, usize::MAX)));
        if parts.len() + open.len() > MOST_PARTS {
            return Vec::new();
        }
    }
    if parts.len() < 2 {
        parts.clear();
    }
    parts
}

/// `plan` at each conjunct of its body, or at each member of the written set
/// that a `∀` its body starts with ranges over. Empty where it is one goal.
fn split<'m>(plan: &SkolemPlan<'m>) -> Vec<SkolemPlan<'m>> {
    let conjuncts = plan.body.conjuncts();
    if conjuncts.len() > 1 {
        let each = conjuncts.into_iter().map(|body| SkolemPlan {
            body,
            ..plan.clone()
        });
        return each.collect();
    }
    let Form::Binder(Binder::Value {
        quant: Binding::Every,
        vars,
        over: Domain::Collection(set),
        filter,
        body,
    }) = plan.body.form()
    else {
        return Vec::new();
    };
    let (&[var], Form::Op(Operation::Set(members))) = (&*vars, set.form()) else {
        return Vec::new();
    };
    let is_var = |other: LocalRef<'m>| other.symbol() == var.symbol();
    if plan.vars.iter().any(|(other, ..)| is_var(*other))
        || plan.chosen.iter().any(|(other, ..)| is_var(*other))
    {
        return Vec::new();
    }
    let at_member = |member: &TermRef<'m>| {
        let mut part = plan.clone();
        part.chosen.push((var, *member, set.ty()));
        part.guards.extend(filter);
        part.body = body;
        part
    };
    members.iter().map(at_member).collect()
}

/// The plan of `rule` with nothing peeled: its condition is its one guard.
fn unpeeled(rule: Contract<'_>) -> SkolemPlan<'_> {
    SkolemPlan {
        case: None,
        vars: Vec::new(),
        chosen: Vec::new(),
        guards: rule.when().into_iter().collect(),
        body: rule.then(),
    }
}

/// The plan of `rule` with at most the first `most` variables its leading
/// `∀` binds peeled: a `∀` that binds one past them stays in the body.
fn peeled(rule: Contract<'_>, most: usize) -> Option<SkolemPlan<'_>> {
    Some(peeled_on(unpeeled(rule), most)).filter(SkolemPlan::binds)
}

/// `plan` with the `∀` over types and the guards its body starts with peeled
/// too, while it has at most `most` variables.
fn peeled_on(plan: SkolemPlan<'_>, most: usize) -> SkolemPlan<'_> {
    let SkolemPlan {
        case,
        mut vars,
        chosen,
        mut guards,
        body: mut cur,
    } = plan;
    let peeled = vars.iter().map(|(var, ..)| var.symbol());
    let mut seen: std::collections::HashSet<Sym> =
        (peeled.chain(chosen.iter().map(|(var, ..)| var.symbol()))).collect();
    loop {
        match cur.form() {
            Form::Binder(Binder::Value {
                quant: Binding::Every,
                vars: bound,
                over: Domain::Type(ty),
                filter,
                body,
            }) => {
                let repeats = bound.iter().any(|var| seen.contains(&var.symbol()));
                if repeats || vars.len() + bound.len() > most {
                    break;
                }
                let at = cur.at();
                for var in bound {
                    seen.insert(var.symbol());
                    vars.push((var, ty, at));
                }
                if let Some(filter) = filter {
                    guards.push(filter);
                }
                cur = body;
            }
            Form::Op(Operation::Logic(Logic::Implies, [left, right])) => {
                guards.push(left);
                cur = right;
            }
            _ => break,
        }
    }
    SkolemPlan {
        case,
        vars,
        chosen,
        guards,
        body: cur,
    }
}

/// The plan of a rule read as a law or asked whether it can hold: its
/// leading `∀` and guards peeled, or, where it has no leading `∀`, its
/// condition as the one guard.
pub(super) fn law_plan(rule: Contract<'_>) -> SkolemPlan<'_> {
    law_plan_of(rule, usize::MAX)
}

/// [`law_plan`] with at most the first `most` variables peeled.
pub(super) fn law_plan_of(rule: Contract<'_>, most: usize) -> SkolemPlan<'_> {
    peeled(rule, most).unwrap_or_else(|| unpeeled(rule))
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// Lowers a skolemized pure rule at goal level: creates a goal-level atom
    /// for each peeled variable, assumes each peeled guard, and returns the
    /// truth of the remaining body.
    pub(super) fn skolem_rule_truth(
        &mut self,
        plan: &SkolemPlan<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut bound: BoundLocals<'m, W> = Vec::with_capacity(plan.vars.len());
        for &(var, ty, at) in &plan.vars {
            let resolved = self.resolved(ty);
            let atom = Atom::of(AtomOf::Local(var.symbol()));
            let value = self.atom(&atom, resolved, at, w)?;
            bound.push((var, LocalBound::Value(value)));
        }
        self.scoped(bound, |session| {
            session.choosing(&plan.chosen, w, |session, w| {
                for (place, &guard) in (0u32..).zip(&plan.guards) {
                    let holds = session.truth_term(guard, w);
                    let given = Given::new(GivenOf::Fact(place), None, session.model);
                    session.assume(holds, given, w);
                }
                session.truth_term(plan.body, w)
            })
        })
    }

    /// What `with` gives with each variable of `chosen` bound to its member, one
    /// after another.
    ///
    /// # Errors
    /// A member has no value.
    pub(super) fn choosing<R>(
        &mut self,
        chosen: &[(LocalRef<'m>, TermRef<'m>, TyId)],
        w: &mut W,
        with: impl FnOnce(&mut Self, &mut W) -> Result<R, Why>,
    ) -> Result<R, Why> {
        let mut bound: BoundLocals<'m, W> = Vec::with_capacity(chosen.len());
        for &(var, member, set) in chosen {
            let element = self.element_of(set)?;
            let value = self.scoped(bound.clone(), |session| session.meant(member, w))?;
            let value = self.fitted_to(value, element, w)?;
            bound.push((var, LocalBound::Value(value)));
        }
        self.scoped(bound, |session| with(session, w))
    }

    /// Lowers a skolemized rule that rests on an op with no body: each
    /// peeled variable an atom, or its value in `inputs` where they are some,
    /// with that it is of its type a premise of the body; each peeled guard
    /// that reads such an op a premise too, since an op that never meets it
    /// leaves the rule true; each other guard given.
    pub(super) fn stated_rule_truth(
        &mut self,
        plan: &SkolemPlan<'m>,
        inputs: Option<&[fair_value::EvalValue]>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut bound: BoundLocals<'m, W> = Vec::with_capacity(plan.vars.len());
        let mut premise: Option<W::Truth> = None;
        let join = |premise: &mut Option<W::Truth>, holds: W::Truth, w: &mut W| {
            *premise = Some(match premise.take() {
                Some(premise) => truths::both(premise, &holds, w),
                None => holds,
            });
        };
        for (place, &(var, ty, at)) in plan.vars.iter().enumerate() {
            let resolved = self.resolved(ty);
            let atom = Atom::of(AtomOf::Local(var.symbol()));
            let value = if let Some(input) = inputs.and_then(|inputs| inputs.get(place)) {
                // Its type may read what the rule is of, and says nothing of a value not of it.
                let written = self.write(input, resolved, w)?;
                self.memo.fresh.insert(atom.clone(), written.clone());
                self.keep(&atom, written.clone(), resolved, at, w);
                let written = Meant::answer(written, resolved, w)?;
                let typed = self.of_type(&written, resolved, at, w)?.into_truth(w)?;
                join(&mut premise, typed, w);
                written
            } else {
                self.atom(&atom, resolved, at, w)?
            };
            bound.push((var, LocalBound::Value(value)));
        }
        self.scoped(bound, |session| {
            for (place, &guard) in (0u32..).zip(&plan.guards) {
                let holds = session.truth_where(premise.as_ref(), guard, w);
                if session.model.open_reads([guard]).is_empty() {
                    let given = Given::new(GivenOf::Fact(place), None, session.model);
                    session.assume(holds, given, w);
                } else {
                    join(&mut premise, holds?, w);
                }
            }
            let body = session.truth_where(premise.as_ref(), plan.body, w)?;
            Ok(match premise {
                Some(premise) => w.implies(premise, body),
                None => body,
            })
        })
    }

    /// The truth of `term`, which reads values that are of their types where `premise`
    /// holds, or wherever it is read where that is none.
    fn truth_where(
        &mut self,
        premise: Option<&W::Truth>,
        term: TermRef<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let Some(premise) = premise else {
            return self.truth_term(term, w);
        };
        let reach = truths::Reach::Opening(premise.clone());
        self.reached_by(reach, w, |s, w| s.asking(|s| s.truth_term(term, w)))
    }

    /// What the term `t` means in the frame on top: the one entry for a
    /// term, which reads it in a frame that reads its calls where it reads
    /// them, with its type read in the frames on top.
    pub(super) fn meant(&mut self, t: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        if w.is_spent() {
            return Err(Why::Spent(t.at()));
        }
        self.sort_of(t.ty(), w)?;
        let next_reading = match self.head().reading {
            super::session::CallReading::Read | super::session::CallReading::Listed(_) => None,
            super::session::CallReading::Make
            | super::session::CallReading::Chosen
            | super::session::CallReading::Quantified(_) => {
                if let Some(collection) = t.quantified_collection(self.model.signed()) {
                    Some(super::session::CallReading::Quantified(collection))
                } else if t.reads_calls(self.model.signed()) {
                    Some(super::session::CallReading::Read)
                } else {
                    None
                }
            }
        };
        let meant = if let Some(reading) = next_reading {
            let mut head = self.head().clone();
            head.reading = reading;
            self.reheaded(head, |session| session.form_mode(t, false, w))
        } else {
            self.form_mode(t, false, w)
        }?;
        if let Some(case) = &self.case
            && !matches!(meant.held, super::session::Repr::Truth(_))
        {
            case.had(meant.whole());
        }
        self.read_at(meant, t.ty())
    }

    /// What `t` means, where a record built keeps each field that has a
    /// value as it is and each other field as the reason it has none, so
    /// the record is a known partial value.
    pub(super) fn partial_of(&mut self, t: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        if matches!(
            t.form(),
            Form::Op(Operation::Make {
                of: Constructed::Record(_),
                ..
            })
        ) {
            return self.form_mode(t, true, w);
        }
        self.meant(t, w)
    }

    /// The truth of the term `t`.
    pub(super) fn truth_term(&mut self, t: TermRef<'m>, w: &mut W) -> Truthful<'m, W> {
        let meant = self.meant(t, w)?;
        meant.into_truth(w)
    }

    /// That the rule `rule` holds in the frame on top: its condition,
    /// where it has one, implies what it states.
    pub(super) fn implied(&mut self, rule: Contract<'m>, w: &mut W) -> Truthful<'m, W> {
        self.implies(rule.when(), rule.then(), w)
    }

    /// That the rule of `plan` holds of one value of each variable peeled, which may
    /// be any, as an input may.
    pub(super) fn implied_of_one(&mut self, plan: &SkolemPlan<'m>, w: &mut W) -> Truthful<'m, W> {
        let mut bound: BoundLocals<'m, W> = Vec::with_capacity(plan.vars.len());
        for &(var, ty, at) in &plan.vars {
            let atom = Atom::of(AtomOf::Local(var.symbol()));
            let value = self.atom(&atom, self.resolved(ty), at, w)?;
            bound.push((var, LocalBound::Value(value)));
        }
        let holds = self.scoped(bound, |session| {
            session.implied_by(&plan.guards, plan.body, w)
        })?;
        holds.into_truth(w)
    }

    /// That `then` holds where each of `guards` does.
    fn implied_by(
        &mut self,
        guards: &[TermRef<'m>],
        then: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let Some((&first, rest)) = guards.split_first() else {
            return self.meant(then, w);
        };
        let ty = self.truth_ty()?;
        let first = self.meant(first, w);
        self.joined(
            Logic::Implies,
            first,
            |s, w| s.implied_by(rest, then, w),
            ty,
            w,
        )
    }

    /// That `then` holds where `when` does, each a term of one rule.
    pub(super) fn implies(
        &mut self,
        when: Option<TermRef<'m>>,
        then: TermRef<'m>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let guards: Vec<TermRef<'m>> = when.into_iter().collect();
        self.implied_by(&guards, then, w)?.into_truth(w)
    }

    /// The refinement goal: in a goal frame read before the step and,
    /// primed, after it, each fact of `owed` given, and the truth that
    /// the refinement it asks holds of its value's asked part. The frame
    /// stays the goal's, which a readback reads.
    pub(super) fn met(&mut self, owed: Owed<'m>, w: &mut W) -> Truthful<'m, W> {
        if let Some(why) = owed.value.body().error() {
            return Err(Why::Error(why.clone()));
        }
        let goal = self
            .head()
            .over(Opens::Goal, (Moment::Before, Some(Moment::After)));
        self.env.push(goal, Vec::new());
        let parts = self.met_parts(owed, w)?;
        let truths = parts.into_iter().map(|(_, truth)| truth).collect();
        Ok(truths::all(truths, w))
    }

    /// The refinement goal's parts, in the frame on top: each fact of
    /// `owed` given, then each part of its value's asked part with the
    /// truth that the refinement holds of it. `met` is all of them; an
    /// evaluation reads them one by one.
    ///
    /// # Errors
    /// The value, or a part on its path, has no meaning.
    pub(super) fn met_parts(
        &mut self,
        owed: Owed<'m>,
        w: &mut W,
    ) -> Result<super::parts::AskedParts<'m, W>, Why> {
        let valued = owed.value;
        if let Some(why) = valued.body().error() {
            return Err(Why::Error(why.clone()));
        }
        // An equality binds its local before any fact reads it.
        for cond in owed.held_terms() {
            self.fix(cond, w);
        }
        self.give_facts(owed.facts(), w);
        let value = self.partial_of(valued, w)?;
        self.asked_parts(value, valued.ty(), owed.ask, valued.at(), w)
    }

    /// Gives the domain that each of `facts` holds, which leaves what each binds in
    /// the frame on top.
    pub(super) fn give_facts(
        &mut self,
        facts: impl IntoIterator<Item = Fact<Viewed<'m>>>,
        w: &mut W,
    ) {
        for (place, fact) in (0..).zip(facts) {
            if let Some(holds) = self.fact(&fact, w) {
                let given = Given::new(GivenOf::Fact(place), None, self.model);
                self.assume(holds, given, w);
            }
        }
    }

    /// Binds the unbound goal local on one side of an equality `cond`
    /// states, or of each of its conjuncts, to the known value of the
    /// other side.
    fn fix(&mut self, cond: TermRef<'m>, w: &mut W) {
        for conjunct in cond.conjuncts() {
            let Form::Op(Operation::Equal(Common::At(_), _, [left, right])) = conjunct.form()
            else {
                continue;
            };
            for (side, other) in [(left, right), (right, left)] {
                let Form::Local(declared) = side.form() else {
                    continue;
                };
                if self.stands(declared).is_ok() {
                    continue;
                }
                let Ok(meant) = self.meant(other, w) else {
                    continue;
                };
                if meant.known_part().is_none() {
                    continue;
                }
                let fixed: Result<(), Infallible> = self.tried(|_, binds| {
                    binds.bind(declared, LocalBound::Value(meant));
                    Ok(())
                });
                let Ok(()) = fixed;
                break;
            }
        }
    }

    /// What the fact `fact` says, or none where it says nothing a model
    /// could break.
    pub(super) fn fact(&mut self, fact: &Fact<Viewed<'m>>, w: &mut W) -> Option<Truthful<'m, W>> {
        match fact {
            Fact::Holds(cond) => Some(self.truth_term(*cond, w)),
            Fact::Fails(cond) => {
                let holds = self.truth_term(*cond, w);
                Some(holds.map(|holds| w.not(holds)))
            }
            Fact::Member(declared, of) => {
                let value = self.local_of(*declared, declared.at(), w);
                let said = match value {
                    Ok(value) => self.bounded(
                        declared.at(),
                        (value, declared.ty()),
                        UndecidedBounds::of_domain(*of),
                        w,
                    ),
                    Err(why) => vec![Err(why)],
                };
                Some(truths::all_truthful(said, w))
            }
            // A fact before it in the list says it.
            Fact::Reads(..) => None,
            Fact::Takes(cases) => Some(self.take_all(cases, w).and_then(|m| m.into_truth(w))),
            Fact::Passed(cases, when) => {
                let took = self.scoped([], |session| -> Truthful<'m, W> {
                    let truth_ty = session.truth_ty()?;
                    let took = session.take_all(cases, w)?;
                    let Some(when) = when else {
                        return took.into_truth(w);
                    };
                    let combined = session.joined(
                        Logic::And,
                        Ok(took),
                        |s, w| s.meant(*when, w),
                        truth_ty,
                        w,
                    )?;
                    combined.into_truth(w)
                });
                Some(took.map(|took| w.not(took)))
            }
        }
    }

    /// The meaning of each form of a term: the one match. A term read at a case
    /// takes one of its steps, and has no value where none is left.
    fn form_mode(&mut self, t: TermRef<'m>, partial: bool, w: &mut W) -> Meaning<'m, W> {
        let at = t.at();
        if let Some(case) = &self.case {
            case.step(1);
            if case.spent() {
                let past = NoValue::Past(Limit::Work, at);
                return Err(Why::from(past));
            }
        }
        match t.form() {
            Form::Known(_) => self.written(t),
            Form::Op(op) => self.operation(t, op, partial, w),
            Form::Computed(op, _, args) => self.computed(t, op, &args, w),
            Form::Local(local) => self.local_of(local, at, w),
            Form::Held(held) => {
                let (now, _) = self.moments();
                let atom = Atom::of(AtomOf::Held(self.model.root(held), now));
                self.atom(&atom, t.ty(), at, w)
            }
            Form::Primed(place) => self.primed(t, &place, w),
            Form::Atom(atom) => match atom {
                TermAtom::Const(of) => self.constant_value(of, t.ty(), at, w),
                TermAtom::Value(of) => self.declared_value(of, t.ty(), at, w),
            },
            Form::Call(callee, _, args) => self.call(t, callee, &args, w),
            Form::Gave(call) => self.gave(t, call, w),
            Form::Binder(binder) => self.binder(t, &binder, w),
            Form::Match(subjects, arms) => self.matched(t, &subjects, &arms, w),
            Form::Takes(cases) => Ok(self.take_all(&cases, w)?.retyped(self.resolved(t.ty()))),
            Form::Narrowed(of) => {
                let value = self.meant(of, w)?;
                let value = self.read_at(value, of.ty())?;
                self.narrowed(value, t.ty(), at, w)
            }
            Form::Temporal(_) => {
                let atom = Atom::of(AtomOf::Temporal(at));
                self.atom(&atom, t.ty(), at, w)
            }
            Form::Undecided(_) => {
                let limits = undecided_limits(t)
                    .ok_or(Why::Fault(fair_value::CheckerFault::MalformedTerm))?;
                self.undecided(t, limits, w)
            }
            Form::Error(why, _) => Err(Why::Error(why)),
        }
    }

    /// One of the core operations of [`Form::Op`].
    fn operation(
        &mut self,
        t: TermRef<'m>,
        op: Operation<Viewed<'m>>,
        partial: bool,
        w: &mut W,
    ) -> Meaning<'m, W> {
        match op {
            Operation::Not { of, .. } => self.negated_truth(t, of, w),
            Operation::Logic(op, [left, right]) => self.logic(t, op, left, right, w),
            Operation::Equal(at, _, [left, right]) => self.compared(t, &at, left, right, w),
            Operation::Order(op, _, [left, right]) => self.ordered(t, op, left, right, w),
            Operation::Arith(op, _, [left, right]) => self.arithmetic(t, op, left, right, w),
            Operation::Neg(_, of) => self.negated_number(t, of, w),
            Operation::SetOp(op, [left, right]) => self.set_made(t, op, left, right, w),
            Operation::Subset([left, right]) => self.subset_of(t, left, right, w),
            Operation::Concat([left, right]) => self.concatenated(t, left, right, w),
            Operation::List(items) => self.listed(t, &items, w),
            Operation::Set(items) => self.set_of_items(t, &items, w),
            Operation::Map(entries) => self.map_of_entries(t, &entries, w),
            Operation::Tuple(items) => {
                let mut parts = Vec::with_capacity(items.len());
                for item in &items {
                    parts.push(self.meant(*item, w)?);
                }
                self.tuple_made(t.ty(), parts, w)
            }
            Operation::TupleIndex(index, of) => {
                let value = self.meant(of, w)?;
                self.read_tuple_index(value, index, of.ty(), w)
            }
            Operation::Range([low, high]) => self.ranged(t, low, high, w),
            Operation::Field(field, of) => {
                if let InstanceValue::AfterOnly {
                    after,
                    doer,
                    starts,
                } = &self.head().instance.value
                    && let Some(path) = t.place()
                    && let PlaceRoot::Local(local) = path.viewed().root
                    && local.binds_instance()
                    && self.stands(local).is_err()
                {
                    let fields = path.viewed().fields;
                    let place = doer.under_fields(&fields);
                    if starts.touches(|one| one.meets(&place)) {
                        return Err(Why::NoInstanceBefore(t.at()));
                    }
                    let mut held = after.clone();
                    for field in fields {
                        let holder = held.ty;
                        held = self.carried_field(held, field, holder, w)?;
                    }
                    return Ok(held);
                }
                let (now, _) = self.moments();
                let atom = t
                    .place()
                    .and_then(|path| self.place_at(&path, now))
                    .filter(|atom| {
                        atom.held_at().is_none_or(|(root, _)| {
                            root.store().is_none() && !self.model.is_held_ty(of.ty())
                        })
                    });
                // A run gives a value to what is read alone.
                if let Some(atom) = &atom
                    && self.in_run()
                {
                    return self.atom(atom, t.ty(), t.at(), w);
                }
                let value = self.meant(of, w)?;
                if let Some(atom) = atom {
                    return self.atom(&atom, t.ty(), t.at(), w);
                }
                self.read_field(value, field, of.ty(), w)
            }
            Operation::ArmField(fields, of) => self.arm_field(t, of, &fields, w),
            Operation::Fill([template, holes]) => self.fill(t, template, holes, w),
            Operation::Coerce(how, of) => self.coerce(t, &how, of, w),
            Operation::Make {
                of,
                spreads,
                fields,
            } => {
                // One is compared with others by each of its fields.
                if let Some(case) = &self.case {
                    fields.iter().for_each(|(field, _)| case.read_field(*field));
                }
                match of {
                    Constructed::Record(record) if partial => {
                        self.partial_record(t, record, &spreads, &fields, w)
                    }
                    Constructed::Record(record) => {
                        let fields = self.inits(t, Some(record), &spreads, &fields, w)?;
                        self.record_made(t.ty(), fields, w)
                    }
                    Constructed::Variant(variant) => {
                        let fields = self.inits(t, None, &spreads, &fields, w)?;
                        self.variant_made(variant, t.ty(), fields, w)
                    }
                }
            }
            Operation::Member { elem, of, at } => self.in_test(t, elem, &of, &at, w),
        }
    }

    /// `¬ of`: the truth opposite to that of `of`.
    fn negated_truth(&mut self, t: TermRef<'m>, of: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        let of = self.meant(of, w)?;
        let of_ty = of.ty;
        self.folded_truth(
            [of],
            t.ty(),
            |[of]| {
                let Value::Truth(holds) = of else {
                    return Err(NoValue::Unread(of_ty));
                };
                Ok(!holds)
            },
            |_, [of], w| {
                let holds = of.into_truth(w)?;
                Ok(w.not(holds))
            },
            w,
        )
    }

    /// `- of`: the number opposite to that of `of`.
    fn negated_number(&mut self, t: TermRef<'m>, of: TermRef<'m>, w: &mut W) -> Meaning<'m, W> {
        let of = self.meant(of, w)?;
        self.reads_into([&of]);
        let (of_ty, ty, at) = (of.ty, t.ty(), t.at());
        self.folded(
            [of],
            ty,
            |[of]| of.neg(of_ty, at),
            |session, [of], w| {
                let sort = session.sort_of(ty, w)?;
                let of = session.fit_value(of, ty, w)?;
                Ok(w.neg(of, &sort))
            },
            w,
        )
    }

    /// The term `t`, whose value is written in it.
    fn written(&self, t: TermRef<'m>) -> Meaning<'m, W> {
        match t.written(self.model.signed().names(), self.model.signed()) {
            Some(value) => {
                if let Some(whole) = value.whole() {
                    self.wrote(whole);
                }
                Ok(Meant::known(value, t.ty()))
            }
            None => Err(self.unwritten(t)),
        }
    }

    /// Why the term `t` writes no value: a number whose unit has no scale or
    /// an error, or that overflows, has that reason.
    fn unwritten(&self, t: TermRef<'m>) -> Why {
        let Form::Known(Written::Number(number)) = t.form() else {
            return Why::Fault(fair_value::CheckerFault::MalformedTerm);
        };
        let out_of_range = NoValue::Arith(NumError::from(OutOfRange), t.at());
        if Rational::try_from(number.value).is_err() {
            return Why::Uncomputed(out_of_range);
        }
        let Some(unit) = number.unit else {
            return Why::Uncomputed(out_of_range);
        };
        Why::from(match self.model.signed().shapes().unit_scale(unit) {
            Some(Err(why)) => NoValue::Error(why.clone()),
            None => NoValue::Model(unit.symbol()),
            Some(Ok(_)) => out_of_range,
        })
    }

    /// The domain's value of `meant`, read as a value of `to`: a known
    /// value written at it, and an int where a ratio is asked as the ratio.
    pub(super) fn fit_value(
        &mut self,
        meant: Meant<'m, W>,
        to: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        if let Repr::Known(value) = meant.held {
            return self.value(Meant::known(value, to), w);
        }
        let from = meant.ty;
        let value = self.value(meant, w)?;
        let ints = matches!(&*self.shape(from)?, Shape::Int);
        if ints && matches!(&*self.shape(to)?, Shape::Ratio) {
            let (from, to) = (self.sort_of(from, w)?, self.sort_of(to, w)?);
            return Ok(w.inject(value, &from, &to));
        }
        Ok(value)
    }

    /// Two numbers as values of one number type, with its sort: the wider
    /// of the two types.
    pub(super) fn common_numbers(
        &mut self,
        a: Meant<'m, W>,
        b: Meant<'m, W>,
        w: &mut W,
    ) -> Result<CommonNumbers<W::Value, W::Sort>, Why> {
        let wide = if matches!(&*self.shape(a.ty)?, Shape::Int) {
            b.ty
        } else {
            a.ty
        };
        let sort = self.sort_of(wide, w)?;
        let a = self.fit_value(a, wide, w)?;
        let b = self.fit_value(b, wide, w)?;
        Ok((a, b, sort))
    }

    /// The law trigger of `head`, with its operands, that the term met:
    /// noted only where some law wants its form, and where the
    /// interpretation gives laws.
    fn trigger(
        &mut self,
        head: Option<Head>,
        operands: &[&Meant<'m, W>],
        w: &mut W,
    ) -> Option<usize> {
        let std_only = self.std_only()?;
        let head = head?;
        if !self.within.laws().wants(head, std_only) {
            return None;
        }
        let mut written = Vec::with_capacity(operands.len());
        for operand in operands {
            written.push(self.value((*operand).clone(), w).ok()?);
        }
        self.meet(head, written)
    }

    /// The value of the const `of`, of `ty`, read at `at`: what the goal
    /// read of it before, else what the interpretation computes of it, else
    /// its body as it says, kept for the goal.
    pub(super) fn constant_value(
        &mut self,
        of: ConstId,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        self.once(
            |memo| &mut memo.consts,
            of,
            |this, w| {
                if this.is_past_frames() {
                    return Err(NoValue::Past(Limit::Depth, at).into());
                }
                match this.computed_once(Once::Kept(Kept::Const(of)), at) {
                    Some(computed) => {
                        if let Some(value) = computed.as_ref().ok().and_then(Meant::whole) {
                            this.wrote(value);
                        }
                        computed
                    }
                    None => Ok(this.const_chosen(of, ty, at, w)?.declared_as(of.symbol())),
                }
            },
            w,
        )
    }

    /// What the const `of` is known whole as, where its body is no value
    /// left undecided.
    pub(super) fn const_known(&mut self, of: ConstId, w: &mut W) -> Option<KnownAs> {
        let opened = self.model.bodies().open(Valued::Const(of));
        let root = opened_body(opened, of.symbol()).ok()?.root();
        if undecided_limits(root).is_some() {
            return None;
        }
        let meant = self
            .callee(Vec::new(), |session| session.meant(root, w))
            .ok()?;
        meant.declared_as(of.symbol()).known_as()
    }

    /// The const `of` as its body says: where the body is a value left
    /// undecided, one value of its type for every goal that reads it,
    /// with what bounds it given, so a choice the design leaves open is
    /// every value at once; and otherwise its body, read over those.
    fn const_chosen(&mut self, of: ConstId, ty: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        let opened = self.model.bodies().open(Valued::Const(of));
        let opened = opened_body(opened, of.symbol())?;
        let root = opened.root();
        let Some(limits) = undecided_limits(root) else {
            return self.callee(Vec::new(), |session| session.meant(root, w));
        };
        let atom = Atom::of(AtomOf::Const(of));
        let known = self.has_atom(&atom);
        let value = self.atom(&atom, ty, at, w)?;
        if known {
            return Ok(value);
        }
        let said = self.callee(Vec::new(), |session| {
            let said = session.bounded(root.at(), (value.clone(), ty), limits, w);
            truths::all_truthful(said, w)
        });
        let given = Given::new(GivenOf::Bound, Some(atom), self.model);
        self.assume(said, given, w);
        Ok(value)
    }

    /// What the declared value `of` means, of `ty`, read at `at`: what the
    /// interpretation computes of it, else its body's meaning in a frame of
    /// its own, asked once per goal and kept in `memo.declared`. A term that
    /// names it and a name read as its value both read it.
    pub(super) fn declared_value(
        &mut self,
        of: ValueId,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let meant = self.once(
            |memo| &mut memo.declared,
            of,
            |this, w| {
                if this.is_past_frames() {
                    return Err(NoValue::Past(Limit::Depth, at).into());
                }
                match this.computed_once(Once::Kept(Kept::Declared(of)), at) {
                    Some(computed) => computed,
                    None => this.declared_body(of, w),
                }
            },
            w,
        )?;
        Ok(meant.retyped(ty))
    }

    /// The meaning of the body of the declared value `of`, in a frame of
    /// its own.
    pub(super) fn declared_body(&mut self, of: ValueId, w: &mut W) -> Meaning<'m, W> {
        let opened = self.model.bodies().open(Valued::Line(of));
        let root = opened_body(opened, of.symbol())?.root();
        let meant = self.callee(Vec::new(), |session| session.meant(root, w))?;
        Ok(meant.declared_as(of.symbol()))
    }

    /// A value the design leaves undecided at `t`, of the goal's body: an
    /// atom with what bounds it given.
    fn undecided(
        &mut self,
        t: TermRef<'m>,
        limits: UndecidedBounds<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if self.head().opens != Opens::Goal || self.inside() {
            return Err(Why::Nested(t.at()));
        }
        let atom = Atom::of(AtomOf::Undecided(t.at()));
        let known = self.has_atom(&atom);
        let value = self.atom(&atom, t.ty(), t.at(), w)?;
        if !known {
            let said = self.bounded(t.at(), (value.clone(), t.ty()), limits, w);
            let said = truths::all_truthful(said, w);
            let given = Given::new(GivenOf::Bound, Some(atom), self.model);
            self.assume(said, given, w);
        }
        Ok(value)
    }

    /// A template filled: the text a known template and a known hole
    /// record make, or what the domain fills of the template and its holes.
    fn fill(
        &mut self,
        t: TermRef<'m>,
        template: TermRef<'m>,
        holes: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let template = self.meant(template, w)?;
        let holes = self.meant(holes, w)?;
        if let (Some(case), Some(Ok(value))) =
            (&self.case, holes.whole().map(|value| value.clone().leave()))
        {
            case.read_into([&value]);
        }
        let (at, ty) = (t.at(), t.ty());
        let signed = self.model.signed();
        let symbols = signed.names().symbols();
        self.folded(
            [template, holes],
            ty,
            |[template, holes]| template.filled(holes, signed, at, ty),
            |session, [template, holes], w| {
                let unfilled = || Why::from(NoValue::Holed(at));
                let template = template.whole().ok_or_else(unfilled)?;
                let shape = session.shape(holes.ty)?;
                let fault = || Why::Fault(fair_value::CheckerFault::MalformedTerm);
                let fields: Vec<(FieldId, TyId)> = shape
                    .fields()
                    .ok_or_else(fault)?
                    .iter()
                    .filter_map(|(part, hole_ty)| match part {
                        PartOf::Field(field) => Some((*field, *hole_ty)),
                        PartOf::TupleSlot(_) | PartOf::Whole => None,
                    })
                    .collect();
                let parts = template.template(symbols, &fields).ok_or_else(fault)?;
                let sort = session.sort_of(ty, w)?;
                let mut joined: Option<W::Value> = None;
                for part in &parts {
                    let next = match part {
                        LiteralPart::Text(run) => w.text(run, &sort),
                        LiteralPart::Hole((field, hole_ty)) => {
                            let read = session.read_field(holes.clone(), *field, holes.ty, w)?;
                            let (read, shape_ty) = if let Some(record) = session
                                .model
                                .signed()
                                .types()
                                .ty(*hole_ty)
                                .unrefined()
                                .laid_out_by()
                                && let Some(text_field) =
                                    session.model.signed().shapes().from_text_field(record)
                            {
                                let text_ty =
                                    session.model.signed().types().ty(*hole_ty).unrefined().id();
                                let inner = session.read_field(read, text_field, text_ty, w)?;
                                (session.value(inner, w)?, ty)
                            } else {
                                (session.value(read, w)?, *hole_ty)
                            };
                            match *session.shape(shape_ty)? {
                                Shape::Text => read,
                                Shape::Int => {
                                    let text = by_theory(Op::Decimal, &[read], &sort, w)
                                        .ok_or_else(unfilled)?;
                                    let text = Meant::answer(text, ty, w)?;
                                    session.value(text, w)?
                                }
                                Shape::Truth
                                | Shape::Ratio
                                | Shape::List(_)
                                | Shape::Set(_)
                                | Shape::Map(..)
                                | Shape::Finite(_)
                                | Shape::Data { .. }
                                | Shape::Opaque(_) => return Err(unfilled()),
                            }
                        }
                    };
                    joined = Some(match joined {
                        Some(before) => w.concat(before, next, &sort),
                        None => next,
                    });
                }
                Ok(joined.unwrap_or_else(|| w.text("", &sort)))
            },
            w,
        )
    }

    /// The value of `field` omitted on an attribute of `record` written on
    /// `on`: from the nearest inherited attribute on a strict ancestor that
    /// sets `field`, else `field`'s default.
    fn inherited_field(
        &mut self,
        on: Holder,
        record: RecordId,
        field: FieldId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(inherited) = self.model.inherited_attr_field(on, record, field) {
            let root = inherited.map_err(|why| Why::Error(why.clone()))?;
            return self.callee(Vec::new(), |session| session.meant(root, w));
        }
        let opened = self.model.bodies().open(Valued::Default(field));
        let opened = opened_body(opened, field.symbol())?;
        self.callee(Vec::new(), |session| session.meant(opened.root(), w))
    }

    /// Each field of a record or a variant built in `t`, from what gives
    /// it, each as a value of the type its line gives the field.
    fn inits(
        &mut self,
        t: TermRef<'m>,
        record: Option<RecordId>,
        spread_terms: &[TermRef<'m>],
        fields: &[(FieldId, FieldSource<Viewed<'m>>)],
        w: &mut W,
    ) -> Result<Vec<(FieldId, Meant<'m, W>)>, Why> {
        let mut spread = Vec::with_capacity(spread_terms.len());
        for one in spread_terms {
            spread.push(self.meant(*one, w)?);
        }
        let mut made = Vec::with_capacity(fields.len());
        for (field, from) in fields {
            let value = match *from {
                FieldSource::Given { term, .. } => self.meant(term, w)?,
                FieldSource::Spread {
                    spread: idx,
                    field: src_field,
                } => {
                    let value = spread.get(idx).cloned();
                    let holder = spread_terms.get(idx).map(|one| one.ty());
                    let (Some(value), Some(holder)) = (value, holder) else {
                        return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
                    };
                    self.read_field(value, src_field, holder, w)?
                }
                FieldSource::Default => {
                    let opened = self.model.bodies().open(Valued::Default(*field));
                    let opened = opened_body(opened, field.symbol())?;
                    self.callee(Vec::new(), |session| session.meant(opened.root(), w))?
                }
                FieldSource::Inherited(on) => {
                    let Some(of) = record else {
                        return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
                    };
                    self.inherited_field(on, of, *field, w)?
                }
            };
            // A field is held at the type its line gives it.
            let field_ty = self.field_ty(*field, t.ty())?;
            let value = match value.held {
                // A value made of parts is no number, which is all fitting changes.
                Repr::Known(_) | Repr::Made(..) | Repr::Listed(..) | Repr::Placed(..) => {
                    value.retyped(field_ty)
                }
                Repr::Value(_) | Repr::Truth(_) => {
                    let fitted = self.fit_value(value, field_ty, w)?;
                    Meant::answer(fitted, field_ty, w)?
                }
            };
            made.push((*field, value));
        }
        Ok(made)
    }

    /// A record built in `t`, keeping each field that has a known value as
    /// it is and each other field as the reason it has none, falling back
    /// to [`Self::meant`] when a field holds a domain value.
    fn partial_record(
        &mut self,
        t: TermRef<'m>,
        of: RecordId,
        spread_terms: &[TermRef<'m>],
        fields: &[(FieldId, FieldSource<Viewed<'m>>)],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let mut spread = Vec::with_capacity(spread_terms.len());
        for one in spread_terms {
            spread.push(self.meant(*one, w));
        }
        let mut built_fields = Vec::with_capacity(fields.len());
        for (field, from) in fields {
            let value = match *from {
                FieldSource::Given { term, .. } => self.meant(term, w),
                FieldSource::Spread {
                    spread: idx,
                    field: src_field,
                } => match (spread.get(idx), spread_terms.get(idx)) {
                    (Some(Ok(whole)), Some(holder_term)) => {
                        let part = whole.known_part().and_then(|known| known.field(src_field));
                        match part {
                            Some(Ok(part)) => Ok(Meant::known(part, t.ty())),
                            Some(Err(why)) => Err(Why::from(why)),
                            // A whole the domain holds gives the domain's field.
                            None => self.read_field(whole.clone(), src_field, holder_term.ty(), w),
                        }
                    }
                    (Some(Err(why)), Some(_)) => Err(why.clone()),
                    (None, _) | (_, None) => {
                        return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
                    }
                },
                FieldSource::Default => {
                    let opened = self.model.bodies().open(Valued::Default(*field));
                    match opened_body(opened, field.symbol()) {
                        Ok(opened) => {
                            self.callee(Vec::new(), |session| session.meant(opened.root(), w))
                        }
                        Err(why) => Err(why),
                    }
                }
                FieldSource::Inherited(on) => self.inherited_field(on, of, *field, w),
            };
            let part = match value {
                Ok(meant) => match &meant.held {
                    Repr::Known(known) => Ok(known.clone()),
                    Repr::Value(_)
                    | Repr::Made(..)
                    | Repr::Listed(..)
                    | Repr::Placed(..)
                    | Repr::Truth(_) => {
                        return self.meant(t, w);
                    }
                },
                Err(why) => Err(why.no_value()),
            };
            built_fields.push((*field, part));
        }
        let record = Interim::record(of, self.model.signed().names().layouts(), built_fields)?;
        Ok(Meant::known(record, t.ty()))
    }

    /// A field each arm has, read at the arm the value is of: the value
    /// read is the one there.
    fn arm_field(
        &mut self,
        t: TermRef<'m>,
        of: TermRef<'m>,
        fields: &[FieldId],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let value = self.meant(of, w)?;
        let (ty, result) = (of.ty(), t.ty());
        self.folded(
            [value],
            result,
            |[known]| {
                let found = fields.iter().find_map(|field| known.field(*field));
                found.cloned().ok_or(NoValue::Unread(result))
            },
            |session, [value], w| session.arm_field_asked(&value, ty, result, fields, w),
            w,
        )
    }

    /// The domain's value of a field each arm of `ty` has, of `value`, of
    /// the type `result`: the field of the arm it is at.
    fn arm_field_asked(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        result: TyId,
        fields: &[FieldId],
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let shape = self.shape(ty)?;
        let mut cases: Vec<Case<'m, W>> = Vec::new();
        if let Some(arms) = shape.arms() {
            // The arms that have one of the fields, each with that field.
            let mut picks = Vec::with_capacity(arms.len());
            for (nth, arm) in arms.iter().enumerate() {
                let Ok(of_arm) = self.fields_of(*arm) else {
                    continue;
                };
                if let Some(field) = fields.iter().find(|field| of_arm.contains(field)) {
                    picks.push((nth, *arm, *field));
                }
            }
            let covers = (0..arms.len()).all(|nth| picks.iter().any(|(one, ..)| *one == nth));
            for (nth, arm, field) in picks {
                let is = self.sum_is(value.clone(), ty, nth, w)?;
                let read = |s: &mut Self, w: &mut W| {
                    let there = s.sum_part(value.clone(), ty, nth, w)?;
                    s.read_field(there, field, arm, w)
                };
                cases.push(self.case_of(is, read, w)?);
            }
            let mut cases = cases.into_iter();
            let chosen = self.first_holding(result, covers, |_, _| cases.next().map(Ok), w)?;
            return self.value(chosen, w);
        }
        let symbols = self.model.signed().names().symbols();
        let of_enum = match &*shape {
            Shape::Finite(of)
            | Shape::Data {
                of: FamilyOf::Enum(of),
                ..
            } => Some(*of),
            _ => None,
        };
        let layouts = self.model.signed().names().layouts();
        let picks: Vec<(VariantId, FieldId)> = of_enum
            .into_iter()
            .flat_map(|of| symbols.variants(of).iter().copied())
            .filter_map(|variant| {
                let mut carried = layouts.payload_fields(variant)?.ok()?;
                Some((variant, carried.find(|field| fields.contains(field))?))
            })
            .collect();
        if picks.is_empty() {
            let mut cases = cases.into_iter();
            let chosen = self.first_holding(result, false, |_, _| cases.next().map(Ok), w)?;
            return self.value(chosen, w);
        }
        let of_enum = of_enum.ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let every = symbols.variants(of_enum);
        let covers = every
            .iter()
            .all(|one| picks.iter().any(|(pick, _)| pick == one));
        for (variant, field) in picks {
            let is = self.is_variant(value.clone(), variant, ty, w)?;
            let read = |s: &mut Self, w: &mut W| s.read_field(value.clone(), field, ty, w);
            cases.push(self.case_of(is, read, w)?);
        }
        let mut cases = cases.into_iter();
        let chosen = self.first_holding(result, covers, |_, _| cases.next().map(Ok), w)?;
        self.value(chosen, w)
    }

    /// What a place holds after the step. Read of no step, or of a value
    /// that is no place, it is any value of its type.
    fn primed(
        &mut self,
        t: TermRef<'m>,
        path: &PlacePath<Viewed<'m>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let at = t.at();
        let any = Atom::of(AtomOf::Undecided(at));
        let (_, Some(next)) = self.moments() else {
            return self.atom(&any, t.ty(), at, w);
        };
        match path.root {
            PlaceRoot::Held(StatePlace::Store(id)) => {
                self.primed_held(PrimedHeld::Store(id), t.ty(), &path.fields, (next, at), w)
            }
            PlaceRoot::Held(held) => {
                let root = self.model.root(held);
                let atom = Atom::of(AtomOf::Held(root, next));
                if let Some(ty) = root.ty(self.model.signed().sigs(), None) {
                    return self.through(atom, ty, &path.fields, t, w);
                }
                self.atom(&atom.under_fields(&path.fields), t.ty(), at, w)
            }
            PlaceRoot::Local(declared) => {
                let place = match self.stands(declared) {
                    Ok(LocalBound::Place(atom)) => {
                        if atom.parts.is_empty()
                            && let Some((root, _)) = atom.held_at()
                        {
                            if let Some(id) = root.store() {
                                return self.primed_held(
                                    PrimedHeld::Store(id),
                                    declared.ty(),
                                    &path.fields,
                                    (next, at),
                                    w,
                                );
                            }
                            if self.model.is_held_ty(declared.ty()) {
                                return self.primed_held(
                                    PrimedHeld::Local(root, &atom),
                                    declared.ty(),
                                    &path.fields,
                                    (next, at),
                                    w,
                                );
                            }
                        }
                        atom.at(next)
                    }
                    Ok(LocalBound::Provided(atom, from, by)) if path.fields.is_empty() => {
                        return self.provided_at(&atom.at(next), (from, t.ty()), &by, at, w);
                    }
                    Ok(LocalBound::Value(value)) => {
                        let of = value.declared.and_then(ValueId::of);
                        let Some(id) = of.filter(|id| self.model.is_held_value(*id)) else {
                            return self.atom(&any, t.ty(), at, w);
                        };
                        return self.primed_held(
                            PrimedHeld::Store(id),
                            declared.ty(),
                            &path.fields,
                            (next, at),
                            w,
                        );
                    }
                    Ok(LocalBound::Provided(..)) => {
                        return self.atom(&any, t.ty(), at, w);
                    }
                    Err(_) => {
                        if declared.binds_instance() {
                            match self.head().instance.value.clone() {
                                InstanceValue::None => {}
                                InstanceValue::Two { after, .. }
                                | InstanceValue::AfterOnly { after, .. } => {
                                    let mut held = after;
                                    for &field in &path.fields {
                                        let holder = held.ty;
                                        held = self.carried_field(held, field, holder, w)?;
                                    }
                                    return Ok(held);
                                }
                                InstanceValue::One(_) => {
                                    return Err(Why::Fault(
                                        fair_value::CheckerFault::UnexpectedForm,
                                    ));
                                }
                            }
                        }
                        return match self.held_atom(declared, next) {
                            Some(atom) => self.through(atom, declared.ty(), &path.fields, t, w),
                            None => self.atom(&any, t.ty(), at, w),
                        };
                    }
                };
                self.atom(&place.under_fields(&path.fields), t.ty(), at, w)
            }
        }
    }

    /// Primed held thing: its immutable metadata record carrying `(root, next)`.
    fn primed_held(
        &mut self,
        held: PrimedHeld<'_>,
        ty: TyId,
        fields: &[FieldId],
        (next, at): (Moment, NodeRef),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let mut value = match held {
            PrimedHeld::Store(id) => {
                let root_ty = self.model.signed().sigs().value(id).unwrap_or(ty);
                self.declared_value(id, root_ty, at, w)?
                    .at_store(self.model.root(id), next)
            }
            PrimedHeld::Local(root, atom) => self
                .atom(&atom.at(Moment::Before), ty, at, w)?
                .at_store(root, next),
        };
        for &field in fields {
            let holder = value.ty;
            value = self.read_field(value, field, holder, w)?;
        }
        Ok(value)
    }

    /// The value at `path` of the record `atom` stands for, of the type
    /// `ty`, read field by field, so each record on the way that the step
    /// keeps is the atom it was, with what its type asks.
    fn through(
        &mut self,
        atom: Atom,
        ty: TyId,
        path: &[FieldId],
        t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (mut atom, mut ty) = (atom, ty);
        for (nth, field) in path.iter().enumerate() {
            // A field of a value that is no record is read directly.
            if self.fields_of(ty).is_err() {
                let rest = path.get(nth..).unwrap_or_default();
                return self.atom(&atom.under_fields(rest), t.ty(), t.at(), w);
            }
            let declared = self.field_ty(*field, ty)?;
            if self.kept_through(&atom) {
                self.atom(&atom, ty, t.at(), w)?;
            }
            atom = atom.with_field(*field);
            ty = declared;
        }
        self.atom(&atom, ty, t.at(), w)
    }

    /// Whether the step keeps the place `atom` stands for to its moment,
    /// or the goal is asked across no step.
    fn kept_through(&self, atom: &Atom) -> bool {
        match atom.held_at() {
            Some((root, moment)) if !moment.is_before() => {
                self.does_to(moment, &Place::at(root, &atom.parts)).kept()
            }
            _ => true,
        }
    }

    /// `[a, b]`: the list the interpreter knows where each item is known, and else
    /// the domain's list of the items with its elements remembered.
    fn listed(&mut self, t: TermRef<'m>, items: &[TermRef<'m>], w: &mut W) -> Meaning<'m, W> {
        let mut meant = Vec::with_capacity(items.len());
        for item in items {
            meant.push(self.meant(*item, w)?);
        }
        self.list_made(t.ty(), meant, w)
    }

    /// The list of `ty` made of `meant`.
    pub(super) fn list_made(
        &mut self,
        ty: TyId,
        meant: Vec<Meant<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let element = self.shape(ty)?.element();
        let element = element.ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let fold = match all_known(&meant) {
            Some(values) => Fold::Known(known_of(
                Value::List(values.into_iter().cloned().collect()),
                ty,
            )),
            None => Fold::Unfolded,
        };
        fold.or_ask(|| {
            let mut values = Vec::with_capacity(meant.len());
            let mut parts = Vec::with_capacity(meant.len());
            for one in meant {
                let value = self.fit_value(one.clone(), element, w)?;
                let item_meant = match one.held {
                    Repr::Known(_) | Repr::Made(..) | Repr::Listed(..) | Repr::Placed(..) => {
                        one.retyped(element)
                    }
                    Repr::Value(_) | Repr::Truth(_) => Meant::answer(value.clone(), element, w)?,
                };
                parts.push(ReadAt {
                    value: value.clone(),
                    meant: item_meant,
                });
                values.push(value);
            }
            let sort = self.sort_of(ty, w)?;
            Ok(Meant::answer(w.list(&sort, values), ty, w)?.listed_of(parts))
        })
    }

    /// `{a, b}`: the set the interpreter knows where each item is known, and else
    /// the domain's set of the items.
    fn set_of_items(&mut self, t: TermRef<'m>, items: &[TermRef<'m>], w: &mut W) -> Meaning<'m, W> {
        let set = |each: Vec<Value>| Value::Set(each.into_iter().collect());
        self.items_made(t, items, set, W::set, w)
    }

    /// `{ k: v, ... }`: the map the interpreter knows where each key and value is known,
    /// and else the domain's map of the entries.
    fn map_of_entries(
        &mut self,
        t: TermRef<'m>,
        entries: &[(TermRef<'m>, TermRef<'m>)],
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = t.ty();
        let Shape::Map(key_ty, val_ty) = *self.shape(ty)? else {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        };
        let mut meant = Vec::with_capacity(entries.len());
        for (k, v) in entries {
            meant.push((self.meant(*k, w)?, self.meant(*v, w)?));
        }
        let all_known_pairs: Option<Vec<(Value, Value)>> = meant
            .iter()
            .map(|(k, v)| Some((k.whole()?.clone(), v.whole()?.clone())))
            .collect();
        let fold = match all_known_pairs {
            Some(pairs) => Fold::Known(known_of(Value::Map(pairs.into_iter().collect()), ty)),
            None => Fold::Unfolded,
        };
        fold.or_ask(|| {
            let mut pairs = Vec::with_capacity(meant.len());
            for (k, v) in meant {
                pairs.push((self.fit_value(k, key_ty, w)?, self.fit_value(v, val_ty, w)?));
            }
            let sort = self.sort_of(ty, w)?;
            Meant::answer(w.map(&sort, pairs), ty, w)
        })
    }

    /// The list or set `t` of `items`: the value `known` makes of the
    /// items' known values where each is known, and else what `ask` has
    /// the domain make of the items read as its element type.
    fn items_made(
        &mut self,
        t: TermRef<'m>,
        items: &[TermRef<'m>],
        known: impl FnOnce(Vec<Value>) -> Value,
        ask: impl FnOnce(&mut W, &W::Sort, Vec<W::Value>) -> W::Value,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = t.ty();
        let element = self.shape(ty)?.element();
        let element = element.ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let mut meant = Vec::with_capacity(items.len());
        for item in items {
            meant.push(self.meant(*item, w)?);
        }
        let fold = match all_known(&meant) {
            Some(values) => Fold::Known(known_of(known(values.into_iter().cloned().collect()), ty)),
            None => Fold::Unfolded,
        };
        fold.or_ask(|| {
            let mut values = Vec::with_capacity(meant.len());
            for one in meant {
                values.push(self.fit_value(one, element, w)?);
            }
            let sort = self.sort_of(ty, w)?;
            Meant::answer(ask(w, &sort, values), ty, w)
        })
    }

    /// `a .. b` as a set: the numbers from one to the other.
    fn ranged(
        &mut self,
        t: TermRef<'m>,
        low: TermRef<'m>,
        high: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let low = self.meant(low, w)?;
        let high = self.meant(high, w)?;
        let (low_ty, high_ty, ty, at) = (low.ty, high.ty, t.ty(), t.at());
        if w.tracks_value_cost() {
            let Shape::Set(member) = *self.shape(ty)? else {
                return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
            };
            let sort = self.sort_of(ty, w)?;
            let low = self.fit_value(low, member, w)?;
            let high = self.fit_value(high, member, w)?;
            return Meant::answer(w.range(low, high, &sort), ty, w);
        }
        self.folded(
            [low, high],
            ty,
            |[low, high]| {
                let Value::Num(low) = low else {
                    return Err(NoValue::Unread(low_ty));
                };
                let Value::Num(high) = high else {
                    return Err(NoValue::Unread(high_ty));
                };
                Ok(Value::Set(ints(*low, *high, at)?.into_iter().collect()))
            },
            |session, [low, high], w| {
                let Shape::Set(member) = *session.shape(ty)? else {
                    return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
                };
                let sort = session.sort_of(ty, w)?;
                let low = session.fit_value(low, member, w)?;
                let high = session.fit_value(high, member, w)?;
                Ok(w.range(low, high, &sort))
            },
            w,
        )
    }

    /// An operator of logic: the right operand is read only where the
    /// left does not settle the result.
    fn logic(
        &mut self,
        t: TermRef<'m>,
        op: Logic,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if op == Logic::Or
            && self.in_may.is_some()
            && (self.model.names_calls(t)
                || t.descendants()
                    .into_iter()
                    .any(|one| one.outcome().is_some()))
        {
            let a = self.meant(left, w);
            let b = self.meant(right, w);
            a?;
            b?;
            return Ok(known_of(Value::Truth(true), t.ty()));
        }
        let read = self.meant(left, w);
        let prev_excluded = self.excluded_sites.len();
        if op == Logic::Or {
            let mut nodes = Vec::new();
            positive_or_calls(left, &mut nodes);
            let head = self.head();
            let sites: Vec<_> = nodes.into_iter().map(|at| head.site(at)).collect();
            self.excluded_sites.extend(sites);
        }
        let joined = self.joined(op, read.clone(), |s, w| s.meant(right, w), t.ty(), w);
        self.excluded_sites.truncate(prev_excluded);
        if op != Logic::Or || self.head().reading != CallReading::Chosen {
            return joined;
        }
        // A side with no meaning leaves the disjunction as the join settles it.
        match (joined, read) {
            (Ok(joined), Ok(read)) => self.one_chosen(joined, (left, read), right, w),
            (joined, _) => joined,
        }
    }

    /// The disjunction `joined` of `left`, read as `read`, and `right`, as the
    /// step that makes its calls reads it: the calls of the disjunct that holds
    /// are made, so where the left one holds, no call that only the right one
    /// names is.
    fn one_chosen(
        &mut self,
        joined: Meant<'m, W>,
        (left, read): (TermRef<'m>, Meant<'m, W>),
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = joined.ty;
        let signed = self.model.signed();
        let (on_right, on_left) = (right.step_effects(signed).0, left.step_effects(signed).0);
        if on_right.is_empty() || read.known_truth()? == Some(false) {
            return Ok(joined);
        }
        let mut unmade = Vec::with_capacity(on_right.len());
        for call in on_right {
            let made = self.meant(call.term, w).and_then(|made| made.into_truth(w));
            let mut same = Vec::new();
            for named in on_left.iter().filter(|named| named.callee == call.callee) {
                same.push(self.same_args(*named, call, w));
            }
            let (Ok(made), Ok(same)) = (made, same.into_iter().collect::<Result<Vec<_>, _>>())
            else {
                // A call that reads only inside its disjunct leaves the disjunction as written.
                return Ok(joined);
            };
            let not = w.not(made);
            let same = truths::any(same, w);
            unmade.push(truths::either(not, &same, w));
        }
        let unmade = truths::all(unmade, w);
        let chosen = truths::then(read.into_truth(w)?, &unmade, w);
        let joined = joined.into_truth(w)?;
        Meant::answer_truth(truths::both(joined, &chosen, w), ty, w)
    }

    /// That the two calls' arguments are each equal, read here.
    fn same_args(&mut self, one: CallRef<'m>, other: CallRef<'m>, w: &mut W) -> Truthful<'m, W> {
        let at = other.term.at();
        if one.args().len() != other.args().len() {
            return Ok(w.truth_of(false));
        }
        let mut all = Vec::new();
        for (a, b) in one.args().zip(other.args()) {
            let (a, b) = (self.meant(a, w)?, self.meant(b, w)?);
            all.push(self.equal(a, b, at, w)?);
        }
        Ok(truths::all(all, w))
    }

    /// `=`: the two sides equal, on the fields compared where `common`
    /// names some.
    fn compared(
        &mut self,
        t: TermRef<'m>,
        common: &Common,
        left_t: TermRef<'m>,
        right_t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        if let Some(done) = self.note_outcome(t, w) {
            return done;
        }
        let at = t.at();
        let (left_ty, right_ty) = (left_t.ty(), right_t.ty());
        let (left, right) = (self.meant(left_t, w)?, self.meant(right_t, w)?);
        for (side, ty) in [(&left, left_ty), (&right, right_ty)] {
            self.give_type_stated(side, ty, at, w);
        }
        if let Some(is_one) = self.one_held_thing(&left, &right) {
            return Ok(known_of(Value::Truth(is_one), t.ty()));
        }
        self.folded_truth(
            [left, right],
            t.ty(),
            |[l, r]| l.same(r, common),
            |session, [left, right], w| match common {
                Common::At(_) => session.equal(left, right, at, w),
                Common::Fields { fields, .. } => {
                    let mut all = Vec::with_capacity(fields.len());
                    for field in fields {
                        let l = session.read_field(left.clone(), *field, left_ty, w)?;
                        let r = session.read_field(right.clone(), *field, right_ty, w)?;
                        all.push(session.equal(l, r, at, w));
                    }
                    truths::all_truthful(all, w)
                }
            },
            w,
        )
    }

    /// An order between two numbers: an optional that holds `none` is in
    /// no order.
    pub(super) fn ordered(
        &mut self,
        t: TermRef<'m>,
        op: Ordered,
        left_t: TermRef<'m>,
        right_t: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let strict = op.strict();
        let left = (self.meant(left_t, w)?, self.resolved(left_t.ty()));
        let right = (self.meant(right_t, w)?, self.resolved(right_t.ty()));
        let ((low, low_ty), (high, high_ty)) = op.ordered(left, right);
        let low_opt = self.shape(low_ty)?.held().is_some();
        let high_opt = self.shape(high_ty)?.held().is_some();
        self.reads_into([&low, &high]);
        self.folded_truth(
            [low, high],
            t.ty(),
            |[l, r]| {
                let known = if strict { l.less(r) } else { l.at_most(r) };
                known.ok_or(NoValue::Unread(low_ty))
            },
            move |session, [low, high], w| {
                let (low_is, high_is) = (low.clone(), high.clone());
                let read = move |s: &mut Self, w: &mut W| -> Truthful<'m, W> {
                    let low = if low_opt {
                        s.optional_part(low, low_ty, w)?
                    } else {
                        low
                    };
                    let high = if high_opt {
                        s.optional_part(high, high_ty, w)?
                    } else {
                        high
                    };
                    let (low, high, sort) = s.common_numbers(low, high, w)?;
                    Ok(if strict {
                        w.less(low, high, &sort)
                    } else {
                        w.at_most(low, high, &sort)
                    })
                };
                match (low_opt, high_opt) {
                    (false, false) => read(session, w),
                    (true, false) => {
                        let presence = session.optional_is(low_is, low_ty, w)?;
                        session.guarded(Logic::And, presence, read, w)
                    }
                    (false, true) => {
                        let presence = session.optional_is(high_is, high_ty, w)?;
                        session.guarded(Logic::And, presence, read, w)
                    }
                    (true, true) => {
                        let low_presence = session.optional_is(low_is, low_ty, w)?;
                        let high_presence = session.optional_is(high_is, high_ty, w)?;
                        session.guarded(
                            Logic::And,
                            low_presence,
                            move |s, w| s.guarded(Logic::And, high_presence, read, w),
                            w,
                        )
                    }
                }
            },
            w,
        )
    }

    /// `left op right` for an operator of arithmetic, in the term `t`.
    fn arithmetic(
        &mut self,
        t: TermRef<'m>,
        op: Arith,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (a, b) = (self.meant(left, w)?, self.meant(right, w)?);
        self.reads_into([&a, &b]);
        let met = self.trigger(t.law_head(), &[&a, &b], w);
        let (tys, ty, at) = ((a.ty, b.ty), t.ty(), t.at());
        let made = self.folded(
            [a, b],
            ty,
            |[lhs, rhs]| match op {
                Arith::Add => lhs.add(rhs, tys, at),
                Arith::Sub => lhs.sub(rhs, tys, at),
                Arith::Mul => lhs.mul(rhs, tys, at),
                Arith::Div => lhs.div(rhs, tys, at),
            },
            |session, [a, b], w| {
                // A quotient by a known number is the product with its inverse.
                let divisor = match b.whole() {
                    Some(Value::Num(number)) => Some(*number),
                    Some(_) => return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm)),
                    None => None,
                };
                let inverse = divisor.and_then(|n| Rational::from(1).checked_div(n).ok());
                let sort = session.sort_of(ty, w)?;
                let a = session.fit_value(a, ty, w)?;
                if op.is_div()
                    && let Some(inverse) = inverse
                {
                    let inverse = w.number(inverse, &sort);
                    return Ok(w.mul(a, inverse, &sort));
                }
                let b = session.fit_value(b, ty, w)?;
                Ok(match op {
                    Arith::Add => w.add(a, b, &sort),
                    Arith::Sub => w.sub(a, b, &sort),
                    Arith::Mul => w.mul(a, b, &sort),
                    Arith::Div => w.div(a, b, &sort),
                })
            },
            w,
        )?;
        self.met_as(met, &made, w);
        Ok(made)
    }

    /// `a ∪ b`, `a ∩ b` or `a ∖ b`: a list counts as its members.
    fn set_made(
        &mut self,
        t: TermRef<'m>,
        op: SetMade,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (a, b) = (self.meant(left, w)?, self.meant(right, w)?);
        let met = self.trigger(t.law_head(), &[&a, &b], w);
        let (tys, ty) = ((a.ty, b.ty), t.ty());
        let made = self.folded(
            [a, b],
            ty,
            |[lhs, rhs]| match op {
                SetMade::Union => lhs.union(rhs, tys),
                SetMade::Inter => lhs.inter(rhs, tys),
                SetMade::Without => lhs.without(rhs, tys),
            },
            |session, [a, b], w| {
                let sort = session.sort_of(ty, w)?;
                let a = session.set_value(a, ty, w)?;
                let b = session.set_value(b, ty, w)?;
                Ok(match op {
                    SetMade::Union => w.union(a, b, &sort),
                    SetMade::Inter => w.inter(a, b, &sort),
                    SetMade::Without => w.without(a, b, &sort),
                })
            },
            w,
        )?;
        self.met_as(met, &made, w);
        Ok(made)
    }

    /// `a ⊆ b`: each member of the left is a member of the right.
    fn subset_of(
        &mut self,
        t: TermRef<'m>,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (a, b) = (self.meant(left, w)?, self.meant(right, w)?);
        let tys = (a.ty, b.ty);
        self.folded_truth(
            [a, b],
            t.ty(),
            |[l, r]| l.subset(r, tys),
            |session, [a, b], w| {
                // The sets are read as the set type of a side that is one.
                let set_ty = if matches!(&*session.shape(a.ty)?, Shape::List(_)) {
                    b.ty
                } else {
                    a.ty
                };
                let sort = session.sort_of(set_ty, w)?;
                let a = session.set_value(a, set_ty, w)?;
                let b = session.set_value(b, set_ty, w)?;
                Ok(w.subset(a, b, &sort))
            },
            w,
        )
    }

    /// The domain's value of `meant` read as a set of the type `set_ty`:
    /// a list is the set of its members.
    fn set_value(&mut self, meant: Meant<'m, W>, set_ty: TyId, w: &mut W) -> Result<W::Value, Why> {
        if !matches!(&*self.shape(meant.ty)?, Shape::List(_)) {
            return self.value(meant, w);
        }
        let list_ty = meant.ty;
        let made = self.folded(
            [meant],
            set_ty,
            |[l]| {
                let members = l.members().ok_or(NoValue::Unread(list_ty))?;
                Ok(Value::Set(members.into_iter().cloned().collect()))
            },
            |session, [meant], w| {
                let list = session.value(meant, w)?;
                let sort = session.sort_of(set_ty, w)?;
                w.set_of(list, &sort)
                    .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))
            },
            w,
        )?;
        self.value(made, w)
    }

    /// `a ++ b`: the elements of `a`, then those of `b`.
    fn concatenated(
        &mut self,
        t: TermRef<'m>,
        left: TermRef<'m>,
        right: TermRef<'m>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let (a, b) = (self.meant(left, w)?, self.meant(right, w)?);
        self.reads_into([&a, &b]);
        let met = self.trigger(t.law_head(), &[&a, &b], w);
        let (ty, at) = (t.ty(), t.at());
        let made = self.folded(
            [a, b],
            ty,
            |[lhs, rhs]| lhs.joined(rhs, at, ty),
            |session, [a, b], w| {
                let sort = session.sort_of(ty, w)?;
                let (a, b) = (session.value(a, w)?, session.value(b, w)?);
                Ok(w.concat(a, b, &sort))
            },
            w,
        )?;
        self.met_as(met, &made, w);
        Ok(made)
    }
}

/// Calls whose making directly implies `t` holds (a positive call or a disjunction of them).
fn positive_or_calls(t: TermRef<'_>, out: &mut Vec<NodeRef>) {
    match t.form() {
        Form::Call(..) => out.push(t.at()),
        Form::Narrowed(inner) | Form::Op(Operation::Coerce(_, inner)) => {
            positive_or_calls(inner, out);
        }
        Form::Op(Operation::Logic(Logic::Or, [a, b])) => {
            positive_or_calls(a, out);
            positive_or_calls(b, out);
        }
        _ => {}
    }
}
