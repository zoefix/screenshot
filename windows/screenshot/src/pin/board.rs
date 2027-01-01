//! All pinned images, and what the mouse and the keyboard do to them.

use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    ReleaseCapture, SendInput, SetCapture, VIRTUAL_KEY, VK_0, VK_ADD, VK_C, VK_CONTROL, VK_DOWN, VK_E, VK_ESCAPE,
    VK_LEFT, VK_MENU, VK_NUMPAD0, VK_O, VK_OEM_MINUS, VK_OEM_PLUS, VK_RIGHT, VK_SHIFT, VK_SUBTRACT, VK_UP, VK_W,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IDC_ARROW, IDC_SIZEALL, KillTimer, LoadCursorW, MSG, SetCursor, SetTimer, WHEEL_DELTA,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_TIMER,
};
use windows::core::Result;

use super::looks::{Looks, Wanted};
use super::menu::{self, Entry};
use super::pose::{Pose, Screen, nearest};
use super::window::{FADE, Pin, wanted};
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::monitors::{self, Monitor};
use crate::output::Original;

pub use super::window::New;

/// The timers of its window: while it lifts off the screen, when its size has not changed for a while, and when it is
/// gone.
const LIFT_TIMER: usize = 1;
const SHARP_TIMER: usize = 2;
const GONE_TIMER: usize = 3;
/// Whether somebody wants to grab one that lets clicks through. It cannot hear that itself.
const GRIP_TIMER: usize = 4;
/// The monitors come and go in bunches.
const MONITOR_TIMER: usize = 5;
const FRAME: u32 = 10;
const SHARP: u32 = 120;
const GRIP: u32 = 80;
const SETTLE: u32 = 500;

/// What a notch of the wheel does to the size, and to how transparent it is.
const LARGER: f64 = 1.1;
const FAINTER: f32 = 0.1;
/// The left button is down, among the other things that a message about the mouse tells.
const LEFT: usize = 1;
/// A key that no keyboard has.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// What somebody else has to do with an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Copy,
    /// Its text. Later the words can light up in the image itself.
    Read,
    Edit,
    /// Its size has changed, so it needs other pixels.
    Sharpen,
    /// It is gone, and nothing of it is left on the screen.
    Closed,
}

/// Makes the pixels for an image in its new size, on any thread.
#[derive(Debug)]
pub struct Sharper {
    pub id: u32,
    original: Original,
    wanted: Wanted,
}

impl Sharper {
    /// None when the file with the pixels is gone, and then the old ones have to do.
    pub fn run(&self) -> Option<Looks> {
        make(&self.original, &self.wanted)
    }
}

fn make(original: &Original, wanted: &Wanted) -> Option<Looks> {
    original.sized(wanted.size()).ok().and_then(|pixels| wanted.make(pixels).ok())
}

/// All of them, the one in front last.
#[derive(Debug, Default)]
pub struct Board {
    pins: Vec<Pin>,
    leaving: Vec<Pin>,
    /// The one that is dragged, and where the pointer holds it.
    held: Option<(u32, Point)>,
    /// The monitors, as they were when somebody has begun to work with an image. To ask for them takes too long for
    /// every movement of the mouse.
    screens: Vec<Screen>,
    last_id: u32,
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

fn set_timer(window: HWND, timer: usize, time: u32) {
    // SAFETY: The window belongs to this thread.
    unsafe { SetTimer(Some(window), timer, time, None) };
}

fn stop_timer(window: HWND, timer: usize) {
    // SAFETY: As above.
    let _ = unsafe { KillTimer(Some(window), timer) };
}

/// Alt alone opens the menu of the program in front as soon as it is let go. Another key in between says that it was
/// meant for something else.
fn hush_alt() {
    let stroke = |flags: KEYBD_EVENT_FLAGS| {
        let input = KEYBDINPUT { wVk: NO_KEY, dwFlags: flags, ..Default::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } }
    };
    let strokes = [stroke(KEYBD_EVENT_FLAGS(0)), stroke(KEYEVENTF_KEYUP)];
    // SAFETY: The structures are complete.
    unsafe { SendInput(&strokes, size_of::<INPUT>() as i32) };
}

/// What matters of a monitor here.
fn screen(monitor: &Monitor) -> Screen {
    Screen { id: monitor.handle.0.addr(), place: monitor.place, scale: monitor.scale.into() }
}

