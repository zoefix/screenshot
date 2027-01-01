//! Long work on several threads, for somebody who wants to hear that it goes on, and may stop waiting.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use screenshot_image::parallel;
use screenshot_reading::Problem;
use screenshot_translation::GoOn;

/// How often somebody hears that the work goes on.
const BEAT: Duration = Duration::from_millis(25);
/// So many things are worth a thread.
const SHARE: usize = 2;

/// Does something that cannot be interrupted. When nobody waits for it any more, its result is lost.
pub(crate) fn meanwhile<T: Send>(go_on: GoOn<'_>, work: impl FnOnce() -> T + Send) -> Result<T, Problem> {
    thread::scope(|scope| {
        let (sender, results) = mpsc::channel();
        let worker = scope.spawn(move || {
            let _ = sender.send(work());
        });
        let mut heard = go_on();
        loop {
            match results.recv_timeout(BEAT) {
                Ok(result) => return heard.map(|()| result),
                Err(RecvTimeoutError::Timeout) => heard = heard.and_then(|()| go_on()),
                Err(RecvTimeoutError::Disconnected) => {
                    // Whatever went wrong there has to end this work and nothing else.
                    let _ = worker.join();
                    return Err(Problem::Failed);
                }
            }
        }
    })
}

/// Does the same with everything in a list, on as many threads as that is worth. The results have the same order.
pub(crate) fn each<T: Sync, R: Send>(
    go_on: GoOn<'_>,
    list: &[T],
    work: impl Fn(&T) -> R + Sync,
) -> Result<Vec<R>, Problem> {
    let (results, problem) = (Mutex::new(Vec::with_capacity(list.len())), OnceLock::new());
    let (done, stopped, work) = (&results, &problem, &work);
    parallel::for_each(parallel::workers(list.len(), SHARE), list.iter().enumerate(), || {
        move |(index, thing): (usize, &T)| {
            if stopped.get().is_some() {
                return;
            }
            match go_on() {
                Ok(()) => {
                    let result = work(thing);
                    held(done).push((index, result));
                }
                Err(problem) => {
                    let _ = stopped.set(problem);
                }
            }
        }
    });
    if let Some(problem) = problem.into_inner() {
        return Err(problem);
    }
    let mut results = results.into_inner().unwrap_or_else(PoisonError::into_inner);
    results.sort_unstable_by_key(|(index, _)| *index);
    Ok(results.into_iter().map(|(_, result)| result).collect())
}

/// What is in there is complete at any time, even if somebody has failed while they had it.
pub(crate) fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn results_are_in_the_order_of_the_list() {
        let list: Vec<usize> = (0..100).collect();
        assert_eq!(each(&|| Ok(()), &list, |number| number * 2), Ok((0..200).step_by(2).collect()));
        assert_eq!(each(&|| Ok(()), &[], |number: &usize| *number), Ok(Vec::new()));
    }

    #[test]
    fn nothing_begins_when_nobody_waits_any_more() {
        let (calls, begun) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let go_on = || if calls.fetch_add(1, Ordering::Relaxed) < 10 { Ok(()) } else { Err(Problem::Stopped) };
        let result = each(&go_on, &[(); 1000], |()| begun.fetch_add(1, Ordering::Relaxed));
        assert_eq!(result.err(), Some(Problem::Stopped));
        assert_eq!(begun.load(Ordering::Relaxed), 10);
    }

    #[test]
    fn says_that_long_work_goes_on() {
        let calls = AtomicUsize::new(0);
        let go_on = || {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok(())
        };
        let slow = || {
            thread::sleep(8 * BEAT);
            7
        };
        assert_eq!(meanwhile(&go_on, slow), Ok(7));
        assert!(calls.load(Ordering::Relaxed) >= 3);
        assert_eq!(meanwhile(&|| Err(Problem::Stopped), || 7), Err(Problem::Stopped));
    }
}
