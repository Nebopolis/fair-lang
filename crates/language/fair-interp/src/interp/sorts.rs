//! The type fold: each type the interpreter reads as one shape, and each shape as one
//! sort of the domain, asked once per type and once per data family. A
//! known value is written to the domain here, by the shape of its type.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::rc::Rc;

use fair_base::Parts as _;
use fair_names::symbols::{EnumId, FieldId, Generic, RecordId, TypeParamId, VariantId};
use fair_sema::model::Modelled;
use fair_types::kind::{Base, RefValue, TyForm, TyId, kinds};
use fair_value::{EvalValue, NoValue};

use super::handles::{
    ArmAt, ArmOf, DataShape, DeclaredData, Enumerated, OpaqueOf, OpaqueSort, PartAt, PartOf, Token,
    Why,
};
use super::session::{Opening, Opens, Session, TypeIs, TypesAre};
use super::theory::World;

/// What names a type's sort in the session: the type, and what sorts its
/// type parameters stand for where it reads one.
pub(super) type SortKey = (TyId, Option<SortsBy>);

/// The arm a known value is at, with each part's value and type.
pub(super) type ArmParts = (ArmOf, Vec<(EvalValue, TyId)>);

/// A declaration of data, or a structure of data the language gives.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum FamilyOf {
    /// A record.
    Record(RecordId),
    /// An enum some variant of which carries fields.
    Enum(EnumId),
    /// An op's own variant.
    Variant(VariantId),
    /// An optional.
    Optional,
    /// The sums of this many arms.
    Sum(usize),
    /// The tuples of this many elements.
    Tuple(usize),
}

/// What sorts a frame binds its type parameters to: a family's own, or a
/// law's, by the order it was opened in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum SortsBy {
    /// A data family's, at its own parameters.
    Family(FamilyOf),
    /// The nth law's.
    Law(u32),
}

/// One arm of a data shape, with each part and its type.
pub(super) type LaidArm = (ArmOf, Vec<(PartOf, TyId)>);

/// How the interpreter reads a value of one type.
#[derive(Clone, Debug)]
pub(super) enum Shape {
    /// A truth.
    Truth,
    /// A whole number.
    Int,
    /// An exact ratio: a ratio, a time, a duration, a quantity.
    Ratio,
    /// A text: a text, a path, a template.
    Text,
    /// A list of the element type.
    List(TyId),
    /// A set of the element type.
    Set(TyId),
    /// A map from the key type to the held type.
    Map(TyId, TyId),
    /// The variants of an enum none of which carries fields.
    Finite(EnumId),
    /// Data: a family at the types of its parameters, where given, with
    /// each arm and the type of each of its parts there.
    Data {
        of: FamilyOf,
        args: Option<Vec<TyId>>,
        arms: Vec<LaidArm>,
    },
    /// Values known only by identity.
    Opaque(OpaqueOf),
}

impl Shape {
    /// The arm `of` with its parts, where a data shape has it.
    pub(super) fn arm(&self, of: ArmOf) -> Option<(usize, &LaidArm)> {
        let Shape::Data { arms, .. } = self else {
            return None;
        };
        arms.iter().enumerate().find(|(_, (one, _))| *one == of)
    }

    /// The one arm of a record or an op's own variant.
    pub(super) fn fields(&self) -> Option<&[(PartOf, TyId)]> {
        match self {
            Shape::Data {
                of: FamilyOf::Record(_) | FamilyOf::Variant(_),
                arms,
                ..
            } => arms.first().map(|(_, parts)| parts.as_slice()),
            _ => None,
        }
    }

    /// The type an optional holds, where it is one.
    pub(super) fn held(&self) -> Option<TyId> {
        match self {
            Shape::Data {
                of: FamilyOf::Optional,
                args: Some(args),
                ..
            } => args.first().copied(),
            _ => None,
        }
    }

    /// The arms of a sum, in order, where it is one.
    pub(super) fn arms(&self) -> Option<&[TyId]> {
        match self {
            Shape::Data {
                of: FamilyOf::Sum(_),
                args: Some(args),
                ..
            } => Some(args),
            _ => None,
        }
    }

    /// The element types of a tuple, in order, where it is one.
    pub(super) fn tuple_elems(&self) -> Option<&[TyId]> {
        match self {
            Shape::Data {
                of: FamilyOf::Tuple(_),
                args: Some(args),
                ..
            } => Some(args),
            _ => None,
        }
    }

    /// The element type of a list or a set.
    pub(super) const fn element(&self) -> Option<TyId> {
        match self {
            Shape::List(of) | Shape::Set(of) => Some(*of),
            _ => None,
        }
    }
}

