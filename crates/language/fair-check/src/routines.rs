//! What a function's or an effect's own body owes its signature: a
//! function that calls itself passes on the rest of one list parameter,
//! so each call is on a shorter list and the calls end, an effect's rules
//! and calls write only places its `writes` names, and one machine serves
//! each op.

use std::collections::{BTreeMap, BTreeSet};

use crate::codes::OpenCode;
use fair_names::symbols::{Group as _, OpId, Routine};
use fair_sema::model::declared::{Declared, kind};
use fair_sema::term::{ArgRelation, RecursionCall};
use fair_types::codes::TypesCode;

use crate::check::Report;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;
use fair_base::{Cited, CitedText, DeclaredCode, NodePath};

/// What the routines check finds, each design name by its path.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Owed {
    /// A call of an effect or a made op inside the body of a law: a law
    /// states a fact, and the call is a step.
    Stepped { law: NodePath, callee: NodePath },
    /// A call an effect or a definition makes, by its `do` or its rules,
    /// that writes a place the caller's `writes` omits.
    Unframed {
        callee: NodePath,
        place: CitedText<Cited>,
    },
    /// A definition of a value, where its op writes: its definition is a
    /// frame.
    Valued { op: NodePath },
    /// A definition of a frame, where its op neither reads `this` nor
    /// writes: its definition is a value.
    Framed { op: NodePath },
    /// A frame that writes a place the op's `writes` omits.
    Outside {
        op: NodePath,
        place: CitedText<Cited>,
    },
    /// An op that several machines of one home could serve.
    Servers {
        op: NodePath,
        machines: Vec<NodePath>,
    },
    /// An effect that writes a var no step of its folder changes.
    Unwritable { var: NodePath },
    /// A call of a function or a definition on itself that passes on no
    /// list's rest.
    Recursion { of: CitedText<Cited> },
    /// A rule of an effect that states an after-value its `writes` omits.
    Writes { place: CitedText<Cited> },
    /// A rule that says a call happened which the `do` of its effect or
    /// definition does not make.
    Unlisted {
        of: CitedText<Cited>,
        callee: NodePath,
    },
}

impl Found for Owed {
    fn code(&self) -> &'static DeclaredCode {
        match self {
            Owed::Stepped { .. } => TypesCode::Law,
            Owed::Unframed { .. }
            | Owed::Valued { .. }
            | Owed::Framed { .. }
            | Owed::Outside { .. }
            | Owed::Unwritable { .. }
            | Owed::Writes { .. } => TypesCode::Writes,
            Owed::Servers { .. } => TypesCode::Servers,
            Owed::Recursion { .. } => TypesCode::Recursion,
            Owed::Unlisted { .. } => TypesCode::Calls,
        }
        .declared()
    }
}

fair_base::words!(Owed: fair_deliver::FindingCites {
    Owed::Stepped { law, callee } => [
        "the law ", cite(law), " calls ", cite(callee),
        ", which a step makes: a law states a fact that holds in one state, so state it over values",
    ],
    Owed::Unframed { callee, place } => [
        "this call of ", cite(callee), " writes ", then(place),
        ", which the `writes` of its caller omits: a caller writes what each call it makes writes",
    ],
    Owed::Valued { op } => [
        cite(op),
        " writes the value that answers it, so its definition is a frame that names what it writes, and gives no value",
    ],
    Owed::Framed { op } => [
        cite(op),
        " neither reads `this` nor writes, so its definition gives a value after `=`, and has no frame",
    ],
    Owed::Outside { op, place } => [
        "this definition writes ", then(place), ", which the `writes` of ", cite(op),
        " omits: a definition writes only what its op writes",
    ],
    Owed::Servers { op, machines } => [
        cite(op), " could be served by each of ", each(machines, " and ", |machine| [cite(machine)]),
        ": give its rules to one machine",
    ],
    Owed::Unwritable { var } => [
        "this effect writes ", cite(var),
        ", which no step changes: an effect writes a field of its machine's instance, a var of its own folder, or a path under a parameter",
    ],
    Owed::Recursion { of } => [
        then(of),
        " recurses here without passing a strictly smaller subterm of a parameter, so the calls need not end",
    ],
    Owed::Writes { place } => [
        "this rule states what ", then(place), " holds after the effect, which its `writes` omits",
    ],
    Owed::Unlisted { of, callee } => [
        "this rule says that ", cite(callee), " was called, and the `do` of ", then(of),
        " does not call it: a rule only states, so list the call in the `do`, where it is made",
    ],
});

