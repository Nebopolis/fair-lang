//! The consts, declared values and defaults that come back to themselves:
//! what gives one reads it again, so nothing gives it a value.

use std::collections::BTreeMap;

use fair_base::{Cited, CitedText};
use fair_lang_base::{ErrorCode, Reported, Span, error_code};
use fair_names::cycle::{Cycles, Graph, said};
use fair_names::symbols::{AnswerId, Callable, ConstId, Group, OpId, RecordId, Sym, ValueId};
use fair_syntax::NodeRef;
use fair_terms::{Atom, BodyRead, Form};
use fair_types::SignedFiles;
use fair_types::codes::TypesCode;

use crate::calls::Calls;
use crate::conditions::{Condition, running_given};
use crate::elaborated::Bodies;
use crate::form::Valued;

/// What one body gives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Given {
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
    signed: &'s SignedFiles,
}

impl GivenBy<'_> {
    fn of<'s>(
        starts: &[Valued],
        bodies: &Bodies,
        calls: &Calls,
        signed: &'s SignedFiles,
    ) -> GivenBy<'s> {
        let provided = provided(signed);
        let declared = declared_values(signed);
        let running_given = running_given(bodies, calls, signed);
        let given = |read: BodyRead| -> Vec<Given> {
            let value = |of: &Sym| Valued::of(*of).map(Given::Value);
            match read {
                BodyRead::Call(callee) => match callee.of_any_provider() {
                    Some(op) => (provided.get(&op).into_iter().flatten())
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
                BodyRead::Each(ty) => (signed.declared_records_listed(ty).iter())
                    .filter_map(|record| declared.get(record))
                    .flat_map(|values| values.iter().filter_map(value))
                    .collect(),
                BodyRead::Tested(_) | BodyRead::Filled(..) => Vec::new(),
            }
        };
        let asked = |read: BodyRead| {
            let run = Condition::run_by(read, &running_given, signed).into_iter();
            run.map(|(of, _)| Given::Asked(of))
        };
        let mut reads = BTreeMap::new();
        let mut open: Vec<Given> = starts.iter().copied().map(Given::Value).collect();
        while let Some(of) = open.pop() {
            if reads.contains_key(&of) {
                continue;
            }
            let root = match of {
                Given::Called(of) => bodies.sound(of).map(|body| body.root()),
                Given::Value(of) => bodies.sound(of).map(|body| body.root()),
                Given::Asked(of) => bodies.sound(of.of).map(|body| body.root()),
            };
            // What the design leaves undecided is given by no body, only bounded.
            let root = root.filter(|root| !matches!(root.form(), Form::Undecided(_)));
            let read: Vec<(Given, NodeRef)> = (root.into_iter())
                .flat_map(|root| root.body().bodies_read())
                .flat_map(|(read, at)| {
                    let given = given(read).into_iter().chain(asked(read));
                    given.map(move |to| (to, at))
                })
                .collect();
            open.extend(read.iter().map(|(to, _)| *to));
            reads.insert(of, read);
        }
        GivenBy { reads, signed }
    }
}

impl Graph for GivenBy<'_> {
    type Node = Given;

    fn next(&self, node: Given) -> impl Iterator<Item = (Given, Span)> {
        let files = self.signed.names().files();
        let read = self.reads.get(&node).into_iter().flatten();
        read.map(|(to, at)| (*to, files.span(*at)))
    }
}

impl Cycles for GivenBy<'_> {
    const CODE: ErrorCode = error_code!(TypesCode::Recursion);

    fn says(&self, cycle: &[Given]) -> CitedText<Cited> {
        CitedText::new()
            .text("this value comes back to itself, so nothing gives it: ")
            .then(&said(cycle, self.signed.names().symbols()))
    }
}

/// Each of `values`, and each other value on a circle with one, that comes
/// back to itself, with the error of the circle.
pub(crate) fn circles(
    values: &[Valued],
    bodies: &Bodies,
    calls: &Calls,
    signed: &SignedFiles,
) -> Vec<(Valued, Reported)> {
    let given = GivenBy::of(values, bodies, calls, signed);
    let circles = given.cycles(values.iter().copied().map(Given::Value));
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

/// Each value the design or std declares of each std record, by that record:
/// what listing its values reads.
pub(crate) fn declared_values(signed: &SignedFiles) -> BTreeMap<RecordId, Vec<Sym>> {
    let (sigs, types) = (signed.sigs(), signed.types());
    let mut declared: BTreeMap<RecordId, Vec<Sym>> = BTreeMap::new();
    for sym in signed.names().symbols().ids() {
        let ty = match (ValueId::of(sym), ConstId::of(sym)) {
            (Some(value), _) => sigs.value(value),
            (_, Some(constant)) => sigs.of(constant).ok().copied(),
            (None, None) => None,
        };
        if let Some(record) = ty.and_then(|ty| types.ty(ty).laid_out_by()) {
            declared.entry(record).or_default().push(sym);
        }
    }
    declared
}