impl Board {
    pub fn owns(&self, window: HWND) -> bool {
        self.pins.iter().chain(&self.leaving).any(|pin| pin.owns(window))
    }

    /// How many there are, whether they can be seen or not.
    pub fn count(&self) -> usize {
        self.pins.len()
    }

    /// Whether some of them are hidden at the moment.
    pub fn has_hidden(&self) -> bool {
        self.pins.iter().any(|pin| pin.is_hidden)
    }

    /// At once, because the program ends.
    pub fn clear(&mut self) {
        self.pins.clear();
        self.leaving.clear();
        self.held = None;
    }

    pub fn pin(&self, window: HWND) -> Option<&Pin> {
        self.pins.iter().find(|pin| pin.owns(window))
    }

    fn index(&self, window: HWND) -> Option<usize> {
        self.pins.iter().position(|pin| pin.owns(window))
    }

    /// Puts an image on the screen. Returns its number, and where it is going to be, or nothing if there is no memory
    /// for it.
    pub fn add(&mut self, easel: &Easel, new: New) -> Result<Option<(u32, Area)>> {
        let size = (new.original.width, new.original.height);
        let pose = Pose::new(size, new.original.scale, new.origin, new.screen);
        let edge = new.style.edge(pose.size(), new.original.is_shaped);
        let Some(looks) = make(&new.original, &wanted(&new.original, &pose, edge)) else { return Ok(None) };
        self.look_around();
        self.last_id += 1;
        let mut pin = Pin::new(easel, self.last_id, new, pose, edge, &looks)?;
        if pin.appear(easel)? {
            set_timer(pin.window(), LIFT_TIMER, FRAME);
        }
        let place = pin.goal();
        self.pins.push(pin);
        Ok(Some((self.last_id, place)))
    }

    /// Its pixels are in a file now.
    pub fn stow(&mut self, id: u32, original: Original) {
        if let Some(pin) = self.pins.iter_mut().find(|pin| pin.id == id) {
            pin.original = original;
        }
    }

    /// What `Deed::Sharpen` asks for.
    pub fn sharper(&self, window: HWND) -> Option<Sharper> {
        let pin = self.pin(window)?;
        Some(Sharper { id: pin.id, original: pin.original.clone(), wanted: pin.wanted() })
    }

    /// The new pixels are there. Meanwhile the image may have another size again, and then more are on their way.
    /// Returns where it is.
    pub fn sharpen(&mut self, easel: &Easel, id: u32, looks: &Looks) -> Result<Option<Area>> {
        let Some(pin) = self.pins.iter_mut().find(|pin| pin.id == id) else { return Ok(None) };
        pin.wear(easel, looks)?;
        Ok(Some(pin.pose.place()))
    }

    /// Hides all of them for a while, or brings them back.
    pub fn show(&mut self, is_shown: bool) {
        self.held = None;
        for pin in self.pins.iter_mut().filter(|pin| pin.is_hidden == is_shown) {
            pin.land();
            pin.show(is_shown);
            if is_shown {
                pin.raise();
            }
        }
    }

    pub fn close_all(&mut self, easel: &Easel) -> Result<()> {
        while let Some(pin) = self.pins.pop() {
            self.start_leaving(easel, pin)?;
        }
        Ok(())
    }

    fn close(&mut self, easel: &Easel, index: usize) -> Result<Option<Deed>> {
        let pin = self.pins.remove(index);
        self.start_leaving(easel, pin).map(|()| None)
    }

    fn start_leaving(&mut self, easel: &Easel, mut pin: Pin) -> Result<()> {
        self.held.take_if(|(id, _)| *id == pin.id);
        stop_timer(pin.window(), GRIP_TIMER);
        set_timer(pin.window(), GONE_TIMER, FADE);
        let result = pin.leave(easel);
        self.leaving.push(pin);
        result
    }

    // MARK: Monitors

    fn look_around(&mut self) {
        self.screens = monitors::all().iter().map(screen).collect();
    }

    /// The monitors may have changed, and the system has not finished yet.
    pub fn wait_for_monitors(&self, window: HWND) {
        set_timer(window, MONITOR_TIMER, SETTLE);
    }

    /// Each of them stays where it was on its monitor, or comes to one that is still there.
    fn follow(&mut self, index: usize) -> Option<Deed> {
        self.look_around();
        let pin = &mut self.pins[index];
        let before = pin.pose;
        pin.land();
        pin.pose.follow(&self.screens);
        pin.settle();
        (before.ratio() != pin.pose.ratio()).then_some(Deed::Sharpen)
    }

