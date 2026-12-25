//! What a value of a data sort is made of.

use super::sort::{BoolS, FinSort, FnSym, held};
use super::value::Value;

/// What a value of a data sort is made of: its variants, told apart by a
/// tag where it has more than one. Two values of the sort are one exactly
/// where they are of one variant and each field of it gives one value at
/// both.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Data<'s> {
    /// One variant, with the function that reads each of its fields.
    Record(Vec<FnSym<'s>>),
    /// Two variants told apart by a truth: a value is of the first where
    /// the tag gives false, and of the second where it gives true. `tag`
    /// gives a value's variant, and `variants` the functions that read the
    /// fields of each, in order.
    Either {
        /// Gives a value's variant.
        tag: FnSym<'s, BoolS>,
        /// The functions that read the fields of each variant, in order.
        variants: [Vec<FnSym<'s>>; 2],
    },
    /// Variants told apart by a value of a finite sort with one value for
    /// each: a value is of the variant at place `n` where the tag gives it
    /// the `n`th value of the tag's sort. `tag` gives a value's variant,
    /// and `variants` the functions that read the fields of each, in order.
    Tagged {
        /// Gives a value's variant.
        tag: FnSym<'s, FinSort<'s>>,
        /// The functions that read the fields of each variant, in order.
        variants: Vec<Vec<FnSym<'s>>>,
    },
}

impl<'s> Data<'s> {
    /// The data as the engine holds it.
    pub(crate) fn held(&self) -> held::Data {
        todo!()
    }

    /// The data with each function put as `f` gives it. A tag gives what
    /// it gave, since its result reads no sort `f` changes.
    pub(crate) fn map<'t>(&self, mut f: impl FnMut(FnSym<'s>) -> FnSym<'t>) -> Data<'t> {
        todo!()
    }

    /// The function that gives a value's variant, where the sort has a tag.
    pub(crate) fn tag(&self) -> Option<FnSym<'s>> {
        todo!()
    }

    /// The tag, where the sort has one, with the value it gives of the
    /// variant at `place`.
    pub(crate) fn tagged(&self, place: usize) -> Option<(FnSym<'s>, Value)> {
        todo!()
    }

    /// The functions that read the fields of each variant.
    pub(crate) fn variants(&self) -> &[Vec<FnSym<'s>>] {
        todo!()
    }

    /// The fields of the variant at `place`, where it has `given` of them:
    /// none where it has no such variant or another count of fields.
    pub(crate) fn fields_of(&self, place: usize, given: usize) -> Option<&[FnSym<'s>]> {
        todo!()
    }

    /// The place of the variant a value is of whose tag gives `tag`, the
    /// one variant of a record.
    pub(crate) fn place(&self, tag: Option<&Value>) -> Option<usize> {
        todo!()
    }
}
