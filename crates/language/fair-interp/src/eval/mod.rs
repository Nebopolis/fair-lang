//! The evaluator: the one interpretation over the evaluator domain,
//! whose values are what the design states. [`Eval`] is its one face, and
//! each of its answers is a value, a [`Partial`] or a truth, in which a
//! template with a hole has no value.

use fair_base::Name;
use fair_names::symbols::{FnId, Holder, Sym};
use fair_sema::model::declared::{Any, Declared, ObligationRef, kind};
use fair_sema::std_items::WaitMark;
use fair_syntax::NodeRef;

use crate::range::RangeTuple;
use fair_lang_base::Rational;
use fair_names::symbols::Group as _;
use fair_sema::model::lines::{AttrRef, LineRef};
use fair_sema::model::place::Place;
use fair_sema::model::value::{ModelNoValue, ModelPartial, ModelValue};
use fair_sema::term::Contract;
use fair_terms::{Domain, Form, HoleLimit, LocalRef, TermRef, Undecided, Viewed};
use fair_types::asks::Ask;
use fair_types::kind::TyId;
use fair_value::{CheckerFault, EvalValue, Evaluated, NoValue, Partial};

use crate::interp::case::Case;
use crate::interp::ends::Ends;
use crate::interp::handles::AtTypes;
use crate::interp::interpreted::Interpreted;
use crate::interp::session::Interpreting;

mod domain;
pub(crate) mod folders;

pub(crate) use domain::{
    DesignStated, Evaluator, GivenHolds, ReckonedTruth, UnreadFact, Vocabulary,
};

/// The frames open when calls nest [`fair_value::Bound::DEPTH`] deep: theirs and the root's.
pub(crate) const FRAMES: usize = fair_value::Bound::DEPTH + 1;

/// A wait function that did not compute for an op, effect, or event.
#[derive(Clone, Debug)]
pub struct WaitError {
    /// The op, effect, or event the wait function was asked of.
    pub on: Sym,
    /// The marked wait function that failed to compute.
    pub func: FnId,
    /// Why it did not compute.
    pub why: NoValue,
}