/// Each call a step makes inside the body of a law of the design.
fn stepped_laws(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for law in cx.declared_by_design::<kind::Fn>().filter(Declared::is_law) {
        let calls = Declared::<kind::CallableDecl>::from(law).written_calls();
        for (callee, at) in calls.into_iter().filter(|(callee, _)| callee.makes_step()) {
            let said = Owed::Stepped {
                law: law.path(),
                callee: callee.path(),
            };
            out.say((at, Subject::WHOLE), &said);
        }
    }
}

/// Each call an effect or a definition makes, through its `do` or a rule
/// under it, that writes a place its `writes` omits, so a frame read from
/// `writes` alone is whole. Returns each unframed primed place collected in
/// the same walk per rule. A call a rule reads and does not make, as under
/// a negation, and a write a call cannot place, as a bare call's write under
/// its input, raise nothing.
fn frames<'a>(
    cx: &'a Cx<'_>,
    out: &mut Report<'_, '_>,
) -> Vec<fair_sema::model::declared::PrimeOutsideFrame<'a>> {
    let mut primed = Vec::new();
    for doer in cx.declared::<kind::DoerDecl>() {
        let writes = doer.frame_writes();
        for call in writes.calls {
            let at = (call.line(), Subject::node(call.at()));
            for place in call.unframed() {
                let said = Owed::Unframed {
                    callee: call.callee().path(),
                    place: place.said(),
                };
                out.say(at.clone(), &said);
            }
        }
        primed.extend(writes.primed);
    }
    primed
}

/// Each call that a rule under an effect or a definition with a `do` says
/// happened, which no call of the list makes.
fn unlisted(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for doer in cx.declared::<kind::DoerDecl>() {
        for (rule, callee, at) in doer.unlisted_calls() {
            let definition = doer.any().as_kind::<kind::Answer>();
            let said = Owed::Unlisted {
                of: definition.map_or_else(
                    || CitedText::new().cite(doer.path()),
                    |one| Declared::<kind::CallableDecl>::from(one).said(),
                ),
                callee: callee.path(),
            };
            out.say((rule, Subject::node(at)), &said);
        }
    }
}

/// Each definition of the layer whose form its op's `writes` does not
/// allow: a value where the op writes, a frame where it writes nothing, or
/// a frame that writes outside what the op writes. A call through the
/// interface reads the op's `writes`, so a definition writes no more.
fn definitions(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for answer in cx.declared_by_design::<kind::Answer>() {
        let (Some(op), Some(node)) = (answer.op(), answer.at()) else {
            continue;
        };
        let Some(allowed) = op.writes() else {
            continue;
        };
        let at = (node, Subject::WHOLE);
        let valued = Declared::<kind::CallableDecl>::from(answer)
            .view()
            .is_some();
        let doer = Declared::<kind::DoerDecl>::from(answer);
        let framed = doer.view().is_some();
        if op.changes() && valued {
            out.say(at, &Owed::Valued { op: op.path() });
        } else if !op.made() && framed {
            out.say(at, &Owed::Framed { op: op.path() });
        } else if framed {
            let Some(places) = doer.callee().writes().places() else {
                continue;
            };
            for place in places {
                if allowed.frame(&place).kept() {
                    let said = Owed::Outside {
                        op: op.path(),
                        place: place.said(),
                    };
                    out.say(at.clone(), &said);
                }
            }
        }
    }
}

/// A function or an effect the design says nothing of.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Silent {
    /// A function with no definition, no contract and no `via observed`.
    Function { function: NodePath },
    /// An effect with no `reads`, `writes`, `do`, result, rule or attribute.
    Effect { effect: NodePath },
    /// An op of its interface a provision leaves unstated.
    Op {
        interface: NodePath,
        provision: NodePath,
        op: NodePath,
    },
    /// An interface that declares or includes no ops.
    Interface { interface: NodePath },
}

impl Found for Silent {
    fn code(&self) -> &'static DeclaredCode {
        OpenCode::Silent.declared()
    }
}

fair_base::words!(Silent: fair_deliver::FindingCites {
    Silent::Function { function } => [
        cite(function),
        " has no definition, no contract and no `via observed`, so a rule that reads it is not decided: state what it gives",
    ],
    Silent::Effect { effect } => [
        cite(effect),
        " states no reads, writes, calls, result, rule or attribute, so only its name says what it does: state what it does",
    ],
    Silent::Op { interface, provision, op } => [
        "the provision of ", cite(interface), " by ", cite(provision), " states no definition, rule or attribute of ",
        cite(op), ", so a call of it on such a value reads the op's rules alone: define it",
    ],
    Silent::Interface { interface } => [
        cite(interface),
        " declares no ops and includes no interface, so only its name says what it asks: declare its ops",
    ],
});

