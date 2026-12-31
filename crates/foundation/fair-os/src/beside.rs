//! Work done side by side, each piece alone.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

/// The stack of each thread, as much as a process's first one gets, so that
/// work goes as deep in either.
const STACK: usize = 8 << 20;

/// How many cores this process may use, and no more than its limit on CPU time
/// lets run at once. Each may run as two threads, and the second slows the
/// first.
#[must_use]
pub fn cores() -> NonZeroUsize {
    let at_once = thread::available_parallelism().unwrap_or(NonZeroUsize::MIN);
    cores_of(threads().unwrap_or(at_once), at_once)
}

/// The cores behind `threads` of the machine, or `at_once` where a limit on
/// this process lets fewer run.
fn cores_of(threads: NonZeroUsize, at_once: NonZeroUsize) -> NonZeroUsize {
    (NonZeroUsize::new(threads.get().div_ceil(2)).unwrap_or(NonZeroUsize::MIN)).min(at_once)
}

/// The threads of the machine that this process may run on. A limit on its CPU
/// time does not count here, as it does in `available_parallelism`.
#[cfg(target_os = "linux")]
fn threads() -> Option<NonZeroUsize> {
    let on = rustix::thread::sched_getaffinity(None).ok()?;
    NonZeroUsize::new(usize::try_from(on.count()).ok()?)
}

#[cfg(not(target_os = "linux"))]
fn threads() -> Option<NonZeroUsize> {
    None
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

    use super::{cores_of, side_by_side};

    #[test]
    fn a_limit_on_the_time_of_a_process_is_in_cores_and_not_in_threads() {
        let cores = |threads, at_once| {
            let [threads, at_once] = [threads, at_once].map(|n| NonZeroUsize::new(n).unwrap());
            cores_of(threads, at_once).get()
        };
        assert_eq!(cores(32, 32), 16);
        assert_eq!(cores(32, 8), 8);
        assert_eq!(cores(1, 1), 1);
    }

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