/// Whether a refinement holds of a value.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Met<'m> {
    /// It holds of every part of the value it is asked of.
    Holds,
    /// It holds because the value never stands there: the fact at this
    /// place in the obligation's list computes to the opposite of what it says.
    Vacuous(u32),
    /// It does not hold of this part of the value.
    Fails(ModelPartial<'m>),
    /// It does not hold of the value, and a fact the value stands under
    /// has no truth, for this reason, so it may never stand there.
    Unreached(ModelNoValue<'m>),
    /// It does not compute: the reason of the first part that did not.
    NotComputed(ModelNoValue<'m>),
}

/// A single failing assignment collected from a model rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModelBreak<'m> {
    /// Bound names from outermost to innermost with their evaluated values.
    pub bindings: Box<[(Name, ModelValue<'m>)]>,
}

/// A single undecided assignment collected from a model rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModelUndecided<'m> {
    /// Why evaluation did not compute it.
    pub why: ModelNoValue<'m>,
    /// Bound names from outermost to innermost with their evaluated values.
    pub bindings: Box<[(Name, ModelValue<'m>)]>,
}

/// Outcome of evaluating a model rule with break-witness collection.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ModelBreaks<'m> {
    /// The rule holds for every assignment.
    Holds,
    /// The rule breaks at one or more assignments, and may also be undecided at others.
    Breaks {
        /// Every failing assignment.
        breaks: Box<[ModelBreak<'m>]>,
        /// Any undecided assignments encountered alongside the breaks.
        undecided: Box<[ModelUndecided<'m>]>,
    },
    /// Evaluation could not decide at one or more assignments.
    Undecided(Box<[ModelUndecided<'m>]>),
}

/// The locals bound around a term the evaluator is asked, which it reads
/// where the term's own frames do not bind the local.
pub(crate) trait Locals<'m> {
    /// The value of `local`, of the type `ty`, where one is bound to it.
    fn local(&self, local: LocalRef<'m>, ty: TyId) -> Option<Partial>;

    /// The declaration `local` was bound from, where it was bound to a
    /// declared value of a record.
    fn local_declared(&self, _local: LocalRef<'m>) -> Option<Sym> {
        None
    }
}

/// Nothing is bound around the term.
impl Locals<'_> for () {
    fn local(&self, _: LocalRef<'_>, _: TyId) -> Option<Partial> {
        None
    }
}

/// One local, bound to a value.
struct Alone<'m>(LocalRef<'m>, Partial);

impl<'m> Locals<'m> for Alone<'m> {
    fn local(&self, local: LocalRef<'m>, _: TyId) -> Option<Partial> {
        (self.0 == local).then(|| self.1.clone())
    }
}

/// The locals of a range's names, each bound to one declared value.
struct RangeLocals<'m, 'v>(Vec<(LocalRef<'m>, Sym, &'v Partial)>);

impl<'m> Locals<'m> for RangeLocals<'m, '_> {
    fn local(&self, local: LocalRef<'m>, _: TyId) -> Option<Partial> {
        let found = self.0.iter().find(|(bound, _, _)| *bound == local);
        found.map(|(_, _, value)| (*value).clone())
    }

    fn local_declared(&self, local: LocalRef<'m>) -> Option<Sym> {
        let found = self.0.iter().find(|(bound, _, _)| *bound == local);
        found.map(|(_, sym, _)| *sym)
    }
}

/// The evaluator of a design's model: one session of the interpretation
/// over the evaluator domain, which reads no run.
pub struct Eval<'m> {
    session: Interpreting<'m, Evaluator<'m, DesignStated>>,
    domain: Evaluator<'m, DesignStated>,
}

impl<'m> Eval<'m> {
    /// The evaluator of the terms of the model `within` interprets, and
    /// std's under them, with its natives and deliverables.
    #[must_use]
    pub fn over(within: &'m Interpreted) -> Eval<'m> {
        Eval {
            session: Interpreting::evaluating(within).of_a_goal(),
            domain: Evaluator::new(DesignStated),
        }
    }

    /// The evaluator over the instance `instance` that notes for `case` what it reads.
    pub(crate) fn at_case(within: &'m Interpreted, instance: Place, case: Case<'m>) -> Eval<'m> {
        let session = Interpreting::evaluating_over(within, instance).of_a_goal();
        Eval {
            session: session.at_case(Some(case)),
            domain: Evaluator::new(DesignStated),
        }
    }

    /// What `term` computes to, bound to its model.
    ///
    /// # Errors
    /// The term has no value the evaluator computes. The error says why.
    pub fn value(&mut self, term: TermRef<'m>) -> Result<ModelValue<'m>, ModelNoValue<'m>> {
        let model = self.session.model;
        self.value_with(term, &())
            .map(|value| ModelValue::new(model, value))
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Where `root` gives a hole an `interim` that is none of the values the
    /// hole may take. An `interim` that does not compute, as one that reads a
    /// parameter, is not one of them.
    pub fn interims_outside(&mut self, root: TermRef<'m>) -> Vec<NodeRef> {
        let mut outside = Vec::new();
        for term in root.descendants() {
            if let Form::Undecided(Undecided::Hole {
                bound: Some(limit),
                interim: Some(interim),
            }) = term.form()
                && self.admits(&limit, interim).is_ok_and(|admits| !admits)
            {
                outside.push(interim.at());
            }
        }
        outside
    }

    /// Whether what `value` computes to is one of those `limit` bounds a hole to.
    fn admits(
        &mut self,
        limit: &HoleLimit<Viewed<'m>>,
        value: TermRef<'m>,
    ) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        let of = self.value(value)?;
        let admits = match limit {
            HoleLimit::In(Domain::Collection(members)) => {
                let members = self.value(*members)?.members();
                Ok(members.is_none_or(|members| members.contains(&of)))
            }
            HoleLimit::In(Domain::Range(range)) => {
                let (low, high) = (self.value(range.low)?, self.value(range.high)?);
                let numbers = [&low, &of, &high].map(|one| one.raw().as_num());
                Ok(match numbers {
                    [Some(low), Some(of), Some(high)] => low <= of && of <= high,
                    _ => true,
                })
            }
            HoleLimit::In(Domain::Type(ty)) => self.is_of(of.into_raw(), value.at(), *ty),
            HoleLimit::Where(cond) => {
                let it = Alone(cond.it, Partial::Whole(of.into_raw()));
                self.holds_with(None, cond.holds, &it)
            }
        };
        admits.map_err(|why| ModelNoValue::new(model, why))
    }

    /// What `term` computes to, with each local it reads as `locals` binds it.
    ///
    /// # Errors
    /// The term has no value the evaluator computes. The error says why.
    pub(crate) fn value_with(&mut self, term: TermRef<'m>, locals: &dyn Locals<'m>) -> Evaluated {
        self.session.evaluated(term, locals, &mut self.domain)
    }

    /// Whether the rule `rule` holds: its condition, where it has one,
    /// implies what it states.
    ///
    /// # Errors
    /// It does not compute. The error says why.
    pub fn holds(&mut self, rule: Contract<'m>) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        self.session
            .holds_rule(rule, &mut self.domain)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Evaluates the model rule `rule` and collects every failing assignment
    /// with its bound names and values.
    pub fn model_breaks(&mut self, rule: Contract<'m>) -> ModelBreaks<'m> {
        self.session
            .breaks_with(rule.when(), rule.then(), &(), Vec::new(), &mut self.domain)
    }

    /// Evaluates the body of the ranged rule `tuple` is of and collects every
    /// failing assignment (outer tuple bindings followed by any inner `∀`
    /// bindings).
    pub fn breaks_over(&mut self, tuple: &RangeTuple<'m>) -> ModelBreaks<'m> {
        let model = self.session.model;
        let head = tuple.range().head();
        let values: Result<Vec<(Sym, &Partial)>, &NoValue> = tuple
            .members()
            .iter()
            .map(|member| Ok((member.declared().sym(), member.value()?)))
            .collect();
        let values = match values {
            Ok(values) => values,
            Err(why) => {
                return ModelBreaks::Undecided(Box::from([ModelUndecided {
                    why: ModelNoValue::new(model, why.clone()),
                    bindings: Box::default(),
                }]));
            }
        };
        let initial: Vec<(Name, EvalValue)> = head
            .vars()
            .zip(&values)
            .map(|(var, (sym, _))| (var.name().clone(), EvalValue::Node(Holder::Decl(*sym))))
            .collect();
        let bound = RangeLocals(
            head.vars()
                .zip(values)
                .map(|(var, (sym, part))| (var, sym, part))
                .collect(),
        );
        self.session
            .breaks_with(head.filter, head.body, &bound, initial, &mut self.domain)
    }

    /// Whether `child` implies `parent` where both compute.
    ///
    /// # Errors
    /// It does not compute. The error says why.
    pub fn narrows(
        &mut self,
        child: TermRef<'m>,
        parent: TermRef<'m>,
    ) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        self.session
            .holds_with(Some(child), parent, &(), &mut self.domain)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Whether `body` holds, with each local it reads as `locals` binds
    /// it: vacuously where `filter` is false.
    ///
    /// # Errors
    /// It does not compute. The error says why.
    pub(crate) fn holds_with(
        &mut self,
        filter: Option<TermRef<'m>>,
        body: TermRef<'m>,
        locals: &dyn Locals<'m>,
    ) -> Result<bool, NoValue> {
        self.session
            .holds_with(filter, body, locals, &mut self.domain)
    }

    /// Whether the refinement `owed` asks holds of its value, with the
    /// obligation's facts given first.
    pub fn meets(&mut self, owed: ObligationRef<'m>) -> Met<'m> {
        self.session.met_of(owed, &(), &mut self.domain)
    }

    /// Whether the refinement `ask` holds of `value`.
    ///
    /// # Errors
    /// It does not compute. The error says why.
    pub fn refines(&mut self, ask: &Ask, value: ModelValue<'m>) -> Result<bool, ModelNoValue<'m>> {
        let model = self.session.model;
        self.session
            .refines(ask.refine, value.into_raw(), &mut self.domain)
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Whether `ty` says something of its values whole.
    pub(crate) fn asks_whole(&self, ty: TyId) -> bool {
        self.session.asks_whole(ty)
    }

    /// The ends `ty` states of its values whole.
    pub(crate) fn ends(&mut self, ty: TyId) -> Ends {
        self.session.ends(ty, &mut self.domain)
    }

    /// Whether `value`, read at `at`, each part of which is a value of its
    /// type, is one of `ty`: each thing the type says of it whole holds.
    ///
    /// # Errors
    /// Why it does not compute.
    pub fn is_of(&mut self, value: EvalValue, at: NodeRef, ty: TyId) -> Result<bool, NoValue> {
        self.session.is_of((value, at), ty, &mut self.domain)
    }

    /// Whether `value`, read at `at`, is one of `ty`: each thing the type says of it and
    /// of each part of it holds.
    ///
    /// # Errors
    /// Why it does not compute.
    pub(crate) fn tests(
        &mut self,
        value: EvalValue,
        at: NodeRef,
        ty: TyId,
    ) -> Result<bool, NoValue> {
        self.session.tests((value, at), ty, &mut self.domain)
    }

    /// Each value declared of the record `of`, by a value line or a const,
    /// in the order declared, as far as it computes, or why it has none.
    pub(crate) fn declared(
        &mut self,
        of: Declared<'m, kind::Record>,
    ) -> Vec<(
        Declared<'m, Any>,
        Result<ModelPartial<'m>, ModelNoValue<'m>>,
    )> {
        let model = of.owner();
        (self
            .session
            .declared_values(of.id(), &mut self.domain)
            .into_iter())
        .map(|(sym, value)| {
            let value = value
                .map(|part| ModelPartial::new(model, part))
                .map_err(|why| ModelNoValue::new(model, why));
            (model.declaration(sym), value)
        })
        .collect()
    }

    /// The attribute `attr` alone: each field it gives, and each other at its default.
    ///
    /// # Errors
    /// A field it gives, or the default of one it leaves out, has no value
    /// the evaluator computes.
    pub fn written(&mut self, attr: AttrRef<'m>) -> Result<ModelValue<'m>, ModelNoValue<'m>> {
        let model = self.session.model;
        self.session
            .attribute_written(attr.site(), attr.record().id(), &mut self.domain)
            .map(|value| ModelValue::new(model, value))
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// The interpretation this evaluator reads.
    #[must_use]
    pub fn within(&self) -> &'m Interpreted {
        self.session.within
    }

    /// The least `ends_within` duration for calling `callable` over `line`, or none if `not_waited` or unbounded.
    ///
    /// # Errors
    /// A wait function does not compute.
    pub fn ends_within<K: fair_sema::model::declared::Limitable>(
        &mut self,
        callable: Declared<'m, K>,
        line: Option<LineRef<'m>>,
    ) -> Result<Option<Rational>, ModelNoValue<'m>> {
        let model = self.session.model;
        self.ends_within_err(callable, line)
            .map_err(|err| ModelNoValue::new(model, err.why))
    }

    /// Like [`Self::ends_within`], returning which wait function failed when it does not compute.
    ///
    /// # Errors
    /// A wait function does not compute.
    pub fn ends_within_err<K: fair_sema::model::declared::Limitable>(
        &mut self,
        callable: Declared<'m, K>,
        line: Option<LineRef<'m>>,
    ) -> Result<Option<Rational>, WaitError> {
        let sym = callable.sym();
        let node = EvalValue::Node(Holder::Decl(sym));
        if self.any_wait(
            WaitMark::NotWaited,
            sym,
            std::slice::from_ref(&node),
            callable.at(),
        )? {
            return Ok(None);
        }
        let flow = line.map_or(EvalValue::None, |line| EvalValue::Node(line.holder()));
        self.min_wait(WaitMark::EndsWithin, sym, &[node, flow], callable.at())
    }

    /// The least `comes_within` duration for `event`, or none for an op or an untimed event.
    ///
    /// # Errors
    /// A `comes_within` function does not compute.
    pub fn comes_within(
        &mut self,
        event: Declared<'m, kind::Event>,
    ) -> Result<Option<Rational>, ModelNoValue<'m>> {
        if event.as_kind::<kind::Variant>().is_none() {
            return Ok(None);
        }
        let model = self.session.model;
        let sym = event.sym();
        let args = [EvalValue::Node(Holder::Decl(sym))];
        self.min_wait(WaitMark::ComesWithin, sym, &args, event.at())
            .map_err(|err| ModelNoValue::new(model, err.why))
    }

    pub(crate) fn min_wait(
        &mut self,
        mark: WaitMark,
        on: Sym,
        args: &[EvalValue],
        at: Option<NodeRef>,
    ) -> Result<Option<Rational>, WaitError> {
        let model = self.session.model;
        let fail = |func, why| WaitError { on, func, why };
        let mut least: Option<Rational> = None;
        for func in model.wait_fns(mark) {
            let Some(site) = at.or_else(|| model.declaration(func.symbol()).at()) else {
                continue;
            };
            let value = self
                .call(func, args, site)
                .map_err(|w| fail(func, w.into_raw()))?;
            if value.raw() != &EvalValue::None {
                let wait = value
                    .raw()
                    .as_num()
                    .ok_or_else(|| fail(func, NoValue::Fault(CheckerFault::UnexpectedForm)))?;
                least = Some(least.map_or(wait, |cur| cur.min(wait)));
            }
        }
        Ok(least)
    }

    pub(crate) fn any_wait(
        &mut self,
        mark: WaitMark,
        on: Sym,
        args: &[EvalValue],
        at: Option<NodeRef>,
    ) -> Result<bool, WaitError> {
        let model = self.session.model;
        let fail = |func, why| WaitError { on, func, why };
        let mut err = None;
        for func in model.wait_fns(mark) {
            let Some(site) = at.or_else(|| model.declaration(func.symbol()).at()) else {
                continue;
            };
            match self.call(func, args, site) {
                Ok(v) if v.raw().as_bool() == Some(true) => return Ok(true),
                Ok(v) if v.raw().as_bool() == Some(false) => {}
                Ok(_) => return Err(fail(func, NoValue::Fault(CheckerFault::UnexpectedForm))),
                Err(why) => err = err.or_else(|| Some(fail(func, why.into_raw()))),
            }
        }
        err.map_or(Ok(false), Err)
    }

    /// What `line` promises of arrivals via `std.core.delivers`, or none where it carries none.
    ///
    /// # Errors
    /// The attribute's `as` field has no value the evaluator computes.
    pub fn delivery(
        &mut self,
        line: LineRef<'m>,
    ) -> Result<Option<fair_sema::std_items::DeliveryMode>, ModelNoValue<'m>> {
        let Some((attr, field)) = line.delivers() else {
            return Ok(None);
        };
        let model = field.owner();
        let value = self.given(attr, field)?;
        let delivery = match value.raw() {
            fair_value::ValueOf::Variant(of) => model.delivery_of(of.of()),
            _ => None,
        };
        delivery
            .map(Some)
            .ok_or_else(|| ModelNoValue::new(model, NoValue::Fault(CheckerFault::UnexpectedForm)))
    }

    /// The value `attr` gives `field`, or the field's default where it gives
    /// none.
    ///
    /// # Errors
    /// Neither has a value the evaluator computes. The error says why.
    pub fn given(
        &mut self,
        attr: AttrRef<'m>,
        field: Declared<'m, kind::Field>,
    ) -> Result<ModelValue<'m>, ModelNoValue<'m>> {
        let Some(term) = attr.field_or_default(field) else {
            let model = field.owner();
            return Err(ModelNoValue::new(
                model,
                NoValue::Fault(CheckerFault::MissingFor(field.id().symbol())),
            ));
        };
        self.value(term)
    }

    /// The value of a call at `at` of `of` with `args`.
    ///
    /// # Errors
    /// Why evaluation does not compute it.
    pub(crate) fn apply_at(
        &mut self,
        of: AtTypes<fair_names::symbols::Callable>,
        args: &[EvalValue],
        at: NodeRef,
    ) -> Evaluated {
        self.session.call_value(of, args, at, &mut self.domain)
    }

    /// Calls any concrete callable (`Fn` or inherent `Method`) with `args` at `at`,
    /// returning a model-bound value.
    ///
    /// # Errors
    /// Why evaluation does not compute it.
    pub fn call_callable(
        &mut self,
        of: fair_names::symbols::Callable,
        args: &[EvalValue],
        at: NodeRef,
    ) -> Result<ModelValue<'m>, ModelNoValue<'m>> {
        let model = self.session.model;
        self.apply_at(AtTypes::any(of), args, at)
            .map(|value| ModelValue::new(model, value))
            .map_err(|why| ModelNoValue::new(model, why))
    }

    /// Calls `of` with concrete `args` at `at`, returning a model-bound value.
    ///
    /// # Errors
    /// Why evaluation does not compute it.
    pub fn call(
        &mut self,
        of: FnId,
        args: &[EvalValue],
        at: NodeRef,
    ) -> Result<ModelValue<'m>, ModelNoValue<'m>> {
        self.call_callable(fair_names::symbols::Callable::Fn(of), args, at)
    }
}