/// Each effect's or inherent op's write of a var of another folder.
fn unwritable(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    for effect in cx.declared::<kind::Effect>() {
        let Some(node) = effect.at() else {
            continue;
        };
        let home = effect.module();
        for (var, at) in effect.written_vars() {
            if var.module() != home {
                let at = (node, Subject::node(at));
                out.say(at, &Owed::Unwritable { var: var.path() });
            }
        }
    }
    for method in cx.declared::<kind::Method>() {
        let Some(node) = method.at() else {
            continue;
        };
        let home = method.module();
        for (var, at) in method.written_vars() {
            if var.module() != home {
                let at = (node, Subject::node(at));
                out.say(at, &Owed::Unwritable { var: var.path() });
            }
        }
    }
}

/// Each function and effect of the layer the design says nothing of, a
/// check of the open kind: what it leaves open, not a fault of its types.
pub(crate) fn silent(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let observed_mark = cx.observed_mark();
    let below_mark = cx.roles().below_attr;
    // What a fact speaks of is not silent.
    let told = cx.model().stated_outside();
    for function in cx.declared::<kind::Fn>() {
        if function.carries(below_mark) || told.contains(&function.sym()) {
            continue;
        }
        let defined = Declared::<kind::CallableDecl>::from(function)
            .view()
            .is_some()
            && !function.is_unconstrained_free();
        let routine = Declared::<kind::RoutineDecl>::from(function);
        if !defined
            && !observed_mark.is_some_and(|mark| function.carries(mark))
            && !routine.has_nontrivial_rule()
        {
            let Some(node) = function.at() else {
                continue;
            };
            let function = function.path();
            out.say((node, Subject::WHOLE), &Silent::Function { function });
        }
    }
    for method in cx.declared::<kind::Method>() {
        if method.carries(below_mark) {
            continue;
        }
        let defined = Declared::<kind::CallableDecl>::from(method)
            .view()
            .is_some()
            && !method.is_unconstrained_free();
        let routine = Declared::<kind::RoutineDecl>::from(method);
        let stated = if method.is_framed() {
            method.frames() || method.attrs().next().is_some() || routine.has_nontrivial_rule()
        } else {
            defined
                || observed_mark.is_some_and(|mark| method.carries(mark))
                || routine.has_nontrivial_rule()
        };
        if !stated {
            let Some(node) = method.at() else {
                continue;
            };
            let function = method.path();
            out.say((node, Subject::WHOLE), &Silent::Function { function });
        }
    }
    for effect in cx.declared::<kind::Effect>() {
        let Some(gives) = effect.gives() else {
            continue;
        };
        let routine = Declared::<kind::RoutineDecl>::from(effect);
        if !effect.frames()
            && effect.attrs().next().is_none()
            && !gives
            && !routine.has_nontrivial_rule()
        {
            let Some(node) = effect.at() else {
                continue;
            };
            let effect = effect.path();
            out.say((node, Subject::WHOLE), &Silent::Effect { effect });
        }
    }
    for provision in cx.declared::<kind::Provision>() {
        silent_ops(provision, below_mark, out);
    }
    for interface in cx.declared::<kind::Interface>() {
        if interface.carries(below_mark) || interface.has_ops() {
            continue;
        }
        let Some(node) = interface.at() else {
            continue;
        };
        let interface = interface.path();
        out.say((node, Subject::WHOLE), &Silent::Interface { interface });
    }
}

/// Each op of the interface `provision` states that it leaves unstated:
/// one with no definition, or a definition with no body, rule or attribute.
fn silent_ops(
    provision: Declared<'_, kind::Provision>,
    below_mark: Declared<'_, kind::Record>,
    out: &mut Report<'_, '_>,
) {
    for (op, answer) in provision.ops() {
        if op.carries(below_mark) {
            continue;
        }
        let stated = answer.is_some_and(|answer| {
            (answer.states()
                && !Declared::<kind::CallableDecl>::from(answer).is_unconstrained_free())
                || answer.attrs().next().is_some()
                || Declared::<kind::RoutineDecl>::from(answer).has_nontrivial_rule()
        });
        if !stated {
            let Some(node) = answer.map_or_else(|| provision.at(), |one| one.at()) else {
                continue;
            };
            let said = Silent::Op {
                interface: op.above().map_or_else(|| op.path(), |above| above.path()),
                provision: (provision.above())
                    .map_or_else(|| provision.path(), |above| above.path()),
                op: op.path(),
            };
            out.say((node, Subject::WHOLE), &said);
        }
    }
}

