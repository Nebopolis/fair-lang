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
        let mut unknowns = BTreeSet::new();
        let mut open = vec![self];
        while let Some(one) = open.pop() {
            match one {
                Fixes::Is(unknown, _) => {
                    unknowns.insert(*unknown);
                }
                Fixes::Flag(field, _) => {
                    unknowns.insert(Unknown::Field(*field));
                }
                Fixes::Built { .. } => {
                    unknowns.insert(Unknown::Result);
                }
                Fixes::Each(parts) => open.extend(parts),
                Fixes::Split { arms, .. } => open.extend(arms.iter().map(|(_, arm)| arm)),
                Fixes::Guarded { cases, .. } => open.extend(cases.iter().map(|(_, case)| case)),
                Fixes::Through { fixes, .. } => open.push(fixes),
            }
        }
        unknowns
    }

    /// The place of the first guards in it that are not shown to cover every input.
    fn uncovered(&self) -> Option<NodeRef> {
        let mut open = vec![self];
        while let Some(one) = open.pop() {
            match one {
                Fixes::Is(..) | Fixes::Flag(..) => {}
                Fixes::Built { fields, .. } => open.push(fields),
                Fixes::Each(parts) => open.extend(parts.iter().rev()),
                Fixes::Split { arms, .. } => open.extend(arms.iter().rev().map(|(_, arm)| arm)),
                Fixes::Guarded { cases, uncovered } => {
                    if uncovered.is_some() {
                        return *uncovered;
                    }
                    open.extend(cases.iter().rev().map(|(_, case)| case));
                }
                Fixes::Through { fixes, .. } => open.push(fixes),
            }
        }
        None
    }

    /// Whether it is guarded cases alone, which fix their unknowns only where a guard holds.
    fn partial(&self) -> bool {
        matches!(
            self,
            Fixes::Guarded {
                uncovered: Some(_),
                ..
            }
        )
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
        &self.inputs
    }

    /// The local the statement reads the result by, where it reads it.
    #[must_use]
    pub fn result(&self) -> Option<LocalRef<'m>> {
        self.result
    }

    /// The local whose primed fields are the receiver after the op, where the op writes it.
    #[must_use]
    pub fn receiver(&self) -> Option<LocalRef<'m>> {
        self.receiver
    }

    /// The rule it reads, none where it reads the op's `where`.
    #[must_use]
    pub fn rule(&self) -> Option<Declared<'m, kind::Rule>> {
        self.rule
    }

    /// How the statement fixes each unknown.
    #[must_use]
    pub fn fixes(&self) -> &Fixes<'m> {
        &self.fixes
    }

    /// That some case of each of its guards is shown to hold at every input, so it answers at
    /// every input.
    ///
    /// # Errors
    /// [`Unfixed::Uncovered`] at the first guards not shown to.
    pub fn covered(&self) -> Result<(), Unfixed> {
        self.fixes
            .uncovered()
            .map_or(Ok(()), |at| Err(Unfixed::Uncovered(at)))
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
        match self {
            Unfixed::Unstated => {
                f.write_str("it states no `where` and no `must` rule without `when`")
            }
            Unfixed::Frame => f.write_str("it writes a place other than a field of its receiver"),
            Unfixed::NotAnEquation(_) => {
                f.write_str("its statement reads an unknown in a part that is no equation for it")
            }
            Unfixed::Leaves(Unknown::Result) => f.write_str("its statement leaves its result open"),
            Unfixed::Leaves(Unknown::Field(_)) => {
                f.write_str("its statement leaves a field of its result open")
            }
            Unfixed::Leaves(Unknown::Next(_)) => {
                f.write_str("its statement leaves a field it writes open")
            }
            Unfixed::Uncovered(_) => f.write_str(
                "its guards are not shown to cover every input, and an input none takes has no answer",
            ),
        }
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
        if let Some(body) = self.sound()
            && let Some(cond) = where_of(body.root())
        {
            let reading = Reading {
                unknowns: vec![(cond.it, Unknown::Result)],
                receiver: None,
                written: Vec::new(),
                through: Vec::new(),
                op: self,
            };
            return Ok(Fixed {
                inputs: body.params(),
                result: Some(cond.it),
                receiver: None,
                rule: None,
                fixes: reading.whole(cond.holds, &[Unknown::Result])?,
            });
        }
        let (gives, written) = self.unknowns()?;
        let mut needs: Vec<Unknown> = written.iter().map(|&field| Unknown::Next(field)).collect();
        if gives {
            needs.insert(0, Unknown::Result);
        }
        let own = self.sym();
        let rules = (self.model.declared::<kind::Rule>()).filter(|rule| {
            rule.callable().is_some_and(|one| one.sym() == own)
                || rule.doer().is_some_and(|one| one.sym() == own)
        });
        let mut first = None;
        for rule in rules.filter(Declared::is_must) {
            let Some(parts) = rule.sound() else {
                continue;
            };
            if parts.when().is_some() {
                continue;
            }
            let inputs = parts.params();
            let receiver = (inputs.iter())
                .find(|input| input.name().as_str() == "self")
                .copied();
            let reading = Reading {
                unknowns: parts
                    .result()
                    .map(|result| (result, Unknown::Result))
                    .into_iter()
                    .collect(),
                receiver,
                written: written.clone(),
                through: Vec::new(),
                op: self,
            };
            match reading.whole(parts.then(), &needs) {
                Ok(fixes) => {
                    return Ok(Fixed {
                        inputs,
                        result: parts.result(),
                        receiver,
                        rule: Some(rule),
                        fixes,
                    });
                }
                Err(why) => {
                    first.get_or_insert(why);
                }
            }
        }
        Err(first.unwrap_or(Unfixed::Unstated))
    }

    /// Whether it gives a result, and each field of its receiver its frame writes.
    fn unknowns(&self) -> Result<(bool, Vec<FieldId>), Unfixed> {
        let Some(method) = self.as_kind::<kind::Method>() else {
            return Ok((true, Vec::new()));
        };
        let sigs = self.model.signed().sigs();
        let Ok(sig) = sigs.of(method.id()) else {
            return Err(Unfixed::Unstated);
        };
        if !sig.framed {
            return Ok((true, Vec::new()));
        }
        let mut written = Vec::new();
        if let Some(frame) = Declared::<kind::DoerDecl>::from(method).sound() {
            for term in frame.writes() {
                let place = term.place().ok_or(Unfixed::Frame)?.viewed();
                match (place.root, &place.fields[..]) {
                    (PlaceRoot::Local(local), &[field]) if local.name().as_str() == "self" => {
                        written.push(field);
                    }
                    _ => return Err(Unfixed::Frame),
                }
            }
        }
        Ok((sig.result.is_some(), written))
    }
}

