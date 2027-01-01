//! What has just been captured, small and in a corner of the screen. It can be dragged into other programs, and goes away by
//! itself.

mod actions;
mod files;
mod kept;
mod layout;
mod panel;
pub mod pill;

use std::path::Path;

use screenshot_access::Deed;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_CONTROL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, IDC_ARROW, KillTimer, LoadCursorW, MF_SEPARATOR,
    MF_STRING, MSG, SetCursor, SetTimer, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER,
};
use windows::core::{HSTRING, PCWSTR, Result};

pub use self::files::{open, recycle, reveal, share, shareable};
pub use self::kept::{Kept, tidy};
use self::layout::Content;
pub use self::layout::largest;
pub use self::panel::{Action, Card, Clip, Panel};
use crate::access::{asked, patience};
use crate::app::KEYBOARD;
use crate::canvas::Easel;
use crate::floating::Floating;
use crate::geometry::{Area, Point};
use crate::keyboard::{self, asks_for_menu, is_at, is_down};
use crate::monitors::Monitor;

const WM_MOUSELEAVE: u32 = 0x02A3;
/// How long a picture takes to its corner, and how long a card takes to go away, in milliseconds.
const FLIGHT: u32 = 350;
const LEAVING: u32 = 220;
/// The timers of its window: when nobody has looked at it for a while, after something was done with it, and when it has left.
const REST_TIMER: usize = 1;
const DONE_TIMER: usize = 2;
const GONE_TIMER: usize = 3;
/// Moves it on, about once for every frame.
const GLIDE_TIMER: usize = 4;
const FRAME: u32 = 10;
/// The picture has arrived.
const FLIGHT_TIMER: usize = 5;
const DONE: u32 = 800;
/// The pointer has to move so far until that is no click any more, in pixels.
const THRESHOLD: i32 = 6;

#[derive(Debug, Default)]
pub struct Stack {
    /// The newest first.
    panels: Vec<Panel>,
    leaving: Vec<Panel>,
    /// Shows a picture on its way.
    flight: Option<(HWND, Floating)>,
    pressed: Option<(HWND, Point)>,
    /// The captures of those that are gone, until somebody asks.
    gone: Vec<String>,
    pub is_right: bool,
    pub seconds: u32,
}

fn set_timer(window: HWND, timer: usize, time: u32) {
    // SAFETY: The window belongs to this thread.
    unsafe { SetTimer(Some(window), timer, time, None) };
}

fn stop_timer(window: HWND, timer: usize) {
    // SAFETY: As above.
    let _ = unsafe { KillTimer(Some(window), timer) };
}

impl Stack {
    pub fn newest(&self) -> Option<HWND> {
        self.panels.first().map(Panel::window)
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.panels.iter().chain(&self.leaving).any(|panel| panel.window() == window)
    }

    pub fn panel(&mut self, window: HWND) -> Option<&mut Panel> {
        self.panels.iter_mut().find(|panel| panel.window() == window)
    }

    /// It goes away by itself if nobody does anything with it. One that is not finished yet stays.
    fn rest(&self, panel: &Panel) {
        if panel.content() != Content::Unfinished {
            set_timer(panel.window(), REST_TIMER, patience(self.seconds) * 1000);
        }
    }

    /// `origin` is where the picture was on the desktop.
    pub fn add(&mut self, easel: &Easel, card: Card, origin: Area, monitors: &[Monitor]) -> Result<()> {
        let panel = Panel::new(easel, card)?;
        self.rest(&panel);
        self.panels.insert(0, panel);
        self.arrange(easel, monitors, Some(origin))
    }

