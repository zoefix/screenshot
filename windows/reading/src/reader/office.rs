//! Where everybody leaves their pictures, and where the clerk finds out what has happened.

use std::mem;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::message::{Heard, Urgency};
use super::picture::Picture;
use super::program::Launch;
use crate::reading::{Problem, Reading};

/// How long things may take.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// How long the program stays after the last picture. It gives its memory back by ending.
    pub rest: Duration,
    /// Without a sign of life, while the user waits.
    pub wish: Duration,
    /// The same in the background, where all other programs come first.
    pub background: Duration,
    /// After nobody has waited any more.
    pub farewell: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            rest: Duration::from_secs(10),
            wish: Duration::from_secs(60),
            background: Duration::from_secs(600),
            farewell: Duration::from_secs(5),
        }
    }
}

/// Gets the answer, on the thread of the clerk.
pub type Then = Box<dyn FnOnce(Result<Reading, Problem>) + Send>;

/// A picture that somebody has left.
pub struct Job {
    pub id: u32,
    pub urgency: Urgency,
    pub picture: Arc<Picture>,
    /// None when nobody waits any more.
    pub then: Option<Then>,
    /// A program has ended while it was reading this one.
    pub is_second_try: bool,
}

impl Job {
    pub fn finish(self, result: Result<Reading, Problem>) {
        if let Some(then) = self.then {
            then(result);
        }
    }
}

/// What the clerk has to know.
#[derive(Default)]
pub struct Counter {
    pub last: u32,
    pub jobs: Vec<Job>,
    /// Those that nobody waits for any more.
    pub unwanted: Vec<u32>,
    /// What the programs have said. Each has a number.
    pub heard: Vec<(u32, Heard)>,
    /// Somebody is about to come, so the program should be there.
    pub is_expecting: bool,
    pub is_closing: bool,
    /// There is a clerk, who looks at all of this.
    pub has_clerk: bool,
}

/// What has happened since somebody looked last.
pub struct News {
    pub unwanted: Vec<u32>,
    pub heard: Vec<(u32, Heard)>,
    pub is_expecting: bool,
    pub is_closing: bool,
}

pub struct Office {
    pub launch: Box<dyn Launch>,
    pub limits: Limits,
    counter: Mutex<Counter>,
    /// Rings whenever something has happened.
    pub bell: Condvar,
}

impl Counter {
    /// The next one: what the user waits for first, then small pictures before large ones, and then in the order in
    /// which they came.
    pub fn next_job(&mut self) -> Option<Job> {
        let jobs = self.jobs.iter().enumerate();
        let next = jobs.min_by_key(|(_, job)| (job.urgency, job.picture.content(), job.id)).map(|(index, _)| index);
        next.map(|index| self.jobs.remove(index))
    }

    /// One that still waits.
    pub fn take(&mut self, id: u32) -> Option<Job> {
        let index = self.jobs.iter().position(|job| job.id == id);
        index.map(|index| self.jobs.remove(index))
    }

    pub fn has_wish(&self) -> bool {
        self.jobs.iter().any(|job| job.urgency == Urgency::Wish)
    }

    pub fn has_news(&self) -> bool {
        !self.unwanted.is_empty() || !self.heard.is_empty() || self.is_expecting || self.is_closing
    }

    pub fn news(&mut self) -> News {
        News {
            unwanted: mem::take(&mut self.unwanted),
            heard: mem::take(&mut self.heard),
            is_expecting: mem::take(&mut self.is_expecting),
            is_closing: mem::take(&mut self.is_closing),
        }
    }
}

impl Office {
    pub fn new(launch: Box<dyn Launch>, limits: Limits) -> Self {
        Self { launch, limits, counter: Mutex::default(), bell: Condvar::new() }
    }

    pub fn counter(&self) -> MutexGuard<'_, Counter> {
        self.counter.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Without a sign of life.
    pub fn patience(&self, urgency: Urgency) -> Duration {
        match urgency {
            Urgency::Wish => self.limits.wish,
            Urgency::Background => self.limits.background,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_comes_first_and_then_what_is_small() {
        let mut counter = Counter::default();
        let jobs = [(Urgency::Background, 1), (Urgency::Wish, 30), (Urgency::Wish, 10), (Urgency::Wish, 30)];
        for (id, (urgency, width)) in (1..).zip(jobs) {
            let picture = Picture::new(width, 1, 1.0, vec![0; width as usize * 4]).unwrap().into();
            counter.jobs.push(Job { id, urgency, picture, then: None, is_second_try: false });
        }
        assert!(counter.has_wish());
        let order: Vec<u32> = std::iter::from_fn(|| counter.next_job()).map(|job| job.id).collect();
        assert_eq!(order, [3, 2, 4, 1]);
        assert!(!counter.has_wish());
    }

    #[test]
    fn news_are_told_once() {
        let mut counter = Counter { unwanted: vec![7], is_expecting: true, ..Counter::default() };
        assert!(counter.has_news());
        let news = counter.news();
        assert!(news.unwanted == [7] && news.is_expecting && !news.is_closing && news.heard.is_empty());
        assert!(!counter.has_news());
    }
}
