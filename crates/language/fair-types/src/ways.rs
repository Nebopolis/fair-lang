//! The ways a value of a type is built, listed in one place: coverage,
//! the evaluator, a machine's sort and the items a flow sends read them.

use fair_lang_base::{Diagnosed, Leaf, Reported};

use crate::asks::{Records, RefineId};
use crate::kind::{Base, NoVar, TyForm, TyId, TyVar, Types, kinds};
use fair_names::layout::LaidOut;
use fair_names::symbols::{EnumId, FieldId, RecordId, TypeParamId, VariantId};

pub mod built_by;
pub(crate) mod valued;

use built_by::Way;

/// How one way lists its values (CR110): the one answer
/// [`SignedFiles::lists_values`](crate::SignedFiles::lists_values) and the evaluator's `values_of` both read.
pub(crate) enum Listing<V> {
    /// One value that holds no part.
    Whole(Plain),
    /// Each value of this type.
    Each(TyId<V>),
    /// The values the design declares of this std record.
    Declared(RecordId),
    /// Its values are not listed.
    Open,
}

/// A value that holds no part: a truth, `none`, or a variant that carries
/// nothing.
#[derive(Clone, Copy)]
pub enum Plain {
    /// `true` or `false`.
    Truth(bool),
    /// `none`.
    None,
    /// A variant that carries nothing.
    Variant(VariantId),
}

/// One walk over the listed values of a type (CR110), which
/// [`SignedFiles::lists_values`](crate::SignedFiles::lists_values) and
/// `fair-interp`'s `values_of` both implement so [`Listing`] is matched once.
pub trait ListValues {
    /// The values collected for one type.
    type Output;
    /// Why a type's values are not listed or could not be collected.
    type Error;

    /// A type whose declaration holds an error.
    fn broken(&mut self, why: Reported) -> Self::Error;
    /// A type whose values are not listed.
    fn open(&mut self, ty: TyId) -> Self::Error;
    /// One value that holds no part.
    ///
    /// # Errors
    /// Why the plain value could not be built.
    fn whole(&mut self, plain: Plain) -> Result<Self::Output, Self::Error>;
    /// The values the design declares of this std record.
    ///
    /// # Errors
    /// Why the record's declared values could not be collected.
    fn declared(&mut self, of: RecordId) -> Result<Self::Output, Self::Error>;
    /// Combines the values collected for each way of one type.
    fn combine(&mut self, parts: Vec<Self::Output>) -> Self::Output;
    /// Filters `values` of the unrefined type `own` by each refinement in
    /// `refines` (outermost first, matching [`Ways::refines`]).
    ///
    /// # Errors
    /// Why a refinement could not be evaluated.
    fn refine(
        &mut self,
        ty: TyId,
        own: TyId,
        refines: &[RefineId],
        values: Self::Output,
    ) -> Result<Self::Output, Self::Error>;
}

/// The ways a value of a base type is built, none where they are not
/// listed: the walk of `Records::ways`.
fn base_ways<V>(base: Base) -> Option<Vec<Way<V>>> {
    match base {
        Base::Bool => Some(vec![Way::Truth(true), Way::Truth(false)]),
        Base::Num(_) | Base::Chars(_) => None,
    }
}

/// One part of a value built one way: the field it fills, where it is
/// one, and its type.
pub type Part<V> = (Option<FieldId>, TyId<V>);

/// One way a value is built together with the parts it carries.
pub type WayParts<V> = (Way<V>, Vec<Part<V>>);

/// A variant or a record a value of a type may be.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub enum MayBe {
    /// A value of this variant.
    Variant(VariantId),
    /// A value of this record.
    Record(RecordId),
}

/// Why the ways a value of a type is built are not listed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Unlisted {
    /// The type, or a part of it, is an error.
    Broken(Reported),
    /// Its values are too many to list, or which they are is not known.
    Open,
}

/// The ways a value of a type is built, under its refinements. Only
/// [`Records::ways`] lists them.
#[derive(Clone, Debug)]
pub struct Ways<V = NoVar> {
    /// The type under its refinements.
    ty: TyId<V>,
    /// The enum the type is, with its type arguments.
    enumerated: Option<(EnumId, Box<[TyId<V>]>)>,
    /// The refinements a listed value of the type meets, outermost first.
    pub(crate) refines: Box<[RefineId]>,
    /// Each way, in order.
    pub each: Box<[Way<V>]>,
}

