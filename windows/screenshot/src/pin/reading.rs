//! Reading pinned images, and what the mouse and the keys do with the text in them.

use std::ops::ControlFlow;

use screenshot_reading::{Offer, Pointed, Reading, Session};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_A, VK_C, VK_CONTROL, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::MSG;
use windows::core::Result;

use super::board::{Board, Deed, LIGHT_TIMER, set_timer};
use super::menu::{self, Choice};
use super::window::Pin;
use super::words::{LIGHTENING, WORDS, Words};
use crate::canvas::Easel;
use crate::geometry::Point;
use crate::keyboard::is_down;
use crate::reading::Errand;

/// Where the pointer was in the window.
pub fn place_of(message: &MSG) -> Point {
    let at = message.lParam.0;
    Point::new(i32::from(at as i16), i32::from((at >> 16) as i16))
}

impl Pin {
    /// What of its text is at a point of its window.
    pub fn pointed(&self, at: Point) -> Pointed {
        self.words.as_ref().map_or(Pointed::Nothing, |words| words.pointed(at, self.pose.place().size()))
    }

    /// The pixel of the image that a message of the mouse is about.
    fn pixel(&self, message: &MSG) -> (f32, f32) {
        let size = self.pose.place().size();
        self.words.as_ref().map_or((0.0, 0.0), |words| words.pixel(place_of(message), size))
    }

    /// What is selected of its text.
    fn chosen(&self) -> Option<String> {
        self.words.as_ref()?.session()?.chosen().map(str::to_owned)
    }
}

impl Board {
    /// A light passes over an image until there is an answer. Returns the number of this reading, for what comes next.
    pub fn begin_reading(&mut self, easel: &Easel, window: HWND) -> Result<Option<u32>> {
        let Some(index) = self.index(window) else { return Ok(None) };
        self.readings = self.readings.wrapping_add(1);
        self.pins[index].begin_reading(easel, self.readings)?;
        Ok(Some(self.readings))
    }

    /// Nothing when somebody has ended it, or has closed the image.
    fn words_of(&mut self, number: u32) -> Option<&mut Words> {
        self.pins.iter_mut().filter_map(|pin| pin.words.as_mut()).find(|words| words.number == number)
    }

    /// Whether anybody still wants to know.
    pub fn is_reading(&self, number: u32) -> bool {
        self.pins.iter().filter_map(|pin| pin.words.as_ref()).any(|words| words.number == number)
    }

    /// Somebody reads the image now, and stops as soon as nobody wants to know any more.
    pub fn wait_for(&mut self, number: u32, errand: Option<Errand>) {
        if let Some(words) = self.words_of(number) {
            words.errand = errand;
        }
    }

    /// There is an answer: the text lights up, and can be selected from now on.
    pub fn light(&mut self, easel: &Easel, number: u32, reading: &Reading) -> Result<()> {
        self.words_of(number).map_or(Ok(()), |words| words.light(easel, reading))
    }

    /// The image looks as it did before.
    pub fn end_reading(&mut self, number: u32) {
        for pin in &mut self.pins {
            pin.words.take_if(|words| words.number == number);
        }
    }

    // MARK: What the user does with the text

    fn work(&mut self, easel: &Easel, index: usize, change: impl FnOnce(&mut Session)) -> Result<()> {
        let pin = &mut self.pins[index];
        let window = pin.window();
        if let Some(words) = &mut pin.words
            && words.work(easel, change)?
        {
            set_timer(window, LIGHT_TIMER, LIGHTENING);
        }
        Ok(())
    }

    /// Somebody presses beside the text.
    pub(super) fn choose_nothing(&mut self, easel: &Easel, index: usize) -> Result<()> {
        if self.pins[index].chosen().is_some() { self.work(easel, index, Session::clear) } else { Ok(()) }
    }

