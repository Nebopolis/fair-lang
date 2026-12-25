//! The type fold: each type the interpreter reads as one shape, and each shape as one
//! sort of the domain, asked once per type and once per data family. A
//! known value is written to the domain here, by the shape of its type.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::rc::Rc;

use fair_names::symbols::{EnumId, FieldId, Generic, RecordId, TypeParamId, VariantId};
use fair_sema::model::Modelled;
use fair_types::kind::{Base, RefValue, TyForm, TyId, kinds};
use fair_value::{EvalValue, NoValue};

use super::handles::{
    ArmAt, ArmOf, DataShape, DeclaredData, Enumerated, OpaqueOf, OpaqueSort, PartAt, PartOf, Token,
    Why,
};
use super::session::{Interpreting, Opening, Opens, Standing, TypeIs, TypesAre};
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
        todo!()
    }

    /// The one arm of a record or an op's own variant.
    pub(super) fn fields(&self) -> Option<&[(PartOf, TyId)]> {
        todo!()
    }

    /// The type an optional holds, where it is one.
    pub(super) fn held(&self) -> Option<TyId> {
        todo!()
    }

    /// The arms of a sum, in order, where it is one.
    pub(super) fn arms(&self) -> Option<&[TyId]> {
        todo!()
    }

    /// The element types of a tuple, in order, where it is one.
    pub(super) fn tuple_elems(&self) -> Option<&[TyId]> {
        todo!()
    }

    /// The element type of a list or a set.
    pub(super) const fn element(&self) -> Option<TyId> {
        todo!()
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

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// How a value of `ty` is read, `ty` read in the frames on top.
    pub(super) fn shape(&mut self, ty: TyId) -> Result<Rc<Shape>, Why> {
        todo!()
    }

    /// How a value of `ty`, a type no frame's type parameter stands in, is
    /// read: the one reading of a type's form.
    fn shape_of(&self, ty: TyId) -> Result<Shape, Why> {
        todo!()
    }

    /// The enum `of` at `args`, as the type `holder` where it is one: a
    /// finite shape where no variant carries fields, data where some does.
    fn enumerated(
        &self,
        of: EnumId,
        args: Option<&[TyId]>,
        holder: Option<TyId>,
    ) -> Result<Shape, Why> {
        todo!()
    }

    /// The variants of the family `of` and their parts at its own parameters.
    fn layout(&self, of: FamilyOf) -> Result<Layout, Why> {
        todo!()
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
        todo!()
    }

    /// The type a value of `holder` holds its field `field` at, where its
    /// shape lays the field out at one type in every arm that carries it.
    pub(super) fn laid_part_ty(&mut self, holder: TyId, field: FieldId) -> Option<TyId> {
        todo!()
    }

    /// The arm `of` of a value of `ty`, as a domain is handed it.
    pub(super) fn arm_at(&mut self, ty: TyId, of: ArmOf) -> Result<ArmAt<'m>, Why> {
        todo!()
    }

    /// The part `part` of the arm `arm` of a value of `ty`, with its type.
    pub(super) fn part_at(
        &mut self,
        ty: TyId,
        arm: ArmOf,
        part: PartOf,
    ) -> Result<(PartAt<'m>, TyId), Why> {
        todo!()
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
        todo!()
    }
}

impl<'m, W: World<'m>> From<Why> for FamilyFailed<'m, W> {
    fn from(why: Why) -> Self {
        todo!()
    }
}

impl<'m, W: World<'m>, Over: Standing<'m>> Interpreting<'m, W, Over> {
    /// The sort of the values of `ty`. A data sort is kept before its parts
    /// are folded, so a part that reads its own type finds it.
    pub(super) fn sort_of(&mut self, ty: TyId, w: &mut W) -> Result<W::Sort, Why> {
        todo!()
    }

    /// The sorts the frames on top bind their type parameters to.
    pub(super) fn sorts_by(&self) -> Option<SortsBy> {
        todo!()
    }

    /// The sort of the type `key` names, where a fold of a part of it met
    /// the type again and made it.
    fn made(&self, key: SortKey) -> Option<W::Sort> {
        todo!()
    }

    /// The sort of a value of the shape `shape`, the shape of the type
    /// `key` names. Each sort is asked of the domain once its components'
    /// are folded, unless folding them made it.
    fn fold(&mut self, shape: &Shape, key: SortKey, w: &mut W) -> Result<W::Sort, Why> {
        todo!()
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
        todo!()
    }

    /// The opaque sort of `of`, made once.
    pub(super) fn opaque_sort(&mut self, of: OpaqueOf, w: &mut W) -> W::Sort {
        todo!()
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
        todo!()
    }

    /// Makes the family `of`, then defines its parts.
    fn declare(&mut self, of: FamilyOf, w: &mut W) -> Result<W::Family, FamilyFailed<'m, W>> {
        todo!()
    }

    /// What `with` gives in a frame headed `head` that binds nothing.
    fn framed_with<T>(
        &mut self,
        head: Opening<'m, W>,
        with: impl FnOnce(&mut Self, &mut W) -> T,
        w: &mut W,
    ) -> T {
        todo!()
    }

    /// The known `value` of `ty` written as the domain's value, through its
    /// leaf constructors.
    pub(super) fn write(
        &mut self,
        value: &EvalValue,
        ty: TyId,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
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
        todo!()
    }

    /// A known map, the one value of the domain that stands for it, with
    /// its keys and what it holds at each given.
    fn write_map(
        &mut self,
        (ty, key_ty, held_ty): (TyId, TyId, TyId),
        pairs: &BTreeMap<EvalValue, EvalValue>,
        w: &mut W,
    ) -> Result<W::Value, Why> {
        todo!()
    }
}

/// The type of the field `field` of a value laid out at `args`: the type
/// a field of `holder` is read at, else its line's with the arguments in
/// place of the declaration's `params`.
fn field_at<'m, W: World<'m>, Over: Standing<'m>>(
    session: &Interpreting<'m, W, Over>,
    field: FieldId,
    params: &[TypeParamId],
    args: Option<&[TyId]>,
    holder: Option<TyId>,
) -> Result<TyId, Why> {
    todo!()
}

/// `ty`, written at a family's parameters `params`, with the arguments
/// `args` in their place where it has them.
fn at_args<'m, W: World<'m>, Over: Standing<'m>>(
    session: &Interpreting<'m, W, Over>,
    ty: TyId,
    params: &[TypeParamId],
    args: Option<&[TyId]>,
) -> TyId {
    todo!()
}
