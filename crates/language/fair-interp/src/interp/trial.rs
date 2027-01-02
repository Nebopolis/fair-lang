//! A rule under a function or a definition, or a rule on the op a
//! definition defines, asked of every input: the function's value read as
//! the rule's `result` or `answer`, each input read once by both. A
//! definition with no body is its rules' value at each input, as at a
//! call of it.

use std::collections::BTreeSet;

use fair_syntax::NodeRef;

use fair_names::symbols::{AnswerId, Callable, Group as _, RuleId, Sym};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, Promised, Under, kind};
use fair_sema::model::handles::Graded as _;
use fair_sema::model::rests::GoalOf;
use fair_sema::term::Contract;
use fair_terms::{LocalRef, ReadBy, TermRef};
use fair_types::kind::TyId;
use fair_types::provide::Provisions;

use super::atom::{Atom, AtomOf};
use super::calls::called_bounds;
use super::forms::{InCase, SkolemPlan, cases_of, part_plans, skolem_plan};
use super::handles::{Given, GivenOf, Unmeant, Why};
use super::laws::Defined;
use super::machine::{opened_body, opened_rule};
use super::session::{BoundLocals, LocalBound, Meaning, Meant, Session, Truthful};
use super::theory::World;

/// Active structural induction context for a rule under a recursive function
/// or mutual-recursion SCC.
#[derive(Clone, Debug)]
pub(super) struct Inducting {
    pub(super) of: Callable,
    pub(super) rule: RuleId,
    pub(super) scc: BTreeSet<Callable>,
}

/// The question of one rule over every input of one function or definition.
#[derive(Clone, Debug)]
pub struct Trial<'m> {
    /// The function or the definition.
    of: Callable,
    pub(super) params: Vec<TrialParam<'m>>,
    /// What the rule reads as the function's value.
    pub(super) gives: Gives<'m>,
    /// The rule, or the law's body where the function is a law.
    pub(super) rule: ClaimRule<'m>,
    /// The node of what the rule states.
    at: NodeRef,
    /// The rule's `result` or `answer`, where it reads it.
    pub(super) result: Option<LocalRef<'m>>,
    /// The definition whose op the rule is on, where it is on one.
    on_op: Option<AnswerId>,
    /// The function, rule, and mutual-recursion SCC where the rule is asked of
    /// every input and holds at each recursive call within the SCC.
    inducting: Option<Inducting>,
}

/// One input of the function or the definition a rule is asked of.
#[derive(Clone, Debug)]
pub(super) struct TrialParam<'m> {
    /// The symbol the domain's value of it is read by: the parameter's,
    /// or that of the local the definition binds.
    pub(super) symbol: Sym,
    pub(super) ty: TyId,
    /// Its local in the body, and in the rule where the rule reads it.
    pub(super) locals: [Option<LocalRef<'m>>; 2],
    /// The provisions the rule reads it through as a value of the interface
    /// the body's provider provides, where it does: `this` in a rule on the op.
    pub(super) provided: Option<Provisions>,
}

