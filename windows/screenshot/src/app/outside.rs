//! The other programs of the app: the one with the windows, and the one that looks for new versions.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use screenshot_output::{self as output, Failure};
use screenshot_settings::{BackdropChoice, FromStudio, Pane, StudioWindow, ToStudio, UpdateState, key};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::Result;

use super::arrivals::Arrival;
use super::{App, Setup};
use crate::commands::Command;
use crate::monitors;
use crate::report::now;
use crate::studio::{self, Studio, UpdateOrder};
use crate::texts;

/// How often to look for a new version, in seconds.
const SOMETIMES: f64 = 6.0 * 60.0 * 60.0;

/// What the program with the windows is asked to show.
#[derive(Debug, Clone)]
pub struct Wanted {
    window: StudioWindow,
    /// Of the settings. None for the one that they have shown last.
    pane: Option<Pane>,
    /// The one that the editor opens.
    capture: Option<String>,
    /// The path of the one to cut.
    movie: Option<String>,
}

fn seconds_since_1970() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |time| time.as_secs_f64())
}

fn unknown_failure() -> UpdateState {
    UpdateState::Failed { news: None, problem: "update.failed.unknown".to_owned() }
}

impl App {
    /// What there is to say at the start.
    pub(super) fn greet(&mut self, setup: Option<Setup>) {
        let thumbnails = self.home.thumbnails.clone();
        let (settings, surroundings) = (self.settings.clone(), self.home.surroundings());
        thread::spawn(move || {
            crate::thumbnail::tidy(&thumbnails);
            output::tidy_backdrops(&settings, &surroundings);
        });
        let _ = self.look_after_history();
        match setup {
            Some(Setup::Updated) => {
                let _ = self.tell(&texts::UPDATED.with(crate::VERSION), self.monitor_at(monitors::pointer()));
            }
            Some(Setup::Failed) => {
                self.update = unknown_failure();
                self.announce_in_windows(texts::UPDATE_FAILED.get(), texts::UPDATE_FAILED_BODY.get());
            }
            None => {}
        }
        if self.is_check {
            return;
        }
        if !self.settings.get(&key::GUIDE_DONE) {
            let _ = self.show_studio(StudioWindow::Guide);
        }
        self.look_for_updates(false);
    }

    // MARK: Windows

    pub(super) fn show_studio(&mut self, window: StudioWindow) -> Result<()> {
        self.show_in_studio(window, None)
    }

    /// `capture` is the one that the editor opens.
    pub(super) fn show_in_studio(&mut self, window: StudioWindow, capture: Option<String>) -> Result<()> {
        self.ask_studio(Wanted { window, pane: None, capture, movie: None })
    }

    /// Opens the settings at one of their pages.
    pub(super) fn show_settings(&mut self, pane: Pane) -> Result<()> {
        self.ask_studio(Wanted { window: StudioWindow::Settings, pane: Some(pane), capture: None, movie: None })
    }

    /// Opens a movie to be cut, or to make another file of it.
    pub(super) fn show_movie_in_studio(&mut self, movie: &Path) -> Result<()> {
        let movie = Some(movie.to_string_lossy().into_owned());
        self.ask_studio(Wanted { window: StudioWindow::Movie, pane: None, capture: None, movie })
    }

