//! When two values are one, and the arms and parts data is compared by.

use std::rc::Rc;

use batsat::Lit;

use crate::facts::Said;
use crate::numbers::{Base, Clash, Edge, Gap, Place, Read};
use crate::read::Reader;
use crate::values::{Form, Giver, Kind, SortId, Val};

/// The operation that reads a whole number as a ratio.
pub(crate) const RATIO: &str = "as a ratio";

impl Reader<'_> {
    /// Whether `value` is at `arm` of its family.
    pub(crate) fn is_at(&mut self, value: Val, arm: usize) -> Lit {
        todo!()
    }

    /// The part `nth` of `value` at `arm`, any value where it is at another:
    /// none where the arm has no such part.
    pub(crate) fn part(&mut self, value: Val, arm: usize, nth: usize) -> Option<Val> {
        todo!()
    }

    /// Whether `a` and `b` are one value.
    pub(crate) fn same(&mut self, a: Val, b: Val) -> Lit {
        todo!()
    }

    fn compared(&mut self, a: Val, b: Val) -> Lit {
        todo!()
    }

    /// The literal that `a` and `b`, which are only compared, are one.
    fn leaf(&mut self, sort: SortId, a: Val, b: Val) -> Lit {
        todo!()
    }

    fn same_data(&mut self, sort: SortId, a: Val, b: Val) -> Lit {
        todo!()
    }

    fn same_list(&mut self, sort: SortId, a: Val, b: Val) -> Lit {
        todo!()
    }

    /// Whether the number `a` is under `b`, both of one sort.
    pub(crate) fn is_under(&mut self, a: Val, b: Val) -> Lit {
        todo!()
    }

    /// The number `value`, by how far it is from one nothing computes.
    pub(crate) fn place(&self, value: Val) -> Place {
        todo!()
    }

    fn moved(&self, value: Val) -> Option<Place> {
        todo!()
    }

    pub(crate) fn is_whole(&self, base: Base) -> bool {
        todo!()
    }

    fn gap(&mut self, read: Read) -> Lit {
        todo!()
    }

    /// Says that what the candidate says of numbers cannot hold.
    pub(crate) fn rule_out(&mut self, clash: Clash) {
        todo!()
    }

    /// The literals one of which holds where the bounds of `line` do not all
    /// hold. Each number on it is bounded by the first, from link to link:
    /// lines that share links are then not each ruled out alone.
    fn unless(&mut self, line: &[Edge]) -> Vec<Lit> {
        todo!()
    }

    /// Says of two whole numbers just so far apart or not, which the
    /// candidate says are not and yet puts so, that one is under the other.
    /// Whether there were any.
    pub(crate) fn tell_apart(&mut self, untold: Vec<(Gap, Lit)>) -> bool {
        todo!()
    }
}
