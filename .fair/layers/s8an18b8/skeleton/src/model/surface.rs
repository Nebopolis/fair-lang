//! The command-line and HTTP surfaces std.cli and std.http state: how each
//! command of a `cli.program` writes its arguments, and where each field of
//! an op's input `via http.route`, of a record `via http.headers` and of a
//! result variant goes. Each is an answer of how it is written, for a check
//! to state its rules over.

use std::fmt;

use fair_base::Name;
use fair_names::symbols::{FieldId, Group as _, Holder, RecordId, Sym};
use fair_syntax::NodeRef;
use fair_types::kind::{Flat, FlatForm};

use super::Modelled;
use super::applied::HasAttrs as _;
use super::declared::{Any, Declared, kind};
use super::lines::AttrRef;
use crate::std_items::SurfaceRoles;

/// An option as a command line writes it: `--` and the words of the names
/// of the prefixed groups it lies in and of its own name, each name split at
/// `_`. Two options are written alike where their words are the same.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OptionSpelling {
    words: Vec<String>,
}

impl OptionSpelling {
    fn of(prefixes: &[Name], name: &Name) -> OptionSpelling {
        todo!()
    }
}

impl fmt::Display for OptionSpelling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

type Field<'m> = Declared<'m, kind::Field>;

/// One argument of a command: the option or place a field is written as.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Argument<'m> {
    /// The field of the command, or of the program's options, that holds
    /// it: its own, or the group that holds it.
    pub held_by: Field<'m>,
    /// The field that is the argument.
    pub field: Field<'m>,
    /// How it is written as an option.
    pub spelling: OptionSpelling,
    /// Whether it is written by its place, not as an option.
    pub positional: bool,
    /// Whether it may be left out or written many times: it is optional,
    /// has a default, is a list or takes an environment variable's value.
    pub omittable: bool,
    /// Whether it is written once for each element or entry: a list, a set
    /// or a map.
    pub repeated: bool,
    /// The term that names the environment variable whose value it takes
    /// where it is not written: the `name` of its `cli.env`.
    pub variable: Option<fair_terms::TermRef<'m>>,
}

/// A command of a program: the variant or op, and its arguments in the order
/// written.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Command<'m> {
    /// The variant or op that is the command.
    pub node: Declared<'m, Any>,
    /// Its own arguments, in the order written.
    pub arguments: Vec<Argument<'m>>,
}

/// A `cli.program`: the options every command of it takes and the commands.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Program<'m> {
    /// The enum or interface that is the program.
    pub node: Declared<'m, Any>,
    /// The arguments of the options record every command takes.
    pub options: Vec<Argument<'m>>,
    /// Each command, the variants of an enum and then the ops of an
    /// interface.
    pub commands: Vec<Command<'m>>,
}

/// A field `via cli.group`, and the record it holds as a group.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Grouped<'m> {
    /// The field.
    pub field: Field<'m>,
    /// The record whose fields are the group, none where its type holds none.
    pub record: Option<Declared<'m, kind::Record>>,
}

/// Where a field of a route's input or result goes in the request or answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Placement {
    /// A hole of the route's path.
    Hole,
    /// A query parameter, which is also a hole of the path where `in_path`.
    Query {
        /// Whether the route's path holds it too.
        in_path: bool,
    },
    /// A request header.
    Header,
    /// The whole body.
    Body,
    /// Left for the body, a JSON object of the fields left.
    Rest,
}

impl Placement {
    /// Whether it goes in the path, the query or a header, not the body.
    #[must_use]
    pub const fn is_bound(self) -> bool {
        todo!()
    }
}

/// A field of a route's input, or of a variant it answers with, and where it
/// goes.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct RouteField<'m> {
    /// The field.
    pub field: Field<'m>,
    /// Where it goes.
    pub placement: Placement,
    /// Whether its type is a record or a map, which no flat parameter writes
    /// one way.
    pub structured: bool,
}

/// A result variant of a route's op, and the fields it answers with.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct RouteResult<'m> {
    /// The variant.
    pub variant: Declared<'m, kind::Variant>,
    /// Its fields, each the whole body or left for it.
    pub fields: Vec<RouteField<'m>>,
}

