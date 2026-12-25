//! The reads shaped by a type, each stated once: a field of a value, a
//! part of an arm, whether a value is at an arm, a value made at an arm,
//! and these read of a sum's arms and of an optional. A known value is
//! read at an arm only where it is of the arm.

use std::collections::BTreeMap;

use fair_syntax::NodeRef;

use fair_names::symbols::{FieldId, Group as _, VariantId};
use fair_terms::{Logic, ReadBy};
use fair_types::asks::{Among, Ask, PartStep, RefineId, Said};
use fair_types::kind::TyId;
use fair_value::{Interim, NoValue, Value};

use super::fold::Fold;
use super::handles::{ArmAt, ArmOf, GivenOf, PartAt, PartOf, Why};
use super::session::{Interpreting, Meaning, Meant, ReadAt, Standing, Truthful};
use super::sorts::{FamilyFailed, FamilyOf, Shape};
use super::theory::{Theory, World};
use super::truths;

/// Each part an ask reaches, with the truth that what is asked holds of it.
pub(super) type AskedParts<'m, W> = Vec<(Meant<'m, W>, <W as Theory<'m>>::Truth)>;

/// What is asked of each part a path reaches.
#[derive(Clone, Copy)]
enum AskedOf<'a> {
    /// This refinement.
    Refinement(RefineId),
    /// That it is one of these variants.
    Among(&'a [VariantId]),
    /// Each of these, at its own path from the part.
    Each(&'a [Says]),
}

/// The rest of a path, with what is asked of each part it reaches and the
/// node it is read at.
type OnPath<'a> = (&'a [PartStep], AskedOf<'a>, NodeRef);

/// One thing a type says of each value of it that the value's form does not.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Says {
    /// Which variants a part of it is among.
    Among(Among),
    /// A refinement of a part of it.
    Asks(Ask),
}

impl Says {
    /// The part of the value it says it of.
    fn path(&self) -> &[PartStep] {
        todo!()
    }

    /// The first step of its path, with what is said of the part that step
    /// reaches: none where it is said of the whole value.
    fn stepped(&self) -> Option<(PartStep, Says)> {
        todo!()
    }

    /// Whether it is said of each member of a collection, so a domain may
    /// put it off.
    fn of_members(&self) -> bool {
        todo!()
    }

    /// What it is given as, of a value of its type.
    pub(super) fn given(&self) -> GivenOf {
        todo!()
    }

    /// What it is given as, of what a call of `of` at `at` gives: what is
    /// said of the whole value is the call's contract.
    pub(super) fn given_by(&self, of: ReadBy, at: NodeRef) -> GivenOf {
        todo!()
    }
}

/// Whether `path` leads into the members of a collection, of each of which
/// the domain is given what is asked, and may put it off.
pub(super) fn is_of_members(path: &[PartStep]) -> bool {
    todo!()
}

/// The sort of an optional of one type, with its element sort and one part.
struct OptionalOf<'m, W: World<'m>> {
    sort: W::Sort,
    element: W::Sort,
    part: PartAt<'m>,
}

/// The pairs of the map `value` knows, none where it knows no value.
///
/// # Errors
/// The known value is no map, so the read is `fault`.
fn known_pairs<'v, 'm, W: World<'m>>(
    value: &'v Meant<'m, W>,
) -> Result<Option<&'v BTreeMap<Value, Value>>, Why> {
    todo!()
}

/// What a domain read of a core native gave, where it has a theory of it;
/// else the value of the type `ty` is unread, as of any call it does not
/// compute.
pub(super) fn unread<T>(read: Option<T>, ty: TyId) -> Result<T, Why> {
    todo!()
}

