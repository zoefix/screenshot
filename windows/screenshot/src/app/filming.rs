//! From an area to its movie, and the program that makes it.

use std::fs;
use std::io;
use std::thread;
use std::time::Duration;

use screenshot_output::Source;
use screenshot_recording::{Devices, ToRecorder};
use screenshot_settings::{Settings, key};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::core::Result;

use super::App;
use super::movies::unsaved;
use super::scrolling::page_in;
use crate::canvas::Easel;
use crate::geometry::Area;
use crate::recorder::{self, Client, Purpose};
use crate::recording::{Crew, Deed, Event, Film, Phase, Start, Target, Workshop, camera_texts, sounds};
use crate::report::now;
use crate::resident::{accent, hot_keys};
use crate::texts;

/// So many pictures of the screen after something was taken off it, it is in none of them any more.
const FLUSHES: u32 = 3;
const FRAME: Duration = Duration::from_millis(17);

/// A recording, and the program that makes the movie.
#[derive(Debug)]
pub struct Filming {
    pub film: Film,
    pub crew: Crew,
    /// The number of the monitor, and the program in the area.
    pub monitor: usize,
    pub source: Source,
    pub devices: Devices,
    /// What does not belong into the movie has gone from the screen.
    is_clear: bool,
    /// What there is gets thrown away, and another movie follows.
    pub is_restarting: bool,
    /// The same, and nothing follows.
    pub is_unwanted: bool,
    /// The other program has ended before the movie began, and was started once more.
    pub has_failed: bool,
    /// It has to do without the help of a graphics card.
    pub is_slow: bool,
}

/// What is said when a recording has begun: also how to end it, because nobody finds the bar at once who cannot see it.
fn beginning(settings: &Settings) -> String {
    let key = settings.get(&key::RECORD_KEY).map(hot_keys::label);
    let stop = key.map(|key| format!("{}: {key}", texts::RECORD_STOP.get()));
    [texts::ACCESS_RECORD_RUNNING.get().to_owned()].into_iter().chain(stop).collect::<Vec<_>>().join(". ")
}

impl App {
    /// The selection is over, and the bar offers what can be in the movie. `area` is in the pixels of the monitor.
    pub(super) fn begin_filming(&mut self, index: usize, area: Area) -> Result<()> {
        if self.filming.as_ref().is_some_and(|filming| !filming.film.state.is_open()) {
            return Ok(());
        }
        self.end_filming();
        self.stop_scrolling();
        let Some(monitor) = self.monitors().get(index).cloned() else { return Ok(()) };
        let (name, bounds, scale) = (monitor.name.clone(), monitor.bounds(), monitor.scale);
        let Some(area) = area.shared_with(bounds) else { return Ok(()) };
        let target =
            if area == bounds { Target::whole(name, bounds, scale) } else { Target::new(name, area, bounds, scale) };
        let hot_key = self.settings.get(&key::RECORD_KEY);
        let label = hot_key.map(hot_keys::label).unwrap_or_default();
        let start = Start { monitor, target, accent: accent(), is_calm: self.is_calm, hot_key, label };
        let film = Film::new(&self.easel, start, &self.settings)?;
        let source = page_in(film.area());
        self.filming = Some(Filming {
            film,
            crew: Crew::default(),
            monitor: index,
            source,
            devices: Devices::default(),
            is_clear: false,
            is_restarting: false,
            is_unwanted: false,
            has_failed: false,
            is_slow: false,
        });
        self.hire();
        self.make_workshop();
        self.look_for_devices();
        self.tell_phase()
    }

    /// Does something with the recording that has this number, if it is still there.
    pub(super) fn with_film(&mut self, id: u32, work: impl FnOnce(&Easel, &mut Film) -> Result<()>) -> Result<()> {
        match &mut self.filming {
            Some(filming) if filming.film.id == id => work(&self.easel, &mut filming.film),
            _ => Ok(()),
        }
    }

