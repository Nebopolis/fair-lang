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
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    thread::scope(|scope| {
        for _ in 0..at_once.get().min(items.len()) {
            scope.spawn(|| {
                loop {
                    let nth = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(nth) else {
                        break;
                    };
                    let one = with(item);
                    let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                    done.push((nth, one));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by_key(|(nth, _)| *nth);
    done.into_iter().map(|(_, one)| one).collect()
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::side_by_side;

    #[test]
    fn each_piece_is_given_in_the_order_of_its_item() {
        let items: Vec<usize> = (0..200).collect();
        for at_once in [1, 7, 400] {
            let at_once = NonZeroUsize::new(at_once).unwrap();
            let made = side_by_side(&items, at_once, |item| item * 2);
            assert_eq!(made, items.iter().map(|item| item * 2).collect::<Vec<_>>());
        }
        assert_eq!(
            side_by_side(&[0; 0], NonZeroUsize::MIN, |item| *item),
            [] as [i32; 0]
        );
    }
}