/// Each function that calls itself, and each effect's rules.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    unwritable(cx, out);
    definitions(cx, out);
    let primed = frames(cx, out);
    unlisted(cx, out);
    stepped_laws(cx, out);

    for (op, machines) in cx.ambiguous_ops() {
        let Some(node) = op.at() else {
            continue;
        };
        let machines = machines.iter().map(Declared::path).collect();
        out.say(
            (node, Subject::WHOLE),
            &Owed::Servers {
                op: op.path(),
                machines,
            },
        );
    }
    check_recursions(cx, out);
    for prime in primed {
        let place = prime.place().said();
        out.say(
            (prime.rule(), Subject::node(prime.at())),
            &Owed::Writes { place },
        );
    }
}

/// One call edge inside a recursive strongly connected component.
struct SccEdge {
    from: usize,
    to: usize,
    at: fair_syntax::NodeRef,
    owner: Routine,
    flows: Vec<(usize, usize, ArgRelation)>,
}

impl SccEdge {
    /// Strongest structural relation between parameter `src` of `from` and
    /// argument `dst` of `to`, if any.
    fn relation(&self, src: usize, dst: usize) -> Option<ArgRelation> {
        let mut found = None;
        for &(s, d, rel) in &self.flows {
            if s == src && d == dst {
                if rel == ArgRelation::Strict {
                    return Some(ArgRelation::Strict);
                }
                found = Some(ArgRelation::Equal);
            }
        }
        found
    }
}

/// A call one routine makes of another, with how its arguments flow.
struct Leads {
    from: Routine,
    to: Routine,
    call: RecursionCall,
}

impl Leads {
    /// Whether an effect or a framed inherent op calls another by its name.
    fn is_by_effects(&self) -> bool {
        let steps = |of| matches!(of, Routine::Effect(_) | Routine::Method(_));
        self.call.callee.makes_step() && steps(self.from) && steps(self.to)
    }
}

/// The routines that a cycle of `calls`, each from one to another, passes
/// through or that lie between two cycles.
fn around_cycles(calls: impl Iterator<Item = (Routine, Routine)>) -> BTreeSet<Routine> {
    let mut left: Vec<(Routine, Routine)> = calls.collect();
    loop {
        let callers: BTreeSet<Routine> = left.iter().map(|(from, _)| *from).collect();
        let called: BTreeSet<Routine> = left.iter().map(|(_, to)| *to).collect();
        let before = left.len();
        left.retain(|(from, to)| called.contains(from) && callers.contains(to));
        if left.len() == before {
            return callers;
        }
    }
}

/// Checks that each cycle of calls between functions, effects and definitions
/// passes a part of a parameter on. A call of an op on a value of its interface
/// leads to the definition of each provider.
fn check_recursions(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    let functions = (cx.declared::<kind::Fn>()).map(Declared::<kind::RoutineDecl>::from);
    let effects = (cx.declared_by_design::<kind::Effect>()).map(Declared::from);
    let answers = (cx.declared_by_design::<kind::Answer>()).map(Declared::from);
    let methods = (cx.declared_by_design::<kind::Method>()).map(Declared::from);
    let routines = functions.chain(effects).chain(answers).chain(methods);
    let decls: BTreeMap<Routine, Declared<'_, kind::RoutineDecl>> =
        routines.map(|one| (one.id(), one)).collect();
    let mut provided: BTreeMap<OpId, Vec<Routine>> = BTreeMap::new();
    for answer in cx.declared_by_design::<kind::Answer>() {
        if let Some(op) = answer.op() {
            let of = Routine::Answer(answer.id());
            provided.entry(op.id()).or_default().push(of);
        }
    }
    let mut arities = BTreeMap::new();
    let mut calls = Vec::new();
    for (&from, decl) in &decls {
        let (arity, made) = decl.recursion_calls();
        arities.insert(from, arity);
        for call in made {
            let to = match call.callee.of_any_provider() {
                Some(op) => provided.get(&op).cloned().unwrap_or_default(),
                None => Routine::of(call.callee.symbol()).into_iter().collect(),
            };
            calls.extend(to.into_iter().map(|to| {
                let call = call.clone();
                Leads { from, to, call }
            }));
        }
    }
    // A cycle of effects alone is an error where the calls are read.
    let by_effects = calls.iter().filter(|one| one.is_by_effects());
    let said = around_cycles(by_effects.map(|one| (one.from, one.to)));
    calls
        .retain(|one| !(one.is_by_effects() && said.contains(&one.from) && said.contains(&one.to)));
    let members = around_cycles(calls.iter().map(|one| (one.from, one.to)));
    let index: BTreeMap<Routine, usize> = members.iter().copied().zip(0..).collect();
    let arities: Vec<usize> = members.iter().map(|of| arities[of]).collect();
    let edges = calls.into_iter().filter_map(|one| {
        Some(SccEdge {
            from: *index.get(&one.from)?,
            to: *index.get(&one.to)?,
            at: one.call.at,
            owner: one.from,
            flows: one.call.flows,
        })
    });
    check_scc(members.len(), &arities, edges.collect(), &decls, out);
}

