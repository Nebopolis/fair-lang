//! Work done side by side, each piece alone.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

/// The stack of each thread, as much as a process's first one gets, so that
/// work goes as deep in either.
const STACK: usize = 8 << 20;

/// How many cores this process may use. Each may run as two threads, and the
/// second slows the first.
#[must_use]
pub fn cores() -> NonZeroUsize {
    let threads = thread::available_parallelism().map_or(1, NonZeroUsize::get);
    NonZeroUsize::new(threads.div_ceil(2)).unwrap_or(NonZeroUsize::MIN)
}

/// The most pieces [`on_each_core`] works on at once, which bounds the memory
/// they take together.
const AT_ONCE: NonZeroUsize = NonZeroUsize::MIN.saturating_add(15);

/// Runs `one` for each number below `count`, one on each core and no more than
/// 16 at once.
pub fn on_each_core(count: usize, one: &(dyn Fn(usize) + Sync)) {
    let each: Vec<usize> = (0..count).collect();
    side_by_side(&each, cores().min(AT_ONCE), |nth| one(*nth));
}

/// What `with` gives of each of `items`, in their order, `at_once` at a time,
/// this thread doing its share.
pub fn side_by_side<T: Sync, R: Send>(
    items: &[T],
    at_once: NonZeroUsize,
    with: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    let work = || {
        loop {
            let nth = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(nth) else {
                break;
            };
            let one = with(item);
            let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
            done.push((nth, one));
        }
    };
    thread::scope(|scope| {
        for _ in 1..at_once.get().min(items.len()) {
            let helper = thread::Builder::new().stack_size(STACK);
            // Where the system gives no more threads, those there are do the work.
            if helper.spawn_scoped(scope, work).is_err() {
                break;
            }
        }
        work();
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
