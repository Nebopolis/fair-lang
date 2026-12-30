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

/// What each caller calls, with where.
pub(crate) type CallsMade = BTreeMap<Caller, Vec<(Caller, Span)>>;

/// One layer's calls: what each caller of the layer calls, with where,
/// and each set of effects that call each other, an error.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct CallEdges {
    calls: CallsMade,
    /// Of `calls`, those a function's or a definition's body makes, which
    /// give its value, and no rule or attribute under it.
    giving: CallsMade,
    loops: Vec<Reported>,
}

/// The calls of the bodies of functions and definitions alone.
struct BodyCalls<'c>(&'c Calls);

impl Graph for BodyCalls<'_> {
    type Node = Caller;

    fn next(&self, node: Caller) -> impl Iterator<Item = (Caller, Span)> {
        let layers = self.0.0.layers();
        let own = layers.filter_map(move |layer| layer.giving.get(&node));
        own.flatten().copied()
    }
}

/// Whether `of` reaches itself in `graph`.
fn on_cycle<G: Graph>(graph: &G, of: G::Node) -> bool {
    graph
        .next(of)
        .any(|(next, _)| next == of || graph.reach(next).contains(&of))
}

/// The calls between stepped doers (effects and framed inherent ops): a
/// stepped doer that reaches itself makes a step that never ends.
struct EffectCalls<'c>(&'c Calls, &'c SignedFiles);

impl EffectCalls<'_> {
    /// Whether `sym` is a stepped doer (`effect` or framed inherent `op`).
    fn stepped(&self, sym: Sym) -> Option<Doer> {
        if let Some(effect) = EffectId::of(sym) {
            return Some(Doer::Effect(effect));
        }
        if let Some(method) = MethodId::of(sym)
            && self.1.sigs().of(method).is_ok_and(|sig| sig.framed)
        {
            return Some(Doer::Method(method));
        }
        None
    }
}

impl Graph for EffectCalls<'_> {
    type Node = Doer;

    fn next(&self, node: Doer) -> impl Iterator<Item = (Doer, Span)> {
        let next = self.0.next(Caller::Body(Routine::from(node)));
        next.filter_map(|(to, at)| Some((self.stepped(to.symbol())?, at)))
    }
}

impl Cycles for EffectCalls<'_> {
    const CODE: ErrorCode = error_code!(TypesCode::Recursion);

    fn says(&self, cycle: &[Doer]) -> CitedText<Cited> {
        let symbols: &Symbols = self.1.names().symbols();
        CitedText::new()
            .text("the effects call each other, so a step that calls one never ends: ")
            .then(&said(cycle, symbols))
    }
}

impl NoIds for CallEdges {}

/// The call graph of a layer and of std under it.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
pub(crate) struct Calls(Layered<CallEdges>);

impl Graph for Calls {
    type Node = Caller;

    fn next(&self, node: Caller) -> impl Iterator<Item = (Caller, Span)> {
        let own = self
            .0
            .layers()
            .filter_map(move |layer| layer.calls.get(&node));
        own.flatten().copied()
    }
}

impl Calls {
    /// Every caller and routine `from` reaches through calls, `from` first.
    #[must_use]
    pub(crate) fn reach(&self, from: Caller) -> Vec<Caller> {
        Graph::reach(self, from)
    }

