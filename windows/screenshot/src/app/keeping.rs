//! What the history has to do with everything else.

use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use screenshot_output::{Failure, Foreign, Shot, open_picture};
use screenshot_settings::{CaptureAction, StudioWindow, ToStudio};
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::core::{Error, Result};

use super::arrivals::Mailbox;
use super::pinning::Pinned;
use super::{AGAIN, App, MOST_TRIES};
use crate::history::{Details, Made, Workshop, copy_files, middle};
use crate::monitors;
use crate::output::copy_text;
use crate::texts::Text;
use crate::translation::{Content, Spot};

/// Each of them opens a window.
const MOST_IMPORTS: usize = 10;
/// How far one image lies from the next when several are pinned at once, in points.
const STEP: f32 = 24.0;
/// Percent. With less than this left in the battery, nothing is read that nobody waits for.
const LEAST_POWER: u8 = 20;

/// Texts of captures on their way to the clipboard. One is read after the other, because each takes up as much memory as its
/// picture.
struct Gathering {
    captures: Vec<String>,
    /// How many of them were read.
    count: usize,
    texts: Vec<String>,
    has_failed: bool,
}

/// Puts something on the clipboard, and tells whether that has worked.
pub(super) type Copying = Box<dyn Fn(HWND) -> bool + Send>;

/// Always true at the mains, and on a computer without a battery.
fn has_power() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: Only fills in the structure.
    let is_known = unsafe { GetSystemPowerStatus(&mut status) }.is_ok();
    // 0 stands for the battery, and 255 percent for a state that nobody knows.
    !is_known || status.ACLineStatus != 0 || status.BatteryLifePercent >= LEAST_POWER
}

impl App {
    fn workshop(&self) -> Workshop {
        Workshop {
            keeper: self.keeper.clone(),
            settings: self.settings.clone(),
            surroundings: self.home.surroundings(),
            folder: self.home.thumbnails.clone(),
        }
    }

    pub(super) fn answer(&self, message: ToStudio) {
        if let Some(studio) = &self.studio {
            studio.say(message);
        }
    }

    // MARK: Using captures

    /// Does something with captures that were chosen in the history or in the editor. `ToStudio::Used` is the answer.
    pub(super) fn use_captures(&mut self, captures: Vec<String>, action: CaptureAction, scale: f64) -> Result<()> {
        if action == CaptureAction::Text {
            return self.read_next(Gathering { captures, count: 0, texts: Vec::new(), has_failed: false });
        }
        let (workshop, mail) = (self.workshop(), self.mail.0.clone());
        thread::spawn(move || {
            let made = workshop.make(&captures, action, scale);
            mail.run(move |app| app.hand_over(captures, action, made));
        });
        Ok(())
    }

    fn hand_over(
        &mut self,
        captures: Vec<String>,
        action: CaptureAction,
        made: std::result::Result<Made, Failure>,
    ) -> Result<()> {
        let mut files = Vec::new();
        match made {
            Ok(Made::Parcel(parcel)) => {
                // A newer image takes the place of one that is still waiting.
                self.parcel = Some((parcel, 0));
                self.put_on_clipboard()?;
            }
            Ok(Made::List(list)) => self.copy_patiently(Box::new(move |window| copy_files(window, &list)), 0)?,
            Ok(Made::Files(list)) => files = list,
            Ok(Made::Images(images)) if action == CaptureAction::Translate => self.translate_first(images)?,
            Ok(Made::Images(images)) => self.pin_in_the_middle(images)?,
            Ok(Made::Capture(id)) => self.show_in_studio(StudioWindow::Editor, Some(id))?,
            Err(failure) => {
                self.report.note("failure", &failure.to_string());
                self.answer(ToStudio::Problem { problem: failure.text.to_owned() });
                return Ok(());
            }
        }
        let files = files.into_iter().map(|file| file.to_string_lossy().into_owned()).collect();
        self.answer(ToStudio::Used { captures, action, files });
        Ok(())
    }

