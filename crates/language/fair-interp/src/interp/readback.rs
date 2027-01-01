//! What a model a domain found gives back: the values of what the
//! session read, and what the interpretation over the evaluator computes
//! with them. A readback reads the finished session through a shared
//! borrow, so it gives the domain nothing and cannot change the question.

use std::collections::{BTreeSet, HashSet};

use fair_base::{Cited, CitedText};

use crate::eval::{Evaluator, Locals, Met, Vocabulary};
use crate::moment::Moment;
use fair_names::symbols::{Group as _, RuleId, Sym, ValueId};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, ObligationRef, Promised, kind};
use fair_sema::model::every::{AskedRefinement, AskedRule, Unmachined};
use fair_sema::model::handles::{Kept, Own, Refinement, State, States};
use fair_sema::model::place::{Place, PlaceAt};
use fair_sema::model::start::Start;
use fair_sema::model::value::{ModelNoValue, ModelPartial, ModelValue};
use fair_sema::term::Contract;
use fair_syntax::NodeRef;
use fair_terms::{LocalRef, ReadBy, TermRef};
use fair_types::asks::Ask;
use fair_types::kind::TyId;
use fair_value::{EvalValue, Evaluated, Interim, NoValue, Partial, Value};

use super::atom::{Atom, AtomOf};
use super::case::Gave;
use super::handles::{AskedOf, AtTypes, CallAt, CallCheck, Entity, HeldRule, Unmeant, Why};
use super::machine::PairTaken;
use super::recorded::{Filled, Recorded};
use super::session::{
    Across, Asker, GaveRead, Interpreting, LocalBound, MadeAt, Meant, OverDesign, OverMachine,
    Repr, Session, Settle, SkolemPlan, Standing, Trusted,
};
use super::suits::Condition;
use super::theory::{Theory, World};
use super::trial::{Trial, input_atom};

/// What a call takes, as a message names each, with its value.
pub type Taken<'m> = Vec<(CitedText<Cited>, ModelValue<'m>)>;

/// What evaluation says of values the solver found to break a goal, where it
/// does not show that they do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unconfirmed {
    /// The goal holds with them.
    Holds,
    /// They are not of their types.
    NotOfType,
    /// It does not compute the goal with them.
    Uncomputed,
}

/// A model a domain found, as the session reads it back.
pub trait FoundModel<'m, W: Theory<'m>> {
    /// The value the model gives `value`, as the evaluator's; none where
    /// it gives none.
    fn value(&mut self, value: &W::Value) -> Option<EvalValue>;
    /// Whether the model holds `truth`; none where it gives no truth.
    fn truth(&mut self, truth: &W::Truth) -> Option<bool>;
}

/// The inputs a model gives where the trial of them breaks the rule.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct BreakingInputs<'m> {
    /// Each input the function or the rule reads, or the value that
    /// answers and the input a definition reads, with its value.
    pub given: Box<[(Cited, ModelPartial<'m>)]>,
    /// What the function gives for them.
    pub result: ModelValue<'m>,
}

/// What each call of a thing no body gives is held to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Pin {
    /// One value at every argument.
    Value(EvalValue),
    /// What this equation of the rule, by its place among those that define
    /// something, says it gives.
    Law(RuleId, usize),
    /// This one of the few values that may meet all that is stated of it.
    Tried(usize),
    /// Of one that says whether something holds: this answer wherever its contract
    /// allows it, and the other elsewhere.
    Allowed(bool),
    /// The answer `via met_by` on it states.
    Stated,
}

/// What a question holds the calls of what no body gives to: one value a
/// model gave a call of each, or what the design's rules define it as. A value
/// is one at the types of the call that gave it, as [`Session::gives_at`] says.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct OpenValues(pub(super) Vec<(AtTypes<ReadBy>, Pin)>);

/// Whether functions the design allows are found that give some calls what a model gave them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Allowed<'m> {
    /// They are.
    Found,
    /// None are. With what each thing called gave, where each gave one value alone.
    Unfound(Option<OneEach<'m>>),
}

/// The one value that each thing called gave in a model, and all else that a function which
/// gives it everywhere has to hold with.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OneEach<'m> {
    /// What each gave.
    pub gave: OpenValues,
    /// Each rule that states something of those, or of what one of these reads in turn.
    pub facts: Vec<Declared<'m, kind::Rule>>,
    /// Who asked the goal that produced these values.
    pub asker: Asker,
}

impl OpenValues {
    /// What each thing called gave, none where one of them gave two values.
    fn of_each(gave: &[Gave]) -> Option<OpenValues> {
        let mut each = OpenValues::default();
        for one in gave {
            let pin = Pin::Value(one.value.clone());
            match each.0.iter().find(|(known, _)| *known == one.gives_at) {
                Some((_, known)) if *known != pin => return None,
                Some(_) => {}
                None => each.0.push((one.gives_at, pin)),
            }
        }
        Some(each)
    }

    /// Keeps the value of each thing called whose symbol `keep` keeps.
    pub fn retain(&mut self, mut keep: impl FnMut(Sym) -> bool) {
        self.0.retain(|(by, _)| keep(by.of.symbol()));
    }

    /// How many things called it holds to something.
    #[must_use]
    #[expect(
        clippy::len_without_is_empty,
        reason = "no reader asks whether it is empty"
    )]
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// This with the thing called at the place `nth` held to nothing.
    #[must_use]
    pub fn without(&self, nth: usize) -> OpenValues {
        let mut fewer = self.clone();
        if nth < fewer.0.len() {
            fewer.0.remove(nth);
        }
        fewer
    }

    /// Takes from `more` what it holds each thing called to that this holds to nothing.
    /// Whether there is any.
    pub fn complete(&mut self, more: OpenValues) -> bool {
        let known = self.0.len();
        for (by, pin) in more.0 {
            if !self.0.iter().any(|(one, _)| one.covers(&by)) {
                self.0.push((by, pin));
            }
        }
        self.0.len() > known
    }
}

/// A model read back over one session, by a second session over the
/// evaluator that asks it the same question.
pub struct ReadBack<'r, 'm, W: World<'m>, Over: Standing<'m>> {
    session: &'r Interpreting<'m, W, Over>,
    model: &'r mut dyn FoundModel<'m, W>,
    /// Atoms read during confirmation of the step and the broken goal.
    touched: Vec<Atom>,
    /// Collection-member bindings `(collection_atom, var_sym, value)` from a
    /// falsified `∀` during confirmation of the broken goal.
    witnesses: Vec<(Option<Atom>, Sym, EvalValue)>,
    /// Each call read by its contract that a read evaluated at arguments
    /// the session stated no application at.
    unstated: Vec<Unstated<'m>>,
    /// Each call no body gives that a read evaluated, with what the model
    /// gives it.
    gave: Vec<Gave>,
}