    /// Each function `from` reaches through calls, `from` first.
    pub(crate) fn functions_reached(&self, from: FnId) -> impl Iterator<Item = FnId> + '_ {
        let reached = self.reach(Caller::Body(Routine::Fn(from))).into_iter();
        reached.filter_map(|caller| FnId::of(caller.symbol()))
    }

    /// Each callable (`fn`, inherent `op`, or `provides` answer) `from` reaches
    /// through calls, `from` first.
    pub(crate) fn callables_reached(&self, from: Callable) -> impl Iterator<Item = Callable> + '_ {
        let reached = self.reach(Caller::Body(Routine::from(from))).into_iter();
        reached.filter_map(|caller| Callable::of(caller.symbol()))
    }

    /// Each callable whose body the value of `from` rests on, `from` first: what its
    /// body calls and what those bodies do, and nothing that a rule alone calls.
    pub(crate) fn bodies_reached(&self, from: Callable) -> impl Iterator<Item = Callable> + '_ {
        let reached = BodyCalls(self).reach(Caller::Body(Routine::from(from)));
        (reached.into_iter()).filter_map(|caller| Callable::of(caller.symbol()))
    }

    /// Whether `of` reaches itself through calls.
    #[must_use]
    pub(crate) fn on_cycle(&self, of: Caller) -> bool {
        on_cycle(self, of)
    }

    /// Whether the body of `of` comes back to `of` through the bodies it
    /// calls, or a rule under `of` calls it by name. A rule under `of` that
    /// calls one of its callers is neither.
    #[must_use]
    pub(crate) fn calls_itself(&self, of: Callable) -> bool {
        let itself = Caller::Body(Routine::from(of));
        self.comes_back(of) || self.next(itself).any(|(next, _)| next == itself)
    }

    /// Whether the body of `of` comes back to `of` through the bodies it calls.
    #[must_use]
    pub(crate) fn comes_back(&self, of: Callable) -> bool {
        on_cycle(&BodyCalls(self), Caller::Body(Routine::from(of)))
    }

    /// Every callable mutually reachable with `of` through the bodies they call
    /// (including `of` itself; empty when its body does not come back to it).
    #[must_use]
    pub(crate) fn recursion_scc(&self, of: Callable) -> BTreeSet<Callable> {
        if !self.comes_back(of) {
            return BTreeSet::new();
        }
        let start = Caller::Body(Routine::from(of));
        let bodies = BodyCalls(self);
        let mut scc = BTreeSet::new();
        for node in bodies.reach(start) {
            let Caller::Body(routine) = node else {
                continue;
            };
            let Some(callable) = Callable::of(routine.symbol()) else {
                continue;
            };
            if node == start || bodies.reach(node).contains(&start) {
                scc.insert(callable);
            }
        }
        scc
    }

    /// What `from` calls itself, each once, in the order written.
    #[must_use]
    pub(crate) fn callees(&self, from: Caller) -> Vec<Caller> {
        let mut out: Vec<Caller> = Vec::new();
        for (callee, _) in self.next(from) {
            if !out.contains(&callee) {
                out.push(callee);
            }
        }
        out
    }

    /// Each caller of this layer's own lines.
    pub(crate) fn callers(&self) -> impl Iterator<Item = Caller> + '_ {
        self.0.own().calls.keys().copied()
    }

    /// The calls of a layer's elaborated bodies over `calls`, std's: what
    /// each caller's `Call` terms call, with where, and of those the ones
    /// `giving` a function's or a definition's value.
    pub(crate) fn typed(
        mut calls: Calls,
        (made, giving): (CallsMade, CallsMade),
        signed: &SignedFiles,
    ) -> Calls {
        calls.0.own_mut().giving = giving;
        let edges = &mut calls.0.own_mut().calls;
        *edges = made;
        for list in edges.values_mut() {
            list.sort_by_key(|(callee, at)| (*at, *callee));
            list.dedup();
        }
        let graph = EffectCalls(&calls, signed);
        let doers: Vec<Doer> = calls
            .callers()
            .filter_map(|caller| graph.stepped(caller.symbol()))
            .collect();
        let loops = graph.cycles(doers);
        calls.0.own_mut().loops = loops.into_iter().map(|(_, why)| why).collect();
        calls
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
        let mut calls = calls;
        let edges = &mut calls.0.own_mut().calls;
        let scopes = signed.names().scopes();
        let caller = |scope: ScopeId| scopes.enclosing::<Caller>(scope);
        let mut add = |from: Caller, to: Sym, at: Span| {
            // No name resolves to a definition, which is declared unnamed.
            let Some(to) = Routine::of(to) else {
                return;
            };
            edges.entry(from).or_default().push((Caller::Body(to), at));
        };
        let tables = signed.names();
        for head in heads {
            let CallHead { path, scope, bare } = head;
            let Some(from) = caller(scope) else {
                continue;
            };
            if bare {
                // A function of no parameters is called by its bare expression name alone.
                let node = path.at();
                if let Some(to) = tables.alone_at(node)
                    && let Some(fn_id) = FnId::of(to)
                    && signed
                        .sigs()
                        .of(fn_id)
                        .is_ok_and(|sig| sig.params.is_empty())
                {
                    add(from, to, files.span(node));
                }
            } else if let Resolution::Is(to) = tables.resolve_path(scope, &path, Wants::Any) {
                add(from, to, files.span(path.at()));
            }
        }
        for list in edges.values_mut() {
            list.sort_by_key(|(callee, at)| (*at, *callee));
            list.dedup();
        }
        calls
    }
}

impl Caller {
    /// The routine a call of `callee` calls, where it calls a function or
    /// an effect.
    pub(crate) fn called(callee: fair_terms::Callee) -> Option<Caller> {
        callee.body().map(Caller::Body)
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
        let mut reach = PreCalls::default();
        let callers: Vec<Caller> = calls.callers().collect();
        for from in &callers {
            for to in calls.callees(*from) {
                if let Caller::Body(to) = to {
                    reach.by.entry(to).or_default();
                }
            }
        }
        for from in callers {
            for reached in calls.reach(from) {
                if let Caller::Body(routine) = reached
                    && reached != from
                {
                    reach.by.entry(routine).or_default().insert(from);
                }
            }
        }
        reach
    }

    /// Each routine reached by at least one call, with the machines that
    /// reach it and the one component every caller stands in, if all agree.
    pub fn reached<'a>(&'a self, names: &'a DeclaredFiles) -> impl Iterator<Item = ReachedBy> + 'a {
        self.by.iter().map(move |(routine, froms)| {
            let machines = froms
                .iter()
                .filter_map(|from| match *from {
                    Caller::Machine(of) => Some(of),
                    Caller::Body(_) | Caller::Component(_) => None,
                })
                .collect();
            let components: BTreeSet<ComponentId> = froms
                .iter()
                .filter_map(|from| component_within(names, *from))
                .collect();
            let component = match components.len() {
                1 => components.first().copied(),
                _ => None,
            };
            ReachedBy {
                routine: *routine,
                machines,
                component,
            }
        })
    }
}

fn component_within(names: &DeclaredFiles, from: Caller) -> Option<ComponentId> {
    match from {
        Caller::Machine(machine) => names.machine_component(machine),
        Caller::Body(routine) => names.symbols().component_of(routine),
        Caller::Component(component) => Some(component),
    }
}
