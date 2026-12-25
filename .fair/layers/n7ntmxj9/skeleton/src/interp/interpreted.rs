//! A model with std's natives and, for a design, its deliverables and the
//! law table: the door to interpreting it. Every evaluation and every
//! session is opened over one.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::eval::Eval;
use crate::library::{Delivered, Evaluating, Folders, NativeCall, Natives};
use crate::range::RangeValue;
use fair_names::marks::Given;
use fair_names::standard::StdError;
use fair_names::symbols::{Callable, ConstId, FnId, Group as _, RecordId, RuleId, Sym, ValueId};
use fair_sema::form::Valued;
use fair_sema::model::declared::{Any, Declared, ObligationRef, kind};
use fair_sema::model::value::{ModelNoValue, ModelPartial};
use fair_sema::model::{Modelled, StdModel};
use fair_sema::std_items::GivenFn;
use fair_sema::std_items::role::CoreNative;
use fair_terms::Atom;
use fair_terms::ReadBy;
use fair_types::kind::TyId;
use fair_value::{CheckerFault, EvalValue, Evaluated, NoValue};

use super::laws::{LawTable, Linked};
use super::picks::{Picks, PicksOf};

/// A model with std's natives and, for a design, its deliverables: the door
/// to interpreting it.
#[derive(Debug)]
pub struct Interpreted {
    model: Arc<Modelled>,
    natives: Arc<dyn BoundNatives>,
    delivered: Option<Arc<dyn Delivered>>,
    /// The model's law table, built on the first ask and shared
    /// by `design` with `bare`.
    laws: Arc<OnceLock<LawTable>>,
    /// The declared values of every record, evaluated in this
    /// interpretation: the map built on the first ask, each record's values
    /// on the first ask for that record. `design` starts it empty.
    ranges: OnceLock<BTreeMap<RecordId, OnceLock<Box<[RangeValue]>>>>,
    /// What each computation made once in this interpretation found.
    computed: Mutex<HashMap<Once, Computed>>,
    /// The picks of each field of each known collection a binder read.
    picks: Mutex<HashMap<PicksOf, Arc<Picks>>>,
}

/// Transitive verification dependencies of a pure, total, single-state function.
#[derive(Debug)]
pub struct PureReturnDeps<'m> {
    /// Direct pure `fn` callees with bodies whose own return obligations must verify first.
    pub callees: Vec<Declared<'m, kind::CallableDecl>>,
    /// All body obligations of this function and every transitively referenced
    /// `const`, declared `value`, and constructed field default.
    pub obligations: Vec<ObligationRef<'m>>,
}

/// Walks a `Valued` body (`const`, declared `value`, or field default) transitively,
/// collecting its `fn` callees and obligations while rejecting cycles or impure forms.
fn visit_pure_value<'m>(
    model: &'m Modelled,
    val: Valued,
    visiting: &mut HashSet<Valued>,
    visited: &mut HashSet<Valued>,
    direct_fns: &mut BTreeSet<FnId>,
    obligations: &mut Vec<ObligationRef<'m>>,
) -> Option<()> {
    todo!()
}

/// A value known whole, with its type and the declaration it came from.
pub(super) type KnownAs = (EvalValue, TyId, Option<Sym>);

/// A const or a declared value, which a session reads once and keeps.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) enum Kept {
    Const(ConstId),
    Declared(ValueId),
}

/// What an interpretation computes once for every session over it.
#[derive(PartialEq, Eq, Hash, Debug)]
pub(super) enum Once {
    /// A call of a declarative function at arguments each known whole.
    Call(FnId, Box<[KnownAs]>),
    Kept(Kept),
}

/// What a computation found in an evaluation of its own: its value, where
/// it knows one whole, the bodies of binders its own terms read, and each
/// const and declared value it read at any depth, with the bodies of
/// binders that one's own terms read.
#[derive(Clone, Debug)]
pub(super) struct Computed {
    pub(super) known: Option<KnownAs>,
    pub(super) bodies: usize,
    pub(super) kept: Box<[(Kept, usize)]>,
}

impl Interpreted {
    /// Std's model with its natives, which find the roles they read on it
    /// once, and the function each word they claim names.
    ///
    /// # Errors
    /// Std lacks a function the natives compute or a role they read.
    pub fn std<N: Natives>(
        std: &StdModel<N::Computes>,
        natives: N,
    ) -> Result<Interpreted, StdError> {
        todo!()
    }

    /// A design's model over `std`, before its deliverables are known: a
    /// native that reads them gives none.
    #[must_use]
    pub fn bare(model: Modelled, std: &Interpreted) -> Interpreted {
        todo!()
    }

    /// The same design once its deliverables are known: it shares `bare`'s
    /// model, natives and law table, and adds the deliverables. `bare` stays
    /// usable.
    #[must_use]
    pub fn design(bare: &Interpreted, delivered: Arc<dyn Delivered>) -> Interpreted {
        todo!()
    }

