//! The evaluator: the one interpretation over the evaluator domain,
//! whose values are what the design states. [`Eval`] is its one face, and
//! each of its answers is a value, a [`Partial`] or a truth, in which a
//! template with a hole has no value.

use fair_names::symbols::{FieldId, FnId, Sym};
use fair_sema::model::declared::{Any, Declared, ObligationRef, kind};
use fair_syntax::NodeRef;

use crate::range::RangeTuple;
use fair_lang_base::Rational;
use fair_names::symbols::Group as _;
use fair_sema::model::lines::{Arrival, AttrRef, LineRef};
use fair_sema::model::value::{ModelNoValue, ModelPartial, ModelValue};
use fair_sema::term::Contract;
use fair_terms::{Domain, Form, HoleLimit, LocalRef, Owed, TermRef, Undecided, Viewed};
use fair_types::asks::Ask;
use fair_types::kind::TyId;
use fair_value::{CheckerFault, EvalValue, Evaluated, NoValue, Partial};

use crate::interp::case::Case;
use crate::interp::ends::Ends;
use crate::interp::interpreted::Interpreted;
use crate::interp::session::Interpreting;

mod domain;
pub(crate) mod folders;

pub(crate) use domain::{
    DesignStated, Evaluator, GivenHolds, ReckonedTruth, UnreadFact, Vocabulary,
};

/// The frames open when calls nest [`fair_value::Bound::DEPTH`] deep: theirs and the root's.
pub(crate) const FRAMES: usize = fair_value::Bound::DEPTH + 1;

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

/// The locals bound around a term the evaluator is asked, which it reads
/// where the term's own frames do not bind the local.
pub(crate) trait Locals<'m> {
    /// The value of `local`, of the type `ty`, where one is bound to it.
    fn local(&self, local: LocalRef<'m>, ty: TyId) -> Option<Partial>;

    /// The declaration `local` was bound from, where it was bound to a
    /// declared value of a record.
    fn local_declared(&self, _local: LocalRef<'m>) -> Option<Sym> {
        todo!()
    }
}

/// Nothing is bound around the term.
impl Locals<'_> for () {
    fn local(&self, _: LocalRef<'_>, _: TyId) -> Option<Partial> {
        todo!()
    }
}

/// One local, bound to a value.
struct Alone<'m>(LocalRef<'m>, Partial);

impl<'m> Locals<'m> for Alone<'m> {
    fn local(&self, local: LocalRef<'m>, _: TyId) -> Option<Partial> {
        todo!()
    }
}

/// The locals of a range's names, each bound to one declared value.
struct RangeLocals<'m, 'v>(Vec<(LocalRef<'m>, Sym, &'v Partial)>);

impl<'m> Locals<'m> for RangeLocals<'m, '_> {
    fn local(&self, local: LocalRef<'m>, _: TyId) -> Option<Partial> {
        todo!()
    }

    fn local_declared(&self, local: LocalRef<'m>) -> Option<Sym> {
        todo!()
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
        todo!()
    }

