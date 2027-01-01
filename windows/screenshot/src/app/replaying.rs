//! Keeps the last seconds of a screen for as long as the user wants it, and makes a movie of them when something has
//! just happened. A program of its own does the work, and this decides when it does it and of what.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::thread;
use std::time::Instant;

use screenshot_output::Source;
use screenshot_recording::{FromRecorder, Problem, RecordJob, ToRecorder};
use screenshot_settings::key;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::Result;

use super::movies::{Reel, poster};
use super::recorded::words;
use super::{App, REPLAY_TIMER};
use crate::monitors;
use crate::output::new_folder;
use crate::recorder::{Client, Purpose, Told};
use crate::recording::{Patience, Target, Workshop, chosen, is_passing, replay_job};
use crate::report::now;
use crate::texts;

/// Longer than this nobody waits for a movie of the last seconds, in milliseconds.
const PATIENCE: u32 = 60_000;

/// What is kept: how, and for how many seconds. It says nothing of the folder.
type Plan = (RecordJob, u32);

#[derive(Debug, Default)]
pub struct Replay {
    client: Option<Client>,
    /// What the client keeps or is about to, or what is waited for after a failure.
    plan: Option<Plan>,
    /// Since when it has been keeping something, and where.
    since: Option<Instant>,
    folder: Option<PathBuf>,
    patience: Patience,
    /// The name of the screen that the user was looking at when they have switched it on.
    display: Option<String>,
    /// Somebody waits for a movie of the last seconds.
    is_saving: bool,
    /// Where it is made.
    workshop: Option<Workshop>,
    is_locked: bool,
    /// A recording needs the computer for itself.
    is_held: bool,
    /// The system tells when the screen is locked.
    is_told: bool,
}

/// All of a screen.
fn target(monitor: &monitors::Monitor) -> Target {
    Target::whole(monitor.name.clone(), monitor.bounds(), monitor.scale)
}

impl App {
    // MARK: On and off

    /// Goes on if it was on when the program has ended. What was kept then is of no use any more.
    pub(super) fn begin_replay(&mut self) -> Result<()> {
        let _ = fs::remove_dir_all(&self.home.replay);
        self.follow_replay()
    }

    pub(super) fn toggle_replay(&mut self) -> Result<()> {
        let is_on = !self.settings.get(&key::REPLAY);
        self.settings.set(&key::REPLAY, is_on);
        self.change(key::REPLAY.name)?;
        self.tell_studio();
        if !is_on {
            return Ok(());
        }
        let seconds = self.settings.get(&key::REPLAY_SECONDS);
        self.tell(&texts::REPLAY_ON.with(&seconds.to_string()), self.monitor_with_pointer())
    }

    /// Something has changed, here or in the world. Does nothing when that makes no difference.
    pub(super) fn follow_replay(&mut self) -> Result<()> {
        let is_on = self.settings.get(&key::REPLAY);
        self.listen_for_lock(is_on);
        if !is_on {
            // The next time it begins with the screen of that moment.
            (self.replay.display, self.replay.patience) = (None, Patience::default());
        }
        if self.filming.is_none() {
            self.replay.is_held = false;
        }
        let plan = self.plan_replay(is_on);
        // What is being saved has to be finished first.
        if self.replay.is_saving || plan == self.replay.plan {
            return Ok(());
        }
        self.stop_replay();
        if let Some(plan) = plan {
            self.start_replay(plan);
        }
        Ok(())
    }

    /// Nothing when nothing is to be kept at the moment.
    fn plan_replay(&mut self, is_on: bool) -> Option<Plan> {
        if !is_on || self.replay.is_held || self.replay.is_locked {
            return None;
        }
        let (monitors, pointer) = (monitors::all(), monitors::pointer());
        let display = self.replay.display.get_or_insert_with(|| {
            let here = monitors.iter().find(|monitor| monitor.place.contains(pointer));
            here.map(|monitor| monitor.name.clone()).unwrap_or_default()
        });
        let target = chosen(monitors.iter().map(target).collect(), display)?;
        let job = replay_job(&self.settings, &target, std::process::id(), PathBuf::new());
        Some((job, self.settings.get(&key::REPLAY_SECONDS)))
    }

