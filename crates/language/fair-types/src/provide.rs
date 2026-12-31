//! Provisions: the one table of the interfaces each type provides, keyed by
//! the type's constructor, its one writer, and what a value of an interface
//! carries of the provisions it was made from. Which provision a value
//! reads is decided by [`Relation::provisions_of`](super::fit::Relation)
//! and [`one`], and which definition answers an op on it by
//! [`Provisions::answers`].

use std::collections::BTreeMap;

use fair_lang_base::{Diagnosed, Leaf};

use super::asks::Shapes;
use crate::kind::{TyForm, TyId, Types, kinds};
use crate::{ProvisionSig, Signatures, Sigs};
use fair_names::symbols::{AnswerId, InterfaceId, OpId, ProvisionId, Symbols};

pub(crate) mod heads;

use heads::ProviderHead;

/// The provisions one layer's types state, by the constructor of the type
/// and by the interface. Only [`Shapes::provide`] writes it.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct ProvisionTable {
    by_head: BTreeMap<ProviderHead, Vec<ProvisionId>>,
    by_interface: BTreeMap<InterfaceId, Vec<ProvisionId>>,
}

impl ProvisionTable {
    /// Each provision a type built by `head` states.
    pub(super) fn of_head(&self, head: ProviderHead) -> &[ProvisionId] {
        self.by_head.get(&head).map_or(&[], Vec::as_slice)
    }

    /// Each provision of `interface`.
    pub(super) fn of_interface(&self, interface: InterfaceId) -> &[ProvisionId] {
        self.by_interface.get(&interface).map_or(&[], Vec::as_slice)
    }
}

impl Shapes {
    /// Says the type `sig` names states `provision` of its interface,
    /// unless an earlier provision of the same constructor and interface
    /// has an instance in common with it: then that one, which one value
    /// would read beside it. A provision of no provider's type or no
    /// interface states nothing.
    ///
    /// # Errors
    /// The earlier provision it overlaps.
    pub(super) fn provide(
        &mut self,
        provision: ProvisionId,
        (sig, types): (&ProvisionSig, &Types),
        sigs: &Sigs,
    ) -> Result<(), ProvisionId> {
        let (Some((interface, args)), Some(head)) = (
            types.kind(sig.interface).as_interface(),
            ProviderHead::of(types.kind(sig.provider)),
        ) else {
            return Ok(());
        };
        let overlaps = |earlier: &ProvisionId| {
            let Some(other) = sigs.get(*earlier) else {
                return false;
            };
            let same = types.kind(other.interface).as_interface();
            let Some((_, other_args)) = same.filter(|(of, _)| *of == interface) else {
                return false;
            };
            overlap(types, sig.provider, other.provider)
                && (args.iter().zip(other_args)).all(|(a, b)| overlap(types, *a, *b))
        };
        if let Some(earlier) = (self.provisions(head).into_iter()).find(overlaps) {
            return Err(earlier);
        }
        let own = &mut self.0.own_mut().provisions;
        own.by_head.entry(head).or_default().push(provision);
        own.by_interface
            .entry(interface)
            .or_default()
            .push(provision);
        Ok(())
    }
}

/// Whether some type is both a value of `a` and of `b`, where a type
/// parameter stands for any type.
fn overlap(types: &Types, a: TyId, b: TyId) -> bool {
    let all = |lefts: &[TyId], rights: &[TyId]| {
        lefts.len() == rights.len()
            && (lefts.iter().zip(rights)).all(|(one, other)| overlap(types, *one, *other))
    };
    match (types.kind(a), types.kind(b)) {
        (TyForm::Param(_), _) | (_, TyForm::Param(_)) => true,
        (
            TyForm::Record(kinds::RecordOf {
                of: one,
                args: lefts,
            }),
            TyForm::Record(kinds::RecordOf {
                of: other,
                args: rights,
            }),
        ) => one == other && all(lefts, rights),
        (
            TyForm::Enum(kinds::Enum {
                of: one,
                args: lefts,
                held: _,
            }),
            TyForm::Enum(kinds::Enum {
                of: other,
                args: rights,
                held: _,
            }),
        ) => one == other && all(lefts, rights),
        (TyForm::Met(kinds::Met(one)), TyForm::Met(kinds::Met(other))) => {
            match (&one[..], &other[..]) {
                ([(one, lefts)], [(other, rights)]) => one == other && all(lefts, rights),
                _ => a == b,
            }
        }
        (TyForm::Listed(left), TyForm::Listed(right)) if left.kind == right.kind => {
            overlap(types, left.of, right.of)
        }
        (TyForm::Optional(kinds::Optional(left)), TyForm::Optional(kinds::Optional(right))) => {
            overlap(types, *left, *right)
        }
        (
            TyForm::Map(kinds::Map {
                key: left_key,
                value: left,
            }),
            TyForm::Map(kinds::Map {
                key: right_key,
                value: right,
            }),
        ) => overlap(types, *left_key, *right_key) && overlap(types, *left, *right),
        (TyForm::Tuple(kinds::Tuple(left)), TyForm::Tuple(kinds::Tuple(right))) => all(left, right),
        _ => a == b,
    }
}

/// The one of `found`, none where it is empty, or the first two where two
/// would both answer, which the reader refuses naming both.
///
/// # Errors
/// The first two of `found`.
pub fn one<T>(found: impl IntoIterator<Item = T>) -> Result<Option<T>, (T, T)> {
    let mut each = found.into_iter();
    let Some(first) = each.next() else {
        return Ok(None);
    };
    match each.next() {
        Some(second) => Err((first, second)),
        None => Ok(Some(first)),
    }
}

/// The provisions a value of an interface was made from: for each
/// interface it is read as, and each one those include, the one provision
/// its provider states of it. Only the relation between types makes one,
/// as it reads a provider's value as an interface's.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct Provisions(Box<[(InterfaceId, ProvisionId)]>);

impl Provisions {
    /// `each`, one provision for each interface.
    pub(super) fn new(mut each: Vec<(InterfaceId, ProvisionId)>) -> Provisions {
        each.sort_unstable();
        each.dedup();
        Provisions(each.into())
    }

    /// Each of them, in the order of their interfaces.
    pub fn each(&self) -> impl Iterator<Item = ProvisionId> + '_ {
        self.0.iter().map(|(_, provision)| *provision)
    }

    /// Each definition the provisions state, in the order of its provisions.
    pub fn answers<'s>(&'s self, symbols: &'s Symbols) -> impl Iterator<Item = AnswerId> + 's {
        (self.each())
            .flat_map(|provision| symbols.under::<AnswerId>(provision))
            .copied()
    }
}

impl Signatures<'_> {
    /// The definition `provision` states of `op`, where it states one.
    #[must_use]
    pub fn answer(self, provision: ProvisionId, op: OpId) -> Option<AnswerId> {
        let answers = self.symbols.under::<AnswerId>(provision);
        (answers.iter())
            .find(|answer| self.of(**answer).is_ok_and(|sig| sig.op == op))
            .copied()
    }
}