/// The second session a readback asks, over the evaluator domain.
type Second<'r, 'm, W, Over> = Interpreting<'m, EvalWorld<'r, 'm, W>, Over>;

/// The domain of the second session.
type EvalWorld<'r, 'm, W> = Evaluator<'m, ModelVocab<'r, 'm, W>>;

/// The second session with its domain.
type Asking<'r, 'm, W, Over> = (Second<'r, 'm, W, Over>, EvalWorld<'r, 'm, W>);

impl<'r, 'm, W: World<'m>, Over: Standing<'m>> ReadBack<'r, 'm, W, Over> {
    /// The readback of `model` over `session`.
    pub(super) fn over(
        session: &'r Interpreting<'m, W, Over>,
        model: &'r mut dyn FoundModel<'m, W>,
    ) -> ReadBack<'r, 'm, W, Over> {
        ReadBack {
            session,
            model,
            touched: Vec::new(),
            witnesses: Vec::new(),
            unstated: Vec::new(),
            gave: Vec::new(),
        }
    }

    /// Each call read by its contract that the reads so far evaluated at
    /// arguments the session stated no application at, taken.
    pub fn unstated(&mut self) -> Vec<Unstated<'m>> {
        std::mem::take(&mut self.unstated)
    }

    /// What the calls no body gives that the reads so far evaluated are allowed: whether
    /// functions the design allows are found that give them what the model does. Where the
    /// goal is asked without what is stated of those, that is not asked, and they are.
    ///
    /// # Errors
    /// What another function promises of them may rule that out, and the question was not
    /// told whether it can.
    pub fn calls_are_allowed(&self) -> Result<Allowed<'m>, Unmeant<'m>> {
        let but = match self.session.trusted {
            None | Some(Trusted::Shown) => return Ok(Allowed::Found),
            Some(Trusted::Besides(rule)) => Some(rule),
            Some(Trusted::Std | Trusted::Interfaces | Trusted::All | Trusted::Promises) => None,
        };
        self.are_allowed(but, &self.session.unsaid)
    }

    /// The same, by all that is stated of them but the rule `but` and what each of `unsaid`
    /// promises.
    fn are_allowed(
        &self,
        but: Option<RuleId>,
        unsaid: &BTreeSet<Sym>,
    ) -> Result<Allowed<'m>, Unmeant<'m>> {
        let within = self.session.within;
        let is_of_state = |one: &Gave| {
            // An op may give one value before a step and another after it.
            let gave_another = |other: &Gave| {
                (other.gives_at, &other.args) == (one.gives_at, &one.args)
                    && other.value != one.value
            };
            within.laws().reads_state(one.of.of) || self.gave.iter().any(gave_another)
        };
        // A stated answer is what it is asked as, whatever its function promises.
        let answered = self.session.answers_asked();
        let gave = (self.gave.iter()).filter(|one| !answered.contains(&one.of.of.symbol()));
        let (of_state, gave): (Vec<Gave>, Vec<Gave>) = gave.cloned().partition(is_of_state);
        let of_state: Vec<Sym> = of_state.iter().map(|one| one.of.of.symbol()).collect();
        let told = &self.session.told;
        let asker = self.session.asker();
        let are_allowed =
            super::case::are_allowed(within, &gave, &of_state, (but, unsaid, told, asker));
        if are_allowed.map_err(|by| self.session.unmeant(Why::LeftOut(by)))? {
            return Ok(Allowed::Found);
        }
        let is_of_all = but.is_none() && of_state.is_empty();
        let gave = is_of_all.then(|| OpenValues::of_each(&gave)).flatten();
        Ok(Allowed::Unfound(gave.and_then(|gave| {
            let facts = within.facts_of(&gave, unsaid, told, asker)?;
            Some(OneEach { gave, facts, asker })
        })))
    }

    /// Why the values the reads so far evaluated break nothing, where one is what an op
    /// of an interface gives whose promise the goal may not rest on: the promise may
    /// rule the value out.
    #[must_use]
    pub fn held_back(&self) -> Option<Unmeant<'m>> {
        let held = &self.session.held_back;
        let op = self.gave.iter().find_map(|one| match one.of.of {
            ReadBy::Op(op) if held.contains(&op) => Some(op),
            _ => None,
        })?;
        Some(self.session.unmeant(Why::Owed(op)))
    }

    /// Each call no body gives that the reads so far evaluated, as a message
    /// names it, with what the model gives it.
    #[must_use]
    pub fn named_calls(&self) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        let model = self.session.model;
        let mut each: Vec<&Gave> = Vec::new();
        for one in &self.gave {
            // What a call is named does not say at which types it gave its value.
            let is_said = |known: &&Gave| {
                (known.of, &known.args, &known.value) == (one.of, &one.args, &one.value)
            };
            if !each.iter().any(is_said) {
                each.push(one);
            }
        }
        (each.into_iter())
            .map(|one| {
                let of = one.of.map(Sym::from);
                let named = super::case::call_shown(of, &one.args, model.signed());
                (named, ModelValue::new(model, one.value.clone()))
            })
            .collect()
    }

    /// Merges touched atoms and quantifier witnesses recorded by a confirmation run.
    fn record_reads(&mut self, touched: Vec<Atom>, witnesses: Vec<(Option<Atom>, Sym, EvalValue)>) {
        for atom in touched {
            if !self.touched.contains(&atom) {
                self.touched.push(atom);
            }
        }
        for witness in witnesses {
            if !self.witnesses.contains(&witness) {
                self.witnesses.push(witness);
            }
        }
    }

    /// The session over the evaluator that reads the model, where what a
    /// call the step does not make gave has no value until its vocabulary
    /// is told the rules it reads are assumed.
    fn second(&mut self) -> Asking<'_, 'm, W, Over>
    where
        Over: Clone,
    {
        let session = self.session;
        let model: &mut dyn FoundModel<'m, W> = &mut *self.model;
        let unstated = &mut self.unstated;
        session.evaluation(ModelVocab {
            session,
            model,
            unstated,
            gave: &mut self.gave,
            unmade: Unmade::Unread,
            assumed: Vec::new(),
            seeks_one: false,
        })
    }
}

