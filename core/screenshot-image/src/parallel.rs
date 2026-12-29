//! Work split over threads, without a pool: callers are busy for milliseconds and then idle for minutes.

use std::num::NonZero;
use std::sync::{Mutex, PoisonError};
use std::thread;

/// More threads would mostly wait for memory.
const MAX_WORKERS: usize = 8;

/// How many threads to use when each of them should get at least `share` of the work.
pub fn workers(work: usize, share: usize) -> usize {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    (work / share).clamp(1, cores.min(MAX_WORKERS))
}

/// Handles every item, on the calling thread and `workers - 1` others. Whoever is free takes the next one, so slow
/// cores do not hold up fast ones. `start` makes the handler of each thread, which may keep buffers of its own.
pub fn for_each<T, H: FnMut(T)>(workers: usize, items: impl Iterator<Item = T> + Send, start: impl Fn() -> H + Sync) {
    let items = Mutex::new(items);
    let work = || {
        let mut handle = start();
        loop {
            let item = items.lock().unwrap_or_else(PoisonError::into_inner).next();
            let Some(item) = item else { break };
            handle(item);
        }
    };
    let work = &work;
    thread::scope(|scope| {
        for _ in 1..workers {
            scope.spawn(work);
        }
        work();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn handles_every_item_once() {
        for workers in [1, 2, 5] {
            let sum = AtomicUsize::new(0);
            let sum = &sum;
            for_each(workers, 1..=100, || {
                move |item: usize| {
                    sum.fetch_add(item, Ordering::Relaxed);
                }
            });
            assert_eq!(sum.load(Ordering::Relaxed), 5050);
        }
    }

    #[test]
    fn small_work_stays_on_one_thread() {
        assert_eq!(workers(10, 100), 1);
        assert!((1..=MAX_WORKERS).contains(&workers(usize::MAX, 1)));
    }
}
