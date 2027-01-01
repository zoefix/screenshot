//! The text that was read, next to where it was. It is on the clipboard already, so the card leaves the keyboard to
//! whatever the user was doing, and goes away by itself like a thumbnail. A click into the text keeps it, and then
//! everything in it can be selected and corrected.

mod face;

use std::fmt;

use screenshot_reading::Reading;
use windows::UI::Composition::{CompositionDrawingSurface, SpriteVisual};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_C,
    VK_CONTROL, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_W,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MF_STRING, MSG, SetForegroundWindow, SetTimer,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER,
};
use windows::core::{HSTRING, Result};

use self::face::{WORDS, labels};
use super::frame::Frame;
use super::layout::{self, Button, Form, INNER, Layout, WIDTH};
use super::rows::{Row, rows};
use super::stay::Stay;
use super::text_box::TextBox;
use crate::canvas::Easel;
use crate::geometry::{Area, Point, Size};
use crate::monitors::{self, Monitor};
use crate::overlay::placement::pixels;
use crate::texts;

const WM_MOUSELEAVE: u32 = 0x02A3;
/// How often to look whether somebody still needs the card, in milliseconds.
const LOOK_TIMER: usize = 1;
const LOOK: u32 = 200;
/// How long a button says that it has worked.
const SAID: u32 = 1200;
/// The scroll bar below long lines.
const BAR: f32 = 18.0;

/// What the user wants, as far as the card cannot do it by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Copy(String),
    /// A web page.
    Open(String),
    Close,
}

/// How the card has to behave.
#[derive(Debug, Clone, Copy)]
pub struct Manner {
    /// How long it stays when nobody touches it.
    pub seconds: u32,
    pub is_secret: bool,
    pub is_calm: bool,
}

#[derive(Debug, Clone, Copy)]
enum Press {
    Button(Button),
    /// The card moves along. Where the pointer and the card were on the desktop.
    Ground(Point, Area),
}

pub struct Card {
    // Goes before the text, whose window is a part of it.
    frame: Frame,
    text: Option<TextBox>,
    face: SpriteVisual,
    surface: Option<(Size, CompositionDrawingSurface)>,
    /// In paragraphs, and as it was on the screen.
    texts: [String; 2],
    form: Form,
    has_forms: bool,
    rows: Vec<Row>,
    layout: Layout,
    /// On the desktop.
    place: Area,
    /// What the card must not leave by itself.
    visible: Area,
    scale: f32,
    hovered: Option<Button>,
    /// The one that the keyboard presses.
    focused: Option<Button>,
    pressed: Option<Press>,
    /// The button that has just worked, and for how long it says so.
    said: Option<(Button, u32)>,
    stay: Stay,
}

impl fmt::Debug for Card {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Card").field("place", &self.place).finish_non_exhaustive()
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

impl Card {
    /// `origin` is where the picture was on the desktop.
    pub fn new(easel: &Easel, reading: &Reading, origin: Area, monitor: &Monitor, manner: Manner) -> Result<Self> {
        let scale = monitor.scale;
        let texts = [reading.text(), reading.layout()];
        let narrow = Size { width: pixels(WIDTH, scale), height: 1 };
        let frame = Frame::new(easel, narrow, manner.is_secret, manner.is_calm)?;
        let text = if texts[0].is_empty() { None } else { Some(TextBox::new(frame.window, scale)?) };
        let face = easel.sprite(&frame.target.as_ref().expect("a new window has one").root)?;
        let mut card = Self {
            frame,
            text,
            face,
            surface: None,
            form: Form::Paragraphs,
            has_forms: texts[0] != texts[1],
            rows: rows(reading, &texts[0]),
            texts,
            layout: Layout::default(),
            place: Area::new(origin.origin(), narrow),
            visible: monitor.work.moved(monitor.place.left, monitor.place.top),
            scale,
            hovered: None,
            focused: None,
            pressed: None,
            said: None,
            stay: Stay::new(manner.seconds),
        };
        card.show_form(easel, Form::Paragraphs)?;
        card.place = layout::beside(card.size(), origin, card.visible, scale);
        card.frame.move_to(card.place);
        // SAFETY: A timer of this window, which goes with it.
        unsafe { SetTimer(Some(card.frame.window), LOOK_TIMER, LOOK, None) };
        Ok(card)
    }

