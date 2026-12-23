//! The language walks of what fields are built of: `Diagnosed`, `MapParts`,
//! and `Parts<Id<T>>` on text. Each container is listed once, under the macro
//! of its shape, which writes every walk for it, and each leaf once, in one
//! list that writes every walk's empty impl.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::num::{NonZeroI128, NonZeroU32, NonZeroU64};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use fair_base::{
    CitedText, CodeKind, CommitId, Decimal, DeclaredCode, DesignPath, Digest, Digits, FolderPath,
    InDeliverable, Leaf, Name, NodeKey, NodePath, OutOfRange, PartKey, Parts, RepoDir, RepoEntry,
    RepoPath, SentWords, Severity, Sign, Text, Weight,
};

use crate::{Diagnosed, Diags, Id, MapParts};

/// Types of std and `fair-base` that hold no diagnostic and no carried part:
/// every walk gives nothing, and a map keeps the value.
macro_rules! leaves {
    ($($leaf:ty),* $(,)?) => {$(
        impl Diagnosed for $leaf {
            fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
        }

        impl<W, M: ?Sized, E> MapParts<W, M, E> for $leaf {
            type Out = $leaf;

            fn try_map_parts(&self, _: &mut M) -> Result<$leaf, E> {
                Ok(self.clone())
            }
        }
    )*};
}

leaves!(
    (),
    bool,
    char,
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    NonZeroU32,
    NonZeroU64,
    NonZeroI128,
    PathBuf,
    CodeKind,
    CommitId,
    Decimal,
    DeclaredCode,
    DesignPath,
    Digest,
    Digits,
    FolderPath,
    InDeliverable,
    Name,
    NodeKey,
    NodePath,
    OutOfRange,
    PartKey,
    RepoDir,
    RepoEntry,
    RepoPath,
    SentWords,
    Severity,
    Sign,
    Weight,
);

/// Cited text holds no diagnostics of its own and keeps its value across maps.
impl<R> Diagnosed for CitedText<R> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl<W, M: ?Sized, E, R: Clone> MapParts<W, M, E> for CitedText<R> {
    type Out = CitedText<R>;

    fn try_map_parts(&self, _: &mut M) -> Result<CitedText<R>, E> {
        Ok(self.clone())
    }
}

/// A counter holds no diagnostic, and a value that holds one is cloned whole,
/// so it has no map of its own.
impl Diagnosed for AtomicU64 {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

/// Text holds no diagnostic and no table's id; a map keeps the text its row
/// names as it is. `str` has no size, so its row's is its box's.
macro_rules! texts {
    ($($text:ty, maps $kept:ty;)*) => {$(
        impl Diagnosed for $text {
            fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
        }

        impl<T> Parts<Id<T>> for $text {
            fn parts(&self, _: &mut dyn FnMut(Id<T>)) {}
        }

        impl<W, M: ?Sized, E> MapParts<W, M, E> for $kept {
            type Out = $kept;

            fn try_map_parts(&self, _: &mut M) -> Result<$kept, E> {
                Ok(self.clone())
            }
        }
    )*};
}

texts! {
    str, maps Box<str>;
    String, maps String;
    Cow<'static, str>, maps Cow<'static, str>;
}

/// Containers that hold one value behind a pointer: each walk is the held
/// value's, and a map carries it into a new pointer.
macro_rules! holders {
    ($($holder:ident),* $(,)?) => {$(
        impl<T: Diagnosed + ?Sized> Diagnosed for $holder<T> {
            fn diags<'a>(&'a self, into: &mut Diags<'a>) {
                (**self).diags(into);
            }
        }

        impl<W, M: ?Sized, E, T: MapParts<W, M, E>> MapParts<W, M, E> for $holder<T> {
            type Out = $holder<T::Out>;

            fn try_map_parts(&self, by: &mut M) -> Result<Self::Out, E> {
                (**self).try_map_parts(by).map($holder::new)
            }
        }
    )*};
}

holders!(Box, Arc);

/// A reference names a value outside the one walked: each walk is the
/// value's, and a map keeps the reference, which only text may be behind.
impl<T: Diagnosed + ?Sized> Diagnosed for &T {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        (**self).diags(into);
    }
}
impl<'r, W, M: ?Sized, E, T: Text + ?Sized> MapParts<W, M, E> for &'r T {
    type Out = &'r T;

    fn try_map_parts(&self, _: &mut M) -> Result<&'r T, E> {
        Ok(*self)
    }
}

