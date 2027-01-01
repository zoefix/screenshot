//! The bar itself. What it shows lies in the window with the pictures, and a window of its own catches the pointer exactly
//! where the bar is.

use std::fmt;

use windows::UI::Composition::ContainerVisual;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos,
};
use windows::core::Result;

use super::face::{self, Touched};
use super::hands::Hands;
use super::layout::{AROUND_STATUS, Button, HEIGHT, Layout, Part, Place, SIGN, State};
use super::spinner::Spinner;
use crate::canvas::{Easel, Font, Weight, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::overlay::Glass;
use crate::overlay::placement::{self, pixels};
use crate::texts;

/// Between the bar and the sides of the monitor, at least.
const EDGE: f32 = 12.0;
/// Between the bar and what explains something on it.
const GAP: f32 = 8.0;
/// A few words about a button, with their keys, and longer ones about what is in the way. In points.
const NAME: Font = Font::Words(11.0, Weight::Regular);
const NAME_HEIGHT: f32 = 24.0;
const STORY: Font = Font::Words(12.0, Weight::Regular);
const WIDEST: f32 = 420.0;

/// Where a bar belongs, and how it has to look there.
#[derive(Debug, Clone, Copy)]
pub struct Stand {
    /// What it is about, on the desktop.
    pub around: Area,
    /// The part of the monitor that it may cover.
    pub limits: Area,
    /// Pixels per point.
    pub scale: f32,
    pub accent: [u8; 3],
    pub is_secret: bool,
    pub is_calm: bool,
}

pub struct Bar {
    pieces: Vec<Glass>,
    tip: Glass,
    spinner: Option<Spinner>,
    pub(super) state: State,
    pub(super) layout: Layout,
    pub(super) stand: Stand,
    /// On the desktop.
    place: Area,
    /// The user has put it somewhere else, so it stays there.
    pub(super) is_by_hand: bool,
    /// The corner from which everything in the window with the pictures counts.
    corner: Point,
    /// The button that has just worked.
    said: Option<Button>,
    pub(super) hands: Hands,
    pub(super) touch: Floating,
}

impl fmt::Debug for Bar {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Bar").field("place", &self.place).finish_non_exhaustive()
    }
}

impl Bar {
    /// Nobody can see it yet. `glass` and `notes` are where it lies and what explains it, and both count from `corner`.
    pub fn new(
        easel: &Easel,
        (glass, notes, corner): (&ContainerVisual, &ContainerVisual, Point),
        state: State,
        stand: Stand,
    ) -> Result<Self> {
        let nowhere = Area::new(stand.around.origin(), Size { width: 1, height: 1 });
        let touch = Floating::new(easel, texts::TRANSLATE_TOOLBAR.get(), nowhere, Touch::Takes, stand.is_secret)?;
        let mut bar = Self {
            pieces: Vec::new(),
            tip: Glass::new(easel, notes, stand.scale)?,
            spinner: None,
            layout: Layout::default(),
            state,
            stand,
            place: nowhere,
            is_by_hand: false,
            corner,
            said: None,
            hands: Hands::default(),
            touch,
        };
        bar.layout = bar.laid_out(easel);
        for _ in &bar.layout.pieces {
            bar.pieces.push(Glass::new(easel, glass, stand.scale)?);
        }
        bar.arrange(easel)?;
        Ok(bar)
    }

    pub fn window(&self) -> HWND {
        self.touch.window
    }

    pub fn place(&self) -> Area {
        self.place
    }

    pub(super) fn pixels(&self, points: f32) -> i32 {
        pixels(points, self.stand.scale)
    }

    /// Counts from the corner of the bar.
    fn area(&self, [left, top, width, height]: Place) -> Area {
        let size = Size { width: self.pixels(width), height: self.pixels(height) };
        Area::new(Point::new(self.pixels(left), self.pixels(top)), size)
    }

    /// Where a button is on the desktop.
    pub fn place_of(&self, button: Button) -> Area {
        let place = self.layout.place_of(Part::Button(button)).unwrap_or_default();
        self.area(place).moved(self.place.left, self.place.top)
    }

    /// Whether it lies below what it is about. Everything that explains it goes to the side that is away from that.
    pub fn is_below(&self) -> bool {
        self.place.top >= self.stand.around.bottom
    }

    // MARK: What is on it

    pub fn state(&self) -> &State {
        &self.state
    }

    pub fn stand(&self) -> Stand {
        self.stand
    }

    pub fn show(&mut self, easel: &Easel, state: State) -> Result<()> {
        self.state = state;
        self.arrange(easel)
    }