    /// `cover` is the window that covers the screen right now, if there is one.
    pub fn show(&self, cover: Option<HWND>) {
        self.frame.show(cover);
    }

    pub fn owns(&self, window: HWND) -> bool {
        window == self.frame.window || self.text.as_ref().is_some_and(|text| text.window == window)
    }

    /// On the desktop.
    pub fn place(&self) -> Area {
        self.place
    }

    fn size(&self) -> Size {
        Size { width: pixels(WIDTH, self.scale), height: pixels(self.layout.height, self.scale) }
    }

    /// The text in one of its forms, and everything else around it.
    fn show_form(&mut self, easel: &Easel, form: Form) -> Result<()> {
        self.form = form;
        let mut height = None;
        if let Some(text_box) = &mut self.text {
            let text = &self.texts[form as usize];
            text_box.show(text, form)?;
            let whole = match text_box.height(pixels(INNER, self.scale)) {
                Some(pixels) => pixels as f32 / self.scale,
                None => easel.letters.lay_out_within(text, WORDS, INNER)?.2,
            };
            let has_bar = form == Form::AsShown && layout::is_wide(text);
            height = Some(whole + if has_bar { BAR } else { 0.0 } + 2.0);
        }
        let pages: Vec<bool> = self.rows.iter().map(|row| row.page.is_some()).collect();
        self.layout = Layout::new(height, self.has_forms, &pages, labels(easel)?);
        if let Some(text_box) = &self.text {
            let [left, top, width, height] = self.layout.text.map(|points| pixels(points, self.scale));
            text_box.move_to(Area::new(Point::new(left, top), Size { width, height }));
        }
        let limits = self.visible.grown(-pixels(12.0, self.scale));
        self.place = Area::new(self.place.origin(), self.size()).kept_within(limits);
        self.frame.move_to(self.place);
        self.draw(easel)
    }

    // MARK: What the user does

