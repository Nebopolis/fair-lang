//! Decimal texts: the text of an int in base ten is its digits. Each
//! decimal text's length is stated up front, from its int's range. For each
//! decimal text the model holds apart from the digits of its int's value,
//! the theory then states the text for the sign and the count of digits
//! that value has: the int is the sum of its digits by their places, each
//! digit is within 0 to 9, the first is not 0 where there are several, and
//! the characters of the text stand at their places, the sign's `-`, then
//! each digit's figure in order. A text is stated once for each sign and
//! count, and an int of more than `MOST_DIGITS` digits ends the question.

use std::collections::BTreeSet;
use std::hash::Hash;

use crate::answer::{Defect, Limit, Unanswered, Unknown};
use crate::axiom::Axiom;
use crate::model::{Eval, Reader, Valuation};
use crate::store::head::{DecimalHead, DecimalOp, Symbol};
use crate::store::sort::TermId;
use crate::store::term::Store;
use crate::store::value::Value;
use crate::theory::{Enters, Reads, Refines};

/// The decimal texts in the tree, and the cases each was stated by.
#[derive(Default)]
pub(crate) struct Decimals {
    /// Each decimal text term in the tree.
    texts: Vec<TermId>,
    /// The facts of the texts that entered since the last ask.
    unstated: Vec<TermId>,
    /// Each text with the case it was stated by, so none is stated twice.
    stated: BTreeSet<(TermId, DigitCase)>,
}

/// A case of an int's digits: its sign and how many digits it has.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct DigitCase {
    /// Whether the int is below 0.
    pub(crate) negative: bool,
    /// How many digits it has, 1 to [`MOST_DIGITS`].
    pub(crate) digits: u8,
}

/// The most digits of an int the arithmetic holds, whose bounds it
/// multiplies: an int of more is out of the range the check computes.
pub(crate) const MOST_DIGITS: u8 = 18;

impl DigitCase {
    /// The case of the int `n`.
    ///
    /// # Errors
    /// `n` has more than [`MOST_DIGITS`] digits.
    fn of(n: i128) -> Result<DigitCase, Unanswered> {
        todo!()
    }
}

impl Decimals {
    /// The int `t` is the decimal text of, where it is one.
    fn text_of<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> Option<TermId> {
        todo!()
    }
}

impl Enters for Decimals {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {
        todo!()
    }

    /// Keeps each application of the decimal text.
    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        todo!()
    }

    /// Each new text's length, and the leaf that the search tries its int
    /// within the digits the theory states first.
    fn axioms<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> crate::answer::Checked<Vec<Axiom>> {
        todo!()
    }
}

/// The sequences and the ints value a decimal text and its digits.
impl Reads for Decimals {
    fn read<K: Clone + Eq + Hash>(
        &self,
        _: &Reader<'_, K>,
        _: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        todo!()
    }
}

impl Refines for Decimals {
    /// A decimal text the model holds apart from its int's digits, with
    /// the case of the int's value there.
    type Differs = (TermId, DigitCase);

    const ENDS: Unanswered = Unanswered::Withheld(Unknown::limit(Limit::Digits));

    /// Each decimal text whose class's value in the model is not the
    /// digits of its int's value there, and whose case is not stated yet.
    fn differs<K: Clone + Eq + Hash>(
        &self,
        store: &Store<K>,
        held: &Reader<'_, K>,
        model: &Valuation,
    ) -> Result<Vec<(TermId, DigitCase)>, Unanswered> {
        todo!()
    }

    /// The text stated by its digits in its case: one
    /// [`Axiom::DecimalDigits`].
    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: (TermId, DigitCase),
    ) -> Result<Vec<Axiom>, Unanswered> {
        todo!()
    }
}
