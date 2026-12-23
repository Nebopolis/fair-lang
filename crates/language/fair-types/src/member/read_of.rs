//! What a member is read of, sealed.

use crate::kind::TyId;

/// What a member is read of.
#[derive(Clone, Copy, Debug)]
pub struct ReadOf<V>(pub(crate) ReadOfKind<V>);

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadOfKind<V> {
    /// The value itself.
    Value,
    /// The value of this record type that a name of a declared value of
    /// the record stands for.
    Named(TyId<V>),
}

impl<V> ReadOf<V> {
    /// What the member is read of, from `value`, the value read: itself,
    /// or what `named` reads it as at the record type a name stands for.
    pub fn of<T>(self, value: T, named: impl FnOnce(T, TyId<V>) -> T) -> T {
        match self.0 {
            ReadOfKind::Value => value,
            ReadOfKind::Named(record) => named(value, record),
        }
    }
}
