//! One recording, from getting ready to the finished file. Whatever takes time happens before it begins, so that its
//! first picture is that of the moment in which the user has asked for it.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use screenshot_media::clock::{MILLISECOND, SECOND, now};
use screenshot_media::{Graphics, MovieWriter, Plan, come_first, rescue};
use screenshot_recording::{Device, Ending, FromRecorder, Problem, RecordJob, Recorded, Sound, UNFINISHED};

use crate::awake::Awake;
use crate::bell::Bell;
use crate::flow::{Flow, other};
use crate::job::is_sensible;
use crate::messages::Teller;
use crate::names::name;
use crate::space::{self, Watch};

/// How often somebody hears about the progress.
const PULSE: i64 = 100 * MILLISECOND;
/// A picture that stays is written again after this time. Otherwise the last piece of the file, which a sudden end takes
/// with it, would last as long as the picture.
const LONGEST_STILL: i64 = 100 * MILLISECOND;
/// How long to wait for the first picture of a display.
const PATIENCE: i64 = 5 * SECOND;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ready,
    /// Somebody has asked for it at this time, and there is no picture yet.
    Starting(i64),
    Running,
}

/// What becomes of a recording that goes on.
#[derive(Debug, Clone, PartialEq)]
pub enum Turn {
    GoesOn,
    /// It has to be finished.
    Ends(Ending),
    /// There is nothing to finish.
    Fails(Problem),
}

#[derive(Debug)]
pub struct Recording {
    job: RecordJob,
    flow: Flow,
    writer: MovieWriter,
    watch: Watch,
    phase: Phase,
    told: i64,
    _awake: Option<Awake>,
}

impl Recording {
    /// Lets pictures and sounds come in, without writing any of them.
    pub fn prepare(job: RecordJob, graphics: &Graphics, bell: &Arc<Bell>) -> Result<Self, Problem> {
        if !is_sensible(&job) {
            return Err(other(&"there is no such recording"));
        }
        if space::is_short(&job.folder) {
            return Err(Problem::DiskFull);
        }
        let file = job.folder.join(UNFINISHED);
        File::create(&file).map_err(|error| other(&error))?;
        let opened = Flow::open(&job, graphics, bell).and_then(|flow| {
            let writer = write(&job, &file, flow.size(), graphics)?;
            Ok((flow, writer))
        });
        let (flow, writer) = opened.inspect_err(|_| {
            // Nothing is in it yet.
            let _ = fs::remove_file(&file);
        })?;
        come_first(writer.is_slow());
        let watch = Watch::start(job.folder.clone());
        Ok(Self { job, flow, writer, watch, phase: Phase::Ready, told: 0, _awake: None })
    }

    fn file(&self) -> PathBuf {
        self.job.folder.join(UNFINISHED)
    }

    pub fn is_ready(&self) -> bool {
        self.phase == Phase::Ready
    }

    pub fn about(&self) -> FromRecorder {
        let (width, height) = self.writer.size();
        FromRecorder::Ready { width, height, is_slow: self.writer.is_slow() }
    }

    /// The movie begins now, with what is on the screen.
    pub fn start(&mut self) {
        self.phase = Phase::Starting(now());
        // From now on neither the display nor the computer may fall asleep.
        self._awake = Some(Awake::stay());
        self.flow.begin();
    }

    pub fn pause(&mut self, is_paused: bool) {
        if self.phase != Phase::Ready {
            self.flow.pause(is_paused);
        }
    }

    pub fn mute(&mut self, sounds: &[Sound]) {
        self.flow.mute(sounds);
    }

    /// Nothing that has happened between these two times is in the movie.
    pub fn skip(&mut self, from: i64, to: i64) {
        self.flow.timeline.cut(from, to);
    }

    pub fn patience(&self) -> Duration {
        self.flow.patience()
    }