/// A family's variants and their parts at its own parameters.
struct Layout {
    generic: Option<Generic>,
    params: usize,
    arms: Vec<(ArmOf, Vec<LaidPart>)>,
}

/// What reads a part of a family's arm: a record's field, a field a variant
/// carries at the type it holds it at, or the value of the family's
/// parameter at this place.
#[derive(Clone, Copy)]
enum LaidPart {
    Field(FieldId),
    Carried(FieldId, TyId),
    Param(usize),
    Slot(usize),
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// How a value of `ty` is read, `ty` read in the frames on top.
    pub(super) fn shape(&mut self, ty: TyId) -> Result<Rc<Shape>, Why> {
        let ty = self.resolved(ty);
        if let Some(found) = self.memo.shapes.get(&ty) {
            return Ok(Rc::clone(found));
        }
        let shape = Rc::new(self.shape_of(ty)?);
        self.memo.shapes.insert(ty, Rc::clone(&shape));
        Ok(shape)
    }

    /// How a value of `ty`, a type no frame's type parameter stands in, is
    /// read: the one reading of a type's form.
    fn shape_of(&self, ty: TyId) -> Result<Shape, Why> {
        let model = self.model;
        let types = model.signed().types();
        Ok(match types.kind(ty) {
            TyForm::Base(kinds::BaseOf(base)) => match base {
                Base::Bool => Shape::Truth,
                Base::Num(num) if num.whole() => Shape::Int,
                Base::Num(_) => Shape::Ratio,
                Base::Chars(_) => Shape::Text,
            },
            TyForm::Quantity(_) => Shape::Ratio,
            TyForm::Refined(form) => return self.shape_of(form.of),
            TyForm::Record(form) => {
                self.data(FamilyOf::Record(form.of), Some(&form.args), Some(ty))?
            }
            TyForm::Enum(form) => self.enumerated(form.of, Some(&form.args), Some(ty))?,
            TyForm::Arm(kinds::ArmOf(variant)) => {
                let variant = *variant;
                match model.signed().names().symbols().enum_of(variant) {
                    Some(of) => self.enumerated(of, None, None)?,
                    None => self.data(FamilyOf::Variant(variant), Some(&[]), None)?,
                }
            }
            TyForm::Optional(form) => self.data(FamilyOf::Optional, Some(&[form.0]), None)?,
            TyForm::None(_) => Shape::Opaque(OpaqueOf::None),
            TyForm::Listed(form) => {
                if form.kind.is_set() {
                    Shape::Set(form.of)
                } else {
                    Shape::List(form.of)
                }
            }
            TyForm::Map(form) => Shape::Map(form.key, form.value),
            TyForm::Sum(kinds::Sum(arms)) => {
                self.data(FamilyOf::Sum(arms.len()), Some(arms), None)?
            }
            TyForm::Tuple(kinds::Tuple(elems)) => {
                self.data(FamilyOf::Tuple(elems.len()), Some(elems), None)?
            }
            TyForm::Param(kinds::Param(param)) => Shape::Opaque(OpaqueOf::Param(*param)),
            // A path and a template are text, char for char, and any other reference's value is opaque.
            TyForm::Ref(form) => match form.value() {
                RefValue::Text => Shape::Text,
                RefValue::Node
                | RefValue::Member
                | RefValue::Type
                | RefValue::Check
                | RefValue::Unread => Shape::Opaque(OpaqueOf::Ref),
            },
            TyForm::Opaque(kinds::OpaqueTy(alias)) => Shape::Opaque(OpaqueOf::Alias(*alias)),
            TyForm::Met(_) => Shape::Opaque(OpaqueOf::Interface),
            TyForm::Var(form) => match form.0 {},
            TyForm::Error(kinds::Error(why)) => return Err(Why::Error(why.clone())),
        })
    }

    /// The enum `of` at `args`, as the type `holder` where it is one: a
    /// finite shape where no variant carries fields, data where some does.
    fn enumerated(
        &self,
        of: EnumId,
        args: Option<&[TyId]>,
        holder: Option<TyId>,
    ) -> Result<Shape, Why> {
        let symbols = self.model.signed().names().symbols();
        if symbols.variants(of).is_empty() {
            return Ok(Shape::Opaque(OpaqueOf::Empty(of)));
        }
        if !self
            .model
            .signed()
            .names()
            .layouts()
            .carries_any(symbols, of)
        {
            return Ok(Shape::Finite(of));
        }
        self.data(FamilyOf::Enum(of), args, holder)
    }