    fn ask_studio(&mut self, wanted: Wanted) -> Result<()> {
        // Whatever becomes of its thumbnail, somebody works with it now.
        if let Some(id) = &wanted.capture {
            self.keeper.hold(id);
        }
        if self.studio.is_none() {
            self.studios += 1;
            let (mail, number) = (self.mail.0.clone(), self.studios);
            match Studio::start(number, move |message| mail.post(Arrival::Studio(number, message))) {
                Ok(studio) => {
                    let surroundings = self.home.surroundings();
                    let text = |path: PathBuf| path.to_string_lossy().into_owned();
                    studio.say(ToStudio::About {
                        version: crate::VERSION.to_owned(),
                        save_folder: text(surroundings.save_folder),
                        backdrops: text(surroundings.backdrops),
                        wallpaper: surroundings.wallpaper.map(text),
                        history: text(self.home.history.clone()),
                    });
                    self.studio = Some(studio);
                    self.tell_studio();
                    let mail = self.mail.0.clone();
                    // Only the system knows, and it has to try.
                    thread::spawn(move || output::available_formats().map(|names| mail.post(Arrival::Formats(names))));
                }
                Err(error) => {
                    self.report.note("no-studio", &error.kind().to_string());
                    return Ok(());
                }
            }
        }
        if let Some(studio) = &mut self.studio {
            // Otherwise its window would stay behind the one that is in front.
            // SAFETY: Only names the process.
            let _ = unsafe { AllowSetForegroundWindow(studio.process()) };
            let Wanted { window, pane, capture, movie } = wanted.clone();
            studio.show(window, pane, capture, movie);
            self.asked = Some(wanted);
            self.report.say("studio", &[now()]);
        }
        Ok(())
    }

    /// Everything that may have changed.
    pub(super) fn tell_studio(&self) {
        if let Some(studio) = &self.studio {
            studio.say(ToStudio::Settings { values: self.settings.values() });
            studio.say(ToStudio::TakenKeys { names: self.taken.iter().map(|&name| name.to_owned()).collect() });
            studio.say(ToStudio::Update(self.update.clone()));
        }
    }

    /// The guide waits for it.
    pub(super) fn tell_studio_of_capture(&self) {
        if let Some(studio) = &self.studio {
            studio.say(ToStudio::Tried);
        }
    }

    /// It ends. `shown` is how often it has heard that somebody wants to see something, if it was able to say that.
    fn part_from_studio(&mut self, shown: Option<u32>) -> Result<()> {
        let studio = self.studio.take();
        self.report.say("studio-closed", &[now()]);
        // Nobody waits for an answer any more.
        self.trial = None;
        // Somebody may have been typing a new hot key.
        self.register_keys();
        // The next one shows what it has missed. Nobody gets another one after it has come to a sudden end.
        let has_missed_some = studio.zip(shown).is_some_and(|(studio, shown)| studio.has_missed_some(shown));
        match self.asked.take().filter(|_| has_missed_some) {
            Some(wanted) => self.ask_studio(wanted),
            None => self.return_to_translation(),
        }
    }

    pub(super) fn hear_studio(&mut self, number: u32, message: Option<FromStudio>) -> Result<()> {
        if self.studio.as_ref().is_none_or(|studio| studio.number() != number) {
            // One from before is gone at last.
            return Ok(());
        }
        let Some(message) = message else { return self.part_from_studio(None) };
        match message {
            FromStudio::Leaving { shown } => self.part_from_studio(Some(shown))?,
            FromStudio::Change { name, value } => {
                let result = self.settings.change(&name, value.as_ref());
                if result.is_ok() {
                    self.change(&name)?;
                }
                self.tell_studio();
            }
            FromStudio::PauseKeys { is_paused: true } => self.keys.release(),
            FromStudio::PauseKeys { is_paused: false } => {
                self.register_keys();
                self.tell_studio();
            }
            FromStudio::AddBackdrop { path } => {
                let (mail, surroundings) = (self.mail.0.clone(), self.home.surroundings());
                thread::spawn(move || {
                    mail.post(Arrival::Backdrop(output::add_backdrop(&PathBuf::from(path), &surroundings)));
                });
            }
            FromStudio::Capture => self.perform(Command::Capture)?,
            FromStudio::GuideDone => {
                self.settings.set(&key::GUIDE_DONE, true);
                self.save_settings();
            }
            FromStudio::CheckForUpdates => self.look_for_updates(true),
            FromStudio::InstallUpdate => self.ask_updater(UpdateOrder::Install),
            FromStudio::SkipVersion { version } => {
                self.settings.set(&key::SKIPPED_VERSION, version);
                self.save_settings();
                self.update = UpdateState::Unknown;
                self.tell_studio();
            }
            FromStudio::Use { captures, action, scale } => self.use_captures(captures, action, scale)?,
            FromStudio::Made { path } => {
                self.report.note("made", &path);
                let path = PathBuf::from(path);
                if self.settings.get(&key::COPY_RECORDING) && path.is_absolute() && path.is_file() {
                    self.copy_movie(path)?;
                }
            }
            FromStudio::Import { paths } => self.import_files(paths.into_iter().map(PathBuf::from).collect())?,
            FromStudio::ModelKey { id, action, access } => self.use_model_key(id, action, access),
            FromStudio::LookAtAssistants => self.look_at_assistants(),
        }
        Ok(())
    }

