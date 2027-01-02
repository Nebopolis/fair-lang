//! The value of each place at each moment, each local nothing binds, each
//! const and each value left undecided: one value of the domain per atom,
//! asked once with what its type asks given. A place the stretch of the
//! step that ends at its moment does not write holds what it held before;
//! one it writes only fields of is made of its fields.

use fair_syntax::NodeRef;

use crate::moment::Moment;
use fair_names::symbols::{Group as _, ValueId};
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Part, Place, ReachesAll};
use fair_terms::{LocalRef, PlaceRef, PlaceRoot, TermRef};
use fair_types::kind::{TyForm, TyId};
use fair_types::provide::Provisions;
use fair_value::Interim;

use super::atom::{Atom, AtomOf};
use super::handles::{Entity, Given, GivenOf, OpenOf, ReadOpen, Why};
use super::parts::Says;
use super::session::{InstanceValue, LocalBound, Meaning, Meant, Opens, Session};
use super::theory::{Readout, World};

impl<'m, W: World<'m>> Session<'m, W> {
    /// What `atom` stands for in this scope or one around it, with its type.
    pub(super) fn found_atom(&self, atom: &Atom) -> Option<(W::Value, TyId)> {
        self.layers().rev().find_map(|layer| {
            let found = layer.atoms.iter().find(|(one, ..)| one == atom);
            found.map(|(_, value, ty)| (value.clone(), *ty))
        })
    }

    /// Whether this scope or one around it keeps `atom`.
    pub(super) fn has_atom(&self, atom: &Atom) -> bool {
        self.found_atom(atom).is_some()
    }

    fn collapses_any_member(&self, atom: &Atom) -> bool {
        atom.held_at().is_some_and(|(root, _)| root.is_any_member())
            && self
                .plan()
                .as_deref()
                .is_some_and(super::plan::StepPlan::keeps_any_member)
    }

    /// The value `atom` stands for, of the type `ty`, made once with what
    /// its type asks given. A place the stretch of the step that ends at
    /// its moment does not write holds what it held before; one it writes
    /// only fields of is made of its fields; one it may write whatever it
    /// does is a doubt, pinned outside a binder to what it held before.
    pub(super) fn atom(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        // On a step of another machine (not a lifespan end), any one member is the same one after the step.
        let before = self
            .collapses_any_member(atom)
            .then(|| atom.at(Moment::Before));
        let atom = before.as_ref().unwrap_or(atom);
        if self.recording && !self.touched.contains(atom) {
            self.touched.push(atom.clone());
        }
        if atom.is_free()
            && let Some(case) = &self.case
            && let Some(value) = case.input(atom, ty)
        {
            return Ok(Meant::known(Interim::from(value), self.resolved(ty)));
        }
        if let Some((value, ty)) = self.found_atom(atom) {
            return Meant::answer(value, ty, w);
        }
        // A place is one value of its own type, whatever type a reader of it asks.
        let ty = self.place_ty(atom).unwrap_or(ty);
        let mut opened: Option<(ReachesAll, Moment)> = None;
        if let Some((root, moment)) = atom.held_at()
            && !moment.is_before()
            && !root.is_any_member()
            && self.plan().is_some()
        {
            let place = Place::at(root, &atom.parts);
            let before = self.moment_before(moment);
            let made = self.made_where(moment);
            let is_made = made.as_ref().map(|made| w.answered_truth(made));
            let does = match is_made {
                Some(Readout::Known(false)) => Frame::Kept,
                _ => self.does_to(moment, &place),
            };
            match does {
                Frame::Kept => {
                    let was = self.atom(&atom.at(before), ty, at, w)?;
                    let value = self.value(was, w)?;
                    self.keep(atom, value.clone(), ty, at, w);
                    return Meant::answer(value, self.resolved(ty), w);
                }
                // A record written only below is made of its fields: one the
                // stretch keeps is the field of what it held before.
                Frame::Written if self.writes_below(moment, &place) => {
                    if let Ok(each) = self.fields_of(ty) {
                        let was = self.atom(&atom.at(before), ty, at, w)?;
                        let mut fields = Vec::with_capacity(each.len());
                        for field in each {
                            let part = atom.with_field(field);
                            let kept = Place::at(root, &part.parts);
                            let value = match self.does_to(moment, &kept) {
                                Frame::Kept => self.carried_field(was.clone(), field, ty, w)?,
                                Frame::Written | Frame::Open(_) => {
                                    let field_ty = self.field_ty(field, ty)?;
                                    self.atom(&part, field_ty, at, w)?
                                }
                            };
                            fields.push((field, value));
                        }
                        // A rule that says something of the whole gave each field from it.
                        if let Some((value, ty)) = self.found_atom(atom) {
                            return Meant::answer(value, ty, w);
                        }
                        let made = self.record_made(ty, fields, w)?;
                        let value = self.value(made, w)?;
                        self.keep(atom, value.clone(), ty, at, w);
                        return Meant::answer(value, self.resolved(ty), w);
                    }
                }
                Frame::Written => {
                    // Where the call that writes it is not made, it holds what it held.
                    let is_open = !matches!(is_made, Some(Readout::Known(true)));
                    if let Some(made) = made.filter(|_| is_open) {
                        let was = self.atom(&atom.at(before), ty, at, w)?;
                        let was = self.value(was, w)?;
                        let left = self.fresh(atom, ty, at, w)?;
                        let sort = self.sort_of(ty, w)?;
                        let cases = vec![(made, left), (w.truth_of(true), was)];
                        let value = w.choose(&sort, cases, true);
                        self.keep(atom, value.clone(), ty, at, w);
                        return Meant::answer(value, self.resolved(ty), w);
                    }
                }
                Frame::Open(why) => opened = Some((why, before)),
            }
        }
        if let Some(told) = self.told_of(atom, ty, at, w)? {
            return Ok(told);
        }
        let value = self.variable(atom, ty, at, w)?;
        if let Some((why, before)) = opened {
            let place = atom.at(Moment::Before);
            let open = ReadOpen::new(OpenOf::Reaches(why), Some(place), self.model);
            if self.inside() || why.undoes() {
                w.read_open(open, None);
            } else {
                let was = self.atom(&atom.at(before), ty, at, w)?;
                let resolved = self.resolved(ty);
                let pin = Meant::answer(value.clone(), resolved, w)
                    .and_then(|now| self.equal(now, was, at, w));
                let pin = self.truth_or_failed(pin, w);
                w.read_open(open, Some(pin));
            }
        }
        Meant::answer(value, self.resolved(ty), w)
    }

    /// The type of the place `atom` stands for, where the design states
    /// it: its root's, through each field or `reads_held` part.
    pub(super) fn place_ty(&mut self, atom: &Atom) -> Option<TyId> {
        let (root, _) = atom.held_at()?;
        let mut ty = root.ty(self.model.signed().sigs(), self.instance_ty())?;
        for part in &atom.parts {
            match part {
                Part::Field(field) => {
                    self.shape(ty).ok()?.fields()?;
                    ty = self.field_ty(*field, ty).ok()?;
                }
                Part::Read(fn_id) => {
                    ty = self.model.reads_held_result(*fn_id, ty)?;
                }
            }
        }
        Some(ty)
    }

    /// Keeps `value` as what `atom` stands for, with nothing given but that
    /// it is the field of the atom it is a field of, and the atoms that are
    /// its fields are its fields.
    pub(super) fn keep(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        let ty = self.resolved(ty);
        let layer = self.innermost_mut();
        if !layer.atoms.iter().any(|(one, ..)| one == atom) {
            layer.atoms.push((atom.clone(), value.clone(), ty));
        }
        self.whole(w, |s, w| s.tied(atom, value, ty, at, w));
    }

    /// Gives that `value`, kept for `atom`, is the field of the atom it is
    /// a field of, and that the atoms that are its fields are its fields.
    fn tied(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        let Ok(meant) = Meant::answer(value, ty, w) else {
            return;
        };
        if let Some((parent, part)) = atom.parent()
            && let Some(field) = part.field()
            && let Some((whole, whole_ty)) = self.found_atom(&parent)
            && let Ok(whole) = Meant::answer(whole, whole_ty, w)
        {
            let read = self.read_field(whole, field, whole_ty, w);
            let tie = read.and_then(|read| self.equal(read, meant.clone(), at, w));
            let given = Given::new(GivenOf::Built, None, self.model);
            self.assume(tie, given, w);
        }
        let below: Vec<_> = (self.layers().rev())
            .flat_map(|layer| layer.atoms.iter())
            .filter_map(|(one, part, part_ty)| {
                let (parent, step) = one.parent()?;
                let field = step.field()?;
                (parent == *atom).then(|| (field, part.clone(), *part_ty))
            })
            .collect();
        for (field, part, part_ty) in below {
            let Ok(part) = Meant::answer(part, part_ty, w) else {
                continue;
            };
            let read = self.read_field(meant.clone(), field, ty, w);
            let tie = read.and_then(|read| self.equal(read, part, at, w));
            let given = Given::new(GivenOf::Built, None, self.model);
            self.assume(tie, given, w);
        }
    }

    /// What `read` gives for `key`, asked once for the goal and kept in the
    /// memo `of` picks: read whole, so the facts it gives hold wherever the
    /// goal reads it again, not under the case path open at the first read.
    pub(super) fn once<K: Eq + std::hash::Hash, T: Clone, E>(
        &mut self,
        of: impl for<'a> Fn(
            &'a mut super::session::Memo<'m, W>,
        ) -> &'a mut std::collections::HashMap<K, T>,
        key: K,
        read: impl FnOnce(&mut Self, &mut W) -> Result<T, E>,
        w: &mut W,
    ) -> Result<T, E> {
        if let Some(found) = of(&mut self.memo).get(&key) {
            return Ok(found.clone());
        }
        let found = self.whole(w, read)?;
        of(&mut self.memo).insert(key, found.clone());
        Ok(found)
    }

    /// The domain's value of `atom`, with what its type asks given: a place
    /// is one value whichever scope first read it.
    pub(super) fn fresh(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        self.once(
            |memo| &mut memo.fresh,
            atom.clone(),
            |this, w| {
                let value = this.domain_value(atom, ty, at, w)?;
                this.typed(atom, value.clone(), ty, at, w);
                Ok(value)
            },
            w,
        )
    }

    /// The domain's value of `atom` with only its form given, and no refinement of `ty`: for
    /// an outcome stated by `:∈`, where the type of the place is asked rather than assumed.
    pub(super) fn fresh_unasked(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        self.once(
            |memo| &mut memo.fresh,
            atom.clone(),
            |this, w| {
                let value = this.domain_value_as(atom, ty, at, None, w)?;
                this.typed_form(atom, value.clone(), ty, at, w);
                Ok(value)
            },
            w,
        )
    }

    /// A new value of the domain for `atom`.
    pub(super) fn domain_value(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let written = atom.held_at().filter(|_| self.is_left(atom));
        let is_settled = written.is_some_and(|(root, moment)| {
            let place = Place::at(root, &atom.parts);
            let is_replaced = moment == Moment::After
                && self.plan().is_some_and(|plan| {
                    plan.replaces
                        && plan
                            .machine()
                            .and_then(|m| m.collection())
                            .is_some_and(|each| place == *each)
                });
            let is_end_kept = moment == Moment::After
                && self.plan().is_some_and(|plan| {
                    matches!(
                        plan.of,
                        super::plan::Planned::End(end)
                            if end.kept_collections().iter().any(|col| col.place == place)
                    )
                });
            is_replaced || is_end_kept || self.is_ever_stated(moment, &place)
        });
        let unstated = written
            .filter(|_| !is_settled)
            .and_then(|(_, moment)| self.writer(moment).or_else(|| self.plan()?.first_callee()))
            .map(|by| {
                ReadOpen::new(
                    OpenOf::Unstated(by),
                    Some(atom.at(Moment::Before)),
                    self.model,
                )
            });
        self.domain_value_as(atom, ty, at, unstated, w)
    }

    /// A new value of the domain for `atom`, with `unstated` marking an open write.
    fn domain_value_as(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        unstated: Option<ReadOpen<'m>>,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let sort = self.sort_of(ty, w)?;
        let now = self.model.vocab().now();
        let entity = Entity::new(atom.clone(), atom.is_input(now), unstated, (at, Some(ty)));
        Ok(w.fresh(&sort, entity))
    }

    /// Whether `atom` is what a place holds as the step's calls leave it, and
    /// not any value of its type.
    pub(super) fn is_left(&self, atom: &Atom) -> bool {
        if atom.held_at().is_some_and(|(root, _)| root.is_any_member()) {
            return false;
        }
        let is_set = |(root, moment)| {
            let place = Place::at(root, &atom.parts);
            self.plan().is_some_and(|plan| plan.sets(moment, &place))
        };
        atom.is_written() && !atom.held_at().is_some_and(is_set)
    }

    /// A new value for `atom`, of the type `ty`, with what its type asks
    /// given. What a step writes is not given to meet a refinement: that
    /// is asked of it, and is open where no rule gives the value written.
    fn variable(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Result<W::Value, Why> {
        let value = self.fresh(atom, ty, at, w)?;
        self.keep(atom, value.clone(), ty, at, w);
        if !self.is_left(atom) {
            let typed = (value.clone(), self.resolved(ty), at);
            self.innermost_mut().typed.push(typed);
        }
        Ok(value)
    }

    /// Gives only the form facts of `ty` for `atom`'s value, without assuming refinements.
    fn typed_form(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        let resolved = self.resolved(ty);
        let Ok(meant) = Meant::answer(value, resolved, w) else {
            return;
        };
        for says in self.says(ty).into_iter().filter(Says::is_of_form) {
            let holds = self.given_of(&meant, ty, &says, at, w);
            let given = Given::new(says.given(), Some(atom.clone()), self.model);
            self.assume(holds, given, w);
        }
    }

    /// Gives what the type `ty` of `atom`'s value says: that each part of it
    /// has the form its type gives it, and where the step does not
    /// write it, that it meets each refinement.
    fn typed(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        let resolved = self.resolved(ty);
        let Ok(meant) = Meant::answer(value, resolved, w) else {
            return;
        };
        let (form, asks): (Vec<Says>, Vec<Says>) =
            (self.says(ty).into_iter()).partition(Says::is_of_form);
        let give = |s: &mut Self, says: &Says, w: &mut W| {
            let holds = s.given_of(&meant, ty, says, at, w);
            let given = Given::new(says.given(), Some(atom.clone()), s.model);
            s.assume(holds, given, w);
        };
        // All its type says of a value a step does not write is one condition
        // in a domain that reads by law.
        let is_left = self.is_left(atom);
        let whole = w.reads_by_law() && !is_left;
        if !whole {
            for says in &form {
                give(self, says, w);
            }
        }
        if is_left {
            return;
        }
        if whole {
            let holds = self.of_type(&meant, ty, at, w);
            let holds = holds.and_then(|holds| holds.into_truth(w));
            let given = Given::new(GivenOf::Typed, Some(atom.clone()), self.model);
            self.assume(holds, given, w);
            return;
        }
        for says in self.says_by_name(ty).iter().chain(&asks) {
            give(self, says, w);
        }
    }

    /// Gives what the type `ty` of `side`, one side of an equality the design states,
    /// says of it, where the domain takes the value to be what one looked for is.
    pub(super) fn give_type_stated(
        &mut self,
        side: &Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) {
        if side.whole().is_some() {
            return;
        }
        let each = self.says(ty);
        if each.is_empty() {
            return;
        }
        let Ok(value) = self.value(side.clone(), w) else {
            return;
        };
        if !w.is_stated(&value) {
            return;
        }
        for says in each {
            let holds = self.given_of(side, ty, &says, at, w);
            if holds.is_ok() {
                self.assume(holds, Given::new(says.given(), None, self.model), w);
            }
        }
    }

    /// The value of the local `declared`, read at `at`: what it stands for
    /// where a frame binds it, what its place holds where it is the
    /// instance's or a parameter of a body the goal reads, a value of its
    /// own where it is a local of the goal's own body.
    pub(super) fn local_of(
        &mut self,
        declared: LocalRef<'m>,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = declared.ty();
        let (now, _) = self.moments();
        let ended = match self.stands(declared) {
            Ok(LocalBound::Value(value)) => return Ok(value),
            Ok(LocalBound::Place(atom)) => {
                if atom.parts.is_empty()
                    && let Some((root, _)) = atom.held_at()
                {
                    if let Some(id) = root.store() {
                        return self
                            .declared_value(id, ty, at, w)
                            .map(|meant| meant.at_store(root, now));
                    }
                    if self.model.is_held_ty(ty) {
                        return self
                            .atom(&atom.at(Moment::Before), ty, at, w)
                            .map(|meant| meant.at_store(root, now));
                    }
                }
                return self.atom(&atom.at(now), ty, at, w);
            }
            Ok(LocalBound::Provided(atom, from, by)) => {
                return self.provided_at(&atom.at(now), (from, ty), &by, at, w);
            }
            Err(ended) => ended,
        };
        if declared.binds_instance() {
            match &self.head().instance.value {
                InstanceValue::None => {}
                InstanceValue::One(one) => {
                    if self.head().next.is_some() {
                        return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
                    }
                    return Ok(one.clone());
                }
                InstanceValue::Two { before, .. } => {
                    return Ok(before.clone());
                }
                InstanceValue::AfterOnly {
                    after,
                    doer,
                    starts,
                } => {
                    if starts.touches(|one| one.meets(doer)) {
                        return Err(Why::NoInstanceBefore(at));
                    }
                    return Ok(after.clone());
                }
            }
        }
        if let Some(atom) = self.held_atom(declared, now) {
            return self.atom(&atom, ty, at, w);
        }
        let (opens, owner) = ended;
        if opens != Opens::Goal {
            return Err(Why::Fault(fair_value::CheckerFault::MissingFor(
                declared.symbol(),
            )));
        }
        let atom = Atom::of(AtomOf::Local(declared.symbol()));
        let value = self.atom(&atom, ty, at, w)?;
        if let Some(owner) = owner {
            self.own(owner, declared, LocalBound::Value(value.clone()));
        }
        Ok(value)
    }

    /// The atom of what `local` holds at `moment`, where it stands for the
    /// instance and no binder gives its value: a parameter of a body the goal
    /// reads is a local of it.
    pub(super) fn held_atom(&self, local: LocalRef<'_>, moment: Moment) -> Option<Atom> {
        let instance = &self.head().instance;
        if !local.binds_instance() || !matches!(instance.value, InstanceValue::None) {
            return None;
        }
        // A parameter and the value that answers are what a call gives,
        // read where the call binds them.
        let place = &instance.place;
        (!place.root().given_by_call()).then(|| Atom::held(place, moment))
    }

    /// The atom of the place `place` names, at `moment`, where it names one
    /// this frame reads. A field of a value of a sum is none: the value has it
    /// at one arm alone.
    pub(super) fn place_at(&self, place: &PlaceRef<'m>, moment: Moment) -> Option<Atom> {
        let path = place.viewed();
        if let PlaceRoot::Local(local) = path.root
            && !path.fields.is_empty()
        {
            let types = self.model.signed().types();
            let whole = types.unrefined(self.resolved(local.ty()));
            if matches!(types.kind(whole), TyForm::Sum(_)) {
                return None;
            }
        }
        let root = match path.root {
            PlaceRoot::Held(held) => Atom::of(AtomOf::Held(self.model.root(held), moment)),
            PlaceRoot::Local(local) => match self.stands(local) {
                Ok(LocalBound::Place(atom)) => atom.at(moment),
                Ok(LocalBound::Value(_) | LocalBound::Provided(..)) => return None,
                Err(_) => self.held_atom(local, moment)?,
            },
        };
        Some(root.under_fields(&path.fields))
    }

    /// The atom of the place an argument term `arg` names at `moment`, including
    /// declared held values (canonicalized).
    pub(super) fn arg_place_at(&self, arg: TermRef<'m>, moment: Moment) -> Option<Atom> {
        arg.place()
            .and_then(|path| self.place_at(&path, moment))
            .or_else(|| {
                let id = arg.refers().and_then(ValueId::of)?;
                self.model
                    .is_held_value(id)
                    .then(|| Atom::of(AtomOf::Held(self.model.root(id), moment)))
            })
    }

    /// What the place `atom` holds, a value of the provider type `from`, as
    /// a value of the interface `to` its provisions `by` name.
    pub(super) fn provided_at(
        &mut self,
        atom: &Atom,
        (from, to): (TyId, TyId),
        by: &Provisions,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let held = self.atom(atom, from, at, w)?;
        let value = self.provided_value(held, by, (from, to), w)?;
        Ok(value.retyped(self.resolved(to)))
    }
}
