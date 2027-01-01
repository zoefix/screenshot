//! Does what the program that stays open asks for, one thing after the other, until it does not need anything any more.

use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use screenshot_media::clock::{SECOND, now};
use screenshot_media::{Graphics, Outcome, System, Urgent, is_available};
use screenshot_recording::{CameraLook, Device, Ending, FromRecorder, Problem, RecordJob, Source, ToRecorder};

use crate::bell::Bell;
use crate::camera::{Camera, Texts};
use crate::flow::other;
use crate::messages::{Teller, listen};
use crate::recording::{Recording, Turn};
use crate::replay::Replay;
use crate::screen::display_of;

/// If nobody has done anything for this long, the computer was asleep. That is no part of any movie.
const SLEEP: i64 = 5 * SECOND;
/// Without a recording there is nothing to do until somebody rings.
const LONG: Duration = Duration::from_secs(1);

/// What the process was started for.
trait Work {
    fn obey(&mut self, message: ToRecorder);
    /// Something may have come. Returns how long everything can wait then. `slept` is from when until when nobody was
    /// here.
    fn turn(&mut self, slept: Option<(i64, i64)>) -> Duration;
    /// Nobody will ask for anything any more.
    fn end(self, teller: &Teller);
}

/// Makes movies. `texts` are for the menu of the camera.
pub fn record(texts: Texts) -> Outcome<()> {
    serve(|shared| Recorder { shared, recording: None, camera: None, texts })
}

/// Keeps the last seconds.
pub fn replay() -> Outcome<()> {
    serve(|shared| Keeping { shared, replay: None })
}

/// What both kinds of work need.
struct Shared {
    bell: Arc<Bell>,
    teller: Arc<Teller>,
    /// With the name of the display whose card this is. Making one takes a tenth of a second.
    graphics: Option<(String, Graphics)>,
}

impl Shared {
    fn say(&self, message: FromRecorder) {
        self.teller.tell(message);
    }

    fn fail(&self, problem: Problem) {
        self.say(FromRecorder::Failed { problem });
    }

    fn graphics(&mut self, source: &Source) -> Result<Graphics, Problem> {
        let display = display_of(source).ok_or(Problem::SourceGone)?.name;
        if let Some((known, graphics)) = &self.graphics
            && *known == display
            // A driver may have been exchanged, or may have given up.
            // SAFETY: Only asks.
            && unsafe { graphics.device.GetDeviceRemovedReason() }.is_ok()
        {
            return Ok(graphics.clone());
        }
        let graphics = Graphics::new(Some(&display)).map_err(|failure| other(&failure))?;
        self.graphics = Some((display, graphics.clone()));
        Ok(graphics)
    }
}

/// Reads on a thread of its own, and does everything else on this one.
fn serve<W: Work>(make: impl FnOnce(Shared) -> W) -> Outcome<()> {
    let (bell, teller) = (Arc::new(Bell::default()), Arc::new(Teller::start(io::stdout())));
    let (sender, inbox) = mpsc::channel();
    let ringer = bell.clone();
    thread::spawn(move || {
        listen(&mut io::stdin().lock(), |message| {
            let _ = sender.send(message);
            ringer.ring();
        });
        // Whoever waits for the next message hears that there is none.
        drop(sender);
        ringer.ring();
    });
    if is_available() {
        let _system = System::start()?;
        let _urgent = Urgent::begin();
        work(make(Shared { bell: bell.clone(), teller: teller.clone(), graphics: None }), &inbox, &bell, &teller);
    } else {
        refuse(&inbox, &teller);
    }
    if let Some(teller) = Arc::into_inner(teller) {
        teller.finish();
    }
    Ok(())
}

fn work(mut work: impl Work, inbox: &Receiver<ToRecorder>, bell: &Bell, teller: &Teller) {
    let mut last = now();
    loop {
        loop {
            match inbox.try_recv() {
                Ok(message) => work.obey(message),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return work.end(teller),
            }
        }
        let time = now();
        let patience = work.turn((time - last > SLEEP).then_some((last, time)));
        last = now();
        bell.wait(patience);
    }
}

/// Says to everything that this edition of Windows cannot do it.
fn refuse(inbox: &Receiver<ToRecorder>, teller: &Teller) {
    for message in inbox {
        match message {
            ToRecorder::Prepare { .. }
            | ToRecorder::Start
            | ToRecorder::Stop
            | ToRecorder::Keep { .. }
            | ToRecorder::Save { .. } => teller.tell(FromRecorder::Failed { problem: Problem::NoMedia }),
            ToRecorder::Discard => teller.tell(FromRecorder::Discarded),
            ToRecorder::Camera { look: Some(_) } => {
                teller.tell(FromRecorder::Denied { device: Device::Camera, is_forbidden: false });
            }
            ToRecorder::Camera { look: None } | ToRecorder::Pause { .. } | ToRecorder::Mute { .. } => {}
        }
    }
}

struct Recorder {
    shared: Shared,
    recording: Option<Recording>,
    camera: Option<Camera>,
    texts: Texts,
}