    /// The variants of the family `of` and their parts at its own parameters.
    fn layout(&self, of: FamilyOf) -> Result<Layout, Why> {
        let model = self.model;
        let payload = |variant: VariantId| -> Result<Vec<LaidPart>, Why> {
            let fields = model.signed().sigs().payload(variant);
            let fields = fields.map_err(|why| Why::Error(why.clone()))?;
            Ok(fields
                .into_iter()
                .map(|(field, ty)| LaidPart::Carried(field, ty))
                .collect())
        };
        Ok(match of {
            FamilyOf::Record(record) => {
                let fields = match model.signed().names().layouts().fields_of(record) {
                    Some(Ok(fields)) => fields,
                    Some(Err(why)) => return Err(Why::Error(why.clone())),
                    None => return Err(Why::Fault(fair_value::CheckerFault::FiniteDomain)),
                };
                let generic = Generic::Record(record);
                Layout {
                    generic: Some(generic),
                    params: model
                        .signed()
                        .names()
                        .symbols()
                        .under::<TypeParamId>(generic)
                        .len(),
                    arms: vec![(ArmOf::Record(record), fields.map(LaidPart::Field).collect())],
                }
            }
            FamilyOf::Variant(variant) => Layout {
                generic: None,
                params: 0,
                arms: vec![(ArmOf::Variant(variant), payload(variant)?)],
            },
            // An optional holds none as its first arm and a value as its second.
            FamilyOf::Optional => Layout {
                generic: None,
                params: 1,
                arms: vec![
                    (ArmOf::Absent, Vec::new()),
                    (ArmOf::Held, vec![LaidPart::Param(0)]),
                ],
            },
            // A sum's value at its nth arm is of its nth arm.
            FamilyOf::Sum(count) => Layout {
                generic: None,
                params: count,
                arms: (0..count)
                    .map(|nth| (ArmOf::Arm(nth, None), vec![LaidPart::Param(nth)]))
                    .collect(),
            },
            // A tuple of `arity` elements holds each element at its slot.
            FamilyOf::Tuple(arity) => Layout {
                generic: None,
                params: arity,
                arms: vec![(
                    ArmOf::Tuple(arity),
                    (0..arity).map(LaidPart::Slot).collect(),
                )],
            },
            FamilyOf::Enum(of) => {
                let symbols = model.signed().names().symbols();
                let mut arms = Vec::new();
                for variant in symbols.variants(of) {
                    arms.push((ArmOf::Variant(*variant), payload(*variant)?));
                }
                let generic = Generic::Enum(of);
                Layout {
                    generic: Some(generic),
                    params: symbols.under::<TypeParamId>(generic).len(),
                    arms,
                }
            }
        })
    }

    /// The family `of` at the type arguments `args`, the type `holder`
    /// where it is one: each part's type is the argument of its parameter,
    /// or the type a field of `holder` is read at, else the type its
    /// field's line states with the arguments in place of its declaration's
    /// parameters.
    fn data(
        &self,
        of: FamilyOf,
        args: Option<&[TyId]>,
        holder: Option<TyId>,
    ) -> Result<Shape, Why> {
        let model = self.model;
        let layout = self.layout(of)?;
        let params = layout.generic.map_or(&[][..], |generic| {
            model
                .signed()
                .names()
                .symbols()
                .under::<TypeParamId>(generic)
        });
        let mut arms = Vec::with_capacity(layout.arms.len());
        for (arm, parts) in layout.arms {
            let mut each = Vec::with_capacity(parts.len());
            for part in parts {
                each.push(match part {
                    LaidPart::Param(nth) => {
                        let given = args.and_then(|args| args.get(nth)).copied();
                        let ty = given.ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
                        (PartOf::Whole, ty)
                    }
                    LaidPart::Slot(nth) => {
                        let given = args.and_then(|args| args.get(nth)).copied();
                        let ty = given.ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
                        (PartOf::TupleSlot(nth), ty)
                    }
                    LaidPart::Field(field) => (
                        PartOf::Field(field),
                        field_at(self, field, params, args, holder)?,
                    ),
                    LaidPart::Carried(field, ty) => {
                        (PartOf::Field(field), at_args(self, ty, params, args))
                    }
                });
            }
            // A sum's arm is read as its own type.
            let arm = match arm {
                ArmOf::Arm(nth, _) => ArmOf::Arm(nth, args.and_then(|args| args.get(nth)).copied()),
                other => other,
            };
            arms.push((arm, each));
        }
        Ok(Shape::Data {
            of,
            args: args.map(<[TyId]>::to_vec),
            arms,
        })
    }

