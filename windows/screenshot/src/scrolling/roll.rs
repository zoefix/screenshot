//! One long image that is being made, as far as it has to do with windows.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use screenshot_output::{Frames, Progress, Style, Thumbnail};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    UnregisterHotKey, VIRTUAL_KEY, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_ARROW, KillTimer, LoadCursorW, MSG, SetCursor, SetTimer, WM_HOTKEY, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_TIMER,
};
use windows::core::Result;

use super::access::{pass_on, turns_page};
use super::desktop::{self, Desktop};
use super::face::Button;
use super::layout::PREVIEW;
use super::panel::Panel;
use super::pictures::{Inbox, Order};
use super::seconds;
use super::state::State;
use super::turning::{Ending, Turner};
use crate::access::asked;
use crate::app::KEYBOARD;
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::keyboard::{self, is_down};
use crate::monitors::{self, Monitor};
use crate::overlay::placement::pixels;

const WM_MOUSELEAVE: u32 = 0x02A3;
/// The hot keys of its window, which are there only as long as it is.
const ESCAPE: i32 = 1;
const RETURN: i32 = 2;
/// Turns the page, as often as a timer can.
const TURN_TIMER: usize = 1;
const TURN: u32 = 10;
/// Whoever moves the pointer to the button to stop the page has stopped it by that already. For so many seconds the
/// button does not turn it again.
const WAY_TO_BUTTON: f64 = 1.5;

/// What the user wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Finish,
    Cancel,
    /// Down or to the right, whichever it is not. Begins anew.
    Turn,
}

/// What to begin with.
#[derive(Debug)]
pub struct Start {
    pub monitor: Monitor,
    /// Its number.
    pub index: usize,
    /// On the desktop.
    pub area: Area,
    pub accent: [u8; 3],
    /// Stays out of the captures of all programs, and not only while it would be in the image.
    pub is_secret: bool,
    pub is_calm: bool,
}

#[derive(Debug)]
pub struct Roll {
    /// Changes with every new beginning, so that nobody listens to news of the last one.
    pub id: u32,
    /// The number of its monitor.
    pub index: usize,
    /// On the desktop.
    pub area: Area,
    pub inbox: Arc<Inbox>,
    panel: Panel,
    state: State,
    turner: Option<Turner<Desktop>>,
    /// When the user has taken over from it.
    taken_over: Option<f64>,
    /// What the button of the mouse has gone down on: a button, or where the panel is held.
    pressed: Option<(Option<Button>, Point)>,
    /// Space has gone down here, and does something when it comes up again.
    is_space_down: bool,
    is_hovered: bool,
}