    fn start_replay(&mut self, plan: Plan) {
        let (job, seconds) = plan.clone();
        self.replay.plan = Some(plan);
        let folder = match new_folder(&self.home.replay) {
            Ok(folder) => folder,
            Err(error) => {
                self.report.note("replay-problem", &error.kind().to_string());
                return self.try_replay_again();
            }
        };
        self.replay.folder = Some(folder.clone());
        let job = RecordJob { folder, ..job };
        let mail = self.mail.0.clone();
        let client = Client::start(Purpose::Replay, move |id, told| {
            mail.run(move |app| app.hear_recorder(id, told));
        });
        client.say(ToRecorder::Keep { job, seconds });
        self.replay.client = Some(client);
    }

    fn stop_replay(&mut self) {
        (self.replay.plan, self.replay.since) = (None, None);
        self.dismiss_replay();
        // SAFETY: A timer of this window.
        let _ = unsafe { KillTimer(Some(self.window), REPLAY_TIMER) };
    }

    /// Nothing that was on the screen stays behind. The other program needs a moment to let go of it.
    fn dismiss_replay(&mut self) {
        self.replay.client = None;
        if let Some(folder) = self.replay.folder.take() {
            thread::spawn(move || Workshop { folder }.close());
        }
    }

    /// Lets a recording have the computer for itself until it is over. Returns whether there was anything to hold.
    pub(super) fn hold_replay(&mut self) -> Result<bool> {
        let is_running = self.replay.client.is_some() && !self.replay.is_saving;
        if is_running {
            self.replay.is_held = true;
            self.follow_replay()?;
        }
        Ok(is_running)
    }

    // MARK: The lock

    fn listen_for_lock(&mut self, is_on: bool) {
        if self.replay.is_told == is_on {
            return;
        }
        // If that does not work, it goes on while the screen is locked, with nothing but the last picture before that.
        // SAFETY: The window belongs to this thread.
        let _ = unsafe {
            if is_on {
                WTSRegisterSessionNotification(self.window, NOTIFY_FOR_THIS_SESSION)
            } else {
                WTSUnRegisterSessionNotification(self.window)
            }
        };
        self.replay.is_told = is_on;
        self.replay.is_locked = false;
    }

    /// Nobody is there, and whatever happens now is nobody's business.
    pub(super) fn take_lock(&mut self, is_locked: bool) -> Result<()> {
        self.replay.is_locked = is_locked;
        self.follow_replay()
    }

    // MARK: What the other program says

    pub(super) fn hear_replay(&mut self, client: u32, told: Told) -> Result<()> {
        if self.replay.client.as_ref().is_none_or(|known| known.id != client) {
            return Ok(());
        }
        match told {
            Told::Said(FromRecorder::Started, _) => {
                self.replay.since = Some(Instant::now());
                self.report.say("replay", &[now()]);
                Ok(())
            }
            Told::Said(FromRecorder::Finished { movie, poster: size, .. }, pixels) => {
                let Some(workshop) = self.end_saving() else { return Ok(()) };
                let monitors = self.monitors();
                let display = self.replay.display.clone().unwrap_or_default();
                let monitor = monitors.iter().position(|monitor| monitor.name == display).unwrap_or(0);
                let origin = monitors.get(monitor).map(|monitor| monitor.place).unwrap_or_default();
                let (format, source) = (self.settings.get(&key::RECORD_FORMAT), Source::default());
                self.notice = None;
                let poster = poster(size, pixels);
                self.deliver_movie(Reel { workshop, movie, poster, monitor, origin, source, format })?;
                self.follow_replay()
            }
            Told::Said(FromRecorder::Failed { problem }, _) => self.fail_replay(Some(&problem)),
            Told::Said(FromRecorder::Denied { device, is_forbidden }, _) => self.go_without(device, is_forbidden),
            Told::Gone => self.fail_replay(None),
            Told::Said(..) => Ok(()),
        }
    }