    // MARK: Messages

    /// Returns what somebody else has to do.
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Deed>> {
        let window = message.hwnd;
        if message.message == WM_TIMER && message.wParam.0 == GONE_TIMER {
            self.leaving.retain(|pin| !pin.owns(window));
            return Ok(Some(Deed::Closed));
        }
        let Some(index) = self.index(window) else { return Ok(None) };
        match message.message {
            WM_TIMER => self.ring(easel, index, window, message.wParam.0),
            WM_LBUTTONDOWN => {
                self.hold(index);
                Ok(None)
            }
            WM_MOUSEMOVE => {
                self.drag(index, message.wParam);
                Ok(None)
            }
            WM_LBUTTONUP => {
                self.release(index);
                Ok(None)
            }
            WM_LBUTTONDBLCLK => self.close(easel, index),
            WM_RBUTTONUP => {
                self.pins[index].take_keyboard();
                match menu::ask(window, self.pins[index].lets_through) {
                    Some(entry) => self.perform(easel, index, entry),
                    None => Ok(None),
                }
            }
            WM_MOUSEWHEEL => self.wheel(index, message.wParam),
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(easel, index, VIRTUAL_KEY(message.wParam.0 as u16)),
            _ => Ok(None),
        }
    }

    /// `window` is the one whose timer it is: that of the image, or that of its shadow.
    fn ring(&mut self, easel: &Easel, index: usize, window: HWND, timer: usize) -> Result<Option<Deed>> {
        let pin = &mut self.pins[index];
        match timer {
            LIFT_TIMER => {
                if !pin.step() {
                    stop_timer(window, LIFT_TIMER);
                }
                Ok(None)
            }
            SHARP_TIMER => {
                stop_timer(window, SHARP_TIMER);
                Ok(Some(Deed::Sharpen))
            }
            GRIP_TIMER => {
                let is_wanted = !pin.is_hidden && is_held_down(VK_MENU);
                if is_wanted && pin.pose.place().contains(monitors::pointer()) {
                    hush_alt();
                    self.let_through(easel, index, false)?;
                }
                Ok(None)
            }
            MONITOR_TIMER => {
                stop_timer(window, MONITOR_TIMER);
                Ok(self.follow(index))
            }
            _ => Ok(None),
        }
    }

    fn perform(&mut self, easel: &Easel, index: usize, entry: Entry) -> Result<Option<Deed>> {
        match entry {
            Entry::Copy => Ok(Some(Deed::Copy)),
            Entry::Read => Ok(Some(Deed::Read)),
            Entry::Edit => Ok(Some(Deed::Edit)),
            Entry::Reset => {
                self.pins[index].set_opacity(1.0)?;
                self.zoom(index, 1.0, None);
                Ok(None)
            }
            Entry::LetThrough => {
                let lets_through = self.pins[index].lets_through;
                self.let_through(easel, index, !lets_through)?;
                Ok(None)
            }
            Entry::Close => self.close(easel, index),
            Entry::CloseAll => self.close_all(easel).map(|()| None),
        }
    }

    /// One that lets clicks through cannot ask for them back. Alt does, with the pointer over it. Nobody watches the
    /// keyboard for that: it is enough to look now and then, as long as there is such an image.
    fn let_through(&mut self, easel: &Easel, index: usize, lets_through: bool) -> Result<()> {
        let pin = &mut self.pins[index];
        pin.let_through(easel, lets_through)?;
        if lets_through {
            set_timer(pin.window(), GRIP_TIMER, GRIP);
        }
        Ok(())
    }

    // MARK: The mouse

    fn hold(&mut self, index: usize) {
        self.look_around();
        // The one that somebody works with lies in front of the others.
        let mut pin = self.pins.remove(index);
        pin.land();
        pin.raise();
        pin.take_keyboard();
        let (pointer, origin) = (monitors::pointer(), pin.pose.place().origin());
        self.held = Some((pin.id, pointer.moved(-origin.x, -origin.y)));
        // SAFETY: The window belongs to this thread.
        unsafe { SetCapture(pin.window()) };
        self.pins.push(pin);
    }

