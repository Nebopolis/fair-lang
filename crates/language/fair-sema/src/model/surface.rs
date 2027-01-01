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
        let words = (prefixes.iter().chain([name]))
            .flat_map(|name| name.as_str().split('_').map(str::to_owned))
            .collect();
        OptionSpelling { words }
    }
}

impl fmt::Display for OptionSpelling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "--{}", self.words.join("-"))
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

/// A command of a program: the variant or op, how its word is written, and
/// its arguments in the order written.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Command<'m> {
    /// The variant or op that is the command.
    pub node: Declared<'m, Any>,
    word: Option<fair_terms::TermRef<'m>>,
    /// Its own arguments, in the order written.
    pub arguments: Vec<Argument<'m>>,
}

impl<'m> Command<'m> {
    /// The word this command is written as: what `word` evaluates its
    /// `cli.word` to where it carries one, else its own name with `-` for
    /// `_`. None where its `cli.word` does not compute.
    pub fn word_with(
        &self,
        word: impl FnOnce(fair_terms::TermRef<'m>) -> Option<String>,
    ) -> Option<String> {
        match self.word {
            Some(term) => word(term),
            None => Some(self.node.name().as_str().replace('_', "-")),
        }
    }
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
        matches!(
            self,
            Placement::Hole | Placement::Query { .. } | Placement::Header
        )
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
        let name = written.to_lowercase().replace('_', "-");
        HeaderName { name }
    }
}

impl fmt::Display for HeaderName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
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
        !((100 <= self.code && self.code < 200) || self.code == 204 || self.code == 304)
    }
}

impl Modelled {
    /// Each `cli.program` of the design, once, in the order declared.
    #[must_use]
    pub fn programs(&self) -> Vec<Program<'_>> {
        Surface::of(self).programs()
    }

    /// Each field `via cli.group` of the design.
    #[must_use]
    pub fn groups(&self) -> Vec<Grouped<'_>> {
        Surface::of(self).groups()
    }

    /// Each op `via http.route` of the design.
    #[must_use]
    pub fn routes(&self) -> Vec<HttpRoute<'_>> {
        Surface::of(self).routes()
    }

    /// Each `http.headers` the design writes.
    #[must_use]
    pub fn headers(&self) -> Vec<HttpHeaders<'_>> {
        Surface::of(self).headed()
    }
}

impl Declared<'_, kind::Variant> {
    /// The status it answers with, where it is `via http.status` with a code
    /// written.
    #[must_use]
    pub fn status(&self) -> Option<Status> {
        let surface = Surface::of(self.model);
        let status = surface.mark(surface.roles.status)?;
        let code = surface.field(surface.roles.status_code)?;
        let (_, value) = surface.written(self.any(), status, code)?;
        let code = i64::try_from(value.as_num()?.as_int()?).ok()?;
        Some(Status { code })
    }
}

/// The walk of a design's surfaces, over the roles std states them by.
struct Surface<'m> {
    model: &'m Modelled,
    roles: SurfaceRoles,
}

impl<'m> Surface<'m> {
    fn of(model: &'m Modelled) -> Surface<'m> {
        Surface {
            model,
            roles: model.vocab().surface,
        }
    }

    fn record(&self, id: RecordId) -> Declared<'m, kind::Record> {
        Declared::of(self.model, Sym::from(id))
    }

