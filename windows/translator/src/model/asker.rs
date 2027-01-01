//! Has a model translate the texts of a picture. The core checks everything it says before anybody else gets to see it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use screenshot_translate::{Block, Image, Job, Term};
use screenshot_translation::{ModelProblem, ModelWish};

use super::partner::{Partner, Refusal, Take};
use crate::stop::Stop;

/// With more in one request the first translations come late, and models get careless towards the end.
const MOST_BLOCKS: usize = 120;
const MOST_LETTERS: usize = 6_000;
/// In seconds. Whoever has to wait longer than this decides about it, and so does whoever has waited so many times.
const LONGEST_PAUSE: u32 = 90;
const MOST_PAUSES: u32 = 3;

/// What has come of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdict {
    /// None when there is a translation for every block.
    pub problem: Option<ModelProblem>,
    /// What the model does not accept, by its own words.
    pub refused: Vec<ModelWish>,
    /// It did not accept something of this, and has not said what.
    pub suspected: Vec<ModelWish>,
}

/// What happens while somebody is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// Nothing is asked for so many seconds.
    Waiting(u32),
    /// That is over.
    GoingOn,
}

pub struct Asker<'a> {
    pub partner: &'a dyn Partner,
    pub target: &'a str,
    pub glossary: &'a [Term],
    /// What the model is known not to accept.
    pub without: &'a [ModelWish],
    pub stop: &'a Stop,
    pub tell: &'a (dyn Fn(Told) + Sync),
}

/// What all requests of a translation have in common.
struct Round<'a> {
    image: Option<&'a Image>,
    lessons: Mutex<Lessons>,
    /// Until then the service wants to be left alone.
    pause: Mutex<Option<Instant>>,
    stop: &'a Stop,
    take: Take<'a>,
}

/// What the model has refused so far.
struct Lessons {
    /// Everything that is left out from now on.
    without: Vec<ModelWish>,
    refused: Vec<ModelWish>,
    suspected: Vec<ModelWish>,
}

impl Asker<'_> {
    /// The blocks are those of `prepare`, with markers in their texts.
    pub fn translate(&self, blocks: &[Block], image: Option<&Image>, take: Take<'_>) -> Verdict {
        let parts = parts(blocks);
        let (stop, _reminder) = self.stop.part();
        let lessons = Lessons { without: self.without.to_vec(), refused: Vec::new(), suspected: Vec::new() };
        let round = Round { image, lessons: Mutex::new(lessons), pause: Mutex::default(), stop: &stop, take };
        let (next, problem) = (AtomicUsize::new(0), Mutex::new(None));
        let work = || {
            while let Some(part) = parts.get(next.fetch_add(1, Ordering::Relaxed)) {
                if stop.is_over() {
                    break;
                }
                let Some(new) = self.part(part.to_vec(), &round) else { continue };
                lock(&problem).get_or_insert(new);
                // The others would get the same answer.
                if is_general(new) {
                    stop.end();
                }
            }
        };
        thread::scope(|scope| {
            for _ in 1..self.partner.most_requests().min(parts.len()) {
                scope.spawn(work);
            }
            work();
        });
        let problem = *lock(&problem);
        let Lessons { refused, suspected, .. } = round.lessons.into_inner().unwrap_or_else(PoisonError::into_inner);
        Verdict { problem, refused, suspected }
    }

    /// One request. Asks again without what the service does not understand, after a while if it has no time, and once
    /// more for what is missing.
    fn part(&self, blocks: Vec<Block>, round: &Round<'_>) -> Option<ModelProblem> {
        let (target, glossary) = (self.target.to_owned(), self.glossary.to_vec());
        let mut job = Job { target, blocks, glossary, image: round.image.cloned() };
        let (mut pauses, mut has_repeated) = (0, false);
        while !round.stop.is_over() {
            self.rest(round);
            let without = lock(&round.lessons).without.clone();
            let mut reply = self.partner.reply(&job.blocks);
            let (mut problem, mut is_broken) = (None, false);
            if let Err(refusal) = self.partner.ask(&job, &without, &mut reply, round.stop, round.take) {
                if lock(&round.lessons).learn(&refusal) {
                    continue;
                }
                if let Some(seconds) = pause(refusal.problem, pauses) {
                    pauses += 1;
                    self.leave_alone(seconds, round);
                    continue;
                }
                if refusal.status != 0 {
                    return Some(refusal.problem);
                }
                (problem, is_broken) = (Some(refusal.problem), refusal.is_broken);
            }
            let last = reply.finish();
            if !last.is_empty() {
                (round.take)(last);
            }
            let missing = reply.missing();
            if missing.is_empty() {
                return None;
            }
            let problem = problem.or_else(|| reply.failure().map(Into::into)).unwrap_or(ModelProblem::NoAnswer);
            // It makes no sense to ask again when nothing has come, unless there was simply no translation in it, or no
            // end.
            let is_worth_it = missing.len() < job.blocks.len() || problem == ModelProblem::NoAnswer || is_broken;
            if has_repeated || !is_worth_it {
                return Some(problem);
            }
            has_repeated = true;
            job.blocks.retain(|block| missing.contains(&block.id));
        }
        Some(ModelProblem::NoAnswer)
    }

    /// What one of the requests gets to hear holds for all of them.
    fn leave_alone(&self, seconds: u32, round: &Round<'_>) {
        let end = Instant::now() + Duration::from_secs(seconds.into());
        let mut pause = lock(&round.pause);
        let is_known = pause.is_some_and(|known| known + Duration::from_millis(500) > end);
        *pause = Some(pause.map_or(end, |known| known.max(end)));
        drop(pause);
        if !is_known {
            (self.tell)(Told::Waiting(seconds));
        }
    }

    /// Waits until the service does not want to be left alone any more.
    fn rest(&self, round: &Round<'_>) {
        while !round.stop.is_over() {
            let mut pause = lock(&round.pause);
            let Some(end) = *pause else { return };
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                *pause = None;
                drop(pause);
                return (self.tell)(Told::GoingOn);
            }
            drop(pause);
            round.stop.rest(left);
        }
    }
}