    /// The type a value of `holder` holds its field `field` at, where its
    /// shape lays the field out at one type in every arm that carries it.
    pub(super) fn laid_part_ty(&mut self, holder: TyId, field: FieldId) -> Option<TyId> {
        let shape = self.shape(holder).ok()?;
        let Shape::Data { arms, .. } = &*shape else {
            return None;
        };
        let parts = arms.iter().flat_map(|(_, parts)| parts.iter());
        let mut tys = parts
            .filter(|(one, _)| *one == PartOf::Field(field))
            .map(|(_, ty)| *ty);
        let first = tys.next()?;
        tys.all(|ty| ty == first).then_some(first)
    }

    /// The arm `of` of a value of `ty`, as a domain is handed it.
    pub(super) fn arm_at(&mut self, ty: TyId, of: ArmOf) -> Result<ArmAt<'m>, Why> {
        let shape = self.shape(ty)?;
        if let Shape::Finite(of_enum) = &*shape {
            let ArmOf::Variant(variant) = of else {
                return Err(Why::Fault(fair_value::CheckerFault::FiniteDomain));
            };
            let each = self.model.signed().names().symbols().variants(*of_enum);
            let index = each.iter().position(|one| *one == variant);
            let index = index.and_then(|at| u32::try_from(at).ok());
            let index = index.ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
            return Ok(ArmAt::new(index, of, self.model));
        }
        let (index, (arm, _)) = shape
            .arm(of)
            .ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
        let index =
            u32::try_from(index).map_err(|_| Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
        Ok(ArmAt::new(index, *arm, self.model))
    }

    /// The part `part` of the arm `arm` of a value of `ty`, with its type.
    pub(super) fn part_at(
        &mut self,
        ty: TyId,
        arm: ArmOf,
        part: PartOf,
    ) -> Result<(PartAt<'m>, TyId), Why> {
        let shape = self.shape(ty)?;
        let (_, (_, parts)) = shape
            .arm(arm)
            .ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
        let found = parts.iter().enumerate().find(|(_, (one, _))| *one == part);
        let (index, (_, part_ty)) =
            found.ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
        let part_ty = *part_ty;
        let arm = self.arm_at(ty, arm)?;
        Ok((PartAt::new(index, part, arm), part_ty))
    }
}

/// Why making or defining a data family failed: an interpreter reason, or
/// the domain's refusal carried as a failed sort.
pub(super) enum FamilyFailed<'m, W: World<'m>> {
    Why(Why),
    Refused(W::Sort),
}

impl<'m, W: World<'m>> Clone for FamilyFailed<'m, W> {
    fn clone(&self) -> Self {
        match self {
            FamilyFailed::Why(why) => FamilyFailed::Why(why.clone()),
            FamilyFailed::Refused(sort) => FamilyFailed::Refused(sort.clone()),
        }
    }
}

impl<'m, W: World<'m>> From<Why> for FamilyFailed<'m, W> {
    fn from(why: Why) -> Self {
        FamilyFailed::Why(why)
    }
}