/// The condition of a body stated by `where`.
fn where_of(root: TermRef<'_>) -> Option<Cond<Viewed<'_>>> {
    match read_past(root).form() {
        Form::Undecided(
            Undecided::Among {
                holds: Some(cond), ..
            }
            | Undecided::Hole {
                bound: Some(HoleLimit::Where(cond)),
                ..
            },
        ) => Some(cond),
        _ => None,
    }
}

/// Whether some guard of `cases` holds at every input: two of them are a condition and its
/// negation, or a search of a collection and the negation that any member meets its condition.
fn covers(cases: &[(Guard<'_>, Fixes<'_>)]) -> bool {
    let negates = |holds: TermRef<'_>, guard: Guard<'_>| -> bool {
        let Form::Op(Operation::Not { of, .. }) = read_past(holds).form() else {
            return false;
        };
        match guard {
            Guard::Holds(other) => other.structurally_eq(of),
            Guard::Some { local, over, holds } => match read_past(of).form() {
                Form::Binder(Binder::Value {
                    quant: Binding::Some,
                    vars,
                    over: Domain::Collection(searched),
                    filter: None,
                    body,
                }) => {
                    matches!(&vars[..], &[bound] if over.structurally_eq(searched)
                        && holds.structurally_eq_bound(body, local, bound))
                }
                _ => false,
            },
        }
    };
    cases.iter().any(|(one, _)| {
        cases.iter().any(|(other, _)| match *one {
            Guard::Holds(holds) => negates(holds, *other),
            Guard::Some { .. } => false,
        })
    })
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
        let (fixes, got) = self.fix(term, &BTreeSet::new())?;
        let (fixes, got) = self.built(fixes, got);
        match needs.iter().find(|need| !got.contains(need)) {
            Some(&Unknown::Result) => Err(Unfixed::Leaves(
                self.field_left(&got)
                    .map_or(Unknown::Result, Unknown::Field),
            )),
            Some(&left) => Err(Unfixed::Leaves(left)),
            None => Ok(fixes),
        }
    }

    /// The local of the result, where this body reads one.
    fn result(&self) -> Option<LocalRef<'m>> {
        (self.unknowns.iter())
            .find(|(_, unknown)| *unknown == Unknown::Result)
            .map(|&(local, _)| local)
    }

    /// The record the result is, with its fields, where it is a record with no type arguments.
    fn result_record(&self) -> Option<(RecordId, Vec<FieldId>)> {
        let model = self.op.model;
        let types = model.signed().types();
        let (of, args) = types.ty(self.result()?.ty()).laid_out_at()?;
        let record = Declared::<kind::Record>::of(model, of.symbol());
        args.is_empty()
            .then(|| (of, record.fields().map(|field| field.id()).collect()))
    }

    /// A field of the result `got` leaves open while it fixes another, where it fixes one.
    fn field_left(&self, got: &BTreeSet<Unknown>) -> Option<FieldId> {
        if !got.iter().any(|one| matches!(one, Unknown::Field(_))) {
            return None;
        }
        let (_, fields) = self.result_record()?;
        (fields.into_iter()).find(|&field| !got.contains(&Unknown::Field(field)))
    }

    /// `fixes`, with the result built from its fields where they fix each field of it, those the
    /// result's own conditions fix by an equation included.
    fn built(&self, fixes: Fixes<'m>, got: BTreeSet<Unknown>) -> (Fixes<'m>, BTreeSet<Unknown>) {
        let some_field = got.iter().any(|one| matches!(one, Unknown::Field(_)));
        let (Some(result), Some((of, fields)), true, false) = (
            self.result(),
            self.result_record(),
            some_field,
            got.contains(&Unknown::Result),
        ) else {
            return (fixes, got);
        };
        let mut now = got.clone();
        let mut parts = Vec::new();
        let model = self.op.model;
        let conditions: Box<[Cond<Viewed<'m>>]> = (model.signed().asks(result.ty()).into_iter())
            .filter(|ask| ask.path.is_empty())
            .filter_map(|ask| model.bodies().sound(ask.refine))
            .filter_map(|cond| {
                Some(Cond {
                    it: cond.itself()?,
                    holds: cond.root(),
                })
            })
            .collect();
        for &Cond { it: itself, holds } in &conditions {
            let reading = Reading {
                unknowns: vec![(itself, Unknown::Result)],
                receiver: None,
                written: Vec::new(),
                through: self.through.clone(),
                op: self.op,
            };
            for part in holds.conjuncts() {
                let open = fields
                    .iter()
                    .any(|&field| !now.contains(&Unknown::Field(field)));
                if !open || reading.reads_fixed(part, &now) {
                    continue;
                }
                if let Ok((fixed, more)) = reading.fix(part, &now)
                    && !fixed.partial()
                    && !more.is_empty()
                    && more.iter().all(|one| matches!(one, Unknown::Field(_)))
                {
                    now.extend(more);
                    parts.push(fixed);
                }
            }
        }
        if fields
            .iter()
            .any(|&field| !now.contains(&Unknown::Field(field)))
        {
            return (fixes, got);
        }
        let mut got: BTreeSet<Unknown> = (got.into_iter())
            .filter(|one| !matches!(one, Unknown::Field(_)))
            .collect();
        got.insert(Unknown::Result);
        parts.insert(0, fixes);
        let fields = Box::new(Fixes::Each(parts));
        (
            Fixes::Built {
                of,
                fields,
                conditions,
            },
            got,
        )
    }

    /// The unknown `term` names whole.
    fn unknown(&self, term: TermRef<'m>) -> Option<Unknown> {
        match read_past(term).form() {
            Form::Local(local) => self.local(local),
            Form::Op(Operation::Field(field, of)) => self.field(field, of),
            Form::Primed(place) => match (place.root, &place.fields[..]) {
                (PlaceRoot::Local(root), &[field])
                    if Some(root) == self.receiver && self.written.contains(&field) =>
                {
                    Some(Unknown::Next(field))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn local(&self, local: LocalRef<'m>) -> Option<Unknown> {
        (self.unknowns.iter())
            .find(|(one, _)| *one == local)
            .map(|&(_, unknown)| unknown)
    }

    /// The field `field` of `of`, where `of` is the result.
    fn field(&self, field: FieldId, of: TermRef<'m>) -> Option<Unknown> {
        match read_past(of).form() {
            Form::Local(local) if self.local(local) == Some(Unknown::Result) => {
                Some(Unknown::Field(field))
            }
            _ => None,
        }
    }

    /// Whether `term` reads only unknowns in `known`.
    fn reads_fixed(&self, term: TermRef<'m>, known: &BTreeSet<Unknown>) -> bool {
        let mut open = vec![term];
        while let Some(one) = open.pop() {
            let form = one.form();
            // A field of the result reads that field alone.
            if let Form::Op(Operation::Field(field, of)) = &form
                && let Some(read) = self.field(*field, *of)
            {
                if !known.contains(&read) && !known.contains(&Unknown::Result) {
                    return false;
                }
                continue;
            }
            let read: Vec<Unknown> = match &form {
                Form::Local(local) => self.local(*local).into_iter().collect(),
                Form::Primed(place) => match (place.root, place.fields.first()) {
                    (PlaceRoot::Local(root), first) if Some(root) == self.receiver => {
                        (self.written.iter())
                            .filter(|&field| first.is_none_or(|first| first == field))
                            .map(|&field| Unknown::Next(field))
                            .collect()
                    }
                    _ => Vec::new(),
                },
                _ => Vec::new(),
            };
            if read.iter().any(|unknown| !known.contains(unknown)) {
                return false;
            }
            let parts: Vec<TermRef<'m>> = form.all_parts();
            open.extend(parts);
        }
        true
    }

    /// How `term` fixes the unknowns it fixes beyond `known`, and which those are.
    fn fix(
        &self,
        term: TermRef<'m>,
        known: &BTreeSet<Unknown>,
    ) -> Result<(Fixes<'m>, BTreeSet<Unknown>), Unfixed> {
        // A part that reads only what is fixed is a check, which the op's wrapper runs.
        if self.reads_fixed(term, known) {
            return Ok((Fixes::Each(Vec::new()), BTreeSet::new()));
        }
        let unfixed = || Unfixed::NotAnEquation(term.at());
        let inner = read_past(term);
        match inner.form() {
            Form::Op(Operation::Logic(Logic::And, _)) => self.conjunction(inner, known),
            Form::Op(Operation::Equal(..)) => {
                let (left, right) = inner.equated().ok_or_else(unfixed)?;
                for (side, value) in [(left, right), (right, left)] {
                    if let Some(unknown) = self.unknown(side)
                        && !known.contains(&unknown)
                        && self.reads_fixed(value, known)
                    {
                        return Ok((Fixes::Is(unknown, value), BTreeSet::from([unknown])));
                    }
                }
                Err(unfixed())
            }
            Form::Op(Operation::Not { of, .. }) => match self.unknown(of) {
                Some(Unknown::Field(field)) if !known.contains(&Unknown::Field(field)) => Ok((
                    Fixes::Flag(field, false),
                    BTreeSet::from([Unknown::Field(field)]),
                )),
                _ => Err(unfixed()),
            },
            Form::Op(Operation::Field(..)) => match self.unknown(inner) {
                Some(Unknown::Field(field)) if !known.contains(&Unknown::Field(field)) => Ok((
                    Fixes::Flag(field, true),
                    BTreeSet::from([Unknown::Field(field)]),
                )),
                _ => Err(unfixed()),
            },
            Form::Op(Operation::Logic(Logic::Implies, [guard, then]))
                if self.reads_fixed(guard, known) =>
            {
                self.guarded(term, Guard::Holds(guard), then, known)
            }
            Form::Binder(Binder::Value {
                quant: Binding::Every,
                vars,
                over: Domain::Collection(over),
                filter: None,
                body,
            }) if self.reads_fixed(over, known) => match (&vars[..], read_past(body).form()) {
                (&[local], Form::Op(Operation::Logic(Logic::Implies, [holds, then])))
                    if self.reads_fixed(holds, known) =>
                {
                    let guard = Guard::Some { local, over, holds };
                    self.guarded(term, guard, then, known)
                }
                _ => Err(unfixed()),
            },
            Form::Match(subjects, arms) => {
                if let Some(open) = (subjects.iter())
                    .chain(arms.iter().filter_map(|arm| arm.when.as_ref()))
                    .find(|&&part| !self.reads_fixed(part, known))
                {
                    return Err(Unfixed::NotAnEquation(open.at()));
                }
                let mut split = Vec::with_capacity(arms.len());
                let mut agreed: Option<BTreeSet<Unknown>> = None;
                for arm in arms {
                    let (fixes, got) = self.fix(arm.value, known)?;
                    let (fixes, got) = self.built(fixes, got);
                    if let Some(before) = &agreed
                        && let Some(&left) = before.symmetric_difference(&got).next()
                    {
                        return Err(Unfixed::Leaves(left));
                    }
                    agreed = Some(got);
                    split.push((arm, fixes));
                }
                Ok((
                    Fixes::Split {
                        subjects,
                        arms: split,
                    },
                    agreed.unwrap_or_default(),
                ))
            }
            Form::Call(Callee::Fn(of), types, args) if types.is_empty() => {
                self.through(inner, of, &args, known)
            }
            _ => Err(unfixed()),
        }
    }

    /// How `then`, stated at `term` under `guard`, fixes its unknowns where the guard holds.
    fn guarded(
        &self,
        term: TermRef<'m>,
        guard: Guard<'m>,
        then: TermRef<'m>,
        known: &BTreeSet<Unknown>,
    ) -> Result<(Fixes<'m>, BTreeSet<Unknown>), Unfixed> {
        let (fixes, got) = self.fix(then, known)?;
        let (fixes, got) = self.built(fixes, got);
        if got.is_empty() {
            return Err(Unfixed::NotAnEquation(term.at()));
        }
        let cases = vec![(guard, fixes)];
        let uncovered = Some(term.at());
        Ok((Fixes::Guarded { cases, uncovered }, got))
    }

    /// How the conjuncts of `term` fix their unknowns, in an order where each reads only what
    /// the ones before it fixed.
    fn conjunction(
        &self,
        term: TermRef<'m>,
        known: &BTreeSet<Unknown>,
    ) -> Result<(Fixes<'m>, BTreeSet<Unknown>), Unfixed> {
        let mut pending = term.conjuncts();
        let mut now = known.clone();
        let mut got = BTreeSet::new();
        let mut each = Vec::new();
        loop {
            let before = pending.len();
            let mut kept = Vec::with_capacity(pending.len());
            // Guarded cases fix their unknowns only where a guard holds, so they wait on any
            // part that fixes them whole.
            let mut guarded = Vec::new();
            for part in pending {
                if self.reads_fixed(part, &now) {
                    continue;
                }
                match self.fix(part, &now) {
                    Ok((fixes, more)) if !more.is_empty() && !fixes.partial() => {
                        now.extend(more.iter().copied());
                        got.extend(more);
                        each.push(fixes);
                    }
                    Ok((fixes, more)) if !more.is_empty() => {
                        guarded.push((part, fixes, more));
                        kept.push(part);
                    }
                    _ => kept.push(part),
                }
            }
            pending = kept;
            if pending.len() < before {
                continue;
            }
            // The guarded parts that fix the same unknowns as the first are one set of cases.
            let Some((_, _, first)) = guarded.first() else {
                break;
            };
            let first = first.clone();
            let mut cases = Vec::new();
            for (part, fixes, more) in guarded {
                if more == first
                    && let Fixes::Guarded { cases: more, .. } = fixes
                {
                    cases.extend(more);
                    pending.retain(|&one| one != part);
                }
            }
            let uncovered = (!covers(&cases)).then(|| term.at());
            now.extend(first.iter().copied());
            got.extend(first);
            each.push(Fixes::Guarded { cases, uncovered });
            if pending.is_empty() {
                break;
            }
        }
        match pending.first() {
            Some(&part) => Err(self
                .fix(part, &now)
                .err()
                .unwrap_or(Unfixed::NotAnEquation(part.at()))),
            None => Ok((Fixes::Each(each), got)),
        }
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
        let unfixed = Unfixed::NotAnEquation(call.at());
        if self.through.contains(&of) || self.through.len() >= THROUGH {
            return Err(unfixed);
        }
        let callee = Declared::<kind::CallableDecl>::of(self.op.model, Callable::Fn(of).symbol());
        let Some(body) = callee.sound() else {
            return Err(unfixed);
        };
        let params = body.params();
        if params.len() != args.len() || matches!(read_past(body.root()).form(), Form::Undecided(_))
        {
            return Err(unfixed);
        }
        let mut binds = Vec::with_capacity(args.len());
        let mut unknowns = Vec::new();
        for (&param, &arg) in params.iter().zip(args) {
            match self.unknown(arg) {
                Some(unknown) if !known.contains(&unknown) => {
                    binds.push((param, Bound::Unknown(unknown)));
                    unknowns.push((param, unknown));
                }
                _ if self.reads_fixed(arg, known) => binds.push((param, Bound::Term(arg))),
                _ => return Err(Unfixed::NotAnEquation(arg.at())),
            }
        }
        let mut through = self.through.clone();
        through.push(of);
        let reading = Reading {
            unknowns,
            receiver: None,
            written: Vec::new(),
            through,
            op: self.op,
        };
        let (fixes, got) = reading.fix(body.root(), known)?;
        Ok((
            Fixes::Through {
                binds,
                fixes: Box::new(fixes),
            },
            got,
        ))
    }
}