    /// Those of one monitor lie on top of each other. The newest one of all may come from somewhere.
    fn arrange(&mut self, easel: &Easel, monitors: &[Monitor], origin: Option<Area>) -> Result<()> {
        let mut gone = Vec::new();
        for (index, monitor) in monitors.iter().enumerate() {
            let mine: Vec<usize> = (0..self.panels.len()).filter(|&at| self.panels[at].monitor == index).collect();
            let sizes: Vec<_> = mine.iter().map(|&at| self.panels[at].size).collect();
            let visible = monitor.work.moved(monitor.place.left, monitor.place.top);
            let places = layout::places(&sizes, visible, monitor.scale, self.is_right);
            for (&at, &place) in mine.iter().zip(&places) {
                let panel = &mut self.panels[at];
                match origin.filter(|_| at == 0) {
                    Some(origin) => {
                        let flight = panel.enter(easel, place, origin, monitor.place)?;
                        self.flight = flight.map(|flight| (panel.window(), flight));
                        set_timer(panel.window(), FLIGHT_TIMER, FLIGHT);
                    }
                    None if panel.glide_to(place) => set_timer(panel.window(), GLIDE_TIMER, FRAME),
                    None => {}
                }
            }
            gone.extend(mine.iter().skip(places.len()).map(|&at| self.panels[at].window()));
        }
        gone.extend(self.panels.iter().filter(|panel| panel.monitor >= monitors.len()).map(Panel::window));
        gone.into_iter().try_for_each(|window| {
            keyboard::give_back(window);
            self.start_leaving(easel, window)
        })
    }

    fn start_leaving(&mut self, easel: &Easel, window: HWND) -> Result<()> {
        if let Some(index) = self.panels.iter().position(|panel| panel.window() == window) {
            let mut panel = self.panels.remove(index);
            stop_timer(window, REST_TIMER);
            stop_timer(window, DONE_TIMER);
            panel.kept.let_go();
            self.gone.extend(panel.kept.capture.take());
            if panel.leave(easel, self.is_right)? {
                set_timer(window, GLIDE_TIMER, FRAME);
            }
            set_timer(window, GONE_TIMER, LEAVING);
            self.leaving.push(panel);
        }
        Ok(())
    }

    pub fn close(&mut self, easel: &Easel, window: HWND, monitors: &[Monitor]) -> Result<()> {
        self.start_leaving(easel, window)?;
        self.arrange(easel, monitors, None)
    }

    /// Something was done with it, which it says before it goes.
    pub fn finish(&mut self, easel: &Easel, window: HWND, words: &'static str) -> Result<()> {
        if let Some(panel) = self.panel(window) {
            panel.say(easel, words)?;
            panel.announce(words);
            stop_timer(window, REST_TIMER);
            set_timer(window, DONE_TIMER, DONE);
        }
        Ok(())
    }

    /// How far a movie is on its way, in percent.
    pub fn show_progress(&mut self, easel: &Easel, window: HWND, percent: u32) -> Result<()> {
        self.panel(window).map_or(Ok(()), |panel| panel.show_progress(easel, Some(percent)))
    }

    /// The movie is in this file now. Returns false if its thumbnail has gone already.
    pub fn complete(&mut self, easel: &Easel, window: HWND, movie: &Path) -> Result<bool> {
        let Some(index) = self.panels.iter().position(|panel| panel.window() == window) else { return Ok(false) };
        let panel = &mut self.panels[index];
        (panel.kept.image, panel.kept.saved) = (movie.to_owned(), Some(movie.to_owned()));
        panel.show_progress(easel, None)?;
        if !panel.is_hovered() {
            self.rest(&self.panels[index]);
        }
        Ok(true)
    }

    /// It takes longer to keep a capture than to show its thumbnail, which is the one with this image. The capture
    /// comes back if that has gone already.
    pub fn remember(&mut self, easel: &Easel, image: &Path, capture: String) -> Result<Option<String>> {
        match self.panels.iter_mut().find(|panel| panel.kept.image == image) {
            Some(panel) => panel.remember(easel, capture).map(|()| None),
            None => Ok(Some(capture)),
        }
    }

    /// The captures that nobody can open from a thumbnail any more, each of them once. Whoever takes one over, such as
    /// the editor, takes it out of `kept` before its thumbnail is closed.
    pub fn take_gone(&mut self) -> Vec<String> {
        std::mem::take(&mut self.gone)
    }

