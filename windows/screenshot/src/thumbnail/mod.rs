//! What has just been captured, small and in a corner of the screen. It can be dragged into other programs, and goes away by
//! itself.

mod files;
mod kept;
mod layout;
mod panel;
pub mod pill;

use std::path::Path;

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_T,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, IDC_ARROW, KillTimer, LoadCursorW, MF_SEPARATOR,
    MF_STRING, MSG, SetCursor, SetForegroundWindow, SetTimer, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER,
};
use windows::core::{HSTRING, PCWSTR, Result};

pub use self::files::{open, recycle, reveal, share, shareable};
pub use self::kept::{Kept, tidy};
use self::layout::Content;
pub use self::layout::largest;
pub use self::panel::{Action, Card, Clip, Panel};
use crate::canvas::Easel;
use crate::floating::Floating;
use crate::geometry::{Area, Point};
use crate::monitors::Monitor;
use crate::texts;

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
            set_timer(panel.window(), REST_TIMER, self.seconds * 1000);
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
        gone.into_iter().try_for_each(|window| self.start_leaving(easel, window))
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
                _ => self.close(easel, window, monitors)?,
            }
            return Ok(None);
        }
        let Some(panel) = self.panel(window) else { return Ok(None) };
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
                let opens = panel.content() != Content::Unfinished;
                let action = panel.button_at(at).or(opens.then_some(Action::Open));
                Ok(action.map(|action| (window, action)))
            }
            WM_RBUTTONUP => {
                let content = panel.content();
                Ok(menu(window, content).map(|action| (window, action)))
            }
            // It has the keyboard once somebody has opened its menu.
            WM_KEYDOWN if message.wParam.0 == usize::from(VK_T.0) => {
                let is_image = matches!(panel.content(), Content::Image { .. });
                Ok(is_image.then_some((window, Action::Translate)))
            }
            _ => Ok(None),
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
            set_timer(window, REST_TIMER, self.seconds * 1000);
        }
        Ok(None)
    }
}

/// Everything that can be done with one. Without a capture there is nothing that the editor could open.
fn menu(window: HWND, content: Content) -> Option<Action> {
    const IMAGE: &[Option<(Action, texts::Text)>] = &[
        Some((Action::Copy, texts::COPY)),
        Some((Action::Read, texts::SELECTION_READ)),
        Some((Action::Translate, texts::SELECTION_TRANSLATE)),
        Some((Action::Save, texts::SAVE)),
        None,
        Some((Action::Pin, texts::SELECTION_PIN)),
        Some((Action::Edit, texts::THUMBNAIL_EDIT)),
        None,
        Some((Action::Share, texts::SHARE)),
        Some((Action::Open, texts::OPEN)),
        Some((Action::Reveal, texts::REVEAL)),
        None,
        Some((Action::Close, texts::CLOSE)),
    ];
    const MOVIE: &[Option<(Action, texts::Text)>] = &[
        Some((Action::Copy, texts::COPY)),
        Some((Action::Trim, texts::THUMBNAIL_TRIM)),
        Some((Action::Share, texts::SHARE)),
        None,
        Some((Action::Open, texts::OPEN)),
        Some((Action::Reveal, texts::REVEAL)),
        None,
        Some((Action::Delete, texts::HISTORY_DELETE)),
        Some((Action::Close, texts::CLOSE)),
    ];
    const UNFINISHED: &[Option<(Action, texts::Text)>] = &[Some((Action::Close, texts::CLOSE))];
    let (actions, has_capture) = match content {
        Content::Image { has_capture } => (IMAGE, has_capture),
        Content::Movie => (MOVIE, false),
        Content::Unfinished => (UNFINISHED, false),
    };
    // SAFETY: The menu lives until its choice is known.
    let chosen = unsafe {
        let list = CreatePopupMenu().ok()?;
        for (index, entry) in actions.iter().enumerate() {
            let _ = match entry {
                Some((Action::Edit, _)) if !has_capture => Ok(()),
                Some((_, text)) => AppendMenuW(list, MF_STRING, index + 1, &HSTRING::from(text.get())),
                None => AppendMenuW(list, MF_SEPARATOR, 0, PCWSTR::null()),
            };
        }
        let mut place = POINT::default();
        let _ = GetCursorPos(&mut place);
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(list, flags, place.x, place.y, None, window, None);
        let _ = DestroyMenu(list);
        chosen.0
    };
    let index = usize::try_from(chosen).ok()?.checked_sub(1)?;
    actions.get(index).copied().flatten().map(|(action, _)| action)
}
