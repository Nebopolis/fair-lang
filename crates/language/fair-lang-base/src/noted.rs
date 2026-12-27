//! Values the readers of a finished table note beside it.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::id::Id;
use crate::{Diagnosed, Diags};

/// How many rows there are. The last alone has more places than memory holds.
const ROWS: usize = 40;

/// Values that readers add to a table no one builds any more, each once, named by an [`Id`] that
/// no arena gives. A value stays at its place, so one reader holds it while another adds its own.
#[derive(Debug)]
pub struct Noted<T> {
    /// Rows of 1, 2, 4 and so on places, each made when its first value comes.
    rows: [OnceLock<Box<[OnceLock<T>]>>; ROWS],
    ids: Mutex<BTreeMap<T, Id<T>>>,
}

/// The row of the value noted `nth`, and its place there.
const fn place(nth: usize) -> (usize, usize) {
    let at = nth.saturating_add(1);
    let row = at.ilog2() as usize;
    (row, at - (1 << row))
}

impl<T> Noted<T> {
    /// The value `id` names, none where an arena gave the id.
    #[must_use]
    pub fn get(&self, id: Id<T>) -> Option<&T> {
        let (row, at) = place(id.noted()?);
        self.rows.get(row)?.get()?.get(at)?.get()
    }
}

impl<T> Noted<T> {
    /// Whether none is noted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows[0].get().is_none()
    }
}

impl<T: Ord + Clone> Noted<T> {
    /// The id of `value`, where it is noted.
    #[must_use]
    pub fn known(&self, value: &T) -> Option<Id<T>> {
        let ids = self.ids.lock().unwrap_or_else(PoisonError::into_inner);
        ids.get(value).copied()
    }

    /// The id that reads `value`, noted now where it was not.
    ///
    /// # Panics
    /// There are more values than memory holds.
    pub fn note(&self, value: T) -> Id<T> {
        let mut ids = self.ids.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = ids.get(&value) {
            return *known;
        }
        let nth = ids.len();
        let (row, at) = place(nth);
        let places =
            self.rows[row].get_or_init(|| (0..1 << row).map(|_| OnceLock::new()).collect());
        places[at].get_or_init(|| value.clone());
        let id = Id::of_noted(nth);
        ids.insert(value, id);
        id
    }
}

impl<T> Default for Noted<T> {
    fn default() -> Noted<T> {
        Noted {
            rows: [const { OnceLock::new() }; ROWS],
            ids: Mutex::new(BTreeMap::new()),
        }
    }
}

// A copy names each value by the id it had.
impl<T: Clone> Clone for Noted<T> {
    fn clone(&self) -> Noted<T> {
        let ids = self.ids.lock().unwrap_or_else(PoisonError::into_inner);
        Noted {
            rows: self.rows.clone(),
            ids: Mutex::new(ids.clone()),
        }
    }
}

// What a reader makes of a table's values holds no diagnostic the table does not.
impl<T> Diagnosed for Noted<T> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::Noted;
    use crate::Arena;

    #[test]
    fn a_value_is_noted_once_and_reads_back_by_its_id() {
        let noted = Noted::default();
        let ids: Vec<_> = (0..100).map(|n| noted.note(n)).collect();
        assert!((0..100).all(|n| noted.note(n) == ids[n]));
        assert!((0..100).all(|n| noted.get(ids[n]) == Some(&n)));
        assert_eq!(noted.known(&40), Some(ids[40]));
        assert_eq!(noted.known(&100), None);
    }

    #[test]
    fn an_id_an_arena_gave_names_nothing_noted() {
        let (mut arena, noted) = (Arena::new(), Noted::default());
        let (built, added) = (arena.alloc(7), noted.note(7));
        assert_ne!(built, added);
        assert_eq!(noted.get(built), None);
        assert!(!arena.holds(added));
    }

    #[test]
    fn a_copy_reads_each_value_by_the_id_it_had() {
        let noted = Noted::default();
        let ids: Vec<_> = (0..9).map(|n| noted.note(n)).collect();
        let copy = noted.clone();
        assert!((0..9).all(|n| copy.get(ids[n]) == Some(&n)));
        assert_eq!(copy.note(3), ids[3]);
    }

    #[test]
    fn readers_side_by_side_are_given_one_id_for_one_value() {
        let noted = Noted::default();
        let each = || (0..200).map(|n| noted.note(n)).collect::<Vec<_>>();
        let (one, other) = thread::scope(|scope| {
            let (one, other) = (scope.spawn(each), scope.spawn(each));
            (one.join().unwrap(), other.join().unwrap())
        });
        assert_eq!(one, other);
        assert!((0..200).all(|n| noted.get(one[n]) == Some(&n)));
    }
}
