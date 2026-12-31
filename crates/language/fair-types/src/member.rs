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
        let ty = types.unrefined(ty);
        let (of, ty) = match types.kind(ty) {
            TyForm::Ref(RefTy::Kind(kinds)) if kinds.len() == 1 => {
                let kind = kinds[0];
                let Some(record) = self.roles.node_records.of(kind) else {
                    return Err(NoField(NoFieldKind::NodeKind(
                        self.roles.node_kinds.variant(kind),
                    )));
                };
                (ReadOf(ReadOfKind::Value), types.record(record, Vec::new()))
            }
            TyForm::Ref(RefTy::Name(NameTarget::Values(of)))
                if of.len() == 1 && self.sigs.symbols.under::<TypeParamId>(of[0]).is_empty() =>
            {
                let record = types.record(of[0], Vec::new());
                (ReadOf(ReadOfKind::Named(record)), record)
            }
            _ => (ReadOf(ReadOfKind::Value), ty),
        };
        let arms = match types.kind(ty) {
            TyForm::Sum(kinds::Sum(arms)) => arms.to_vec(),
            TyForm::Record(_) | TyForm::Enum(_) | TyForm::Arm(kinds::ArmOf(_)) => vec![ty],
            TyForm::Optional(kinds::Optional(_)) | TyForm::None(_) => {
                return Err(NoField(NoFieldKind::Optional));
            }
            TyForm::Error(kinds::Error(why)) => {
                return Err(NoField(NoFieldKind::Broken(why.clone())));
            }
            TyForm::Var(kinds::Var(_)) => return Err(NoField(NoFieldKind::Unsolved)),
            TyForm::Base(kinds::BaseOf(_))
            | TyForm::Quantity(kinds::QuantityOf(_))
            | TyForm::Opaque(kinds::OpaqueTy(_))
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Param(kinds::Param { .. })
            | TyForm::Refined(_)
            | TyForm::Ref(_) => return Err(NoField(NoFieldKind::NoFields)),
            TyForm::Met(_) => return Err(NoField(NoFieldKind::Interface)),
        };
        let (mut fields, mut lacking) = (Vec::new(), Vec::new());
        for arm in &arms {
            let found = self.fields_named(types, *arm, key)?;
            if found.is_empty() {
                lacking.push(*arm);
            }
            fields.extend(found);
        }
        let mut each = fields.into_iter();
        if let (Some(first), true) = (each.next(), lacking.is_empty()) {
            let rest = each.collect();
            return Ok(MemberRead { of, first, rest });
        }
        // A record or one variant's arm has the field or not. An enum may
        // carry it in a variant, which a condition tells from the others.
        match types.kind(ty) {
            TyForm::Record(record) => Err(NoField(NoFieldKind::NoMember(record.of.symbol()))),
            TyForm::Arm(kinds::ArmOf(variant)) => {
                Err(NoField(NoFieldKind::NoMember(variant.symbol())))
            }
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::Enum(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => Err(NoField(NoFieldKind::Lacking(lacking))),
        }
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
        let kind = types.bare(arm).clone();
        match kind {
            TyForm::Record(kinds::RecordOf { of, args }) => {
                let laid = self.layouts.laid_field(of, key);
                // A miss that rests on an error is that error; any other
                // gives no field.
                let member = match laid.or_rests_on() {
                    Ok(Some(member)) => member,
                    Ok(None) => return Ok(Vec::new()),
                    Err(why) => return Err(NoField(NoFieldKind::Broken(why))),
                };
                let ty = types.record_field_ty(self.sigs, (of, &args), member);
                Ok(vec![(member.member, ty)])
            }
            TyForm::Enum(kinds::Enum { of, args, held }) => {
                let symbols = self.sigs.symbols;
                let params = symbols.under::<TypeParamId>(of);
                let mut all = Vec::new();
                for variant in held.variants(of, symbols) {
                    // A field only some of the variants carry is no field of the enum.
                    let Some((field, ty)) = self.carried(types, *variant, key)? else {
                        return Ok(Vec::new());
                    };
                    all.push((field, types.subst(ty, params, &args)));
                }
                Ok(all)
            }
            TyForm::Arm(arm) => Ok(self.carried(types, arm.0, key)?.into_iter().collect()),
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Opaque(_)
            | TyForm::None(_)
            | TyForm::Optional(_)
            | TyForm::Listed(_)
            | TyForm::Map(_)
            | TyForm::Tuple(_)
            | TyForm::Sum(_)
            | TyForm::Param(_)
            | TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => Ok(Vec::new()),
        }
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
        let symbols = self.sigs.symbols;
        let named = |(field, _): &(FieldId, TyId)| key.names(*field, symbols);
        let payload = self.sigs.payload(variant);
        let payload = payload.map_err(|why| NoField(NoFieldKind::Broken(why.clone())))?;
        let found = payload.into_iter().find(named);
        Ok(found.map(|(field, ty)| (field, V::lift(types, ty))))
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
        let (first, mut ty) = self.first;
        for (_, other) in &self.rest {
            ty = match join(ty, *other) {
                Ok(Some(both)) => both,
                Ok(None) => return Err(NoField(NoFieldKind::Apart(ty, *other))),
                Err(why) => return Err(NoField(NoFieldKind::Broken(why))),
            };
        }
        let rest = self.rest.iter().map(|(field, _)| *field).collect();
        Ok(Joined {
            of: self.of,
            first,
            rest,
            ty,
        })
    }
}