impl<'m, W: World<'m>, Over: Standing<'m> + Clone> ReadBack<'_, 'm, W, Over> {
    /// Whether each value that the domain was given to be of a type is of it in the model.
    /// The domain may know less of a value than its type says, and evaluation reads all
    /// of it. A call the design says nothing of gives what the model gives it.
    ///
    /// # Errors
    /// Why evaluation does not tell.
    pub fn is_of_types(&mut self) -> Result<bool, ModelNoValue<'m>> {
        let session = self.session;
        let mut typed = Vec::new();
        for (value, ty, at) in session.layers().flat_map(|layer| layer.typed.iter()) {
            typed.extend((self.model.value(value)).map(|value| (value, *ty, *at)));
        }
        let (mut eval, mut w) = self.second();
        w.vocabulary().seeks_one = true;
        for (value, ty, at) in typed {
            let value = Meant::known(Interim::from(value), ty);
            let of_type = eval.said_of_type(&value, (ty, at), &mut w);
            if !of_type.map_err(|why| ModelNoValue::new(session.model, why))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Each value the session read, by what it stands for, with the value
    /// the model gives it. A record is shown by the fields read of it.
    /// For a step over a per-instance machine, restricts rows to the stepped
    /// instance and the members the rule reads rather than the whole collection.
    pub fn named(&mut self) -> Vec<(CitedText<Cited>, ModelValue<'m>)> {
        let session = self.session;
        let model = session.model;
        let symbols = model.signed().names().symbols();
        let collection = session
            .plan()
            .and_then(|plan| plan.machine()?.collection().cloned());
        // The second session is asked before the model is, as it borrows the model.
        let shown: Vec<bool> = {
            let (mut eval, _) = self.second();
            (session.layers().flat_map(|layer| layer.atoms.iter()))
                .map(|(_, _, ty)| fielded(&mut eval, *ty))
                .collect()
        };
        let filter_touched = !self.touched.is_empty();
        let witnessed_collections: HashSet<&Atom> = self
            .witnesses
            .iter()
            .filter_map(|(coll, _, _)| coll.as_ref())
            .collect();
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        let mut read_collection: Vec<(&Atom, &W::Value)> = Vec::new();
        let atoms = session.layers().flat_map(|layer| layer.atoms.iter());
        for ((atom, value, ty), fielded) in atoms.zip(shown) {
            if fielded || !seen.insert(atom) {
                continue;
            }
            if filter_touched && !self.touched.contains(atom) {
                continue;
            }
            if collection
                .as_ref()
                .is_some_and(|each| atom.overlaps_place(each))
            {
                read_collection.push((atom, value));
                continue;
            }
            if witnessed_collections.contains(atom) {
                continue;
            }
            if let Some(value) = self.model.value(value) {
                let value = ModelValue::new(model, value).of_type(*ty);
                rows.push((atom.shown(symbols), value));
            }
        }
        // Emit one row per bound member that settled a falsified `∀`.
        let mut seen_witnesses: Vec<(Sym, EvalValue)> = Vec::new();
        for (_, sym, val) in &self.witnesses {
            let entry = (*sym, val.clone());
            if seen_witnesses.contains(&entry) {
                continue;
            }
            seen_witnesses.push(entry);
            rows.push((
                CitedText::new().cite(symbols.path(*sym)),
                ModelValue::new(model, val.clone()),
            ));
        }
        // For a per-instance collection read without a falsified `∀` witness
        // (such as `∃`, `count`, or indexing), show each distinct member once.
        if let Some(each) = &collection {
            let has_each_witness = self
                .witnesses
                .iter()
                .any(|(coll, _, _)| coll.as_ref().is_some_and(|atom| atom.overlaps_place(each)));
            if !has_each_witness
                && let Some((atom, value)) = read_collection
                    .iter()
                    .rev()
                    .find(|(atom, _)| {
                        atom.held_at()
                            .is_some_and(|(_, moment)| !moment.is_before())
                    })
                    .or_else(|| read_collection.last())
                && let Some(val) = self.model.value(value)
            {
                if let Some(items) = val.members() {
                    let mut distinct: Vec<EvalValue> = Vec::new();
                    for item in items {
                        if !distinct.contains(item) {
                            distinct.push(item.clone());
                        }
                    }
                    let base = atom.shown(symbols);
                    for (idx, item) in distinct.into_iter().enumerate() {
                        let label = base.clone().text(&format!("[{idx}]"));
                        rows.push((label, ModelValue::new(model, item)));
                    }
                } else {
                    rows.push((atom.shown(symbols), ModelValue::new(model, val)));
                }
            }
        }
        rows
    }

    /// Whether the deferred state rule `rule` holds before the step under the
    /// model's assigned values alone.
    ///
    /// # Errors
    /// Why the rule does not compute from the model's assigned values.
    pub(super) fn held_rule(&mut self, rule: HeldRule<'m>) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        let truth = eval.held_rule_truth(rule, &mut w);
        eval.truth_read(truth, &w)
            .map_err(|why| ModelNoValue::new(model, why))
    }
}

/// Whether `ty` is a record or an op's variant, shown by its fields read.
fn fielded<'m, W: World<'m>>(eval: &mut Session<'m, EvalWorld<'_, 'm, W>>, ty: TyId) -> bool {
    eval.shape(ty).is_ok_and(|shape| shape.fields().is_some())
}

/// The locals of the goal's frame that are bound to a known value.
struct Known<'f, 'm, W: Theory<'m>>(Vec<&'f (LocalRef<'m>, LocalBound<'m, W>)>);

impl<'m, W: Theory<'m>> Locals<'m> for Known<'_, 'm, W> {
    fn local(&self, local: LocalRef<'m>, _: TyId) -> Option<Partial> {
        let (_, bound) = self.0.iter().rev().find(|(one, _)| *one == local)?;
        match bound {
            LocalBound::Value(meant) => meant.known_part()?.clone().shown().ok(),
            LocalBound::Place(_) | LocalBound::Provided(..) => None,
        }
    }
}

