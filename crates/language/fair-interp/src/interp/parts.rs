//! The reads shaped by a type, each stated once: a field of a value, a
//! part of an arm, whether a value is at an arm, a value made at an arm,
//! and these read of a sum's arms and of an optional. A known value is
//! read at an arm only where it is of the arm.

use std::collections::BTreeMap;

use fair_syntax::NodeRef;

use fair_names::symbols::{FieldId, Group as _, VariantId};
use fair_types::asks::{Ask, PartStep, RefineId};
use fair_types::kind::TyId;
use fair_value::{Interim, NoValue, Value};

use super::fold::Fold;
use super::handles::{ArmAt, ArmOf, PartAt, PartOf, Why};
use super::session::{Interpreting, Meaning, Meant, ReadAt, Standing, Truthful};
use super::sorts::{FamilyFailed, FamilyOf, Shape};
use super::theory::{Theory, World};
use super::truths;

/// Each part an ask reaches, with the truth that its refinement holds of it.
pub(super) type AskedParts<'m, W> = Vec<(Meant<'m, W>, <W as Theory<'m>>::Truth)>;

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
    match value.whole() {
        Some(Value::Map(pairs)) => Ok(Some(pairs)),
        Some(_) => Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm)),
        None => Ok(None),
    }
}

/// What a domain read of a core native gave, where it has a theory of it;
/// else the value of the type `ty` is unread, as of any call it does not
/// compute.
pub(super) fn unread<T>(read: Option<T>, ty: TyId) -> Result<T, Why> {
    read.ok_or(Why::Uncomputed(NoValue::Unread(ty)))
}

