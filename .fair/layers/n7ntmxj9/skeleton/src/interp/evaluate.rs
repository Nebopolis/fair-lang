//! The answers of a session over the evaluator domain, which [`Eval`] and
//! a readback read: each meaning read as a value, a truth or a [`Met`],
//! once.
//!
//! [`Eval`]: crate::eval::Eval

use fair_syntax::NodeRef;

use crate::eval::{Evaluator, Locals, Met, ReckonedTruth, UnreadFact, Vocabulary};
use crate::moment::Moment;
use fair_names::symbols::{RecordId, Sym};
use fair_sema::form::AttrSite;
use fair_sema::model::value::{ModelNoValue, ModelPartial};
use fair_sema::term::Contract;
use fair_terms::{Owed, TermRef, Terms};
use fair_types::asks::RefineId;
use fair_types::kind::TyId;
use fair_value::{CheckerFault, EvalValue, Evaluated, Interim, NoValue, Partial, ValueOf};

use super::handles::Why;
use super::parts::AskedParts;
use super::session::{
    Interpreting, LocalBound, Meaning, Meant, NO_TRUTH, Opens, Repr, Standing, Truthful,
};

impl<'m, V: Vocabulary<'m>, Over: Standing<'m>> Interpreting<'m, Evaluator<'m, V>, Over> {
    /// What `with` gives in a goal frame that binds, as known values, each
    /// local of `body` that `locals` gives, with the goal cleared after.
    pub(super) fn in_goal<T>(
        &mut self,
        body: &'m Terms,
        locals: &dyn Locals<'m>,
        w: &mut Evaluator<'m, V>,
        with: impl FnOnce(&mut Self, &mut Evaluator<'m, V>) -> T,
    ) -> T {
        todo!()
    }

    /// The value `meaning` is, made whole: a template with a hole, or a
    /// part with no value, has none.
    ///
    /// # Errors
    /// Why it has no value.
    pub(super) fn whole_of(meaning: Meaning<'m, Evaluator<'m, V>>) -> Evaluated {
        todo!()
    }

    /// The truth `meaning` is.
    ///
    /// # Errors
    /// Why it has no truth.
    pub(super) fn truth_of(meaning: Meaning<'m, Evaluator<'m, V>>) -> Result<bool, NoValue> {
        todo!()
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
        todo!()
    }

    /// The truth read of a term, or the reason it has none.
    pub(super) fn said_truth(
        &mut self,
        truth: Truthful<'m, Evaluator<'m, V>>,
        w: &mut Evaluator<'m, V>,
    ) -> Result<bool, NoValue> {
        todo!()
    }

    /// The truth `truth` of the type `ty`, as a meaning.
    fn truthful(
        truth: Truthful<'m, Evaluator<'m, V>>,
        ty: TyId,
        w: &Evaluator<'m, V>,
    ) -> Meaning<'m, Evaluator<'m, V>> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Whether the refinement `meets` asks holds of its value, with the
    /// obligation's facts given first: vacuous where the domain kept a
    /// fact's place, else the first part it fails of, which is unreached
    /// where a fact has no truth, else the first reason a part did not
    /// compute, else that it holds.
    pub(crate) fn met_of(
        &mut self,
        owed: Owed<'m>,
        locals: &dyn Locals<'m>,
        w: &mut Evaluator<'m, V>,
    ) -> Met<'m> {
        todo!()
    }

    /// A refinement goal's answer from its parts, each with its truth: the
    /// first part it fails of, else the first reason a part has no truth,
    /// else that it holds.
    pub(super) fn met_from(
        &self,
        parts: Result<AskedParts<'m, Evaluator<'m, V>>, Why>,
        w: &Evaluator<'m, V>,
    ) -> Met<'m> {
        todo!()
    }

    /// The part `part` as a [`Partial`].
    fn shown(part: Meant<'m, Evaluator<'m, V>>) -> Result<Partial, NoValue> {
        todo!()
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
        todo!()
    }

    /// Each value a `send` of the step sends, of its type as written, with the
    /// call: none for one whose value, or whether the step makes it, is not
    /// known.
    pub(super) fn sent(&self) -> Vec<(NodeRef, Option<(TyId, EvalValue)>)> {
        todo!()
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
        todo!()
    }

    /// Each value declared of the record `of`, as far as it computes.
    pub(crate) fn declared_values(
        &mut self,
        of: RecordId,
        w: &mut Evaluator<'m, V>,
    ) -> Vec<(Sym, Result<Partial, NoValue>)> {
        todo!()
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
        todo!()
    }

    /// The value of a call at `at` of `of` with `args`.
    ///
    /// # Errors
    /// Why it has no value.
    pub(crate) fn call_value(
        &mut self,
        of: fair_names::symbols::Callable,
        args: &[EvalValue],
        at: NodeRef,
        w: &mut Evaluator<'m, V>,
    ) -> Evaluated {
        todo!()
    }
}