/// The arms of `shape` that have the field `field`: one for a record, and
/// each variant that carries it, as two variants that spread one record do.
fn field_arms(shape: &Shape, field: FieldId) -> Vec<ArmOf> {
    todo!()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The field `field` of `value`, of the type `holder`, to go on from or to
    /// carry over as it is, which reads nothing for the question.
    pub(super) fn carried_field(
        &mut self,
        value: Meant<'m, W>,
        field: FieldId,
        holder: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The field `field` of `value`, of the type `holder`.
    pub(super) fn read_field(
        &mut self,
        value: Meant<'m, W>,
        field: FieldId,
        holder: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The `index` element of the tuple `value`, of the type `holder`.
    pub(super) fn read_tuple_index(
        &mut self,
        value: Meant<'m, W>,
        index: usize,
        holder: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The tuple of `ty` made of `parts`.
    pub(super) fn tuple_made(
        &mut self,
        ty: TyId,
        parts: Vec<Meant<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The field `field` that `value`, a value of `holder` at the variant
    /// `variant`, carries, at the type that variant holds it at.
    pub(super) fn read_variant_field(
        &mut self,
        value: Meant<'m, W>,
        holder: TyId,
        (variant, field): (VariantId, FieldId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The field `field` of `value`, a value of `holder` that several arms
    /// `arms` carry it in: read of the arm the value is at.
    fn read_at_its_arm(
        &mut self,
        value: Meant<'m, W>,
        holder: TyId,
        field: FieldId,
        arms: &[ArmOf],
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The part `part` of the arm `arm` of `value`, a value of `ty`.
    pub(super) fn read_part(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        (arm, part): (ArmOf, PartOf),
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That `value`, a value of `ty`, is of the arm `arm`: a truth the interpreter
    /// knows where it knows the value.
    pub(super) fn is_at_arm(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        arm: ArmOf,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value of `ty` of the arm `arm` made of `parts`.
    pub(super) fn made_at(
        &mut self,
        ty: TyId,
        arm: ArmOf,
        parts: Vec<Meant<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The fields a value of the record or the op's own variant `ty` has,
    /// in the order of its layout.
    pub(super) fn fields_of(&mut self, ty: TyId) -> Result<Vec<FieldId>, Why> {
        todo!()
    }

    /// The record of `ty` made of `fields`.
    pub(super) fn record_made(
        &mut self,
        ty: TyId,
        fields: Vec<(FieldId, Meant<'m, W>)>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The variant `variant` of `ty` made of `fields`.
    pub(super) fn variant_made(
        &mut self,
        variant: VariantId,
        ty: TyId,
        fields: Vec<(FieldId, Meant<'m, W>)>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value of each of `parts` in order, each given by its field and
    /// read as the type of its part.
    fn parts_given(
        &mut self,
        parts: &[(PartOf, TyId)],
        mut given: Vec<(FieldId, Meant<'m, W>)>,
        w: &mut W,
    ) -> Result<Vec<Meant<'m, W>>, Why> {
        todo!()
    }

    /// That `value`, of `ty`, is the variant `variant`.
    pub(super) fn is_variant(
        &mut self,
        value: Meant<'m, W>,
        variant: VariantId,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The variants of the enum `ty`, in order.
    pub(super) fn variants_of(&mut self, ty: TyId) -> Result<Vec<VariantId>, Why> {
        todo!()
    }

    /// Whether `ty` is a sum, under its refinements.
    pub(super) fn is_sum(&mut self, ty: TyId) -> bool {
        todo!()
    }

    /// The arms of the sum `sum`, in order.
    pub(super) fn sum_arms(&mut self, sum: TyId) -> Result<Vec<TyId>, Why> {
        todo!()
    }

    /// The arm of the sum `sum` at its `nth` place.
    fn sum_arm(&mut self, sum: TyId, nth: usize) -> Result<ArmOf, Why> {
        todo!()
    }

    /// That `value`, of the sum `sum`, is at its `nth` arm.
    pub(super) fn sum_is(
        &mut self,
        value: Meant<'m, W>,
        sum: TyId,
        nth: usize,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value of `value`, of the sum `sum`, at its `nth` arm.
    pub(super) fn sum_part(
        &mut self,
        value: Meant<'m, W>,
        sum: TyId,
        nth: usize,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value of the sum `sum` that is `value` at its `nth` arm.
    pub(super) fn sum_made(
        &mut self,
        nth: usize,
        sum: TyId,
        value: Meant<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That `value`, a value of the optional type `ty`, holds a value.
    pub(super) fn optional_is(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The value `value`, of the optional type `ty`, holds where it holds one.
    pub(super) fn optional_part(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The optional of `ty` that holds `value`, or none.
    pub(super) fn optional_made(
        &mut self,
        value: Option<Meant<'m, W>>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// The sort of the optional of the type `of`, with its arm that holds
    /// a value and that arm's one part, for a native that gives an
    /// optional of a type that has no type of its own here.
    fn optional_sort_of(&mut self, of: TyId, w: &mut W) -> Result<OptionalOf<'m, W>, Why> {
        todo!()
    }

    /// The value held of the type `held` after a native that gives an
    /// optional of it: what `native` reads at the optional's sort, unread
    /// where the domain has no theory of it, and then its held part.
    pub(super) fn held_by(
        &mut self,
        held: TyId,
        native: impl FnOnce(&mut W, &W::Sort) -> Option<W::Value>,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }

    /// Each part of `value`, of `ty`, at the path `ask` names, with the
    /// truth that `ask`'s refinement holds of it, read at `at`.
    ///
    /// # Errors
    /// A part on the path has no meaning.
    pub(super) fn asked_parts(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        ask: &Ask,
        at: NodeRef,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        todo!()
    }

    /// That the refinement `refine` holds of the part of `value`, of the
    /// type `ty`, at `path`: of the value of an optional where it is
    /// present, of each member of a collection, and of the value at an arm
    /// or a variant where it is there.
    pub(super) fn asked_at(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        path: &[PartStep],
        refine: RefineId,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That each of `said` holds of `value`, of `ty`: what is said of the
    /// whole of it, and of each part a first step reaches, that the part is
    /// of its type where the rest is all its type says.
    fn said_by_part(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        said: &[Says],
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// Each thing `ty` says of a value of it, but for a refinement being
    /// read, whose reading would ask it again.
    pub(super) fn says(&self, ty: TyId) -> Vec<Says> {
        todo!()
    }

    /// Whether `ty` says something of a value of it whole.
    pub(crate) fn asks_whole(&self, ty: TyId) -> bool {
        todo!()
    }

    /// Each thing `ty` says of a value of it whole, and not of a part alone.
    pub(super) fn says_whole(&self, ty: TyId) -> Vec<Says> {
        todo!()
    }

    /// That what `says`, one thing `ty` says of a value of it, holds of `value`.
    pub(super) fn says_of(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        says: &Says,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// That `value`, of the sort of `ty`, is a value of `ty`: each thing the
    /// type says of its values holds of it.
    pub(super) fn of_type(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// That each thing `ty` says of its values holds of `value`, one of its sort.
    pub(super) fn says_all(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        todo!()
    }

    /// Every truth of `parts`.
    fn all_asked(parts: AskedParts<'m, W>, w: &mut W) -> W::Truth {
        todo!()
    }

    /// The parts `read` finds under `test`, each held only where `test` holds;
    /// where `test` is known false, `read` is not called and no part is given.
    fn asked_under(
        &mut self,
        test: Meant<'m, W>,
        read: impl FnOnce(&mut Self, &mut W) -> Result<AskedParts<'m, W>, Why>,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        todo!()
    }

    /// That what is `asked` holds of `part`, of `ty`.
    fn asked_here(
        &mut self,
        part: &Meant<'m, W>,
        ty: TyId,
        asked: AskedOf<'_>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }

    /// The parts of `value`, of `ty`, at `path`, with the truth that what is
    /// `asked` holds of each. A step whose test the interpreter knows
    /// false gives no part.
    fn walked(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        (path, asked, at): OnPath<'_>,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        todo!()
    }

    /// The parts of the members of the collection `value` at the rest of
    /// the path, each of the type `of`: each member the interpreter knows, as a known
    /// value, else the collection as one part, whose truth holds of every
    /// member of the range `over` gives, with the map it reads them from.
    fn walked_members(
        &mut self,
        value: Meant<'m, W>,
        (of, known): (TyId, Option<Vec<Value>>),
        over: impl FnOnce(
            &mut Self,
            &Meant<'m, W>,
            &mut W,
        ) -> Result<(W::Ranges, Option<W::Value>), Why>,
        on: OnPath<'_>,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        todo!()
    }

    /// That what the type `of` asks at the rest of its path holds of each
    /// member of `over`, or of the value the map `map` holds at it where
    /// one is given.
    fn asked_of_each(
        &mut self,
        over: W::Ranges,
        (of, on): (TyId, OnPath<'_>),
        map: Option<&W::Value>,
        w: &mut W,
    ) -> W::Truth {
        todo!()
    }

    /// That what the type `of` asks at the rest of its path holds of the
    /// member `members` holds, or of the value `map` holds at it.
    fn asked_of_member(
        &mut self,
        members: &[W::Value],
        (of, on): (TyId, OnPath<'_>),
        map: Option<W::Value>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        todo!()
    }
}
