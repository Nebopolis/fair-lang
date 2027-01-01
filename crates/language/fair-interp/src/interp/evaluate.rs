//! The answers of a session over the evaluator domain, which [`Eval`] and
//! a readback read: each meaning read as a value, a truth or a [`Met`],
//! once.
//!
//! [`Eval`]: crate::eval::Eval

use fair_base::Name;
use fair_syntax::NodeRef;

use crate::env::Binds;
use crate::eval::{
    Evaluator, Locals, Met, ModelBreak, ModelBreaks, ModelUndecided, ReckonedTruth, UnreadFact,
    Vocabulary,
};
use crate::moment::Moment;
use fair_names::symbols::{RecordId, Sym};
use fair_sema::form::AttrSite;
use fair_sema::model::declared::ObligationRef;
use fair_sema::model::value::{ModelNoValue, ModelPartial, ModelValue};
use fair_sema::term::Contract;
use fair_terms::{Binder, Binding, Form, Logic, Operation, TermRef, Terms};
use fair_types::asks::RefineId;
use fair_types::kind::TyId;
use fair_value::{CheckerFault, EvalValue, Evaluated, Interim, NoValue, Partial, ValueOf};

use super::binders::Against;
use super::handles::{AtTypes, Why};
use super::session::{LocalBound, Meaning, Meant, NO_TRUTH, Opens, Repr, Session, Truthful};

use super::parts::AskedParts;

type Trail = Box<[(Name, EvalValue)]>;

#[derive(Default)]
struct BreakState {
    breaks: Vec<Trail>,
    undecided: Vec<(NoValue, Trail)>,
    error: Option<(NoValue, Trail)>,
}

impl BreakState {
    fn record(&mut self, why: NoValue, trail: &[(Name, EvalValue)]) {
        match why {
            NoValue::Error(_) => {
                self.error.get_or_insert_with(|| (why, trail.into()));
            }
            _ => self.undecided.push((why, trail.into())),
        }
    }

    fn finish(self, model: &fair_sema::model::Modelled) -> ModelBreaks<'_> {
        let bind = |items: Box<[(Name, EvalValue)]>| {
            items
                .into_iter()
                .map(|(n, v)| (n, ModelValue::new(model, v)))
                .collect()
        };
        let undecided: Box<[ModelUndecided<'_>]> = self
            .undecided
            .into_iter()
            .map(|(why, b)| ModelUndecided {
                why: ModelNoValue::new(model, why),
                bindings: bind(b),
            })
            .collect();
        if !self.breaks.is_empty() {
            return ModelBreaks::Breaks {
                breaks: self
                    .breaks
                    .into_iter()
                    .map(|b| ModelBreak { bindings: bind(b) })
                    .collect(),
                undecided,
            };
        }
        if !undecided.is_empty() {
            return ModelBreaks::Undecided(undecided);
        }
        match self.error {
            Some((why, b)) => ModelBreaks::Undecided(Box::from([ModelUndecided {
                why: ModelNoValue::new(model, why),
                bindings: bind(b),
            }])),
            None => ModelBreaks::Holds,
        }
    }
}

