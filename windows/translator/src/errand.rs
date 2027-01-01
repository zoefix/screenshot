//! What somebody has asked for, and what they get to hear while they wait.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use screenshot_reading::Problem;
use screenshot_translation::Answer;

use crate::stop::Stop;

/// How often those who wait hear that the work goes on.
const SIGN: Duration = Duration::from_millis(400);

/// Takes an answer, and the pixels that belong to it.
pub type Say<'a> = &'a (dyn Fn(&Answer, &[u8]) + Sync);

pub struct Errand<'a> {
    id: u32,
    stop: Stop,
    say: Say<'a>,
    told: Mutex<Instant>,
}

impl<'a> Errand<'a> {
    pub fn new(id: u32, say: Say<'a>) -> Self {
        Self { id, stop: Stop::default(), say, told: Mutex::new(Instant::now()) }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn stop(&self) -> &Stop {
        &self.stop
    }

    pub fn say(&self, answer: &Answer) {
        self.show(answer, &[]);
    }

    /// Nobody gets anything any more once they have said that they do not wait.
    pub fn show(&self, answer: &Answer, pixels: &[u8]) {
        if !self.stop.is_over() {
            (self.say)(answer, pixels);
        }
    }

    /// Fails when nobody waits any more. Has to be called again and again, from any thread, because it is also the sign
    /// that the work goes on.
    pub fn go_on(&self) -> Result<(), Problem> {
        if self.stop.is_over() {
            return Err(Problem::Stopped);
        }
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if told.elapsed() >= SIGN {
            *told = Instant::now();
            drop(told);
            self.say(&Answer::Busy { id: self.id });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::thread::sleep;

    use super::*;
    use crate::testing::Notes;

    #[test]
    fn says_that_it_goes_on_until_nobody_waits() {
        let notes = Notes::default();
        let say = notes.say();
        let errand = Errand::new(3, &say);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(1) {
            errand.go_on().unwrap();
            sleep(Duration::from_millis(5));
        }
        assert!(notes.answers().len() >= 2, "at least twice in a second");
        assert!(notes.answers().iter().all(|answer| *answer == Answer::Busy { id: 3 }));
        errand.stop().end();
        assert_eq!(errand.go_on(), Err(Problem::Stopped));
        errand.say(&Answer::Refining { id: 3 });
        assert!(!notes.answers().contains(&Answer::Refining { id: 3 }));
    }
}
