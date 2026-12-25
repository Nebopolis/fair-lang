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
use fair_value::Interim;

use super::atom::{Atom, AtomOf};
use super::handles::{Entity, Given, GivenOf, OpenOf, ReadOpen, Why};
use super::parts::Says;
use super::session::{Interpreting, LocalBound, Meaning, Meant, Opens, Standing};
use super::theory::World;

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// What `atom` stands for in this scope or one around it, with its type.
    pub(super) fn found_atom(&self, atom: &Atom) -> Option<(W::Value, TyId)> {
        todo!()
    }

    /// Whether this scope or one around it keeps `atom`.
    pub(super) fn has_atom(&self, atom: &Atom) -> bool {
        todo!()
    }

    /// The value `atom` stands for, of the type `ty`, made once with what
    /// its type asks given. A place the stretch of the step that ends at
    /// its moment does not write holds what it held before; one it writes
    /// only fields of is made of its fields; one it may write whatever it
    /// does is a doubt, pinned outside a binder to what it held before.
    pub(super) fn atom(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// The type of the place `atom` stands for, where the design states
    /// it: its root's, through the record each field is read of.
    fn place_ty(&mut self, atom: &Atom) -> Option<TyId> {
        todo!()
    }

    /// Where `atom` is a place a call of the step writes: stated when the
    /// call's own frame reads it as the call leaves it, and else read open
    /// where no such frame read it.
    fn stated(&mut self, atom: &Atom, w: &mut W) {
        todo!()
    }

    /// Keeps `value` as what `atom` stands for, with nothing given but that
    /// it is the field of the atom it is a field of, and the atoms that are
    /// its fields are its fields.
    pub(super) fn keep(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        todo!()
    }

    /// Gives that `value`, kept for `atom`, is the field of the atom it is
    /// a field of, and that the atoms that are its fields are its fields.
    fn tied(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        todo!()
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
        todo!()
    }

    /// The domain's value of `atom`, with what its type asks given: a place
    /// is one value whichever scope first read it.
    fn fresh(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Result<W::Value, Why> {
        todo!()
    }

    /// A new value of the domain for `atom`.
    fn domain_value(
        &mut self,
        atom: &Atom,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// A new value for `atom`, of the type `ty`, with what its type asks
    /// given. What a step writes is not given to meet a refinement: that
    /// is asked of it, and is open where no rule gives the value written.
    fn variable(&mut self, atom: &Atom, ty: TyId, at: NodeRef, w: &mut W) -> Result<W::Value, Why> {
        todo!()
    }

    /// Gives what the type `ty` of `atom`'s value says: that each part of it
    /// is among the variants its type holds, and where the step does not
    /// write it, that it is unique where the type says so and meets each
    /// refinement.
    fn typed(&mut self, atom: &Atom, value: W::Value, ty: TyId, at: NodeRef, w: &mut W) {
        todo!()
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
        todo!()
    }

    /// The atom of what `local` holds at `moment`, where it stands for the
    /// instance and no binder gives its value: a parameter of a body the goal
    /// reads is a local of it.
    pub(super) fn held_atom(&self, local: LocalRef<'_>, moment: Moment) -> Option<Atom> {
        todo!()
    }

    /// The atom of the place `place` names, at `moment`, where it names one
    /// this frame reads.
    pub(super) fn place_at(&self, place: &PlaceRef<'m>, moment: Moment) -> Option<Atom> {
        todo!()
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
        todo!()
    }
}
