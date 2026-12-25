//! The one call graph: what each machine, component, effect and function
//! calls, read from the `Call` terms of the elaborated bodies. The flows,
//! the frames and the checks of runs read it. Before any expression is
//! typed, the same graph read by name gives the reach that picks the
//! instance a routine's body reads.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::{Diagnosed, ErrorCode, Reported, Span, error_code};
use fair_names::cycle::{Cycles, Graph, said};
use fair_names::declare::CallHead;
use fair_names::layer::{DeclaredFiles, Files};
use fair_names::scope::{Resolution, ScopeId, Wants};
use fair_names::symbols::{
    Callable, ComponentId, Doer, EffectId, FnId, Group, MachineId, MethodId, Routine, Sym, Symbols,
};
use fair_types::codes::TypesCode;

use fair_core_ids::{Layered, NoIds};
use fair_lang_derive::{Group, Layers};
use fair_types::SignedFiles;

/// One layer's calls: what each caller of the layer calls, with where,
/// and each set of effects that call each other, an error.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct CallEdges {
    calls: BTreeMap<Caller, Vec<(Caller, Span)>>,
    loops: Vec<Reported>,
}

/// The calls between stepped doers (effects and framed inherent ops): a
/// stepped doer that reaches itself makes a step that never ends.
struct EffectCalls<'c>(&'c Calls, &'c SignedFiles);

impl EffectCalls<'_> {
    /// Whether `sym` is a stepped doer (`effect` or framed inherent `op`).
    fn stepped(&self, sym: Sym) -> Option<Doer> {
        todo!()
    }
}

impl Graph for EffectCalls<'_> {
    type Node = Doer;

    fn next(&self, node: Doer) -> impl Iterator<Item = (Doer, Span)> {
        todo!()
    }
}

impl Cycles for EffectCalls<'_> {
    const CODE: ErrorCode = error_code!(TypesCode::Recursion);

    fn says(&self, cycle: &[Doer]) -> CitedText<Cited> {
        todo!()
    }
}

impl NoIds for CallEdges {}

/// The call graph of a layer and of std under it.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
pub(crate) struct Calls(Layered<CallEdges>);

impl Graph for Calls {
    type Node = Caller;

    fn next(&self, node: Caller) -> impl Iterator<Item = (Caller, Span)> {
        todo!()
    }
}

impl Calls {
    /// Every caller and routine `from` reaches through calls, `from` first.
    #[must_use]
    pub(crate) fn reach(&self, from: Caller) -> Vec<Caller> {
        todo!()
    }

    /// Each function `from` reaches through calls, `from` first.
    pub(crate) fn functions_reached(&self, from: FnId) -> impl Iterator<Item = FnId> + '_ {
        todo!()
    }

    /// Each callable (`fn`, inherent `op`, or `provides` answer) `from` reaches
    /// through calls, `from` first.
    pub(crate) fn callables_reached(&self, from: Callable) -> impl Iterator<Item = Callable> + '_ {
        todo!()
    }

    /// Whether `of` reaches itself through calls.
    #[must_use]
    pub(crate) fn on_cycle(&self, of: Caller) -> bool {
        todo!()
    }

    /// Every callable mutually reachable with `of` through calls (including
    /// `of` itself when `of` lies on a call cycle; empty when `of` is acyclic).
    #[must_use]
    pub(crate) fn recursion_scc(&self, of: Callable) -> BTreeSet<Callable> {
        todo!()
    }

    /// What `from` calls itself, each once, in the order written.
    #[must_use]
    pub(crate) fn callees(&self, from: Caller) -> Vec<Caller> {
        todo!()
    }

    /// Each caller of this layer's own lines.
    pub(crate) fn callers(&self) -> impl Iterator<Item = Caller> + '_ {
        todo!()
    }

    /// The calls of a layer's elaborated bodies over `calls`, std's: what
    /// each caller's `Call` terms call, with where.
    pub(crate) fn typed(
        mut calls: Calls,
        made: BTreeMap<Caller, Vec<(Caller, Span)>>,
        signed: &SignedFiles,
    ) -> Calls {
        todo!()
    }

    /// The calls of `signed`'s own lines by name, before any expression is
    /// typed, over `calls`, std's: each path `heads` names a call by, in an
    /// expression or a `do` list, and each name of a function, which one of
    /// no parameters is called by alone. It is the reach that picks the
    /// instance a routine's body reads, and is read for nothing else.
    pub(crate) fn named(
        files: &Files,
        signed: &SignedFiles,
        heads: Vec<CallHead>,
        calls: Calls,
    ) -> Calls {
        todo!()
    }
}

impl Caller {
    /// The routine a call of `callee` calls, where it calls a function or
    /// an effect.
    pub(crate) fn called(callee: fair_terms::Callee) -> Option<Caller> {
        todo!()
    }
}

/// What makes calls: a machine, by its transitions and rules, the body
/// of an effect, a function or a definition, or a component, by its rules.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Group)]
pub(crate) enum Caller {
    /// A transition or a rule of this machine.
    Machine(MachineId),
    /// The expressions of this effect, function or definition.
    Body(Routine),
    /// A rule of this component under no machine.
    Component(ComponentId),
}

/// Which machines and components reach each routine through calls by name,
/// before any expression is elaborated.
#[derive(Debug, Default)]
pub struct PreCalls {
    by: BTreeMap<Routine, BTreeSet<Caller>>,
}

/// The callers reaching one routine before elaboration: the machines that
/// reach it and the one component every caller stands in, if all agree.
#[derive(Clone, Debug)]
pub struct ReachedBy {
    /// The routine reached.
    pub routine: Routine,
    /// Each machine that reaches it through calls.
    pub machines: Box<[MachineId]>,
    /// The one component every caller reaching it stands in, if all agree.
    pub component: Option<ComponentId>,
}

impl PreCalls {
    /// Builds pre-elaboration reachability over `calls`.
    pub(crate) fn of(calls: &Calls) -> PreCalls {
        todo!()
    }

    /// Each routine reached by at least one call, with the machines that
    /// reach it and the one component every caller stands in, if all agree.
    pub fn reached<'a>(&'a self, names: &'a DeclaredFiles) -> impl Iterator<Item = ReachedBy> + 'a {
        todo!()
    }
}

fn component_within(names: &DeclaredFiles, from: Caller) -> Option<ComponentId> {
    todo!()
}
