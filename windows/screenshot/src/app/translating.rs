//! Everything that leads to a translation, and from there on to the clipboard, into a file, onto the screen or into the
//! editor.

use std::thread;

use screenshot_output::Style;
use screenshot_settings::{Pane, key};
use screenshot_translation::Said;
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_TIMER};
use windows::core::Result;

use super::delivery::{Delivery, Wish};
use super::{App, CHANGED, KEYBOARD};
use crate::history::Details;
use crate::monitors;
use crate::report::now;
use crate::resident::accent;
use crate::texts;
use crate::translation::{Around, Content, Deed, Manner, New, Spot, Way};

impl App {
    /// Has a picture translated, and shows what comes of it at `spot`. Without a picture there was no memory for it, or it
    /// makes no sense.
    pub(super) fn translate(
        &mut self,
        content: Option<Content>,
        details: Details,
        spot: Spot,
        monitor: usize,
    ) -> Result<()> {
        let Some(content) = content else { return self.tell(texts::CAPTURE_FAILED.get(), monitor) };
        let (width, height) = content.size();
        let points = (f64::from(width) / content.scale(), f64::from(height) / content.scale());
        let style = Style::new(&self.settings, &self.home.surroundings(), None);
        let manner = Manner {
            accent: accent(),
            edge: style.edge(points, content.is_shaped()),
            is_secret: self.settings.get(&key::EXCLUDE_OWN_WINDOWS),
            is_calm: self.is_calm,
        };
        // Somebody may have begun to select something else, and nothing comes between them and the frozen screen.
        let curtain = self.slots.get(monitor).or(self.slots.first()).map(|slot| slot.curtain.window);
        let cover = curtain.filter(|_| self.visit.is_some());
        let new = New { content, details, spot, manner };
        let mut around = Around { easel: &self.easel, settings: &mut self.settings };
        if let Err(error) = self.translation.open(&mut around, new, cover) {
            self.report.note("trouble", &error.to_string());
            return self.tell(texts::CAPTURE_FAILED.get(), monitor);
        }
        self.rest_soon();
        self.act_on_translation()
    }

    pub(super) fn translation_input(&mut self, message: &MSG) -> Result<()> {
        let mut around = Around { easel: &self.easel, settings: &mut self.settings };
        match message.message {
            CHANGED => {
                if let Some(session) = self.translation.current() {
                    session.wait_for_monitors();
                }
            }
            KEYBOARD => {
                let current = self.translation.current();
                if let Some(session) = current.filter(|session| session.window() == message.hwnd) {
                    session.take_note_of_keyboard(&mut around, message.wParam.0 != 0)?;
                }
            }
            _ => self.translation.input(&mut around, message)?,
        }
        self.act_on_translation()?;
        // While a menu is open, nobody hears that something has arrived. The mouse and the keys can have opened one.
        if message.message == WM_TIMER { Ok(()) } else { self.receive() }
    }

    /// The program that works for the translation with this number has said something, in the run with the other one.
    pub fn hear_translation(&mut self, number: u32, run: u32, said: Said) -> Result<()> {
        let mut around = Around { easel: &self.easel, settings: &mut self.settings };
        self.translation.hear(&mut around, number, run, said)?;
        self.act_on_translation()
    }

    /// The program with the settings has ended, so whoever was there is back.
    pub(super) fn return_to_translation(&mut self) -> Result<()> {
        let mut around = Around { easel: &self.easel, settings: &mut self.settings };
        if let Some(session) = self.translation.current() {
            session.come_back(&mut around)?;
        }
        self.act_on_translation()
    }

    /// Takes the translation off the screen if it is still the one with this number.
    pub fn end_translation(&mut self, number: u32) -> Result<()> {
        if self.translation.number() != Some(number) {
            return Ok(());
        }
        self.translation.close(&self.easel)?;
        self.report.say("translation-closed", &[now()]);
        self.rest_soon();
        Ok(())
    }

    fn act_on_translation(&mut self) -> Result<()> {
        let mut changed = false;
        for deed in self.translation.take_deeds() {
            match deed {
                Deed::Take(way) => self.take_translation(way)?,
                Deed::CopyText(text) => self.copy_words(&text)?,
                Deed::CopyAndTell(text) => {
                    self.copy_words(&text)?;
                    self.tell(texts::READ_COPIED.get(), self.monitor_at(monitors::pointer()))?;
                }
                Deed::OpenSettings => self.show_settings(Pane::Translation)?,
                Deed::Change(name) => {
                    self.change(name)?;
                    changed = true;
                }
                Deed::Report(word, numbers) => self.report.say(word, &numbers),
                Deed::Close => {
                    if let Some(number) = self.translation.number() {
                        self.end_translation(number)?;
                    }
                }
            }
        }
        if changed {
            self.tell_studio();
        }
        Ok(())
    }

    /// A translated picture goes the way of every other one: with the same look, to the same places, and into the history.
    /// What it was made from stays as it is.
    fn take_translation(&mut self, way: Way) -> Result<()> {
        let number = self.translation.number();
        let Some(session) = self.translation.current() else { return Ok(()) };
        let (content, words) = session.parts();
        let (place, details, is_new) = (session.place(), session.details().clone(), session.take_is_new());
        let (wish, ends) = match way {
            Way::Copy => (Wish::Copy, false),
            Way::Save => (Wish::Save, false),
            Way::Pin => (Wish::Pin, true),
            Way::Edit => (Wish::Edit, true),
        };
        let monitor = self.monitor_at(place.middle());
        let delivery = Delivery { translation: number.filter(|_| ends), ..Delivery::new(wish, monitor, place) };
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            let shot = content.composed(&words);
            mail.run(move |app| match shot {
                Some(shot) => {
                    app.deliver_known(delivery, shot, details, is_new);
                    Ok(())
                }
                None => app.tell(texts::CAPTURE_FAILED.get(), monitor),
            });
        });
        Ok(())
    }
}