impl<'m, W: World<'m>> ReadBack<'_, 'm, W, OverDesign> {
    /// Whether the rules of `start` hold in the model.
    ///
    /// # Errors
    /// Why it does not compute.
    pub fn holds_at_start(&mut self, start: &Start<'m>) -> Result<bool, ModelNoValue<'m>> {
        let each = HeldRule::at_start(start);
        let Some((asked, given)) = each.split_last() else {
            return Ok(true);
        };
        // A given rule that does not compute stands as the solver reads it.
        let mut given = given.iter();
        if given.any(|one| matches!(self.held_rule(*one), Ok(false))) {
            return Ok(false);
        }
        self.held_rule(*asked)
    }

    /// Whether `rule` holds before any step, as the interpretation reads it.
    ///
    /// # Errors
    /// Why it does not compute.
    pub fn holds(&mut self, rule: Contract<'m>) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        let truth = eval.rule_truth(rule, &mut w);
        eval.truth_read(truth, &w)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Whether `child` implies `parent` in the model.
    ///
    /// # Errors
    /// Why it does not compute.
    pub fn narrows(
        &mut self,
        child: TermRef<'m>,
        parent: TermRef<'m>,
    ) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        let truth = eval.narrows(child, parent, &mut w);
        eval.truth_read(truth, &w)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Whether `target` of a `◇ P` rule is false in the model before any step.
    ///
    /// # Errors
    /// Why it does not compute.
    pub fn breaks_settled_start(
        &mut self,
        rule: Declared<'m, kind::Rule>,
        target: TermRef<'m>,
    ) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        let truth = eval.settled_target_before(rule, target, &mut w);
        eval.truth_read(truth, &w)
            .map(|holds| !holds)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Whether `truth`, one of the session's own, holds in the model, where
    /// the model tells.
    pub fn is_held(&mut self, truth: &W::Truth) -> Option<bool> {
        self.model.truth(truth)
    }

    /// The value the model gives each peeled variable of `plan`, in order,
    /// where it gives each one.
    #[must_use]
    pub fn inputs_of(&mut self, plan: &SkolemPlan<'m>) -> Option<Vec<EvalValue>> {
        let fresh = &self.session.memo.fresh;
        let values: Option<Vec<W::Value>> = (plan.vars.iter())
            .map(|(var, ..)| fresh.get(&Atom::of(AtomOf::Local(var.symbol()))).cloned())
            .collect();
        (values?.iter())
            .map(|value| self.model.value(value))
            .collect()
    }

    /// The value the model gives each input of `of`, as a message names it, where it gives
    /// each one, and one of its type, and whether functions the design allows are found
    /// that give the calls that its type makes what they give there. What `of` promises is
    /// what is asked there, so it is no reason against that.
    ///
    /// # Errors
    /// As [`ReadBack::calls_are_allowed`] says.
    pub fn taken_by(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
    ) -> Result<Option<(Taken<'m>, Allowed<'m>)>, Unmeant<'m>> {
        let gave = std::mem::take(&mut self.gave);
        let taken = self.inputs_of_type(of);
        let mut unsaid = self.session.unsaid.clone();
        unsaid.insert(of.sym());
        let allowed = (taken.as_ref()).map(|_| self.are_allowed(None, &unsaid));
        let allowed = allowed.transpose()?;
        self.gave.extend(gave);
        Ok(taken.zip(allowed))
    }

    /// The value the model gives each input of `of`, as a message names it, where
    /// evaluation shows that the answer `via met_by` on `of` states does not meet there
    /// what `of` promises, or the one condition `alone` of that.
    ///
    /// # Errors
    /// What evaluation says there instead, and the values.
    pub fn answer_breaks_at(
        &mut self,
        of: Declared<'m, kind::CallableDecl>,
        alone: Option<Condition<'m>>,
    ) -> Result<Taken<'m>, (Unconfirmed, Taken<'m>)> {
        let (mut eval, mut w) = self.second();
        let meets = eval.answer_meets(of, alone, &mut w);
        let meets = eval.truth_read(meets, &w);
        let Some((inputs, of_type)) = self.inputs_given(of) else {
            return Err((Unconfirmed::Uncomputed, Taken::new()));
        };
        match meets {
            _ if !of_type => Err((Unconfirmed::NotOfType, inputs)),
            Ok(false) => Ok(inputs),
            Ok(true) => Err((Unconfirmed::Holds, inputs)),
            Err(_) => Err((Unconfirmed::Uncomputed, inputs)),
        }
    }

    /// The value the model gives each input of `of`, where it gives each one, and one of
    /// its type.
    fn inputs_of_type(&mut self, of: Declared<'m, kind::CallableDecl>) -> Option<Taken<'m>> {
        let (inputs, of_type) = self.inputs_given(of)?;
        of_type.then_some(inputs)
    }

    /// The value the model gives each input of `of`, where it gives each one, and whether
    /// evaluation shows each to be of its type.
    fn inputs_given(&mut self, of: Declared<'m, kind::CallableDecl>) -> Option<(Taken<'m>, bool)> {
        let model = self.session.model;
        let takes = self.session.promised_call(of.id())?.takes;
        let at = model.signed().names().symbols().node(of.sym())?;
        let params = super::suits::params_of(model, of.id())?;
        let mut inputs = Vec::with_capacity(params.len());
        for param in &params {
            let value = self.session.memo.fresh.get(&input_atom(*param))?;
            inputs.push(self.model.value(value)?);
        }
        let (mut eval, mut w) = self.second();
        let of_type = inputs.iter().zip(&takes).all(|(value, &ty)| {
            let value = Meant::known(Interim::from(value.clone()), ty);
            matches!(eval.said_of_type(&value, (ty, at), &mut w), Ok(true))
        });
        let symbols = model.signed().names().symbols();
        let named = (params.iter().zip(takes).zip(inputs)).map(|((param, ty), value)| {
            let named = CitedText::new().cite(symbols.path(*param));
            (named, ModelValue::new(model, value).of_type(ty))
        });
        Some((named.collect(), of_type))
    }

    /// The value the model gives the first call the goal made outside a
    /// binder of each thing it read as an application, at each types where a value
    /// is of those, not by a body it opened: one known by its contract alone, or a
    /// call that reaches itself.
    #[must_use]
    pub fn open_values(&mut self) -> OpenValues {
        let mut applied: Vec<(AtTypes<ReadBy>, W::Value)> = Vec::new();
        for call in &self.session.outer.applied {
            if !applied.iter().any(|(by, _)| *by == call.gives_at) {
                applied.push((call.gives_at, call.value.clone()));
            }
        }
        let each = (applied.into_iter())
            .filter_map(|(by, value)| Some((by, Pin::Value(self.model.value(&value)?))))
            .collect();
        OpenValues(each)
    }

    /// Whether a skolemized pure rule holds under the candidate model's values
    /// for its peeled variables, verifying each variable's type refinements
    /// and peeled guards (short-circuiting on any violation) before
    /// evaluating the body.
    ///
    /// # Errors
    /// Why it does not compute.
    pub fn holds_skolem(&mut self, plan: &SkolemPlan<'m>) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        let mut bound = Vec::with_capacity(plan.vars.len());
        for &(var, ty, at) in &plan.vars {
            let resolved = eval.resolved(ty);
            let atom = Atom::of(AtomOf::Local(var.symbol()));
            let value = eval
                .atom(&atom, resolved, at, &mut w)
                .map_err(|why| ModelNoValue::new(model, why.no_value()))?;
            if !eval
                .said_of_type(&value, (resolved, at), &mut w)
                .map_err(|why| ModelNoValue::new(model, why))?
            {
                return Ok(true);
            }
            bound.push((var, LocalBound::Value(value)));
        }
        let holds = eval.scoped(bound, |session| {
            session.choosing(&plan.chosen, &mut w, |session, w| {
                for &guard in &plan.guards {
                    let holds = session.truth_term(guard, w);
                    let holds = session.truth_or_failed(holds, w);
                    match session.truth_read(holds, w) {
                        Ok(true) => {}
                        Ok(false) => return Ok(Ok(true)),
                        Err(why) => return Ok(Err(why)),
                    }
                }
                let body = session.truth_term(plan.body, w);
                let body = session.truth_or_failed(body, w);
                Ok(session.truth_read(body, w))
            })
        });
        let holds = holds.map_err(|why| ModelNoValue::new(model, why.no_value()))?;
        holds.map_err(|why| ModelNoValue::new(model, why))
    }

    /// What the interpretation says of the refinement `owed` asks of its
    /// value, the goal's known locals as bound.
    pub fn meets(&mut self, owed: ObligationRef<'m>) -> Met<'m> {
        let frame = Known(self.session.env.here().collect());
        let (mut eval, mut w) = self.second();
        eval.met_of(owed, &frame, &mut w)
    }

    /// The inputs the model gives, where the trial of them breaks the rule
    /// of `trial`; none where the rule holds of them.
    ///
    /// # Errors
    /// Why the function or the rule does not compute for them.
    pub fn tried(
        &mut self,
        trial: &Trial<'m>,
    ) -> Result<Option<BreakingInputs<'m>>, ModelNoValue<'m>> {
        let session = self.session;
        let model = session.model;
        let mut given = Vec::new();
        for (param, ty) in trial.params() {
            // A parameter neither body reads takes no value.
            let Some(value) = session.memo.fresh.get(&input_atom(param)) else {
                continue;
            };
            let value = self.model.value(value).map(Partial::Whole);
            let value =
                value.ok_or_else(|| ModelNoValue::new(model, NoValue::Undecided(trial.at())))?;
            given.push((param, ModelPartial::new(model, value).of_type(ty)));
        }
        let (mut eval, mut w) = self.second();
        let (truth, result) = eval.trial_outcome(trial, None, &mut w);
        if eval
            .truth_read(truth, &w)
            .map_err(|why| ModelNoValue::new(model, why))?
        {
            return Ok(None);
        }
        let result = Session::<'m, EvalWorld<'_, 'm, W>>::whole_of(result)
            .map_err(|why| ModelNoValue::new(model, why))?;
        let symbols = model.signed().names().symbols();
        let given = given
            .into_iter()
            .map(|(sym, value)| (Cited::from(symbols.path(sym)), value))
            .collect();
        Ok(Some(BreakingInputs {
            given,
            result: ModelValue::new(model, result).of_type(trial.gives_ty()),
        }))
    }
}

impl<'m, 'b, W: World<'m>> ReadBack<'_, 'm, W, OverMachine<'m, 'b>> {
    /// Whether the step of `taken` is taken on its pair: its guard holds
    /// of the values the model gives.
    ///
    /// # Errors
    /// Why the guard does not compute.
    pub fn guarded(&mut self, taken: &PairTaken<'m, 'b, W>) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        let truth = eval.taken(taken.taker, &mut w).holds().clone();
        eval.truth_read(truth, &w)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Whether `state` is one of `set`, with the state the model gives
    /// each const that chooses.
    ///
    /// # Errors
    /// Why the const's value does not compute.
    pub fn in_set(
        &mut self,
        set: Own<'b, States<'m>>,
        state: Own<'b, State<'m>>,
    ) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        let truth = eval.in_set(set, state, &mut w);
        eval.truth_read(truth, &w)
            .map_err(|why| ModelNoValue::new(model, why))
    }
}