    /// The button goes down on a text or a code.
    pub(super) fn press_text(&mut self, easel: &Easel, index: usize, message: &MSG) -> Result<()> {
        let pin = &self.pins[index];
        let (size, scale) = (pin.pose.place().size(), pin.pose.screen().scale);
        let Some(words) = &pin.words else { return Ok(()) };
        let press = words.press(place_of(message), size, scale, message.time, is_down(VK_SHIFT));
        self.selecting = Some(pin.id);
        self.work(easel, index, |session| session.press(press, WORDS))
    }

    pub(super) fn drag_text(&mut self, easel: &Easel, index: usize, message: &MSG) -> Result<()> {
        let at = self.pins[index].pixel(message);
        self.work(easel, index, |session| session.drag(at, WORDS))
    }

    pub(super) fn release_text(&mut self, easel: &Easel, index: usize, message: &MSG) -> Result<Option<Deed>> {
        let (at, mut offer) = (self.pins[index].pixel(message), None);
        self.work(easel, index, |session| offer = session.release(at))?;
        if offer.is_some() { self.offer(easel, index, offer, None) } else { Ok(None) }
    }

    /// The other button on a text or a code.
    pub(super) fn ask_about_text(&mut self, easel: &Easel, index: usize, message: &MSG) -> Result<Option<Deed>> {
        let (at, mut offer) = (self.pins[index].pixel(message), None);
        self.work(easel, index, |session| offer = session.choose(at, WORDS))?;
        self.offer(easel, index, offer, None)
    }

    /// What can be done with an address or a code, or else with what is selected. `at` is where the menu opens, if that
    /// is not next to the pointer.
    fn offer(&mut self, easel: &Easel, index: usize, offer: Option<Offer>, at: Option<Point>) -> Result<Option<Deed>> {
        match menu::ask_about_text(self.pins[index].window(), offer.as_ref(), at) {
            Some(Choice::Open) => Ok(offer.and_then(|offer| offer.page).map(Deed::Open)),
            Some(Choice::Copy) => {
                let text = offer.map(|offer| offer.text).or_else(|| self.pins[index].chosen());
                Ok(text.map(Deed::CopyText))
            }
            Some(Choice::SelectAll) => self.work(easel, index, Session::select_all).map(|()| None),
            None => Ok(None),
        }
    }

    /// Goes on for a key that has nothing to do with the text. Otherwise it is done, apart from what comes back.
    pub(super) fn key_for_text(
        &mut self,
        easel: &Easel,
        index: usize,
        key: VIRTUAL_KEY,
    ) -> Result<ControlFlow<Option<Deed>>> {
        let Some(words) = &self.pins[index].words else { return Ok(ControlFlow::Continue(())) };
        let session = words.session();
        let is_chosen = session.is_some_and(|session| session.chosen().is_some());
        let (is_control, is_shift) = (is_down(VK_CONTROL), is_down(VK_SHIFT));
        match key {
            // First what is selected, then the light, and only after that the image.
            VK_ESCAPE if is_chosen => self.work(easel, index, Session::clear)?,
            VK_ESCAPE => self.pins[index].words = None,
            VK_C if is_control && is_chosen => {
                return Ok(ControlFlow::Break(self.pins[index].chosen().map(Deed::CopyText)));
            }
            VK_A if is_control && session.is_some() => self.work(easel, index, Session::select_all)?,
            VK_LEFT | VK_RIGHT if is_shift && session.is_some_and(Session::has_selection) => {
                self.work(easel, index, |session| session.extend(key == VK_RIGHT, is_control, WORDS))?;
                self.tell_chosen(index);
            }
            VK_TAB if !is_control && session.is_some() => {
                self.work(easel, index, |session| {
                    if !session.walk(!is_shift) {
                        // It was at the last one, and begins anew.
                        session.clear();
                        session.walk(!is_shift);
                    }
                })?;
                self.tell_chosen(index);
            }
            VK_RETURN if is_chosen => {
                let (offer, corner) = (session.and_then(Session::offer), self.pins[index].corner());
                return self.offer(easel, index, offer, Some(corner)).map(ControlFlow::Break);
            }
            _ => return Ok(ControlFlow::Continue(())),
        }
        Ok(ControlFlow::Break(None))
    }
}
