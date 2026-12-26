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
        let digits = n.unsigned_abs().checked_ilog10().map_or(1, |log| log + 1);
        match u8::try_from(digits) {
            Ok(digits) if digits <= MOST_DIGITS => Ok(DigitCase {
                negative: n < 0,
                digits,
            }),
            _ => Err(Unknown::limit(Limit::Digits).into()),
        }
    }
}

impl Decimals {
    /// The int `t` is the decimal text of, where it is one.
    fn text_of<K: Clone + Eq + Hash>(store: &Store<K>, t: TermId) -> Option<TermId> {
        let app = store.app(t)?;
        let Symbol::Decimal(DecimalHead {
            op: DecimalOp::Text,
            ..
        }) = app.head()
        else {
            return None;
        };
        app.args().first().copied()
    }
}

impl Enters for Decimals {
    fn leaf<K: Clone + Eq + Hash>(&mut self, _: &Store<K>, _: TermId) {}

    /// Keeps each application of the decimal text.
    fn applied<K: Clone + Eq + Hash>(&mut self, store: &Store<K>, t: TermId) {
        if Self::text_of(store, t).is_some() && !self.texts.contains(&t) {
            self.texts.push(t);
            self.unstated.push(t);
        }
    }

    /// Each new text's length, and the leaf that the search tries its int
    /// within the digits the theory states first.
    fn axioms<K: Clone + Eq + Hash>(
        &mut self,
        store: &mut Store<K>,
    ) -> crate::answer::Checked<Vec<Axiom>> {
        let mut out = Vec::new();
        for text in std::mem::take(&mut self.unstated) {
            let Some(n) = Self::text_of(store, text) else {
                continue;
            };
            let most = 10i128.pow(u32::from(MOST_DIGITS)) - 1;
            let (low, high) = (store.int(-most), store.int(most));
            let (above, below) = (store.at_most(low, n)?, store.at_most(n, high)?);
            out.push(Axiom::DecimalLength(text));
            out.push(Axiom::DecimalRead(text));
            out.push(Axiom::Either(store.and([above, below])));
        }
        Ok(out)
    }
}

/// The sequences and the ints value a decimal text and its digits.
impl Reads for Decimals {
    fn read<K: Clone + Eq + Hash>(
        &self,
        _: &Reader<'_, K>,
        _: TermId,
    ) -> Option<Result<Value, Unanswered>> {
        None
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
        let mut eval = Eval::new(store, model);
        let mut out = Vec::new();
        for &text in self.texts.iter().filter(|&&text| held.reads().term(text)) {
            let Some(n) = Self::text_of(store, text) else {
                continue;
            };
            let n = eval.value(n)?.as_int().ok_or(Defect::UNREAD)?;
            let case = match DigitCase::of(n) {
                Ok(case) => case,
                // The sequences state a text's length first; an int beyond
                // the cases ends the question once its text is that long,
                // or is no sequence to be made longer.
                Err(beyond) => {
                    let short = held
                        .held(text)?
                        .as_seq()
                        .is_some_and(|digits| digits.len() <= usize::from(MOST_DIGITS));
                    if short {
                        continue;
                    }
                    return Err(beyond);
                }
            };
            if self.stated.contains(&(text, case)) || eval.value(text)? == held.held(text)? {
                continue;
            }
            out.push((text, case));
        }
        Ok(out)
    }

    /// The text stated by its digits in its case: one
    /// [`Axiom::DecimalDigits`].
    fn lemmas<K: Clone + Eq + Hash>(
        &mut self,
        _: &mut Store<K>,
        differs: (TermId, DigitCase),
    ) -> Result<Vec<Axiom>, Unanswered> {
        let (text, case) = differs;
        Ok(if self.stated.insert((text, case)) {
            vec![Axiom::DecimalDigits { text, case }]
        } else {
            Vec::new()
        })
    }
}
