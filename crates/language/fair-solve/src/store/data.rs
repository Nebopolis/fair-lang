//! What a value of a data sort is made of.

use super::sort::{BoolS, FinSort, FnSym, held};
use super::value::{DataValue, Value};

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
        self.map(FnSym::held)
    }

    /// The data with each function put as `f` gives it. A tag gives what
    /// it gave, since its result reads no sort `f` changes.
    pub(crate) fn map<'t>(&self, mut f: impl FnMut(FnSym<'s>) -> FnSym<'t>) -> Data<'t> {
        let mut fields =
            |of: &[FnSym<'s>]| -> Vec<FnSym<'t>> { of.iter().map(|g| f(*g)).collect() };
        match self {
            Data::Record(read) => Data::Record(fields(read)),
            Data::Either { tag, variants } => {
                let [no, yes] = variants;
                let (no, yes) = (fields(no), fields(yes));
                Data::Either {
                    tag: FnSym::new(f(tag.untyped()).at, BoolS),
                    variants: [no, yes],
                }
            }
            Data::Tagged { tag, variants } => {
                let variants = variants.iter().map(|one| fields(one)).collect();
                let of = tag.result();
                Data::Tagged {
                    tag: FnSym::new(f(tag.untyped()).at, FinSort::new(of.id, of.size)),
                    variants,
                }
            }
        }
    }

    /// The function that gives a value's variant, where the sort has a tag.
    pub(crate) fn tag(&self) -> Option<FnSym<'s>> {
        match self {
            Data::Record(_) => None,
            Data::Either { tag, .. } => Some(tag.untyped()),
            Data::Tagged { tag, .. } => Some(tag.untyped()),
        }
    }

    /// The tag, where the sort has one, with the value it gives of the
    /// variant at `place`.
    pub(crate) fn tagged(&self, place: usize) -> Option<(FnSym<'s>, Value)> {
        let at = match self {
            Data::Record(_) => return None,
            Data::Either { .. } => Value::Bool(place == 1),
            Data::Tagged { .. } => Value::Fin(u32::try_from(place).ok()?),
        };
        Some((self.tag()?, at))
    }

    /// The functions that read the fields of each variant.
    pub(crate) fn variants(&self) -> &[Vec<FnSym<'s>>] {
        match self {
            Data::Record(fields) => std::slice::from_ref(fields),
            Data::Either { variants, .. } => variants,
            Data::Tagged { variants, .. } => variants,
        }
    }

    /// The fields of the variant at `place`, where it has `given` of them:
    /// none where it has no such variant or another count of fields.
    pub(crate) fn fields_of(&self, place: usize, given: usize) -> Option<&[FnSym<'s>]> {
        let fields = self.variants().get(place)?;
        (fields.len() == given).then_some(fields.as_slice())
    }

    /// What `f` reads of the value `of`: its field, or by the tag its variant. None where
    /// `f` reads neither.
    pub(crate) fn read(&self, f: FnSym<'s>, of: &DataValue) -> Option<Value> {
        let fields = self.fields_of(of.variant, of.fields.len())?;
        let mut held = fields.iter().zip(&of.fields);
        let field = held.find(|(read, _)| **read == f);
        let by_tag = || self.tagged(of.variant).filter(|(tag, _)| *tag == f);
        (field.map(|(_, held)| held.clone())).or_else(|| by_tag().map(|(_, at)| at))
    }

    /// The place of the variant a value is of whose tag gives `tag`, the
    /// one variant of a record.
    pub(crate) fn place(&self, tag: Option<&Value>) -> Option<usize> {
        match (self, tag) {
            (Data::Record(_), None) => Some(0),
            (Data::Either { .. }, Some(Value::Bool(holds))) => Some(usize::from(*holds)),
            (Data::Tagged { variants, .. }, Some(Value::Fin(at))) => {
                usize::try_from(*at).ok().filter(|at| *at < variants.len())
            }
            (Data::Record(_) | Data::Either { .. } | Data::Tagged { .. }, _) => None,
        }
    }
}
