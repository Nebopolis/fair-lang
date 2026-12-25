//! What an op's statement fixes of its answer: its result, and for a method that writes its
//! receiver, each field it writes, read out of a `where` or a rule stated as equations under
//! conjunctions, matches, guards and calls of functions whose bodies are such equations. A record
//! result may be stated field by field.

use std::collections::BTreeSet;

use fair_base::Parts as _;
use fair_names::symbols::{Callable, FieldId, FnId, Group as _, RecordId};
use fair_syntax::NodeRef;
use fair_terms::{
    Arm, Binder, Binding, Callee, Cond, Domain, Form, HoleLimit, LocalRef, Logic, Operation,
    PlaceRoot, TermRef, Undecided, Viewed,
};

use super::declared::{Declared, kind};
use crate::term::read_past;

/// What a statement leaves to be fixed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Unknown {
    /// The op's result.
    Result,
    /// A field of the op's result, a record its statement states field by field.
    Field(FieldId),
    /// The field of the receiver after the op, one its frame writes.
    Next(FieldId),
}

/// What must hold for a case of a [`Fixes::Guarded`] to fix its unknowns.
#[derive(Clone, Copy, Debug)]
pub enum Guard<'m> {
    /// The term holds. It reads only what is fixed already.
    Holds(TermRef<'m>),
    /// Some member of the collection `over`, bound to `local`, of which `holds` holds: the first
    /// such in the collection's order.
    Some {
        /// The local the member is bound to.
        local: LocalRef<'m>,
        /// The collection searched, which reads only what is fixed already.
        over: TermRef<'m>,
        /// What holds of the member.
        holds: TermRef<'m>,
    },
}

/// What a parameter of a function a statement calls stands for.
#[derive(Clone, Copy, Debug)]
pub enum Bound<'m> {
    /// The value of a term at the call, which reads only what is fixed already.
    Term(TermRef<'m>),
    /// An unknown the function's body fixes.
    Unknown(Unknown),
}

/// How a statement fixes its unknowns, in the order a computation fixes them.
#[derive(Clone, Debug)]
pub enum Fixes<'m> {
    /// The unknown is the term's value. The term reads the inputs, the locals the arms around it
    /// bind, and the unknowns fixed before it.
    Is(Unknown, TermRef<'m>),
    /// The field of the result, a bool, is this value: `¬ b` states it does not hold, as
    /// `b = false` would, and `b` that it does.
    Flag(FieldId, bool),
    /// The result is a value of the record `of`, each of whose fields `fields` fixes.
    Built {
        /// The record the result is.
        of: RecordId,
        /// How each of its fields is fixed, as [`Unknown::Field`]. A condition among
        /// `conditions` it reads names the result by the condition's own local.
        fields: Box<Fixes<'m>>,
        /// Each condition the result's type states of the whole value, which the value built
        /// must meet.
        conditions: Box<[Cond<Viewed<'m>>]>,
    },
    /// The first case whose guard holds fixes them, each case the same unknowns.
    Guarded {
        /// Each guard, in the order stated, with how its case fixes them.
        cases: Vec<(Guard<'m>, Fixes<'m>)>,
        /// Where the reader does not show that some guard holds at every input, the place that
        /// states the guards: no case may answer there.
        uncovered: Option<NodeRef>,
    },
    /// Each in turn, each reading only the unknowns fixed before it.
    Each(Vec<Fixes<'m>>),
    /// A match on values fixed already: each arm fixes the same unknowns its own way.
    Split {
        /// The values matched.
        subjects: Box<[TermRef<'m>]>,
        /// Each arm of the match, with how it fixes them.
        arms: Vec<(Arm<Viewed<'m>>, Fixes<'m>)>,
    },
    /// A call of a function whose body fixes them, its parameters bound as given.
    Through {
        /// Each parameter of the function, with what it stands for.
        binds: Vec<(LocalRef<'m>, Bound<'m>)>,
        /// How the function's body fixes them.
        fixes: Box<Fixes<'m>>,
    },
}

impl Fixes<'_> {
    /// Each unknown it fixes.
    #[must_use]
    pub fn unknowns(&self) -> BTreeSet<Unknown> {
        todo!()
    }

    /// The place of the first guards in it that are not shown to cover every input.
    fn uncovered(&self) -> Option<NodeRef> {
        todo!()
    }

    /// Whether it is guarded cases alone, which fix their unknowns only where a guard holds.
    fn partial(&self) -> bool {
        todo!()
    }
}

/// What an op's statement fixes, with the locals it reads the op's inputs, result and receiver by.
#[derive(Clone, Debug)]
pub struct Fixed<'m> {
    inputs: Box<[LocalRef<'m>]>,
    result: Option<LocalRef<'m>>,
    receiver: Option<LocalRef<'m>>,
    rule: Option<Declared<'m, kind::Rule>>,
    fixes: Fixes<'m>,
}

impl<'m> Fixed<'m> {
    /// The local of each input, in the op's order.
    #[must_use]
    pub fn inputs(&self) -> &[LocalRef<'m>] {
        todo!()
    }

    /// The local the statement reads the result by, where it reads it.
    #[must_use]
    pub fn result(&self) -> Option<LocalRef<'m>> {
        todo!()
    }

    /// The local whose primed fields are the receiver after the op, where the op writes it.
    #[must_use]
    pub fn receiver(&self) -> Option<LocalRef<'m>> {
        todo!()
    }

    /// The rule it reads, none where it reads the op's `where`.
    #[must_use]
    pub fn rule(&self) -> Option<Declared<'m, kind::Rule>> {
        todo!()
    }

    /// How the statement fixes each unknown.
    #[must_use]
    pub fn fixes(&self) -> &Fixes<'m> {
        todo!()
    }

    /// That some case of each of its guards is shown to hold at every input, so it answers at
    /// every input.
    ///
    /// # Errors
    /// [`Unfixed::Uncovered`] at the first guards not shown to.
    pub fn covered(&self) -> Result<(), Unfixed> {
        todo!()
    }
}