/// Containers of a run of values: each walk goes through the run in order,
/// and a map rebuilds the run its row names.
macro_rules! runs {
    (@collect $run:ident, $by:ident) => {
        $run.iter().map(|held| held.try_map_parts($by)).collect()
    };
    (@transpose $run:ident, $by:ident) => {
        $run.as_ref().map(|held| held.try_map_parts($by)).transpose()
    };
    ($($held:ident => $run:ty, maps $mapped:ty => $out:ty, by $how:ident $(where $bound:path)?;)*) => {$(
        impl<$held: Diagnosed> Diagnosed for $run {
            fn diags<'a>(&'a self, into: &mut Diags<'a>) {
                for part in self.iter() {
                    part.diags(into);
                }
            }
        }

        impl<W, M: ?Sized, E, $held: MapParts<W, M, E>> MapParts<W, M, E> for $mapped
        where
            $($held::Out: $bound,)?
        {
            type Out = $out;

            fn try_map_parts(&self, by: &mut M) -> Result<Self::Out, E> {
                runs!(@$how self, by)
            }
        }
    )*};
}

runs! {
    T => [T], maps Box<[T]> => Box<[T::Out]>, by collect;
    T => Vec<T>, maps Vec<T> => Vec<T::Out>, by collect;
    T => Option<T>, maps Option<T> => Option<T::Out>, by transpose;
    T => BTreeSet<T>, maps BTreeSet<T> => BTreeSet<T::Out>, by collect where Ord;
}

/// An array holds a fixed run: each walk goes through it in order, and a
/// map keeps an array of leaves.
impl<T: Diagnosed, const N: usize> Diagnosed for [T; N] {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        self.as_slice().diags(into);
    }
}
impl<W, M: ?Sized, E, T: Leaf + Clone, const N: usize> MapParts<W, M, E> for [T; N] {
    type Out = [T; N];

    fn try_map_parts(&self, _: &mut M) -> Result<[T; N], E> {
        Ok(self.clone())
    }
}

impl<K: Diagnosed, V: Diagnosed> Diagnosed for BTreeMap<K, V> {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        for (key, part) in self {
            key.diags(into);
            part.diags(into);
        }
    }
}
impl<W, M: ?Sized, E, K: MapParts<W, M, E>, V: MapParts<W, M, E>> MapParts<W, M, E>
    for BTreeMap<K, V>
where
    K::Out: Ord,
{
    type Out = BTreeMap<K::Out, V::Out>;

    fn try_map_parts(&self, by: &mut M) -> Result<Self::Out, E> {
        (self.iter())
            .map(|(key, value)| Ok((key.try_map_parts(by)?, value.try_map_parts(by)?)))
            .collect()
    }
}

impl<T: Diagnosed, F: Diagnosed> Diagnosed for Result<T, F> {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        match self {
            Ok(part) => part.diags(into),
            Err(part) => part.diags(into),
        }
    }
}
impl<W, M: ?Sized, E, T: MapParts<W, M, E>, F: MapParts<W, M, E>> MapParts<W, M, E>
    for Result<T, F>
{
    type Out = Result<T::Out, F::Out>;

    fn try_map_parts(&self, by: &mut M) -> Result<Self::Out, E> {
        Ok(match self {
            Ok(held) => Ok(held.try_map_parts(by)?),
            Err(held) => Err(held.try_map_parts(by)?),
        })
    }
}

/// Tuples: each walk goes through the fields in order.
macro_rules! tuples {
    ($(($($field:ident . $at:tt),+)),* $(,)?) => {$(
        impl<$($field: Diagnosed),+> Diagnosed for ($($field,)+) {
            fn diags<'a>(&'a self, into: &mut Diags<'a>) {
                $( self.$at.diags(into); )+
            }
        }

        impl<W, M: ?Sized, E, $($field: MapParts<W, M, E>),+> MapParts<W, M, E> for ($($field,)+) {
            type Out = ($($field::Out,)+);

            fn try_map_parts(&self, by: &mut M) -> Result<Self::Out, E> {
                Ok(($(self.$at.try_map_parts(by)?,)+))
            }
        }
    )*};
}

tuples!((A.0, B.1), (A.0, B.1, C.2));

/// A marker of a type holds nothing of it.
impl<T: ?Sized> Diagnosed for PhantomData<T> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}
impl<W, M: ?Sized, E, T: ?Sized> MapParts<W, M, E> for PhantomData<T> {
    type Out = PhantomData<T>;

    fn try_map_parts(&self, _: &mut M) -> Result<PhantomData<T>, E> {
        Ok(PhantomData)
    }
}

/// An id is a part of its table's kind, which `parts` walks; it holds no
/// diagnostic, whatever its table holds.
impl<T> Diagnosed for Id<T> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}