/// A header's name as a request writes it, read without case and with `-`
/// for `_`. Two headers are written alike where their names are the same.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HeaderName {
    name: String,
}

impl HeaderName {
    fn of(written: &str) -> HeaderName {
        todo!()
    }
}

impl fmt::Display for HeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A header of a request: the field that holds it and the name it is
/// written under.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Header<'m> {
    /// The field.
    pub field: Field<'m>,
    /// Its name.
    pub name: HeaderName,
}

/// An `http.headers` on an interface or a flow, and the fields of the record
/// it names, which every call of the interface's ops, or every call the flow
/// carries of an op `via http.route`, carries.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct HttpHeaders<'m> {
    /// The interface or the flow's line it stands on.
    pub on: NodeRef,
    /// Its `via` line.
    pub at: NodeRef,
    /// Each field of the record, a header unless a mark puts it in the query
    /// or the body.
    pub fields: Vec<RouteField<'m>>,
    /// The headers of those fields, in the order written.
    pub headers: Vec<Header<'m>>,
    /// Whether a request carries them: the interface is `via http.service`,
    /// or the flow carries an op `via http.route`.
    pub sent: bool,
}

/// The headers a flow `via http.headers` adds to each call it carries of
/// one op.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct CallerHeaders<'m> {
    /// The flow's line.
    pub line: NodeRef,
    /// The component it carries from.
    pub from: Declared<'m, kind::Component>,
    /// Its headers, in the order written.
    pub headers: Vec<Header<'m>>,
}

/// An op `via http.route`.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct HttpRoute<'m> {
    /// The op.
    pub op: Declared<'m, kind::Op>,
    /// Whether its method sends a body: put, post and patch do, get and
    /// delete do not.
    pub sends_body: bool,
    /// The fields of its one input, in the order written.
    pub inputs: Vec<RouteField<'m>>,
    /// The headers its service states every call carries.
    pub service: Vec<Header<'m>>,
    /// The headers of each flow `via http.headers` that carries it, in the
    /// order the flows are written.
    pub callers: Vec<CallerHeaders<'m>>,
    /// The headers of its input, in the order written.
    pub headers: Vec<Header<'m>>,
    /// The variants it answers with, written in place.
    pub results: Vec<RouteResult<'m>>,
}

/// The status a result variant answers with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Status {
    /// The status code.
    pub code: i64,
}

impl Status {
    /// Whether an answer at it may have a body: not 1xx, 204 or 304.
    #[must_use]
    pub const fn sends_body(self) -> bool {
        todo!()
    }
}

impl Modelled {
    /// Each `cli.program` of the design, once, in the order declared.
    #[must_use]
    pub fn programs(&self) -> Vec<Program<'_>> {
        todo!()
    }

    /// Each field `via cli.group` of the design.
    #[must_use]
    pub fn groups(&self) -> Vec<Grouped<'_>> {
        todo!()
    }

    /// Each op `via http.route` of the design.
    #[must_use]
    pub fn routes(&self) -> Vec<HttpRoute<'_>> {
        todo!()
    }

    /// Each `http.headers` the design writes.
    #[must_use]
    pub fn headers(&self) -> Vec<HttpHeaders<'_>> {
        todo!()
    }
}

impl Declared<'_, kind::Variant> {
    /// The status it answers with, where it is `via http.status` with a code
    /// written.
    #[must_use]
    pub fn status(&self) -> Option<Status> {
        todo!()
    }
}

/// The walk of a design's surfaces, over the roles std states them by.
struct Surface<'m> {
    model: &'m Modelled,
    roles: SurfaceRoles,
}

impl<'m> Surface<'m> {
    fn of(model: &'m Modelled) -> Surface<'m> {
        todo!()
    }

    fn record(&self, id: RecordId) -> Declared<'m, kind::Record> {
        todo!()
    }