/// Checks each active sub-SCC formed by `edges` and reports `Owed::Recursion`
/// on calls that fail structural termination.
fn check_scc(
    n: usize,
    arities: &[usize],
    edges: Vec<SccEdge>,
    decls: &BTreeMap<Routine, Declared<'_, kind::RoutineDecl>>,
    out: &mut Report<'_, '_>,
) {
    let mut adj = vec![Vec::new(); n];
    for e in &edges {
        adj[e.from].push(e.to);
    }
    let cyclic_edges: Vec<SccEdge> = edges
        .into_iter()
        .filter(|e| e.from == e.to || reaches(n, &adj, e.to, e.from))
        .collect();
    if cyclic_edges.is_empty() {
        return;
    }
    let mut active_adj = vec![Vec::new(); n];
    for e in &cyclic_edges {
        active_adj[e.from].push(e.to);
    }
    let mut visited = vec![false; n];
    for start in 0..n {
        if visited[start] || active_adj[start].is_empty() {
            continue;
        }
        let mut sub_nodes = Vec::new();
        for (other, seen) in visited.iter_mut().enumerate() {
            if other == start
                || (reaches(n, &active_adj, start, other) && reaches(n, &active_adj, other, start))
            {
                *seen = true;
                sub_nodes.push(other);
            }
        }
        let sub_index: BTreeMap<usize, usize> = sub_nodes
            .iter()
            .enumerate()
            .map(|(i, &old)| (old, i))
            .collect();
        let sub_arities: Vec<usize> = sub_nodes.iter().map(|&old| arities[old]).collect();
        let sub_edges: Vec<SccEdge> = cyclic_edges
            .iter()
            .filter_map(|e| {
                let (&from, &to) = (sub_index.get(&e.from)?, sub_index.get(&e.to)?);
                Some(SccEdge {
                    from,
                    to,
                    at: e.at,
                    owner: e.owner,
                    flows: e.flows.clone(),
                })
            })
            .collect();
        if sub_edges.is_empty() || scc_terminates(sub_nodes.len(), &sub_arities, &sub_edges) {
            continue;
        }
        let bad: Vec<&SccEdge> = if sub_nodes.len() == 1 {
            let non_strict: Vec<&SccEdge> = sub_edges
                .iter()
                .filter(|e| {
                    !e.flows
                        .iter()
                        .any(|&(src, dst, rel)| src == dst && rel == ArgRelation::Strict)
                })
                .collect();
            if non_strict.is_empty() {
                sub_edges.iter().collect()
            } else {
                non_strict
            }
        } else {
            let non_strict: Vec<&SccEdge> = sub_edges
                .iter()
                .filter(|e| {
                    !e.flows
                        .iter()
                        .any(|&(_, _, rel)| rel == ArgRelation::Strict)
                })
                .collect();
            if non_strict.is_empty() {
                sub_edges.iter().collect()
            } else {
                non_strict
            }
        };
        for edge in bad {
            if let Some(decl) = decls.get(&edge.owner) {
                let of = decl.said();
                out.say((edge.at, Subject::WHOLE), &Owed::Recursion { of });
            }
        }
    }
}

fn reaches(n: usize, adj: &[Vec<usize>], start: usize, target: usize) -> bool {
    let mut seen = vec![false; n];
    let mut stack = vec![start];
    while let Some(u) = stack.pop() {
        if u == target {
            return true;
        }
        if seen[u] {
            continue;
        }
        seen[u] = true;
        for &v in &adj[u] {
            if !seen[v] {
                stack.push(v);
            }
        }
    }
    false
}