/// What evaluation computes of whether a model takes a step, part by part.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Taking<'m> {
    /// Each part holds.
    Taken,
    /// These parts are false under the model, in the step's order.
    Refused(TakingParts<'m>),
    /// No part is false, and these do not compute, in the step's order,
    /// the first for the reason given.
    Uncomputed(TakingParts<'m>, ModelNoValue<'m>),
    /// Each part holds, and these read what a call the step does not make
    /// gave, which a rule the step assumes reads as any value of its type,
    /// in the step's order, the first for the reason given.
    Assumed(TakingParts<'m>, ModelNoValue<'m>),
}

/// One part of a step's taking, as evaluation reads it apart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum TakingPart<'m> {
    /// Its event, with the guard of its transition or case.
    Event,
    /// The rule of a call it makes.
    CallRule(Declared<'m, kind::Rule>),
}

/// Some parts of a step's taking, never none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TakingParts<'m> {
    parts: Vec<TakingPart<'m>>,
}

impl<'m> TakingParts<'m> {
    /// The rule of the call that is the only part; none where the parts
    /// hold the event or several parts.
    #[must_use]
    pub fn sole_call(&self) -> Option<Declared<'m, kind::Rule>> {
        match self.parts.as_slice() {
            [TakingPart::CallRule(rule)] => Some(*rule),
            _ => None,
        }
    }

    /// Whether the parts are more than one.
    #[must_use]
    pub fn several(&self) -> bool {
        self.parts.len() > 1
    }

    /// The parts as a finding names them, one after another.
    #[must_use]
    pub fn said(&self) -> CitedText<Cited> {
        let mut said = CitedText::new();
        for (at, part) in self.parts.iter().enumerate() {
            if at > 0 {
                said = said.text(", ");
            }
            said = match part {
                TakingPart::Event => said.text("the step's event and guard"),
                TakingPart::CallRule(rule) => {
                    said.text("the rule ").cite(rule.path()).text(" of a call")
                }
            };
        }
        said
    }
}

