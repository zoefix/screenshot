//! Keeps the last seconds of a display, for days if need be, and makes movies of them.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use screenshot_media::clock::{MILLISECOND, SECOND, now};
use screenshot_media::{Failure, Graphics, Keeper, Outcome, Plan, Written, come_first};
use screenshot_recording::{Device, Ending, FromRecorder, Problem, RecordJob, Recorded, Sound, UNFINISHED};

use crate::bell::Bell;
use crate::flow::{Flow, other, poster_of};
use crate::job::is_sensible;
use crate::messages::Teller;
use crate::names::name;
use crate::space::{self, Watch};

/// How often to look after everything. Seldom, because it goes on all day.
const PULSE: i64 = 250 * MILLISECOND;
/// A picture that stays is kept again after this time, and then the last one can go. Whoever works a whole day long on
/// a display that hardly changes writes a fifth of what it would be with one in every second.
const LONGEST_STILL: i64 = 5 * SECOND;
/// What has just happened is on its way for so long.
const DELAY: i64 = 200 * MILLISECOND;
/// How long the last seconds may be.
const LONGEST: u32 = 600;

/// Somebody wants a movie.
#[derive(Debug)]
struct Wish {
    folder: PathBuf,
    /// When everything that belongs to it has arrived.
    due: i64,
}

/// A movie that another thread puts together, and what to say about it then.
#[derive(Debug)]
struct Saving {
    answer: Receiver<Outcome<Written>>,
    poster: ((u32, u32), Vec<u8>),
}

impl Saving {
    /// Nothing as long as it goes on.
    fn result(&self) -> Option<Outcome<Written>> {
        match self.answer.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Failure::new("save the last seconds", "it has stopped"))),
        }
    }
}

#[derive(Debug)]
pub struct Replay {
    job: RecordJob,
    graphics: Graphics,
    flow: Flow,
    keeper: Keeper,
    watch: Watch,
    bell: Arc<Bell>,
    /// Since when it has been asked for, until there is the first picture.
    starting: Option<i64>,
    looked: i64,
    wish: Option<Wish>,
    saving: Option<Saving>,
}

impl Replay {
    /// The pieces go into the folder of the job.
    pub fn start(job: RecordJob, seconds: u32, graphics: &Graphics, bell: &Arc<Bell>) -> Result<Self, Problem> {
        if !is_sensible(&job) || !(1..=LONGEST).contains(&seconds) {
            return Err(other(&"there is no such replay"));
        }
        if space::is_short(&job.folder) {
            return Err(Problem::DiskFull);
        }
        let mut flow = Flow::open(&job, graphics, bell)?;
        let sounds = job.sounds();
        let plan = Plan {
            codec: job.codec,
            source: flow.size(),
            size: (job.width, job.height),
            rate: job.rate,
            bit_rate: None,
            sounds: sounds.len(),
        };
        let names: Vec<&str> = sounds.into_iter().map(name).collect();
        let keeper = Keeper::create(&job.folder, &plan, seconds, graphics, &names).map_err(|_| Problem::NoEncoder)?;
        come_first(keeper.is_slow());
        let watch = Watch::start(job.folder.clone());
        flow.begin();
        Ok(Self {
            job,
            graphics: graphics.clone(),
            flow,
            keeper,
            watch,
            bell: bell.clone(),
            starting: Some(now()),
            looked: 0,
            wish: None,
            saving: None,
        })
    }

    pub fn mute(&mut self, sounds: &[Sound]) {
        self.flow.mute(sounds);
    }

    /// What has happened while the computer was asleep does not count.
    pub fn skip(&mut self, from: i64, to: i64) {
        self.flow.timeline.cut(from, to);
    }

    pub fn patience(&self) -> Duration {
        self.flow.patience()
    }

    /// Makes a movie of the last seconds in this folder. The replay goes on meanwhile.
    pub fn save(&mut self, folder: PathBuf) -> Result<(), Problem> {
        if !self.flow.has_begun() {
            return Err(Problem::Nothing);
        }
        if self.wish.is_some() || self.saving.is_some() {
            return Err(other(&"the last seconds are being saved already"));
        }
        self.wish = Some(Wish { folder, due: now() + DELAY });
        Ok(())
    }

    /// Takes what has come, and looks after everything else now and then. Fails when it cannot go on.
    pub fn turn(&mut self, teller: &Teller) -> Result<(), Problem> {
        let denied = self.flow.turn(&mut self.keeper).map_err(|failure| other(&failure))?;
        for (_, is_forbidden) in denied.into_iter().filter(|(sound, _)| *sound == Sound::Microphone) {
            teller.tell(FromRecorder::Denied { device: Device::Microphone, is_forbidden });
        }
        if let Some(since) = self.starting {
            if self.flow.has_begun() {
                self.starting = None;
                teller.tell(FromRecorder::Started);
            } else if now() - since > LONGEST_STILL {
                return Err(Problem::NoCapture);
            }
        }
        if let Some(wish) = self.wish.take_if(|wish| now() >= wish.due) {
            self.cut(wish).map_err(|failure| other(&failure))?;
        }
        if let Some(result) = self.saving.as_ref().and_then(Saving::result) {
            self.say(result, teller);
        }
        if now() - self.looked < PULSE {
            return Ok(());
        }
        self.looked = now();
        if self.flow.is_gone() {
            return Err(Problem::SourceGone);
        }
        if self.watch.is_short() {
            return Err(Problem::DiskFull);
        }
        self.flow.refresh(LONGEST_STILL, &mut self.keeper).map_err(|failure| other(&failure))
    }

    /// Hands everything until now to a thread of its own.
    fn cut(&mut self, wish: Wish) -> Outcome<()> {
        let Some((shot, place)) = self.flow.take_latest() else { return Ok(()) };
        let clip = self.keeper.cut(&shot.texture, shot.part, place)?;
        let (sender, answer) = mpsc::channel();
        let bell = self.bell.clone();
        thread::spawn(move || {
            let _ = sender.send(clip.save(&wish.folder.join(UNFINISHED)));
            bell.ring();
        });
        // What has just happened is what the movie is about.
        self.saving = Some(Saving { answer, poster: poster_of(&self.graphics, shot) });
        Ok(())
    }

    fn say(&mut self, result: Outcome<Written>, teller: &Teller) {
        let Some(Saving { poster: (poster, pixels), .. }) = self.saving.take() else { return };
        let written = match result {
            Ok(written) => written,
            Err(failure) => return teller.tell(FromRecorder::Failed { problem: other(&failure) }),
        };
        let (width, height) = self.keeper.size();
        let movie = Recorded {
            file: UNFINISHED.to_owned(),
            seconds: written.seconds,
            bytes: written.bytes,
            width,
            height,
            sounds: self.job.sounds(),
            // Nobody knows which of those that were lost would have been in these seconds.
            lost: 0,
        };
        teller.tell_with(FromRecorder::Finished { movie, ending: Ending::Asked, poster }, pixels);
    }

    /// Deletes everything that was kept. A movie that is being made gets finished before that.
    pub fn end(mut self, teller: &Teller) {
        if let Some(wish) = self.wish.take() {
            let _ = self.cut(wish);
        }
        if let Some(saving) = &self.saving
            && let Ok(result) = saving.answer.recv()
        {
            self.say(result, teller);
        }
        let Self { flow, keeper, .. } = self;
        drop(flow);
        keeper.close();
    }
}
