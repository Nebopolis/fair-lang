//! The consts, declared values and defaults that come back to themselves:
//! what gives one reads it again, so nothing gives it a value.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::{ErrorCode, Reported, Span, error_code};
use fair_names::cycle::{Cycles, Graph, said};
use fair_names::symbols::{AnswerId, Callable, Group, OpId, RecordId, Sym};
use fair_syntax::NodeRef;
use fair_terms::{Atom, BodyRead, CallRef, Form, TermRef};
use fair_types::SignedFiles;
use fair_types::codes::TypesCode;
use fair_types::kind::TyId;

use crate::conditions::Condition;
use crate::elaborated::{Bodies, calls_reading_design, declared_type};
use crate::form::Valued;
use crate::names::{FieldsRead, Names};
use crate::std_items::Vocab;

/// What one body gives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Given {
    /// What a call of this gives.
    Called(Callable),
    /// This value, read with nothing bound.
    Value(Valued),
    /// Whether this condition holds of a value.
    Asked(Condition),
}

impl From<Given> for Sym {
    fn from(given: Given) -> Sym {
        match given {
            Given::Called(of) => of.symbol(),
            Given::Value(of) => of.symbol(),
            Given::Asked(of) => of.into(),
        }
    }
}

/// The bodies that give some values, and those that give what they read, each
/// with what it reads and where.
struct GivenBy<'s> {
    reads: BTreeMap<Given, Vec<(Given, NodeRef)>>,
    /// Whether one of the bodies reads a value by its name.
    read_by_name: bool,
    provided: BTreeMap<OpId, Vec<AnswerId>>,
    /// The record of each declared value.
    record_of: BTreeMap<Sym, RecordId>,
    source: Source<'s>,
}

/// The bodies of a design, and what is read beside them.
#[derive(Clone, Copy)]
pub(crate) struct Source<'s> {
    pub(crate) bodies: &'s Bodies,
    pub(crate) signed: &'s SignedFiles,
    pub(crate) vocab: &'s Vocab,
    /// The callables that run the conditions of the types they are given.
    pub(crate) running_given: &'s BTreeSet<Callable>,
}

impl Source<'_> {
    /// The type whose declared values `call` gives. None for every other call, and where the
    /// type reads a type parameter, so that which values they are is known at a call alone.
    pub(crate) fn listed_by(self, call: CallRef<'_>) -> Option<TyId> {
        declared_type(call, self.vocab).filter(|ty| self.signed.tells_declared(*ty))
    }
}

impl<'s> GivenBy<'s> {
    fn of(starts: impl Iterator<Item = Given>, source: Source<'s>) -> GivenBy<'s> {
        let mut given = GivenBy {
            reads: BTreeMap::new(),
            read_by_name: false,
            provided: provided(source.signed),
            record_of: records_declared(source.signed),
            source,
        };
        let starts: Vec<Given> = starts.collect();
        given.follow(starts.clone());
        if given.read_by_name {
            for start in starts {
                given.follow_names(start);
            }
        }
        given
    }

    /// The term that gives `of`.
    fn root(&self, of: Given) -> Option<TermRef<'s>> {
        let bodies = self.source.bodies;
        match of {
            Given::Called(of) => bodies.sound(of).map(|body| body.root()),
            Given::Value(of) => bodies.sound(of).map(|body| body.root()),
            Given::Asked(of) => bodies.sound(of.of).map(|body| body.root()),
        }
    }

    /// Each body that gives what `read` reads, none for a read by a name.
    fn given(&self, read: BodyRead) -> Vec<Given> {
        match read {
            BodyRead::Call(callee) => match callee.of_any_provider() {
                Some(op) => (self.provided.get(&op).into_iter().flatten())
                    .map(|answer| Given::Called(Callable::Answer(*answer)))
                    .collect(),
                None => (callee.body().into_iter())
                    .filter_map(|routine| Callable::of(routine.symbol()))
                    .map(Given::Called)
                    .collect(),
            },
            BodyRead::Named(Atom::Const(of)) => vec![Given::Value(Valued::Const(of))],
            BodyRead::Named(Atom::Value(of)) => vec![Given::Value(Valued::Line(of))],
            BodyRead::Default(field) => vec![Given::Value(Valued::Default(field))],
            BodyRead::Each(_) | BodyRead::Tested(_) | BodyRead::Filled(..) => {
                let run = Condition::run_by(read, self.source.running_given, self.source.signed);
                run.into_iter().map(|(of, _)| Given::Asked(of)).collect()
            }
            BodyRead::ByName(_) => Vec::new(),
        }
    }

    /// Adds what each of `open` reads, and what gives that.
    fn follow(&mut self, mut open: Vec<Given>) {
        let source = self.source;
        while let Some(of) = open.pop() {
            if self.reads.contains_key(&of) {
                continue;
            }
            // What the design leaves undecided is given by no body, only bounded.
            let root = (self.root(of)).filter(|root| !matches!(root.form(), Form::Undecided(_)));
            let mut reads: Vec<(Given, NodeRef)> = Vec::new();
            for body in root.into_iter().map(TermRef::body) {
                for (read, at) in body.bodies_read() {
                    self.read_by_name |= matches!(read, BodyRead::ByName(_));
                    reads.extend(self.given(read).into_iter().map(|to| (to, at)));
                }
                for call in calls_reading_design(body, source.vocab) {
                    let listed = source.listed_by(call).into_iter();
                    let values = listed.flat_map(|ty| source.signed.declared_of(ty));
                    let values = values.filter_map(Valued::of).map(Given::Value);
                    reads.extend(values.map(|to| (to, call.term.at())));
                }
            }
            open.extend(reads.iter().map(|(to, _)| *to));
            self.reads.insert(of, reads);
        }
    }

