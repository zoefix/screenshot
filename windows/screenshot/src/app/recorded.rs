//! What follows from what the program says that makes the movie, or from its sudden end.

use screenshot_recording::{CameraLook, Device, Ending, FromRecorder, Problem, Recorded};
use screenshot_settings::key;
use windows::core::Result;

use super::App;
use super::movies::{Reel, poster};
use crate::notice::Page;
use crate::recorder::Told;
use crate::recording::{Change, Event, Phase, remember_camera};
use crate::report::now;
use crate::texts::{self, Text};

/// What people are told about a problem, and the page of the settings of Windows that can solve it. Nothing for those
/// that only a report can explain.
pub fn words(problem: &Problem) -> Option<(Text, Option<Page>)> {
    match problem {
        Problem::NoMedia => Some((texts::ERROR_RECORD_MEDIA, Some(Page::Features))),
        Problem::NoCapture => Some((texts::ERROR_RECORD_CAPTURE, None)),
        Problem::NoEncoder => Some((texts::ERROR_RECORD_ENCODER, None)),
        Problem::DiskFull => Some((texts::MOVIE_FAILED_SPACE, None)),
        Problem::SourceGone | Problem::Nothing | Problem::Other { .. } => None,
    }
}

impl App {
    /// Something from one of the programs that record. Each has a number, and those that nobody needs any more are not
    /// heard.
    pub(super) fn hear_recorder(&mut self, client: u32, told: Told) -> Result<()> {
        let filming = self.filming.as_ref().filter(|filming| filming.crew.is(client));
        let Some(filming) = filming else { return self.hear_replay(client, told) };
        let is_thrown_away = filming.is_unwanted || filming.is_restarting;
        let (message, pixels) = match told {
            Told::Said(message, pixels) => (message, pixels),
            Told::Gone => return self.lose_recorder(),
        };
        match message {
            FromRecorder::Ready { is_slow, .. } => {
                if let Some(filming) = &mut self.filming {
                    filming.is_slow = is_slow;
                }
                self.report.say("film-prepared", &[now(), is_slow.into()]);
                Ok(())
            }
            FromRecorder::Started => self.step_film(Event::Started),
            FromRecorder::Progress { seconds, bytes, microphone, .. } => self.show_progress(seconds, bytes, microphone),
            // It has ended by itself just when somebody has thrown it away, which is told next.
            FromRecorder::Finished { .. } | FromRecorder::Failed { .. } if is_thrown_away => Ok(()),
            FromRecorder::Finished { movie, ending, poster } => self.take_film(movie, ending, poster, pixels),
            FromRecorder::Discarded => self.go_on_without_movie(),
            FromRecorder::Failed { problem } => self.fail_film(&problem),
            FromRecorder::Denied { device, is_forbidden } => self.go_without(device, is_forbidden),
            FromRecorder::CameraChanged { look } => self.take_camera(look),
        }
    }