    /// It belongs to something else, or to another place.
    pub fn stand_by(&mut self, easel: &Easel, around: Area, limits: Area) -> Result<()> {
        (self.stand.around, self.stand.limits, self.is_by_hand) = (around, limits, false);
        self.arrange(easel)
    }

    fn laid_out(&self, easel: &Easel) -> Layout {
        let most = self.stand.limits.width() as f32 / self.stand.scale - 2.0 * EDGE;
        Layout::new(&self.state, most, |part, room| face::words(easel, &self.state, part, room))
    }

    fn arrange(&mut self, easel: &Easel) -> Result<()> {
        self.layout = self.laid_out(easel);
        let size = Size { width: self.pixels(self.layout.width), height: self.pixels(self.layout.height) };
        let Stand { around, limits, scale, .. } = self.stand;
        let place = if self.is_by_hand {
            // It keeps its middle when it gets wider or narrower.
            let corner = self.place.origin().moved((self.place.width() - size.width) / 2, 0);
            Area::new(corner, size).kept_within(limits)
        } else {
            Area::new(placement::bar(size, around, None, limits, scale), size)
        };
        self.put(place)?;
        self.turn(easel)?;
        self.draw(easel)?;
        self.explain(easel)
    }

    /// Everything that belongs to it goes along.
    pub(super) fn put(&mut self, place: Area) -> Result<()> {
        self.place = place;
        self.touch.move_to(place);
        let corner = place.origin().moved(-self.corner.x, -self.corner.y);
        for (glass, piece) in self.pieces.iter_mut().zip(&self.layout.pieces) {
            let [left, top, ..] = piece.place.map(|length| pixels(length, self.stand.scale));
            glass.move_to(corner.moved(left, top))?;
        }
        Ok(())
    }

    /// What it is about goes somewhere, and it goes along until somebody finds a better place for it.
    pub fn move_by(&mut self, dx: i32, dy: i32) -> Result<()> {
        self.stand.around = self.stand.around.moved(dx, dy);
        self.tip.show(false)?;
        self.put(self.place.moved(dx, dy))
    }

    /// Something turns as long as nobody knows how it ends.
    fn turn(&mut self, easel: &Easel) -> Result<()> {
        if !self.state.status.is_busy() {
            self.spinner = None;
            return Ok(());
        }
        let found = self.layout.pieces.iter().zip(&self.pieces).find_map(|(piece, glass)| {
            let (_, place) = piece.parts.iter().find(|(part, _)| *part == Part::Status)?;
            Some((piece.place, *place, glass))
        });
        let Some(([left, ..], [status, ..], glass)) = found else { return Ok(()) };
        if self.spinner.is_none() {
            self.spinner = Some(Spinner::new(easel, &glass.visual, self.stand.scale, self.stand.is_calm)?);
        }
        let (x, y) = (status - left + AROUND_STATUS, (HEIGHT - SIGN) / 2.0);
        self.spinner.as_ref().map_or(Ok(()), |spinner| spinner.move_to(x * self.stand.scale, y * self.stand.scale))
    }

    pub(super) fn draw(&mut self, easel: &Easel) -> Result<()> {
        let accent = self.stand.accent.map(|part| f32::from(part) / 255.0);
        let (state, room, hovered, said) = (&self.state, self.layout.room, self.hands.hovered, self.said);
        for (glass, piece) in self.pieces.iter_mut().zip(&self.layout.pieces) {
            let [x, y, width, height] = piece.place;
            let size = Size { width: pixels(width, self.stand.scale), height: pixels(height, self.stand.scale) };
            glass.draw(easel, size, HEIGHT / 2.0, |pen| {
                piece.parts.iter().try_for_each(|(part, [left, top, width, height])| {
                    let touched = Touched {
                        is_hovered: hovered == Some(*part),
                        has_worked: said.is_some_and(|button| *part == Part::Button(button)),
                    };
                    let place = [left - x, top - y, *width, *height];
                    face::draw(pen, (state, room), (*part, place), touched, accent)
                })
            })?;
        }
        Ok(())
    }

    /// Says for a moment that something has worked, or not any more.
    pub fn confirm(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.said == button {
            return Ok(());
        }
        self.said = button;
        self.draw(easel)
    }

    // MARK: What explains it

    /// The name of the button under the pointer with its keys, or what is in the way.
    pub(super) fn explain(&mut self, easel: &Easel) -> Result<()> {
        if self.hands.is_dragging() {
            return self.tip.show(false);
        }
        let hovered = self.hands.hovered;
        if let Some(Part::Button(button)) = hovered {
            let hints = face::hints(button);
            if !hints.is_empty() {
                return self.show_hints(easel, &hints, self.place_of(button));
            }
        }
        let is_asked = hovered == Some(Part::Status);
        match face::story(&self.state, self.layout.room, is_asked) {
            Some(story) => self.show_story(easel, &story),
            None => self.tip.show(false),
        }
    }

