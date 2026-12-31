//! The one rule of when a value is read as a value of an interface, which
//! has no equality, and so of when two values may be compared and a value
//! tested for a type. Every comparison, membership, type test and case
//! holds what [`Relation::comparable`] gives, and a set or a map is
//! refused where its members would be compared against the rule.

use fair_base::{Cited, CitedText};
use fair_lang_base::{Diagnosed, Leaf};

use super::Relation;
use crate::kind::{Solved, Ty, TyForm, TyId, TyVar, Types, kinds};
use fair_names::symbols::Symbols;

/// That the one rule let two values be compared, or a value be tested
/// for a type: no two values of an interface are told apart there. Only
/// [`Relation::comparable`] makes one, and no reader takes one apart.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct Comparable(());

/// What a comparison asks of the types it joins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Compared {
    /// Two values, as equal or not.
    Values,
    /// A value, for the type the other side is.
    Type,
}

/// Why the rule refuses a comparison or a test.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Refused<V> {
    /// Two values both read as values of an interface at this type.
    Values(TyId<V>),
    /// A test for this type, which tells what provides a value of an
    /// interface.
    Type(TyId<V>),
}

impl<V: TyVar> Refused<V> {
    /// The words of the refusal, each type rebuilt by what `solved` says
    /// its variables stand for.
    #[must_use]
    pub(crate) fn said(
        &self,
        types: &mut Types<V>,
        solved: &impl Solved<V>,
        symbols: &Symbols,
    ) -> CitedText<Cited> {
        let mut said = |ty: TyId<V>| {
            let ty = types.rebuild(ty, solved);
            types.said(ty, symbols)
        };
        match self {
            Refused::Values(at) => CitedText::new()
                .text("two values of ")
                .then(&said(*at))
                .text(
                    " are compared, and each may be a value of an interface, which has no \
                     equality: compare what an op of it answers",
                ),
            Refused::Type(tested) => CitedText::new()
                .text("a test for ")
                .then(&said(*tested))
                .text(
                    " tells what provides a value of an interface, and no test tells that: read \
                     the value by its ops",
                ),
        }
    }
}

impl<V: TyVar> Relation<'_, V> {
    /// Whether a value of `side`, read at `at`, may be read as a value of
    /// an interface: an arm of `side` is within no arm of `at` that holds
    /// no interface value.
    fn read_as_interface(self, side: TyId<V>, at: TyId<V>) -> bool {
        if !may_be_interface(self.types, at) {
            return false;
        }
        let plain: Vec<TyId<V>> = (arms(self.types, at).into_iter())
            .filter(|arm| !may_be_interface(self.types, *arm))
            .collect();
        (arms(self.types, side).into_iter()).any(|arm| {
            !matches!(self.types.kind(arm), TyForm::None(_))
                && !plain
                    .iter()
                    .any(|one| arm == *one || self.fit(arm, *one).fits())
        })
    }

    /// That a value of `have` may be compared with one of `other`, or
    /// tested for the type `other`, both read at `at`: unless both are
    /// read as values of an interface there, which have no equality, or a
    /// test asks more than which arm of `at` holds the value.
    ///
    /// # Errors
    /// What the comparison or the test would tell apart.
    pub(crate) fn comparable(
        self,
        (have, other): (TyId<V>, TyId<V>),
        at: TyId<V>,
        compared: Compared,
    ) -> Result<Comparable, Refused<V>> {
        if !(self.read_as_interface(have, at) && self.read_as_interface(other, at)) {
            return Ok(Comparable(()));
        }
        match compared {
            Compared::Values => Err(Refused::Values(at)),
            Compared::Type if arms(self.types, at).contains(&other) => Ok(Comparable(())),
            Compared::Type => Err(Refused::Type(other)),
        }
    }

    /// The member of a set or the key of a map in `ty` whose values the
    /// set or the map would compare against the rule, where `ty` holds
    /// one.
    #[must_use]
    pub(crate) fn unequal_key(self, ty: TyId<V>) -> Option<TyId<V>> {
        match self.types.kind(ty) {
            TyForm::Listed(kinds::ListedOf { of, kind })
                if kind.is_set() && self.comparable((*of, *of), *of, Compared::Values).is_err() =>
            {
                Some(*of)
            }
            TyForm::Map(kinds::Map { key: of, .. })
                if self.comparable((*of, *of), *of, Compared::Values).is_err() =>
            {
                Some(*of)
            }
            TyForm::Listed(kinds::ListedOf { of, .. })
            | TyForm::Optional(kinds::Optional(of))
            | TyForm::Refined(kinds::Refined { of, .. }) => self.unequal_key(*of),
            TyForm::Map(kinds::Map { key, value }) => {
                (self.unequal_key(*key)).or_else(|| self.unequal_key(*value))
            }
            TyForm::Tuple(kinds::Tuple(elems)) => elems.iter().find_map(|el| self.unequal_key(*el)),
            TyForm::Sum(kinds::Sum(arms)) => arms.iter().find_map(|arm| self.unequal_key(*arm)),
            TyForm::Arm(kinds::ArmOf(_))
            | TyForm::None(_)
            | TyForm::Base(kinds::BaseOf(_))
            | TyForm::Quantity(kinds::QuantityOf(_))
            | TyForm::Opaque(kinds::OpaqueTy(_))
            | TyForm::Param(kinds::Param { .. })
            | TyForm::Ref(_)
            | TyForm::Var(kinds::Var(_))
            | TyForm::Error(kinds::Error(_))
            | TyForm::Record(_)
            | TyForm::Enum(_)
            | TyForm::Met(_) => None,
        }
    }
}

/// Whether a value of `ty` may be a value of an interface: it is an
/// interface or a meet, or holds one as an optional's value, a
/// refinement's or a sum's arm. A type that holds one as a part, a
/// record's field say, compares that part as the same provision holding
/// an equal value.
fn may_be_interface<V: TyVar>(types: &Types<V>, ty: TyId<V>) -> bool {
    (types.ty(ty).arms_of().into_iter()).any(|arm| arm.unrefined().met().is_some())
}

/// The types a value of `ty` may be of, but for an optional's `none`,
/// which is no value of an interface.
fn arms<V: TyVar>(types: &Types<V>, ty: TyId<V>) -> Vec<TyId<V>> {
    types.ty(ty).arms_of().into_iter().map(Ty::id).collect()
}
