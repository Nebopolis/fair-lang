//! Tree printer of core terms and patterns for elaboration and reading tests.

use std::fmt::Write;

use fair_base::{Cited, CitedText, Parts as _, Plainly};
use fair_lang_base::{Diags, Reported};
use fair_names::marks::Role as _;
use fair_names::symbols::forms::StatePlace;
use fair_names::symbols::{FieldId, Group as _, Symbols};
use fair_syntax::{Punct, Spelling};
use fair_types::fit::Coercion;
use fair_types::kind::Types;
use fair_types::num::NumKind;
use fair_types::{Signatures, SignedFiles};
use fair_value::Common;

use crate::called::{Callee, StepMade};
use crate::forms::{
    Atom, Binder, Cond, Constructed, Domain, FieldSource, Form, HoleLimit, MemberIn, Operation,
    Pat, PatNum, Place, PlaceRoot, Test, TypeArg, Undecided, Viewed, Written,
};
use crate::handles::{PatRef, TermRef, Terms};
use crate::ops::Binding;

impl Terms {
    /// Renders every root expression of this body as an indented term tree.
    #[must_use]
    pub fn shown(&self, signed: &SignedFiles) -> String {
        let mut printer = TermPrinter::new(signed);
        for root in self.roots() {
            printer.term(root);
        }
        printer.out
    }
}

impl TermRef<'_> {
    /// Renders this term and its subterms as an indented term tree.
    #[must_use]
    pub fn shown(self, signed: &SignedFiles) -> String {
        let mut printer = TermPrinter::new(signed);
        printer.term(self);
        printer.out
    }
}

struct TermPrinter<'a> {
    symbols: &'a Symbols,
    types: &'a Types,
    sigs: Signatures<'a>,
    out: String,
    depth: usize,
}

fn short_said(text: &CitedText<Cited>) -> String {
    let full = Plainly(text).to_string();
    let mut out = String::with_capacity(full.len());
    for (idx, chunk) in full.split('`').enumerate() {
        if idx % 2 == 1 {
            out.push_str(chunk.rsplit('.').next().unwrap_or(chunk));
        } else {
            out.push_str(chunk);
        }
    }
    out
}

fn shown_error(why: &Reported) -> String {
    Diags::of(why)
        .into_iter()
        .next()
        .map_or_else(String::new, |diag| diag.what().to_string())
}

fn callee_kind(callee: Callee) -> &'static str {
    match callee {
        Callee::Fn(_) => "call fn",
        Callee::Method(_) => "call inherent op",
        Callee::Provided(_) => "answer of op on a value",
        Callee::Made(StepMade::Effect(_)) => "call effect",
        Callee::Made(StepMade::Method(_)) => "call framed inherent op",
        Callee::Made(StepMade::Op(_)) => "call op",
        Callee::Made(StepMade::Provided(_)) => "call op on a value",
    }
}

