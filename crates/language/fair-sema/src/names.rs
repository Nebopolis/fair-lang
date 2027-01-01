//! Where the names that some bodies read a value by come from.

use std::collections::BTreeSet;

use fair_base::Parts as _;
use fair_names::symbols::{FieldId, RecordId, Sym};
use fair_syntax::NodeRef;
use fair_terms::{
    Binder, Domain, FieldSource, Form, Operation, Pat, PatRef, TermRef, Test, Written,
};

use crate::circles::Source;

/// What some bodies say of names.
#[derive(Default)]
pub(crate) struct Names {
    /// Each read of the value that a name names, by the record it is read as.
    pub(crate) by_name: Vec<(RecordId, NodeRef)>,
    /// Each declaration they name, with the field that holds the name where one does.
    stated: BTreeSet<(Sym, Option<FieldId>)>,
    pub(crate) reads: FieldsRead,
    /// Whether a name may come to them that no body states.
    is_open: bool,
    /// Where each term stands that may hold a name in turn, where those alone are read.
    holding: Option<BTreeSet<NodeRef>>,
}

/// The fields that some bodies read.
#[derive(Clone, Default)]
pub(crate) struct FieldsRead {
    /// Whether they may read any.
    any: bool,
    each: BTreeSet<FieldId>,
}

impl Names {
    /// None yet, for a value of which others read `reads`: what is added says only which names
    /// the value may hold.
    pub(crate) fn held(reads: FieldsRead) -> Names {
        Names {
            reads,
            holding: Some(BTreeSet::new()),
            ..Names::default()
        }
    }

    /// Whether what a term at `at` reads may give the value a name.
    pub(crate) fn may_come_by(&self, at: NodeRef) -> bool {
        self.holding
            .as_ref()
            .is_none_or(|holding| holding.contains(&at))
    }

    /// Each declaration of which a name may come, none where it may be of any. A name that a
    /// field holds comes only where a body reads the field.
    pub(crate) fn stated(&self) -> Option<BTreeSet<Sym>> {
        let is_read = |held: Option<FieldId>| {
            held.is_none_or(|field| self.reads.any || self.reads.each.contains(&field))
        };
        let stated = self.stated.iter().filter(|(_, held)| is_read(*held));
        (!self.is_open).then(|| stated.map(|(named, _)| *named).collect())
    }

    /// Adds what the body at `root` says, which `field` holds where it is a default.
    pub(crate) fn add(
        &mut self,
        (root, field): (TermRef<'_>, Option<FieldId>),
        source: Source<'_>,
    ) {
        let Source {
            bodies,
            signed,
            vocab,
            ..
        } = source;
        let may_name = |ty| signed.may_hold_a_name(ty);
        let mut open = vec![(root, field)];
        while let Some((term, held)) = open.pop() {
            if let Some(holding) = &mut self.holding {
                if !may_name(term.ty()) {
                    continue;
                }
                holding.insert(term.at());
            }
            let form = term.form();
            // A list, a tuple or a map holds the names in it where it is held itself.
            let mut within = None;
            match &form {
                Form::Known(Written::Name(of)) => {
                    self.stated.insert((*of, held));
                }
                Form::Op(Operation::Coerce(how, _)) => {
                    let by = how.names_read();
                    // Where it reads a name, what it gives holds the value and not the name.
                    within = held.filter(|_| by.is_empty());
                    self.by_name.extend(by.iter().map(|to| (*to, term.at())));
                }
                Form::Op(
                    Operation::List(_)
                    | Operation::Set(_)
                    | Operation::Tuple(_)
                    | Operation::Map(_),
                )
                | Form::Narrowed(_) => within = held,
                Form::Op(Operation::Field(field, _)) => {
                    self.reads.each.insert(*field);
                }
                Form::Op(Operation::ArmField(fields, _)) => self.reads.each.extend(fields.iter()),
                Form::Op(Operation::Make {
                    spreads, fields, ..
                }) => {
                    open.extend(spreads.iter().map(|spread| (*spread, None)));
                    for (field, source) in fields {
                        match source {
                            FieldSource::Given { term, .. } => open.push((*term, Some(*field))),
                            FieldSource::Spread { field: from, .. } if from != field => {
                                self.reads.each.insert(*from);
                            }
                            FieldSource::Spread { .. }
                            | FieldSource::Default
                            | FieldSource::Inherited(_) => {}
                        }
                    }
                    continue;
                }
                Form::Undecided(_) => {
                    self.is_open |= may_name(term.ty());
                    // What bounds a value that the design leaves undecided does not give it.
                    if term == root {
                        continue;
                    }
                }
                Form::Held(_) | Form::Primed(_) | Form::Gave(_) => {
                    self.is_open |= may_name(term.ty());
                }
                Form::Binder(
                    Binder::Value {
                        over: Domain::Type(ty),
                        ..
                    }
                    | Binder::ByKeys {
                        over: Domain::Type(ty),
                        ..
                    },
                ) => self.is_open |= may_name(*ty),
                Form::Call(callee, ..) => {
                    let computed = |of| vocab.computes(of) && !vocab.reads_design(of);
                    // Each value that it lists is a body on the way, and says its own names.
                    let listed = term.as_call().and_then(|call| source.listed_by(call));
                    // It gives a part of what it is given, by whichever field.
                    if callee.fn_id().is_some_and(computed) {
                        self.reads.any |= may_name(term.ty());
                    } else if listed.is_none()
                        && !callee.callable().is_some_and(|of| bodies.defines(of))
                    {
                        self.is_open |= may_name(term.ty());
                    }
                }
                Form::Computed(op, ..) if op.reads_design() => {
                    self.is_open |= may_name(term.ty());
                }
                _ => {}
            }
            self.read_patterns(form.all_parts());
            let parts: Vec<TermRef<'_>> = form.all_parts();
            open.extend(parts.into_iter().map(|part| (part, within)));
        }
    }

    fn read_patterns(&mut self, mut patterns: Vec<PatRef<'_>>) {
        while let Some(pattern) = patterns.pop() {
            let pattern = pattern.form();
            if let Pat::Test(Test::Arm(_, fields), _) = &pattern {
                self.reads
                    .each
                    .extend(fields.iter().map(|(field, _)| *field));
            }
            let inner: Vec<PatRef<'_>> = pattern.all_parts();
            patterns.extend(inner);
        }
    }
}
