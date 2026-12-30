//! What the steps of a run sent. An event a step sends comes to a step of its
//! receiver at any time after, or never. That it comes once, and after each the
//! same machine sent there before it, is what every design allows. A rule that
//! holds however often and in whatever order they come holds. Only one that
//! does not is asked of the runs where each comes once and in turn.

use std::collections::BTreeSet;

use fair_names::symbols::VariantId;
use fair_types::kind::TyId;
use fair_value::{EvalValue, ValueOf};

/// The most events that came to no step yet, where they come in turn: each
/// order is a state of its own, and few waiting show what a race breaks.
const WAITING: usize = 4;

/// An event a step sent: by which machine and to which, among those of the
/// design, and its value, of its type as written.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(super) struct Sent {
    pub(super) by: usize,
    pub(super) to: usize,
    pub(super) ty: TyId,
    pub(super) value: EvalValue,
}

/// What the steps of a run sent.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub(super) struct Mail {
    /// Each that came to no step yet, in the order sent, where they come in
    /// turn.
    waits: Vec<Sent>,
    /// Each sent so far, to the machine it was sent to, where they do not. The value is
    /// before its type, whose number may turn on which goal asked for the type first.
    sent: BTreeSet<(usize, EvalValue, TyId)>,
}

impl Mail {
    /// Adds `sent`, the last one sent, which comes in turn where `is_ordered`:
    /// false where more would wait than runs follow.
    pub(super) fn adds(&mut self, sent: Sent, is_ordered: bool) -> bool {
        if is_ordered {
            self.waits.push(sent);
        } else {
            self.sent.insert((sent.to, sent.value, sent.ty));
        }
        self.waits.len() <= WAITING
    }

    /// Whether something was sent that may come at any time.
    pub(super) fn is_loose(&self) -> bool {
        !self.sent.is_empty()
    }

    /// Each `event` that may come next to the machine `to`.
    pub(super) fn sent_to(&self, to: usize, event: VariantId) -> Vec<EvalValue> {
        let is_event =
            |value: &EvalValue| matches!(value, ValueOf::Variant(of) if of.of() == event);
        let sent = self
            .sent
            .iter()
            .filter(|(one, value, _)| *one == to && is_event(value));
        let mut each: BTreeSet<&EvalValue> = sent.map(|(_, value, _)| value).collect();
        let mut ahead = BTreeSet::new();
        let first = (self.waits.iter()).filter(|one| one.to == to && ahead.insert(one.by));
        each.extend(first.map(|one| &one.value).filter(|value| is_event(value)));
        each.into_iter().cloned().collect()
    }

    /// Notes that `value`, one that may come next, came to the machine `to`.
    pub(super) fn takes(&mut self, to: usize, value: &EvalValue) {
        let mut ahead = BTreeSet::new();
        let mut waits = self.waits.iter();
        let next =
            waits.position(|one| one.to == to && ahead.insert(one.by) && one.value == *value);
        if let Some(next) = next {
            self.waits.remove(next);
        }
    }

    /// The value of each that may still come, with its type.
    pub(super) fn each(&self) -> impl Iterator<Item = (TyId, &EvalValue)> {
        let waits = self.waits.iter().map(|one| (one.ty, &one.value));
        waits.chain(self.sent.iter().map(|(_, value, ty)| (*ty, value)))
    }
}