    /// Returns what the user wants. `is_covered` says that something else covers the screen, so nobody can have seen
    /// the card.
    pub fn input(&mut self, easel: &Easel, message: &MSG, is_covered: bool) -> Result<Option<Action>> {
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        let is_on_text = message.hwnd != self.frame.window;
        match message.message {
            WM_KEYDOWN => return self.key(easel, VIRTUAL_KEY(message.wParam.0 as u16), is_on_text),
            WM_LBUTTONDOWN if is_on_text => {
                self.stay.keep();
                self.focus(easel, None)?;
            }
            WM_RBUTTONUP if is_on_text => return Ok(self.menu()),
            // Everything else is between the system and its control, which has timers as well.
            _ if is_on_text => {}
            WM_TIMER => return self.look(easel, is_covered),
            WM_MOUSEMOVE => self.point(easel, at, Point::new(message.pt.x, message.pt.y))?,
            WM_MOUSELEAVE => self.hover(easel, None)?,
            WM_LBUTTONDOWN => {
                let ground = Press::Ground(Point::new(message.pt.x, message.pt.y), self.place);
                self.pressed = Some(self.button_at(at).map_or(ground, Press::Button));
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(self.frame.window) };
            }
            WM_LBUTTONUP => {
                // SAFETY: Only gives up what was taken above.
                let _ = unsafe { ReleaseCapture() };
                if let Some(Press::Button(button)) = self.pressed.take()
                    && self.button_at(at) == Some(button)
                {
                    return self.press(easel, button);
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn button_at(&self, at: Point) -> Option<Button> {
        self.layout.button_at(at.x as f32 / self.scale, at.y as f32 / self.scale)
    }

    /// `on_desktop` is the same place, which does not move along with the card.
    fn point(&mut self, easel: &Easel, at: Point, on_desktop: Point) -> Result<()> {
        if let Some(Press::Ground(pointer, place)) = self.pressed {
            self.place = place.moved(on_desktop.x - pointer.x, on_desktop.y - pointer.y);
            self.frame.move_to(self.place);
            return Ok(());
        }
        let (size, window) = (size_of::<TRACKMOUSEEVENT>() as u32, self.frame.window);
        let mut wanted = TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: window, ..Default::default() };
        // SAFETY: The structure is complete, and the window belongs to this thread.
        let _ = unsafe { TrackMouseEvent(&mut wanted) };
        self.hover(easel, self.button_at(at))
    }

    fn hover(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.hovered == button {
            return Ok(());
        }
        self.hovered = button;
        self.draw(easel)
    }

    fn focus(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.focused == button {
            return Ok(());
        }
        self.focused = button;
        self.draw(easel)
    }

    fn press(&mut self, easel: &Easel, button: Button) -> Result<Option<Action>> {
        let copied = match button {
            Button::Close => return Ok(Some(Action::Close)),
            Button::Open(index) => {
                let page = self.rows.get(index).and_then(|row| row.page.clone());
                return Ok(page.map(Action::Open));
            }
            Button::Form(form) if form == self.form => return Ok(None),
            Button::Form(form) => {
                // Whoever comes back to the other form finds it with all corrections.
                if let Some(text) = &self.text {
                    self.texts[self.form as usize] = text.text();
                }
                self.show_form(easel, form)?;
                return Ok(Some(Action::Copy(self.texts[form as usize].clone())));
            }
            Button::Copy => self.text.as_ref().map(TextBox::chosen),
            Button::CopyRow(index) => self.rows.get(index).map(|row| row.text.clone()),
        };
        let copied = copied.filter(|text| !text.is_empty());
        if copied.is_some() {
            self.said = Some((button, SAID));
            self.draw(easel)?;
        }
        Ok(copied.map(Action::Copy))
    }

    fn key(&mut self, easel: &Easel, key: VIRTUAL_KEY, is_on_text: bool) -> Result<Option<Action>> {
        let is_control = is_down(VK_CONTROL);
        let has_selection = is_on_text && self.text.as_ref().is_some_and(TextBox::has_selection);
        match key {
            VK_ESCAPE => return Ok(Some(Action::Close)),
            VK_W if is_control => return Ok(Some(Action::Close)),
            // The control copies what is selected, but nothing when there is no selection.
            VK_C if is_control && !has_selection => return self.press(easel, Button::Copy),
            VK_TAB if !is_control => {
                let is_forward = !is_down(VK_SHIFT);
                let next = self.layout.next(self.focused.filter(|_| !is_on_text), is_forward);
                // Without a text there is nothing between the last button and the first one.
                let next = next.or_else(|| self.layout.next(None, is_forward).filter(|_| self.text.is_none()));
                match &self.text {
                    Some(text) if next.is_none() => text.focus(),
                    _ => self.frame.focus(),
                }
                self.focus(easel, next)?;
            }
            VK_RETURN | VK_SPACE if !is_on_text => {
                if let Some(button) = self.focused {
                    return self.press(easel, button);
                }
            }
            _ => {}
        }
        Ok(None)
    }

    /// The control has no menu of its own.
    fn menu(&mut self) -> Option<Action> {
        const COPY: usize = 1;
        const SELECT_ALL: usize = 2;
        self.stay.keep();
        let text = self.text.as_ref()?;
        // SAFETY: The menu lives until its choice is known.
        let chosen = unsafe {
            let list = CreatePopupMenu().ok()?;
            for (number, words) in [(COPY, texts::COPY), (SELECT_ALL, texts::READ_SELECT_ALL)] {
                let _ = AppendMenuW(list, MF_STRING, number, &HSTRING::from(words.get()));
            }
            let mut place = POINT::default();
            let _ = GetCursorPos(&mut place);
            let _ = SetForegroundWindow(self.frame.window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            let chosen = TrackPopupMenu(list, flags, place.x, place.y, None, self.frame.window, None);
            let _ = DestroyMenu(list);
            chosen.0 as usize
        };
        text.focus();
        match chosen {
            COPY => Some(Action::Copy(text.chosen())),
            SELECT_ALL => {
                text.select_all();
                None
            }
            _ => None,
        }
    }

    /// Time has gone by.
    fn look(&mut self, easel: &Easel, is_covered: bool) -> Result<Option<Action>> {
        if let Some((button, left)) = self.said {
            self.said = Some((button, left.saturating_sub(LOOK))).filter(|(_, left)| *left > 0);
            if self.said.is_none() {
                self.draw(easel)?;
            }
        }
        let is_needed = is_covered || self.pressed.is_some() || self.place.contains(monitors::pointer());
        Ok(self.stay.pass(LOOK, is_needed).then_some(Action::Close))
    }
}