    /// Adds, to what `of` reads, each value that a body on the way to it reads by its name.
    fn follow_names(&mut self, of: Given) {
        loop {
            let names = self.names_from(of);
            let layouts = self.source.signed.names().layouts();
            let mut added: BTreeSet<(Given, NodeRef)> = BTreeSet::new();
            for (value, record) in self.named(&names) {
                let as_it = |to: RecordId| to == record || layouts.takes(record, to);
                let read = names.by_name.iter().filter(|(to, _)| as_it(*to));
                added.extend(read.map(|(_, at)| (value, *at)));
            }
            for had in self.reads.get(&of).into_iter().flatten() {
                added.remove(had);
            }
            if added.is_empty() {
                return;
            }
            self.reads.entry(of).or_default().extend(&added);
            self.follow(added.into_iter().map(|(to, _)| to).collect());
        }
    }

    /// Each declared value that one of `names` may name, with its record.
    fn named(&self, names: &Names) -> Vec<(Given, RecordId)> {
        let of = |of: &Sym| Some((Given::Value(Valued::of(*of)?), *self.record_of.get(of)?));
        match names.stated() {
            Some(stated) => stated.iter().filter_map(of).collect(),
            None => self.record_of.keys().filter_map(of).collect(),
        }
    }

    /// What `of` and each body that gives it say of names.
    fn names_from(&self, of: Given) -> Names {
        let mut names = Names::default();
        for of in self.reach(of) {
            self.add_names(of, &mut names);
        }
        names
    }

    /// The names that `of` may hold, where others read `reads` of it.
    fn names_held(&self, of: Given, reads: FieldsRead) -> Names {
        let mut names = Names::held(reads);
        let mut met = BTreeSet::new();
        let mut open = vec![of];
        while !open.is_empty() {
            for of in open {
                if met.insert(of) {
                    self.add_names(of, &mut names);
                }
            }
            let reads = met.iter().filter_map(|of| self.reads.get(of)).flatten();
            open = reads
                .filter(|(to, at)| !met.contains(to) && names.may_come_by(*at))
                .map(|(to, _)| *to)
                .collect();
        }
        names
    }

    fn add_names(&self, of: Given, names: &mut Names) {
        let default = match of {
            Given::Value(of) => of.default_of(),
            Given::Called(_) | Given::Asked(_) => None,
        };
        if let Some(root) = self.root(of) {
            names.add((root, default), self.source);
        }
    }
}

/// Whether every way from a name to the value it names, and on to a name in that value, ends,
/// by the names in fields that the body of `of` and those it calls read.
pub(crate) fn names_end(of: Given, source: Source<'_>) -> bool {
    let values = records_declared(source.signed).into_keys();
    let values: Vec<Given> = (values.filter_map(Valued::of)).map(Given::Value).collect();
    let given = GivenBy::of(values.iter().copied().chain([of]), source);
    let reads = given.names_from(of).reads;
    let mut left: Vec<(Given, Vec<Given>)> = Vec::new();
    for value in values {
        let held = given.names_held(value, reads.clone());
        let named = given.named(&held).into_iter().map(|(named, _)| named);
        left.push((value, named.collect()));
    }
    // Takes away each value that holds no name of one that is left, till there is none.
    loop {
        let on: BTreeSet<Given> = left.iter().map(|(of, _)| *of).collect();
        left.retain(|(_, named)| named.iter().any(|of| on.contains(of)));
        if left.len() == on.len() {
            return left.is_empty();
        }
    }
}

impl Graph for GivenBy<'_> {
    type Node = Given;

    fn next(&self, node: Given) -> impl Iterator<Item = (Given, Span)> {
        let files = self.source.signed.names().files();
        let read = self.reads.get(&node).into_iter().flatten();
        read.map(|(to, at)| (*to, files.span(*at)))
    }
}

impl Cycles for GivenBy<'_> {
    const CODE: ErrorCode = error_code!(TypesCode::Recursion);

    fn says(&self, cycle: &[Given]) -> CitedText<Cited> {
        CitedText::new()
            .text("this value comes back to itself, so nothing gives it: ")
            .then(&said(cycle, self.source.signed.names().symbols()))
    }
}

/// Each of `values`, and each other value on a circle with one, that comes
/// back to itself, with the error of the circle.
pub(crate) fn circles(values: &[Valued], source: Source<'_>) -> Vec<(Valued, Reported)> {
    let starts = values.iter().copied().map(Given::Value);
    let circles = GivenBy::of(starts.clone(), source).cycles(starts);
    let on = circles.into_iter().flat_map(|(circle, why)| {
        circle.into_iter().filter_map(move |given| match given {
            Given::Value(of) => Some((of, why.clone())),
            Given::Called(_) | Given::Asked(_) => None,
        })
    });
    on.collect()
}

/// Each provider's definition of each op.
fn provided(signed: &SignedFiles) -> BTreeMap<OpId, Vec<AnswerId>> {
    let mut provided: BTreeMap<OpId, Vec<AnswerId>> = BTreeMap::new();
    for answer in (signed.names().symbols().ids()).filter_map(AnswerId::of) {
        if let Ok(sig) = signed.sigs().of(answer) {
            provided.entry(sig.op).or_default().push(answer);
        }
    }
    provided
}

/// The record of each value that the design or std declares.
fn records_declared(signed: &SignedFiles) -> BTreeMap<Sym, RecordId> {
    let record = |of: Sym| signed.types().ty(signed.declared_ty(of)?).laid_out_by();
    let every = signed.names().symbols().ids();
    every
        .filter_map(|of: Sym| Some((of, record(of)?)))
        .collect()
}