impl<'a> TermPrinter<'a> {
    fn new(signed: &'a SignedFiles) -> TermPrinter<'a> {
        TermPrinter {
            symbols: signed.names().symbols(),
            types: signed.types(),
            sigs: signed.sigs(),
            out: String::new(),
            depth: 0,
        }
    }

    fn place(&self, place: StatePlace) -> String {
        match place {
            StatePlace::Var(id) => format!("var {}", self.symbols.show(id.symbol())),
            StatePlace::Instance(id) => format!("instance {}", self.symbols.show(id.symbol())),
            StatePlace::Store(id) => format!("store {}", self.symbols.show(id.symbol())),
        }
    }

    fn ty(&self, ty: fair_types::kind::TyId) -> String {
        short_said(&self.types.said(ty, self.symbols))
    }

    fn member(&self, path: &fair_value::MemberPath) -> String {
        short_said(&path.said(self.symbols))
    }

    fn num(&self, kind: NumKind) -> String {
        short_said(&kind.said(self.symbols))
    }

    fn place_path(&self, place: &Place<Viewed<'_>>) -> String {
        let root = match place.root {
            PlaceRoot::Local(local) => format!("local {}", local.name().as_str()),
            PlaceRoot::Held(held) => self.place(held),
        };
        let fields: Vec<_> = place
            .fields
            .iter()
            .map(|field| self.symbols.show(field.symbol()))
            .collect();
        if fields.is_empty() {
            root
        } else {
            format!("{} of {root}", fields.join(" of "))
        }
    }

    fn domain(&self, domain: &Domain<Viewed<'_>>, nth: &mut usize) -> String {
        match domain {
            Domain::Collection(_) => {
                let place = *nth;
                *nth += 1;
                format!("in #{place}")
            }
            Domain::Type(ty) => format!("in type {}", self.ty(*ty)),
            Domain::Range(range) => {
                let (low, high) = (*nth, *nth + 1);
                *nth += 2;
                format!("in #{low} .. #{high} at {}", self.num(range.at))
            }
        }
    }

    fn inits(&self, spreads: usize, fields: &[(FieldId, FieldSource<Viewed<'_>>)]) -> String {
        let mut given_nth = spreads;
        let each: Vec<_> = fields
            .iter()
            .map(|(field, from)| {
                let name = self.symbols.get(field.symbol()).name().as_str();
                match from {
                    FieldSource::Given { punned: true, .. } => {
                        given_nth += 1;
                        name.to_owned()
                    }
                    FieldSource::Given { punned: false, .. } => {
                        let nth = given_nth;
                        given_nth += 1;
                        format!("{name} = #{nth}")
                    }
                    FieldSource::Spread {
                        spread: idx,
                        field: src_field,
                    } => {
                        format!(
                            "{name} ← spread {idx}.{}",
                            self.symbols.show(src_field.symbol())
                        )
                    }
                    FieldSource::Default => format!("{name} ← default"),
                }
            })
            .collect();
        each.join(", ")
    }

    fn common(&self, at: &Common) -> String {
        match at {
            Common::At(ty) => format!("at {}", self.ty(*ty)),
            Common::Fields { at, fields } => {
                let each: Vec<_> = fields
                    .iter()
                    .map(|field| self.symbols.show(field.symbol()))
                    .collect();
                format!("at {} by the fields {}", self.ty(*at), each.join(", "))
            }
        }
    }

    fn cond(cond: Cond<Viewed<'_>>) -> String {
        format!("where, of {}", cond.it.name().as_str())
    }

    fn shown_types(&self, types: &[TypeArg<Viewed<'_>>]) -> String {
        let given: Vec<_> = types
            .iter()
            .map(|ty| {
                ty.ty()
                    .map_or_else(|| "not read".to_owned(), |ty| self.ty(ty))
            })
            .collect();
        if given.is_empty() {
            String::new()
        } else {
            format!("[{}]", given.join(", "))
        }
    }

    fn coercion(&self, how: &Coercion) -> String {
        Plainly(&how.said(self.types, self.symbols)).to_string()
    }

    fn pat(&self, pat: PatRef<'_>) -> String {
        match pat.form() {
            Pat::Wild => "_".to_owned(),
            Pat::Bind(local) => format!("@{}", local.name().as_str()),
            Pat::Any(pats) => {
                let shown: Vec<_> = pats.iter().map(|one| self.pat(*one)).collect();
                format!("{{{}}}", shown.join(", "))
            }
            Pat::Error(why) => format!("ERROR {}", shown_error(&why)),
            Pat::Test(test, _) => match test {
                Test::Arm(of, fields) => {
                    let name = self.symbols.show(of.symbol());
                    if fields.is_empty() {
                        return name;
                    }
                    let each: Vec<_> = fields
                        .iter()
                        .map(|(field, sub)| {
                            let field = self.symbols.get(field.symbol()).name().as_str();
                            format!("{field} is {}", self.pat(*sub))
                        })
                        .collect();
                    format!("{name} {{ {} }}", each.join(", "))
                }
                Test::Value(term) => {
                    let mut value = TermPrinter {
                        out: String::new(),
                        depth: 0,
                        ..*self
                    };
                    value.term(term);
                    let line = value.out.lines().next().unwrap_or_default();
                    format!("the value ({line})")
                }
                Test::Written(written) => self.written_lit(&written),
                Test::Number(low, high) => {
                    let one = |number: &PatNum| {
                        let sign = if number.negative { "-" } else { "" };
                        let unit = number.unit.map(|unit| self.symbols.show(unit.symbol()));
                        format!("{sign}{}{}", number.value, unit.unwrap_or_default())
                    };
                    match high {
                        Some(high) => format!("{} .. {}", one(&low), one(&high)),
                        None => one(&low),
                    }
                }
                Test::InType(Some(local), ty) => {
                    format!("@{} ∈ {}", local.name(), self.ty(ty))
                }
                Test::InType(None, ty) => format!("∈ {}", self.ty(ty)),
                Test::List(items, rest) => {
                    let shown: Vec<_> = items.iter().map(|one| self.pat(*one)).collect();
                    let rest = rest.map(|rest| format!(", ...{}", self.pat(rest)));
                    format!("[{}{}]", shown.join(", "), rest.unwrap_or_default())
                }
                Test::Tuple(items) => {
                    let shown: Vec<_> = items.iter().map(|one| self.pat(*one)).collect();
                    format!("({})", shown.join(", "))
                }
            },
        }
    }

    fn term(&mut self, t: TermRef<'_>) {
        let form = t.form();
        let head = self.head(&form);
        let indent = "  ".repeat(self.depth);
        let ty = self.ty(t.ty());
        let _ = writeln!(self.out, "{indent}{head} : {ty}");
        self.depth += 1;
        let parts: Vec<TermRef<'_>> = form.all_parts();
        for part in parts {
            self.term(part);
        }
        self.depth -= 1;
    }

    fn head(&self, form: &Form<Viewed<'_>>) -> String {
        match form {
            Form::Known(written) => self.written(written),
            Form::Op(op) => self.op(op),
            Form::Computed(op, types, _) => {
                let given = self.shown_types(types);
                format!("computed {}{given}", op.word())
            }
            Form::Local(local) => format!("local {}", local.name().as_str()),
            Form::Held(held) => self.place(*held),
            Form::Primed(place) => format!("after the step, {}", self.place_path(place)),
            Form::Atom(Atom::Const(id)) => format!("const {}", self.symbols.show(id.symbol())),
            Form::Atom(Atom::Value(id)) => format!("value {}", self.symbols.show(id.symbol())),
            Form::Call(callee, types, _) => {
                let shown = self.shown_types(types);
                let target = match callee.stepped_on_value(self.sigs) {
                    Some((op, Some(answer))) => format!(
                        "{} by {}",
                        self.symbols.show(op.symbol()),
                        self.symbols.show(answer.symbol())
                    ),
                    Some((op, None)) => self.symbols.show(op.symbol()),
                    None => self.symbols.show(callee.symbol()),
                };
                format!("{} {target}{shown}", callee_kind(*callee))
            }
            Form::Gave(_) => "what the call gave".to_owned(),
            Form::Binder(binder) => self.binder(binder),
            Form::Match(_, arms) => {
                let mut cases = Vec::new();
                for arm in arms {
                    let pats: Vec<_> = arm.pats.iter().map(|pat| self.pat(*pat)).collect();
                    let reached = if arm.unreached.is_some() {
                        " (no value reaches it)"
                    } else {
                        ""
                    };
                    let guard = if arm.when.is_some() { " when" } else { "" };
                    cases.push(if pats.is_empty() {
                        format!("else{guard}{reached}")
                    } else {
                        format!("{}{guard}{reached}", pats.join(", "))
                    });
                }
                format!("match | {}", cases.join(" | "))
            }
            Form::Takes(cases) => {
                let shown: Vec<_> = cases.iter().map(|(_, pat)| self.pat(*pat)).collect();
                format!("is {}", shown.join(", "))
            }
            Form::Narrowed(_) => "narrowed".to_owned(),
            Form::Temporal(op) => op.to_string(),
            Form::Undecided(undecided) => self.undecided(undecided),
            Form::Error(why, _) => format!("ERROR {}", shown_error(why)),
        }
    }

    fn written(&self, written: &Written<Viewed<'_>>) -> String {
        match written {
            Written::Truth(truth) => format!("lit {truth}"),
            Written::Number(number) => match number.unit {
                None => format!("lit {}", number.value),
                Some(unit) => {
                    format!(
                        "lit {} of {}",
                        number.value,
                        self.symbols.show(unit.symbol())
                    )
                }
            },
            Written::Text(text) => format!("lit {text:?}"),
            Written::None => "lit none".to_owned(),
            Written::Template(parts) => format!("lit {parts}"),
            Written::Name(sym) => {
                let kind = sym.kind().text();
                format!("name of the {kind} {}", self.symbols.show(*sym))
            }
            Written::Member(path) => format!("member {}", self.member(path)),
            Written::Type(ty) => format!("type {}", self.ty(*ty)),
            Written::Check(code) => format!("check {code}"),
            Written::EmptyMap => "empty map".to_owned(),
        }
    }

    fn written_lit(&self, written: &Written<Viewed<'_>>) -> String {
        match written {
            Written::Truth(truth) => truth.to_string(),
            Written::Number(number) => match number.unit {
                None => number.value.to_string(),
                Some(unit) => {
                    format!("{} of {}", number.value, self.symbols.show(unit.symbol()))
                }
            },
            Written::Text(text) => format!("{text:?}"),
            Written::None => "none".to_owned(),
            Written::Template(parts) => parts.to_string(),
            Written::Name(sym) => self.symbols.show(*sym),
            Written::Member(path) => self.member(path),
            Written::Type(ty) => self.ty(*ty),
            Written::Check(code) => code.to_string(),
            Written::EmptyMap => "{}".to_owned(),
        }
    }

    fn op(&self, op: &Operation<Viewed<'_>>) -> String {
        match op {
            Operation::Not { .. } => Punct::Not.spelling().to_owned(),
            Operation::Logic(op, ..) => op.to_string(),
            Operation::Equal(at, ..) => format!("{} {}", Punct::Eq.spelling(), self.common(at)),
            Operation::Order(op, at, ..) => format!("{op} at {}", self.num(*at)),
            Operation::Arith(op, rule, ..) => {
                let (l, r, gives) = (
                    self.num(rule.left),
                    self.num(rule.right),
                    self.num(rule.gives),
                );
                format!("{op} by the rule {l} {op} {r} → {gives}")
            }
            Operation::Neg(at, _) => format!("negate at {}", self.num(*at)),
            Operation::SetOp(op, ..) => op.to_string(),
            Operation::Subset(..) => Punct::SubsetOf.spelling().to_owned(),
            Operation::Concat(..) => Punct::Concat.spelling().to_owned(),
            Operation::List(_) => "list".to_owned(),
            Operation::Set(_) => "set".to_owned(),
            Operation::Map(_) => "map".to_owned(),
            Operation::Tuple(_) => "tuple".to_owned(),
            Operation::Range(..) => "range".to_owned(),
            Operation::Field(field, _) => format!("field {}", self.symbols.show(field.symbol())),
            Operation::TupleIndex(idx, _) => format!("tuple index {idx}"),
            Operation::ArmField(fields, _) => {
                let each: Vec<_> = fields
                    .iter()
                    .map(|field| self.symbols.show(field.symbol()))
                    .collect();
                format!("field of whichever arm: {}", each.join(" | "))
            }
            Operation::Fill(_) => "fill".to_owned(),
            Operation::Coerce(how, _) => format!("coerce {}", self.coercion(how)),
            Operation::Make {
                of,
                spreads,
                fields,
            } => {
                let shown = self.inits(spreads.len(), fields);
                match of {
                    Constructed::Variant(variant) => {
                        format!(
                            "variant {} {{ {shown} }}",
                            self.symbols.show(variant.symbol())
                        )
                    }
                    Constructed::Record(record) => {
                        format!(
                            "record {} {{ {shown} }}",
                            self.symbols.show(record.symbol())
                        )
                    }
                }
            }
            Operation::Member { of, at, .. } => {
                let domain = match of {
                    MemberIn::Collection(..) => "the members of".to_owned(),
                    MemberIn::Type(ty, _) => format!("the type {}", self.ty(*ty)),
                    MemberIn::Range(range) => format!("a range at {}", self.num(range.at)),
                };
                format!("{} {domain}, {}", Punct::In.spelling(), self.common(at))
            }
        }
    }

    fn binder(&self, binder: &Binder<Viewed<'_>>) -> String {
        let mut nth = 0;
        match binder {
            Binder::Value {
                quant,
                vars,
                over,
                filter,
                ..
            } => {
                let vars: Vec<_> = vars.iter().map(|var| var.name().as_str()).collect();
                let domain = self.domain(over, &mut nth);
                let filter = filter.map_or("", |_| " where");
                format!("{quant} {} {domain}{filter}", vars.join(", "))
            }
            Binder::ByKeys {
                greatest,
                vars,
                over,
                filter,
                keys,
            } => {
                let quant = if *greatest {
                    Binding::Greatest
                } else {
                    Binding::Least
                };
                let vars: Vec<_> = vars.iter().map(|var| var.name().as_str()).collect();
                let domain = self.domain(over, &mut nth);
                let filter = filter.map(|_| {
                    nth += 1;
                    " where"
                });
                let keys: Vec<_> = keys
                    .iter()
                    .enumerate()
                    .map(|(at, (_, desc))| {
                        let direction = if *desc { " desc" } else { "" };
                        format!("#{}{direction}", nth + at)
                    })
                    .collect();
                format!(
                    "{quant} {} {domain}{} by {}",
                    vars.join(", "),
                    filter.unwrap_or_default(),
                    keys.join(", ")
                )
            }
        }
    }

    fn undecided(&self, undecided: &Undecided<Viewed<'_>>) -> String {
        match undecided {
            Undecided::Hole { bound, interim } => {
                let mut nth = 0;
                let bound = bound.map(|bound| match bound {
                    HoleLimit::In(domain) => format!(" {}", self.domain(&domain, &mut nth)),
                    HoleLimit::Where(cond) => {
                        nth += 1;
                        format!(" {}", Self::cond(cond))
                    }
                });
                let interim = interim.map(|_| format!(" interim #{nth}"));
                format!(
                    "hole{}{}",
                    bound.unwrap_or_default(),
                    interim.unwrap_or_default()
                )
            }
            Undecided::Among { of, holds } => {
                let mut nth = 0;
                let domain = self.domain(of, &mut nth);
                let cond = holds.map(|cond| format!(" {}", Self::cond(cond)));
                format!("free {domain}{}", cond.unwrap_or_default())
            }
            Undecided::Extreme(_) => "free extreme".to_owned(),
        }
    }
}