/// The arms of `shape` that have the field `field`: one for a record, and
/// each variant that carries it, as two variants that spread one record do.
fn field_arms(shape: &Shape, field: FieldId) -> Vec<ArmOf> {
    let Shape::Data { arms, .. } = shape else {
        return Vec::new();
    };
    let has =
        |parts: &[(PartOf, TyId)]| parts.iter().any(|(part, _)| *part == PartOf::Field(field));
    arms.iter()
        .filter(|(_, parts)| has(parts))
        .map(|(arm, _)| *arm)
        .collect()
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The field `field` of `value`, of the type `holder`.
    pub(super) fn read_field(
        &mut self,
        value: Meant<'m, W>,
        field: FieldId,
        holder: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let holder = self.resolved(holder);
        if let Some(Value::Node(node)) = value.whole() {
            return self.node_member(*node, field);
        }
        let shape = self.shape(holder)?;
        if let Some(of) = shape.held() {
            let held = self.optional_part(value, holder, w)?;
            return self.read_field(held, field, of, w);
        }
        // A record that spreads the holder is read at its own type.
        let own = self.resolved(value.ty);
        let holder = match self.shape(own) {
            Ok(shape) if !field_arms(&shape, field).is_empty() => own,
            _ => holder,
        };
        let shape = self.shape(holder)?;
        match field_arms(&shape, field).as_slice() {
            [] => Err(Why::Fault(fair_value::CheckerFault::Mislaid(
                field.symbol(),
            ))),
            [arm] => self.read_part(value, holder, (*arm, PartOf::Field(field)), w),
            arms => self.read_at_its_arm(value, holder, field, arms, w),
        }
    }

    /// The `index` element of the tuple `value`, of the type `holder`.
    pub(super) fn read_tuple_index(
        &mut self,
        value: Meant<'m, W>,
        index: usize,
        holder: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let holder = self.resolved(holder);
        let shape = self.shape(holder)?;
        if let Some(of) = shape.held() {
            let held = self.optional_part(value, holder, w)?;
            return self.read_tuple_index(held, index, of, w);
        }
        let Some(elems) = shape.tuple_elems() else {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        };
        let arity = elems.len();
        if index >= arity {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        }
        self.read_part(
            value,
            holder,
            (ArmOf::Tuple(arity), PartOf::TupleSlot(index)),
            w,
        )
    }

    /// The tuple of `ty` made of `parts`.
    pub(super) fn tuple_made(
        &mut self,
        ty: TyId,
        parts: Vec<Meant<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = self.resolved(ty);
        let shape = self.shape(ty)?;
        let Some(elems) = shape.tuple_elems() else {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        };
        if elems.len() != parts.len() {
            return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
        }
        let elem_tys = elems.to_vec();
        let mut fitted = Vec::with_capacity(parts.len());
        for (part, elem_ty) in parts.into_iter().zip(elem_tys) {
            fitted.push(self.fitted_to(part, elem_ty, w)?);
        }
        self.made_at(ty, ArmOf::Tuple(fitted.len()), fitted, w)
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
        let holder = self.resolved(holder);
        let part = (ArmOf::Variant(variant), PartOf::Field(field));
        self.read_part(value, holder, part, w)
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
        if let Some(made) = value.made()
            && arms.contains(&made.arm)
        {
            let arm = made.arm;
            return self.read_part(value, holder, (arm, PartOf::Field(field)), w);
        }
        let mut cases = Vec::with_capacity(arms.len());
        let mut read_ty = None;
        for arm in arms {
            let is = self.is_at_arm(value.clone(), holder, *arm, w)?;
            match is.known_truth()? {
                Some(false) => continue,
                Some(true) => {
                    return self.read_part(value, holder, (*arm, PartOf::Field(field)), w);
                }
                None => {}
            }
            let read = self.read_part(value.clone(), holder, (*arm, PartOf::Field(field)), w)?;
            read_ty.get_or_insert(read.ty);
            let is = is.into_truth(w)?;
            cases.push((is, self.value(read, w)?));
        }
        let ty = read_ty.ok_or(Why::Uncomputed(NoValue::Unread(holder)))?;
        let sort = self.sort_of(ty, w)?;
        let chosen = w.choose(&sort, cases, false);
        Meant::answer(chosen, ty, w)
    }

    /// The part `part` of the arm `arm` of `value`, a value of `ty`.
    fn read_part(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        (arm, part): (ArmOf, PartOf),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = self.resolved(ty);
        let (at, part_ty) = self.part_at(ty, arm, part)?;
        let part_ty = self.resolved(part_ty);
        // A record built with a field that has no value, or holds a
        // template with a hole, still has the other fields.
        if let PartOf::Field(field) = part
            && let Some(known) = value.known_part()
            && let Some(read) = known.field(field)
        {
            return Ok(Meant::known(read?, part_ty));
        }
        // A value made of parts not all known gives the part it was made of.
        if let Some(made) = value.made()
            && made.arm == arm
            && let Some(read) = made.parts.get(at.index())
        {
            return Ok(read.meant.clone().retyped(part_ty));
        }
        let shape = self.shape(ty)?;
        let model = self.model;
        let known = move |[whole]: [&Value; 1]| -> Result<Value, NoValue> {
            let whole = whole.clone().leave()?;
            let found = match &*shape {
                Shape::Data { arms, .. } => {
                    Self::arm_of(&whole, arms, model)?.map(|(found, _)| found)
                }
                _ => None,
            };
            match part.read(&whole) {
                Some(read) if found == Some(arm) => Ok(Value::from(read.clone())),
                _ => Err(NoValue::Unread(part_ty)),
            }
        };
        let ask = move |s: &mut Self, [value]: [Meant<'m, W>; 1], w: &mut W| {
            let sort = s.sort_of(ty, w)?;
            let part_sort = s.sort_of(part_ty, w)?;
            let value = s.value(value, w)?;
            Ok(w.part(value, at, &sort, &part_sort))
        };
        self.folded([value], part_ty, known, ask, w)
    }

    /// That `value`, a value of `ty`, is of the arm `arm`: a truth the interpreter
    /// knows where it knows the value.
    fn is_at_arm(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        arm: ArmOf,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = self.resolved(ty);
        let shape = self.shape(ty)?;
        let model = self.model;
        let at = self.arm_at(ty, arm)?;
        let known = move |[whole]: [&Value; 1]| -> Result<bool, NoValue> {
            let whole = whole.clone().leave()?;
            match &*shape {
                Shape::Data { arms, .. } => match Self::arm_of(&whole, arms, model)? {
                    Some((found, _)) => Ok(found == arm),
                    None => Err(NoValue::Unread(ty)),
                },
                _ => at.holds(&whole),
            }
        };
        let ask = move |s: &mut Self, [value]: [Meant<'m, W>; 1], w: &mut W| {
            let sort = s.sort_of(ty, w)?;
            let value = s.value(value, w)?;
            Ok(w.is_arm(value, at, &sort))
        };
        let truth = self.truth_ty()?;
        self.folded_truth([value], truth, known, ask, w)
    }

    /// The value of `ty` of the arm `arm` made of `parts`.
    fn made_at(
        &mut self,
        ty: TyId,
        arm: ArmOf,
        parts: Vec<Meant<'m, W>>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = self.resolved(ty);
        let at = self.arm_at(ty, arm)?;
        // A sum's arm is not found from its bare part again, so it is made
        // in the domain at the arm given.
        let arm_found_again = !matches!(arm, ArmOf::Arm(..));
        let known: Option<Vec<Interim>> = parts
            .iter()
            .map(|part| part.known_part().cloned())
            .collect();
        let fold = match known.filter(|_| arm_found_again) {
            Some(known) => match at.make_known(known) {
                Some(made) => Fold::Known(Meant::known(made, ty)),
                None => Fold::Refused(Why::Fault(fair_value::CheckerFault::MalformedTerm)),
            },
            None => Fold::Unfolded,
        };
        fold.or_ask(|| {
            let sort = self.sort_of(ty, w)?;
            let mut read = Vec::with_capacity(parts.len());
            for meant in parts {
                let value = self.value(meant.clone(), w)?;
                read.push(ReadAt { value, meant });
            }
            let values = read.iter().map(|part| part.value.clone()).collect();
            let made = Meant::answer(w.make(&sort, at, values), ty, w)?;
            Ok(made.made_of(arm, read))
        })
    }

    /// The fields a value of the record or the op's own variant `ty` has,
    /// in the order of its layout.
    pub(super) fn fields_of(&mut self, ty: TyId) -> Result<Vec<FieldId>, Why> {
        let shape = self.shape(ty)?;
        let fields = shape
            .fields()
            .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let each = fields.iter().filter_map(|(part, _)| match part {
            PartOf::Field(field) => Some(*field),
            PartOf::TupleSlot(_) | PartOf::Whole => None,
        });
        Ok(each.collect())
    }

    /// The record of `ty` made of `fields`.
    pub(super) fn record_made(
        &mut self,
        ty: TyId,
        fields: Vec<(FieldId, Meant<'m, W>)>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let shape = self.shape(ty)?;
        let Shape::Data { arms, .. } = &*shape else {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        };
        let (arm, parts) = arms
            .first()
            .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        let parts = self.parts_given(parts, fields, w)?;
        self.made_at(ty, *arm, parts, w)
    }

    /// The variant `variant` of `ty` made of `fields`.
    pub(super) fn variant_made(
        &mut self,
        variant: VariantId,
        ty: TyId,
        fields: Vec<(FieldId, Meant<'m, W>)>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let shape = self.shape(ty)?;
        let arm = ArmOf::Variant(variant);
        match &*shape {
            // A variant of an enum that carries nothing is the value of its finite sort.
            Shape::Finite(_) => self.made_at(ty, arm, Vec::new(), w),
            Shape::Data { .. } => {
                let (_, (_, parts)) =
                    shape
                        .arm(arm)
                        .ok_or(Why::Fault(fair_value::CheckerFault::Mislaid(
                            variant.symbol(),
                        )))?;
                let parts = self.parts_given(parts, fields, w)?;
                self.made_at(ty, arm, parts, w)
            }
            _ => Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm)),
        }
    }

    /// The value of each of `parts` in order, each given by its field and
    /// read as the type of its part.
    fn parts_given(
        &mut self,
        parts: &[(PartOf, TyId)],
        mut given: Vec<(FieldId, Meant<'m, W>)>,
        w: &mut W,
    ) -> Result<Vec<Meant<'m, W>>, Why> {
        let mut each = Vec::with_capacity(parts.len());
        for (part, ty) in parts {
            let PartOf::Field(field) = part else {
                return Err(Why::Fault(fair_value::CheckerFault::MalformedTerm));
            };
            let found = given.iter().position(|(one, _)| one == field);
            let found = found.ok_or(Why::Fault(fair_value::CheckerFault::Mislaid(
                field.symbol(),
            )))?;
            let (_, meant) = given.swap_remove(found);
            each.push(self.fitted_to(meant, *ty, w)?);
        }
        Ok(each)
    }

    /// That `value`, of `ty`, is the variant `variant`.
    pub(super) fn is_variant(
        &mut self,
        value: Meant<'m, W>,
        variant: VariantId,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let shape = self.shape(ty)?;
        if !matches!(
            &*shape,
            Shape::Finite(_)
                | Shape::Data {
                    of: FamilyOf::Enum(_),
                    ..
                }
        ) {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        }
        self.is_at_arm(value, ty, ArmOf::Variant(variant), w)
    }

    /// The variants of the enum `ty`, in order.
    pub(super) fn variants_of(&mut self, ty: TyId) -> Result<Vec<VariantId>, Why> {
        let shape = self.shape(ty)?;
        match &*shape {
            Shape::Finite(of) => Ok(self.model.signed().names().symbols().variants(*of).to_vec()),
            Shape::Data { arms, .. } => {
                let each = arms.iter().filter_map(|(arm, _)| match arm {
                    ArmOf::Variant(variant) => Some(*variant),
                    _ => None,
                });
                Ok(each.collect())
            }
            _ => Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm)),
        }
    }

    /// Whether `ty` is a sum, under its refinements.
    pub(super) fn is_sum(&mut self, ty: TyId) -> bool {
        // A type that is an error is no sum: it has no shape to read.
        self.shape(ty).is_ok_and(|shape| shape.arms().is_some())
    }

    /// The arms of the sum `sum`, in order.
    pub(super) fn sum_arms(&mut self, sum: TyId) -> Result<Vec<TyId>, Why> {
        let shape = self.shape(sum)?;
        let arms = shape
            .arms()
            .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
        Ok(arms.to_vec())
    }

    /// The arm of the sum `sum` at its `nth` place.
    fn sum_arm(&mut self, sum: TyId, nth: usize) -> Result<ArmOf, Why> {
        let shape = self.shape(sum)?;
        let Shape::Data { arms, .. } = &*shape else {
            return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
        };
        let found = arms.get(nth).map(|(arm, _)| *arm);
        found.ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))
    }

    /// That `value`, of the sum `sum`, is at its `nth` arm.
    pub(super) fn sum_is(
        &mut self,
        value: Meant<'m, W>,
        sum: TyId,
        nth: usize,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let arm = self.sum_arm(sum, nth)?;
        self.is_at_arm(value, sum, arm, w)
    }

    /// The value of `value`, of the sum `sum`, at its `nth` arm.
    pub(super) fn sum_part(
        &mut self,
        value: Meant<'m, W>,
        sum: TyId,
        nth: usize,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let arm = self.sum_arm(sum, nth)?;
        self.read_part(value, sum, (arm, PartOf::Whole), w)
    }

    /// The value of the sum `sum` that is `value` at its `nth` arm.
    pub(super) fn sum_made(
        &mut self,
        nth: usize,
        sum: TyId,
        value: Meant<'m, W>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let arm = self.sum_arm(sum, nth)?;
        self.made_at(sum, arm, vec![value], w)
    }

    /// That `value`, a value of the optional type `ty`, holds a value.
    pub(super) fn optional_is(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        self.is_at_arm(value, ty, ArmOf::Held, w)
    }

    /// The value `value`, of the optional type `ty`, holds where it holds one.
    pub(super) fn optional_part(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        self.read_part(value, ty, (ArmOf::Held, PartOf::Whole), w)
    }

    /// The optional of `ty` that holds `value`, or none.
    pub(super) fn optional_made(
        &mut self,
        value: Option<Meant<'m, W>>,
        ty: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        match value {
            Some(value) => self.made_at(ty, ArmOf::Held, vec![value], w),
            None => self.made_at(ty, ArmOf::Absent, Vec::new(), w),
        }
    }

    /// The sort of the optional of the type `of`, with its arm that holds
    /// a value and that arm's one part, for a native that gives an
    /// optional of a type that has no type of its own here.
    fn optional_sort_of(&mut self, of: TyId, w: &mut W) -> Result<OptionalOf<'m, W>, Why> {
        let held = ArmAt::new(1, ArmOf::Held, self.model);
        let part = PartAt::new(0, PartOf::Whole, held);
        let element = self.sort_of(of, w)?;
        let family = match self.family(FamilyOf::Optional, w) {
            Ok(family) => family,
            Err(FamilyFailed::Refused(sort)) => {
                return Ok(OptionalOf {
                    sort,
                    element,
                    part,
                });
            }
            Err(FamilyFailed::Why(why)) => return Err(why),
        };
        let arms = [
            (ArmOf::Absent, Vec::new()),
            (ArmOf::Held, vec![(PartOf::Whole, of)]),
        ];
        let sort = self.data_sort(&family, std::slice::from_ref(&element), &arms, None, w)?;
        Ok(OptionalOf {
            sort,
            element,
            part,
        })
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
        let optional = self.optional_sort_of(held, w)?;
        let got = native(w, &optional.sort);
        let got = unread(got, held)?;
        Ok(w.part(got, optional.part, &optional.sort, &optional.element))
    }

    /// `value`, of the type `from`, read as the narrower `to` a guard or a
    /// pattern says it is: an optional's value, a sum's at that arm, a sub-sum,
    /// or an optional whose inner type narrowed.
    pub(super) fn narrowed(
        &mut self,
        value: Meant<'m, W>,
        (from, to): (TyId, TyId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let from = self.resolved(from);
        let to = self.resolved(to);
        let types = self.model.signed().types();
        let asked = types.unrefined(to);
        // A type that is an error has no shape: it narrows to nothing.
        let (had, wants) = (self.shape(from).ok(), self.shape(asked).ok());
        let had_held = had.as_deref().and_then(Shape::held);
        let wants_held = wants.as_deref().and_then(Shape::held);
        if let Some(from_held) = had_held {
            if let Some(to_held) = wants_held {
                if types.unrefined(from_held) != types.unrefined(to_held) {
                    return self.narrow_optional(value, (from, from_held), (to, to_held), w);
                }
                return Ok(value.retyped(to));
            }
            let inner = self.optional_part(value, from, w)?;
            return self.narrowed(inner, (from_held, to), w);
        }
        let had_arms = had.as_deref().and_then(Shape::arms).map(<[TyId]>::to_vec);
        let wants_arms = wants.as_deref().and_then(Shape::arms).map(<[TyId]>::to_vec);
        if let Some(arms) = had_arms {
            if let Some(want_arms) = wants_arms {
                if arms != want_arms {
                    return self.narrow_sub_sum(value, (from, &arms), (to, &want_arms), w);
                }
                return Ok(value.retyped(to));
            }
            let nth = arms.iter().position(|arm| types.unrefined(*arm) == asked);
            let nth = nth.ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
            return self.sum_part(value, from, nth, w);
        }
        Ok(value.retyped(to))
    }

    /// Narrows `Optional(from_held)` to `Optional(to_held)` when the inner type narrowed
    /// (for example `Checkout? ∪ CheckoutError` narrowing to `Checkout?`).
    fn narrow_optional(
        &mut self,
        value: Meant<'m, W>,
        (from, from_held): (TyId, TyId),
        (to, to_held): (TyId, TyId),
        w: &mut W,
    ) -> Meaning<'m, W> {
        if matches!(value.held, super::session::Repr::Known(_)) {
            return Ok(value.retyped(to));
        }
        let present = self.optional_is(value.clone(), from, w)?.into_truth(w)?;
        let absent = w.not(present.clone());
        let held = self.optional_part(value, from, w)?;
        let narrowed_held = self.narrowed(held, (from_held, to_held), w)?;
        let some_val = self.optional_made(Some(narrowed_held), to, w)?;
        let some_val = self.value(some_val, w)?;
        let none_val = self.optional_made(None, to, w)?;
        let none_val = self.value(none_val, w)?;
        let sort = self.sort_of(to, w)?;
        let chosen = w.choose(&sort, vec![(present, some_val), (absent, none_val)], false);
        Meant::answer(chosen, to, w)
    }

    /// Narrows a sum `from` with `from_arms` to a sub-sum `to` with `want_arms`.
    fn narrow_sub_sum(
        &mut self,
        value: Meant<'m, W>,
        (from, from_arms): (TyId, &[TyId]),
        (to, want_arms): (TyId, &[TyId]),
        w: &mut W,
    ) -> Meaning<'m, W> {
        if matches!(value.held, super::session::Repr::Known(_)) {
            return Ok(value.retyped(to));
        }
        let types = self.model.signed().types();
        let mut cases = Vec::with_capacity(want_arms.len());
        for (dst, want_arm) in want_arms.iter().enumerate() {
            let want_bare = types.unrefined(*want_arm);
            let src = from_arms
                .iter()
                .position(|arm| types.unrefined(*arm) == want_bare)
                .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
            let is = self.sum_is(value.clone(), from, src, w)?.into_truth(w)?;
            let part = self.sum_part(value.clone(), from, src, w)?;
            let made = self.sum_made(dst, to, part, w)?;
            let val = self.value(made, w)?;
            cases.push((is, val));
        }
        let sort = self.sort_of(to, w)?;
        let chosen = w.choose(&sort, cases, false);
        Meant::answer(chosen, to, w)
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
        self.walked(value, ty, &ask.path, ask.refine, at, w)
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
        let parts = self.walked(value, ty, path, refine, at, w)?;
        Ok(Self::all_asked(parts, w))
    }

    /// Every truth of `parts`.
    fn all_asked(parts: AskedParts<'m, W>, w: &mut W) -> W::Truth {
        truths::all(parts.into_iter().map(|(_, truth)| truth).collect(), w)
    }

    /// The parts `read` finds under `test`, each held only where `test` holds;
    /// where `test` is known false, `read` is not called and no part is given.
    fn asked_under(
        &mut self,
        test: Meant<'m, W>,
        read: impl FnOnce(&mut Self, &mut W) -> Result<AskedParts<'m, W>, Why>,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        self.under_test(
            test,
            Vec::new,
            |s, test, w| {
                let parts = read(s, w)?;
                let test = test.into_truth(w)?;
                let mut under = Vec::with_capacity(parts.len());
                for (part, truth) in parts {
                    under.push((part, truths::then(test.clone(), &truth, w)));
                }
                Ok(under)
            },
            w,
        )
    }

    /// The parts of `value`, of `ty`, at `path`, with the truth that the
    /// refinement `refine` holds of each. A step whose test the interpreter knows
    /// false gives no part.
    fn walked(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        path: &[PartStep],
        refine: RefineId,
        at: NodeRef,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        let Some((step, rest)) = path.split_first() else {
            let part = self.read_at(value, ty)?;
            let truth = self.refinement(refine, part.clone(), w)?;
            return Ok(vec![(part, truth)]);
        };
        let ty = self.resolved(ty);
        let shape = self.shape(ty)?;
        let on = (rest, refine, at);
        match step {
            PartStep::Field(field) => {
                let field_ty = self.field_ty(*field, ty)?;
                let value = self.read_at(value, ty)?;
                let part = self.read_field(value, *field, ty, w)?;
                self.walked(part, field_ty, rest, refine, at, w)
            }
            PartStep::TupleIndex(index) => {
                let Some(elems) = shape.tuple_elems() else {
                    return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
                };
                let Some(&elem_ty) = elems.get(*index) else {
                    return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
                };
                let value = self.read_at(value, ty)?;
                let part = self.read_tuple_index(value, *index, ty, w)?;
                self.walked(part, elem_ty, rest, refine, at, w)
            }
            PartStep::Present => {
                let Some(of) = shape.held() else {
                    return self.walked(value, ty, rest, refine, at, w);
                };
                let present = self.optional_is(value.clone(), ty, w)?;
                self.asked_under(
                    present,
                    |s, w| {
                        let held = s.optional_part(value, ty, w)?;
                        s.walked(held, of, rest, refine, at, w)
                    },
                    w,
                )
            }
            PartStep::Element => {
                let element = shape
                    .element()
                    .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?;
                let value = value.retyped(ty);
                let known = value
                    .known_members()
                    .map(|members| members.into_iter().cloned().collect());
                let over = |s: &mut Self, value: &Meant<'m, W>, w: &mut W| {
                    Ok((s.over_whole(value, w)?, None))
                };
                self.walked_members(value, (element, known), over, on, w)
            }
            PartStep::Key | PartStep::Value => {
                let by_value = matches!(step, PartStep::Value);
                let Shape::Map(key, held) = &*shape else {
                    return Err(Why::Fault(fair_value::CheckerFault::UnexpectedForm));
                };
                let pairs = known_pairs(&value)?;
                let known = pairs.map(|pairs| {
                    if by_value {
                        pairs.values().cloned().collect()
                    } else {
                        pairs.keys().cloned().collect()
                    }
                });
                let (key, of) = (*key, if by_value { *held } else { *key });
                let over = move |s: &mut Self, value: &Meant<'m, W>, w: &mut W| {
                    let map = s.value(value.clone(), w)?;
                    let (keys, sort) = s.map_keys(map.clone(), key, w)?;
                    Ok((w.over_collection(keys, &sort), by_value.then_some(map)))
                };
                self.walked_members(value, (of, known), over, on, w)
            }
            PartStep::Arm(arm) => {
                let Some(arms) = shape.arms() else {
                    return self.walked(value, *arm, rest, refine, at, w);
                };
                let Some(nth) = arms.iter().position(|one| one == arm) else {
                    return Ok(Vec::new());
                };
                let is = self.sum_is(value.clone(), ty, nth, w)?;
                self.asked_under(
                    is,
                    |s, w| {
                        let there = s.sum_part(value, ty, nth, w)?;
                        s.walked(there, *arm, rest, refine, at, w)
                    },
                    w,
                )
            }
            PartStep::Variant(variant) => {
                let is = self.is_variant(value.clone(), *variant, ty, w)?;
                self.asked_under(is, |s, w| s.walked(value, ty, rest, refine, at, w), w)
            }
        }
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
        (rest, refine, at): (&[PartStep], RefineId, NodeRef),
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        if let Some(members) = known {
            let of_ty = self.resolved(of);
            let mut parts = Vec::new();
            for member in members {
                let member = Meant::known(Interim::from(member), of_ty);
                parts.extend(self.walked(member, of, rest, refine, at, w)?);
            }
            return Ok(parts);
        }
        let (over, map) = over(self, &value, w)?;
        let truth = self.asked_of_each(over, (of, (rest, refine, at)), map.as_ref(), w);
        Ok(vec![(value, truth)])
    }

    /// That what the type `of` asks at the rest of its path holds of each
    /// member of `over`, or of the value the map `map` holds at it where
    /// one is given.
    fn asked_of_each(
        &mut self,
        over: W::Ranges,
        (of, (rest, refine, at)): (TyId, (&[PartStep], RefineId, NodeRef)),
        map: Option<&W::Value>,
        w: &mut W,
    ) -> W::Truth {
        let scope = self.plain_scope(at);
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            self.in_member_truth(&scope, &[], w, |s, w| {
                s.asked_of_member(members, (of, (rest, refine, at)), map.cloned(), w)
            })
        };
        w.every(over, 1, &mut each)
    }

    /// That what the type `of` asks at the rest of its path holds of the
    /// member `members` holds, or of the value `map` holds at it.
    fn asked_of_member(
        &mut self,
        members: &[W::Value],
        (of, (rest, refine, at)): (TyId, (&[PartStep], RefineId, NodeRef)),
        map: Option<W::Value>,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let member = members
            .first()
            .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?
            .clone();
        let asked = match map {
            Some(map) => self.map_get(map, member, of, w)?,
            None => member,
        };
        let asked = Meant::answer(asked, self.resolved(of), w)?;
        let parts = self.walked(asked, of, rest, refine, at, w)?;
        Ok(Self::all_asked(parts, w))
    }
}
