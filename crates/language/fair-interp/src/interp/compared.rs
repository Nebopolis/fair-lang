//! Whether terms only compare a value: they ask whether it is the same as
//! another, or among others, and never read inside it. Then what they say of
//! it they say of each value that none of the others is, since a comparison
//! tells no two such values apart. Each form that hands a value on, or
//! compares it, is named here. Any other that a value reaches reads it.

use std::collections::BTreeSet;

use fair_names::symbols::{Callable, Sym};
use fair_sema::model::Modelled;
use fair_syntax::CollectionKind;
use fair_terms::{
    Binder, Binding, Callee, Domain, FieldSource, Form, LocalRef, MemberIn, Op, Operation, Pat,
    PatRef, TermRef, Test, Viewed, Written,
};
use fair_types::kind::{TyForm, TyId};

use super::forms::undecided_limits;

/// What a binder over every value of a type is read at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ReadOver {
    /// Each value it has.
    Each,
    /// Some of its values, which it may ask something of.
    Some {
        /// Whether it asks something of its values.
        asks: bool,
    },
}

/// The terms that may read a value of the type `ty`.
pub(super) struct Compares<'q, 'm> {
    pub(super) model: &'m Modelled,
    pub(super) ty: TyId,
    /// How a binder over every value of a type is read.
    pub(super) over: &'q dyn Fn(TyId) -> ReadOver,
    /// The locals whose value may hold it.
    held: BTreeSet<Sym>,
    /// The functions whose bodies are being read.
    under: Vec<Callable>,
}