    /// Another program may just have the clipboard, and then this tries again in a moment.
    pub(super) fn copy_patiently(&mut self, copy: Copying, tries: u32) -> Result<()> {
        if self.leaves_clipboard || copy(self.window) {
            return Ok(());
        }
        if tries == MOST_TRIES {
            return Err(Error::new(E_FAIL, "nobody gives the clipboard free"));
        }
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(AGAIN.into()));
            mail.run(move |app| app.copy_patiently(copy, tries + 1));
        });
        Ok(())
    }

    /// On the monitor with the pointer, which is where somebody has just asked for it.
    fn pin_in_the_middle(&mut self, images: Vec<(String, Shot, Details)>) -> Result<()> {
        let (pointer, monitors) = (monitors::pointer(), self.monitors());
        let index = monitors.iter().position(|monitor| monitor.place.contains(pointer)).unwrap_or(0);
        let Some(monitor) = monitors.get(index) else { return Ok(()) };
        let free = monitor.work.moved(monitor.place.left, monitor.place.top);
        for (number, (id, shot, details)) in images.into_iter().enumerate() {
            let factor = f64::from(monitor.scale) / shot.scale;
            let size = (f64::from(shot.width) * factor, f64::from(shot.height) * factor);
            let step = (STEP * monitor.scale * number as f32).round() as i32;
            let origin = middle(free, size, step);
            self.pin(Pinned { origin, shot, monitor: index, details, capture: Some(id) })?;
        }
        Ok(())
    }

    /// There is never more than one of them.
    fn translate_first(&mut self, images: Vec<(String, Shot, Details)>) -> Result<()> {
        let Some((_, shot, details)) = images.into_iter().next() else { return Ok(()) };
        let monitor = self.monitor_at(monitors::pointer());
        self.translate(Content::new(shot), details, Spot::Middle, monitor)
    }

    // MARK: What is written in them

    fn read_next(&mut self, gathering: Gathering) -> Result<()> {
        let Some(id) = gathering.captures.get(gathering.count).cloned() else {
            return self.finish_gathering(gathering);
        };
        let (workshop, mail) = (self.workshop(), self.mail.0.clone());
        thread::spawn(move || {
            if let Some(text) = workshop.known_text(&id) {
                return mail.run(move |app| app.take_text(gathering, Some(text)));
            }
            // Only what can be seen: what is covered or cropped away has no text.
            let image = workshop.image(&id);
            mail.run(move |app| match image {
                Ok(image) => {
                    app.desk.ask(image, move |app, reading| {
                        app.take_text(gathering, reading.ok().map(|reading| reading.copied()))
                    });
                    Ok(())
                }
                Err(_) => app.take_text(gathering, None),
            });
        });
        Ok(())
    }

    fn take_text(&mut self, mut gathering: Gathering, text: Option<String>) -> Result<()> {
        gathering.count += 1;
        gathering.has_failed |= text.is_none();
        gathering.texts.extend(text.filter(|text| !text.trim().is_empty()));
        self.read_next(gathering)
    }

    fn finish_gathering(&mut self, gathering: Gathering) -> Result<()> {
        let Gathering { captures, texts, has_failed, .. } = gathering;
        if texts.is_empty() {
            let problem = if has_failed { "read.failed" } else { "read.nothing" };
            self.answer(ToStudio::Problem { problem: problem.to_owned() });
            return Ok(());
        }
        // Programs for Windows expect both signs at the end of a line, and some show none of them otherwise.
        let text = texts.join("\n\n").replace("\r\n", "\n").replace('\n', "\r\n");
        self.copy_patiently(Box::new(move |window| copy_text(window, &text)), 0)?;
        self.answer(ToStudio::Used { captures, action: CaptureAction::Text, files: Vec::new() });
        Ok(())
    }

    // MARK: Opening

    /// Opens one of the last captures in the editor. 0 is the newest.
    pub(super) fn edit_recent(&mut self, index: usize) -> Result<()> {
        match self.keeper.chosen(index) {
            Some(id) => self.show_in_studio(StudioWindow::Editor, Some(id)),
            None => Ok(()),
        }
    }

    /// A picture from elsewhere becomes a capture, and opens in the editor.
    pub(super) fn import(&mut self, picture: Shot) -> Result<()> {
        let (workshop, mail) = (self.workshop(), self.mail.0.clone());
        thread::spawn(move || {
            let id = workshop.import(&picture);
            mail.run(move |app| match id {
                Some(id) => app.show_in_studio(StudioWindow::Editor, Some(id)),
                None => app.refuse("history.open.failed"),
            });
        });
        Ok(())
    }

    pub(super) fn import_files(&mut self, files: Vec<PathBuf>) -> Result<()> {
        let (workshop, mail) = (self.workshop(), self.mail.0.clone());
        thread::spawn(move || {
            let mut problem = None;
            // One after the other, because each may take up hundreds of megabytes for a moment.
            for file in files.into_iter().take(MOST_IMPORTS) {
                problem = import_file(&workshop, &mail, file).or(problem);
            }
            // Once is enough to say that something did not work.
            if let Some(problem) = problem {
                mail.run(move |app| {
                    app.answer(ToStudio::Problem { problem: problem.to_owned() });
                    Ok(())
                });
            }
        });
        Ok(())
    }

    /// Nobody has a window open in which this could be said.
    fn refuse(&mut self, problem: &str) -> Result<()> {
        let pointer = monitors::pointer();
        let index = self.monitors().iter().position(|monitor| monitor.place.contains(pointer)).unwrap_or(0);
        match Text::by_key(problem) {
            Some(text) => self.tell(text.get(), index),
            None => Ok(()),
        }
    }

    // MARK: Looking after the history

    /// At the start and every hour: what is older than the user wants goes on every new day, and what waits for its text may
    /// have power by now.
    pub(super) fn look_after_history(&mut self) -> Result<()> {
        self.keeper.connect(&self.mail.0);
        self.keeper.clean_once_a_day(&self.settings);
        self.read_next_capture()
    }

    /// Finds out what is written in the next new capture, so that it can be found by it. One after the other and never while
    /// the battery is low, because nobody is waiting for it.
    pub fn read_next_capture(&mut self) -> Result<()> {
        let Some(id) = self.keeper.next_unread() else { return Ok(()) };
        if !has_power() {
            self.keeper.postpone_reading();
            return Ok(());
        }
        let (workshop, mail) = (self.workshop(), self.mail.0.clone());
        thread::spawn(move || {
            let Some(picture) = workshop.original(&id) else { return workshop.keeper.finish_reading(None) };
            mail.run(move |app| {
                app.desk.ask_quietly(picture, |app, reading| {
                    let (keeper, text) = (app.keeper.clone(), reading.ok().map(|reading| reading.text()));
                    thread::spawn(move || keeper.finish_reading(text.as_deref()));
                    Ok(())
                });
                Ok(())
            });
        });
        Ok(())
    }
}

/// Opens a picture from a file in the editor. Returns the key of a text when that did not work.
fn import_file(workshop: &Workshop, mail: &Mailbox, file: PathBuf) -> Option<&'static str> {
    let Ok(picture) = open_picture(Foreign::File(file)) else { return Some("open.failed") };
    let Some(id) = workshop.import(&picture) else { return Some("history.open.failed") };
    mail.run(move |app| app.show_in_studio(StudioWindow::Editor, Some(id)));
    None
}