    fn mark(&self, role: Option<RecordId>) -> Option<Declared<'m, kind::Record>> {
        todo!()
    }

    fn field(&self, role: Option<FieldId>) -> Option<Field<'m>> {
        todo!()
    }

    fn flat(&self, field: Field<'m>) -> Flat {
        todo!()
    }

    fn fields_of(&self, record: RecordId) -> Vec<Field<'m>> {
        todo!()
    }

    /// The fields of the record an op takes as its one input.
    fn input(&self, op: Declared<'m, kind::Op>) -> Vec<Field<'m>> {
        todo!()
    }

    /// The value the attribute of `mark` on `node` gives `field`, written.
    fn written(
        &self,
        node: Declared<'m, Any>,
        mark: Declared<'m, kind::Record>,
        field: Field<'m>,
    ) -> Option<(fair_terms::TermRef<'m>, fair_value::Value)> {
        todo!()
    }

    /// The value `attr` gives `field`, written or by default.
    fn given(
        &self,
        attr: AttrRef<'m>,
        field: Field<'m>,
    ) -> Option<(fair_terms::TermRef<'m>, fair_value::Value)> {
        todo!()
    }

    fn prefixed(&self, field: Field<'m>) -> bool {
        todo!()
    }

    /// The arguments `fields` are written as, a group's fields in place.
    fn walk(
        &self,
        fields: Vec<Field<'m>>,
        within: (Option<Field<'m>>, &[Name], bool),
        seen: &[RecordId],
        out: &mut Vec<Argument<'m>>,
    ) {
        todo!()
    }

    /// The term that names the variable of the `cli.env` `field` carries.
    fn variable(&self, field: Field<'m>) -> Option<fair_terms::TermRef<'m>> {
        todo!()
    }

    fn args(&self, fields: Vec<Field<'m>>) -> Vec<Argument<'m>> {
        todo!()
    }

    fn groups(&self) -> Vec<Grouped<'m>> {
        todo!()
    }

    /// The fields of the options record `program` states.
    fn options(
        &self,
        program: Declared<'m, Any>,
        mark: Declared<'m, kind::Record>,
    ) -> Vec<Field<'m>> {
        todo!()
    }

    /// Each variant of the enum and each op of the interface `program`.
    fn commands(&self, program: Declared<'m, Any>) -> Vec<Command<'m>> {
        todo!()
    }

    fn programs(&self) -> Vec<Program<'m>> {
        todo!()
    }

    fn routes(&self) -> Vec<HttpRoute<'m>> {
        todo!()
    }

    /// Each `http.headers` of the design's own layer, in the order read.
    fn headed(&self) -> Vec<HttpHeaders<'m>> {
        todo!()
    }

    /// The `http.headers` written on `holder`, where one is.
    fn headers_on(&self, holder: Holder) -> Option<AttrRef<'m>> {
        todo!()
    }

    /// Whether a request carries the headers of the interface or flow
    /// `holder`: the interface is `via http.service`, or the flow carries an
    /// op `via http.route`.
    fn sent(&self, holder: Holder) -> bool {
        todo!()
    }

    /// The fields of the record `attr`, an `http.headers`, names, each
    /// placed.
    fn header_fields(&self, attr: AttrRef<'m>) -> Vec<RouteField<'m>> {
        todo!()
    }

    /// Where `field` goes: by its `http.query` or `http.body` mark, else in
    /// the path where it is a `hole`, else by its `http.header` mark, else
    /// `unmarked`.
    fn placement(&self, field: Field<'m>, hole: bool, unmarked: Placement) -> Placement {
        todo!()
    }

    /// The header each of `fields` that is placed as one is.
    fn headers(&self, fields: &[RouteField<'m>]) -> Vec<Header<'m>> {
        todo!()
    }

    /// The name `field` is written under as a header: the `name` of its
    /// `http.header`, else its own.
    fn header_name(&self, field: Field<'m>) -> HeaderName {
        todo!()
    }

    fn route_field(&self, field: Field<'m>, placement: Placement) -> RouteField<'m> {
        todo!()
    }

    /// Whether the route of `op` is by a method that sends no body.
    fn bodiless(&self, op: Declared<'m, kind::Op>, route: Declared<'m, kind::Record>) -> bool {
        todo!()
    }
}
