//! Which values of one type are values of another, as the forms of the two
//! say, stated once: the one meaning of `x ∈ T`, of a value the interpreter
//! knows and of a domain's alike, and how a value that is one is read as a
//! value of the other type.

use fair_names::layout::LaidOut;
use fair_names::symbols::VariantId;
use fair_syntax::NodeRef;
use fair_terms::Logic;
use fair_types::kind::{Base, RefValue, TyForm, TyId, kinds};
use fair_types::num::Shared;
use fair_types::provide::Provisions;
use fair_value::{CheckerFault, Interim, NoValue, Value};

use super::forms::known_of;
use super::handles::{ArmOf, PartOf, Why};
use super::session::{Interpreting, Meaning, Meant, Standing};
use super::sorts::{LaidArm, Shape};
use super::theory::World;

/// How the values of one type are among those of another, where neither is
/// a refinement: which of them are, and what of a value it rests on.
enum Kin {
    /// Each one is, as it is.
    Each,
    /// Each one is, a provider's read as a value of the interface through these.
    Provides(Box<Provisions>),
    /// None is.
    Never,
    /// Those with no fraction are.
    Whole,
    /// Neither type says.
    Unsaid,
    /// It is `none`, which the other holds.
    None,
    /// `none` is, of an optional, and no other.
    Absent,
    /// What an optional holds is, of this type, and `none` is not.
    Held(TyId),
    /// `none` is, and what the one optional holds where the other holds it.
    HeldBoth(TyId, TyId),
    /// It is where it is one of what the other, an optional, holds.
    OfHeld(TyId),
    /// A sum's is where the value at its arm is.
    AtArm(Vec<TyId>),
    /// It is where it is of an arm of the other, a sum.
    OfArm(Vec<TyId>),
    /// A list or a set is where each member, of the first type, is of the second.
    Members(TyId, TyId),
    /// A map is where each key and each value it holds is.
    Pairs((TyId, TyId), (TyId, TyId)),
    /// It is where it is one of these variants, any where there are none,
    /// and each of its parts is.
    Parts(Option<Vec<VariantId>>),
    /// A record is, that takes its fields from the other, where each field is.
    Taken,
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// How the values of `own` are among those of `ty`: the one match over
    /// the forms of the two.
    fn kin(&self, own: TyId, ty: TyId) -> Result<Kin, Why> {
        todo!()
    }

    /// Whether the types alone say that a value of `own` is one of `ty`,
    /// or that none is: neither where it rests on the value.
    fn settled(&self, own: TyId, ty: TyId) -> Result<Option<bool>, Why> {
        todo!()
    }

    /// That `value` is a value of `ty`: `x ∈ T`.
    pub(super) fn in_type(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That the ratio `value` has no fraction.
    fn is_whole(&mut self, value: Meant<'m, W>, w: &mut W) -> Meaning<'m, W> {
        todo!()
    }

    /// The arms of `arms` the known `value`, of a sum of them, may be at: a
    /// value says no arm of its own.
    fn arms_of_known(&self, value: &Value, arms: &[TyId]) -> Result<Vec<TyId>, Why> {
        todo!()
    }

    /// That `value`, of a sum of `arms`, is a value of `ty`: the value at the
    /// arm it is at is one.
    fn in_type_at_arm(
        &mut self,
        value: &Meant<'m, W>,
        arms: &[TyId],
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That each member of the list or the set `value` is a value of `ty`.
    fn members_in_type(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That each key of the map `value` is one of the map type `ty`'s, and
    /// what it holds at each is of the type `held`.
    fn pairs_in_type(
        &mut self,
        value: &Meant<'m, W>,
        (ty, held): (TyId, TyId),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The arms `ty` shares with the type `own` of one declaration or
    /// length, but for a variant not in `among`: each with the type of each
    /// of its parts in `ty`.
    fn arms_shared(
        &mut self,
        (own, ty): (TyId, TyId),
        among: Option<&[VariantId]>,
    ) -> Result<Vec<LaidArm>, Why> {
        todo!()
    }

    /// What `read` gives of the parts of a value of `own` as those of `ty`,
    /// unread where a part of it asks the same of an unknown value again: a
    /// type that holds itself has no end of parts.
    fn part_by_part<T>(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        read: impl FnOnce(&mut Self) -> Result<T, Why>,
    ) -> Result<T, Why> {
        todo!()
    }

    /// That `value` is one of the variants `among`, any where there are
    /// none, and that each of its parts is of the type `ty` gives that part.
    fn parts_in_type(
        &mut self,
        value: &Meant<'m, W>,
        (ty, among): (TyId, Option<&[VariantId]>),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `value`, which a test, a guard or a pattern says is one of `to`,
    /// read as a value of `to`.
    pub(super) fn narrowed(
        &mut self,
        value: Meant<'m, W>,
        to: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `value`, of a sum of `arms`, read as `to` at the arm it is at.
    fn narrowed_at_arm(
        &mut self,
        value: Meant<'m, W>,
        arms: &[TyId],
        to: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `value`, of no sum, read as a value of the sum `to` of `arms`, at the
    /// arm it is of.
    fn narrowed_to_arm(
        &mut self,
        value: &Meant<'m, W>,
        arms: &[TyId],
        to: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// `value` read as a value of `to`, of the same declaration or length,
    /// made of each of its parts so read, at the variant of `among` it is.
    fn narrowed_parts(
        &mut self,
        value: &Meant<'m, W>,
        (to, among): (TyId, Option<&[VariantId]>),
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }
}