    /// At once, because the monitors have changed or the program ends.
    pub fn clear(&mut self) {
        self.panels.iter().for_each(|panel| panel.kept.let_go());
        self.gone.extend(self.panels.iter_mut().filter_map(|panel| panel.kept.capture.take()));
        self.panels.clear();
        self.leaving.clear();
        self.flight = None;
        self.pressed = None;
    }

    /// Returns what the user wants to do with one, as far as this cannot do it by itself.
    pub fn input(&mut self, easel: &Easel, message: &MSG, monitors: &[Monitor]) -> Result<Option<(HWND, Action)>> {
        let window = message.hwnd;
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        if message.message == WM_TIMER {
            match message.wParam.0 {
                GONE_TIMER => self.leaving.retain(|panel| panel.window() != window),
                GLIDE_TIMER => {
                    let panel = self.panels.iter_mut().chain(&mut self.leaving).find(|panel| panel.window() == window);
                    if !panel.is_some_and(Panel::step) {
                        stop_timer(window, GLIDE_TIMER);
                    }
                }
                FLIGHT_TIMER => {
                    stop_timer(window, FLIGHT_TIMER);
                    self.flight.take_if(|(owner, _)| *owner == window);
                }
                // Nobody takes away what the keys are for.
                REST_TIMER if is_at(window) => set_timer(window, REST_TIMER, patience(self.seconds) * 1000),
                _ => {
                    keyboard::give_back(window);
                    self.close(easel, window, monitors)?;
                }
            }
            return Ok(None);
        }
        let Some(panel) = self.panel(window) else { return Ok(None) };
        let content = panel.content();
        if let Some((number, deed)) = asked(message) {
            if deed == Deed::Focus {
                self.take_keyboard(easel, window)?;
                return Ok(None);
            }
            return Ok(panel.action(number).filter(|_| deed == Deed::Press).map(|action| (window, action)));
        }
        if asks_for_menu(message) {
            let corner = Point::new(panel.place.left, panel.place.bottom);
            return Ok(menu(window, content, Some(corner)).map(|action| (window, action)));
        }
        match message.message {
            WM_MOUSEMOVE => {
                // Otherwise it would still be that of the window below.
                // SAFETY: The cursor belongs to the system.
                unsafe { SetCursor(LoadCursorW(None, IDC_ARROW).ok()) };
                if !panel.is_hovered() {
                    let size = size_of::<TRACKMOUSEEVENT>() as u32;
                    let mut wanted =
                        TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: window, ..Default::default() };
                    // SAFETY: The structure is complete, and the window belongs to this thread.
                    let _ = unsafe { TrackMouseEvent(&mut wanted) };
                }
                panel.point(easel, Some(at))?;
                // Nobody takes away what somebody is looking at.
                if panel.is_hovered() {
                    stop_timer(window, REST_TIMER);
                }
                self.drag(easel, window, at, monitors)
            }
            WM_MOUSELEAVE => {
                panel.point(easel, None)?;
                if let Some(panel) = self.panels.iter().find(|panel| panel.window() == window) {
                    self.rest(panel);
                }
                Ok(None)
            }
            WM_LBUTTONDOWN => {
                self.pressed = Some((window, at));
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(window) };
                Ok(None)
            }
            WM_LBUTTONUP => {
                let action = panel.button_at(at);
                // SAFETY: Only gives up what was taken above.
                let _ = unsafe { ReleaseCapture() };
                let was_pressed = self.pressed.take().is_some_and(|(pressed, _)| pressed == window);
                Ok(action.filter(|_| was_pressed).map(|action| (window, action)))
            }
            WM_LBUTTONDBLCLK => {
                let opens = content != Content::Unfinished;
                let action = panel.button_at(at).or(opens.then_some(Action::Open));
                Ok(action.map(|action| (window, action)))
            }
            WM_RBUTTONUP => Ok(menu(window, content, None).map(|action| (window, action))),
            // It has the keyboard once somebody has opened its menu, or has gone to it without a mouse.
            WM_KEYDOWN => {
                let (key, is_control) = (VIRTUAL_KEY(message.wParam.0 as u16), is_down(VK_CONTROL));
                let action = actions::for_key(key, is_control, content);
                Ok(action.map(|action| (window, action)))
            }
            KEYBOARD if message.wParam.0 == 0 => panel.focus(easel, false).map(|()| None),
            _ => Ok(None),
        }
    }

    // MARK: Without a mouse

    /// The newest first, without those that are on their way out.
    pub fn windows(&self) -> impl Iterator<Item = HWND> {
        self.panels.iter().map(Panel::window)
    }

    /// Somebody has gone to it with the keys, which everybody can see.
    pub fn take_keyboard(&mut self, easel: &Easel, window: HWND) -> Result<()> {
        keyboard::borrow(window);
        self.panel(window).map_or(Ok(()), |panel| panel.focus(easel, true))
    }

    /// Tells whoever listens what is in all of them.
    pub fn describe(&self) {
        self.panels.iter().for_each(Panel::describe);
    }

    /// Something has become of the newest one, which people who do not look at it can only hear.
    pub fn announce(&self, words: &str) {
        if let Some(panel) = self.panels.first() {
            panel.announce(words);
        }
    }

    fn drag(&mut self, easel: &Easel, window: HWND, at: Point, monitors: &[Monitor]) -> Result<Option<(HWND, Action)>> {
        let Some((_, from)) = self.pressed.filter(|(pressed, _)| *pressed == window) else { return Ok(None) };
        let (dx, dy) = (at.x - from.x, at.y - from.y);
        if dx.abs().max(dy.abs()) < THRESHOLD {
            return Ok(None);
        }
        self.pressed = None;
        // SAFETY: Only gives up what was taken when the button went down.
        let _ = unsafe { ReleaseCapture() };
        // Pushed towards the edge of the screen.
        let outwards = if self.is_right { dx } else { -dx };
        if outwards > 2 * dy.abs() {
            return Ok(Some((window, Action::Close)));
        }
        let panel = self.panel(window).filter(|panel| panel.content() != Content::Unfinished);
        let Some(file) = panel.map(|panel| panel.kept.file().to_owned()) else { return Ok(None) };
        stop_timer(window, REST_TIMER);
        if files::drag(window, &file)? {
            self.close(easel, window, monitors)?;
        } else if self.panel(window).is_some() {
            set_timer(window, REST_TIMER, patience(self.seconds) * 1000);
        }
        Ok(None)
    }
}