impl<'m, W: World<'m>, H: Clone> ReadBack<'_, 'm, W, Across<'m, H>> {
    /// Whether the model takes the step, by each part: its event and
    /// guard, and each rule of the step's calls where `calls`. It records
    /// what it reads, as every read of a model does. What a call the step
    /// does not make gave is any value of its type in a rule the step
    /// assumes, so it reads there as the model gives it, and nowhere else:
    /// not in the step's guard nor in the arguments it calls with.
    pub fn taken(&mut self, calls: bool) -> Taking<'m> {
        self.taking(calls, false)
    }

    /// Whether the model shows that the step can be taken, by each part as
    /// [`Self::taken`] reads it. One value is enough to show it, so a call the
    /// design says nothing of gives what the model gives it.
    pub fn can_be_taken(&mut self, calls: bool) -> Taking<'m> {
        self.taking(calls, true)
    }

    fn taking(&mut self, calls: bool, seeks_one: bool) -> Taking<'m> {
        let model = self.session.model;
        let (taking, touched, witnesses) = {
            let (mut eval, mut w) = self.second();
            w.vocabulary().seeks_one = seeks_one;
            eval.recording = true;
            let (event, called) = eval.taking_calls(calls, &mut w);
            let taking = evaluate_taking(model, &mut eval, &mut w, event, called);
            (taking, eval.session.touched, eval.session.witnesses)
        };
        self.record_reads(touched, witnesses);
        taking
    }

    /// Whether the model takes the step as `of` records it.
    ///
    /// # Errors
    /// Why that does not compute.
    pub fn is_recorded(&mut self, of: &Recorded<'m>) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (mut eval, mut w) = self.second();
        w.vocabulary().seeks_one = true;
        let truth = eval.is_recorded(of, &mut w);
        eval.truth_read(truth, &w)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// All that a record can say of the step `of` names, in the model.
    pub fn filled(&mut self, of: &Recorded<'m>) -> Filled {
        let (mut eval, mut w) = self.second();
        w.vocabulary().seeks_one = true;
        eval.filled(of, &mut w)
    }

    /// Whether the model takes the step up to the call site `check`: its event,
    /// guard, and every call strictly before `check`, without evaluating `check`
    /// itself.
    pub fn taken_for_call(&mut self, check: &CallCheck<'m>) -> Taking<'m> {
        let model = self.session.model;
        let (taking, touched, witnesses) = {
            let (mut eval, mut w) = self.second();
            eval.recording = true;
            let _ = eval.call_asked(check, &mut w);
            let (event, called) = eval.taking_calls_ready(true, &mut w);
            let taking = evaluate_taking(model, &mut eval, &mut w, event, called);
            (taking, eval.session.touched, eval.session.witnesses)
        };
        self.record_reads(touched, witnesses);
        taking
    }

    /// The first part of what the rules `check` is of ask that the model breaks.
    ///
    /// # Errors
    /// Why some part does not compute, where the model breaks none, with the rules among
    /// those that do not.
    pub fn breaks_call_precondition(
        &mut self,
        check: &CallCheck<'m>,
    ) -> Result<Option<AskedOf>, (Option<TakingParts<'m>>, ModelNoValue<'m>)> {
        let model = self.session.model;
        let mut unread: Vec<TakingPart<'m>> = Vec::new();
        let (result, touched, witnesses) = {
            let (mut eval, mut w) = self.second();
            eval.recording = true;
            let mut result = Ok(None);
            match eval.call_asked(check, &mut w) {
                Ok(asked) => {
                    for one in asked {
                        match eval.truth_read(one.holds, &w) {
                            Ok(true) => {}
                            Ok(false) => {
                                result = Ok(Some(one.of));
                                break;
                            }
                            Err(why) => {
                                let part = one.of.rule().map(|rule| model.handle(rule));
                                let part = part.map(TakingPart::CallRule);
                                unread.extend(part.filter(|part| !unread.contains(part)));
                                result = result.and(Err(why));
                            }
                        }
                    }
                }
                Err(why) => result = Err(why.no_value()),
            }
            (result, eval.session.touched, eval.session.witnesses)
        };
        self.record_reads(touched, witnesses);
        result.map_err(|why| {
            let parts = (!unread.is_empty()).then_some(TakingParts { parts: unread });
            (parts, ModelNoValue::new(model, why))
        })
    }
}

/// Two calls a step makes both of, whose order no `do` list says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Clash<'m> {
    /// Each call, with its arguments where they are known.
    pub calls: [CitedText<Cited>; 2],
    /// What the step leaves there depends on which is made first.
    pub place: Option<PlaceAt<'m>>,
}

impl<'m, W: World<'m>, H: Clone> ReadBack<'_, 'm, W, Across<'m, H>> {
    /// The first two calls that the model's step makes both of, whose order no
    /// `do` list says and changes what the step leaves.
    ///
    /// # Errors
    /// Why it does not compute whether the step makes them.
    pub fn clash(&mut self) -> Result<Option<Clash<'m>>, ModelNoValue<'m>> {
        let model = self.session.model;
        let (result, touched, witnesses) = {
            let (mut eval, mut w) = self.second();
            eval.recording = true;
            let truths = eval.clashes(&mut w);
            let mut found = Ok(None);
            for (nth, truth) in truths.into_iter().enumerate() {
                match eval.truth_read(truth, &w) {
                    Ok(false) => {}
                    Ok(true) => {
                        found = Ok(eval.unordered.get(nth).map(|one| one.said(model)));
                        break;
                    }
                    Err(why) => {
                        found = Err(ModelNoValue::new(model, why));
                        break;
                    }
                }
            }
            (found, eval.session.touched, eval.session.witnesses)
        };
        self.record_reads(touched, witnesses);
        result
    }
}

fn evaluate_taking<'r, 'm, W: World<'m>>(
    model: &'m Modelled,
    eval: &mut Session<'m, EvalWorld<'r, 'm, W>>,
    w: &mut EvalWorld<'r, 'm, W>,
    event: <EvalWorld<'r, 'm, W> as Theory<'m>>::Truth,
    called: Vec<super::step::Called<'m, EvalWorld<'r, 'm, W>>>,
) -> Taking<'m> {
    w.vocabulary().assume();
    eval.give_stays(w);
    let mut parts = vec![(TakingPart::Event, event, None)];
    for stay in eval.stays.clone() {
        parts.push((TakingPart::Event, stay, None));
    }
    for one in called {
        let part = TakingPart::CallRule(model.handle(one.rule));
        let truth = eval.called_truth(one, w);
        parts.push((part, truth, w.vocabulary().assumed().into_iter().next()));
    }
    let mut refused = Vec::new();
    let (mut unread, mut first) = (Vec::new(), None);
    let (mut assumed, mut first_assumed) = (Vec::new(), None);
    for (part, truth, read) in parts {
        match eval.truth_read(truth, w) {
            Ok(true) => {
                if let Some(why) = read {
                    assumed.push(part);
                    first_assumed.get_or_insert_with(|| ModelNoValue::new(model, why));
                }
            }
            Ok(false) => refused.push(part),
            Err(why) => {
                unread.push(part);
                first.get_or_insert_with(|| ModelNoValue::new(model, why));
            }
        }
    }
    match (refused.is_empty(), first, first_assumed) {
        (false, ..) => Taking::Refused(TakingParts { parts: refused }),
        (true, Some(why), _) => Taking::Uncomputed(TakingParts { parts: unread }, why),
        (true, None, Some(why)) => Taking::Assumed(TakingParts { parts: assumed }, why),
        (true, None, None) => Taking::Taken,
    }
}

impl<'m, W: World<'m>> ReadBack<'_, 'm, W, Across<'m, Promised<'m>>> {
    /// Whether the model's call of the definition breaks the rule of its op
    /// the session was opened from.
    ///
    /// # Errors
    /// Why the rule does not compute.
    pub fn breaks_op(&mut self) -> Result<bool, ModelNoValue<'m>> {
        self.breaks(|eval, w| eval.keeps_op(w))
    }
}

impl<'m, W: World<'m>, H: Kept<'m>> ReadBack<'_, 'm, W, Across<'m, H>> {
    /// Whether the model's step breaks the rule the session was opened
    /// from: the step does not keep it.
    ///
    /// # Errors
    /// Why the rule does not compute.
    pub fn breaks_kept(&mut self) -> Result<bool, ModelNoValue<'m>> {
        self.breaks(|eval, w| eval.keeps(w))
    }
}

impl<'m, W: World<'m>> ReadBack<'_, 'm, W, Across<'m, Settle<'m>>> {
    /// Whether the model's settle chain breaks `◇ P`.
    ///
    /// # Errors
    /// Why the rule does not compute.
    pub fn breaks_settled(&mut self) -> Result<bool, ModelNoValue<'m>> {
        self.breaks(|eval, w| eval.keeps_settled(w))
    }
}

