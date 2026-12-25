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
        todo!()
    }

    /// Whether the value of `term` may hold the value: none where the term
    /// reads it in another way than to compare it or to hand it on.
    fn holds(&mut self, term: TermRef<'m>) -> Option<bool> {
        todo!()
    }

    /// Whether each of `terms` may hold it.
    fn each(&mut self, terms: &[TermRef<'m>]) -> Option<Vec<bool>> {
        todo!()
    }

    /// Whether one of `terms` may hold it.
    fn any(&mut self, terms: &[TermRef<'m>]) -> Option<bool> {
        todo!()
    }

    /// That `terms` compare it at most, and none holds it.
    fn without(&mut self, terms: &[TermRef<'m>]) -> Option<bool> {
        todo!()
    }

    /// That `terms` compare it at most, where what they say is a truth or a
    /// count, which holds none.
    fn compared(&mut self, terms: &[TermRef<'m>]) -> Option<bool> {
        todo!()
    }

    fn operation(&mut self, term: TermRef<'m>, op: &Operation<Viewed<'m>>) -> Option<bool> {
        todo!()
    }

    /// The kind of the list or the set type `ty`.
    fn listed(&self, ty: TyId) -> Option<CollectionKind> {
        todo!()
    }

    /// What the check computes: an op that moves members about, and compares
    /// them. A set that holds the value lists it where its own order puts it.
    fn computed(&mut self, term: TermRef<'m>, op: Op, args: &[TermRef<'m>]) -> Option<bool> {
        todo!()
    }

    /// A call, by the body of what is called. What no body gives, or a rule
    /// states something of, may read each part of what it is given.
    fn call(&mut self, callee: Callee, args: &[TermRef<'m>]) -> Option<bool> {
        todo!()
    }

    /// Whether each member a binder binds may hold the value.
    fn members(&mut self, over: &Domain<Viewed<'m>>) -> Option<bool> {
        todo!()
    }

    fn binder(&mut self, term: TermRef<'m>, binder: &Binder<Viewed<'m>>) -> Option<bool> {
        todo!()
    }

    /// That the pattern `pat` compares at most what it is of, which may hold
    /// the value where `held`: each local it binds may then hold it too.
    fn pattern(&mut self, pat: PatRef<'m>, held: bool) -> Option<()> {
        todo!()
    }
}
