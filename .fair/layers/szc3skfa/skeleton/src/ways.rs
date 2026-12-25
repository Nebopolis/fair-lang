//! The ways a value of a type is built, listed in one place: coverage,
//! the evaluator, a machine's sort and the items a flow sends read them.

use fair_lang_base::{Diagnosed, Leaf, Reported};

use crate::asks::{Records, RefineId};
use crate::kind::{Base, NoVar, TyForm, TyId, TyVar, Types, kinds};
use fair_names::layout::LaidOut;
use fair_names::symbols::{EnumId, FieldId, RecordId, TypeParamId, VariantId};

pub mod built_by;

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
    todo!()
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
        todo!()
    }

    /// The ways a value of `ty` is built, under its refinements.
    ///
    /// # Errors
    /// The type is an error, or its values are not listed.
    pub fn ways<V: TyVar>(self, types: &Types<V>, ty: TyId<V>) -> Result<Ways<V>, Unlisted> {
        todo!()
    }
}

impl<V: TyVar> Ways<V> {
    /// The enum the type is, and the variants it holds, in the order of
    /// their ids.
    #[must_use]
    pub fn enumerated(&self) -> Option<(EnumId, Box<[VariantId]>)> {
        todo!()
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
        todo!()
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
    todo!()
}