    /// What was told about the recording of the moment.
    fn show_progress(&mut self, seconds: f64, bytes: u64, level: Option<f32>) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        let film = &mut filming.film;
        film.show_level(&self.easel, level)?;
        if film.state.is_running() && film.show_progress(&self.easel, &self.settings, seconds, bytes)? {
            self.report.say("film-time", &[(seconds * 1000.0) as i64, i64::try_from(bytes).unwrap_or(i64::MAX)]);
            return self.show_in_tray();
        }
        Ok(())
    }

    /// The movie is finished, whether somebody has asked for that or not.
    fn take_film(&mut self, movie: Recorded, ending: Ending, size: (u32, u32), pixels: Vec<u8>) -> Result<()> {
        let Some(mut filming) = self.filming.take() else { return Ok(()) };
        let (monitor, origin, source) = (filming.monitor, filming.film.area(), filming.source.clone());
        let workshop = filming.crew.workshop.take();
        // All windows go before the thumbnail comes.
        drop(filming);
        self.tell_phase()?;
        self.rest_soon();
        self.follow_replay()?;
        let Some(workshop) = workshop else { return Ok(()) };
        let format = self.settings.get(&key::RECORD_FORMAT);
        self.deliver_movie(Reel { workshop, movie, poster: poster(size, pixels), monitor, origin, source, format })?;
        match ending {
            Ending::Asked => Ok(()),
            Ending::SourceGone => self.tell(texts::RECORD_ENDED_SOURCE_GONE.get(), monitor),
            Ending::DiskFull => self.tell(texts::RECORD_ENDED_DISK_FULL.get(), monitor),
            Ending::Broken => self.tell(texts::RECORD_ENDED_FAILED.get(), monitor),
        }
    }

    /// The movie that nobody wanted is gone.
    fn go_on_without_movie(&mut self) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        if !filming.is_restarting {
            self.end_filming();
            return Ok(());
        }
        filming.is_restarting = false;
        filming.crew.start_over();
        if let Some(workshop) = filming.crew.workshop.take() {
            self.clear_away(workshop);
        }
        self.make_workshop();
        Ok(())
    }

    fn fail_film(&mut self, problem: &Problem) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        let (phase, monitor) = (filming.film.state.phase(), filming.monitor);
        // There was nothing that it could begin with. Why that is so it has said before.
        if phase == Phase::Starting && *problem == Problem::Nothing {
            return Ok(());
        }
        // Names no file, and nothing that is on the screen.
        self.report.note("film-problem", &format!("{problem:?}"));
        filming.crew.start_over();
        // The replay may have the only encoder that there is.
        if *problem == Problem::NoEncoder && self.hold_replay()? {
            self.get_ready();
            self.ask_to_begin();
            return Ok(());
        }
        match phase {
            Phase::Ready | Phase::Counting(_) => {
                // Without these there is nothing that the user could choose instead. Everything else is tried again
                // when the movie begins.
                if matches!(problem, Problem::NoMedia | Problem::NoCapture) {
                    self.end_filming();
                }
                words(problem).map_or(Ok(()), |words| self.tell_more(words, monitor))
            }
            Phase::Starting => {
                self.end_filming();
                self.tell_more(words(problem).unwrap_or((texts::ERROR_RECORD_START, None)), monitor)
            }
            Phase::Running | Phase::Paused | Phase::Finishing => self.rescue_film(),
        }
    }

    /// The other program has come to a sudden end.
    fn lose_recorder(&mut self) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        filming.crew.dismiss();
        if filming.is_unwanted || filming.is_restarting {
            let begins_again = filming.is_restarting;
            self.go_on_without_movie()?;
            // The next one gets as much time as this one.
            return if begins_again { self.start_film() } else { Ok(()) };
        }
        let (phase, monitor) = (filming.film.state.phase(), filming.monitor);
        self.report.note("film-problem", "gone");
        match phase {
            // Nothing is lost yet. If it happens again, it waits until the movie is to begin.
            Phase::Ready | Phase::Counting(_) => {
                if !std::mem::replace(&mut filming.has_failed, true) {
                    self.hire();
                }
                Ok(())
            }
            Phase::Starting => {
                self.end_filming();
                self.tell(texts::ERROR_RECORD_START.get(), monitor)
            }
            Phase::Running | Phase::Paused | Phase::Finishing => self.rescue_film(),
        }
    }

    /// The other program says nothing any more. It gets a moment to finish what it has begun, and everything else
    /// follows from its end, which is always told.
    pub(super) fn lose_hope(&mut self) {
        self.report.note("film-problem", "silent");
        if let Some(filming) = &mut self.filming {
            filming.crew.let_go();
        }
    }

    /// The movie has not been finished, but everything is there up to the last moment before that.
    fn rescue_film(&mut self) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        filming.film.state.end();
        if filming.crew.let_go() {
            // As long as the other program is there it may still write. Its end is told, and then this goes on.
            filming.film.finish(&self.easel, &self.settings)?;
            return self.tell_phase();
        }
        let (monitor, origin) = (filming.monitor, filming.film.area());
        let workshop = filming.crew.workshop.take();
        self.filming = None;
        self.tell_phase()?;
        self.rest_soon();
        if let Some(workshop) = workshop {
            self.rescue(workshop, monitor, origin, texts::RECORD_ENDED_FAILED);
        }
        self.follow_replay()
    }

    /// The user does not let programs use it, or it does not work. Everything else goes on without it, and it is off
    /// again, so that nobody records in silence by mistake.
    pub(super) fn go_without(&mut self, device: Device, is_forbidden: bool) -> Result<()> {
        let film = self.filming.as_ref().map(|filming| filming.monitor);
        let monitor = film.unwrap_or_else(|| self.monitor_with_pointer());
        let (change, words) = match (device, is_forbidden) {
            (Device::Microphone, true) => {
                (Change::Microphone(false), (texts::RECORD_MICROPHONE_DENIED, Some(Page::Microphones)))
            }
            (Device::Microphone, false) => (Change::Microphone(false), (texts::RECORD_MICROPHONE_BROKEN, None)),
            (Device::Camera, true) => (Change::Camera(false), (texts::RECORD_CAMERA_DENIED, Some(Page::Cameras))),
            (Device::Camera, false) => (Change::Camera(false), (texts::RECORD_CAMERA_BROKEN, None)),
        };
        self.change_film(change)?;
        self.tell_more(words, monitor)
    }

    /// The user has moved the window of the camera, or has changed it there.
    fn take_camera(&mut self, look: Option<CameraLook>) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        remember_camera(&mut self.settings, look.as_ref());
        // It looks like that already, so nobody has to tell the other program.
        filming.crew.know_camera(look);
        self.change(key::SHOWS_CAMERA.name)?;
        self.tell_studio();
        Ok(())
    }
}