    // MARK: Getting ready

    /// Starts the program that makes the movie, so that it can begin at once when somebody wants it to.
    pub(super) fn hire(&mut self) {
        let Some(filming) = &mut self.filming else { return };
        let (mail, texts) = (self.mail.0.clone(), camera_texts());
        filming.crew.hire(Client::start(Purpose::Record { texts }, move |id, told| {
            mail.run(move |app| app.hear_recorder(id, told));
        }));
        self.get_ready();
    }

    /// Makes the folder for the movie, next to where it is going to be. Nobody knows how long the disk takes.
    pub(super) fn make_workshop(&mut self) {
        let Some(filming) = &self.filming else { return };
        let (id, source) = (filming.film.id, filming.source.clone());
        let (archive, mail) = (self.archive(), self.mail.0.clone());
        thread::spawn(move || {
            let workshop = Workshop::near(&archive.folder(&source));
            mail.run(move |app| app.take_workshop(id, workshop));
        });
    }

    fn take_workshop(&mut self, id: u32, workshop: io::Result<Workshop>) -> Result<()> {
        let filming = self.filming.as_mut().filter(|filming| filming.film.id == id);
        match (workshop, filming) {
            (Ok(workshop), Some(filming)) => {
                let folder = workshop.folder.clone();
                filming.crew.workshop = Some(workshop);
                self.remember_workshop(&folder);
                self.get_ready();
                self.ask_to_begin();
            }
            (Ok(workshop), None) => self.clear_away(workshop),
            (Err(error), Some(filming)) => {
                let index = filming.monitor;
                self.end_filming();
                return self.explain(&unsaved(&error), index);
            }
            (Err(_), None) => {}
        }
        Ok(())
    }

