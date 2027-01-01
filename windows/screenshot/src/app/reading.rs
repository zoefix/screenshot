//! From an area to its text.

use std::thread;
use std::time::Duration;

use screenshot_output::Shot;
use screenshot_reading::{Problem, Reading, for_clipboard};
use screenshot_settings::key;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{BOOL, Error, Result};

use super::{AGAIN, App, MOST_TRIES};
use crate::geometry::Area;
use crate::notice::Notice;
use crate::output::copy_text;
use crate::reading::{Action, Card, Manner, open_page};
use crate::report::now;
use crate::texts;

/// Whoever waits longer than this wants to know why.
const PATIENCE: Duration = Duration::from_millis(400);
/// Somebody who listens to the computer needs the card for at least so many seconds.
const LISTENING: u32 = 60;

impl App {
    /// Reads an image, copies what is written in it, and shows the card with the text next to where it was.
    pub(super) fn read(&mut self, shot: Shot, origin: Area, monitor: usize) -> Result<()> {
        let number =
            self.desk.begin(shot, move |app, number, result| app.take_reading(number, result, origin, monitor));
        self.report.say("reading", &[now()]);
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            thread::sleep(PATIENCE);
            mail.run(move |app| app.say_that_it_takes_time(number, monitor));
        });
        Ok(())
    }

    fn say_that_it_takes_time(&mut self, number: u32, monitor: usize) -> Result<()> {
        let slot = self.slots.get(monitor).or(self.slots.first());
        if let Some(slot) = slot.filter(|_| self.desk.is_waiting_for(number)) {
            let is_secret = self.settings.get(&key::EXCLUDE_OWN_WINDOWS);
            let text = texts::READ_READING.get();
            // It stays until there is an answer, and there always is one.
            self.desk.notice = Some(Notice::words(&self.easel, &slot.curtain.monitor, text, is_secret, self.is_calm)?);
        }
        Ok(())
    }

    fn take_reading(
        &mut self,
        number: u32,
        result: std::result::Result<Reading, Problem>,
        origin: Area,
        monitor: usize,
    ) -> Result<()> {
        if !self.desk.finish(number) {
            return Ok(());
        }
        let reading = match result {
            Ok(reading) => reading,
            Err(Problem::Stopped) => return Ok(()),
            Err(problem) => {
                self.report.note("unread", &format!("{problem:?}"));
                return self.tell(texts::READ_FAILED.get(), monitor);
            }
        };
        self.report.say("read", &[now(), reading.lines.len() as i64, reading.codes.len() as i64]);
        let text = reading.copied();
        if text.is_empty() {
            return self.tell(texts::READ_NOTHING.get(), monitor);
        }
        self.copy_words(&text)?;
        if let Err(error) = self.show_card(&reading, origin, monitor) {
            // The text is on the clipboard all the same.
            self.report.note("trouble", &error.to_string());
            return self.tell(texts::READ_COPIED.get(), monitor);
        }
        Ok(())
    }

    fn show_card(&mut self, reading: &Reading, origin: Area, monitor: usize) -> Result<()> {
        let Some(slot) = self.slots.get(monitor).or(self.slots.first()) else { return Ok(()) };
        let seconds = self.settings.get(&key::THUMBNAIL_SECONDS).clamp(2, 60);
        let manner = Manner {
            seconds: if is_listening() { seconds.max(LISTENING) } else { seconds },
            is_secret: self.settings.get(&key::EXCLUDE_OWN_WINDOWS),
            is_calm: self.is_calm,
        };
        let card = Card::new(&self.easel, reading, origin, &slot.curtain.monitor, manner)?;
        // Somebody may have begun to select something else, and nothing comes between them and the frozen screen.
        card.show(self.visit.as_ref().map(|_| slot.curtain.window));
        let Area { left, top, right, bottom } = card.place();
        self.report.say("text-card", &[left.into(), top.into(), right.into(), bottom.into()]);
        self.desk.card = Some(card);
        Ok(())
    }

    pub(super) fn desk_input(&mut self, message: &MSG) -> Result<()> {
        let is_covered = self.visit.is_some();
        let Some(card) = &mut self.desk.card else { return Ok(()) };
        match card.input(&self.easel, message, is_covered)? {
            Some(Action::Copy(text)) => self.copy_words(&text),
            Some(Action::Open(page)) => {
                open_page(&page);
                Ok(())
            }
            Some(Action::Close) => {
                self.desk.put_away();
                self.report.say("text-closed", &[now()]);
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Puts words on the clipboard, with the line breaks of Windows.
    pub(super) fn copy_words(&mut self, text: &str) -> Result<()> {
        // An image that still waits for the clipboard is older than this.
        self.parcel = None;
        let number = self.desk.next_copy();
        self.try_to_copy(for_clipboard(text), number, 0)
    }

    /// Another program may just be using the clipboard. Then it is tried again in a moment, unless there is something
    /// newer.
    fn try_to_copy(&mut self, text: String, number: u32, tries: u32) -> Result<()> {
        if !self.desk.is_last_copy(number) {
            return Ok(());
        }
        if self.leaves_clipboard || copy_text(self.window, &text) {
            self.report.say("text", &[now(), i64::from(tries)]);
            return Ok(());
        }
        if tries == MOST_TRIES {
            return Err(Error::new(E_FAIL, "nobody gives the clipboard free"));
        }
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(AGAIN.into()));
            mail.run(move |app| app.try_to_copy(text, number, tries + 1));
        });
        Ok(())
    }
}

/// Whether a program reads the screen to the user.
fn is_listening() -> bool {
    let mut is_listening = BOOL(0);
    let (place, flags) = (Some((&raw mut is_listening).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    // SAFETY: The system writes a BOOL.
    unsafe { SystemParametersInfoW(SPI_GETSCREENREADER, 0, place, flags).is_ok() && is_listening.as_bool() }
}
