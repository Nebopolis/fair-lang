//! Calls a reader of a design's questions is held to: each function given
//! values of its parameters' types, with what evaluation gives of it.

use std::collections::BTreeMap;

use fair_core::Recorder;
use fair_core::question::Questions;
use fair_interp::eval::Eval;
use fair_interp::interp::interpreted::Interpreted;
use fair_lang_base::Rational;
use fair_names::symbols::{Callable, FieldId, Group as _};
use fair_sema::model::Modelled;
use fair_sema::model::declared::kind;
use fair_terms::ReadBy;
use fair_types::kind::{Base, TyForm, TyId, kinds};
use fair_types::num::NumBase;
use fair_value::{EvalValue, ValueOf};

/// The most values of one type kept to be given again, so that two arguments
/// are often equal and a key is often one a map holds.
const KEPT: usize = 24;

/// How deep a value is built before each part is its least.
const DEEP: usize = 5;

/// The texts a value is made of: marks the language and the texts of designs
/// read, so a function that reads a text takes more than one of its cases.
const TEXTS: [&str; 18] = [
    "", "a", "b", "ab", "a/b", "a/b.rs", "/a", ".", "..", "a.b", " a ", "a b", "a\nb\n", "\n",
    "12", "-3", "1.5", "#",
];

/// A repeatable run of choices.
struct Choices(u64);

impl Choices {
    /// One of `count` choices.
    fn of(&mut self, count: usize) -> usize {
        todo!()
    }
}

struct Making<'m> {
    model: &'m Modelled,
    choices: Choices,
    kept: BTreeMap<TyId, Vec<EvalValue>>,
}

impl Making<'_> {
    fn keep(&mut self, ty: TyId, value: &EvalValue) {
        todo!()
    }

    /// A value of `ty`, whatever its refinements ask; none of a type whose
    /// values only a run makes.
    fn value(&mut self, ty: TyId, depth: usize) -> Option<EvalValue> {
        todo!()
    }

    fn fields(
        &mut self,
        holder: TyId,
        fields: Vec<FieldId>,
        depth: usize,
    ) -> Option<Vec<(FieldId, EvalValue)>> {
        todo!()
    }

    fn many(&mut self, ty: TyId, depth: usize) -> Option<Vec<EvalValue>> {
        todo!()
    }

    fn fresh(&mut self, ty: TyId, depth: usize) -> Option<EvalValue> {
        todo!()
    }
}

/// That each function of the design `within` interprets, and of std's where
/// `with_std`, gives what evaluation gives of it at some values of the types
/// it takes, `each` calls at most of one function.
pub(crate) fn questions(within: &Interpreted, with_std: bool, each: usize) -> Questions {
    todo!()
}