/// Why an op's statement fixes no answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unfixed {
    /// It states no `where` and no `must` rule without `when`.
    Unstated,
    /// Its frame writes a place other than a field of its receiver.
    Frame,
    /// This part of its statement reads an unknown not yet fixed and is no equation for it.
    NotAnEquation(NodeRef),
    /// Some way through its statement leaves this unknown unfixed.
    Leaves(Unknown),
    /// The guards stated here are not shown to cover every input: an input no guard takes has
    /// no answer.
    Uncovered(NodeRef),
}

impl std::fmt::Display for Unfixed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// The deepest chain of calls a statement is followed through.
const THROUGH: usize = 8;

impl<'m> Declared<'m, kind::CallableDecl> {
    /// What its statement fixes of its result, and for a method that writes its receiver, of
    /// each field it writes: its `where`, or else the first `must` rule under it with no `when`
    /// that fixes each.
    ///
    /// # Errors
    /// No statement fixes them: why, of its `where` or its first rule.
    pub fn fixed(&self) -> Result<Fixed<'m>, Unfixed> {
        todo!()
    }

    /// Whether it gives a result, and each field of its receiver its frame writes.
    fn unknowns(&self) -> Result<(bool, Vec<FieldId>), Unfixed> {
        todo!()
    }
}

/// The condition of a body stated by `where`.
fn where_of(root: TermRef<'_>) -> Option<Cond<Viewed<'_>>> {
    todo!()
}

/// Whether some guard of `cases` holds at every input: two of them are a condition and its
/// negation, or a search of a collection and the negation that any member meets its condition.
fn covers(cases: &[(Guard<'_>, Fixes<'_>)]) -> bool {
    todo!()
}

/// One body read for the unknowns it fixes.
struct Reading<'r, 'm> {
    /// The locals that stand for an unknown.
    unknowns: Vec<(LocalRef<'m>, Unknown)>,
    /// The local whose primed fields in `written` are unknowns.
    receiver: Option<LocalRef<'m>>,
    written: Vec<FieldId>,
    /// The functions followed on the way to this body.
    through: Vec<FnId>,
    op: &'r Declared<'m, kind::CallableDecl>,
}

impl<'m> Reading<'_, 'm> {
    /// How `term` fixes each of `needs`.
    fn whole(&self, term: TermRef<'m>, needs: &[Unknown]) -> Result<Fixes<'m>, Unfixed> {
        todo!()
    }

    /// The local of the result, where this body reads one.
    fn result(&self) -> Option<LocalRef<'m>> {
        todo!()
    }

    /// The record the result is, with its fields, where it is a record with no type arguments.
    fn result_record(&self) -> Option<(RecordId, Vec<FieldId>)> {
        todo!()
    }

    /// A field of the result `got` leaves open while it fixes another, where it fixes one.
    fn field_left(&self, got: &BTreeSet<Unknown>) -> Option<FieldId> {
        todo!()
    }

    /// `fixes`, with the result built from its fields where they fix each field of it, those the
    /// result's own conditions fix by an equation included.
    fn built(&self, fixes: Fixes<'m>, got: BTreeSet<Unknown>) -> (Fixes<'m>, BTreeSet<Unknown>) {
        todo!()
    }

    /// The unknown `term` names whole.
    fn unknown(&self, term: TermRef<'m>) -> Option<Unknown> {
        todo!()
    }

    fn local(&self, local: LocalRef<'m>) -> Option<Unknown> {
        todo!()
    }

    /// The field `field` of `of`, where `of` is the result.
    fn field(&self, field: FieldId, of: TermRef<'m>) -> Option<Unknown> {
        todo!()
    }

    /// Whether `term` reads only unknowns in `known`.
    fn reads_fixed(&self, term: TermRef<'m>, known: &BTreeSet<Unknown>) -> bool {
        todo!()
    }

    /// How `term` fixes the unknowns it fixes beyond `known`, and which those are.
    fn fix(
        &self,
        term: TermRef<'m>,
        known: &BTreeSet<Unknown>,
    ) -> Result<(Fixes<'m>, BTreeSet<Unknown>), Unfixed> {
        todo!()
    }

    /// How `then`, stated at `term` under `guard`, fixes its unknowns where the guard holds.
    fn guarded(
        &self,
        term: TermRef<'m>,
        guard: Guard<'m>,
        then: TermRef<'m>,
        known: &BTreeSet<Unknown>,
    ) -> Result<(Fixes<'m>, BTreeSet<Unknown>), Unfixed> {
        todo!()
    }

    /// How the conjuncts of `term` fix their unknowns, in an order where each reads only what
    /// the ones before it fixed.
    fn conjunction(
        &self,
        term: TermRef<'m>,
        known: &BTreeSet<Unknown>,
    ) -> Result<(Fixes<'m>, BTreeSet<Unknown>), Unfixed> {
        todo!()
    }

    /// How the body of the function `of`, called at `call` with `args`, fixes the unknowns its
    /// arguments name.
    fn through(
        &self,
        call: TermRef<'m>,
        of: FnId,
        args: &[TermRef<'m>],
        known: &BTreeSet<Unknown>,
    ) -> Result<(Fixes<'m>, BTreeSet<Unknown>), Unfixed> {
        todo!()
    }
}