fn push_bound<'m, V: Vocabulary<'m>>(
    trail: &mut Vec<(Name, EvalValue)>,
    bound: &[(fair_terms::LocalRef<'m>, LocalBound<'m, Evaluator<'m, V>>)],
    nodes_only: bool,
) {
    for (local, lb) in bound {
        if let LocalBound::Value(meant) = lb
            && let Some(val) = meant.whole()
            && let Ok(eval) = val.clone().leave()
            && (!nodes_only || matches!(eval, EvalValue::Node(_)))
        {
            trail.push((local.name().clone(), eval));
        }
    }
}

impl<'m, V: Vocabulary<'m>> Session<'m, Evaluator<'m, V>> {
    /// What `with` gives in a goal frame that binds, as known values, each
    /// local of `body` that `locals` gives, with the goal cleared after.
    pub(super) fn in_goal<T>(
        &mut self,
        body: &'m Terms,
        locals: &dyn Locals<'m>,
        w: &mut Evaluator<'m, V>,
        with: impl FnOnce(&mut Self, &mut Evaluator<'m, V>) -> T,
    ) -> T {
        let goal = self
            .head()
            .over(Opens::Goal, (Moment::Before, Some(Moment::After)));
        let bound = body
            .locals()
            .filter_map(|local| {
                let ty = local.ty();
                let given = locals.local(local, ty)?;
                let mut meant = Meant::known(Interim::from(given), ty);
                if let Some(sym) = locals.local_declared(local) {
                    meant = meant.declared_as(sym);
                }
                Some((local, LocalBound::Value(meant)))
            })
            .collect();
        let out = self.framed(goal, bound, |session| with(session, w));
        self.clear_goal();
        out
    }

    /// The value `meaning` is, made whole: a template with a hole, or a
    /// part with no value, has none.
    ///
    /// # Errors
    /// Why it has no value.
    pub(super) fn whole_of(meaning: Meaning<'m, Evaluator<'m, V>>) -> Evaluated {
        match meaning.map_err(Why::no_value)?.held {
            Repr::Known(value) => value.into_whole()?.leave(),
            Repr::Value(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => Err(NoValue::Fault(CheckerFault::UnexpectedForm)),
        }
    }

    /// The truth `meaning` is.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(super) fn truth_of(meaning: Meaning<'m, Evaluator<'m, V>>) -> Result<bool, NoValue> {
        match meaning.map_err(Why::no_value)?.held {
            Repr::Value(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => Err(NoValue::Fault(CheckerFault::UnexpectedForm)),
            Repr::Known(Interim::Whole(ValueOf::Truth(holds))) => Ok(holds),
            Repr::Known(_) => Err(NoValue::Fault(NO_TRUTH)),
        }
    }

    /// The truth the evaluator gave, `truth`, as a reader meets it: read
    /// as every answer is, so a truth the evaluator gives no reason for is
    /// one evaluation does not read.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(super) fn truth_read(
        &self,
        truth: ReckonedTruth,
        w: &Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        let ty = (self.model.signed().types().truth_ty())
            .ok_or(NoValue::Fault(CheckerFault::UnboundEnv))?;
        Self::truth_of(Meant::answer_truth(truth, ty, w))
    }

    /// The truth read of a term, or the reason it has none.
    pub(super) fn said_truth(
        &mut self,
        truth: Truthful<'m, Evaluator<'m, V>>,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        let truth = self.truth_or_failed(truth, w);
        self.truth_read(truth, w)
    }

    /// Whether `value` is of `ty`, as all that `ty` says of it computes.
    ///
    /// # Errors
    /// Why that has no truth.
    pub(super) fn said_of_type(
        &mut self,
        value: &Meant<'m, Evaluator<'m, V>>,
        (ty, at): (TyId, NodeRef),
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        let of_type = self.of_type(value, ty, at, w);
        let of_type = of_type.and_then(|of_type| of_type.into_truth(w));
        self.said_truth(of_type, w)
    }

    /// The truth `truth` of the type `ty`, as a meaning.
    fn truthful(
        truth: Truthful<'m, Evaluator<'m, V>>,
        ty: TyId,
        w: &Evaluator<'m, V>,
    ) -> Meaning<'m, Evaluator<'m, V>> {
        Meant::answer_truth(truth?, ty, w)
    }

    /// What `term` computes to, with each local it reads as `locals` binds it.
    ///
    /// # Errors
    /// Why it has no value.
    pub(crate) fn evaluated(
        &mut self,
        term: TermRef<'m>,
        locals: &dyn Locals<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Evaluated {
        self.in_goal(term.body(), locals, w, |session, w| {
            Self::whole_of(session.meant(term, w))
        })
    }

    /// Whether the rule `rule` holds: its condition implies what it states.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(crate) fn holds_rule(
        &mut self,
        rule: Contract<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        let then = rule.then();
        let ty = then.ty();
        self.in_goal(then.body(), &(), w, |session, w| {
            Self::truth_of(Self::truthful(session.implied(rule, w), ty, w))
        })
    }

    /// Whether `body` holds where `filter` does, vacuously where `filter`
    /// is false.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(crate) fn holds_with(
        &mut self,
        filter: Option<TermRef<'m>>,
        body: TermRef<'m>,
        locals: &dyn Locals<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        self.in_goal(body.body(), locals, w, |session, w| {
            let holds = session.implies(filter, body, w);
            Self::truth_of(Self::truthful(holds, body.ty(), w))
        })
    }

    /// Evaluates `body` under `filter` and `locals`, collecting every breaking
    /// assignment prefixed by `initial`.
    pub(crate) fn breaks_with(
        &mut self,
        filter: Option<TermRef<'m>>,
        body: TermRef<'m>,
        locals: &dyn Locals<'m>,
        mut initial: Vec<(Name, EvalValue)>,
        w: &mut Evaluator<'m, V>,
    ) -> ModelBreaks<'m> {
        let model = self.model;
        let state = self.in_goal(body.body(), locals, w, |session, w| {
            let mut out = BreakState::default();
            session.collect_under(filter, body, &mut initial, &mut out, w);
            out
        });
        state.finish(model)
    }

    fn collect_under(
        &mut self,
        filter: Option<TermRef<'m>>,
        body: TermRef<'m>,
        trail: &mut Vec<(Name, EvalValue)>,
        out: &mut BreakState,
        w: &mut Evaluator<'m, V>,
    ) {
        if let Some(cond) = filter {
            match self.eval_truth(cond, w) {
                Ok(false) => return,
                Ok(true) => {}
                Err(why) => return out.record(why, trail),
            }
        }
        self.collect_breaks(body, trail, out, w);
    }

    fn truth_from(meant: Meaning<'m, Evaluator<'m, V>>, at: NodeRef) -> Result<bool, NoValue> {
        match meant
            .map_err(Why::no_value)?
            .known_truth()
            .map_err(Why::no_value)?
        {
            Some(holds) => Ok(holds),
            None => Err(NoValue::Undecided(at)),
        }
    }

    fn eval_truth(&mut self, term: TermRef<'m>, w: &mut Evaluator<'m, V>) -> Result<bool, NoValue> {
        let meant = self.meant(term, w);
        Self::truth_from(meant, term.at())
    }

    /// Peels top-level `∀`, `∧`, `⇒`, and `match` forms to collect every
    /// breaking assignment of `term`.
    fn collect_breaks(
        &mut self,
        term: TermRef<'m>,
        trail: &mut Vec<(Name, EvalValue)>,
        out: &mut BreakState,
        w: &mut Evaluator<'m, V>,
    ) {
        match term.form() {
            Form::Binder(
                binder @ Binder::Value {
                    quant: Binding::Every,
                    filter,
                    body,
                    ..
                },
            ) => match self.listed_frames(term, &binder, w) {
                Ok(Some(frames)) => {
                    for (_, bound) in frames {
                        let mark = trail.len();
                        push_bound(trail, &bound, false);
                        self.scoped(bound, |s| s.collect_under(filter, body, trail, out, w));
                        trail.truncate(mark);
                    }
                    return;
                }
                Ok(None) => {}
                Err(why) => return out.record(why.no_value(), trail),
            },
            Form::Op(Operation::Logic(Logic::And, [left, right])) => {
                self.collect_breaks(left, trail, out, w);
                return self.collect_breaks(right, trail, out, w);
            }
            Form::Op(Operation::Logic(Logic::Implies, [premise, then])) => {
                return match self.eval_truth(premise, w) {
                    Ok(false) => {}
                    Ok(true) => self.collect_breaks(then, trail, out, w),
                    Err(why) => out.record(why, trail),
                };
            }
            Form::Match(subjects, arms) => {
                let evaluated: Result<Vec<_>, _> = subjects
                    .iter()
                    .map(|&s| Ok((s, self.meant(s, w).map_err(Why::no_value)?)))
                    .collect();
                let evaluated = match evaluated {
                    Ok(v) => v,
                    Err(why) => return out.record(why, trail),
                };
                for arm in &arms {
                    match self.match_break_arm(&evaluated, arm, trail, out, w) {
                        Ok(true) => return,
                        Ok(false) => {}
                        Err(why) => return out.record(why, trail),
                    }
                }
                return;
            }
            _ => {}
        }
        match self.eval_truth(term, w) {
            Ok(true) => {}
            Ok(false) => out.breaks.push(trail.clone().into_boxed_slice()),
            Err(why) => out.record(why, trail),
        }
    }

    fn match_break_arm(
        &mut self,
        evaluated: &[(TermRef<'m>, Meant<'m, Evaluator<'m, V>>)],
        arm: &fair_terms::Arm<fair_terms::Viewed<'m>>,
        trail: &mut Vec<(Name, EvalValue)>,
        out: &mut BreakState,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        self.scoped([], |s| {
            let mut pat_binds = Binds::none();
            for ((subject, value), pat) in evaluated.iter().zip(&arm.pats) {
                let takes = s.takes(
                    Against::of(*subject),
                    value.clone(),
                    *pat,
                    &mut pat_binds,
                    w,
                );
                if !Self::truth_from(takes, subject.at())? {
                    return Ok(false);
                }
            }
            let bound = pat_binds.into_binds();
            let mark = trail.len();
            push_bound(trail, &bound, true);
            s.env.bind_top(bound);
            if let Some(when) = arm.when {
                match s.eval_truth(when, w) {
                    Ok(true) => {}
                    res => {
                        trail.truncate(mark);
                        return res.map(|_| false);
                    }
                }
            }
            s.collect_breaks(arm.value, trail, out, w);
            trail.truncate(mark);
            Ok(true)
        })
    }

    /// Whether the refinement `meets` asks holds of its value, with the
    /// obligation's facts given first: vacuous where the domain kept a
    /// fact's place, else the first part it fails of, which is unreached
    /// where a fact has no truth, else the first reason a part did not
    /// compute, else that it holds.
    pub(crate) fn met_of(
        &mut self,
        asked: ObligationRef<'m>,
        locals: &dyn Locals<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Met<'m> {
        let owed = asked.owed();
        // A place an earlier answer kept is no fact of this goal.
        let _ = w.vacuous();
        let _ = w.unread_fact();
        if let Some(why) = owed.value.body().error() {
            return Met::NotComputed(ModelNoValue::new(self.model, NoValue::Error(why.clone())));
        }
        let parts = self.reheaded(self.head().at_types(asked.types()), |session| {
            session.in_goal(owed.value.body(), locals, w, |session, w| {
                session.met_parts(owed, w)
            })
        });
        if let Some(place) = w.vacuous() {
            return Met::Vacuous(place);
        }
        match (self.met_from(parts, w), w.unread_fact()) {
            (Met::Fails(_), Some(UnreadFact(why))) => {
                let why = why.unwrap_or(NoValue::Undecided(owed.value.at()));
                Met::Unreached(ModelNoValue::new(self.model, why))
            }
            (met, _) => met,
        }
    }

    /// A refinement goal's answer from its parts, each with its truth: the
    /// first part it fails of, else the first reason a part has no truth,
    /// else that it holds.
    pub(super) fn met_from(
        &self,
        parts: Result<AskedParts<'m, Evaluator<'m, V>>, Why>,
        w: &Evaluator<'m, V>,
    ) -> Met<'m> {
        let model = self.model;
        let parts = match parts {
            Ok(parts) => parts,
            Err(why) => return Met::NotComputed(ModelNoValue::new(model, why.no_value())),
        };
        let mut unknown = None;
        for (part, truth) in parts {
            match self.truth_read(truth, w) {
                Ok(true) => {}
                Ok(false) => {
                    return Self::shown(part).map_or_else(
                        |why| Met::NotComputed(ModelNoValue::new(model, why)),
                        |part| Met::Fails(ModelPartial::new(model, part)),
                    );
                }
                Err(why) => {
                    unknown.get_or_insert(why);
                }
            }
        }
        unknown.map_or(Met::Holds, |why| {
            Met::NotComputed(ModelNoValue::new(model, why))
        })
    }

    /// The part `part` as a [`Partial`].
    fn shown(part: Meant<'m, Evaluator<'m, V>>) -> Result<Partial, NoValue> {
        match part.held {
            Repr::Known(value) => value.shown(),
            Repr::Value(_)
            | Repr::Made(..)
            | Repr::Listed(..)
            | Repr::Placed(..)
            | Repr::Truth(_) => Err(NoValue::Fault(CheckerFault::UnexpectedForm)),
        }
    }

    /// Whether the refinement `refine` holds of the known `value`.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(crate) fn refines(
        &mut self,
        refine: RefineId,
        value: EvalValue,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        let model = self.model;
        let condition = match model.bodies().open(refine) {
            Ok(Some(condition)) => condition,
            Ok(None) => {
                let stated_by = model.signed().shapes().refine_owner(refine);
                return Err(NoValue::Model(stated_by));
            }
            Err(why) => return Err(Why::Error(why.clone()).no_value()),
        };
        let ty = condition
            .itself()
            .map_or_else(|| condition.root().ty(), fair_terms::LocalRef::ty);
        let known = Meant::known(Interim::from(value), ty);
        let truth_ty = condition.root().ty();
        let holds = self.refinement(refine, known, w);
        let read = Self::truth_of(Self::truthful(holds, truth_ty, w));
        self.clear_goal();
        read
    }

    /// Each value a `send` of the step sends, of its type as written, with the
    /// call: none for one whose value, or whether the step makes it, is not
    /// known.
    pub(super) fn sent(&self) -> Vec<(NodeRef, Option<(TyId, EvalValue)>)> {
        let made = self.layers().flat_map(|layer| layer.made.iter());
        let sends = made.filter(|made| self.model.vocab().is_send(made.callee));
        let sends = sends.filter(|made| made.taken != Some(Ok(false)));
        let sent = sends.map(|made| {
            let is_made = made.taken.as_ref().is_none_or(Result::is_ok);
            let value = made.args.first().filter(|_| is_made);
            let value = value.and_then(|value| Self::whole_of(value.clone()).ok());
            (made.site.at, made.types.first().copied().zip(value))
        });
        sent.collect()
    }

    /// Whether `value`, read at `at`, each part of which is a value of its
    /// type, is one of `ty`: each thing the type says of it whole holds.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(crate) fn is_of(
        &mut self,
        (value, at): (EvalValue, NodeRef),
        ty: TyId,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        let known = Meant::known(Interim::from(value), self.resolved(ty));
        let mut holds = Ok(true);
        for says in self.says_whole(ty) {
            let one = self.says_of(&known, ty, &says, at, w);
            holds = (one.map_err(Why::no_value)).and_then(|one| self.truth_read(one, w));
            if holds != Ok(true) {
                break;
            }
        }
        self.clear_goal();
        holds
    }

    /// Whether `value`, read at `at`, is one of `ty`: each thing the type says of it and
    /// of each part of it holds.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(crate) fn tests(
        &mut self,
        (value, at): (EvalValue, NodeRef),
        ty: TyId,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        let known = Meant::known(Interim::from(value), self.resolved(ty));
        let holds = Self::truth_of(self.says_all(&known, ty, at, w));
        self.clear_goal();
        holds
    }

    /// Each value declared of the record `of`, as far as it computes.
    pub(crate) fn declared_values(
        &mut self,
        of: RecordId,
        w: &mut Evaluator<'m, V>,
    ) -> Vec<(Sym, Result<Partial, NoValue>)> {
        let declared = self.declared_of(of, w);
        self.clear_goal();
        declared
            .iter()
            .map(|(sym, value)| {
                let shown = (value.clone().map_err(Why::no_value)).and_then(Interim::shown);
                (*sym, shown)
            })
            .collect()
    }

    /// The attribute of the type `record` written at `site` alone.
    ///
    /// # Errors
    /// Why it has no value.
    pub(crate) fn attribute_written(
        &mut self,
        site: AttrSite,
        record: RecordId,
        w: &mut Evaluator<'m, V>,
    ) -> Evaluated {
        let attribute = self.attribute(&[site], record, w);
        let written = Self::whole_of(attribute);
        self.clear_goal();
        written
    }

    /// The value of a call at `at` of `of` with `args`.
    ///
    /// # Errors
    /// Why it has no value.
    pub(crate) fn call_value(
        &mut self,
        of: AtTypes<fair_names::symbols::Callable>,
        args: &[EvalValue],
        at: NodeRef,
        w: &mut Evaluator<'m, V>,
    ) -> Evaluated {
        let known: Vec<Interim> = args.iter().cloned().map(Interim::from).collect();
        let mut head = self.head().under(Opens::Callee);
        head.types = self.types_at(of);
        let called = self.framed(head, Vec::new(), |s| s.call_known(of.of, &known, at, w));
        let applied = Self::whole_of(called);
        self.clear_goal();
        applied
    }
}