    /// The evaluator that notes for `case` what it reads.
    pub(crate) fn at_case(within: &'m Interpreted, case: Case<'m>) -> Eval<'m> {
        todo!()
    }

    /// What `term` computes to, bound to its model.
    ///
    /// # Errors
    /// The term has no value the evaluator computes. The error says why.
    pub fn value(&mut self, term: TermRef<'m>) -> Result<ModelValue<'m>, ModelNoValue<'m>> {
        todo!()
    }

    /// Where `root` gives a hole an `interim` that is none of the values the
    /// hole may take. An `interim` that does not compute, as one that reads a
    /// parameter, is not one of them.
    pub fn interims_outside(&mut self, root: TermRef<'m>) -> Vec<NodeRef> {
        todo!()
    }

    /// Whether what `value` computes to is one of those `limit` bounds a hole to.
    fn admits(
        &mut self,
        limit: &HoleLimit<Viewed<'m>>,
        value: TermRef<'m>,
    ) -> Result<bool, ModelNoValue<'m>> {
        todo!()
    }

    /// What `term` computes to, with each local it reads as `locals` binds it.
    ///
    /// # Errors
    /// The term has no value the evaluator computes. The error says why.
    pub(crate) fn value_with(&mut self, term: TermRef<'m>, locals: &dyn Locals<'m>) -> Evaluated {
        todo!()
    }

    /// Whether the rule `rule` holds: its condition, where it has one,
    /// implies what it states.
    ///
    /// # Errors
    /// It does not compute. The error says why.
    pub fn holds(&mut self, rule: Contract<'m>) -> Result<bool, ModelNoValue<'m>> {
        todo!()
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
        todo!()
    }

    /// Whether the refinement `owed` asks holds of its value, with the
    /// obligation's facts given first.
    pub fn meets(&mut self, owed: ObligationRef<'m>) -> Met<'m> {
        todo!()
    }

    /// Whether the refinement `owed` asks holds of its value, with the
    /// obligation's facts given first. A local no fact fixes is as
    /// `locals` binds it.
    pub(crate) fn meets_with(&mut self, owed: Owed<'m>, locals: &dyn Locals<'m>) -> Met<'m> {
        todo!()
    }

    /// Whether the refinement `ask` holds of `value`.
    ///
    /// # Errors
    /// It does not compute. The error says why.
    pub fn refines(&mut self, ask: &Ask, value: ModelValue<'m>) -> Result<bool, ModelNoValue<'m>> {
        todo!()
    }

    /// Whether `ty` says something of its values whole.
    pub(crate) fn asks_whole(&self, ty: TyId) -> bool {
        todo!()
    }

    /// Whether no two members of a collection share the value of `field`.
    pub(crate) fn is_unique(&self, field: FieldId) -> bool {
        todo!()
    }

    /// The ends `ty` states of its values whole.
    pub(crate) fn ends(&mut self, ty: TyId) -> Ends {
        todo!()
    }

    /// Whether `value`, read at `at`, each part of which is a value of its
    /// type, is one of `ty`: each thing the type says of it whole holds.
    ///
    /// # Errors
    /// Why it does not compute.
    pub(crate) fn is_of(
        &mut self,
        value: EvalValue,
        at: NodeRef,
        ty: TyId,
    ) -> Result<bool, NoValue> {
        todo!()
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
        todo!()
    }

    /// The attribute `attr` alone: each field it gives, and each other at its default.
    ///
    /// # Errors
    /// A field it gives, or the default of one it leaves out, has no value
    /// the evaluator computes.
    pub fn written(&mut self, attr: AttrRef<'m>) -> Result<ModelValue<'m>, ModelNoValue<'m>> {
        todo!()
    }

    /// How long a caller waits on a call of `callable`, an op or an effect, over `line` where
    /// one carries it, in milliseconds: the least of its limits, or none where no
    /// `clock.limit` is in effect.
    ///
    /// # Errors
    /// A limit has no value the evaluator computes. The error says why.
    pub fn limit<K: fair_sema::model::declared::Limitable>(
        &mut self,
        callable: Declared<'m, K>,
        line: Option<LineRef<'m>>,
    ) -> Result<Option<Rational>, ModelNoValue<'m>> {
        todo!()
    }

    /// How long a caller waits on the call `arrival` brings, in milliseconds: the least of the
    /// limits on its op and its flow line, or none for a send and where no `clock.limit` is in
    /// effect.
    ///
    /// # Errors
    /// A limit has no value the evaluator computes. The error says why.
    pub fn arrival_limit(
        &mut self,
        arrival: Arrival<'m>,
    ) -> Result<Option<Rational>, ModelNoValue<'m>> {
        todo!()
    }

    /// A limit's `most` as a number.
    fn most(
        &mut self,
        model: &'m fair_sema::model::Modelled,
        term: TermRef<'m>,
    ) -> Result<Rational, ModelNoValue<'m>> {
        todo!()
    }

    /// How long `event` waits on its timer, in milliseconds: the `after` of its `clock.timer`,
    /// or none where it has no timer.
    ///
    /// # Errors
    /// The timer's `after` has no value the evaluator computes. The error says why.
    pub fn timer(
        &mut self,
        event: Declared<'m, kind::Event>,
    ) -> Result<Option<Rational>, ModelNoValue<'m>> {
        todo!()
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
        todo!()
    }

    /// Whether the body of the rule `tuple` is of holds of it, its members
    /// bound to the rule's names in order: vacuously where its filter is false.
    ///
    /// # Errors
    /// It does not compute. The error says why.
    pub fn holds_over(&mut self, tuple: &RangeTuple<'m>) -> Result<bool, ModelNoValue<'m>> {
        todo!()
    }

    /// The value of a call at `at` of `of` with `args`.
    ///
    /// # Errors
    /// Why evaluation does not compute it.
    pub(crate) fn apply(&mut self, of: FnId, args: &[EvalValue], at: NodeRef) -> Evaluated {
        todo!()
    }

    pub(crate) fn apply_callable(
        &mut self,
        of: fair_names::symbols::Callable,
        args: &[EvalValue],
        at: NodeRef,
    ) -> Evaluated {
        todo!()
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
        todo!()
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
        todo!()
    }
}
