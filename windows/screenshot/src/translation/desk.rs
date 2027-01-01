//! Puts translations on the screen, one at a time: a new one takes the place of the one before.

use std::sync::Arc;

use screenshot_settings::Settings;
use screenshot_translation::Said;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{MSG, WM_TIMER};
use windows::core::Result;

use super::assistant::Room;
use super::helper::Helper;
use super::keys::KeyRing;
use super::plan::{Planner, User};
use super::session::{Around, Deed, LEAVE_TIMER, New, Session};
use super::worker::{Tell, Workbench};
use crate::app::Mailbox;
use crate::canvas::Easel;
use crate::floating::Floating;
use crate::resident::country;
use crate::texts;

#[derive(Debug)]
pub struct Desk {
    mail: Mailbox,
    /// Where an assistant waits that somebody is probably about to need.
    room: Room,
    /// How many translations there have been. This is the number of the last one.
    count: u32,
    current: Option<Session>,
    /// What is left of others, until it has faded away.
    leaving: Vec<Floating>,
}

fn user() -> User {
    User { language: texts::language().to_owned(), preferred: texts::preferred(), country: country() }
}

impl Desk {
    pub fn new(mail: Mailbox) -> Self {
        Self { mail, room: Room::default(), count: 0, current: None, leaving: Vec::new() }
    }

    /// Somebody is about to select something that is to be translated. Meanwhile an assistant can get ready.
    pub fn prepare(&self, settings: &Settings) {
        let user = user();
        let planner = Planner { settings, user: &user, keys: &KeyRing };
        if let Some(choice) = planner.assistant() {
            self.room.prepare(choice);
        }
    }

    /// `cover` is the window that covers the screen right now, if there is one.
    pub fn open(&mut self, around: &mut Around<'_>, new: New, cover: Option<HWND>) -> Result<()> {
        self.close(around.easel)?;
        self.count = self.count.wrapping_add(1);
        let (mail, number) = (self.mail.clone(), self.count);
        let tell: Tell = Arc::new(move |run, said: Said| mail.run(move |app| app.hear_translation(number, run, said)));
        let bench = Workbench::new(new.content.picture(), self.room.clone(), tell);
        self.current = Session::open(around, new, user(), bench, cover)?;
        Ok(())
    }

    /// That of the translation on the screen.
    pub fn number(&self) -> Option<u32> {
        self.current.as_ref().map(|_| self.count)
    }

    /// The name of somebody elsewhere who would get to see a picture, if there is one.
    pub fn outsider(&self, settings: &Settings) -> Option<&'static str> {
        let user = user();
        Planner { settings, user: &user, keys: &KeyRing }.outsider().map(Helper::title)
    }

    /// The one that the keys are for, if somebody gives it the keyboard.
    pub fn window(&self) -> Option<HWND> {
        self.current.as_ref().map(Session::window)
    }

    pub fn take_keyboard(&self) {
        self.current.iter().for_each(Session::take_keyboard);
    }

    /// Tells whoever listens what is in its windows.
    pub fn describe(&self) {
        self.current.iter().for_each(Session::describe);
    }

    pub fn current(&mut self) -> Option<&mut Session> {
        self.current.as_mut()
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.current.as_ref().is_some_and(|session| session.owns(window))
            || self.leaving.iter().any(|sky| sky.window == window)
    }

    pub fn input(&mut self, around: &mut Around<'_>, message: &MSG) -> Result<()> {
        if let Some(index) = self.leaving.iter().position(|sky| sky.window == message.hwnd) {
            if message.message == WM_TIMER && message.wParam.0 == LEAVE_TIMER {
                self.leaving.swap_remove(index);
            }
            return Ok(());
        }
        self.current.as_mut().map_or(Ok(()), |session| session.input(around, message))
    }

    /// The program that works for the translation with this number has said something, or it has ended.
    pub fn hear(&mut self, around: &mut Around<'_>, number: u32, run: u32, said: Said) -> Result<()> {
        match &mut self.current {
            Some(session) if number == self.count => session.hear(around, run, said),
            _ => Ok(()),
        }
    }

    pub fn take_deeds(&mut self) -> Vec<Deed> {
        self.current.as_mut().map(Session::take_deeds).unwrap_or_default()
    }

    pub fn close(&mut self, easel: &Easel) -> Result<()> {
        if let Some(session) = self.current.take() {
            self.leaving.push(session.close(easel)?);
        }
        Ok(())
    }

    /// At once, because the program ends.
    pub fn clear(&mut self) {
        self.current = None;
        self.leaving.clear();
    }
}