/// None is the same for all of them.
fn next_id() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl Roll {
    pub fn new(easel: &Easel, start: Start) -> Result<Self> {
        let (index, area) = (start.index, start.area);
        let mut panel = Panel::new(easel, start)?;
        let state = State::default();
        panel.appear(easel, &state)?;
        for (number, key) in [(ESCAPE, VK_ESCAPE), (RETURN, VK_RETURN)] {
            // The buttons do the same if another program has one of them.
            // SAFETY: The window belongs to this thread.
            let _ = unsafe { RegisterHotKey(Some(panel.window()), number, MOD_NOREPEAT, key.0.into()) };
        }
        if !desktop::needs_keyboard() {
            panel.take_keyboard();
        }
        let (id, inbox, turner, taken_over) = (next_id(), Arc::default(), None, None);
        let (pressed, is_space_down, is_hovered) = (None, false, false);
        Ok(Self { id, index, area, inbox, panel, state, turner, taken_over, pressed, is_space_down, is_hovered })
    }

    /// Gets all messages about it, and the keys.
    pub fn window(&self) -> HWND {
        self.panel.window()
    }

    /// Somebody goes to the panel without a mouse.
    pub fn take_keyboard(&mut self, easel: &Easel) -> Result<()> {
        self.panel.take_keyboard();
        self.panel.step(easel, &self.state, true)
    }

    /// Tells whoever listens what is on the panel.
    pub fn describe(&self) {
        self.panel.describe();
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.panel.owns(window)
    }

    pub fn monitor(&self) -> &Monitor {
        self.panel.monitor()
    }

    /// What the pictures have in common.
    pub fn frames(&self) -> Frames {
        let (width, height) = (self.area.width() as u32, self.area.height() as u32);
        Frames { width, height, is_sideways: self.state.is_sideways, scale: self.monitor().scale.into() }
    }

    /// The room on the panel for all of the image, in pixels.
    pub fn preview(&self) -> (u32, u32) {
        let scale = self.monitor().scale;
        (pixels(PREVIEW.0, scale) as u32, pixels(PREVIEW.1, scale) as u32)
    }

    /// Whether there is anything to finish.
    pub fn has_image(&self) -> bool {
        self.state.length().is_some_and(|length| length > 0)
    }

    pub fn is_finishing(&self) -> bool {
        self.state.is_finishing
    }

    /// Where the button is that lets the page turn by itself, for checks.
    pub fn play_button(&self) -> Area {
        self.panel.place_of(Button::Play)
    }

    /// Whether its monitor is still where it was.
    pub fn is_in_place(&self) -> bool {
        let own = self.monitor();
        let is_same = |monitor: &Monitor| monitor.place == own.place && monitor.scale == own.scale;
        monitors::all().iter().any(is_same)
    }

    // MARK: News

    pub fn look(&mut self, time: f64) {
        if let Some(turner) = &mut self.turner {
            turner.look(time);
        }
    }

    pub fn saw(&mut self, easel: &Easel, progress: Progress, time: f64, image: Option<&Thumbnail>) -> Result<()> {
        if let Some(turner) = &mut self.turner {
            turner.saw(progress, time);
        }
        self.state.saw(progress, time);
        if image.is_some() {
            self.panel.show_image(easel, image)?;
        }
        self.panel.show(easel, &self.state)
    }

    // MARK: Orders

    /// The other direction. The pictures so far are of no use for that, and whoever makes them gets to know.
    pub fn begin_again(&mut self, easel: &Easel) -> Result<()> {
        self.stop_turning();
        self.inbox.order(Order::Stop);
        (self.id, self.inbox) = (next_id(), Arc::default());
        self.state.turn();
        self.panel.show_image(easel, None)?;
        self.panel.show(easel, &self.state)
    }

    /// No more pictures. Whoever has them gets to know how the image is going to look.
    pub fn finish(&mut self, easel: &Easel, style: Style) -> Result<()> {
        self.stop_turning();
        self.inbox.order(Order::Finish(Box::new(style)));
        // SAFETY: Only what `new` has registered. From here on nothing more has to be confirmed.
        let _ = unsafe { UnregisterHotKey(Some(self.panel.window()), RETURN) };
        self.state.finish();
        self.panel.take_frame_away()?;
        self.panel.show(easel, &self.state)
    }

    /// What the button does.
    fn play(&mut self, easel: &Easel) -> Result<()> {
        if self.turner.is_some() {
            self.stop_playing(easel, Ending::Paused)?;
            self.taken_over = None;
            return Ok(());
        }
        if self.taken_over.take().is_some_and(|time| seconds() - time < WAY_TO_BUTTON) {
            return Ok(());
        }
        let (scale, last) = (f64::from(self.monitor().scale), self.state.progress);
        let turner = Turner::new(Desktop::new(), self.area, self.state.is_sideways, scale, last);
        desktop::prepare(turner.page());
        self.turner = Some(turner);
        // SAFETY: The window belongs to this thread.
        unsafe { SetTimer(Some(self.panel.window()), TURN_TIMER, TURN, None) };
        self.state.play();
        self.panel.show(easel, &self.state)
    }

    /// The user decides how it goes on.
    fn stop_playing(&mut self, easel: &Easel, ending: Ending) -> Result<()> {
        let page = self.turner.as_ref().map(Turner::page);
        self.stop_turning();
        self.taken_over = (ending == Ending::Paused).then(seconds);
        let is_denied = ending == Ending::Stuck && page.is_some_and(desktop::is_out_of_reach);
        self.state.stop(if is_denied { Ending::Denied } else { ending }, seconds());
        self.panel.show(easel, &self.state)
    }

    fn stop_turning(&mut self) {
        if self.turner.take().is_some() {
            // SAFETY: Only the timer that `play` has set.
            let _ = unsafe { KillTimer(Some(self.panel.window()), TURN_TIMER) };
        }
    }

    // MARK: Messages

    /// Returns what somebody else has to do.
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Wish>> {
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        if let Some(asked) = asked(message) {
            let button = self.panel.answer(easel, &self.state, asked)?;
            return button.map_or(Ok(None), |button| self.press(easel, button));
        }
        match message.message {
            WM_KEYDOWN => self.key(easel, VIRTUAL_KEY(message.wParam.0 as u16)),
            // Every key counts as the hand of the user, and stops the page. So it begins only after the last one.
            WM_KEYUP if message.wParam.0 == usize::from(VK_SPACE.0) => {
                let button = self.panel.button_for_space().filter(|_| self.is_space_down);
                self.is_space_down = false;
                button.map_or(Ok(None), |button| self.press(easel, button))
            }
            KEYBOARD if message.wParam.0 == 0 => {
                self.is_space_down = false;
                self.panel.focus(easel, &self.state, None).map(|()| None)
            }
            WM_HOTKEY => Ok(match message.wParam.0 as i32 {
                ESCAPE => Some(Wish::Cancel),
                RETURN if !self.state.is_finishing => Some(Wish::Finish),
                _ => None,
            }),
            WM_TIMER => {
                if let Some(ending) = self.turner.as_mut().and_then(|turner| turner.step(seconds())) {
                    self.stop_playing(easel, ending)?;
                }
                Ok(None)
            }
            WM_MOUSEMOVE => self.point(easel, at).map(|()| None),
            WM_MOUSELEAVE => {
                self.is_hovered = false;
                self.panel.hover(easel, &self.state, None).map(|()| None)
            }
            WM_LBUTTONDOWN => {
                let (origin, button) = (self.panel.place().origin(), self.panel.button_at(at));
                self.panel.hold(button.is_none());
                self.pressed = Some((button, monitors::pointer().moved(-origin.x, -origin.y)));
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(self.panel.window()) };
                Ok(None)
            }
            WM_LBUTTONUP => self.release(easel, at),
            _ => Ok(None),
        }
    }

    fn key(&mut self, easel: &Easel, key: VIRTUAL_KEY) -> Result<Option<Wish>> {
        match key {
            VK_SPACE => self.is_space_down = true,
            VK_TAB => self.panel.step(easel, &self.state, !is_down(VK_SHIFT))?,
            // Only without the hot keys, if another program has them.
            VK_RETURN if !self.state.is_finishing => return Ok(Some(Wish::Finish)),
            VK_ESCAPE => return Ok(Some(Wish::Cancel)),
            _ if turns_page(key) => {
                keyboard::give_back(self.panel.window());
                if !keyboard::is_in_front(self.panel.window()) {
                    pass_on(key);
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn point(&mut self, easel: &Easel, at: Point) -> Result<()> {
        // SAFETY: The structure is complete, the window belongs to this thread, and the cursor to the system.
        unsafe {
            SetCursor(LoadCursorW(None, IDC_ARROW).ok());
            if !self.is_hovered {
                let size = size_of::<TRACKMOUSEEVENT>() as u32;
                let window = self.panel.window();
                let mut wanted =
                    TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: window, ..Default::default() };
                let _ = TrackMouseEvent(&mut wanted);
            }
        }
        self.is_hovered = true;
        match self.pressed {
            Some((None, held)) => self.panel.move_to(easel, monitors::pointer().moved(-held.x, -held.y)),
            // Only the button that was pressed can light up now.
            Some((pressed, _)) => {
                let button = self.panel.button_at(at).filter(|&button| Some(button) == pressed);
                self.panel.hover(easel, &self.state, button)
            }
            None => self.panel.hover(easel, &self.state, self.panel.button_at(at)),
        }
    }

    fn release(&mut self, easel: &Easel, at: Point) -> Result<Option<Wish>> {
        // SAFETY: Only gives up what was taken when the button went down.
        let _ = unsafe { ReleaseCapture() };
        self.panel.hold(false);
        let pressed = self.pressed.take().and_then(|(button, _)| button);
        let button = self.panel.button_at(at).filter(|&button| Some(button) == pressed);
        button.map_or(Ok(None), |button| self.press(easel, button))
    }

    fn press(&mut self, easel: &Easel, button: Button) -> Result<Option<Wish>> {
        match button {
            Button::Play => self.play(easel).map(|()| None),
            Button::Direction => Ok(Some(Wish::Turn)),
            Button::Done => Ok(Some(Wish::Finish)),
            Button::Cancel => Ok(Some(Wish::Cancel)),
        }
    }
}

impl Drop for Roll {
    fn drop(&mut self) {
        self.stop_turning();
        // Whoever is finishing the image does not listen any more, and sees in the end that nobody waits for it.
        self.inbox.order(Order::Stop);
        for number in [ESCAPE, RETURN] {
            // SAFETY: Only what `new` has registered.
            let _ = unsafe { UnregisterHotKey(Some(self.panel.window()), number) };
        }
        keyboard::give_back(self.panel.window());
    }
}
