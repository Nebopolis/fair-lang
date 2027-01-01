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
    /// Two commands of one program that take the same word.
    WordClash {
        word: String,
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
        match self {
            Fault::Clash { .. } | Fault::WordClash { .. } | Fault::HeaderClash { .. } => {
                SurfaceCode::Clash
            }
            Fault::Ungrouped => SurfaceCode::Ungrouped,
            Fault::Order { .. } => SurfaceCode::Order,
            Fault::Global | Fault::Unheaded => SurfaceCode::Global,
            Fault::RepeatedEnv | Fault::SharedEnv { .. } => SurfaceCode::Env,
            Fault::HeaderShape => SurfaceCode::Header,
            Fault::QueryHole { .. } | Fault::QueryShape => SurfaceCode::Query,
            Fault::SharedBody { .. } | Fault::Bodiless { .. } => SurfaceCode::Body,
            &Fault::Empty { .. } => SurfaceCode::Empty,
            Fault::Unsent => SurfaceCode::Unsent,
        }
        .declared()
    }
}

fair_base::words!(Fault: fair_deliver::FindingCites {
    Fault::Clash { written, first, again } => [
        "this command writes ", text(written), " for ", cite(first), " and for ", cite(again),
        ": give one of them another name, or make a group via cli.group { prefixed = true }",
    ],
    Fault::WordClash { word, first, again } => [
        "this program takes the word ", text(word), " for ", cite(first), " and for ", cite(again),
        ": give one of them another name or cli.word",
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
    for grouped in cx.groups() {
        if grouped.record.is_none() {
            say(out, grouped.field.any(), &Fault::Ungrouped);
        }
    }
    for program in cx.programs() {
        program_faults(cx, out, &program);
    }
    for headed in cx.headers() {
        for placed in &headed.fields {
            if placed.placement != Placement::Header {
                say(out, placed.field.any(), &Fault::Unheaded);
            }
        }
        shapeless_headers(out, &headed.fields);
        header_clashes(out, headed.on, &headed.headers, &mut Vec::new());
        if !headed.sent {
            say_at(out, headed.at, &Fault::Unsent);
        }
    }
    for route in cx.routes() {
        let op = route.op;
        let inputs = &route.inputs;
        shapeless_headers(out, inputs);
        let mut seen: Vec<&Header<'_>> = Vec::new();
        for header in &route.service {
            if seen.iter().all(|first| first.name != header.name) {
                seen.push(header);
            }
        }
        caller_clashes(out, &route, &seen);
        if let Some(at) = node_of(op.any()) {
            header_clashes(out, at, &route.headers, &mut seen);
        }
        for input in inputs {
            let (field, placement) = (input.field.any(), input.placement);
            if let Placement::Query { in_path } = placement {
                if in_path {
                    say(out, field, &Fault::QueryHole { op: op.path() });
                }
                if input.structured {
                    say(out, field, &Fault::QueryShape);
                }
            }
            if placement == Placement::Body
                && let Some(beside) = beside_body(inputs, input)
            {
                let holder = op.path();
                say(out, field, &Fault::SharedBody { beside, holder });
            }
            if !route.sends_body && !placement.is_bound() {
                say(out, field, &Fault::Bodiless { op: op.path() });
            }
        }
        for result in &route.results {
            let fields = &result.fields;
            for body in fields.iter().filter(|f| f.placement == Placement::Body) {
                let other = fields.iter().find(|other| other.field != body.field);
                if let Some(other) = other {
                    let (beside, holder) = (other.field.path(), result.variant.path());
                    say(out, body.field.any(), &Fault::SharedBody { beside, holder });
                }
            }
        }
    }
    for variant in cx.declared_by_design::<kind::Variant>() {
        let empty = variant.status().filter(|status| !status.sends_body());
        if let Some(status) = empty
            && variant.members().next().is_some()
        {
            say(out, variant.any(), &Fault::Empty { code: status.code });
        }
    }
}

/// The path of the field of the input that goes in the body beside the whole
/// body `body`: one that is not in the path, the query or a header.
fn beside_body(inputs: &[RouteField<'_>], body: &RouteField<'_>) -> Option<NodePath> {
    let other =
        (inputs.iter()).find(|other| other.field != body.field && !other.placement.is_bound());
    other.map(|other| other.field.path())
}

/// Each header of `fields` whose type is a record or a map.
fn shapeless_headers(out: &mut Report<'_, '_>, fields: &[RouteField<'_>]) {
    let headers = fields.iter().filter(|f| f.placement == Placement::Header);
    for header in headers.filter(|header| header.structured) {
        say(out, header.field.any(), &Fault::HeaderShape);
    }
}

/// Each header of `headers` written under the name of one of `seen`, which
/// then holds the first written of each, reported at `at`.
fn header_clashes<'a, 'm>(
    out: &mut Report<'_, '_>,
    at: NodeRef,
    headers: &'a [Header<'m>],
    seen: &mut Vec<&'a Header<'m>>,
) {
    for header in headers {
        match seen.iter().find(|first| first.name == header.name) {
            Some(first) => say_at(out, at, &clash(first, header)),
            None => seen.push(header),
        }
    }
}

/// Each header a flow that carries `route` adds under the name of one of
/// `service`, of a header of an earlier flow from its caller that carries
/// it, or of a header of its input, reported at the flow.
fn caller_clashes<'m>(out: &mut Report<'_, '_>, route: &HttpRoute<'m>, service: &[&Header<'m>]) {
    for (index, caller) in route.callers.iter().enumerate() {
        let earlier = (route.callers[..index].iter()).filter(|first| first.from == caller.from);
        let mut seen = service.to_vec();
        seen.extend(earlier.flat_map(|first| &first.headers));
        header_clashes(out, caller.line, &caller.headers, &mut seen);
        for header in &route.headers {
            let first = (caller.headers.iter()).find(|first| first.name == header.name);
            if let Some(first) = first {
                say_at(out, caller.line, &clash(first, header));
            }
        }
    }
}

/// `again` written under the name of `first`.
fn clash(first: &Header<'_>, again: &Header<'_>) -> Fault {
    Fault::HeaderClash {
        written: again.name.clone(),
        first: first.field.path(),
        again: again.field.path(),
    }
}

/// The faults of a program's options and each of its commands' arguments.
fn program_faults<'m>(cx: &'m Cx<'_>, out: &mut Report<'_, '_>, program: &Program<'m>) {
    let options = &program.options;
    for global in options.iter().filter(|arg| arg.positional) {
        say(out, global.field.any(), &Fault::Global);
    }
    let arguments = (program.commands.iter()).flat_map(|command| &command.arguments);
    let repeated =
        (options.iter().chain(arguments)).filter(|arg| arg.repeated && arg.variable.is_some());
    for arg in repeated {
        say(out, arg.field.any(), &Fault::RepeatedEnv);
    }
    let mut eval = Eval::over(cx.within());
    let mut seen: Vec<&Argument<'_>> = Vec::new();
    written(out, program.node, options, &mut seen);
    let mut taken = Vec::new();
    shared(out, program.node, variables(&mut eval, options), &mut taken);
    let mut words: Vec<(String, Declared<'m, Any>)> = Vec::new();
    for command in &program.commands {
        if let Some(word) = command.word_with(|term| {
            let value = eval.value(term).ok()?;
            Some(value.raw().optional_text()??.to_owned())
        }) {
            match words.iter().find(|(first, _)| *first == word) {
                Some((_, first)) => {
                    let fault = Fault::WordClash {
                        word,
                        first: first.path(),
                        again: command.node.path(),
                    };
                    say(out, command.node, &fault);
                }
                None => words.push((word, command.node)),
            }
        }
        let mut seen = seen.clone();
        written(out, command.node, &command.arguments, &mut seen);
        let mut taken = taken.clone();
        let named = variables(&mut eval, &command.arguments);
        shared(out, command.node, named, &mut taken);
        let mut open: Option<&Argument<'_>> = None;
        for arg in command.arguments.iter().filter(|arg| arg.positional) {
            if let Some(after) = open {
                let after = after.field.path();
                say(out, arg.field.any(), &Fault::Order { after });
            } else if arg.omittable {
                open = Some(arg);
            }
        }
    }
}

/// Each option of `args` written as one of `seen`, which then holds the
/// first written of each.
fn written<'a, 'm>(
    out: &mut Report<'_, '_>,
    at: Declared<'m, Any>,
    args: &'a [Argument<'m>],
    seen: &mut Vec<&'a Argument<'m>>,
) {
    for arg in args.iter().filter(|arg| !arg.positional) {
        let first = seen.iter().find(|first| first.spelling == arg.spelling);
        match first {
            Some(first) => {
                let fault = Fault::Clash {
                    written: arg.spelling.clone(),
                    first: first.held_by.path(),
                    again: arg.held_by.path(),
                };
                say(out, at, &fault);
            }
            None => seen.push(arg),
        }
    }
}

/// Each argument of `args` that takes an environment variable, with the
/// variable's name where it computes.
fn variables<'a, 'm>(
    eval: &mut Eval<'m>,
    args: &'a [Argument<'m>],
) -> Vec<(String, &'a Argument<'m>)> {
    let named = args.iter().filter_map(|arg| {
        let name = eval.value(arg.variable?).ok()?;
        Some((name.raw().optional_text()??.to_owned(), arg))
    });
    named.collect()
}

/// Each argument of `named` that takes a variable one of `taken` takes,
/// which then holds the first to take each.
fn shared<'a, 'm>(
    out: &mut Report<'_, '_>,
    at: Declared<'m, Any>,
    named: Vec<(String, &'a Argument<'m>)>,
    taken: &mut Vec<(String, &'a Argument<'m>)>,
) {
    for (variable, arg) in named {
        match taken.iter().find(|(first, _)| *first == variable) {
            Some((_, first)) => {
                let (first, again) = (first.held_by.path(), arg.held_by.path());
                say(
                    out,
                    at,
                    &Fault::SharedEnv {
                        variable,
                        first,
                        again,
                    },
                );
            }
            None => taken.push((variable, arg)),
        }
    }
}

/// Reports `fault` at the name that declares `at`, else at its node.
fn say(out: &mut Report<'_, '_>, at: Declared<'_, Any>, fault: &Fault) {
    if let Some(node) = node_of(at) {
        say_at(out, node, fault);
    }
}

/// The name that declares `at`, else its node.
fn node_of(at: Declared<'_, Any>) -> Option<NodeRef> {
    at.declared_name().or_else(|| at.at())
}

/// Reports `fault` at `node`.
fn say_at(out: &mut Report<'_, '_>, node: NodeRef, fault: &Fault) {
    out.say((node, Subject::WHOLE), fault);
}