impl<'m, W: World<'m>> ReadBack<'_, 'm, W, Across<'m, Refinement<'m>>> {
    /// What the interpretation says of the refinement the session was
    /// opened from, of its place as the model's step leaves it.
    pub fn still_meets(&mut self) -> Met<'m> {
        let asked = &self.session.over.of;
        let step = asked.step();
        let (place, ask) = (asked.place().clone(), asked.ask().clone());
        let ty = step.machine().place_ty(&place);
        self.left_meets((&place, ty), &ask, step.at())
    }
}

impl<'m, W: World<'m>, S: Unmachined<'m>> ReadBack<'_, 'm, W, Across<'m, AskedRefinement<'m, S>>> {
    /// What the interpretation says of the refinement the session was
    /// opened from, of its place as the model's step leaves it.
    pub fn still_meets(&mut self) -> Met<'m> {
        let asked = &self.session.over.of;
        let (written, at) = (asked.written(), asked.step().at());
        let (place, ask, ty) = (written.place().clone(), written.ask().clone(), written.ty());
        self.left_meets((&place, Some(ty)), &ask, at)
    }
}

impl<'m, W: World<'m>, S: Unmachined<'m>> ReadBack<'_, 'm, W, Across<'m, AskedRule<'m, S>>> {
    /// Whether the model's step breaks the rule the session was opened from.
    ///
    /// # Errors
    /// Why the rule does not compute.
    pub fn breaks_rule(&mut self) -> Result<bool, ModelNoValue<'m>> {
        self.breaks(|eval, w| eval.keeps_rule(w))
    }
}

impl<'m, W: World<'m>, Over: Standing<'m> + Clone> ReadBack<'_, 'm, W, Over> {
    /// Whether what `keeps` says of the model's step is false.
    fn breaks(
        &mut self,
        keeps: impl for<'s> FnOnce(
            &mut Interpreting<'m, EvalWorld<'s, 'm, W>, Over>,
            &mut EvalWorld<'s, 'm, W>,
        ) -> <EvalWorld<'s, 'm, W> as Theory<'m>>::Truth,
    ) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let (result, touched, witnesses) = {
            let (mut eval, mut w) = self.second();
            eval.recording = true;
            let truth = keeps(&mut eval, &mut w);
            let result = eval
                .truth_read(truth, &w)
                .map(|kept| !kept)
                .map_err(|why| ModelNoValue::new(model, why));
            (result, eval.session.touched, eval.session.witnesses)
        };
        self.record_reads(touched, witnesses);
        result
    }
}

impl<'m, W: World<'m>, H: Clone> ReadBack<'_, 'm, W, Across<'m, H>> {
    /// What the interpretation says of `ask`, of the part of `place`, of
    /// the type `ty`, as the model's step leaves it.
    fn left_meets(
        &mut self,
        (place, ty): (&Place, Option<TyId>),
        ask: &Ask,
        at: NodeRef,
    ) -> Met<'m> {
        let model = self.session.model;
        let Some(ty) = ty else {
            return Met::NotComputed(ModelNoValue::new(model, NoValue::Undecided(at)));
        };
        let (met, touched, witnesses) = {
            let (mut eval, mut w) = self.second();
            eval.recording = true;
            let held = Atom::held(place, Moment::After);
            let parts = (eval.atom(&held, ty, at, &mut w))
                .and_then(|value| eval.asked_parts(value, ty, ask, at, &mut w));
            let met = eval.met_from(parts, &w);
            (met, eval.session.touched, eval.session.witnesses)
        };
        self.record_reads(touched, witnesses);
        met
    }
}

/// What the solver session read, at the values the model gives it: the
/// vocabulary of the second session over the evaluator domain.
pub(super) struct ModelVocab<'r, 'm, W: World<'m>> {
    session: &'r Session<'m, W>,
    model: &'r mut dyn FoundModel<'m, W>,
    /// Each call read by its contract that evaluation read and the session
    /// stated at no arguments of these values.
    unstated: &'r mut Vec<Unstated<'m>>,
    /// Each call no body gives that evaluation read, with its value.
    gave: &'r mut Vec<Gave>,
    unmade: Unmade,
    /// Each read of what a call the step does not make gave that read as
    /// the model gives it, by why it has no value of a call made.
    assumed: Vec<NoValue>,
    /// Whether one value is enough, so a call the design says nothing of gives
    /// what the model gives it.
    seeks_one: bool,
}

/// A call read by its contract alone, at argument values the session
/// stated no application at, so the model gives it no value there.
#[derive(Clone, Debug)]
pub struct Unstated<'m> {
    pub(super) at: CallAt<'m>,
    pub(super) args: Vec<EvalValue>,
}

/// How a read of what a call the step does not make gave reads.
#[derive(Clone, Copy, Debug)]
enum Unmade {
    /// As the model gives the session's read of it, since in a rule the
    /// step assumes it is any value of its type.
    Assumed,
    /// As no value: a rule over the step that rests on it is undecided.
    Unread,
}

impl<'m, W: World<'m>> Vocabulary<'m> for ModelVocab<'_, 'm, W> {
    fn fresh(&mut self, of: &Entity<'m>) -> Evaluated {
        self.atom_value(of.atom()).ok_or_else(|| of.unread())
    }

    fn stated(&mut self, at: CallAt<'m>, args: &[EvalValue]) -> Evaluated {
        let Some(of) = at.read_by() else {
            return Err(at.unstated());
        };
        let laws = self.session.within.laws();
        let by_contract = laws.read_by_contract(self.session.model, of);
        if !self.seeks_one && !by_contract && !self.session.leaves_some() {
            return Err(at.unstated());
        }
        let applied = self.session.layers().flat_map(|layer| layer.applied.iter());
        let want_calling = at.calling_of();
        let mut calls = applied.filter(|call| {
            call.gives_at.of == of
                && call.at == at.node()
                && call.args.len() == args.len()
                && call.calling_of.types() == want_calling.types()
                && (!matches!(want_calling, super::handles::CallingOf::ReadsAt(..))
                    || call.calling_of == want_calling)
        });
        let call = calls.find(|call| {
            (call.args.iter().zip(args))
                .all(|(arg_of, arg)| self.is_value(arg_of, arg) == Some(true))
        });
        let Some(call) = call else {
            let known = (self.unstated.iter()).any(|one| {
                one.at.node() == at.node()
                    && one.at.calling_of() == at.calling_of()
                    && one.args == args
            });
            if !known {
                self.unstated.push(Unstated {
                    at,
                    args: args.to_vec(),
                });
            }
            return Err(at.unstated());
        };
        let value = self.model.value(&call.value);
        let value = value.ok_or_else(|| at.unstated())?;
        let types = want_calling.types();
        let gave = Gave {
            of: AtTypes { of, types },
            args: args.to_vec(),
            value: value.clone(),
            gives_at: call.gives_at,
        };
        if !self.gave.contains(&gave) {
            self.gave.push(gave);
        }
        Ok(value)
    }

    fn made(&mut self, at: CallAt<'m>, args: &[EvalValue]) -> Result<bool, NoValue> {
        Ok(self.call_made(at, args)?.is_some())
    }

    fn gave(&mut self, at: CallAt<'m>, args: &[EvalValue]) -> Evaluated {
        if at.is_unmade() {
            return self.unmade_gave(at, args);
        }
        let Some(made) = self.call_made(at, args)? else {
            return self.unmade_gave(at, args);
        };
        let value = self.atom_value(&made.site.result());
        value.ok_or(NoValue::Undecided(at.node()))
    }
}

