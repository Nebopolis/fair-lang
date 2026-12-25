//! The surface check: each command of a `cli.program`, op `via http.route`,
//! record `via http.headers` and result variant `via http.status` against
//! what a program or a client reads of it, over how fair-sema answers each
//! is written.

use crate::check::Report;
use crate::codes::SurfaceCode;
use crate::finding::Found;
use crate::layer::Cx;
use crate::within::Subject;
use fair_base::{DeclaredCode, NodePath};
use fair_interp::eval::Eval;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::surface::{
    Argument, Header, HeaderName, HttpRoute, OptionSpelling, Placement, Program, RouteField,
};
use fair_syntax::NodeRef;

/// What the surface check finds, each design name by its path. Every fault
/// is an error.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Fault {
    /// Two arguments of one command written as one option.
    Clash {
        written: OptionSpelling,
        first: NodePath,
        again: NodePath,
    },
    /// A field `via cli.group` whose type holds no record.
    Ungrouped,
    /// A positional argument after one that may be left out or is a list.
    Order { after: NodePath },
    /// A positional argument among a program's options.
    Global,
    /// An argument that takes an environment variable's value and is written
    /// once for each element or entry.
    RepeatedEnv,
    /// Two arguments of one command that take one environment variable.
    SharedEnv {
        variable: String,
        first: NodePath,
        again: NodePath,
    },
    /// Two headers of one request written under one name.
    HeaderClash {
        written: HeaderName,
        first: NodePath,
        again: NodePath,
    },
    /// A field of a record `via http.headers` that a mark puts in the query
    /// or the body.
    Unheaded,
    /// An `http.headers` that no request carries.
    Unsent,
    /// A header whose type is a record or a map.
    HeaderShape,
    /// A query parameter that is also a hole of its op's route.
    QueryHole { op: NodePath },
    /// A query parameter whose type is a record or a map.
    QueryShape,
    /// A field that is the whole body beside another field of that body.
    SharedBody { beside: NodePath, holder: NodePath },
    /// A field left for the body of a get or delete route.
    Bodiless { op: NodePath },
    /// A result variant that carries a field at a status with no body.
    Empty { code: i64 },
}

impl Found for Fault {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }
}

fair_base::words!(Fault: fair_deliver::FindingCites {
    Fault::Clash { written, first, again } => [
        "this command writes ", text(written), " for ", cite(first), " and for ", cite(again),
        ": give one of them another name, or make a group via cli.group { prefixed = true }",
    ],
    Fault::Ungrouped => [
        "this field is via cli.group and holds no record, so it has no arguments to hold",
    ],
    Fault::Order { after } => [
        "this positional argument comes after ", cite(after),
        ", which may be left out or takes a list, so no program can tell them apart: put it first",
    ],
    Fault::Global => [
        "this positional argument is among the options every command takes, which stand before or after any command's words",
    ],
    Fault::RepeatedEnv => [
        "this argument is written once for each element or entry, and an environment variable holds one value, which no one way splits",
    ],
    Fault::SharedEnv { variable, first, again } => [
        "this command takes the environment variable ", text(variable), " for ", cite(first), " and for ", cite(again),
        ": give one of them another variable",
    ],
    Fault::HeaderClash { written, first, again } => [
        "this request writes the header ", text(written), " for ", cite(first), " and for ", cite(again),
        ": give one of them another name via http.header { name }",
    ],
    Fault::Unheaded => [
        "this field is among the headers via http.headers that every call carries, and its mark puts it in the query or the body: drop the mark, or make it a field of each op's input",
    ],
    Fault::Unsent => [
        "no request carries these headers: http.headers stands on an interface via http.service or on a flow that carries an op via http.route",
    ],
    Fault::HeaderShape => [
        "this header holds a record or a map, which a header writes no one way",
    ],
    Fault::QueryHole { op } => [
        "this query parameter is also a hole of the route of ", cite(op), ": it goes in one place",
    ],
    Fault::QueryShape => [
        "this query parameter holds a record or a map, which a query string writes no one way",
    ],
    Fault::SharedBody { beside, holder } => [
        "this field is the whole body of ", cite(holder), ", and ", cite(beside),
        " goes in that body too: mark it via http.query, make it a hole, or drop via http.body",
    ],
    Fault::Bodiless { op } => [
        "this field goes in the body of ", cite(op),
        ", whose method sends none: make it a hole or a query parameter, or use put, post or patch",
    ],
    &Fault::Empty { code } => [
        "status ", text(code), " answers with no body, and this variant carries a field",
    ],
});

/// Each fault of how the design's surfaces are written, at the field or
/// variant written wrong.
pub(crate) fn check(cx: &Cx<'_>, out: &mut Report<'_, '_>) {
    todo!()
}

/// The path of the field of the input that goes in the body beside the whole
/// body `body`: one that is not in the path, the query or a header.
fn beside_body(inputs: &[RouteField<'_>], body: &RouteField<'_>) -> Option<NodePath> {
    todo!()
}

/// Each header of `fields` whose type is a record or a map.
fn shapeless_headers(out: &mut Report<'_, '_>, fields: &[RouteField<'_>]) {
    todo!()
}

/// Each header of `headers` written under the name of one of `seen`, which
/// then holds the first written of each, reported at `at`.
fn header_clashes<'a, 'm>(
    out: &mut Report<'_, '_>,
    at: NodeRef,
    headers: &'a [Header<'m>],
    seen: &mut Vec<&'a Header<'m>>,
) {
    todo!()
}

/// Each header a flow that carries `route` adds under the name of one of
/// `service`, of a header of an earlier flow from its caller that carries
/// it, or of a header of its input, reported at the flow.
fn caller_clashes<'m>(out: &mut Report<'_, '_>, route: &HttpRoute<'m>, service: &[&Header<'m>]) {
    todo!()
}

/// `again` written under the name of `first`.
fn clash(first: &Header<'_>, again: &Header<'_>) -> Fault {
    todo!()
}

/// The faults of a program's options and each of its commands' arguments.
fn program_faults<'m>(cx: &'m Cx<'_>, out: &mut Report<'_, '_>, program: &Program<'m>) {
    todo!()
}

/// Each option of `args` written as one of `seen`, which then holds the
/// first written of each.
fn written<'a, 'm>(
    out: &mut Report<'_, '_>,
    at: Declared<'m, Any>,
    args: &'a [Argument<'m>],
    seen: &mut Vec<&'a Argument<'m>>,
) {
    todo!()
}

/// Each argument of `args` that takes an environment variable, with the
/// variable's name where it computes.
fn variables<'a, 'm>(
    eval: &mut Eval<'m>,
    args: &'a [Argument<'m>],
) -> Vec<(String, &'a Argument<'m>)> {
    todo!()
}

/// Each argument of `named` that takes a variable one of `taken` takes,
/// which then holds the first to take each.
fn shared<'a, 'm>(
    out: &mut Report<'_, '_>,
    at: Declared<'m, Any>,
    named: Vec<(String, &'a Argument<'m>)>,
    taken: &mut Vec<(String, &'a Argument<'m>)>,
) {
    todo!()
}

/// Reports `fault` at the name that declares `at`, else at its node.
fn say(out: &mut Report<'_, '_>, at: Declared<'_, Any>, fault: &Fault) {
    todo!()
}

/// The name that declares `at`, else its node.
fn node_of(at: Declared<'_, Any>) -> Option<NodeRef> {
    todo!()
}

/// Reports `fault` at `node`.
fn say_at(out: &mut Report<'_, '_>, node: NodeRef, fault: &Fault) {
    todo!()
}