/// Everything that can be done with one, next to the pointer or at another place.
fn menu(window: HWND, content: Content, at: Option<Point>) -> Option<Action> {
    let entries: Vec<_> = actions::entries(content).collect();
    // SAFETY: The menu lives until its choice is known.
    let chosen = unsafe {
        let list = CreatePopupMenu().ok()?;
        for (index, entry) in entries.iter().enumerate() {
            let Some((action, text)) = entry else {
                let _ = AppendMenuW(list, MF_SEPARATOR, 0, PCWSTR::null());
                continue;
            };
            let key = actions::key(*action);
            // What comes after a tab stands at the right end.
            let text = if key.is_empty() { text.get().to_owned() } else { format!("{}\t{key}", text.get()) };
            let _ = AppendMenuW(list, MF_STRING, index + 1, &HSTRING::from(text));
        }
        let mut pointer = POINT::default();
        let _ = GetCursorPos(&mut pointer);
        let (x, y) = at.map_or((pointer.x, pointer.y), |at| (at.x, at.y));
        keyboard::borrow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(list, flags, x, y, None, window, None);
        let _ = DestroyMenu(list);
        chosen.0
    };
    let index = usize::try_from(chosen).ok()?.checked_sub(1)?;
    entries.get(index).copied().flatten().map(|(action, _)| action)
}