impl<'r, 'm, W: World<'m>> ModelVocab<'r, 'm, W> {
    /// What the call `at` gave at `args`, where the step does not make it:
    /// in a rule the step assumes, which reads it as any value of its type,
    /// the value the model gives the session's read at the same site, the
    /// one at those arguments where there is one; else none.
    fn unmade_gave(&mut self, at: CallAt<'m>, args: &[EvalValue]) -> Evaluated {
        if let Unmade::Unread = self.unmade {
            return Err(at.unmade());
        }
        let session = self.session;
        let reads: Vec<&GaveRead<'m, W>> = (session.layers())
            .flat_map(|layer| layer.gaves.iter())
            .filter(|one| one.at == at.node())
            .collect();
        let at_args = reads.iter().find(|one| {
            one.args.len() == args.len()
                && (one.args.iter().zip(args)).all(|(of, arg)| self.is_value(of, arg) == Some(true))
        });
        let read = at_args.or_else(|| reads.first());
        let value = read.and_then(|one| self.meant(&one.value));
        let value = value.ok_or_else(|| at.unmade())?;
        self.assumed.push(at.unmade());
        Ok(value)
    }

    /// From now on, the rules it reads are ones the step assumes.
    pub(super) const fn assume(&mut self) {
        self.unmade = Unmade::Assumed;
    }

    /// Each read of what a call the step does not make gave that was read
    /// as the model gives it since this was last asked.
    pub(super) fn assumed(&mut self) -> Vec<NoValue> {
        std::mem::take(&mut self.assumed)
    }

    /// The value the model gives what `meant` is.
    fn meant(&mut self, meant: &Meant<'m, W>) -> Option<EvalValue> {
        match &meant.held {
            Repr::Known(value) => value.clone().into_whole().and_then(Value::leave).ok(),
            Repr::Value(value)
            | Repr::Made(value, _)
            | Repr::Listed(value, _)
            | Repr::Placed(value, _) => self.model.value(value),
            Repr::Truth(truth) => self.model.truth(truth).map(EvalValue::Truth),
        }
    }

    /// The value the model gives the atom `atom`, where the session read
    /// it: for a store's file, dir or log, the record its value line
    /// declares where the session evaluated it.
    fn atom_value(&mut self, atom: &Atom) -> Option<EvalValue> {
        if let Some(of) = atom
            .held_at()
            .and_then(|(root, _)| self.session.model.store_of(root))
            && let Some(line) = self.declared(of.id().symbol())
        {
            let mut cur = &line;
            let mut found = true;
            for &field in &atom.fields {
                if let Some(next) = cur.field(field) {
                    cur = next;
                } else {
                    found = false;
                    break;
                }
            }
            if found {
                return Some(cur.clone());
            }
        }
        let value = self.session.memo.fresh.get(atom)?;
        self.model.value(value)
    }

    /// The record the declared value `of` declares, where the goal read it
    /// or its declared line evaluates directly.
    fn declared(&mut self, of: Sym) -> Option<EvalValue> {
        let value_id = ValueId::of(of)?;
        if let Some(meant) = self.session.memo.declared.get(&value_id) {
            return self.meant(meant);
        }
        let body = self
            .session
            .model
            .bodies()
            .open(fair_sema::form::Valued::Line(value_id))
            .ok()??;
        crate::eval::Eval::over(self.session.within)
            .value(body.root())
            .ok()
            .map(ModelValue::into_raw)
    }

    /// Whether `meant` is `arg` under the model: for a store's file, dir
    /// or log, its declared record where the session evaluated it. None
    /// where the model gives the term no value.
    fn is_value(&mut self, meant: &Meant<'m, W>, arg: &EvalValue) -> Option<bool> {
        if let Repr::Value(value)
        | Repr::Made(value, _)
        | Repr::Listed(value, _)
        | Repr::Placed(value, _) = &meant.held
        {
            let model = self.session.model;
            let atoms = self.session.layers().flat_map(|layer| layer.atoms.iter());
            let stored = atoms
                .filter(|(atom, one, _)| one == value && atom.fields.is_empty())
                .find_map(|(atom, ..)| model.store_of(atom.held_at()?.0));
            if let Some(of) = stored
                && let Some(line) = self.declared(of.id().symbol())
            {
                return Some(line == *arg);
            }
        }
        Some(self.meant(meant)? == *arg)
    }

    /// The call the step makes at `at` with `args` under the model, or
    /// with any where none are written, none where it makes none. Which
    /// made call has these arguments only the model answers, so the call is
    /// matched by the values it gives.
    fn call_made(
        &mut self,
        at: CallAt<'m>,
        args: &[EvalValue],
    ) -> Result<Option<&'r MadeAt<'m, W>>, NoValue> {
        let session = self.session;
        let callee = AtTypes {
            of: at.callee().ok_or_else(|| at.unrun())?,
            types: at.calling_of().types(),
        };
        let mut unknown = false;
        let made = session.layers().flat_map(|layer| layer.made.iter());
        for one in made.filter(|one| one.may_give(callee)) {
            if let Some(taken) = &one.taken {
                match self.model.truth(taken) {
                    Some(true) => {}
                    Some(false) => continue,
                    None => {
                        unknown = true;
                        continue;
                    }
                }
            }
            let mut is = Vec::new();
            for (given, meaning) in args.iter().zip(&one.args) {
                is.push(meaning.as_ref().ok().and_then(|m| self.is_value(m, given)));
            }
            if is.contains(&Some(false)) {
                continue;
            }
            if is.contains(&None) {
                unknown = true;
            } else {
                return Ok(Some(one));
            }
        }
        if unknown {
            return Err(NoValue::Undecided(at.node()));
        }
        Ok(None)
    }
}

impl<'m, W: World<'m>, Over: Standing<'m> + Clone> Interpreting<'m, W, Over> {
    /// The session over the evaluator that reads `found`, standing here.
    pub(super) fn evaluation<'r>(
        &'r self,
        found: ModelVocab<'r, 'm, W>,
    ) -> Asking<'r, 'm, W, Over> {
        (self.opened_alike(), Evaluator::new(found))
    }
}
