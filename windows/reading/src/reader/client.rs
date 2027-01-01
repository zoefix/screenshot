//! Has pictures read, for anybody and from any thread.

use std::path::Path;
use std::sync::{Arc, MutexGuard};
use std::{fmt, mem, thread};

use super::clerk::Clerk;
use super::message::Urgency;
use super::office::{Counter, Job, Limits, Office};
use super::picture::Picture;
use super::program::{Beside, Launch};
use crate::reading::{Problem, Reading};

/// One program reads everything, one picture after the other, and ends ten seconds after the last one. Until then
/// nothing but this stays in memory.
#[derive(Clone)]
pub struct Client {
    office: Arc<Office>,
}

/// Stands for a picture that was handed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket(u32);

impl fmt::Debug for Client {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Client").finish_non_exhaustive()
    }
}

impl Default for Client {
    fn default() -> Self {
        Self::with(Box::new(Beside::default()), Limits::default())
    }
}

impl Client {
    /// For a program that is somewhere else than next to this one.
    pub fn at(path: &Path) -> Self {
        Self::with(Box::new(Beside { path: Some(path.to_owned()) }), Limits::default())
    }

    pub(super) fn with(launch: Box<dyn Launch>, limits: Limits) -> Self {
        Self { office: Arc::new(Office::new(launch, limits)) }
    }

    /// What the user waits for comes before everything else, and small pictures before large ones. `then` gets the
    /// answer on another thread, always and only once. The picture stays in memory until then, so whoever has many of
    /// them hands in one after the other.
    pub fn read(
        &self,
        picture: Picture,
        urgency: Urgency,
        then: impl FnOnce(Result<Reading, Problem>) + Send + 'static,
    ) -> Ticket {
        let mut counter = self.office.counter();
        counter.last = counter.last.wrapping_add(1);
        let (id, picture) = (counter.last, Arc::new(picture));
        counter.jobs.push(Job { id, urgency, picture, then: Some(Box::new(then)), is_second_try: false });
        self.call(counter);
        Ticket(id)
    }

    /// Nobody waits for this one any more. Whoever has asked for it hears that, unless the answer was there already.
    pub fn stop(&self, ticket: Ticket) {
        let mut counter = self.office.counter();
        if counter.has_clerk {
            counter.unwanted.push(ticket.0);
            self.office.bell.notify_one();
        }
    }

    /// Somebody is about to ask, and meanwhile the program can get ready.
    pub fn prepare(&self) {
        let mut counter = self.office.counter();
        counter.is_expecting = true;
        self.call(counter);
    }

    /// Ends the program, whatever it is doing. Those who still wait hear that.
    pub fn close(&self) {
        let mut counter = self.office.counter();
        if counter.has_clerk {
            counter.is_closing = true;
            self.office.bell.notify_one();
        }
    }

    /// Makes sure that somebody looks at what there is to do.
    fn call(&self, mut counter: MutexGuard<'_, Counter>) {
        if !counter.has_clerk {
            let clerk = Clerk::new(Arc::clone(&self.office));
            let thread = thread::Builder::new().name("reading".into()).spawn(move || clerk.work());
            counter.has_clerk = thread.is_ok();
        }
        if counter.has_clerk {
            self.office.bell.notify_one();
        } else {
            // The system has no room for another thread.
            let jobs = mem::take(&mut counter.jobs);
            drop(counter);
            jobs.into_iter().for_each(|job| job.finish(Err(Problem::Failed)));
        }
    }
}