impl Records<'_> {
    /// The variants and records a value of `ty` may be, each arm of a sum
    /// and each member of a list or a set walked: none for a type whose
    /// values are not listed, or that is an error.
    #[must_use]
    pub fn may_be<V: TyVar>(self, types: &Types<V>, ty: TyId<V>) -> Vec<MayBe> {
        if let Some((_, of)) = types.ty(ty).element() {
            return self.may_be(types, of);
        }
        let Ok(ways) = self.ways(types, ty) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for way in &ways.each {
            match way {
                Way::Variant(variant) => out.push(MayBe::Variant(*variant)),
                Way::Record(record, _) => out.push(MayBe::Record(*record)),
                Way::Arm(arm) => out.extend(self.may_be(types, *arm)),
                Way::None
                | Way::Present(_)
                | Way::Truth(_)
                | Way::Tuple(_)
                | Way::Nil
                | Way::Cons(_) => {}
            }
        }
        out
    }

    /// The ways a value of `ty` is built, under its refinements.
    ///
    /// # Errors
    /// The type is an error, or its values are not listed.
    pub fn ways<V: TyVar>(self, types: &Types<V>, ty: TyId<V>) -> Result<Ways<V>, Unlisted> {
        let mut refines = Vec::new();
        let mut under = ty;
        while let TyForm::Refined(refined) = types.kind(under) {
            refines.push(refined.by);
            under = refined.of;
        }
        let ty = under;
        let mut enumerated = None;
        let each = match types.kind(ty) {
            TyForm::Enum(kinds::Enum { of, args, held }) => {
                enumerated = Some((*of, args.clone()));
                let each = held.variants(*of, self.sigs.symbols).iter();
                each.copied().map(Way::Variant).collect()
            }
            TyForm::Arm(kinds::ArmOf(variant)) => vec![Way::Variant(*variant)],
            TyForm::Optional(kinds::Optional(of)) => vec![Way::None, Way::Present(*of)],
            TyForm::None(_) => vec![Way::None],
            TyForm::Base(kinds::BaseOf(base)) => match base_ways(*base) {
                Some(ways) => ways,
                None => return Err(Unlisted::Open),
            },
            TyForm::Record(kinds::RecordOf { of, args }) => vec![Way::Record(*of, args.clone())],
            TyForm::Tuple(kinds::Tuple(elems)) => vec![Way::Tuple(elems.clone())],
            TyForm::Listed(kinds::ListedOf { kind, of }) if !kind.is_set() => {
                vec![Way::Nil, Way::Cons(*of)]
            }
            TyForm::Sum(kinds::Sum(arms)) => arms.iter().copied().map(Way::Arm).collect(),
            TyForm::Error(kinds::Error(why)) => return Err(Unlisted::Broken(why.clone())),
            TyForm::Quantity(kinds::QuantityOf(_))
            | TyForm::Opaque(kinds::OpaqueTy(_))
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Param(kinds::Param { .. })
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Var(kinds::Var(_))
            // A value of an interface is told apart by no case: only an
            // `else` or a binding covers it.
            | TyForm::Met(_) => return Err(Unlisted::Open),
        };
        let each = each.into();
        Ok(Ways {
            ty,
            enumerated,
            refines: refines.into(),
            each,
        })
    }
}

impl<V: TyVar> Ways<V> {
    /// The enum the type is, and the variants it holds, in the order of
    /// their ids.
    #[must_use]
    pub fn enumerated(&self) -> Option<(EnumId, Box<[VariantId]>)> {
        let (of, _) = self.enumerated.as_ref()?;
        let each = self.each.iter().map(Way::as_variant);
        Some((*of, each.collect::<Option<_>>()?))
    }

    /// Each way with its parts, each part's type read with the type
    /// arguments of the type listed.
    ///
    /// # Errors
    /// The line of a field did not read, or a record's fields are not laid out.
    pub(crate) fn with_parts(
        self,
        records: Records<'_>,
        types: &mut Types<V>,
    ) -> Result<Vec<WayParts<V>>, Unlisted> {
        let Ways {
            ty,
            enumerated,
            refines: _,
            each,
        } = self;
        let mut all = Vec::with_capacity(each.len());
        for way in each {
            let parts = parts_of(&way, records, types, ty, enumerated.as_ref())?;
            all.push((way, parts));
        }
        Ok(all)
    }
}

/// The parts of a value built one way, `ty` being the type listed: the walk
/// of [`Ways::with_parts`].
fn parts_of<V: TyVar>(
    way: &Way<V>,
    records: Records<'_>,
    types: &mut Types<V>,
    ty: TyId<V>,
    enumerated: Option<&(EnumId, Box<[TyId<V>]>)>,
) -> Result<Vec<Part<V>>, Unlisted> {
    match way {
        Way::Variant(variant) => {
            let payload = records.sigs.payload(*variant);
            let payload = payload.map_err(|why| Unlisted::Broken(why.clone()))?;
            let each = payload.into_iter().map(|(field, ty)| {
                let ty = V::lift(types, ty);
                // A variant of an enum is read with the enum's type arguments.
                let ty = match enumerated {
                    Some((of, args)) => {
                        let params = records.sigs.symbols.under::<TypeParamId>(*of);
                        types.subst(ty, params, args)
                    }
                    None => ty,
                };
                (Some(field), ty)
            });
            Ok(each.collect())
        }
        Way::Record(of, args) => {
            let laid = match LaidOut::found(records.layouts, *of) {
                Some(Ok(laid)) => laid,
                Some(Err(why)) => return Err(Unlisted::Broken(why.clone())),
                None => return Err(Unlisted::Open),
            };
            let each = laid.members().iter().map(|member| {
                let ty = types.record_field_ty(records.sigs, (*of, args), member);
                (Some(member.member), ty)
            });
            Ok(each.collect())
        }
        Way::Tuple(elems) => Ok(elems.iter().map(|&el| (None, el)).collect()),
        Way::Cons(of) => Ok(vec![(None, *of), (None, ty)]),
        Way::Present(of) | Way::Arm(of) => Ok(vec![(None, *of)]),
        Way::None | Way::Truth(_) | Way::Nil => Ok(Vec::new()),
    }
}
