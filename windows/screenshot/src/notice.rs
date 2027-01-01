//! A few words at the bottom of the screen that go away by themselves, and the seconds before something begins.

use screenshot_access::{Deed, Item, Role, Scene};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_ESCAPE, VK_RETURN, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_HAND, LoadCursorW, MSG, SetCursor, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
};
use windows::core::Result;

use crate::access::{asked, place as place_on_desktop};
use crate::app::KEYBOARD;
use crate::canvas::{Easel, Font, Pen, Weight, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::keyboard;
use crate::monitors::Monitor;
use crate::overlay::Glass;
use crate::overlay::placement::pixels;
use crate::texts;
use crate::thumbnail::pill::{self, Label, Tone};

const WORDS: Font = Font::Words(13.0, Weight::Regular);
const NUMBER: Font = Font::Words(46.0, Weight::Strong);
const WIDEST: f32 = 440.0;
const RADIUS: f32 = 19.0;
/// Room for the shadow.
const ROOM: f32 = 24.0;
const DISC: f32 = 112.0;
/// A button below the words: how high it is, and its distance from them, from the edge and from its own word.
const BUTTON: f32 = 30.0;
const GAP: f32 = 12.0;
const AROUND_WORD: f32 = 20.0;

/// A page of the settings of Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Which programs may use them.
    Microphones,
    Cameras,
    /// The parts of Windows that can be added.
    Features,
}

impl Page {
    pub fn address(self) -> &'static str {
        match self {
            Self::Microphones => "ms-settings:privacy-microphone",
            Self::Cameras => "ms-settings:privacy-webcam",
            Self::Features => "ms-settings:optionalfeatures",
        }
    }
}

/// What the button on a notice does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Page(Page),
    /// The image on the clipboard goes to whoever translates.
    Translate,
}

impl Offer {
    fn word(self) -> &'static str {
        match self {
            Self::Page(_) => texts::STUDIO_RECORDING_OPEN_SETTINGS.get(),
            Self::Translate => texts::SELECTION_TRANSLATE.get(),
        }
    }
}

/// What somebody does about a notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accept(Offer),
    Close,
}

/// The only thing on a notice that takes the pointer and the keyboard.
#[derive(Debug)]
struct Button {
    touch: Floating,
    offer: Offer,
    /// On the glass, and how large all of that is, in points.
    spot: [f32; 4],
    extent: (f32, f32),
    is_focused: bool,
}

impl Button {
    fn draw(&self, easel: &Easel, pen: &Pen<'_>, words: &str) -> Result<()> {
        pen.write_block(words, WORDS, [16.0, GAP, self.extent.0 - 31.0], white(1.0))?;
        let label = Label { symbol: None, word: self.offer.word() };
        pill::draw(easel, pen, self.spot, Tone::Faint, label, self.is_focused)?;
        if self.is_focused { pen.ring(self.spot, BUTTON / 2.0) } else { Ok(()) }
    }
}

#[derive(Debug)]
pub struct Notice {
    glass: Glass,
    words: String,
    /// The seconds that are left, if it counts them.
    left: Option<u32>,
    button: Option<Button>,
    // Goes last.
    floating: Floating,
    scale: f32,
}

/// Where a notice of this size in points goes: near the lower edge of what is free of a monitor.
fn place(monitor: &Monitor, (width, height): (f32, f32)) -> Area {
    let scale = monitor.scale;
    let size = Size { width: pixels(width, scale), height: pixels(height, scale) };
    let visible = monitor.work.moved(monitor.place.left, monitor.place.top);
    let x = visible.left + (visible.width() - size.width) / 2;
    Area::new(Point::new(x, visible.bottom - pixels(64.0, scale) - size.height), size)
}

impl Notice {
    /// Says something. Long texts take several lines.
    pub fn words(easel: &Easel, monitor: &Monitor, text: &str, is_secret: bool, is_calm: bool) -> Result<Self> {
        let (_, width, height) = easel.letters.lay_out_within(text, WORDS, WIDEST)?;
        let (wide, high) = (width + 32.0, height + 20.0);
        let notice = Self::new(easel, text, place(monitor, (wide, high)), monitor.scale, is_secret)?;
        notice.finish(easel, (wide, high), (high / 2.0).min(RADIUS), is_calm, |pen| {
            pen.write_block(text, WORDS, [16.0, 10.0, width + 1.0], white(1.0))
        })
    }

    /// The same with a button.
    pub fn offer(
        easel: &Easel,
        monitor: &Monitor,
        (text, offer): (&str, Offer),
        is_secret: bool,
        is_calm: bool,
    ) -> Result<Self> {
        let (word, scale) = (offer.word(), monitor.scale);
        let (_, width, height) = easel.letters.lay_out_within(text, WORDS, WIDEST)?;
        let button = easel.letters.lay_out(word, WORDS)?.1 + 2.0 * AROUND_WORD;
        let (wide, high) = (width.max(button) + 32.0, height + BUTTON + 3.0 * GAP);
        let spot = [(wide - button) / 2.0, height + 2.0 * GAP, button, BUTTON];
        let all = place(monitor, (wide, high));
        let mut notice = Self::new(easel, text, all, scale, is_secret)?;
        let [left, top, across, down] = spot.map(|length| pixels(length, scale));
        let area = Area::new(all.origin().moved(left, top), Size { width: across, height: down });
        let touch = Floating::new(easel, word, area, Touch::Takes, is_secret)?;
        let button = Button { touch, offer, spot, extent: (wide, high), is_focused: false };
        notice = notice.finish(easel, (wide, high), RADIUS, is_calm, |pen| button.draw(easel, pen, text))?;
        button.touch.show();
        notice.button = Some(button);
        Ok(notice)
    }

