//! The parts of a question's tree that enter only once the search holds
//! their guard: each case of a choice, and the conclusion of an implication
//! among the question's own terms. Until a part enters, a literal of its
//! own stands for it, which no theory reads, so none of its terms reaches
//! equality, the simplex or the sequences, and no theory refines one.

use crate::store::sort::TermId;
use crate::theory::Lit;

/// A part of the tree that waits for its guard.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wait {
    /// Where it holds, the part must be the term `part`.
    pub(crate) guard: Lit,
    /// The literal that stands for the part, free until the part enters.
    pub(crate) stands: Lit,
    /// The bool term the part is.
    pub(crate) part: TermId,
}

/// The parts of a question's tree that wait, each until its guard holds in
/// a full assignment.
#[derive(Default)]
pub(crate) struct Waits(Vec<Wait>);

impl Waits {
    /// Notes a part that waits for its guard.
    pub(crate) fn add(&mut self, wait: Wait) {
        self.0.push(wait);
    }

    /// Takes each part whose guard the assignment holds true, by `holds`:
    /// those enter now, and no other part does.
    pub(crate) fn woken(&mut self, holds: impl Fn(Lit) -> bool) -> Vec<Wait> {
        let (woken, waiting) = self.0.drain(..).partition(|wait| holds(wait.guard));
        self.0 = waiting;
        woken
    }
}