impl<'q, 'm> Compares<'q, 'm> {
    /// Whether `terms` only compare a value that each of `vars` may hold.
    pub(super) fn only(
        model: &'m Modelled,
        ty: TyId,
        over: &'q dyn Fn(TyId) -> ReadOver,
        vars: &[LocalRef<'m>],
        terms: &[TermRef<'m>],
    ) -> bool {
        let mut reads = Compares {
            model,
            ty,
            over,
            held: vars.iter().map(|var| var.symbol()).collect(),
            under: Vec::new(),
        };
        // A term may read a local that a later one is found to hold it in.
        loop {
            let held = reads.held.len();
            if !terms.iter().all(|term| reads.holds(*term).is_some()) {
                return false;
            }
            if reads.held.len() == held {
                return true;
            }
        }
    }

    /// Whether the value of `term` may hold the value: none where the term
    /// reads it in another way than to compare it or to hand it on.
    fn holds(&mut self, term: TermRef<'m>) -> Option<bool> {
        match term.form() {
            Form::Known(_) | Form::Atom(_) | Form::Held(_) => Some(false),
            Form::Local(local) => Some(self.held.contains(&local.symbol())),
            Form::Narrowed(of) => self.holds(of),
            Form::Op(op) => self.operation(term, &op),
            Form::Computed(op, _, args) => self.computed(term, op, &args),
            Form::Call(callee, _, args) => self.call(callee, &args),
            Form::Binder(binder) => self.binder(term, &binder),
            Form::Match(subjects, arms) => {
                let held = self.each(&subjects)?;
                let mut holds = false;
                for arm in &arms {
                    for (pat, held) in arm.pats.iter().zip(&held) {
                        self.pattern(*pat, *held)?;
                    }
                    if let Some(when) = arm.when {
                        self.holds(when)?;
                    }
                    holds |= self.holds(arm.value)?;
                }
                Some(holds)
            }
            Form::Takes(tests) => {
                for (subject, pat) in &tests {
                    let held = self.holds(*subject)?;
                    self.pattern(*pat, held)?;
                }
                Some(false)
            }
            Form::Primed(_)
            | Form::Gave(_)
            | Form::Temporal(_)
            | Form::Undecided(_)
            | Form::Error(..) => None,
        }
    }

    /// Whether each of `terms` may hold it.
    fn each(&mut self, terms: &[TermRef<'m>]) -> Option<Vec<bool>> {
        terms.iter().map(|term| self.holds(*term)).collect()
    }

    /// Whether one of `terms` may hold it.
    fn any(&mut self, terms: &[TermRef<'m>]) -> Option<bool> {
        Some(self.each(terms)?.contains(&true))
    }

    /// That `terms` compare it at most, and none holds it.
    fn without(&mut self, terms: &[TermRef<'m>]) -> Option<bool> {
        (!self.any(terms)?).then_some(false)
    }

    /// That `terms` compare it at most, where what they say is a truth or a
    /// count, which holds none.
    fn compared(&mut self, terms: &[TermRef<'m>]) -> Option<bool> {
        self.any(terms).map(|_| false)
    }

    fn operation(&mut self, term: TermRef<'m>, op: &Operation<Viewed<'m>>) -> Option<bool> {
        match op {
            Operation::Not { of, .. } => self.compared(&[*of]),
            Operation::Logic(_, both) | Operation::Equal(_, _, both) | Operation::Subset(both) => {
                self.compared(both)
            }
            Operation::Order(_, _, both)
            | Operation::Arith(_, _, both)
            | Operation::Range(both)
            | Operation::Fill(both) => self.without(both),
            Operation::Neg(_, of) => self.without(&[*of]),
            Operation::SetOp(_, both) => self.any(both),
            // Two lists joined hold the members of each, and two texts are read.
            Operation::Concat(both) => match self.listed(term.ty()) {
                Some(_) => self.any(both),
                None => self.without(both),
            },
            Operation::List(items) | Operation::Set(items) | Operation::Tuple(items) => {
                self.any(items)
            }
            Operation::Map(pairs) => {
                let parts: Vec<_> = pairs.iter().flat_map(|(key, held)| [*key, *held]).collect();
                self.any(&parts)
            }
            Operation::Field(_, of) | Operation::TupleIndex(_, of) | Operation::ArmField(_, of) => {
                self.holds(*of)
            }
            Operation::Coerce(how, of) if how.changes_value() => self.without(&[*of]),
            Operation::Coerce(_, of) => self.holds(*of),
            Operation::Make {
                spreads, fields, ..
            } => {
                let mut parts = spreads.to_vec();
                for (_, from) in fields {
                    match from {
                        FieldSource::Given { term, .. } => parts.push(*term),
                        FieldSource::Spread { .. }
                        | FieldSource::Default
                        | FieldSource::Inherited(_) => {}
                    }
                }
                self.any(&parts)
            }
            Operation::Member { elem, of, .. } => match of {
                MemberIn::Collection(held, _) => self.compared(&[*elem, *held]),
                MemberIn::Type(..) => self.without(&[*elem]),
                MemberIn::Range(range) => self.without(&[*elem, range.low, range.high]),
            },
        }
    }

    /// The kind of the list or the set type `ty`.
    fn listed(&self, ty: TyId) -> Option<CollectionKind> {
        let types = self.model.signed().types();
        match types.kind(types.unrefined(ty)) {
            TyForm::Listed(form) => Some(form.kind),
            _ => None,
        }
    }

    /// What the check computes: an op that moves members about, and compares
    /// them. A set that holds the value lists it where its own order puts it.
    fn computed(&mut self, term: TermRef<'m>, op: Op, args: &[TermRef<'m>]) -> Option<bool> {
        let held = self.each(args)?;
        let is_set = self.listed(term.ty()) == Some(CollectionKind::Set);
        let is_list = |nth: usize| {
            let kind = args.get(nth).and_then(|arg| self.listed(arg.ty()));
            kind == Some(CollectionKind::List)
        };
        match (op, &held[..]) {
            (_, held) if !held.contains(&true) => Some(false),
            (Op::Lookup, [map, _]) => Some(*map),
            (Op::Keys | Op::SetOf | Op::UnionAll, _) if is_set => Some(true),
            (Op::Length, _) if self.listed(args.first()?.ty()).is_some() => Some(false),
            (Op::First | Op::Dedupe, _) | (Op::Take | Op::Drop | Op::Nth, [true, false])
                if is_list(0) =>
            {
                Some(true)
            }
            _ => None,
        }
    }

    /// A call, by the body of what is called. What no body gives, or a rule
    /// states something of, may read each part of what it is given.
    fn call(&mut self, callee: Callee, args: &[TermRef<'m>]) -> Option<bool> {
        let held = self.each(args)?;
        if !held.contains(&true) {
            return Some(false);
        }
        let of = callee.callable()?;
        let by = callee.read_by(self.model.signed().sigs())?;
        let body = self.model.bodies().sound(of)?;
        if self.under.contains(&of)
            || undecided_limits(body.root()).is_some()
            || self.model.promised(by).next().is_some()
        {
            return None;
        }
        let params = body.params();
        if params.len() != held.len() {
            return None;
        }
        let taken = params.iter().zip(&held).filter(|(_, held)| **held);
        self.held.extend(taken.map(|(param, _)| param.symbol()));
        self.under.push(of);
        let holds = self.holds(body.root());
        self.under.pop();
        holds
    }

    /// Whether each member a binder binds may hold the value.
    fn members(&mut self, over: &Domain<Viewed<'m>>) -> Option<bool> {
        match over {
            Domain::Collection(of) => self.holds(*of),
            Domain::Range(range) => self.without(&[range.low, range.high]),
            Domain::Type(ty) => {
                let types = self.model.signed().types();
                match (self.over)(*ty) {
                    // One of another type is not asked whether it is of this one.
                    ReadOver::Some { asks } if types.unrefined(*ty) == types.unrefined(self.ty) => {
                        (*ty == self.ty || !asks).then_some(true)
                    }
                    ReadOver::Each | ReadOver::Some { .. } => Some(false),
                }
            }
        }
    }

    fn binder(&mut self, term: TermRef<'m>, binder: &Binder<Viewed<'m>>) -> Option<bool> {
        let (vars, over, filter) = match binder {
            Binder::Value {
                vars, over, filter, ..
            }
            | Binder::ByKeys {
                vars, over, filter, ..
            } => (vars, over, filter),
        };
        let members = self.members(over)?;
        if members {
            self.held.extend(vars.iter().map(|var| var.symbol()));
        }
        if let Some(filter) = filter {
            self.holds(*filter)?;
        }
        match binder {
            Binder::Value { quant, body, .. } => match quant {
                Binding::Every | Binding::Some | Binding::Count => self.compared(&[*body]),
                Binding::Sum | Binding::Least | Binding::Greatest => self.without(&[*body]),
                Binding::Each => {
                    let in_order = match over {
                        Domain::Collection(of) => {
                            self.listed(of.ty()) == Some(CollectionKind::List)
                        }
                        Domain::Type(_) | Domain::Range(_) => false,
                    };
                    let is_list = self.listed(term.ty()) == Some(CollectionKind::List);
                    let holds = self.holds(*body)?;
                    (!members || in_order || !is_list).then_some(holds)
                }
            },
            // The first of those with one key is the first in the order of a set.
            Binder::ByKeys { keys, .. } => {
                let keys: Vec<_> = keys.iter().map(|(key, _)| *key).collect();
                self.without(&keys)?;
                (!members).then_some(false)
            }
        }
    }

    /// That the pattern `pat` compares at most what it is of, which may hold
    /// the value where `held`: each local it binds may then hold it too.
    fn pattern(&mut self, pat: PatRef<'m>, held: bool) -> Option<()> {
        match pat.form() {
            Pat::Wild => Some(()),
            Pat::Bind(local) => {
                if held {
                    self.held.insert(local.symbol());
                }
                Some(())
            }
            Pat::Any(each) => each.iter().try_for_each(|one| self.pattern(*one, held)),
            Pat::Error(_) => None,
            Pat::Test(test, _) => match test {
                Test::Arm(_, fields) => {
                    (fields.iter()).try_for_each(|(_, one)| self.pattern(*one, held))
                }
                Test::Tuple(each) => each.iter().try_for_each(|one| self.pattern(*one, held)),
                Test::List(each, rest) => {
                    (each.iter().chain(&rest)).try_for_each(|one| self.pattern(*one, held))
                }
                Test::Written(Written::Truth(_) | Written::None) => Some(()),
                Test::Value(of) => {
                    let of = self.holds(of)?;
                    (!held && !of).then_some(())
                }
                Test::Written(_) | Test::Number(..) => (!held).then_some(()),
                Test::InType(local, _) => {
                    let _ = local;
                    (!held).then_some(())
                }
            },
        }
    }
}
