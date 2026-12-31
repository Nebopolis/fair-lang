//! The conditions that types ask of their values, as bodies that others run: what tests a
//! value for a type, or ranges over the type, runs each condition the type asks.

use std::collections::{BTreeMap, BTreeSet};

use fair_names::symbols::{Callable, FnId, Generic, Group as _, Sym};
use fair_terms::{BodyRead, Terms};
use fair_types::SignedFiles;
use fair_types::asks::RefineId;

use crate::calls::Calls;
use crate::elaborated::{Bodies, gives_declared};
use crate::std_items::Vocab;

/// A condition that a type asks of its values.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Condition {
    /// The refinement it is the condition of.
    pub(crate) of: RefineId,
    stated_by: Sym,
}

impl From<Condition> for Sym {
    /// The declaration whose line writes it.
    fn from(condition: Condition) -> Sym {
        condition.stated_by
    }
}

impl Condition {
    pub(crate) fn of(refine: RefineId, signed: &SignedFiles) -> Condition {
        Condition {
            of: refine,
            stated_by: signed.shapes().refine_owner(refine),
        }
    }

    /// Each condition that `read` runs, with whether it runs it of the value read whole, and
    /// not of a part of it. `given` holds the callables that run those of the types they are
    /// given.
    pub(crate) fn run_by(
        read: BodyRead,
        given: &BTreeSet<Callable>,
        signed: &SignedFiles,
    ) -> BTreeSet<(Condition, bool)> {
        let of_each = |ty| {
            let asks = signed.asks_of_each(ty).into_iter();
            asks.map(|refine| (Condition::of(refine, signed), false))
                .collect()
        };
        match read {
            BodyRead::Tested(ty) => (signed.asks(ty).into_iter())
                .map(|ask| (Condition::of(ask.refine, signed), ask.path.is_empty()))
                .collect(),
            BodyRead::Each(ty) => of_each(ty),
            // An op called on a value of its interface may lead to any definition.
            BodyRead::Filled(callee, ty)
                if (callee.callable()).is_none_or(|of| given.contains(&of)) =>
            {
                of_each(ty)
            }
            BodyRead::Filled(..)
            | BodyRead::Call(_)
            | BodyRead::Named(_)
            | BodyRead::Default(_)
            | BodyRead::ByName(_) => BTreeSet::new(),
        }
    }
}

/// Each condition whose body, or one that it calls, leads back to it. `given` is as
/// [`running_given`] gives it.
pub(crate) fn circular(
    bodies: &Bodies,
    calls: &Calls,
    given: &BTreeSet<Callable>,
    signed: &SignedFiles,
) -> BTreeSet<RefineId> {
    let runs = |own: &Terms| -> BTreeSet<RefineId> {
        let called = own.calls().filter_map(|call| call.callee.callable());
        let reached = called.flat_map(|of| calls.bodies_reached(of));
        let reached = reached.filter_map(|of| Some(bodies.sound(of)?.root().body()));
        (std::iter::once(own).chain(reached))
            .flat_map(Terms::bodies_read)
            .flat_map(|(read, _)| Condition::run_by(read, given, signed))
            .map(|(condition, _)| condition.of)
            .collect()
    };
    let run: BTreeMap<RefineId, BTreeSet<RefineId>> = (bodies.every::<RefineId>())
        .filter_map(|(of, viewed)| Some((of, runs(viewed.opened().ok()?.root().body()))))
        .collect();
    let comes_back = |of: &RefineId| {
        let mut met = BTreeSet::new();
        let mut open = vec![of];
        while let Some(at) = open.pop() {
            for next in run.get(at).into_iter().flatten() {
                if next == of {
                    return true;
                }
                if met.insert(next) {
                    open.push(next);
                }
            }
        }
        false
    };
    run.keys().copied().filter(comes_back).collect()
}

/// Each callable that runs the conditions of the types it is given: std's `declared`, which
/// gives those of the declared values that are of the type, and each whose body, or that of
/// one it calls, ranges over or tests for a type that reads a type parameter, or gives one to
/// `declared`.
pub(crate) fn running_given(
    bodies: &Bodies,
    calls: &Calls,
    signed: &SignedFiles,
    vocab: &Vocab,
) -> BTreeSet<Callable> {
    let symbols = signed.names().symbols();
    let is_declared = |of: FnId| gives_declared(of, vocab);
    let runs = |of: Callable| {
        let body = bodies.sound(of);
        body.is_some_and(|body| {
            let mut read = body.root().body().bodies_read();
            read.any(|(read, _)| match read {
                BodyRead::Each(ty) | BodyRead::Tested(ty) => signed.types().ty(ty).reads_param(),
                BodyRead::Filled(callee, ty) => {
                    callee.fn_id().is_some_and(is_declared) && signed.types().ty(ty).reads_param()
                }
                BodyRead::Call(_)
                | BodyRead::Named(_)
                | BodyRead::Default(_)
                | BodyRead::ByName(_) => false,
            })
        })
    };
    let declared = symbols.every_id().filter_map(FnId::of);
    let declared = declared.filter(|of| is_declared(*of)).map(Callable::Fn);
    (bodies.every::<Callable>())
        .map(|(of, _)| of)
        .filter(|of| !symbols.type_params_of(Generic::from(*of)).is_empty())
        .filter(|of| calls.bodies_reached(*of).any(runs))
        .chain(declared)
        .collect()
}