impl Lessons {
    /// Returns whether there is a request that may suit the model better.
    fn learn(&mut self, refusal: &Refusal) -> bool {
        if !refusal.is_about_the_request() || refusal.wishes.is_empty() {
            return false;
        }
        let complaint = refusal.complaint.filter(|complaint| refusal.wishes.contains(complaint));
        if refusal.problem == ModelProblem::TooLarge && refusal.wishes.contains(&ModelWish::Image) {
            // This picture is, but the next one may not be.
            add(&mut self.without, &[ModelWish::Image]);
        } else if let Some(complaint) = complaint {
            add(&mut self.without, &[complaint]);
            add(&mut self.refused, &[complaint]);
        } else {
            // The user gets a translation first. Who wants to know what it was can find out later.
            add(&mut self.without, &refusal.wishes);
            add(&mut self.suspected, &refusal.wishes);
        }
        true
    }
}

/// Each of them once, and in the usual order.
fn add(known: &mut Vec<ModelWish>, new: &[ModelWish]) {
    let is_meant = |wish: &ModelWish| known.contains(wish) || new.contains(wish);
    *known = ModelWish::ALL.iter().copied().filter(is_meant).collect();
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many seconds to wait before the next attempt. None when there is no point in it.
fn pause(problem: ModelProblem, pauses: u32) -> Option<u32> {
    match problem {
        ModelProblem::TooManyRequests { seconds: Some(seconds) } if pauses < MOST_PAUSES => {
            Some(seconds.max(1)).filter(|seconds| *seconds <= LONGEST_PAUSE)
        }
        ModelProblem::TooManyRequests { seconds: None } if pauses == 0 => Some(3),
        ModelProblem::Overloaded if pauses == 0 => Some(2),
        _ => None,
    }
}

/// Every other request to the same service would come to the same end.
fn is_general(problem: ModelProblem) -> bool {
    match problem {
        ModelProblem::BadAddress
        | ModelProblem::NoKey
        | ModelProblem::BadKey
        | ModelProblem::NoCredit
        | ModelProblem::UnknownModel
        | ModelProblem::Unreachable
        | ModelProblem::Missing
        | ModelProblem::SignedOut
        | ModelProblem::TooOld
        | ModelProblem::Strange => true,
        ModelProblem::TooManyRequests { .. }
        | ModelProblem::Overloaded
        | ModelProblem::TooLarge
        | ModelProblem::Refused
        | ModelProblem::NoAnswer
        | ModelProblem::Other { .. } => false,
    }
}

/// In reading order, each small enough for one request.
fn parts(blocks: &[Block]) -> Vec<&[Block]> {
    let (mut parts, mut start, mut letters) = (Vec::new(), 0, 0);
    for (index, block) in blocks.iter().enumerate() {
        let length = block.text.chars().count();
        if index > start && (index - start == MOST_BLOCKS || letters + length > MOST_LETTERS) {
            parts.push(&blocks[start..index]);
            (start, letters) = (index, 0);
        }
        letters += length;
    }
    if start < blocks.len() {
        parts.push(&blocks[start..]);
    }
    parts
}

#[cfg(test)]
mod tests;