    /// The model it interprets.
    #[must_use]
    pub fn model(&self) -> &Arc<Modelled> {
        todo!()
    }

    /// Whether `model` is the model this interpretation interprets.
    pub(crate) fn owns(&self, model: &Modelled) -> bool {
        todo!()
    }

    #[cfg(test)]
    pub(crate) fn for_test(model: Arc<Modelled>) -> Interpreted {
        todo!()
    }

    /// The design's folders as an evaluation reads them, or none for std's.
    #[must_use]
    pub fn folders(&self) -> Option<Folders<'_>> {
        todo!()
    }

    /// Whether a function or a definition no body gives promises something of
    /// what `of`, another, gives.
    #[must_use]
    pub fn is_promised(&self, of: Sym) -> bool {
        todo!()
    }

    /// The other rules, and the functions, that state something of what the
    /// design's rule `rule` states something of, or of what one of them does.
    #[must_use]
    pub fn stated_beside(&self, rule: RuleId) -> Vec<Sym> {
        todo!()
    }

    /// The law table of its model, which every session over it reads.
    pub(crate) fn laws(&self) -> &LawTable {
        todo!()
    }

    /// Collects the direct pure `fn` callees and all body obligations (across
    /// `of` and every transitively referenced `const`, declared `value`, and
    /// constructed field default) needed to verify `of`'s return type.
    ///
    /// Returns `None` if `of` or any transitive value/callee dependency is not
    /// a pure, total, single-state, non-recursive function (for example: reads
    /// state, calls an op/method/answer/effect, is `via observed`, uses
    /// `GivenFn::Arguments`/`History`, contains an undecided hole/choice, has a
    /// broken body, or cycles through a `const`/default).
    #[must_use]
    pub fn pure_return_deps<'m>(
        &'m self,
        of: Declared<'m, kind::CallableDecl>,
    ) -> Option<PureReturnDeps<'m>> {
        todo!()
    }

    /// The deliverables, once known.
    pub(crate) fn delivered(&self) -> Option<&dyn Delivered> {
        todo!()
    }

    /// Each value the design declares of `record`, as far as it computes, or
    /// why it has none, read once per record through this interpretation's
    /// range memo; empty where `record` is of another model.
    pub fn declared_values<'m>(
        &'m self,
        record: Declared<'m, kind::Record>,
    ) -> impl ExactSizeIterator<
        Item = (
            Declared<'m, Any>,
            Result<ModelPartial<'m>, ModelNoValue<'m>>,
        ),
    > + use<'m> {
        todo!()
    }

    /// The values the design declares of `record`, each evaluated here,
    /// made once per record for this interpretation; empty where `record`
    /// is of another model.
    pub(crate) fn range_values(&self, record: Declared<'_, kind::Record>) -> &[RangeValue] {
        todo!()
    }

    /// What `once` computes, by `compute` the first time any session of this
    /// interpretation asks it.
    pub(super) fn computed_once(
        &self,
        once: Once,
        compute: impl FnOnce(&Once) -> Computed,
    ) -> Computed {
        todo!()
    }

    /// The picks `of` names, made by `make` the first time any session of
    /// this interpretation asks them.
    pub(super) fn picks(&self, of: PicksOf, make: impl FnOnce(&PicksOf) -> Picks) -> Arc<Picks> {
        todo!()
    }

    /// The value of a call of the given function `function` at known
    /// arguments, which std's natives claim and compute.
    pub(crate) fn native(
        &self,
        function: Declared<'_, kind::Fn>,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        todo!()
    }

    /// The value of a call of the core function `native` at known arguments.
    pub(crate) fn core_native(
        &self,
        native: CoreNative,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        todo!()
    }
}

/// Std's natives with std's declarations of the roles they read, found once
/// when std is interpreted and shared by every design over it.
trait BoundNatives: Send + Sync + fmt::Debug {
    /// The value of a call of `function`, which sema marked as one std's
    /// natives claim and compute, found by role in `given`.
    fn call(
        &self,
        function: Declared<'_, kind::Fn>,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated;

    /// The value of a call of the core function `native`.
    fn call_core(
        &self,
        native: CoreNative,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated;
}

/// The natives `N` and the declarations of std they read, found once.
#[derive(Debug)]
struct LoadedNatives<N: Natives> {
    natives: N,
    reads: N::Reads,
    given: Given<N::Computes>,
}

impl<N: Natives> BoundNatives for LoadedNatives<N> {
    fn call(
        &self,
        function: Declared<'_, kind::Fn>,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        todo!()
    }

    fn call_core(
        &self,
        native: CoreNative,
        call: NativeCall<'_>,
        eval: &mut dyn Evaluating,
    ) -> Evaluated {
        todo!()
    }
}