impl<'m, W: World<'m>> Session<'m, W> {
    /// The sort of the values of `ty`. A data sort is kept before its parts
    /// are folded, so a part that reads its own type finds it.
    pub(super) fn sort_of(&mut self, ty: TyId, w: &mut W) -> Result<W::Sort, Why> {
        let ty = self.resolved(ty);
        let shape = self.shape(ty)?;
        // A type parameter a law's body or a family binds to a sort is that sort.
        if let Shape::Opaque(OpaqueOf::Param(param)) = *shape
            && let Some(TypeIs::Sort(sort)) = self.type_is(param)
        {
            return Ok(sort);
        }
        // A type that reads no type parameter has one sort in every frame.
        let by = if self.model.signed().types().ty(ty).reads_param() {
            self.sorts_by()
        } else {
            None
        };
        let key = (ty, by);
        if let Some(found) = self.memo.sorts.get(&key) {
            return found.clone();
        }
        let sort = self.fold(&shape, key, w);
        self.memo.sorts.insert(key, sort.clone());
        sort
    }

    /// The sorts the frames on top bind their type parameters to.
    pub(super) fn sorts_by(&self) -> Option<SortsBy> {
        self.env.heads().find_map(|head| head.sorts_by)
    }

    /// The sort of the type `key` names, where a fold of a part of it met
    /// the type again and made it.
    fn made(&self, key: SortKey) -> Option<W::Sort> {
        self.memo
            .sorts
            .get(&key)
            .and_then(|found| found.as_ref().ok())
            .cloned()
    }

    /// The sort of a value of the shape `shape`, the shape of the type
    /// `key` names. Each sort is asked of the domain once its components'
    /// are folded, unless folding them made it.
    fn fold(&mut self, shape: &Shape, key: SortKey, w: &mut W) -> Result<W::Sort, Why> {
        Ok(match shape {
            Shape::Truth => w.truth_sort(),
            Shape::Int => w.int_sort(),
            Shape::Ratio => w.ratio_sort(),
            Shape::Text => w.text_sort(),
            Shape::List(of) => {
                let of = self.sort_of(*of, w)?;
                match self.made(key) {
                    Some(made) => made,
                    None => w.list_sort(&of),
                }
            }
            Shape::Set(of) => {
                let of = self.sort_of(*of, w)?;
                match self.made(key) {
                    Some(made) => made,
                    None => w.set_sort(&of),
                }
            }
            Shape::Map(key_ty, held) => {
                let key_sort = self.sort_of(*key_ty, w)?;
                let held = self.sort_of(*held, w)?;
                match self.made(key) {
                    Some(made) => made,
                    None => w.map_sort(&key_sort, &held),
                }
            }
            Shape::Finite(of) => {
                if let Some((_, sort)) = self.memo.finite.iter().find(|(one, _)| one == of) {
                    return Ok(sort.clone());
                }
                let count = self.model.signed().names().symbols().variants(*of).len();
                let count = u32::try_from(count).ok().and_then(NonZeroU32::new);
                let count = count.ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain))?;
                let sort = w.finite_sort(Enumerated::new(count, *of, self.model));
                self.memo.finite.push((*of, sort.clone()));
                sort
            }
            Shape::Data { of, args, arms } => {
                let is_alone = self.folds(key.0)?;
                let family = if is_alone {
                    self.family_alone(key, arms, w)
                } else {
                    self.family(*of, w)
                };
                let family = match family {
                    Ok(family) => family,
                    Err(FamilyFailed::Refused(sort)) => return Ok(sort),
                    Err(FamilyFailed::Why(why)) => return Err(why),
                };
                let mut given = Vec::new();
                for arg in args.iter().flatten().filter(|_| !is_alone) {
                    given.push(self.sort_of(*arg, w)?);
                }
                if let Some(made) = self.made(key) {
                    return Ok(made);
                }
                return self.data_sort(&family, &given, arms, Some(key), w);
            }
            Shape::Opaque(of) => self.opaque_sort(*of, w),
        })
    }

    /// The sort of `family` at `args`, kept as the sort of the type `key`
    /// names where there is one, then laid out with the parts `arms`
    /// gives. A part whose sort fails is laid out at the failed sort, and
    /// the sort fails with the first such part's reason.
    pub(super) fn data_sort(
        &mut self,
        family: &W::Family,
        args: &[W::Sort],
        arms: &[LaidArm],
        key: Option<SortKey>,
        w: &mut W,
    ) -> Result<W::Sort, Why> {
        let (sort, unlaid) = w.data_sort(family, args);
        if let Some(key) = key {
            self.memo.sorts.insert(key, Ok(sort.clone()));
        }
        let (parts, failed) = self.laid_out(arms, w);
        w.lay_out(unlaid, parts);
        failed.map_or(Ok(sort), Err)
    }

    /// The sort of each part of `arms`, a failed one where it has none, with the
    /// first such part's reason.
    fn laid_out(&mut self, arms: &[LaidArm], w: &mut W) -> (DataShape<'m, W::Sort>, Option<Why>) {
        let mut first = None;
        let mut laid = Vec::with_capacity(arms.len());
        for (index, (arm, parts)) in (0..).zip(arms) {
            let arm = ArmAt::new(index, *arm, self.model);
            let mut each = Vec::with_capacity(parts.len());
            for (place, (part, ty)) in parts.iter().enumerate() {
                let part_sort = match self.sort_of(*ty, w) {
                    Ok(part_sort) => part_sort,
                    Err(why) => {
                        let failed = w.failed_sort(self.unmeant(why.clone()));
                        first.get_or_insert(why);
                        failed
                    }
                };
                each.push((PartAt::new(place, *part, arm), part_sort));
            }
            laid.push((arm, each));
        }
        (DataShape::new(laid), first)
    }

    /// Whether the record or enum `ty`, or one that a part of it holds at its arguments, has a
    /// part of another form there than its line states: `v: T?` is no optional of an optional
    /// where `T` is one. Its family at the sorts of its arguments has that part as stated, so
    /// its values are of no sort of the family.
    pub(super) fn folds(&mut self, ty: TyId) -> Result<bool, Why> {
        let ty = self.resolved(ty);
        if let Some(known) = self.memo.folds.get(&ty) {
            return Ok(*known);
        }
        let mut reached = vec![ty];
        let mut nth = 0;
        let mut folds = false;
        while let Some(one) = reached.get(nth).copied()
            && !folds
        {
            nth += 1;
            folds = self.has_folded_part(one, &mut reached)?;
        }
        self.memo.folds.insert(ty, folds);
        Ok(folds)
    }

    /// Whether a part that the line of the record or enum `ty` states is of another form at
    /// the arguments of `ty`. Each record and enum in its parts that is at those arguments is
    /// added to `reached`.
    fn has_folded_part(&self, ty: TyId, reached: &mut Vec<TyId>) -> Result<bool, Why> {
        let signed = self.model.signed();
        let (of, generic, args) = match signed.types().kind(signed.types().unrefined(ty)) {
            TyForm::Record(form) => (
                FamilyOf::Record(form.of),
                Generic::Record(form.of),
                &form.args,
            ),
            TyForm::Enum(form) => (FamilyOf::Enum(form.of), Generic::Enum(form.of), &form.args),
            _ => return Ok(false),
        };
        // One that grows has no sort at all.
        if args.is_empty() || signed.grows(generic) {
            return Ok(false);
        }
        let params = signed.names().symbols().under::<TypeParamId>(generic);
        for part in self
            .layout(of)?
            .arms
            .into_iter()
            .flat_map(|(_, parts)| parts)
        {
            let stated = match part {
                LaidPart::Field(field) => signed.sigs().of(field).ok().copied(),
                LaidPart::Carried(_, stated) => Some(stated),
                LaidPart::Param(_) | LaidPart::Slot(_) => None,
            };
            if stated.is_some_and(|stated| self.is_folded(stated, (params, args), reached)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the type `stated` with the arguments in place of their parameters is of another
    /// form than it is, or has a part that is none of `stated` in its place.
    fn is_folded(
        &self,
        stated: TyId,
        (params, args): (&[TypeParamId], &[TyId]),
        reached: &mut Vec<TyId>,
    ) -> bool {
        let types = self.model.signed().types();
        let stated = types.unrefined(stated);
        let form = types.kind(stated);
        if matches!(form, TyForm::Param(_)) || !types.ty(stated).reads_param() {
            return false;
        }
        let filled = |ty| types.unrefined(types.filled(ty, params, args));
        let is = filled(stated);
        if matches!(form, TyForm::Record(_) | TyForm::Enum(_)) && !reached.contains(&is) {
            reached.push(is);
        }
        let (parts, parts_is) = (form.all_parts(), types.kind(is).all_parts());
        std::mem::discriminant(form) != std::mem::discriminant(types.kind(is))
            || parts.len() != parts_is.len()
            || (parts.into_iter().zip(parts_is)).any(|(part, part_is)| {
                filled(part) != types.unrefined(part_is)
                    || self.is_folded(part, (params, args), reached)
            })
    }

    /// The opaque sort of `of`, made once.
    pub(super) fn opaque_sort(&mut self, of: OpaqueOf, w: &mut W) -> W::Sort {
        if let Some((_, sort)) = self.memo.opaque.iter().find(|(one, _)| one.same_sort(&of)) {
            return sort.clone();
        }
        let sort = w.opaque_sort(OpaqueSort::new(of, self.model));
        self.memo.opaque.push((of, sort.clone()));
        sort
    }

    /// The data family `of`, made once and defined once: each part's sort
    /// at the family's own parameters, read with the family's type
    /// parameters standing for its own parameters' sorts. The family is
    /// kept before its parts are read, so a part that reads it finds it.
    /// A family with a part of no sort fails with that part's reason on
    /// every ask, the first and each later one.
    pub(super) fn family(
        &mut self,
        of: FamilyOf,
        w: &mut W,
    ) -> Result<W::Family, FamilyFailed<'m, W>> {
        if let Some((_, known)) = self.memo.families.iter().find(|(one, _)| *one == of) {
            return known.clone();
        }
        let made = self.declare(of, w);
        if let Err(why) = &made {
            match self.memo.families.iter_mut().find(|(one, _)| *one == of) {
                Some((_, known)) => *known = Err(why.clone()),
                None => self.memo.families.push((of, Err(why.clone()))),
            }
        }
        made
    }

    /// The data family of the values of the type `key` names alone, with the parts `arms`,
    /// made once for each such type of one sort. It is kept before its parts are read, as
    /// [`Self::family`] keeps one.
    fn family_alone(
        &mut self,
        (ty, by): SortKey,
        arms: &[LaidArm],
        w: &mut W,
    ) -> Result<W::Family, FamilyFailed<'m, W>> {
        for nth in 0..self.memo.alone.len() {
            let Some(((one, one_by), known)) = self.memo.alone.get(nth).cloned() else {
                break;
            };
            if one_by == by && self.one_sort(one, ty)? {
                return known;
            }
        }
        let each = (0..).zip(arms).map(|(index, (arm, parts))| {
            let arm = ArmAt::new(index, *arm, self.model);
            (arm, parts.len())
        });
        let family = w.family(DeclaredData::new(each.collect()), &[]);
        let nth = self.memo.alone.len();
        self.memo.alone.push(((ty, by), Ok(family.clone())));
        let (parts, failed) = self.laid_out(arms, w);
        let defined = w.define(&family, parts).map_err(FamilyFailed::Refused);
        let made = failed.map_or(defined, |why| Err(why.into()));
        if let (Err(why), Some((_, known))) = (&made, self.memo.alone.get_mut(nth)) {
            *known = Err(why.clone());
        }
        made.map(|()| family)
    }

    /// Makes the family `of`, then defines its parts.
    fn declare(&mut self, of: FamilyOf, w: &mut W) -> Result<W::Family, FamilyFailed<'m, W>> {
        let layout = self.layout(of)?;
        // Its sort would be declared at one type after another, without end.
        if let Some(generic) = layout.generic
            && self.model.signed().grows(generic)
        {
            return Err(Why::Grows(generic).into());
        }
        let params: Vec<W::Sort> = (0..layout.params)
            .map(|nth| self.opaque_sort(OpaqueOf::DataParam(of, nth), w))
            .collect();
        let arms: Vec<(ArmAt<'m>, &[LaidPart])> = (0..)
            .zip(&layout.arms)
            .map(|(index, (arm, parts))| (ArmAt::new(index, *arm, self.model), parts.as_slice()))
            .collect();
        let declared = DeclaredData::new(
            arms.iter()
                .map(|(arm, parts)| (*arm, parts.len()))
                .collect(),
        );
        let family = w.family(declared, &params);
        self.memo.families.push((of, Ok(family.clone())));
        let types: TypesAre<'m, W> = match layout.generic {
            Some(generic) => (self
                .model
                .signed()
                .names()
                .symbols()
                .under::<TypeParamId>(generic)
                .iter())
            .zip(&params)
            .map(|(param, sort)| (*param, TypeIs::Sort(sort.clone())))
            .collect(),
            None => Vec::new(),
        };
        let mut head: Opening<'m, W> = self.head().under(Opens::Callee);
        head.types = types;
        head.sorts_by = Some(SortsBy::Family(of));
        self.framed_with(
            head,
            |session, w| {
                // A part whose sort fails holds the failed sort, and the rest are still read.
                let mut first = None;
                let mut laid = Vec::with_capacity(arms.len());
                for (arm, parts) in &arms {
                    let mut each = Vec::with_capacity(parts.len());
                    for (place, part) in parts.iter().enumerate() {
                        let (part, sort) = match part {
                            LaidPart::Param(nth) => {
                                let sort = params.get(*nth).cloned();
                                (
                                    PartOf::Whole,
                                    sort.ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain)),
                                )
                            }
                            LaidPart::Slot(nth) => {
                                let sort = params.get(*nth).cloned();
                                (
                                    PartOf::TupleSlot(*nth),
                                    sort.ok_or(Why::Fault(fair_value::CheckerFault::FiniteDomain)),
                                )
                            }
                            LaidPart::Field(field) => {
                                let declared = session.model.signed().sigs().of(*field);
                                let declared = declared.map_err(|why| Why::Error(why.clone()));
                                let sort = declared.and_then(|ty| session.sort_of(*ty, w));
                                (PartOf::Field(*field), sort)
                            }
                            LaidPart::Carried(field, ty) => {
                                (PartOf::Field(*field), session.sort_of(*ty, w))
                            }
                        };
                        let sort = sort.unwrap_or_else(|why| {
                            let failed = w.failed_sort(session.unmeant(why.clone()));
                            first.get_or_insert(why);
                            failed
                        });
                        each.push((PartAt::new(place, part, *arm), sort));
                    }
                    laid.push((*arm, each));
                }
                let defined = w.define(&family, DataShape::new(laid));
                if let Some(why) = first {
                    return Err(FamilyFailed::Why(why));
                }
                defined.map_err(FamilyFailed::Refused)
            },
            w,
        )?;
        Ok(family)
    }

    /// What `with` gives in a frame headed `head` that binds nothing.
    fn framed_with<T>(
        &mut self,
        head: Opening<'m, W>,
        with: impl FnOnce(&mut Self, &mut W) -> T,
        w: &mut W,
    ) -> T {
        self.framed(head, Vec::new(), |session| with(session, w))
    }

    /// The known `value` of `ty` written as the domain's value, through its
    /// leaf constructors.
    pub(super) fn write(
        &mut self,
        value: &EvalValue,
        ty: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let ty = self.resolved(ty);
        let shape = self.shape(ty)?;
        let sort = self.sort_of(ty, w)?;
        let unwritten = || Why::Fault(fair_value::CheckerFault::UnexpectedForm);
        Ok(match &*shape {
            Shape::Truth => {
                let EvalValue::Truth(holds) = value else {
                    return Err(unwritten());
                };
                let truth = w.truth_of(*holds);
                w.as_value(truth)
            }
            Shape::Int | Shape::Ratio => {
                let EvalValue::Num(n) = value else {
                    return Err(unwritten());
                };
                w.number(*n, &sort)
            }
            Shape::Text => {
                let EvalValue::Text(text) = value else {
                    return Err(unwritten());
                };
                w.text(text, &sort)
            }
            Shape::List(of) => {
                let EvalValue::List(items) = value else {
                    return Err(unwritten());
                };
                let mut each = Vec::with_capacity(items.len());
                for item in items {
                    each.push(self.write(item, *of, w)?);
                }
                w.list(&sort, each)
            }
            Shape::Set(of) => {
                let EvalValue::Set(items) = value else {
                    return Err(unwritten());
                };
                let mut each = Vec::with_capacity(items.len());
                for item in items {
                    each.push(self.write(item, *of, w)?);
                }
                w.set(&sort, each)
            }
            Shape::Map(key, held) => {
                let EvalValue::Map(pairs) = value else {
                    return Err(unwritten());
                };
                self.write_map((ty, *key, *held), pairs, w)?
            }
            Shape::Finite(_) => {
                let EvalValue::Variant(fields) = value else {
                    return Err(unwritten());
                };
                let arm = self.arm_at(ty, ArmOf::Variant(fields.of()))?;
                w.finite(&sort, arm)
            }
            Shape::Data { arms, .. } => {
                let (arm, parts) = Self::arm_of(value, arms, self.model)?.ok_or_else(unwritten)?;
                let mut each = Vec::with_capacity(parts.len());
                for (part, part_ty) in parts {
                    each.push(self.write(&part, part_ty, w)?);
                }
                let arm = self.arm_at(ty, arm)?;
                w.make(&sort, arm, each)
            }
            Shape::Opaque(_) => {
                // A value of an interface, provided or not, is a token too.
                if !value.compares_by_identity() {
                    return Err(unwritten());
                }
                w.opaque(&sort, Token::new(value.clone()))
            }
        })
    }

    /// The arm `value` is of among `arms`, with each part's value and type:
    /// a sum's value is at the first arm whose type it is of. It is the one
    /// answer to which arm a known value is at, which writing it, reading
    /// its parts and testing its arm all read.
    pub(super) fn arm_of(
        value: &EvalValue,
        arms: &[LaidArm],
        model: &Modelled,
    ) -> Result<Option<ArmParts>, NoValue> {
        for (arm, parts) in arms {
            if !arm.holds(value, model)? {
                continue;
            }
            let each = parts
                .iter()
                .map(|(part, ty)| Some((part.read(value)?.clone(), *ty)));
            if let Some(parts) = each.collect::<Option<Vec<_>>>() {
                return Ok(Some((*arm, parts)));
            }
        }
        Ok(None)
    }

    /// A known map, the one value of the domain that stands for it, with
    /// its keys and what it holds at each given.
    fn write_map(
        &mut self,
        (ty, key_ty, held_ty): (TyId, TyId, TyId),
        pairs: &BTreeMap<EvalValue, EvalValue>,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        let sort = self.sort_of(ty, w)?;
        let mut each = Vec::with_capacity(pairs.len());
        for (key, held) in pairs {
            each.push((self.write(key, key_ty, w)?, self.write(held, held_ty, w)?));
        }
        Ok(w.map(&sort, each))
    }
}

/// The type of the field `field` of a value laid out at `args`: the type
/// a field of `holder` is read at, else its line's with the arguments in
/// place of the declaration's `params`.
fn field_at<'m, W: World<'m>>(
    session: &Session<'m, W>,
    field: FieldId,
    params: &[TypeParamId],
    args: Option<&[TyId]>,
    holder: Option<TyId>,
) -> Result<TyId, Why> {
    let model = session.model;
    if let Some(read) = holder.and_then(|holder| model.signed().field_ty(holder, field)) {
        return Ok(read);
    }
    let declared = *model
        .signed()
        .sigs()
        .of(field)
        .map_err(|why| Why::Error(why.clone()))?;
    Ok(at_args(session, declared, params, args))
}

/// `ty`, written at a family's parameters `params`, with the arguments
/// `args` in their place where it has them.
fn at_args<'m, W: World<'m>>(
    session: &Session<'m, W>,
    ty: TyId,
    params: &[TypeParamId],
    args: Option<&[TyId]>,
) -> TyId {
    match args {
        Some(args) if !args.is_empty() => session.model.signed().types().filled(ty, params, args),
        _ => ty,
    }
}
