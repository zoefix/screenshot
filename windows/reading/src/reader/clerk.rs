//! Looks after the program that reads, and after everybody who waits for it. There is a clerk only for as long as there
//! is something to do, and the program stays no longer than that.

use std::mem;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use super::message::{Heard, Request, Urgency};
use super::office::{Job, Office};
use super::program::Program;
use crate::reading::Problem;

pub struct Clerk {
    office: Arc<Office>,
    program: Option<Box<dyn Program>>,
    /// How many there have been. What the ones before this one still say does not count.
    programs: u32,
    current: Option<Current>,
    /// Since when there is nothing to do.
    idle: Instant,
    /// Everybody has gone home, so there is nothing to wait for either.
    is_closed: bool,
}

/// The picture that the program is reading.
struct Current {
    job: Job,
    /// The last sign of life.
    heard: Instant,
    /// When the program was told to stop.
    stopped: Option<Instant>,
    /// For something more urgent, and then it is the turn of this one again.
    makes_way: bool,
}

impl Current {
    fn can_make_way(&self) -> bool {
        self.job.urgency == Urgency::Background && self.stopped.is_none()
    }
}

impl Clerk {
    pub fn new(office: Arc<Office>) -> Self {
        Self { office, program: None, programs: 0, current: None, idle: Instant::now(), is_closed: false }
    }

    /// Until nobody has wanted anything for a while.
    pub fn work(mut self) {
        loop {
            let news = self.office.counter().news();
            for (program, heard) in news.heard {
                if program == self.programs && self.program.is_some() {
                    self.hear(heard);
                }
            }
            news.unwanted.into_iter().for_each(|id| self.let_go(id));
            if news.is_closing {
                self.close();
            }
            self.look_at_the_clock();
            self.go_on(news.is_expecting);
            if !self.wait() {
                return;
            }
        }
    }

    fn hear(&mut self, heard: Heard) {
        match heard {
            Heard::Busy(id) => {
                if let Some(current) = self.current.as_mut().filter(|current| current.job.id == id) {
                    current.heard = Instant::now();
                }
            }
            Heard::Done(id, result) => {
                let Some(current) = self.current.take_if(|current| current.job.id == id) else { return };
                self.idle = Instant::now();
                let (job, makes_way) = (current.job, current.makes_way);
                let size = (job.picture.width(), job.picture.height());
                match result {
                    Err(Problem::Stopped) if makes_way => self.put_back(job),
                    Ok(reading) if (reading.width, reading.height) != size => job.finish(Err(Problem::Failed)),
                    result => job.finish(result),
                }
            }
            Heard::Ended => {
                self.program = None;
                self.idle = Instant::now();
                let Some(Current { mut job, makes_way, .. }) = self.current.take() else { return };
                // It may have been about to end for some other reason. Nobody dies twice by accident.
                if job.is_second_try && !makes_way {
                    return job.finish(Err(Problem::Failed));
                }
                job.is_second_try |= !makes_way;
                self.put_back(job);
            }
        }
    }

    /// To those that wait, unless nobody wants it any more.
    fn put_back(&self, job: Job) {
        if job.then.is_some() {
            self.office.counter().jobs.push(job);
        }
    }

    fn let_go(&mut self, id: u32) {
        let waiting = self.office.counter().take(id);
        if let Some(job) = waiting {
            return job.finish(Err(Problem::Stopped));
        }
        if let Some(current) = self.current.as_mut().filter(|current| current.job.id == id) {
            if let Some(then) = current.job.then.take() {
                then(Err(Problem::Stopped));
            }
            self.stop();
        }
    }

    /// The program stops in the middle, and is ready for the next picture soon.
    fn stop(&mut self) {
        if let (Some(current), Some(program)) = (&mut self.current, &self.program)
            && current.stopped.is_none()
        {
            current.stopped = Some(Instant::now());
            program.say(Request::Stop { id: current.job.id }, None);
        }
    }

    fn close(&mut self) {
        self.program = None;
        self.idle = Instant::now();
        self.is_closed = true;
        let waiting = mem::take(&mut self.office.counter().jobs);
        let current = self.current.take().map(|current| current.job);
        current.into_iter().chain(waiting).for_each(|job| job.finish(Err(Problem::Stopped)));
    }

    /// When something has to happen although nobody has said a word.
    fn deadline(&self) -> Instant {
        match &self.current {
            Some(Current { stopped: Some(time), .. }) => *time + self.office.limits.farewell,
            Some(current) => current.heard + self.office.patience(current.job.urgency),
            None if self.is_closed => self.idle,
            None => self.idle + self.office.limits.rest,
        }
    }

    /// Ends a program that hangs, or that does not stop when it should.
    fn look_at_the_clock(&mut self) {
        if Instant::now() < self.deadline() {
            return;
        }
        let Some(Current { job, makes_way, .. }) = self.current.take() else { return };
        self.program = None;
        self.idle = Instant::now();
        if makes_way { self.put_back(job) } else { job.finish(Err(Problem::Late)) }
    }

    /// Takes the next picture as soon as the program has time for it.
    fn go_on(&mut self, is_expecting: bool) {
        if let Some(current) = &mut self.current {
            if current.can_make_way() && self.office.counter().has_wish() {
                current.makes_way = true;
                self.stop();
            }
            return;
        }
        while self.current.is_none() {
            let next = self.office.counter().next_job();
            let Some(job) = next else { break };
            self.start(job);
        }
        if is_expecting && self.current.is_none() && self.has_program() {
            (self.idle, self.is_closed) = (Instant::now(), false);
        }
    }

    fn start(&mut self, job: Job) {
        (self.idle, self.is_closed) = (Instant::now(), false);
        if !self.has_program() {
            return job.finish(Err(Problem::Failed));
        }
        if let Some(program) = &self.program {
            let (width, height, scale) = (job.picture.width(), job.picture.height(), job.picture.scale());
            let request = Request::Read { id: job.id, width, height, scale, urgency: job.urgency };
            program.say(request, Some(Arc::clone(&job.picture)));
            self.current = Some(Current { job, heard: Instant::now(), stopped: None, makes_way: false });
        }
    }

    /// Starts one if need be.
    fn has_program(&mut self) -> bool {
        if self.program.is_none() {
            self.programs += 1;
            let (office, number) = (Arc::clone(&self.office), self.programs);
            let tell = move |heard| {
                office.counter().heard.push((number, heard));
                office.bell.notify_one();
            };
            self.program = self.office.launch.launch(Box::new(tell)).ok();
        }
        self.program.is_some()
    }

    /// Until something has happened. False when nobody has wanted anything for a while, and from then on there is no
    /// clerk.
    fn wait(&self) -> bool {
        let mut counter = self.office.counter();
        loop {
            let has_work = match &self.current {
                Some(current) => current.can_make_way() && counter.has_wish(),
                None => !counter.jobs.is_empty(),
            };
            if has_work || counter.has_news() {
                return true;
            }
            let left = self.deadline().saturating_duration_since(Instant::now());
            if left.is_zero() {
                // Nobody can come between this decision and the end, because that takes the same lock.
                counter.has_clerk = self.current.is_some();
                return counter.has_clerk;
            }
            counter = self.office.bell.wait_timeout(counter, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}
