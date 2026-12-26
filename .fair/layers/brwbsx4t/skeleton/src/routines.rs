//! What a function's or an effect's own body owes its signature: a
//! function that calls itself passes on the rest of one list parameter,
//! so each call is on a shorter list and the calls end, an effect's rules
//! and calls write only places its `writes` names, and one machine serves
//! each op.

use std::collections::{BTreeMap, BTreeSet};

use crate::codes::OpenCode;
use fair_names::symbols::Callable;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::term::ArgRelation;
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
        todo!()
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
    todo!()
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
    todo!()
}

/// Each call that a rule under an effect or a definition with a `do` says
/// happened, which no call of the list makes.
fn unlisted(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Each definition of the layer whose form its op's `writes` does not
/// allow: a value where the op writes, a frame where it writes nothing, or
/// a frame that writes outside what the op writes. A call through the
/// interface reads the op's `writes`, so a definition writes no more.
fn definitions(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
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
        todo!()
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
    todo!()
}

/// Each function and effect of the layer the design says nothing of, a
/// check of the open kind: what it leaves open, not a fault of its types.
pub(crate) fn silent(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Each op of the interface `provision` states that it leaves unstated:
/// one with no definition, or a definition with no body, rule or attribute.
fn silent_ops(
    provision: Declared<'_, kind::Provision>,
    below_mark: Declared<'_, kind::Record>,
    out: &mut Report<'_, '_>,
) {
    todo!()
}

/// Each function that calls itself, and each effect's rules.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// One call edge inside a recursive strongly connected component.
struct SccEdge {
    from: usize,
    to: usize,
    at: fair_syntax::NodeRef,
    owner: Callable,
    flows: Vec<(usize, usize, ArgRelation)>,
}

impl SccEdge {
    /// Strongest structural relation between parameter `src` of `from` and
    /// argument `dst` of `to`, if any.
    fn relation(&self, src: usize, dst: usize) -> Option<ArgRelation> {
        todo!()
    }
}

/// Checks every recursive strongly connected component of functions and
/// definitions for well-founded structural recursion.
fn check_recursions(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// Checks each active sub-SCC formed by `edges` and reports `Owed::Recursion`
/// on calls that fail structural termination.
fn check_scc(
    n: usize,
    arities: &[usize],
    edges: Vec<SccEdge>,
    decls: &BTreeMap<Callable, Declared<'_, kind::CallableDecl>>,
    out: &mut Report<'_, '_>,
) {
    todo!()
}

fn reaches(n: usize, adj: &[Vec<usize>], start: usize, target: usize) -> bool {
    todo!()
}

/// Whether there exists a per-callable parameter index `chosen[u]` such that
/// every call edge `(u -> v)` in `edges` preserves `chosen[u] >= chosen[v]`
/// structurally and no cycle consists solely of `Equal` edges.
fn scc_terminates(n: usize, arities: &[usize], edges: &[SccEdge]) -> bool {
    todo!()
}

/// The most choices of a parameter one group of functions is tried at.
const MOST_CHOICES: usize = 1 << 14;

/// The functions of a group, each after one that calls it or that it calls,
/// so a choice is held to the ones before it whatever order the design
/// declares them in.
fn joined_order(n: usize, edges: &[SccEdge]) -> Vec<usize> {
    todo!()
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
    todo!()
}

/// Whether the subgraph of `Equal`-only call edges between the functions
/// `chosen` gives a parameter is a DAG.
fn equal_edges_acyclic(edges: &[SccEdge], chosen: &[Option<usize>]) -> bool {
    todo!()
}

fn has_cycle(u: usize, adj: &[Vec<usize>], state: &mut [u8]) -> bool {
    todo!()
}