    /// Takes what has come, and looks after everything else now and then.
    pub fn turn(&mut self, teller: &Teller) -> Turn {
        match self.flow.turn(&mut self.writer) {
            Ok(denied) => {
                // Without what the computer plays everything goes on as well, and nobody can do anything about it.
                let microphones = denied.into_iter().filter(|(sound, _)| *sound == Sound::Microphone);
                for (_, is_forbidden) in microphones {
                    teller.tell(FromRecorder::Denied { device: Device::Microphone, is_forbidden });
                }
            }
            Err(failure) => return self.broken(other(&failure)),
        }
        if let Phase::Starting(since) = self.phase {
            if self.flow.has_begun() {
                self.phase = Phase::Running;
                teller.tell(FromRecorder::Started);
            } else if now() - since > PATIENCE {
                return Turn::Fails(Problem::NoCapture);
            }
        }
        if now() - self.told < PULSE { Turn::GoesOn } else { self.look_after(teller) }
    }

    fn broken(&self, problem: Problem) -> Turn {
        if self.flow.has_begun() { Turn::Ends(Ending::Broken) } else { Turn::Fails(problem) }
    }

    fn look_after(&mut self, teller: &Teller) -> Turn {
        self.told = now();
        if self.flow.is_gone() {
            let has_movie = self.flow.has_begun();
            return if has_movie { Turn::Ends(Ending::SourceGone) } else { Turn::Fails(Problem::SourceGone) };
        }
        if self.watch.is_short() {
            let has_movie = self.flow.has_begun();
            return if has_movie { Turn::Ends(Ending::DiskFull) } else { Turn::Fails(Problem::DiskFull) };
        }
        if let Err(failure) = self.flow.refresh(LONGEST_STILL, &mut self.writer) {
            return self.broken(other(&failure));
        }
        let is_running = self.phase == Phase::Running;
        teller.mention(FromRecorder::Progress {
            seconds: self.flow.timeline.length(now()) as f64 / SECOND as f64,
            bytes: if is_running { self.writer.bytes() } else { 0 },
            system: self.flow.level(Sound::System),
            microphone: self.flow.level(Sound::Microphone),
        });
        Turn::GoesOn
    }

    /// Completes the movie. Returns what to say about it, and the pixels that come behind that.
    pub fn finish(self, ending: Ending) -> (FromRecorder, Vec<u8>) {
        let file = self.file();
        let Self { job, mut flow, mut writer, .. } = self;
        if !flow.has_begun() {
            drop((flow, writer));
            let _ = fs::remove_file(file);
            return (FromRecorder::Failed { problem: Problem::Nothing }, Vec::new());
        }
        let end = flow.end(&mut writer).unwrap_or_else(|_| flow.timeline.length(now()));
        let (width, height) = writer.size();
        let (poster, pixels) = flow.poster();
        let lost = flow.lost;
        // The system does not have to go on with its pictures while the file is finished.
        drop(flow);
        let (written, ending) = match writer.finish(end) {
            Ok(written) => (written, ending),
            // Every second is on the disk, and becomes a movie as well.
            Err(failure) => match rescue(&file) {
                Ok(rescued) => (rescued.written, if ending == Ending::Asked { Ending::Broken } else { ending }),
                Err(_) => return (FromRecorder::Failed { problem: other(&failure) }, Vec::new()),
            },
        };
        let movie = Recorded {
            file: UNFINISHED.to_owned(),
            seconds: written.seconds,
            bytes: written.bytes,
            width,
            height,
            sounds: job.sounds(),
            lost,
        };
        (FromRecorder::Finished { movie, ending, poster }, pixels)
    }

    /// Stops and deletes what there is.
    pub fn discard(self) {
        let file = self.file();
        drop(self);
        let _ = fs::remove_file(file);
    }
}

/// Finds an encoder for pictures of this size, and gets the file ready.
fn write(job: &RecordJob, file: &Path, source: (u32, u32), graphics: &Graphics) -> Result<MovieWriter, Problem> {
    let sounds = job.sounds();
    let plan = Plan {
        codec: job.codec,
        source,
        size: (job.width, job.height),
        rate: job.rate,
        bit_rate: None,
        sounds: sounds.len(),
    };
    let names: Vec<&str> = sounds.into_iter().map(name).collect();
    MovieWriter::create_named(file, &plan, graphics, &names).map_err(|_| Problem::NoEncoder)
}
