//! The walks of what fields are built of: `Parts`, `Text` and `Leaf`. Each
//! container is listed once, under the macro of its shape, which writes every
//! walk for it, and each leaf once, in one list that writes every walk's empty
//! impl. So a field type that one walk covers is covered by every walk, and a
//! type of this crate that holds no part says so with `#[derive(Leaf)]`, not
//! here.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::num::{NonZeroI128, NonZeroU32, NonZeroU64};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use crate::{Leaf, Parts, Text};

/// Types of other crates that hold no part and no text: every walk gives
/// nothing.
macro_rules! leaves {
    ($($leaf:ty),* $(,)?) => {$(
        impl Text for $leaf {}
        impl Leaf for $leaf {}

        impl<P> Parts<P> for $leaf {
            fn parts(&self, _: &mut dyn FnMut(P)) {}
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
    fair_form::Ascii<8>,
    AtomicU64,
);

/// Text holds no part, though it may spell an id a field marked text
/// stands for.
macro_rules! texts {
    ($($text:ty),* $(,)?) => {$(
        impl Text for $text {}
    )*};
}

texts!(str, String, Cow<'static, str>);

/// Containers that hold one value behind a pointer: each walk is the held
/// value's.
macro_rules! holders {
    ($($holder:ident),* $(,)?) => {$(
        impl<T: Text + ?Sized> Text for $holder<T> {}
        impl<T: Leaf + ?Sized> Leaf for $holder<T> {}

        impl<P, T: Parts<P> + ?Sized> Parts<P> for $holder<T> {
            fn parts(&self, each: &mut dyn FnMut(P)) {
                (**self).parts(each);
            }
        }
    )*};
}

holders!(Box, Arc);

/// A reference names a value outside the one walked: each walk is the value's.
impl<T: Text + ?Sized> Text for &T {}
impl<T: Leaf + ?Sized> Leaf for &T {}
impl<P, T: Parts<P> + ?Sized> Parts<P> for &T {
    fn parts(&self, each: &mut dyn FnMut(P)) {
        (**self).parts(each);
    }
}

/// Containers of a run of values: each walk goes through the run in order.
macro_rules! runs {
    ($($held:ident => $run:ty;)*) => {$(
        impl<$held: Text> Text for $run {}
        impl<$held: Leaf> Leaf for $run {}

        impl<P, $held: Parts<P>> Parts<P> for $run {
            fn parts(&self, each: &mut dyn FnMut(P)) {
                for held in self.iter() {
                    held.parts(each);
                }
            }
        }
    )*};
}

runs! {
    T => [T];
    T => Vec<T>;
    T => Option<T>;
    T => BTreeSet<T>;
}

/// An array holds a fixed run: each walk goes through it in order.
impl<T: Text, const N: usize> Text for [T; N] {}
impl<T: Leaf, const N: usize> Leaf for [T; N] {}
impl<P, T: Parts<P>, const N: usize> Parts<P> for [T; N] {
    fn parts(&self, each: &mut dyn FnMut(P)) {
        self.as_slice().parts(each);
    }
}

impl<K: Text, V: Text> Text for BTreeMap<K, V> {}
impl<K: Leaf, V: Leaf> Leaf for BTreeMap<K, V> {}
impl<P, K: Parts<P>, V: Parts<P>> Parts<P> for BTreeMap<K, V> {
    fn parts(&self, each: &mut dyn FnMut(P)) {
        for (key, value) in self {
            key.parts(each);
            value.parts(each);
        }
    }
}

impl<T: Text, F: Text> Text for Result<T, F> {}
impl<T: Leaf, F: Leaf> Leaf for Result<T, F> {}
impl<P, T: Parts<P>, F: Parts<P>> Parts<P> for Result<T, F> {
    fn parts(&self, each: &mut dyn FnMut(P)) {
        match self {
            Ok(held) => held.parts(each),
            Err(held) => held.parts(each),
        }
    }
}

/// Tuples: each walk goes through the fields in order.
macro_rules! tuples {
    ($(($($field:ident . $at:tt),+)),* $(,)?) => {$(
        impl<$($field: Text),+> Text for ($($field,)+) {}
        impl<$($field: Leaf),+> Leaf for ($($field,)+) {}

        impl<P, $($field: Parts<P>),+> Parts<P> for ($($field,)+) {
            fn parts(&self, each: &mut dyn FnMut(P)) {
                $( self.$at.parts(each); )+
            }
        }
    )*};
}

tuples!((A.0, B.1), (A.0, B.1, C.2));

/// A marker of a type holds nothing of it.
impl<T: ?Sized> Text for PhantomData<T> {}
impl<T: ?Sized> Leaf for PhantomData<T> {}
impl<P, T: ?Sized> Parts<P> for PhantomData<T> {
    fn parts(&self, _: &mut dyn FnMut(P)) {}
}