    fn mark(&self, role: Option<RecordId>) -> Option<Declared<'m, kind::Record>> {
        role.map(|id| self.record(id))
    }

    fn field(&self, role: Option<FieldId>) -> Option<Field<'m>> {
        role.map(|id| Declared::of(self.model, Sym::from(id)))
    }

    fn flat(&self, field: Field<'m>) -> Flat {
        let signed = self.model.signed();
        let Ok(&ty) = signed.sigs().of(field.id()) else {
            return Flat {
                form: FlatForm::Scalar,
                optional: false,
            };
        };
        signed.types().ty(ty).flat()
    }

    fn fields_of(&self, record: RecordId) -> Vec<Field<'m>> {
        self.record(record).fields().collect()
    }

    /// The fields of the record an op takes as its one input.
    fn input(&self, op: Declared<'m, kind::Op>) -> Vec<Field<'m>> {
        let signed = self.model.signed();
        let sig = signed.sigs().of(op.id()).ok();
        let input = sig.and_then(|sig| sig.one_input());
        let record = input.and_then(|input| signed.types().ty(input.value.ty).laid_out_by());
        record.map_or_else(Vec::new, |record| self.fields_of(record))
    }

    /// The value the attribute of `mark` on `node` gives `field`, written.
    fn written(
        &self,
        node: Declared<'m, Any>,
        mark: Declared<'m, kind::Record>,
        field: Field<'m>,
    ) -> Option<(fair_terms::TermRef<'m>, fair_value::Value)> {
        let attr = node.attrs().find(|attr| attr.record() == mark)?;
        self.given(attr, field)
    }

    /// The value `attr` gives `field`, written or by default.
    fn given(
        &self,
        attr: AttrRef<'m>,
        field: Field<'m>,
    ) -> Option<(fair_terms::TermRef<'m>, fair_value::Value)> {
        let term = attr.field_or_default(field)?;
        let signed = self.model.signed();
        let value = term.written(signed.names(), signed)?.into_whole().ok()?;
        Some((term, value))
    }

    fn prefixed(&self, field: Field<'m>) -> bool {
        let given = self
            .mark(self.roles.group)
            .zip(self.field(self.roles.group_prefixed));
        given
            .and_then(|(group, prefixed)| self.written(field.any(), group, prefixed))
            .is_some_and(|(_, value)| value.as_bool() == Some(true))
    }

    /// The arguments `fields` are written as, a group's fields in place.
    fn walk(
        &self,
        fields: Vec<Field<'m>>,
        within: (Option<Field<'m>>, &[Name], bool),
        seen: &[RecordId],
        out: &mut Vec<Argument<'m>>,
    ) {
        let (top, prefixes, optional) = within;
        let group = self.mark(self.roles.group);
        let positional = self.mark(self.roles.positional);
        for field in fields {
            let held = top.unwrap_or(field);
            let flat = self.flat(field);
            let walked = match flat.form {
                FlatForm::Record(record)
                    if group.is_some_and(|group| field.carries(group))
                        && !seen.contains(&record) =>
                {
                    Some(record)
                }
                _ => None,
            };
            if let Some(record) = walked {
                let mut prefixes = prefixes.to_vec();
                if self.prefixed(field) {
                    prefixes.push(field.name().clone());
                }
                let seen = [seen, &[record]].concat();
                let within = (Some(held), &*prefixes, optional || flat.optional);
                self.walk(self.fields_of(record), within, &seen, out);
                continue;
            }
            let variable = self.variable(field);
            out.push(Argument {
                held_by: held,
                field,
                spelling: OptionSpelling::of(prefixes, field.name()),
                positional: positional.is_some_and(|mark| field.carries(mark)),
                omittable: optional
                    || flat.optional
                    || flat.form == FlatForm::Listed
                    || field.view().is_some()
                    || variable.is_some(),
                repeated: matches!(flat.form, FlatForm::Listed | FlatForm::Map),
                variable,
            });
        }
    }

    /// The term that names the variable of the `cli.env` `field` carries.
    fn variable(&self, field: Field<'m>) -> Option<fair_terms::TermRef<'m>> {
        let (env, name) = (self.mark(self.roles.env)?, self.field(self.roles.env_name)?);
        let attr = field.attrs().find(|attr| attr.record() == env)?;
        attr.field_or_default(name)
    }

    /// The term that names the word of the `cli.word` `command` carries.
    fn word(&self, command: Declared<'m, Any>) -> Option<fair_terms::TermRef<'m>> {
        let (word, name) = (
            self.mark(self.roles.word)?,
            self.field(self.roles.word_name)?,
        );
        let attr = command.attrs().find(|attr| attr.record() == word)?;
        attr.field_or_default(name)
    }

    fn args(&self, fields: Vec<Field<'m>>) -> Vec<Argument<'m>> {
        let mut out = Vec::new();
        self.walk(fields, (None, &[], false), &[], &mut out);
        out
    }

    fn groups(&self) -> Vec<Grouped<'m>> {
        let Some(group) = self.mark(self.roles.group) else {
            return Vec::new();
        };
        let fields = self.model.declared_by_design::<kind::Field>();
        fields
            .filter(|field| field.carries(group))
            .map(|field| {
                let record = match self.flat(field).form {
                    FlatForm::Record(record) => Some(self.record(record)),
                    _ => None,
                };
                Grouped { field, record }
            })
            .collect()
    }

    /// The fields of the options record `program` states.
    fn options(
        &self,
        program: Declared<'m, Any>,
        mark: Declared<'m, kind::Record>,
    ) -> Vec<Field<'m>> {
        let given = self.field(self.roles.program_options);
        let record = given.and_then(|given| {
            let (_, value) = self.written(program, mark, given)?;
            RecordId::of(value.named()?)
        });
        record.map_or_else(Vec::new, |record| self.fields_of(record))
    }

    /// Each variant of the enum and each op of the interface `program`.
    fn commands(&self, program: Declared<'m, Any>) -> Vec<Command<'m>> {
        let variants = program
            .members()
            .filter_map(Declared::as_kind::<kind::Variant>);
        let mut commands: Vec<Command<'m>> = variants
            .map(|variant| Command {
                node: variant.any(),
                word: self.word(variant.any()),
                arguments: self.args(
                    (variant.members())
                        .filter_map(Declared::as_kind::<kind::Field>)
                        .collect(),
                ),
            })
            .collect();
        let ops =
            (self.model.declared_by_design::<kind::Op>()).filter(|op| op.above() == Some(program));
        commands.extend(ops.map(|op| Command {
            node: op.any(),
            word: self.word(op.any()),
            arguments: self.args(self.input(op)),
        }));
        commands
    }

    fn programs(&self) -> Vec<Program<'m>> {
        let Some(mark) = self.mark(self.roles.program) else {
            return Vec::new();
        };
        let model = self.model;
        let enums = model.declared_by_design::<kind::Enum>().map(Declared::any);
        let interfaces = (model.declared_by_design::<kind::Interface>()).map(Declared::any);
        enums
            .chain(interfaces)
            .filter(|program| program.carries(mark))
            .map(|node| Program {
                node,
                options: self.args(self.options(node, mark)),
                commands: self.commands(node),
            })
            .collect()
    }

    fn routes(&self) -> Vec<HttpRoute<'m>> {
        let (Some(route), Some(_), Some(body)) = (
            self.mark(self.roles.route),
            self.mark(self.roles.query),
            self.mark(self.roles.body),
        ) else {
            return Vec::new();
        };
        let model = self.model;
        let variants: Vec<_> = model.declared_by_design::<kind::Variant>().collect();
        let flows: Vec<_> = (model.lines())
            .filter_map(|line| {
                let attr = self.headers_on(line.holder())?;
                Some((line, self.headers(&self.header_fields(attr))))
            })
            .collect();
        let ops = model.declared_by_design::<kind::Op>();
        ops.filter(|op| op.carries(route))
            .map(|op| {
                let holes: Vec<Sym> = self
                    .field(self.roles.route_path)
                    .and_then(|path| self.written(op.any(), route, path))
                    .map_or_else(Vec::new, |(term, _)| {
                        model.signed().names().named_within(term.at())
                    });
                let placed = |field: Field<'m>| {
                    let hole = holes.contains(&field.sym());
                    self.route_field(field, self.placement(field, hole, Placement::Rest))
                };
                let inputs: Vec<_> = self.input(op).into_iter().map(placed).collect();
                let service = (op.above())
                    .filter(|interface| self.sent(Holder::Decl(interface.sym())))
                    .and_then(|interface| self.headers_on(Holder::Decl(interface.sym())))
                    .map_or_else(Vec::new, |attr| self.headers(&self.header_fields(attr)));
                let callers = (flows.iter())
                    .filter(|(line, _)| line.ops().any(|carried| carried == op))
                    .map(|(line, headers)| CallerHeaders {
                        line: line.at(),
                        from: line.from(),
                        headers: headers.clone(),
                    })
                    .collect();
                let headers = self.headers(&inputs);
                let results = (variants.iter())
                    .filter(|variant| variant.above() == Some(op.any()))
                    .map(|variant| RouteResult {
                        variant: *variant,
                        fields: (variant.members())
                            .filter_map(Declared::as_kind::<kind::Field>)
                            .map(|field| {
                                let whole = field.carries(body);
                                let placement = if whole {
                                    Placement::Body
                                } else {
                                    Placement::Rest
                                };
                                self.route_field(field, placement)
                            })
                            .collect(),
                    })
                    .collect();
                HttpRoute {
                    op,
                    sends_body: !self.bodiless(op, route),
                    inputs,
                    service,
                    callers,
                    headers,
                    results,
                }
            })
            .collect()
    }

    /// Each `http.headers` of the design's own layer, in the order read.
    fn headed(&self) -> Vec<HttpHeaders<'m>> {
        let Some(mark) = self.mark(self.roles.headers) else {
            return Vec::new();
        };
        let model = self.model;
        let written = model.applied().written();
        (written.filter(|(_, attr)| attr.record == mark.id()))
            .map(|(id, _)| {
                let attr = AttrRef::of(model, id);
                let fields = self.header_fields(attr);
                HttpHeaders {
                    on: attr.on(),
                    at: attr.at(),
                    headers: self.headers(&fields),
                    fields,
                    sent: self.sent(attr.site().on),
                }
            })
            .collect()
    }

    /// The `http.headers` written on `holder`, where one is.
    fn headers_on(&self, holder: Holder) -> Option<AttrRef<'m>> {
        let mark = self.mark(self.roles.headers)?;
        let own = self.model.applied().own(holder).iter();
        (own.map(|id| AttrRef::of(self.model, *id))).find(|attr| attr.record() == mark)
    }

    /// Whether a request carries the headers of the interface or flow
    /// `holder`: the interface is `via http.service`, or the flow carries an
    /// op `via http.route`.
    fn sent(&self, holder: Holder) -> bool {
        let (service, route) = (self.mark(self.roles.service), self.mark(self.roles.route));
        match holder.declaration() {
            Some(interface) => service
                .is_some_and(|service| Declared::<Any>::of(self.model, interface).carries(service)),
            None => (self.model.lines())
                .filter(|line| line.holder() == holder)
                .flat_map(|line| line.ops())
                .any(|op| route.is_some_and(|route| op.carries(route))),
        }
    }

    /// The fields of the record `attr`, an `http.headers`, names, each
    /// placed.
    fn header_fields(&self, attr: AttrRef<'m>) -> Vec<RouteField<'m>> {
        let record = self.field(self.roles.headers_from).and_then(|from| {
            let (_, value) = self.given(attr, from)?;
            RecordId::of(value.named()?)
        });
        let fields = record.map_or_else(Vec::new, |record| self.fields_of(record));
        (fields.into_iter())
            .map(|field| self.route_field(field, self.placement(field, false, Placement::Header)))
            .collect()
    }

    /// Where `field` goes: by its `http.query` or `http.body` mark, else in
    /// the path where it is a `hole`, else by its `http.header` mark, else
    /// `unmarked`.
    fn placement(&self, field: Field<'m>, hole: bool, unmarked: Placement) -> Placement {
        let marked = |role| self.mark(role).is_some_and(|mark| field.carries(mark));
        if marked(self.roles.query) {
            Placement::Query { in_path: hole }
        } else if marked(self.roles.body) {
            Placement::Body
        } else if hole {
            Placement::Hole
        } else if marked(self.roles.header) {
            Placement::Header
        } else {
            unmarked
        }
    }

    /// The header each of `fields` that is placed as one is.
    fn headers(&self, fields: &[RouteField<'m>]) -> Vec<Header<'m>> {
        (fields.iter())
            .filter(|placed| placed.placement == Placement::Header)
            .map(|placed| Header {
                field: placed.field,
                name: self.header_name(placed.field),
            })
            .collect()
    }

    /// The name `field` is written under as a header: the `name` of its
    /// `http.header`, else its own.
    fn header_name(&self, field: Field<'m>) -> HeaderName {
        let given = self
            .mark(self.roles.header)
            .zip(self.field(self.roles.header_name));
        let named = given.and_then(|(header, name)| {
            let (_, value) = self.written(field.any(), header, name)?;
            value.leave().ok()?.optional_text()?.map(str::to_owned)
        });
        HeaderName::of(named.as_deref().unwrap_or_else(|| field.name().as_str()))
    }

    fn route_field(&self, field: Field<'m>, placement: Placement) -> RouteField<'m> {
        let form = self.flat(field).form;
        RouteField {
            field,
            placement,
            structured: matches!(form, FlatForm::Record(_) | FlatForm::Map),
        }
    }

    /// Whether the route of `op` is by a method that sends no body.
    fn bodiless(&self, op: Declared<'m, kind::Op>, route: Declared<'m, kind::Record>) -> bool {
        let method = self
            .field(self.roles.route_method)
            .and_then(|method| self.written(op.any(), route, method));
        let mark = self.mark(self.roles.bodiless);
        let variant = method.and_then(|(_, value)| value.named());
        let variant = variant.map(|sym| Declared::<Any>::of(self.model, sym));
        variant
            .zip(mark)
            .is_some_and(|(variant, mark)| variant.carries(mark))
    }
}