    fn fail_replay(&mut self, problem: Option<&Problem>) -> Result<()> {
        let index = self.monitor_with_pointer();
        if let Some(problem) = problem {
            // Names no file, and nothing that is on the screen.
            self.report.note("replay-problem", &format!("{problem:?}"));
        }
        let (was_saving, workshop) = (self.replay.is_saving, self.end_saving());
        // Before that, the other program does not know that there should be a movie.
        let was_asked = workshop.is_some();
        if let Some(workshop) = workshop {
            self.clear_away(workshop);
        }
        if was_saving {
            let is_early = problem == Some(&Problem::Nothing);
            self.tell(if is_early { texts::REPLAY_NOTHING } else { texts::REPLAY_FAILED }.get(), index)?;
        }
        if was_asked && problem.is_some() {
            // That was only about the movie. It still keeps what happens.
            return self.follow_replay();
        }
        match problem.filter(|problem| !is_passing(problem)) {
            Some(problem) => {
                // The user has to do something about it first.
                self.settings.set(&key::REPLAY, false);
                self.change(key::REPLAY.name)?;
                self.tell_studio();
                match problem {
                    Problem::DiskFull => self.tell(texts::REPLAY_DISK_FULL.get(), index),
                    _ => self.tell_more(words(problem).unwrap_or((texts::REPLAY_STOPPED, None)), index),
                }
            }
            None => {
                self.try_replay_again();
                Ok(())
            }
        }
    }

    /// Whatever has gone wrong, the user wants it to go on. What it was about to keep stays as it is, so that nothing
    /// begins before its time unless something has changed.
    fn try_replay_again(&mut self) {
        let lasted = self.replay.since.take().map(|since| since.elapsed().as_secs_f64());
        self.dismiss_replay();
        let pause = self.replay.patience.wait(lasted);
        // SAFETY: A timer of this window.
        unsafe { SetTimer(Some(self.window), REPLAY_TIMER, pause * 1000, None) };
    }

    /// The pause after a failure is over, or a movie of the last seconds should have been there long ago.
    pub(super) fn renew_replay(&mut self) -> Result<()> {
        if self.replay.is_saving {
            // Nobody can rely on a program that does not answer, and it may not even hear that it should stop.
            self.report.note("replay-problem", "silent");
            if let Some(workshop) = self.end_saving() {
                self.clear_away(workshop);
            }
            self.stop_replay();
            self.tell(texts::REPLAY_FAILED.get(), self.monitor_with_pointer())?;
        } else if self.replay.client.is_none() {
            self.replay.plan = None;
        }
        self.follow_replay()
    }

    // MARK: Saving

    /// Makes a movie of the last seconds, and goes on meanwhile.
    pub(super) fn save_replay(&mut self) -> Result<()> {
        let index = self.monitor_with_pointer();
        if self.replay.is_saving {
            return Ok(());
        }
        if self.replay.client.is_none() || self.replay.since.is_none() {
            let is_on = self.settings.get(&key::REPLAY);
            let words = if is_on { texts::REPLAY_NOTHING } else { texts::REPLAY_OFF };
            return self.tell(words.get(), index);
        }
        self.replay.is_saving = true;
        // SAFETY: A timer of this window.
        unsafe { SetTimer(Some(self.window), REPLAY_TIMER, PATIENCE, None) };
        let (archive, mail) = (self.archive(), self.mail.0.clone());
        thread::spawn(move || {
            let workshop = Workshop::near(&archive.folder(&Source::default()));
            mail.run(move |app| app.save_replay_in(workshop));
        });
        self.tell(texts::REPLAY_SAVING.get(), index)
    }

    fn save_replay_in(&mut self, workshop: io::Result<Workshop>) -> Result<()> {
        if !self.replay.is_saving {
            // It was too late for that, and somebody was told so.
            if let Ok(workshop) = workshop {
                self.clear_away(workshop);
            }
            return Ok(());
        }
        match (workshop, &self.replay.client) {
            (Ok(workshop), Some(client)) => {
                let folder = workshop.folder.clone();
                client.say(ToRecorder::Save { folder: folder.clone() });
                self.replay.workshop = Some(workshop);
                self.remember_workshop(&folder);
                return Ok(());
            }
            (Ok(workshop), None) => self.clear_away(workshop),
            (Err(error), _) => self.report.note("replay-problem", &error.kind().to_string()),
        }
        self.end_saving();
        self.tell(texts::REPLAY_FAILED.get(), self.monitor_with_pointer())
    }

    fn end_saving(&mut self) -> Option<Workshop> {
        if std::mem::take(&mut self.replay.is_saving) {
            // SAFETY: A timer of this window.
            let _ = unsafe { KillTimer(Some(self.window), REPLAY_TIMER) };
        }
        self.replay.workshop.take()
    }

    /// Where the user is looking at the moment.
    pub(super) fn monitor_with_pointer(&self) -> usize {
        let pointer = monitors::pointer();
        self.monitors().iter().position(|monitor| monitor.place.contains(pointer)).unwrap_or(0)
    }
}
