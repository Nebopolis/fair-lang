//! The reads shaped by a type, each stated once: a field of a value, a
//! part of an arm, whether a value is at an arm, a value made at an arm,
//! and these read of a sum's arms and of an optional. A known value is
//! read at an arm only where it is of the arm.

use std::collections::BTreeMap;

use fair_syntax::NodeRef;

use fair_names::symbols::{Callable, FieldId, Group as _, SymbolKind, VariantId};
use fair_terms::{Logic, ReadBy};
use fair_types::asks::{Again, Among, Ask, NoneOf, PartStep, RefineId, Said, Tested};
use fair_types::kind::TyId;
use fair_value::{EvalValue, Interim, NoValue, Value};

use super::fold::Fold;
use super::handles::{ArmAt, ArmOf, AskedOfText, GivenOf, PartAt, PartOf, Why};
use super::session::{Meaning, Meant, ReadAt, Session, Truthful};
use super::sorts::{FamilyFailed, FamilyOf, Shape};
use super::theory::{Theory, World};
use super::truths::{self, Reach};

/// Each part an ask reaches, with the truth that what is asked holds of it.
pub(super) type AskedParts<'m, W> = Vec<(Meant<'m, W>, <W as Theory<'m>>::Truth)>;

/// What is asked of each part a path reaches.
#[derive(Clone, Copy)]
enum AskedOf<'a> {
    /// This refinement.
    Refinement(RefineId),
    /// The thing at this place of those this refinement says.
    Alone(RefineId, usize),
    /// That it is one of these variants.
    Among(&'a [VariantId]),
    /// That it is of none of these arms, each before the one it is at.
    NoneOf(&'a [TyId]),
    /// That it is of this type.
    Type(TyId),
    /// That it is one of a few values that meet its type.
    Sample,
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
    /// Which arms before its own a part of it is of none of.
    NoneOf(NoneOf),
    /// A refinement of a part of it.
    Asks(Ask),
    /// That a part of it is of a type it stands inside a value of.
    Again(Again),
}

impl Says {
    /// The part of the value it says it of.
    fn path(&self) -> &[PartStep] {
        match self {
            Says::Among(among) => &among.path,
            Says::NoneOf(none_of) => &none_of.path,
            Says::Asks(ask) => &ask.path,
            Says::Again(again) => &again.path,
        }
    }

    /// The first step of its path, with what is said of the part that step
    /// reaches: none where it is said of the whole value.
    fn stepped(&self) -> Option<(PartStep, Says)> {
        let (step, rest) = self.path().split_first()?;
        let path = rest.to_vec();
        let rest = match self {
            Says::Among(among) => Says::Among(Among {
                variants: among.variants.clone(),
                path,
            }),
            Says::NoneOf(none_of) => Says::NoneOf(NoneOf {
                before: none_of.before.clone(),
                path,
            }),
            Says::Asks(ask) => Says::Asks(Ask {
                refine: ask.refine,
                path,
            }),
            Says::Again(again) => Says::Again(Again { ty: again.ty, path }),
        };
        Some((*step, rest))
    }

    /// Whether it is said of each member of a collection, so a domain may
    /// put it off.
    fn of_members(&self) -> bool {
        is_of_members(self.path())
    }

    /// Whether it says what form the value has, which each value of its type has however it came
    /// to be, and asks nothing of it.
    pub(super) const fn is_of_form(&self) -> bool {
        matches!(self, Says::Among(_) | Says::NoneOf(_))
    }

    /// What it is given as, of a value of its type.
    pub(super) fn given(&self) -> GivenOf {
        match self {
            Says::Among(_) | Says::NoneOf(_) | Says::Again(_) => GivenOf::Held(self.of_members()),
            Says::Asks(ask) => GivenOf::Asks(ask.refine, self.of_members()),
        }
    }

    /// What it is given as, of what a call of `of` at `at` gives: what is
    /// said of the whole value is the call's contract.
    pub(super) fn given_by(&self, of: ReadBy, at: NodeRef) -> GivenOf {
        if self.path().is_empty() {
            GivenOf::Contract(of, at)
        } else {
            self.given()
        }
    }
}

/// Whether `path` leads into the members of a collection, of each of which
/// the domain is given what is asked, and may put it off.
pub(super) fn is_of_members(path: &[PartStep]) -> bool {
    path.iter()
        .any(|step| matches!(step, PartStep::Element | PartStep::Key | PartStep::Value))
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

impl<'m, W: World<'m>> Session<'m, W> {
    /// The field `field` of `value`, of the type `holder`, to go on from or to
    /// carry over as it is, which reads nothing for the question.
    pub(super) fn carried_field(
        &mut self,
        value: Meant<'m, W>,
        field: FieldId,
        holder: TyId,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let case = self.case.take();
        let part = self.read_field(value, field, holder, w);
        self.case = case;
        part
    }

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
    pub(super) fn read_part(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        (arm, part): (ArmOf, PartOf),
        w: &mut W,
    ) -> Meaning<'m, W> {
        let ty = self.resolved(ty);
        let (at, part_ty) = self.part_at(ty, arm, part)?;
        let part_ty = self.resolved(part_ty);
        if let PartOf::Field(field) = part
            && let Some(case) = &self.case
        {
            case.read_field(field);
        }
        // A record built with a field that has no value, or holds a
        // template with a hole, still has the other fields.
        if let PartOf::Field(field) = part
            && let Some(known) = value.known_part()
            && let Some(read) = known.field(field)
        {
            return Ok(Meant::known(read?, part_ty));
        }
        // Unwrapping a known optional or tuple keeps any nested template with a hole intact.
        if let Some(whole) = value.whole() {
            match (arm, part, whole) {
                (ArmOf::Held, PartOf::Whole, held) if !matches!(held, Value::None) => {
                    return Ok(Meant::known(Interim::from(held.clone()), part_ty));
                }
                (ArmOf::Tuple(_), PartOf::TupleSlot(slot), Value::Tuple(items)) => {
                    if let Some(item) = items.get(slot) {
                        return Ok(Meant::known(Interim::from(item.clone()), part_ty));
                    }
                }
                _ => {}
            }
        }
        // A value made of parts not all known gives the part it was made of.
        if let Some(made) = value.made()
            && made.arm == arm
            && let Some(read) = made.parts.get(at.index())
        {
            return Ok(read.meant.clone().retyped(part_ty));
        }
        let found = self.known_arm(&value, ty, w)?;
        let known = move |[whole]: [&Value; 1]| -> Result<Value, NoValue> {
            let whole = whole.clone().leave()?;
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

    /// The arm of the data type `ty` that `value`, where the interpreter knows it, is at.
    fn known_arm(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        w: &mut W,
    ) -> Result<Option<ArmOf>, Why> {
        let shape = self.shape(ty)?;
        let (Shape::Data { of, arms, .. }, Some(whole)) = (&*shape, value.whole()) else {
            return Ok(None);
        };
        match (of, whole) {
            (FamilyOf::Optional, Value::None) => return Ok(Some(ArmOf::Absent)),
            (FamilyOf::Optional, _) => return Ok(Some(ArmOf::Held)),
            (FamilyOf::Record(rec), Value::Record(found)) if found.of() == *rec => {
                return Ok(Some(ArmOf::Record(*rec)));
            }
            (FamilyOf::Enum(_) | FamilyOf::Variant(_), Value::Variant(found)) => {
                return Ok(Some(ArmOf::Variant(found.of())));
            }
            (FamilyOf::Tuple(arity), Value::Tuple(items)) if items.len() == *arity => {
                return Ok(Some(ArmOf::Tuple(*arity)));
            }
            _ => {}
        }
        let whole = whole.clone().leave()?;
        Ok(self.arm_of(&whole, arms, w)?.map(|(found, _)| found))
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
        let ty = self.resolved(ty);
        let shape = self.shape(ty)?;
        let at = self.arm_at(ty, arm)?;
        let found = self.known_arm(&value, ty, w)?;
        let known = move |[whole]: [&Value; 1]| -> Result<bool, NoValue> {
            match &*shape {
                Shape::Data { .. } => match found {
                    Some(found) => Ok(found == arm),
                    None => Err(NoValue::Unread(ty)),
                },
                _ => at.holds(&whole.clone().leave()?),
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
    pub(super) fn made_at(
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

    /// Each part of `value`, of `ty`, at the path `ask` names, with the
    /// truth that `ask`'s refinement holds of it, read at `at`: all it says, or the
    /// one thing the session asks alone.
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
        let asked = match self.alone {
            Some(nth) => AskedOf::Alone(ask.refine, nth),
            None => AskedOf::Refinement(ask.refine),
        };
        self.walked(value, ty, (&ask.path, asked, at), w)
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
        let parts = self.walked(value, ty, (path, AskedOf::Refinement(refine), at), w)?;
        Ok(Self::all_asked(parts, w))
    }

    /// That each of `said` holds of `value`, of `ty`: what is said of the
    /// whole of it, and of each part a first step reaches, that the part is
    /// of its type where the rest is all its type says.
    fn said_by_part(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        at_variant: Option<VariantId>,
        said: &[Says],
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        let mut all = Vec::new();
        let mut steps: Vec<(PartStep, Vec<Says>)> = Vec::new();
        for says in said {
            let Some((step, rest)) = says.stepped() else {
                let asked = match says {
                    Says::Among(among) => AskedOf::Among(&among.variants),
                    Says::NoneOf(none_of) => AskedOf::NoneOf(&none_of.before),
                    Says::Asks(ask) => AskedOf::Refinement(ask.refine),
                    Says::Again(again) => AskedOf::Type(again.ty),
                };
                let parts = self.walked_in(value.clone(), ty, at_variant, (&[], asked, at), w)?;
                all.push(Self::all_asked(parts, w));
                continue;
            };
            match steps.iter_mut().find(|(one, _)| *one == step) {
                Some((_, rests)) => rests.push(rest),
                None => steps.push((step, vec![rest])),
            }
        }
        for (step, rests) in &steps {
            let on = (std::slice::from_ref(step), AskedOf::Each(rests), at);
            let parts = self.walked_in(value.clone(), ty, at_variant, on, w)?;
            all.push(Self::all_asked(parts, w));
        }
        Ok(truths::all(all, w))
    }

    /// Each thing `ty` says of a value of it, but for a refinement being
    /// read, whose reading would ask it again. Of a part that is of a type it
    /// stands inside a value of, it tells nothing: [`Session::says_all`] asks
    /// that of a known value, which has an end. A domain that tests a value for such a
    /// type is told of each part that is of one, and where the goal is asked with the
    /// rules it names, of each part of any type the design names.
    pub(super) fn says(&self, ty: TyId) -> Vec<Says> {
        let tested = self.tests_types(ty).then(|| {
            if self.is_by_named() {
                Tested::Named
            } else {
                Tested::Circular
            }
        });
        let told = self.within.said_of(ty, tested);
        let (
            Said {
                among,
                none_of,
                refines,
            },
            again,
        ) = &*told;
        let asks = (refines.iter()).filter(|ask| !self.refining.contains(&ask.refine));
        (among.iter().cloned().map(Says::Among))
            .chain(none_of.iter().cloned().map(Says::NoneOf))
            .chain(asks.cloned().map(Says::Asks))
            .chain(again.iter().cloned().map(Says::Again))
            .collect()
    }

    /// That a value is of `ty`, as the one thing said of it, where the goal is asked with
    /// the rules it names and `ty` is a type the design names that says something.
    pub(super) fn says_by_name(&self, ty: TyId) -> Option<Says> {
        let is_named = self.is_by_named()
            && self.tests_types(ty)
            && self.model.signed().is_tested(ty, Tested::Named);
        let path = Vec::new();
        is_named.then_some(Says::Again(Again { ty, path }))
    }

    /// What has to hold of a value for it to be of `ty`: that it is, where
    /// [`Self::says_by_name`] has it, and else each thing `ty` says.
    pub(super) fn says_at_once(&self, ty: TyId) -> Vec<Says> {
        (self.says_by_name(ty)).map_or_else(|| self.says(ty), |one| vec![one])
    }

    /// Whether what `ty` says is told of a part of a type that holds itself by a test.
    /// The sorts of a law's own type parameters are not those a test is of.
    pub(super) fn tests_types(&self, ty: TyId) -> bool {
        W::TESTS_TYPES && !(self.generic(ty) && self.sorts_by().is_some())
    }

    /// Whether `ty` says something of a value of it whole.
    pub(crate) fn asks_whole(&self, ty: TyId) -> bool {
        !self.says_whole(ty).is_empty()
    }

    /// Each thing `ty` says of a value of it whole, and not of a part alone.
    pub(super) fn says_whole(&self, ty: TyId) -> Vec<Says> {
        let mut says = self.says(ty);
        says.retain(|says| says.path().is_empty());
        says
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
        let parts = self.says_parts(value, ty, says, at, w)?;
        Ok(Self::all_asked(parts, w))
    }

    /// Each part of `value` that `says`, one thing `ty` says of a value of it, says
    /// something of, with the truth that it holds there.
    pub(super) fn says_parts(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        says: &Says,
        at: NodeRef,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        let asked = match says {
            Says::Among(among) => AskedOf::Among(&among.variants),
            Says::NoneOf(none_of) => AskedOf::NoneOf(&none_of.before),
            Says::Asks(ask) => AskedOf::Refinement(ask.refine),
            Says::Again(again) => AskedOf::Type(again.ty),
        };
        self.each_asked(value, ty, says, (asked, at), w)
    }

    /// What is given of `value` for `says`, one thing its type `ty` says of it:
    /// of a text, that it is one of a few where the domain takes it so.
    pub(super) fn given_of(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        says: &Says,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        match says {
            Says::Asks(ask) if self.asks_of_text(ask.refine) && w.samples_texts() => {
                let parts = self.each_asked(value, ty, says, (AskedOf::Sample, at), w)?;
                Ok(Self::all_asked(parts, w))
            }
            Says::Among(_) | Says::NoneOf(_) | Says::Asks(_) | Says::Again(_) => {
                self.says_of(value, ty, says, at, w)
            }
        }
    }

    /// Whether `refine` is what a type asks of a text, which its letters alone
    /// decide, and not what a call promises.
    fn asks_of_text(&mut self, refine: RefineId) -> bool {
        if let Some(known) = self.memo.of_text.get(&refine) {
            return *known;
        }
        let of_text = self.is_of_text(refine).unwrap_or(false);
        self.memo.of_text.insert(refine, of_text);
        of_text
    }

    fn is_of_text(&mut self, refine: RefineId) -> Option<bool> {
        let stated_by = self.model.signed().shapes().refine_owner(refine).kind();
        let condition = self.model.bodies().open(refine).ok()??;
        let shape = self.shape(condition.itself()?.ty()).ok()?;
        let laws = self.within.laws();
        // What it calls may give another answer at another moment.
        let is_fixed = |of: Callable| {
            let mut reached = self.model.callables_reached(of);
            !laws.reads_state(of) && !reached.any(|of| laws.observed(of))
        };
        let of_letters = (self.model.with_conditions([condition.root()]).into_iter()).all(|said| {
            let mut calls = said.calls();
            !said.reads_state() && calls.all(|call| call.callee.callable().is_some_and(is_fixed))
        });
        let is_types = matches!(stated_by, SymbolKind::Alias | SymbolKind::Field);
        Some(is_types && matches!(*shape, Shape::Text) && of_letters)
    }

    /// Each part of `value`, of `ty`, that `says` says something of, with the truth that
    /// `asked` holds of it.
    fn each_asked(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        says: &Says,
        (asked, at): (AskedOf<'_>, NodeRef),
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        let on = (says.path(), asked, at);
        if says.of_members() {
            w.nested_ask(|w| self.walked(value.clone(), ty, on, w))
        } else {
            self.walked(value.clone(), ty, on, w)
        }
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
        // A value of the type's own sort meets one condition, which such a
        // domain holds once for every value.
        let own = self.resolved(value.ty) == self.resolved(ty) && value.whole().is_none();
        if own && w.reads_by_law() {
            let sort = self.sort_of(ty, w)?;
            let value = self.value(value.clone(), w)?;
            let scope = self.plain_scope(at);
            let mut holds = |w: &mut W, one: &W::Value| self.is_of_type(&scope, one, ty, w);
            let typed = w.typed(&sort, value, &mut holds);
            return Meant::answer_truth(typed, self.truth_ty()?, w);
        }
        self.says_all(value, ty, at, w)
    }

    /// That each thing `ty` says of its values holds of `value`, one of its sort.
    pub(super) fn says_all(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        // A type with no sort has no values to be one of.
        self.sort_of(ty, w)?;
        let truth_ty = self.truth_ty()?;
        if w.reads_by_law() {
            let said = self.says(ty);
            let holds = self.said_by_part(value, ty, None, &said, at, w)?;
            return Meant::answer_truth(holds, truth_ty, w);
        }
        self.each_said(value, ty, |_| true, at, w)
    }

    /// That `value`, held as the values of `ty` are, is one: each thing the type says of them
    /// but which arm of a sum a part is at. That is the first it is of, however it is held.
    pub(super) fn meets_type(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        // A domain that reads by law holds all that a type says of its own values as one test.
        if w.reads_by_law() {
            return self.of_type(value, ty, at, w);
        }
        self.sort_of(ty, w)?;
        let asks = |says: &Says| !matches!(says, Says::NoneOf(_));
        self.each_said(value, ty, asks, at, w)
    }

    /// That each thing `ty` says of its values that `asks` takes holds of `value`.
    fn each_said(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        asks: impl Fn(&Says) -> bool,
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let mut said = self.says(ty);
        said.retain(asks);
        if value.whole().is_some() && !self.tests_types(ty) {
            let again = self.model.signed().again_of(ty);
            said.extend(again.into_iter().map(Says::Again));
        }
        let (form, asks): (Vec<Says>, Vec<Says>) = (said.into_iter()).partition(Says::is_of_form);
        let form = (form.iter())
            .map(|says| self.says_of(value, ty, says, at, w))
            .collect::<Result<Vec<_>, Why>>()
            .and_then(|each| Meant::answer_truth(truths::all(each, w), truth_ty, w));
        // A refinement is asked of a value of the variants the type holds.
        let asks = |s: &mut Self, w: &mut W| s.asked_in_turn(value, ty, &asks, at, w);
        self.joined(Logic::And, form, asks, truth_ty, w)
    }

    /// That each of `asks` that `ty` says holds of `value`, each asked of a value that
    /// meets those that its own condition rests on.
    fn asked_in_turn(
        &mut self,
        value: &Meant<'m, W>,
        ty: TyId,
        asks: &[Says],
        at: NodeRef,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let truth_ty = self.truth_ty()?;
        let in_turn = self.within.asks_in_turn(ty);
        let turn = |says: &Says| match says {
            Says::Asks(ask) => in_turn.iter().position(|one| one == ask),
            Says::Among(_) | Says::NoneOf(_) | Says::Again(_) => None,
        };
        let mut turns: Vec<(usize, &Says)> = asks.iter().enumerate().collect();
        turns.sort_by_cached_key(|(_, says)| turn(says).unwrap_or(in_turn.len()));
        let mut before: Option<W::Truth> = None;
        let mut each = Vec::with_capacity(asks.len());
        for (nth, says) in turns {
            let read = |s: &mut Self, w: &mut W| s.asking(|s| s.says_of(value, ty, says, at, w));
            let holds = match &before {
                Some(before) => self.reached_by(Reach::Opening(before.clone()), w, read)?,
                None => read(self, w)?,
            };
            let said = Meant::answer_truth(holds.clone(), truth_ty, w)?;
            if said.known_truth()? == Some(false) {
                return Ok(said);
            }
            before = Some(match before {
                Some(before) => truths::both(before, &holds, w),
                None => holds.clone(),
            });
            each.push((nth, holds));
        }
        each.sort_by_key(|(nth, _)| *nth);
        let each = each.into_iter().map(|(_, holds)| holds).collect();
        Meant::answer_truth(truths::all(each, w), truth_ty, w)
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

    /// Projects `part` (a value of an enum at `variant`, or an inline op result
    /// variant) to the concrete record type of the spread record that `refine`
    /// constrains, when `refine` is on a spread record. Returns `part` unchanged
    /// otherwise.
    fn spread_value_for(
        &mut self,
        refine: RefineId,
        part: &Meant<'m, W>,
        at_variant: Option<VariantId>,
        w: &mut W,
    ) -> Meaning<'m, W> {
        let signed = self.model.signed();
        let over = signed.shapes().refine_over(refine);
        let Some(target) = signed.types().ty(over).laid_out_by() else {
            return Ok(part.clone());
        };
        let part_ty = self.resolved(part.ty);
        let bare = signed.types().kind(signed.types().unrefined(part_ty));
        let is_arm = matches!(bare, fair_types::kind::TyForm::Arm(_));
        let variant = at_variant.or(match bare {
            fair_types::kind::TyForm::Arm(fair_types::kind::kinds::ArmOf(v)) => Some(*v),
            _ => None,
        });
        let Some(variant) = variant else {
            return Ok(part.clone());
        };
        let Some(target_ty) = signed.spread_record_ty(part_ty, Some(variant), target) else {
            return Ok(part.clone());
        };
        let mut fields = Vec::new();
        for field in self.fields_of(target_ty)? {
            let read = if is_arm {
                self.carried_field(part.clone(), field, part_ty, w)?
            } else {
                self.read_variant_field(part.clone(), part_ty, (variant, field), w)?
            };
            fields.push((field, read));
        }
        self.record_made(target_ty, fields, w)
    }

    /// That what is `asked` holds of `part`, of `ty`.
    fn asked_here(
        &mut self,
        part: &Meant<'m, W>,
        ty: TyId,
        at_variant: Option<VariantId>,
        asked: AskedOf<'_>,
        at: NodeRef,
        w: &mut W,
    ) -> Truthful<'m, W> {
        match asked {
            AskedOf::Refinement(refine) => {
                if part.known_part().is_none() && self.asks_of_text(refine) {
                    let text = self.value(part.clone(), w)?;
                    if let Some(written) = w.written_text(&text) {
                        let known = Meant::known(Interim::from(EvalValue::Text(written)), ty);
                        return self.refinement(refine, known, w);
                    }
                    if let Some(meets) = w.text_meets(AskedOfText(refine), &text) {
                        return Ok(meets);
                    }
                }
                let subject = self.spread_value_for(refine, part, at_variant, w)?;
                self.refinement(refine, subject, w)
            }
            AskedOf::Alone(refine, nth) => {
                let subject = self.spread_value_for(refine, part, at_variant, w)?;
                self.in_refinement(refine, subject, |s, says| s.said_alone(says, (nth, 0), w))?
            }
            AskedOf::Among(variants) => self.among(part, variants, ty, w),
            // Which arm a known value is at is found so, and not held to it again.
            AskedOf::NoneOf(_) if part.whole().is_some() => Ok(w.truth_of(true)),
            AskedOf::NoneOf(before) => self.is_of_none(part, before, at, w)?.into_truth(w),
            AskedOf::Type(of) if part.is_opaque() && self.tests_types(of) => {
                let value = self.value(part.clone(), w)?;
                let test = self.type_test(value, self.resolved(of), at, w)?;
                Ok(w.as_truth(test))
            }
            AskedOf::Type(of) => self.of_type(part, of, at, w)?.into_truth(w),
            AskedOf::Sample => {
                let samples = self.within.samples(self.resolved(ty));
                let mut any = Vec::with_capacity(samples.len());
                for one in samples.iter() {
                    let one = Meant::known(Interim::from(one.clone()), ty);
                    any.push(self.equal(part.clone(), one, at, w)?);
                }
                Ok(truths::any(any, w))
            }
            AskedOf::Each(said) if at_variant.is_none() && self.says(ty) == said => {
                self.of_type(part, ty, at, w)?.into_truth(w)
            }
            AskedOf::Each(said) => self.said_by_part(part, ty, at_variant, said, at, w),
        }
    }

    /// The parts of `value`, of `ty`, at `path`, with the truth that what is
    /// `asked` holds of each. A step whose test the interpreter knows
    /// false gives no part.
    fn walked(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        on: OnPath<'_>,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        self.walked_in(value, ty, None, on, w)
    }

    fn walked_in(
        &mut self,
        value: Meant<'m, W>,
        ty: TyId,
        at_variant: Option<VariantId>,
        (path, asked, at): OnPath<'_>,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        if w.is_spent() {
            return Err(Why::Spent(at));
        }
        let Some((step, rest)) = path.split_first() else {
            let part = self.read_at(value, ty)?;
            let truth = self.asked_here(&part, ty, at_variant, asked, at, w)?;
            return Ok(vec![(part, truth)]);
        };
        let ty = self.resolved(ty);
        let shape = self.shape(ty)?;
        let on = (rest, asked, at);
        match step {
            PartStep::Field(field) => {
                let value = self.read_at(value, ty)?;
                let part = match at_variant {
                    Some(variant) => self.read_variant_field(value, ty, (variant, *field), w)?,
                    None => self.carried_field(value, *field, ty, w)?,
                };
                let field_ty = part.ty;
                self.walked_in(part, field_ty, None, on, w)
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
                self.walked_in(part, elem_ty, None, on, w)
            }
            PartStep::Present => {
                let Some(of) = shape.held() else {
                    return self.walked_in(value, ty, None, on, w);
                };
                let present = self.optional_is(value.clone(), ty, w)?;
                self.asked_under(
                    present,
                    |s, w| {
                        let held = s.optional_part(value, ty, w)?;
                        s.walked_in(held, of, None, on, w)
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
                self.walked_map(value, &shape, by_value, on, w)
            }
            PartStep::Arm(arm) => {
                let Some(arms) = shape.arms() else {
                    return self.walked_in(value, *arm, None, on, w);
                };
                let Some(nth) = arms.iter().position(|one| one == arm) else {
                    return Ok(Vec::new());
                };
                let is = self.sum_is(value.clone(), ty, nth, w)?;
                self.asked_under(
                    is,
                    |s, w| {
                        let there = s.sum_part(value, ty, nth, w)?;
                        s.walked_in(there, *arm, None, on, w)
                    },
                    w,
                )
            }
            PartStep::Variant(variant) => {
                let is = self.is_variant(value.clone(), *variant, ty, w)?;
                self.asked_under(is, |s, w| s.walked_in(value, ty, Some(*variant), on, w), w)
            }
        }
    }

    fn walked_map(
        &mut self,
        value: Meant<'m, W>,
        shape: &Shape,
        by_value: bool,
        on: OnPath<'_>,
        w: &mut W,
    ) -> Result<AskedParts<'m, W>, Why> {
        let Shape::Map(key, held) = shape else {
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
        if let Some(members) = known {
            let of_ty = self.resolved(of);
            let mut parts = Vec::new();
            for member in members {
                let member = Meant::known(Interim::from(member), of_ty);
                parts.extend(self.walked(member, of, on, w)?);
            }
            return Ok(parts);
        }
        let (over, map) = over(self, &value, w)?;
        let truth = self.asked_of_each(over, (of, on), map.as_ref(), w);
        Ok(vec![(value, truth)])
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
        let (_, _, at) = on;
        let scope = self.plain_scope(at);
        let mut each = |w: &mut W, members: &[W::Value]| -> W::Truth {
            self.in_member_truth(&scope, &[], w, |s, w| {
                s.asked_of_member(members, (of, on), map.cloned(), w)
            })
        };
        w.every(over, 1, &mut each)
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
        let member = members
            .first()
            .ok_or(Why::Fault(fair_value::CheckerFault::UnexpectedForm))?
            .clone();
        let asked = match map {
            Some(map) => self.map_get(map, member, of, w)?,
            None => member,
        };
        let asked = Meant::answer(asked, self.resolved(of), w)?;
        let parts = self.walked(asked, of, on, w)?;
        Ok(Self::all_asked(parts, w))
    }
}
