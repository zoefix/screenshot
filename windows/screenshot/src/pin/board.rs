//! All pinned images: how they come, what becomes of them when the monitors change, and how they go.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::Result;

use super::looks::{Looks, Wanted};
use super::pose::{Pose, Screen};
use super::window::{FADE, Pin, wanted};
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::monitors::{self, Monitor};
use crate::output::Original;
use crate::texts;

pub use super::window::New;

/// The timers of its window: while it lifts off the screen, when its size has not changed for a while, and when it is
/// gone.
pub const LIFT_TIMER: usize = 1;
pub const SHARP_TIMER: usize = 2;
pub const GONE_TIMER: usize = 3;
/// Whether somebody wants to grab one that lets clicks through. It cannot hear that itself.
pub const GRIP_TIMER: usize = 4;
/// The monitors come and go in bunches.
pub const MONITOR_TIMER: usize = 5;
/// The dark around its text is gone.
pub const LIGHT_TIMER: usize = 6;
/// The keys have rested for a while, and somebody wants to hear what has become of it.
pub const WORDS_TIMER: usize = 7;
const FRAME: u32 = 10;
pub const SHARP: u32 = 120;
pub const GRIP: u32 = 80;
const SETTLE: u32 = 500;
/// Of the keys, until somebody hears what they have changed.
pub const PAUSE: u32 = 450;

/// What somebody else has to do with an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    Copy,
    /// In the folder of the user.
    Save,
    /// Has to have it read. `Board::light` gets the answer.
    Read,
    /// In place of its text, right on top of it.
    Translate,
    /// What was selected of its text.
    CopyText(String),
    /// A web page that its text or a code leads to.
    Open(String),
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
    pub(super) pins: Vec<Pin>,
    pub(super) leaving: Vec<Pin>,
    /// The one that is dragged, and where the pointer holds it.
    pub(super) held: Option<(u32, Point)>,
    /// The one in which somebody selects text with the button down.
    pub(super) selecting: Option<u32>,
    /// The last press was on a text, and the next one may belong to it.
    pub(super) was_on_text: bool,
    /// How many of them somebody has wanted to read.
    pub(super) readings: u32,
    /// The monitors, as they were when somebody has begun to work with an image. To ask for them takes too long for
    /// every movement of the mouse.
    pub(super) screens: Vec<Screen>,
    last_id: u32,
    /// The captures of those that are gone, until somebody asks.
    gone: Vec<String>,
}

pub fn set_timer(window: HWND, timer: usize, time: u32) {
    // SAFETY: The window belongs to this thread.
    unsafe { SetTimer(Some(window), timer, time, None) };
}

pub fn stop_timer(window: HWND, timer: usize) {
    // SAFETY: As above.
    let _ = unsafe { KillTimer(Some(window), timer) };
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
        (self.held, self.selecting) = (None, None);
    }

    pub fn pin(&self, window: HWND) -> Option<&Pin> {
        self.pins.iter().find(|pin| pin.owns(window))
    }

    pub(super) fn index(&self, window: HWND) -> Option<usize> {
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
        pin.announce(texts::PIN_NAME.get());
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
        (self.held, self.selecting) = (None, None);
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

    pub(super) fn close(&mut self, easel: &Easel, index: usize) -> Result<Option<Deed>> {
        let pin = self.pins.remove(index);
        self.start_leaving(easel, pin).map(|()| None)
    }

    /// The history has the capture of an image by now. It comes back if the image has gone already.
    pub fn remember(&mut self, id: u32, capture: String) -> Option<String> {
        let Some(pin) = self.pins.iter_mut().find(|pin| pin.id == id) else { return Some(capture) };
        pin.capture = Some(capture);
        None
    }

    /// The captures that nobody can open from a pinned image any more, each of them once. What the editor has is not
    /// among them.
    pub fn take_gone(&mut self) -> Vec<String> {
        std::mem::take(&mut self.gone)
    }

    /// The editor gets the capture of an image, which stays where it is.
    pub fn share(&mut self, window: HWND) -> Option<String> {
        let pin = self.pins.iter_mut().find(|pin| pin.owns(window))?;
        pin.is_shared |= pin.capture.is_some();
        pin.capture.clone()
    }

    fn start_leaving(&mut self, easel: &Easel, mut pin: Pin) -> Result<()> {
        self.held.take_if(|(id, _)| *id == pin.id);
        self.selecting.take_if(|id| *id == pin.id);
        if let Some(words) = &mut pin.words {
            // Nobody has to read it any more.
            words.errand = None;
        }
        self.gone.extend(pin.capture.take().filter(|_| !pin.is_shared));
        stop_timer(pin.window(), GRIP_TIMER);
        set_timer(pin.window(), GONE_TIMER, FADE);
        let result = pin.leave(easel);
        self.leaving.push(pin);
        result
    }

    // MARK: Monitors

    pub(super) fn look_around(&mut self) {
        self.screens = monitors::all().iter().map(screen).collect();
    }

    /// The monitors may have changed, and the system has not finished yet.
    pub fn wait_for_monitors(&self, window: HWND) {
        set_timer(window, MONITOR_TIMER, SETTLE);
    }

    /// Each of them stays where it was on its monitor, or comes to one that is still there.
    pub(super) fn follow(&mut self, index: usize) -> Option<Deed> {
        self.look_around();
        let pin = &mut self.pins[index];
        let before = pin.pose;
        pin.land();
        pin.pose.follow(&self.screens);
        pin.settle();
        (before.ratio() != pin.pose.ratio()).then_some(Deed::Sharpen)
    }
}