/// What a trial asks of a function's inputs: a rule's contract, or a law's
/// own body.
#[derive(Clone, Copy, Debug)]
pub(super) enum ClaimRule<'m> {
    Contract(Contract<'m>),
    Body(TermRef<'m>),
}

/// What a rule asked of a function or a definition reads as its value: its
/// body's, or, for a definition with no body, a value of which its own
/// rules hold.
#[derive(Clone, Debug)]
pub(super) enum Gives<'m> {
    /// Its body's value.
    Body(TermRef<'m>),
    /// A definition with no body.
    Unbodied(Unbodied<'m>),
}

impl<'m> Gives<'m> {
    /// The body's value, none for a definition with no body.
    const fn as_body(&self) -> Option<TermRef<'m>> {
        match self {
            Gives::Body(root) => Some(*root),
            Gives::Unbodied(_) => None,
        }
    }
}

/// A definition with no body, read by its own rules: they hold of its
/// value at every input, as at a call of it.
#[derive(Clone, Debug)]
pub(super) struct Unbodied<'m> {
    /// The definition.
    of: AnswerId,
    /// Its first rule's `this` and `input`.
    params: Box<[LocalRef<'m>]>,
    /// Its first rule's `answer`.
    answer: LocalRef<'m>,
    /// Each of its rules, with its `this` and `input`, and its `answer`.
    rules: Vec<(Contract<'m>, Box<[LocalRef<'m>]>, Option<LocalRef<'m>>)>,
}

impl<'m> Unbodied<'m> {
    /// The definition `of`, which has no body, read by what each call of
    /// it assumes.
    fn of(model: &'m Modelled, of: AnswerId) -> Result<Unbodied<'m>, Why> {
        let bodies = model.bodies();
        let mut rules = Vec::new();
        let mut first = None;
        for (rule, _) in model.promised(ReadBy::Answer(of)) {
            let contract = opened_body(bodies.open(rule), rule.symbol())?;
            first.get_or_insert(contract);
            rules.push((contract, contract.params(), contract.result()));
        }
        let no_body = || Why::NoBody(of.symbol());
        let first = first.ok_or_else(no_body)?;
        let answer = first.result().ok_or_else(no_body)?;
        Ok(Unbodied {
            of,
            params: first.params(),
            answer,
            rules,
        })
    }
}

/// What a trial's claim reads: the locals of each input in the rule, the
/// rule or law body, its node, its `result` and the definition whose op it
/// is on.
struct Claimed<'m> {
    in_rule: Vec<Option<LocalRef<'m>>>,
    rule: ClaimRule<'m>,
    at: NodeRef,
    result: Option<LocalRef<'m>>,
    on_op: Option<AnswerId>,
}

impl<'m> Trial<'m> {
    /// The trial of `under`'s function's inputs, which the function's body
    /// assumes at each call of itself on a shorter value.
    ///
    /// # Errors
    /// Why the trial has no meaning: a function with no body and no rule to
    /// read it by, an error.
    pub fn of_under(under: Under<'m>) -> Result<Trial<'m>, Unmeant<'m>> {
        let model = under.rule().owner();
        let (function, rule) = (under.function().id(), under.rule().id());
        // A rule under the definition or the function reads its parameters.
        let mut trial = Trial::by(model, function, |_, _| {
            let contract = opened_body(model.bodies().open(rule), rule.symbol())?;
            let then = contract.then();
            Ok(Claimed {
                in_rule: contract.params().iter().copied().map(Some).collect(),
                rule: ClaimRule::Contract(contract),
                at: then.at(),
                result: contract.result(),
                on_op: None,
            })
        })
        .map_err(|why| Unmeant::new(why, model))?;
        let scc = model.recursion_scc(function);
        trial.inducting = (!scc.is_empty()).then_some(Inducting {
            of: function,
            rule,
            scc,
        });
        Ok(trial)
    }

    /// The trial of `promised`'s definition's inputs, which reads `this` through
    /// the provisions of the definition's provider, and `input`. A writing
    /// definition is asked across its call instead, by a session of its own.
    ///
    /// # Errors
    /// As [`Trial::of_under`], and where the definition's provider provides
    /// nothing.
    pub fn of_promised(promised: Promised<'m>) -> Result<Trial<'m>, Unmeant<'m>> {
        // A rule on the op reads `this` and `input`.
        let model = promised.definition().owner();
        let rule_id = promised.rule().id();
        let definition = promised.answer().id();
        Trial::by(model, Callable::Answer(definition), |_, _| {
            let rule = rule_id.symbol();
            let contract = opened_body(model.bodies().open(rule_id), rule)?;
            let then = contract.then();
            let ans = contract.answering();
            let mut in_rule = Vec::with_capacity(1 + ans.inputs.len());
            in_rule.push(ans.this);
            in_rule.extend(ans.inputs);
            Ok(Claimed {
                in_rule,
                rule: ClaimRule::Contract(contract),
                at: then.at(),
                result: ans.answer,
                on_op: Some(definition),
            })
        })
        .map_err(|why| Unmeant::new(why, model))
    }

    /// The trial of the law `law` states: its body is true of every input.
    ///
    /// # Errors
    /// Why the trial has no meaning, as [`Trial::of_under`].
    pub fn of_law(law: Declared<'m, kind::Fn>) -> Result<Trial<'m>, Unmeant<'m>> {
        let model = law.owner();
        let function = Declared::<kind::CallableDecl>::from(law).id();
        // A law states its own body, with no condition and no `result`.
        Trial::by(model, function, |gives, locals| {
            let Some(root) = gives.as_body() else {
                return Err(Why::NoBody(function.symbol()));
            };
            Ok(Claimed {
                in_rule: locals.iter().copied().map(Some).collect(),
                rule: ClaimRule::Body(root),
                at: root.at(),
                result: None,
                on_op: None,
            })
        })
        .map_err(|why| Unmeant::new(why, model))
    }

    /// The trial of `function`, the rule it asks read by `claim` from the
    /// function's value and the locals of its inputs.
    fn by(
        model: &'m Modelled,
        function: Callable,
        claim: impl FnOnce(&Gives<'m>, &[LocalRef<'m>]) -> Result<Claimed<'m>, Why>,
    ) -> Result<Trial<'m>, Why> {
        let symbol = function.symbol();
        let bodies = model.bodies();
        // What the rule reads as `result` or `answer`, and each input with
        // its local in the body of that value.
        let (gives, locals, answered) = match (bodies.open(function), function) {
            (Ok(Some(callable)), _) => (Gives::Body(callable.root()), callable.params(), None),
            (Ok(None), Callable::Answer(of)) => {
                let contract = Unbodied::of(model, of)?;
                let (params, answer) = (contract.params.clone(), contract.answer);
                (Gives::Unbodied(contract), params, Some(answer))
            }
            (Ok(None), Callable::Fn(_) | Callable::Method(_)) => return Err(Why::NoBody(symbol)),
            (Err(why), _) => return Err(Why::Error(why.clone())),
        };
        let claimed = claim(&gives, &locals)?;
        // A rule on the op reads `this` through the provisions of the definition's provider.
        let provided = if let Some(answer) = claimed.on_op {
            let unprovided = Why::Unprovided(answer.symbol());
            Some(model.signed().answering(answer).ok_or(unprovided)?)
        } else {
            None
        };
        let mut params: Vec<TrialParam<'m>> = locals
            .iter()
            .enumerate()
            .map(|(nth, &in_fn)| TrialParam {
                symbol: in_fn.symbol(),
                ty: in_fn.ty(),
                locals: [Some(in_fn), claimed.in_rule.get(nth).copied().flatten()],
                provided: provided.clone().filter(|_| nth == 0),
            })
            .collect();
        // A definition with no body is given its value, as the model holds it.
        if let Some(answer) = answered {
            params.push(TrialParam {
                symbol: answer.symbol(),
                ty: answer.ty(),
                locals: [Some(answer), None],
                provided: None,
            });
        }
        Ok(Trial {
            of: function,
            params,
            gives,
            rule: claimed.rule,
            at: claimed.at,
            result: claimed.result,
            on_op: claimed.on_op,
            inducting: None,
        })
    }
}

