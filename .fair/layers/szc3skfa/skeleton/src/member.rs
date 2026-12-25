//! A member read by its name of a value of a type: the field a record
//! lays out, the field each variant an enum holds carries, the field of
//! each arm of a sum, or the field of the record a reference to a node
//! stands for, with its type. A path on a declaration's own line, an
//! expression and a pattern read a member through this one read.

use fair_lang_base::Reported;

pub mod no_field;
pub mod read_of;

use no_field::{NoField, NoFieldKind};
use read_of::{ReadOf, ReadOfKind};

use crate::asks::Records;
use crate::kind::{NameTarget, RefTy, TyForm, TyId, TyVar, Types, kinds};
use fair_names::layout::asked::MemberKey;
use fair_names::symbols::{FieldId, Group as _, TypeParamId, VariantId};

/// The fields a member read by one name reads of a value: one of each
/// record, variant or arm the value may be of, in order, each with its
/// type.
#[derive(Clone, Debug)]
pub struct MemberRead<V> {
    of: ReadOf<V>,
    first: (FieldId, TyId<V>),
    rest: Vec<(FieldId, TyId<V>)>,
}

/// A read whose fields are read as one type.
#[derive(Clone, Debug)]
pub struct Joined<V> {
    /// What the fields are read of.
    pub of: ReadOf<V>,
    /// The field of the first arm, which the name names.
    pub first: FieldId,
    /// The field of each other arm, in order.
    pub rest: Vec<FieldId>,
    /// The one type the field of every arm fits.
    pub ty: TyId<V>,
}

impl Records<'_> {
    /// The member `key` read of a value of `ty`.
    ///
    /// # Errors
    /// Why it reads no field.
    pub(crate) fn member<V: TyVar>(
        self,
        types: &mut Types<V>,
        ty: TyId<V>,
        key: MemberKey<'_>,
    ) -> Result<MemberRead<V>, NoField<V>> {
        todo!()
    }

    /// The fields the type `arm` has by `key`, each with its type: one of
    /// a record, and one of each variant an enum holds. None where a
    /// variant held has none.
    ///
    /// # Errors
    /// The type is no record or enum, an error, or a field is lacking.
    pub(crate) fn fields_named<V: TyVar>(
        self,
        types: &mut Types<V>,
        arm: TyId<V>,
        key: MemberKey<'_>,
    ) -> Result<Vec<(FieldId, TyId<V>)>, NoField<V>> {
        todo!()
    }

    /// The field the variant `variant` carries by `key`, with its type as
    /// the variant's line writes it, or none.
    ///
    /// # Errors
    /// The variant's line did not read.
    fn carried<V: TyVar>(
        self,
        types: &Types<V>,
        variant: VariantId,
        key: MemberKey<'_>,
    ) -> Result<Option<(FieldId, TyId<V>)>, NoField<V>> {
        todo!()
    }
}

impl<V: TyVar> MemberRead<V> {
    /// The fields read as the one type their types all fit, where `join`
    /// gives the type two types both fit, or none where no type is both.
    ///
    /// # Errors
    /// No type is both of two of them, or one is an error.
    pub fn joined(
        self,
        mut join: impl FnMut(TyId<V>, TyId<V>) -> Result<Option<TyId<V>>, Reported>,
    ) -> Result<Joined<V>, NoField<V>> {
        todo!()
    }
}