    /// Something else opens in the same place.
    pub fn hush(&self) -> Result<()> {
        self.tip.show(false)
    }

    fn show_hints(&mut self, easel: &Easel, hints: &[(&str, &str)], button: Area) -> Result<()> {
        const INSET: f32 = 10.0;
        /// Between a name and its key, and between two of these.
        const SPACES: (f32, f32) = (8.0, 14.0);
        let wide = |text: &str| easel.letters.lay_out(text, NAME).map_or(0.0, |(_, width, _)| width.ceil());
        let mut words = Vec::new();
        let mut left = INSET;
        for (name, key) in hints {
            words.push((*name, left, white(1.0)));
            left += wide(name);
            if !key.is_empty() {
                left += SPACES.0;
                words.push((*key, left, white(0.66)));
                left += wide(key);
            }
            left += SPACES.1;
        }
        let size = Size { width: self.pixels(left - SPACES.1 + INSET), height: self.pixels(NAME_HEIGHT) };
        self.tip.draw(easel, size, NAME_HEIGHT / 2.0, |pen| {
            words
                .iter()
                .try_for_each(|(text, left, ink)| pen.write(text, NAME, *left, NAME_HEIGHT / 2.0, *ink).map(|_| ()))
        })?;
        self.place_tip(size, button.middle().x)
    }

    fn show_story(&mut self, easel: &Easel, story: &str) -> Result<()> {
        const INSET: (f32, f32) = (14.0, 8.0);
        let (_, width, height) = easel.letters.lay_out_within(story, STORY, WIDEST)?;
        let size = Size { width: self.pixels(width + 2.0 * INSET.0), height: self.pixels(height + 2.0 * INSET.1) };
        self.tip.draw(easel, size, 13.0, |pen| {
            pen.write_block(story, STORY, [INSET.0, INSET.1, width + 1.0], white(0.94))
        })?;
        self.place_tip(size, self.place.middle().x)
    }

    /// On the side that is away from the picture if there is room, with its middle as close as possible to `middle`.
    fn place_tip(&mut self, size: Size, middle: i32) -> Result<()> {
        let (gap, limits) = (self.pixels(GAP), self.stand.limits.grown(-self.pixels(EDGE / 2.0)));
        let (above, below) = (self.place.top - gap - size.height, self.place.bottom + gap);
        let (fits_above, fits_below) = (above >= limits.top, below + size.height <= limits.bottom);
        let goes_below = if self.is_below() { fits_below || !fits_above } else { !fits_above && fits_below };
        let origin = Point::new(middle - size.width / 2, if goes_below { below } else { above });
        let place = Area::new(origin, size).kept_within(Area { top: i32::MIN / 2, bottom: i32::MAX / 2, ..limits });
        self.tip.move_to(place.origin().moved(-self.corner.x, -self.corner.y))?;
        self.tip.show(true)
    }

    // MARK: The window

    /// Comes in where it was put. `cover` is the window that covers the screen right now, if there is one.
    pub fn appear(&self, easel: &Easel, cover: Option<HWND>) -> Result<()> {
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { SetWindowPos(self.touch.window, Some(cover.unwrap_or(HWND_TOPMOST)), 0, 0, 0, 0, flags) };
        self.pieces.iter().try_for_each(|glass| {
            glass.show(true)?;
            if self.stand.is_calm { Ok(()) } else { glass.rise(easel) }
        })
    }

    /// In front of all others, or only in front of ordinary ones.
    pub fn raise(&self, is_topmost: bool) {
        let (flags, place) =
            (SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE, if is_topmost { HWND_TOPMOST } else { HWND_NOTOPMOST });
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { SetWindowPos(self.touch.window, Some(place), 0, 0, 0, 0, flags) };
    }

    /// Everything of it that lies in the window with the pictures.
    pub fn vanish(&self, (glass, notes, _): (&ContainerVisual, &ContainerVisual, Point)) -> Result<()> {
        let siblings = glass.Children()?;
        self.pieces.iter().try_for_each(|piece| siblings.Remove(&piece.visual))?;
        notes.Children()?.Remove(&self.tip.visual)
    }

    /// `at` counts from the corner of the bar.
    pub(super) fn part_at(&self, at: Point) -> Option<Part> {
        self.layout.part_at(at.x as f32 / self.stand.scale, at.y as f32 / self.stand.scale)
    }
}