    pub(super) fn take_backdrop(&mut self, result: std::result::Result<String, Failure>) -> Result<()> {
        match result {
            Ok(name) => {
                self.settings.set(&key::BACKDROP_PICTURE, name);
                self.settings.set(&key::BACKDROP, BackdropChoice::Picture);
                self.change(key::BACKDROP_PICTURE.name)?;
                self.tell_studio();
            }
            Err(failure) => {
                self.report.note("failure", &failure.to_string());
                if let Some(studio) = &self.studio {
                    studio.say(ToStudio::Problem { problem: failure.text.to_owned() });
                }
            }
        }
        Ok(())
    }

    // MARK: New versions

    /// Where Windows shows what programs have to say while nobody works with them.
    fn announce_in_windows(&mut self, title: &str, body: &str) -> bool {
        let is_taken = self.tray.announce(title, body);
        self.report.say("announced", &[is_taken.into()]);
        is_taken
    }

    /// `is_wanted` stands for somebody who waits for the answer.
    pub(super) fn look_for_updates(&mut self, is_wanted: bool) {
        let last = self.settings.get(&key::LAST_UPDATE_CHECK);
        let now = seconds_since_1970();
        // A clock that was set back must not stop this for years.
        let is_time = now - last >= SOMETIMES || last > now;
        if is_wanted || (self.settings.get(&key::CHECK_FOR_UPDATES) && is_time && !self.is_check) {
            self.settings.set(&key::LAST_UPDATE_CHECK, now);
            self.save_settings();
            if is_wanted {
                self.update = UpdateState::Checking;
                self.tell_studio();
            }
            self.ask_updater(UpdateOrder::Check);
        }
    }

    fn ask_updater(&mut self, order: UpdateOrder) {
        if self.is_updating {
            return;
        }
        let mail = self.mail.0.clone();
        match studio::update(order, move |state| mail.post(Arrival::Update(state))) {
            Ok(()) => self.is_updating = true,
            Err(error) => {
                self.report.note("no-updater", &error.kind().to_string());
                self.update = unknown_failure();
                self.tell_studio();
            }
        }
    }

    pub(super) fn hear_updater(&mut self, state: Option<UpdateState>) {
        let Some(state) = state else {
            self.is_updating = false;
            // It has ended without an answer.
            if matches!(self.update, UpdateState::Checking | UpdateState::Loading { .. }) {
                self.update = unknown_failure();
                self.tell_studio();
            }
            return;
        };
        let is_asked = matches!(self.update, UpdateState::Checking);
        if let UpdateState::Available { news } = &state {
            // Nobody hears again about a version that they do not want, unless they ask.
            if !is_asked && self.settings.get(&key::SKIPPED_VERSION) == news.version {
                return;
            }
            let is_known = self.settings.get(&key::ANNOUNCED_VERSION) == news.version;
            if !is_asked
                && !is_known
                && self.announce_in_windows(&texts::UPDATE_TITLE.with(&news.version), texts::UPDATE_BODY.get())
            {
                self.settings.set(&key::ANNOUNCED_VERSION, news.version.clone());
                self.save_settings();
            }
        } else if !is_asked && matches!(state, UpdateState::Failed { news: None, .. }) {
            // Without a network there is nothing to say as long as nobody has asked.
            return;
        }
        self.update = state;
        self.tell_studio();
    }
}
