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
        todo!()
    }
}

impl<V: TyVar> Relation<'_, V> {
    /// Whether a value of `side`, read at `at`, may be read as a value of
    /// an interface: an arm of `side` is within no arm of `at` that holds
    /// no interface value.
    fn read_as_interface(self, side: TyId<V>, at: TyId<V>) -> bool {
        todo!()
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
        todo!()
    }

    /// The member of a set or the key of a map in `ty` whose values the
    /// set or the map would compare against the rule, where `ty` holds
    /// one.
    #[must_use]
    pub(crate) fn unequal_key(self, ty: TyId<V>) -> Option<TyId<V>> {
        todo!()
    }
}

/// Whether a value of `ty` may be a value of an interface: it is an
/// interface or a meet, or holds one as an optional's value, a
/// refinement's or a sum's arm. A type that holds one as a part, a
/// record's field say, compares that part as the same provision holding
/// an equal value.
fn may_be_interface<V: TyVar>(types: &Types<V>, ty: TyId<V>) -> bool {
    todo!()
}

/// The types a value of `ty` may be of, but for an optional's `none`,
/// which is no value of an interface.
fn arms<V: TyVar>(types: &Types<V>, ty: TyId<V>) -> Vec<TyId<V>> {
    todo!()
}