    /// Whether it is the window of the button. That of the words has nothing to do with the user.
    pub fn owns(&self, window: HWND) -> bool {
        self.button() == Some(window)
    }

    pub fn button(&self) -> Option<HWND> {
        self.button.as_ref().map(|button| button.touch.window)
    }

    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Answer>> {
        let Some(offer) = self.button.as_ref().map(|button| button.offer) else { return Ok(None) };
        if let Some((_, deed)) = asked(message) {
            if deed == Deed::Focus {
                self.take_keyboard(easel)?;
            }
            return Ok((deed == Deed::Press).then_some(Answer::Accept(offer)));
        }
        match message.message {
            WM_MOUSEMOVE => {
                // SAFETY: The cursor belongs to the system.
                unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
                Ok(None)
            }
            WM_LBUTTONUP => Ok(Some(Answer::Accept(offer))),
            WM_KEYDOWN => Ok(match VIRTUAL_KEY(message.wParam.0 as u16) {
                VK_RETURN | VK_SPACE => Some(Answer::Accept(offer)),
                VK_ESCAPE => Some(Answer::Close),
                _ => None,
            }),
            KEYBOARD if message.wParam.0 == 0 => self.focus(easel, false).map(|()| None),
            _ => Ok(None),
        }
    }

    // MARK: Without a mouse

    /// Somebody has gone to its button with the keys, which everybody can see.
    pub fn take_keyboard(&mut self, easel: &Easel) -> Result<()> {
        if let Some(window) = self.button() {
            keyboard::borrow(window);
        }
        self.focus(easel, true)
    }

    pub fn has_keyboard(&self) -> bool {
        self.button.as_ref().is_some_and(|button| button.touch.has_keyboard())
    }

    fn focus(&mut self, easel: &Easel, is_focused: bool) -> Result<()> {
        let Some(button) = self.button.as_mut().filter(|button| button.is_focused != is_focused) else {
            return Ok(());
        };
        button.is_focused = is_focused;
        let (width, height) = button.extent;
        let size = Size { width: pixels(width, self.scale), height: pixels(height, self.scale) };
        self.glass.draw(easel, size, RADIUS, |pen| button.draw(easel, pen, &self.words))
    }

    /// Has its words read aloud.
    pub fn announce(&self) {
        self.floating.announce(&self.words, false);
    }

    pub fn announce_seconds(&self, seconds: u32) {
        self.floating.announce(&format!("{}: {seconds}", self.words), false);
    }

    /// Tells whoever listens what is on it.
    pub fn describe(&self) {
        self.floating.tell(|| {
            let place = place_on_desktop(self.floating.place(), Point::default());
            let left = self.left.map(|seconds| seconds.to_string()).unwrap_or_default();
            // Nobody wants to hear each of the seconds.
            Scene::new(vec![Item::new(1, Role::Text, self.words.as_str(), place).with_value(left).quiet()], None)
        });
        if let Some(Button { touch, offer, .. }) = &self.button {
            touch.tell(|| {
                let place = place_on_desktop(touch.place(), Point::default());
                let button = Item::new(1, Role::Button, offer.word(), place).with_help(self.words.as_str());
                Scene::new(vec![button], touch.has_keyboard().then_some(1))
            });
        }
    }

    /// The seconds that are left, in the middle of an area of the desktop.
    pub fn seconds(easel: &Easel, scale: f32, within: Area, seconds: u32, is_secret: bool) -> Result<Self> {
        let side = pixels(DISC, scale);
        let middle = within.origin().moved((within.width() - side) / 2, (within.height() - side) / 2);
        let place = Area::new(middle, Size { width: side, height: side });
        let mut notice = Self::new(easel, texts::COUNTDOWN.get(), place, scale, is_secret)?;
        notice.left = Some(seconds);
        notice.finish(easel, (DISC, DISC), DISC / 2.0, true, |pen| number(pen, seconds))
    }

    pub fn count(&mut self, easel: &Easel, seconds: u32) -> Result<()> {
        self.left = Some(seconds);
        let side = pixels(DISC, self.scale);
        self.glass.draw(easel, Size { width: side, height: side }, DISC / 2.0, |pen| number(pen, seconds))
    }

    fn new(easel: &Easel, title: &str, place: Area, scale: f32, is_secret: bool) -> Result<Self> {
        let room = pixels(ROOM, scale);
        let floating = Floating::new(easel, title, place.grown(room), Touch::None, is_secret)?;
        let target = floating.target.as_ref().expect("a new window has one");
        let mut glass = Glass::new(easel, &target.root, scale)?;
        glass.move_to(Point::new(room, room))?;
        Ok(Self { glass, words: title.to_owned(), left: None, button: None, floating, scale })
    }

    fn finish(
        mut self,
        easel: &Easel,
        (width, height): (f32, f32),
        radius: f32,
        is_calm: bool,
        paint: impl FnOnce(&Pen<'_>) -> Result<()>,
    ) -> Result<Self> {
        let size = Size { width: pixels(width, self.scale), height: pixels(height, self.scale) };
        self.glass.draw(easel, size, radius, paint)?;
        self.glass.show(true)?;
        self.floating.show();
        if !is_calm {
            self.glass.rise(easel)?;
        }
        Ok(self)
    }
}

fn number(pen: &Pen<'_>, seconds: u32) -> Result<()> {
    pen.write_centered(&seconds.to_string(), NUMBER, DISC / 2.0, DISC / 2.0 - 2.0, white(1.0))
}

/// How long somebody needs to read a text, in milliseconds.
pub fn reading_time(text: &str) -> u32 {
    (1400 + text.chars().count() as u32 * 55).clamp(1800, 9000)
}
