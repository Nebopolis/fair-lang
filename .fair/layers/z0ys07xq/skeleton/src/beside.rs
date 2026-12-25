//! Work done side by side, each piece alone.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

/// What `with` gives of each of `items`, in their order, `at_once` at a time.
pub fn side_by_side<T: Sync, R: Send>(
    items: &[T],
    at_once: NonZeroUsize,
    with: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    todo!()
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::side_by_side;

    #[test]
    fn each_piece_is_given_in_the_order_of_its_item() {
        todo!()
    }
}