    fn drag(&mut self, index: usize, buttons: WPARAM) {
        let pin = &mut self.pins[index];
        // Something else may have taken the mouse away meanwhile, and nobody tells.
        let held = self.held.filter(|(id, _)| *id == pin.id && buttons.0 & LEFT != 0);
        let cursor = if held.is_some() { IDC_SIZEALL } else { IDC_ARROW };
        // SAFETY: The cursor belongs to the system.
        unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
        let Some((_, at)) = held else {
            self.held = None;
            return;
        };
        let (pointer, origin) = (monitors::pointer(), pin.pose.place().origin());
        pin.pose.move_by(pointer.x - at.x - origin.x, pointer.y - at.y - origin.y);
        let own = pin.pose.screen().id;
        if let Some(screen) = nearest(&self.screens, pointer).filter(|screen| screen.id != own) {
            // It looks as large on the other monitor, and the same point of it stays under the pointer.
            pin.pose.enter(*screen, Some(pointer));
            let origin = pin.pose.place().origin();
            self.held = Some((pin.id, pointer.moved(-origin.x, -origin.y)));
            set_timer(pin.window(), SHARP_TIMER, SHARP);
        }
        pin.settle();
    }

    fn release(&mut self, index: usize) {
        // SAFETY: Only gives up what `hold` has taken.
        let _ = unsafe { ReleaseCapture() };
        if self.held.take().is_some() {
            self.stay_visible(index);
        }
    }

    fn stay_visible(&mut self, index: usize) {
        let pin = &mut self.pins[index];
        pin.pose.stay_visible(&self.screens);
        pin.settle();
    }

    fn wheel(&mut self, index: usize, parameter: WPARAM) -> Result<Option<Deed>> {
        let notches = f64::from((parameter.0 >> 16) as i16) / f64::from(WHEEL_DELTA);
        let pin = &mut self.pins[index];
        pin.land();
        if is_held_down(VK_MENU) {
            // SAFETY: Only asks.
            if unsafe { GetForegroundWindow() } != pin.window() {
                hush_alt();
            }
            let opacity = pin.opacity() + notches as f32 * FAINTER;
            return pin.set_opacity(opacity).map(|()| None);
        }
        let wanted = pin.pose.zoom() * LARGER.powf(notches);
        self.zoom(index, wanted, Some(monitors::pointer()));
        Ok(None)
    }

    /// The pixels that there are have to do until the size does not change any more.
    fn zoom(&mut self, index: usize, wanted: f64, around: Option<Point>) {
        let pin = &mut self.pins[index];
        pin.land();
        if pin.pose.zoom_to(wanted, around) {
            set_timer(pin.window(), SHARP_TIMER, SHARP);
            self.stay_visible(index);
        }
    }

    // MARK: The keyboard

    fn key(&mut self, easel: &Easel, index: usize, key: VIRTUAL_KEY) -> Result<Option<Deed>> {
        let step = if is_down(VK_SHIFT) { 10 } else { 1 };
        let (dx, dy) = match key {
            VK_LEFT => (-step, 0),
            VK_RIGHT => (step, 0),
            VK_UP => (0, -step),
            VK_DOWN => (0, step),
            _ => return self.command(easel, index, key),
        };
        let pin = &mut self.pins[index];
        pin.land();
        pin.pose.move_by(dx, dy);
        let (own, middle) = (pin.pose.screen().id, pin.pose.middle_pixel());
        if let Some(screen) = nearest(&self.screens, middle).filter(|screen| screen.id != own) {
            pin.pose.enter(*screen, None);
            set_timer(pin.window(), SHARP_TIMER, SHARP);
        }
        self.stay_visible(index);
        Ok(None)
    }

    fn command(&mut self, easel: &Easel, index: usize, key: VIRTUAL_KEY) -> Result<Option<Deed>> {
        let zoom = self.pins[index].pose.zoom();
        let entry = match (key, is_down(VK_CONTROL)) {
            (VK_C, true) => Entry::Copy,
            (VK_O, false) => Entry::Read,
            (VK_E, false) => Entry::Edit,
            (VK_0 | VK_NUMPAD0, true) => Entry::Reset,
            (VK_ESCAPE, _) | (VK_W, true) => Entry::Close,
            (VK_OEM_PLUS | VK_ADD, true) => {
                self.zoom(index, zoom * LARGER * LARGER, None);
                return Ok(None);
            }
            (VK_OEM_MINUS | VK_SUBTRACT, true) => {
                self.zoom(index, zoom / LARGER / LARGER, None);
                return Ok(None);
            }
            _ => return Ok(None),
        };
        self.perform(easel, index, entry)
    }
}

/// Whether a key is down right now, whatever program has the keyboard.
fn is_held_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}
