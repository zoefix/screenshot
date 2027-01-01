//! Ends work from another thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;
use std::{fmt, mem};

/// Tells everybody who works for something that nobody waits for it any more.
#[derive(Clone, Default)]
pub struct Stop(Arc<State>);

/// Something that happens at the end. It does not any more once this is gone.
pub struct Reminder {
    of: Weak<State>,
    number: u64,
}

type Call = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct State {
    is_over: AtomicBool,
    calls: Mutex<Calls>,
}

#[derive(Default)]
struct Calls {
    last: u64,
    waiting: Vec<(u64, Call)>,
}

impl fmt::Debug for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Stop(is over: {})", self.is_over())
    }
}

impl fmt::Debug for Reminder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Reminder({})", self.number)
    }
}

impl State {
    fn calls(&self) -> MutexGuard<'_, Calls> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Stop {
    pub fn is_over(&self) -> bool {
        self.0.is_over.load(Ordering::SeqCst)
    }

    pub fn end(&self) {
        let waiting = {
            let mut calls = self.0.calls();
            // With the lock, so that nobody comes too late to hear of it.
            self.0.is_over.store(true, Ordering::SeqCst);
            mem::take(&mut calls.waiting)
        };
        waiting.into_iter().for_each(|(_, call)| call());
    }

    /// `call` comes once, on the thread of whoever ends this, and at once if this is over already. It must not take
    /// long.
    pub fn at_the_end(&self, call: impl FnOnce() + Send + 'static) -> Reminder {
        let mut calls = self.0.calls();
        calls.last += 1;
        let number = calls.last;
        if self.is_over() {
            drop(calls);
            call();
        } else {
            calls.waiting.push((number, Box::new(call)));
        }
        Reminder { of: Arc::downgrade(&self.0), number }
    }

    /// One that ends with this one, and can end before.
    pub fn part(&self) -> (Self, Reminder) {
        let part = Self::default();
        let end = part.clone();
        let reminder = self.at_the_end(move || end.end());
        (part, reminder)
    }

    /// Waits for so long, but not longer than this goes on.
    pub fn rest(&self, time: Duration) {
        let (sender, end) = mpsc::channel::<()>();
        let _reminder = self.at_the_end(move || drop(sender));
        let _ = end.recv_timeout(time);
    }
}

impl Drop for Reminder {
    fn drop(&mut self) {
        let Some(state) = self.of.upgrade() else { return };
        let mut calls = state.calls();
        let index = calls.waiting.iter().position(|(number, _)| *number == self.number);
        let call = index.map(|index| calls.waiting.swap_remove(index));
        // Whatever it holds may have something to do as well when it goes.
        drop(calls);
        drop(call);
    }
}

/// Ends something as soon as this is gone, whatever the reason is.
pub struct Ending<'a>(pub &'a Stop);

impl Drop for Ending<'_> {
    fn drop(&mut self) {
        self.0.end();
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_part_ends_with_the_whole_and_not_the_other_way_around() {
        let whole = Stop::default();
        let (part, _reminder) = whole.part();
        let (other, _other_reminder) = whole.part();
        part.end();
        assert!(part.is_over() && !whole.is_over() && !other.is_over());
        whole.end();
        assert!(whole.is_over() && other.is_over());
    }

    #[test]
    fn whoever_waits_hears_of_the_end_once() {
        let stop = Stop::default();
        let (sender, calls) = mpsc::channel();
        let call = |number: u32| {
            let sender = sender.clone();
            move || sender.send(number).unwrap()
        };
        let _first = stop.at_the_end(call(1));
        drop(stop.at_the_end(call(2)));
        assert!(calls.try_recv().is_err());
        stop.end();
        stop.end();
        let _late = stop.at_the_end(call(3));
        drop(sender);
        assert_eq!(calls.iter().collect::<Vec<_>>(), [1, 3]);
    }

    #[test]
    fn nobody_rests_any_longer() {
        let stop = Stop::default();
        let start = Instant::now();
        stop.rest(Duration::from_millis(20));
        assert!(start.elapsed() >= Duration::from_millis(20));
        thread::scope(|scope| {
            scope.spawn(|| stop.rest(Duration::from_secs(600)));
            thread::sleep(Duration::from_millis(20));
            stop.end();
        });
        stop.rest(Duration::from_secs(600));
        assert!(start.elapsed() < Duration::from_secs(60));
    }
}