impl<'m> Trial<'m> {
    /// A plan for each part of its rule: in each case of the function's
    /// definition, where the rule reads what the function gives, each part of
    /// the rule. It holds of every input where each part does. None where it is
    /// one goal, or a law, which states its own body.
    #[must_use]
    pub fn part_plans(&self) -> Vec<SkolemPlan<'m>> {
        let ClaimRule::Contract(rule) = self.rule else {
            return Vec::new();
        };
        let body = self.gives.as_body().filter(|_| self.result.is_some());
        part_plans(rule, body.map_or_default(cases_of))
    }
}

impl Trial<'_> {
    /// Each input, by the symbol the domain's value of it is read by, with
    /// its type.
    pub(super) fn params(&self) -> impl Iterator<Item = (Sym, TyId)> + '_ {
        self.params.iter().map(|param| (param.symbol, param.ty))
    }

    /// The type of what the function gives.
    pub(super) fn gives_ty(&self) -> TyId {
        match &self.gives {
            Gives::Body(root) => root.ty(),
            Gives::Unbodied(contract) => contract.answer.ty(),
        }
    }

    /// The node of what the rule states.
    pub(super) fn at(&self) -> NodeRef {
        self.at
    }

    /// Who asks the goal of this trial.
    #[must_use]
    pub fn asker(&self, model: &Modelled) -> super::session::Asker {
        super::session::Asker::of(model, self.shows().sym())
    }

    /// What its goal shows: what the interface promises, for a rule on the op its definition
    /// defines.
    pub(super) fn shows(&self) -> GoalOf {
        let states = match self.rule {
            ClaimRule::Contract(rule) => rule.then(),
            ClaimRule::Body(root) => root,
        };
        self.on_op
            .map_or(GoalOf::Claim(states.body().owner()), |definition| {
                GoalOf::Promise(definition.symbol())
            })
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// That the rule of `trial` holds at its inputs, or `part` of it where
    /// that is some, and the function's value there, as the rule reads it as
    /// `result`.
    pub(super) fn trial_outcome(
        &mut self,
        trial: &Trial<'m>,
        part: Option<&SkolemPlan<'m>>,
        w: &mut W,
    ) -> (W::Truth, Meaning<'m, W>) {
        let at = trial.at();
        // Only the body's own calls read a shorter value.
        self.inducting.clone_from(&trial.inducting);
        let result = match (&trial.gives, part.and_then(|part| part.case.as_ref())) {
            (Gives::Body(root), Some(case)) => self.given_in(case, root.ty(), w),
            (Gives::Body(root), None) => self.meant(*root, w),
            (Gives::Unbodied(contract), _) => self.contracted(contract, at, w),
        };
        self.inducting = None;
        let truth = match &result {
            Ok(result) => (self.give_named_beside(trial, result, w))
                .and_then(|()| self.rule_at((trial, part), LocalBound::Value(result.clone()), w)),
            // At a case with no value of the function, the rule may hold whatever it is.
            Err(_) if self.case.is_some() => {
                let none = LocalBound::Place(Atom::of(AtomOf::Undecided(at)));
                self.rule_at((trial, part), none, w)
            }
            Err(why) => Err(why.clone()),
        };
        (self.truth_or_failed(truth, w), result)
    }

    /// Gives what each rule that the goal names under the function of `trial` says of its
    /// inputs and of `result`, the function's value there.
    fn give_named_beside(
        &mut self,
        trial: &Trial<'m>,
        result: &Meant<'m, W>,
        w: &mut W,
    ) -> Result<(), Why> {
        let named = self.in_place_of(trial.of).unwrap_or_default();
        for rule in named {
            let contract = opened_rule(self.model, rule)?;
            let mut inputs = Vec::with_capacity(trial.params.len());
            for local in trial.params.iter().filter_map(|param| param.locals[0]) {
                let input = self.local_of(local, trial.at(), w)?;
                inputs.push(input.retyped(self.resolved(local.ty())));
            }
            let bound = called_bounds(contract, inputs, result);
            let holds = self.scoped(bound, |session| session.implied(contract, w));
            let from = Given::new(GivenOf::Law(Defined::Rule(rule)), None, self.model);
            self.assume(holds, from, w);
        }
        Ok(())
    }

    /// That the rule of `trial`, or the part of it beside it, holds at its inputs, where
    /// that turns on nothing that the function gives for them: the rule reads no such
    /// value, and assumes nothing of the calls the body makes. None where it does.
    pub(super) fn trial_apart(
        &mut self,
        asked @ (trial, _): (&Trial<'m>, Option<&SkolemPlan<'m>>),
        w: &mut W,
    ) -> Option<W::Truth> {
        let is_read = trial.result.is_some() || trial.inducting.is_some();
        if is_read || !matches!(trial.gives, Gives::Body(_)) {
            return None;
        }
        let none = LocalBound::Place(Atom::of(AtomOf::Undecided(trial.at())));
        let truth = self.rule_at(asked, none, w);
        Some(self.truth_or_failed(truth, w))
    }

    /// What a body of the type `ty` gives in `case`, with that the inputs take that
    /// case given.
    fn given_in(&mut self, case: &InCase<'m>, ty: TyId, w: &mut W) -> Meaning<'m, W> {
        let ty = self.resolved(ty);
        self.scoped([], |session| {
            session.give_facts(case.facts.iter().cloned(), w);
            match case.gives {
                Some(gives) => {
                    let value = session.meant(gives, w)?;
                    session.fitted_to(value, ty, w)
                }
                None => session.first_holding(ty, false, |_, _| None, w),
            }
        })
    }

    /// That the rule of `trial` holds, or the part of it beside it, with
    /// `result` the function's value read in the goal's own frame, so an input
    /// both read is one value, and each input a value of its own of what its
    /// type asks.
    fn rule_at(
        &mut self,
        (trial, part): (&Trial<'m>, Option<&SkolemPlan<'m>>),
        result: LocalBound<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut head = self.head().clone();
        if let Some(answer) = trial.on_op {
            head.types.extend(self.interface_types(answer, &[]));
            // The definition has to show what the rule on its op says.
            head.mentions = true;
        }
        self.reheaded(head, |session| {
            session.rule_read_at((trial, part), result, w)
        })
    }

    fn rule_read_at(
        &mut self,
        (trial, part): (&Trial<'m>, Option<&SkolemPlan<'m>>),
        result: LocalBound<'m, W>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let at = trial.at();
        let mut bound: BoundLocals<'m, W> = (trial.result.map(|local| (local, result)))
            .into_iter()
            .collect();
        // The rule reads each input as the body does: a rule on an op reads
        // the provider's value as its interface's.
        for param in &trial.params {
            let [Some(in_body), Some(in_rule)] = param.locals else {
                continue;
            };
            let value = self.local_of(in_body, at, w)?;
            let value = value.retyped(self.resolved(in_body.ty()));
            let value = match &param.provided {
                Some(by) => {
                    let to = in_rule.ty();
                    let provided = self.provided_value(value, by, (param.ty, to), w)?;
                    provided.retyped(self.resolved(to))
                }
                None => value,
            };
            bound.push((in_rule, LocalBound::Value(value)));
        }
        self.scoped(bound, |session| match (part, trial.rule) {
            (Some(part), _) => session.skolem_rule_truth(part, w),
            (None, ClaimRule::Contract(contract)) => match skolem_plan(contract) {
                Some(plan) if session.is_by_named() => session.implied_of_one(&plan, w),
                _ => session.implied(contract, w),
            },
            (None, ClaimRule::Body(body)) => session.truth_term(body, w),
        })
    }

    /// The value of a definition with no body at the trial's inputs: a
    /// value of its own, of which each of its rules is given, as a call of
    /// it gives them.
    fn contracted(&mut self, contract: &Unbodied<'m>, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        let mut given = Vec::with_capacity(contract.params.len());
        for local in &contract.params {
            let value = self.local_of(*local, at, w)?;
            given.push(value.retyped(self.resolved(local.ty())));
        }
        let value = self.local_of(contract.answer, at, w)?;
        let value = value.retyped(self.resolved(contract.answer.ty()));
        for (rule, params, answer) in &contract.rules {
            let mut bound: BoundLocals<'m, W> = (params.iter().zip(&given))
                .map(|(local, value)| (*local, LocalBound::Value(value.clone())))
                .collect();
            bound.extend(answer.map(|answer| (answer, LocalBound::Value(value.clone()))));
            let holds = self.scoped(bound, |session| session.implied(*rule, w));
            let callee = ReadBy::Answer(contract.of);
            let from = Given::new(GivenOf::Contract(callee, at), None, self.model);
            self.assume(holds, from, w);
        }
        Ok(value)
    }
}

/// The atom a trial's input is read by: a local of its own, by the input's
/// symbol.
pub(super) fn input_atom(symbol: Sym) -> Atom {
    Atom::of(AtomOf::Local(symbol))
}