impl Recorder {
    fn prepare(&mut self, job: RecordJob) {
        if self.recording.as_ref().is_some_and(|recording| !recording.is_ready()) {
            return self.shared.fail(other(&"another recording is running"));
        }
        // The one that has not begun makes room, above all for its encoder.
        if let Some(recording) = self.recording.take() {
            recording.discard();
        }
        let graphics = self.shared.graphics(&job.source);
        match graphics.and_then(|graphics| Recording::prepare(job, &graphics, &self.shared.bell)) {
            Ok(recording) => {
                self.shared.say(recording.about());
                self.recording = Some(recording);
            }
            Err(problem) => self.shared.fail(problem),
        }
    }

    fn finish(&mut self, ending: Ending) {
        match self.recording.take() {
            Some(recording) => {
                let (message, pixels) = recording.finish(ending);
                self.shared.teller.tell_with(message, pixels);
            }
            None => self.shared.fail(Problem::Nothing),
        }
    }

    fn discard(&mut self) {
        if let Some(recording) = self.recording.take() {
            recording.discard();
        }
    }

    /// Opens, changes or closes the window of the camera.
    fn show(&mut self, look: Option<CameraLook>) {
        if self.camera.is_none() && look.is_some() {
            match Camera::start(self.texts.clone(), self.shared.teller.clone()) {
                Ok(camera) => self.camera = Some(camera),
                Err(_) => self.shared.say(FromRecorder::Denied { device: Device::Camera, is_forbidden: false }),
            }
        }
        if let Some(camera) = &self.camera {
            camera.show(look);
        }
    }
}

impl Work for Recorder {
    fn obey(&mut self, message: ToRecorder) {
        match message {
            ToRecorder::Prepare { job } => self.prepare(job),
            ToRecorder::Start => match &mut self.recording {
                Some(recording) if recording.is_ready() => recording.start(),
                _ => self.shared.fail(Problem::Nothing),
            },
            ToRecorder::Pause { is_paused } => {
                if let Some(recording) = &mut self.recording {
                    recording.pause(is_paused);
                }
            }
            ToRecorder::Mute { sounds } => {
                if let Some(recording) = &mut self.recording {
                    recording.mute(&sounds);
                }
            }
            ToRecorder::Stop => self.finish(Ending::Asked),
            ToRecorder::Discard => {
                self.discard();
                self.shared.say(FromRecorder::Discarded);
            }
            ToRecorder::Camera { look } => self.show(look),
            // That is for a process that was started for it.
            ToRecorder::Keep { .. } | ToRecorder::Save { .. } => self.shared.fail(other(&"this one only records")),
        }
    }

    fn turn(&mut self, slept: Option<(i64, i64)>) -> Duration {
        let Some(recording) = &mut self.recording else { return LONG };
        if let Some((from, to)) = slept {
            recording.skip(from, to);
        }
        match recording.turn(&self.shared.teller) {
            Turn::GoesOn => recording.patience(),
            Turn::Ends(ending) => {
                self.finish(ending);
                LONG
            }
            Turn::Fails(problem) => {
                self.discard();
                self.shared.fail(problem);
                LONG
            }
        }
    }

    /// What was recorded so far is not to get lost, even if nobody hears about it any more.
    fn end(mut self, teller: &Teller) {
        self.show(None);
        match self.recording.take() {
            Some(recording) if recording.is_ready() => recording.discard(),
            Some(recording) => {
                let (message, pixels) = recording.finish(Ending::Asked);
                teller.tell_with(message, pixels);
            }
            None => {}
        }
    }
}

struct Keeping {
    shared: Shared,
    replay: Option<Replay>,
}

impl Keeping {
    fn keep(&mut self, job: RecordJob, seconds: u32) {
        self.stop();
        let graphics = self.shared.graphics(&job.source);
        match graphics.and_then(|graphics| Replay::start(job, seconds, &graphics, &self.shared.bell)) {
            // The answer comes with the first picture.
            Ok(replay) => self.replay = Some(replay),
            Err(problem) => self.shared.fail(problem),
        }
    }

    fn stop(&mut self) {
        if let Some(replay) = self.replay.take() {
            replay.end(&self.shared.teller);
        }
    }
}

impl Work for Keeping {
    fn obey(&mut self, message: ToRecorder) {
        match message {
            ToRecorder::Keep { job, seconds } => self.keep(job, seconds),
            ToRecorder::Save { folder } => {
                let result = self.replay.as_mut().map_or(Err(Problem::Nothing), |replay| replay.save(folder));
                if let Err(problem) = result {
                    self.shared.fail(problem);
                }
            }
            ToRecorder::Mute { sounds } => {
                if let Some(replay) = &mut self.replay {
                    replay.mute(&sounds);
                }
            }
            ToRecorder::Stop | ToRecorder::Discard => {
                self.stop();
                self.shared.say(FromRecorder::Discarded);
            }
            ToRecorder::Prepare { .. } | ToRecorder::Start => self.shared.fail(other(&"this one only keeps")),
            ToRecorder::Pause { .. } | ToRecorder::Camera { .. } => {}
        }
    }

    fn turn(&mut self, slept: Option<(i64, i64)>) -> Duration {
        let Some(replay) = &mut self.replay else { return LONG };
        if let Some((from, to)) = slept {
            replay.skip(from, to);
        }
        match replay.turn(&self.shared.teller) {
            Ok(()) => replay.patience(),
            Err(problem) => {
                self.stop();
                self.shared.fail(problem);
                LONG
            }
        }
    }

    fn end(mut self, _teller: &Teller) {
        self.stop();
    }
}
