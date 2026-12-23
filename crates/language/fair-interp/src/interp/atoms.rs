//! The value of each place at each moment, each local nothing binds, each
//! const and each value left undecided: one value of the domain per atom,
//! asked once with what its type asks given. A place the stretch of the
//! step that ends at its moment does not write holds what it held before;
//! one it writes only fields of is made of its fields.

use fair_syntax::NodeRef;

use crate::moment::Moment;
use fair_sema::model::machine::Frame;
use fair_sema::model::place::{Place, ReachesAll, Root};
use fair_terms::{LocalRef, PlaceRef, PlaceRoot};
use fair_types::kind::TyId;
use fair_types::provide::Provisions;

use super::atom::{Atom, AtomOf};
use super::handles::{Entity, Given, GivenOf, OpenOf, ReadOpen, Why};
use super::session::{Interpreting, LocalBound, Meaning, Meant, Opens, Standing};
use super::theory::World;

/// Whether an ask path traverses into a collection (list/set element or map key/value),
/// which lowers quantified per-element refinement asks that can be deferred to tier 3.
pub(super) fn is_nested_ask_path(path: &[fair_types::asks::PartStep]) -> bool {
    path.iter().any(|step| {
        matches!(
            step,
            fair_types::asks::PartStep::Element
                | fair_types::asks::PartStep::Key
                | fair_types::asks::PartStep::Value
        )
    })
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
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

    /// The value `atom` stands for, of the type `ty`, made once with what
    /// its type asks given. A place the stretch of the step that ends at
    /// its moment does not write holds what it held before; one it writes
    /// only fields of is made of its fields; one it may write whatever it
    /// does is a doubt, pinned outside a binder to what it held before.
    pub(super) fn atom(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        if self.recording && !self.touched.contains(atom) {
            self.touched.push(atom.clone());
        }
        self.stated(atom, w);
        if let Some((value, ty)) = self.found_atom(atom) {
            return Meant::answer(value, ty, w);
        }
        // A place is one value of its own type, whatever type a reader of it asks.
        let ty = self.place_ty(atom).unwrap_or(ty);
        let mut opened: Option<(ReachesAll, Moment)> = None;
        if let (Some((root, moment)), Some(plan)) = (atom.held_at(), self.plan())
            && !moment.is_before()
        {
            let place = Place::at(root, &atom.fields);
            let before = plan.before(moment);
            match plan.frame(moment, &place) {
                Frame::Kept => {
                    let was = self.atom(&atom.at(before), ty, at, w)?;
                    let value = self.value(was, w)?;
                    self.keep(atom, value.clone(), ty, at, w);
                    return Meant::answer(value, self.resolved(ty), w);
                }
                // A record written only below is made of its fields: one the
                // stretch keeps is the field of what it held before.
                Frame::Written if plan.below(moment, &place) => {
                    if let Ok(each) = self.fields_of(ty) {
                        let was = self.atom(&atom.at(before), ty, at, w)?;
                        let mut fields = Vec::with_capacity(each.len());
                        for field in each {
                            let part = atom.with(field);
                            let kept = Place::at(root, &part.fields);
                            let value = match plan.frame(moment, &kept) {
                                Frame::Kept => self.read_field(was.clone(), field, ty, w)?,
                                Frame::Written | Frame::Open(_) => {
                                    let field_ty = self.field_ty(field, ty)?;
                                    self.atom(&part, field_ty, at, w)?
                                }
                            };
                            fields.push((field, value));
                        }
                        let made = self.record_made(ty, fields, w)?;
                        let value = self.value(made, w)?;
                        self.keep(atom, value.clone(), ty, at, w);
                        return Meant::answer(value, self.resolved(ty), w);
                    }
                }
                Frame::Written => {}
                Frame::Open(why) => opened = Some((why, before)),
            }
        }
        let value = self.variable(atom, ty, at, w)?;
        if let Some((why, before)) = opened {
            let place = atom.at(Moment::Before);
            let open = ReadOpen::new(OpenOf::Reaches(why), Some(place), self.model);
            if self.inside() {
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
    /// it: its root's, through the record each field is read of.
    fn place_ty(&mut self, atom: &Atom) -> Option<TyId> {
        let (root, _) = atom.held_at()?;
        let mut ty = root.ty(self.model.signed().sigs(), self.instance_ty())?;
        for field in &atom.fields {
            self.shape(ty).ok()?.fields()?;
            ty = self.field_ty(*field, ty).ok()?;
        }
        Some(ty)
    }

    /// Where `atom` is a place a call of the step writes: stated when the
    /// call's own frame reads it as the call leaves it, and else read open
    /// where no such frame read it.
    fn stated(&mut self, atom: &Atom, w: &mut W) {
        let (Some((root, moment)), Some(plan)) = (atom.held_at(), self.plan()) else {
            return;
        };
        if moment.between().is_none() {
            return;
        }
        // A record written only below is made of its parts, each read on its own.
        let place = Place::at(root, &atom.fields);
        if !plan.frame(moment, &place).written() || plan.below(moment, &place) {
            return;
        }
        let Some(by) = plan.writer(moment) else {
            return;
        };
        let under = |one: &Atom| one.root == atom.root && atom.fields.starts_with(&one.fields);
        if self
            .head()
            .next
            .is_some_and(|next| plan.covers(next, moment))
        {
            let layer = self.innermost_mut();
            if !layer.stated.iter().any(under) {
                layer.stated.push(atom.clone());
            }
            return;
        }
        let stated = self.layers().any(|layer| layer.stated.iter().any(under));
        if !stated {
            let open = ReadOpen::new(
                OpenOf::Unstated(by),
                Some(atom.at(Moment::Before)),
                self.model,
            );
            w.read_unstated(open);
        }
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
        World::whole(w, |w| self.tied(atom, value, ty, at, w));
    }

    /// Gives that `value`, kept for `atom`, is the field of the atom it is
    /// a field of, and that the atoms that are its fields are its fields.
    fn tied(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        let Ok(meant) = Meant::answer(value, ty, w) else {
            return;
        };
        if let Some((parent, field)) = atom.parent()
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
                let (parent, field) = one.parent()?;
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
        let found = World::whole(w, |w| read(self, w))?;
        of(&mut self.memo).insert(key, found.clone());
        Ok(found)
    }

    /// The domain's value of `atom`, with what its type asks given: a place
    /// is one value whichever scope first read it.
    fn fresh(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Result<W::Value, Why> {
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

    /// A new value of the domain for `atom`.
    fn domain_value(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let sort = self.sort_of(ty, w)?;
        let now = self.model.vocab().now();
        let unstated = (atom.is_written())
            .then(|| self.plan().and_then(|plan| plan.first_callee()))
            .flatten()
            .map(|by| {
                ReadOpen::new(
                    OpenOf::Unstated(by),
                    Some(atom.at(Moment::Before)),
                    self.model,
                )
            });
        let entity = Entity::new(atom.clone(), atom.is_input(now), unstated, at);
        Ok(w.fresh(&sort, entity))
    }

    /// A new value for `atom`, of the type `ty`, with what its type asks
    /// given. What a step writes is not given to meet a refinement: that
    /// is asked of it, and is open where no rule gives the value written.
    fn variable(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Result<W::Value, Why> {
        let value = self.fresh(atom, ty, at, w)?;
        self.keep(atom, value.clone(), ty, at, w);
        Ok(value)
    }

    /// Gives what the type `ty` of `atom`'s value asks: that it is among
    /// the variants the type holds, and where the step does not write it,
    /// that it is unique where the type says so and meets each refinement.
    fn typed(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        let resolved = self.resolved(ty);
        let Ok(meant) = Meant::answer(value, resolved, w) else {
            return;
        };
        let types = self.model.signed().types();
        let held = match types.ty(ty).held_variants() {
            Ok(held) => held.map(<[_]>::to_vec),
            // The type's error was reported where the type was made, and this reports nothing in its place.
            Err(_) => None,
        };
        if let Some(held) = held {
            let among = self.among(&meant, &held, ty, w);
            let given = Given::new(GivenOf::Held, Some(atom.clone()), self.model);
            self.assume(among, given, w);
        }
        if atom.is_written() {
            return;
        }
        if let Some(unique) = self.unique_in(meant.clone(), ty, at, w) {
            let given = Given::new(GivenOf::Held, Some(atom.clone()), self.model);
            self.assume(unique, given, w);
        }
        for ask in self.model.signed().asks(ty) {
            if self.refining.contains(&ask.refine) {
                continue;
            }
            let nested = is_nested_ask_path(&ask.path);
            let holds = if nested {
                w.nested_ask(|w| self.asked_at(meant.clone(), ty, &ask.path, ask.refine, at, w))
            } else {
                self.asked_at(meant.clone(), ty, &ask.path, ask.refine, at, w)
            };
            let given = Given::new(
                GivenOf::Asks(ask.refine, nested),
                Some(atom.clone()),
                self.model,
            );
            self.assume(holds, given, w);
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
            Ok(LocalBound::Place(atom)) => return self.atom(&atom.at(now), ty, at, w),
            Ok(LocalBound::Provided(atom, from, by)) => {
                return self.provided_at(&atom.at(now), (from, ty), &by, at, w);
            }
            Err(ended) => ended,
        };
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
    /// instance: a parameter of a body the goal reads is a local of it.
    pub(super) fn held_atom(&self, local: LocalRef<'_>, moment: Moment) -> Option<Atom> {
        if !local.binds_instance() {
            return None;
        }
        // A parameter and the value that answers are what a call gives,
        // read where the call binds them.
        let instance = &self.head().instance;
        (!instance.root().given_by_call()).then(|| Atom::held(instance, moment))
    }

    /// The atom of the place `place` names, at `moment`, where it names one
    /// this frame reads.
    pub(super) fn place_at(&self, place: &PlaceRef<'m>, moment: Moment) -> Option<Atom> {
        let path = place.viewed();
        let root = match path.root {
            PlaceRoot::Held(held) => Atom::of(AtomOf::Held(Root::of(held), moment)),
            PlaceRoot::Local(local) => match self.stands(local) {
                Ok(LocalBound::Place(atom)) => atom.at(moment),
                Ok(LocalBound::Value(_) | LocalBound::Provided(..)) => return None,
                Err(_) => self.held_atom(local, moment)?,
            },
        };
        Some(root.under(&path.fields))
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