    /// The microphones and cameras for the menus.
    fn look_for_devices(&self) {
        let Some(id) = self.filming.as_ref().map(|filming| filming.film.id) else { return };
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            let devices = recorder::devices();
            mail.run(move |app| {
                if let Some(filming) = app.filming.as_mut().filter(|filming| filming.film.id == id) {
                    filming.devices = devices;
                }
                Ok(())
            });
        });
    }

    /// Tells the other program what the movie is going to be like. It hears nothing twice.
    pub(super) fn get_ready(&mut self) {
        let Some(filming) = &mut self.filming else { return };
        let (film, crew) = (&filming.film, &mut filming.crew);
        if film.state.is_open() || film.state.phase() == Phase::Starting {
            crew.prepare(&self.settings, &film.target);
        }
        if film.state.phase() != Phase::Finishing {
            crew.show_camera(&self.settings, film.stage(), film.monitor.scale);
        }
    }

    /// The movie begins as soon as there is nothing left to wait for.
    pub(super) fn ask_to_begin(&mut self) {
        let Some(filming) = &mut self.filming else { return };
        let is_due = filming.film.state.phase() == Phase::Starting && filming.is_clear && !filming.is_restarting;
        if is_due && filming.crew.begin(&self.settings, &filming.film.target) {
            self.report.say("asked", &[now()]);
        }
    }

    // MARK: From one state to the next

    pub(super) fn step_film(&mut self, event: Event) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        let (film, crew) = (&mut filming.film, &filming.crew);
        let Some(deed) = film.state.step(event) else { return Ok(()) };
        let (easel, settings) = (&self.easel, &self.settings);
        match deed {
            Deed::Count(seconds) => film.count(easel, settings, seconds)?,
            Deed::Offer => film.offer(easel, settings)?,
            Deed::Start => self.start_film()?,
            Deed::Run => {
                film.run(easel, settings)?;
                film.announce(&beginning(settings));
                self.accompany_film()?;
            }
            Deed::Pause { is_paused } => {
                crew.say(ToRecorder::Pause { is_paused });
                film.show(easel, settings)?;
                let words = if is_paused { texts::ACCESS_RECORD_PAUSED } else { texts::ACCESS_RECORD_RUNNING };
                film.announce(words.get());
                self.accompany_film()?;
            }
            Deed::Restart => {
                crew.say(ToRecorder::Discard);
                filming.is_restarting = true;
                self.start_film()?;
            }
            Deed::Discard => {
                crew.say(ToRecorder::Discard);
                filming.is_unwanted = true;
                film.finish(easel, settings)?;
                film.announce(texts::ACCESS_RECORD_DISCARDED.get());
                self.accompany_film()?;
            }
            Deed::Stop => {
                // The other program hears of it first, or the end of the movie would show how the windows go away.
                crew.say(ToRecorder::Stop);
                film.finish(easel, settings)?;
                film.announce(texts::RECORD_FINISHING.get());
                self.accompany_film()?;
            }
            Deed::Close => {
                self.end_filming();
                return Ok(());
            }
        }
        self.tell_phase()
    }

    /// Takes everything off the screen that does not belong into the first picture, and then lets the movie begin.
    pub(super) fn start_film(&mut self) -> Result<()> {
        self.notice = None;
        let Some(filming) = &mut self.filming else { return Ok(()) };
        filming.is_clear = false;
        filming.film.start(&self.easel, &self.settings, sounds(&self.settings))?;
        let (id, is_slow, mail) = (filming.film.id, filming.is_slow, self.mail.0.clone());
        if !filming.crew.is_there() {
            self.hire();
        }
        if is_slow {
            // Two movies at a time would be too much.
            self.hold_replay()?;
        }
        // Clicks and keys need windows of their own, which have to be there by then.
        self.accompany_film()?;
        thread::spawn(move || {
            for _ in 0..FLUSHES {
                // SAFETY: Only waits until the system has drawn the screen once more.
                if unsafe { DwmFlush() }.is_err() {
                    thread::sleep(FRAME);
                }
            }
            mail.run(move |app| {
                if let Some(filming) = app.filming.as_mut().filter(|filming| filming.film.id == id) {
                    filming.is_clear = true;
                }
                app.ask_to_begin();
                Ok(())
            });
        });
        Ok(())
    }

    /// Clicks and keys are shown as long as something is recorded, if the user wants that.
    pub(super) fn accompany_film(&mut self) -> Result<()> {
        let Some(filming) = &mut self.filming else { return Ok(()) };
        let (id, hands, fields) = (filming.film.id, self.mail.0.clone(), self.mail.0.clone());
        filming.film.accompany(
            &self.easel,
            &self.settings,
            move |heard| hands.run(move |app| app.with_film(id, |easel, film| film.hear(easel, &heard))),
            move |answer| fields.run(move |app| app.with_film(id, |easel, film| film.answer(easel, answer))),
        )
    }

    /// The program ends. A movie that has begun is made whole at the next start, and nothing else is left behind.
    pub(super) fn leave_film(&mut self) {
        let Some(mut filming) = self.filming.take() else { return };
        filming.crew.dismiss();
        let workshop = filming.crew.workshop.take().filter(|_| filming.film.state.is_open());
        // If the other program has not let go of it yet, the next start clears it away.
        if let Some(Workshop { folder }) = workshop
            && fs::remove_dir_all(&folder).is_ok()
        {
            self.forget_workshop(&folder);
        }
    }

    /// Nobody wants to record this any more, or there is nothing left that could be recorded.
    pub(super) fn end_filming(&mut self) {
        let Some(mut filming) = self.filming.take() else { return };
        // The other program lets go of its files when nobody wants anything of it any more.
        filming.crew.dismiss();
        if let Some(workshop) = filming.crew.workshop.take() {
            self.clear_away(workshop);
        }
        drop(filming);
        // Whatever goes wrong with these, the recording is over.
        let _ = self.tell_phase().and(self.follow_replay());
        self.rest_soon();
    }
}