/// Whether there exists a per-callable parameter index `chosen[u]` such that
/// every call edge `(u -> v)` in `edges` preserves `chosen[u] >= chosen[v]`
/// structurally and no cycle consists solely of `Equal` edges.
fn scc_terminates(n: usize, arities: &[usize], edges: &[SccEdge]) -> bool {
    let mut candidates: Vec<Vec<usize>> = Vec::with_capacity(n);
    for (u, &arity) in arities.iter().enumerate() {
        let mut cands = Vec::new();
        for p in 0..arity {
            let covers_all = edges
                .iter()
                .filter(|e| e.from == u)
                .all(|e| e.flows.iter().any(|&(src, _, _)| src == p));
            if covers_all {
                cands.push(p);
            }
        }
        if cands.is_empty() {
            return false;
        }
        candidates.push(cands);
    }
    // A parameter that some call hands nothing on from, or takes nothing for,
    // is no choice, whatever the others are.
    loop {
        let before: usize = candidates.iter().map(Vec::len).sum();
        for e in edges {
            let to = candidates[e.to].clone();
            candidates[e.from].retain(|&p| to.iter().any(|&q| e.relation(p, q).is_some()));
            let from = candidates[e.from].clone();
            candidates[e.to].retain(|&q| from.iter().any(|&p| e.relation(p, q).is_some()));
        }
        if candidates.iter().any(Vec::is_empty) {
            return false;
        }
        if candidates.iter().map(Vec::len).sum::<usize>() == before {
            break;
        }
    }
    let order = joined_order(n, edges);
    let mut chosen = vec![None; n];
    let mut budget = MOST_CHOICES;
    assign_params(&order, &candidates, edges, &mut chosen, &mut budget)
}

/// The most choices of a parameter one group of functions is tried at.
const MOST_CHOICES: usize = 1 << 14;

/// The functions of a group, each after one that calls it or that it calls,
/// so a choice is held to the ones before it whatever order the design
/// declares them in.
fn joined_order(n: usize, edges: &[SccEdge]) -> Vec<usize> {
    let mut order = Vec::with_capacity(n);
    for start in 0..n {
        if order.contains(&start) {
            continue;
        }
        let mut at = order.len();
        order.push(start);
        while let Some(&u) = order.get(at) {
            at += 1;
            for e in edges {
                for (one, other) in [(e.from, e.to), (e.to, e.from)] {
                    if one == u && !order.contains(&other) {
                        order.push(other);
                    }
                }
            }
        }
    }
    order
}

/// Whether the functions of `order` can each be given one of their
/// `candidates` beside those `chosen`.
fn assign_params(
    order: &[usize],
    candidates: &[Vec<usize>],
    edges: &[SccEdge],
    chosen: &mut [Option<usize>],
    budget: &mut usize,
) -> bool {
    let Some((&u, rest)) = order.split_first() else {
        return true;
    };
    for &p in &candidates[u] {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        chosen[u] = Some(p);
        let ok = edges.iter().filter(|e| e.from == u || e.to == u).all(|e| {
            match (chosen[e.from], chosen[e.to]) {
                (Some(from), Some(to)) => e.relation(from, to).is_some(),
                (None, _) | (_, None) => true,
            }
        });
        if ok
            && equal_edges_acyclic(edges, chosen)
            && assign_params(rest, candidates, edges, chosen, budget)
        {
            return true;
        }
    }
    chosen[u] = None;
    false
}

/// Whether the subgraph of `Equal`-only call edges between the functions
/// `chosen` gives a parameter is a DAG.
fn equal_edges_acyclic(edges: &[SccEdge], chosen: &[Option<usize>]) -> bool {
    let n = chosen.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in edges {
        if let (Some(from), Some(to)) = (chosen[e.from], chosen[e.to])
            && e.relation(from, to) == Some(ArgRelation::Equal)
        {
            adj[e.from].push(e.to);
        }
    }
    let mut state = vec![0u8; n];
    for start in 0..n {
        if state[start] != 0 {
            continue;
        }
        if has_cycle(start, &adj, &mut state) {
            return false;
        }
    }
    true
}

fn has_cycle(u: usize, adj: &[Vec<usize>], state: &mut [u8]) -> bool {
    state[u] = 1;
    for &v in &adj[u] {
        if state[v] == 1 || (state[v] == 0 && has_cycle(v, adj, state)) {
            return true;
        }
    }
    state[u] = 2;
    false
}
