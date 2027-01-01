//! The bar itself. What it shows is in a window that lets everything through, because there is a shadow around it, and
//! another one catches the pointer exactly where the bar is.

use std::fmt;

use windows::UI::Composition::ContainerVisual;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::Ime::{HIMC, ImmAssociateContext};
use windows::Win32::UI::WindowsAndMessaging::WindowFromPoint;
use windows::core::Result;

use super::face::{self, Touched};
use super::hands::Hands;
use super::items::{Button, Groups, Item};
use super::layout::{Group, HEIGHT, Layout, Place};
use super::placing::{self, Side};
use super::wave::Wave;
use crate::canvas::Easel;
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::monitors;
use crate::overlay::placement::pixels;
use crate::overlay::{Glass, show_tip};
use crate::recording::raise;

/// Around the bar, for its shadow and for the name of the button in use.
const ROOM: f32 = 44.0;
/// Between the bar and the sides of the screen, at least.
const EDGE: f32 = 12.0;

/// Where a bar stands, and how it has to behave there.
#[derive(Debug, Clone, Copy)]
pub struct Stand {
    /// The part of the screen that is free for windows, on the desktop.
    pub work: Area,
    /// Pixels per point.
    pub scale: f32,
    /// What is recorded, on the desktop.
    pub recorded: Area,
    /// The user wants to see no window of this app in any picture.
    pub excludes_own_windows: bool,
    pub accent: [u8; 3],
    pub is_calm: bool,
}

/// One of its pieces of glass, and what is on it right now.
struct Piece {
    glass: Glass,
    drawn: Option<(Group, Vec<Touched>)>,
}

pub struct Bar {
    pieces: Vec<Piece>,
    tip: Glass,
    /// On which piece it is, and where.
    wave: Option<(usize, Place, Wave)>,
    groups: Groups,
    pub(super) layout: Layout,
    /// On the desktop.
    pub(super) place: Area,
    pub(super) stand: Stand,
    /// No picture shows it.
    is_secret: bool,
    /// Another bar is being dragged, and this one goes with it.
    is_pulled: bool,
    pub(super) hands: Hands,
    /// What ends the recording wherever the keyboard is.
    pub(super) hot_key: String,
    pub(super) title: &'static str,
    /// Catches the pointer.
    pub(super) touch: Floating,
    // Goes last.
    look: Floating,
}

impl fmt::Debug for Bar {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Bar").field("place", &self.place).finish_non_exhaustive()
    }
}

fn root(floating: &Floating) -> &ContainerVisual {
    &floating.target.as_ref().expect("it lives as long as the window").root
}

impl Bar {
    /// Has nothing on it, and nobody can see it yet. `title` is what programs call it that read the screen to people.
    pub fn new(easel: &Easel, title: &'static str, stand: Stand, hot_key: String) -> Result<Self> {
        let nowhere = Area::new(stand.work.origin(), Size { width: 1, height: 1 });
        let is_secret = stand.excludes_own_windows;
        let look = Floating::new(easel, "", nowhere, Touch::None, is_secret)?;
        let touch = Floating::new(easel, title, nowhere, Touch::Takes, is_secret)?;
        // Letters are commands here. An input method would keep them to write Chinese or Japanese.
        // SAFETY: The window belongs to this thread.
        unsafe { ImmAssociateContext(touch.window, HIMC::default()) };
        let tip = Glass::new(easel, root(&look), stand.scale)?;
        Ok(Self {
            pieces: Vec::new(),
            tip,
            wave: None,
            groups: Vec::new(),
            layout: Layout::default(),
            place: nowhere,
            stand,
            is_secret,
            is_pulled: false,
            hands: Hands::default(),
            hot_key,
            title,
            touch,
            look,
        })
    }

    /// Gets all messages about the bar, and its menus belong to it.
    pub fn window(&self) -> HWND {
        self.touch.window
    }

    pub fn owns(&self, window: HWND) -> bool {
        window == self.touch.window || window == self.look.window
    }

    pub fn place(&self) -> Area {
        self.place
    }

    pub fn stand(&self) -> Stand {
        self.stand
    }

    /// The side where there is room for menus and for the tools.
    pub fn far_side(&self) -> Side {
        placing::far_side(self.place, self.stand.recorded, self.stand.work)
    }

    /// Where a button is on the desktop.
    pub fn place_of(&self, button: Button) -> Option<Area> {
        let (_, place) = self.layout.find(button)?;
        let origin = self.place.origin();
        Some(self.area(place).moved(origin.x, origin.y))
    }

    pub(super) fn pixels(&self, points: f32) -> i32 {
        pixels(points, self.stand.scale)
    }

    /// Counts from the corner of the bar.
    fn area(&self, [left, top, width, height]: Place) -> Area {
        let size = Size { width: self.pixels(width), height: self.pixels(height) };
        Area::new(Point::new(self.pixels(left), self.pixels(top)), size)
    }

    // MARK: What is on it

    /// Shows these things. The bar keeps its middle when it gets wider or narrower.
    pub fn show(&mut self, easel: &Easel, groups: Groups) -> Result<()> {
        if self.groups == groups {
            return Ok(());
        }
        self.groups = groups;
        self.arrange(easel)
    }

    /// How large it is with what it shows.
    pub fn size(&self) -> Size {
        Size { width: self.pixels(self.layout.width), height: self.pixels(self.layout.height) }
    }

    fn arrange(&mut self, easel: &Easel) -> Result<()> {
        let most = self.stand.work.width() as f32 / self.stand.scale - 2.0 * EDGE;
        self.layout = Layout::new(self.groups.clone(), most, |item| face::words(easel, item));
        if self.pieces.len() != self.layout.groups.len() {
            self.cut_glass(easel)?;
        }
        let (room, places) = (self.pixels(ROOM), self.layout.groups.iter().map(|group| self.area(group.place)));
        let corners: Vec<Point> = places.map(|place| place.origin().moved(room, room)).collect();
        for (piece, corner) in self.pieces.iter_mut().zip(corners) {
            piece.glass.move_to(corner)?;
        }
        let is_usable = |button: &Button| self.layout.find(*button).is_some_and(|(knob, _)| knob.is_usable);
        self.hands.focused = self.hands.focused.filter(is_usable);
        if self.size() != self.place.size() {
            self.put(placing::resized(self.place, self.size(), self.stand.work));
        }
        // Something else may be below the pointer now.
        self.hands.hovered = self.hands.hovered.and_then(|_| {
            let (pointer, origin) = (monitors::pointer(), self.place.origin());
            self.lit_at(pointer.moved(-origin.x, -origin.y))
        });
        self.arrange_wave(easel)?;
        self.draw(easel)?;
        self.announce();
        self.explain(easel)
    }

    /// As many pieces as there are groups.
    fn cut_glass(&mut self, easel: &Easel) -> Result<()> {
        let (root, scale) = (root(&self.look).clone(), self.stand.scale);
        self.wave = None;
        root.Children()?.RemoveAll()?;
        self.pieces.clear();
        for _ in &self.layout.groups {
            let glass = Glass::new(easel, &root, scale)?;
            glass.show(true)?;
            self.pieces.push(Piece { glass, drawn: None });
        }
        // Lies above all of them.
        self.tip = Glass::new(easel, &root, scale)?;
        Ok(())
    }

    fn arrange_wave(&mut self, easel: &Easel) -> Result<()> {
        let wanted = self.layout.wave();
        if self.wave.as_ref().map(|(index, place, _)| (*index, *place)) == wanted {
            return Ok(());
        }
        self.wave = None;
        if let Some((index, place)) = wanted {
            let wave = Wave::new(easel, &self.pieces[index].glass.visual, place, self.stand.scale)?;
            self.wave = Some((index, place, wave));
        }
        Ok(())
    }

    /// How loud the microphone is, from 0 to 1.
    pub fn show_level(&mut self, easel: &Easel, level: f32, glides: bool) -> Result<()> {
        let glides = glides && !self.stand.is_calm;
        self.wave.as_mut().map_or(Ok(()), |(_, _, wave)| wave.show(easel, level, glides))
    }

    /// Only what has changed is drawn again.
    pub(super) fn draw(&mut self, easel: &Easel) -> Result<()> {
        let (accent, hovered, focused) = (self.stand.accent, self.hands.hovered, self.hands.focused);
        let touched = |item: &Item| match item {
            Item::Knob(knob) => {
                Touched { is_hovered: hovered == Some(knob.button), is_focused: focused == Some(knob.button) }
            }
            _ => Touched::default(),
        };
        let sizes: Vec<Size> = self.layout.groups.iter().map(|group| self.area(group.place).size()).collect();
        for ((piece, group), size) in self.pieces.iter_mut().zip(&self.layout.groups).zip(sizes) {
            let now: Vec<Touched> = group.items.iter().map(|(item, _)| touched(item)).collect();
            if piece.drawn.as_ref().is_some_and(|(known, before)| known == group && *before == now) {
                continue;
            }
            let [left, top, ..] = group.place;
            piece.glass.draw(easel, size, HEIGHT / 2.0, |pen| {
                group.items.iter().zip(&now).try_for_each(|((item, place), touched)| {
                    let [x, y, width, height] = *place;
                    face::draw(pen, item, [x - left, y - top, width, height], *touched, accent)
                })
            })?;
            piece.drawn = Some((group.clone(), now));
        }
        Ok(())
    }

    /// Takes the name of the button away, because a menu opens in the same place.
    pub fn hush(&self) -> Result<()> {
        self.tip.show(false)
    }

    /// The name of the button in use, and its key, on the side that is away from the recorded area.
    pub(super) fn explain(&mut self, easel: &Easel) -> Result<()> {
        let button = self.hands.hovered.or(self.hands.focused).and_then(|button| self.layout.find(button));
        let Some((knob, place)) = button.filter(|_| !self.hands.is_dragging()) else { return self.tip.show(false) };
        let (name, key) = face::hint(knob.button, knob.is_on, &self.hot_key);
        let (room, height) = (self.pixels(ROOM), self.pixels(HEIGHT));
        let inner = self.area(place).moved(room, room);
        let inset = (height - inner.height()) / 2;
        let button = Area { top: inner.top - inset, bottom: inner.bottom + inset, ..inner };
        // No further to the sides than the bar itself. Without room above it the name goes below.
        let bar = Area::new(Point::new(room, room), self.place.size());
        let top = if self.far_side() == Side::Above { 0 } else { button.top };
        let visible = Area { top, bottom: bar.bottom + room, ..bar };
        show_tip(&mut self.tip, easel, (name, &key), button, visible, self.stand.scale)
    }

    // MARK: Where it is

    /// Comes in where it was put.
    pub fn appear(&self, easel: &Easel) -> Result<()> {
        self.look.show();
        self.touch.show();
        self.raise();
        if self.stand.is_calm {
            return Ok(());
        }
        self.pieces.iter().try_for_each(|piece| piece.glass.rise(easel))
    }

    /// In front of everything. Something that lies over it could keep people from ending the recording.
    pub fn raise(&self) {
        raise(self.look.window);
        raise(self.touch.window);
    }

    /// Whether something else lies over the button that ends the recording.
    pub fn is_covered(&self) -> bool {
        let Some(place) = self.place_of(Button::Stop) else { return false };
        let middle = POINT { x: (place.left + place.right) / 2, y: (place.top + place.bottom) / 2 };
        // SAFETY: Only asks.
        let front = unsafe { WindowFromPoint(middle) };
        front != self.touch.window && front != self.look.window
    }

    /// Moves it. Before it gets into the recorded area it is hidden from all pictures, and only after it has left the
    /// area it can be seen again.
    pub fn put(&mut self, place: Area) {
        self.place = place;
        let is_hidden = self.is_hidden();
        if is_hidden {
            self.set_secret(true);
        }
        self.touch.move_to(place);
        self.look.move_to(place.grown(self.pixels(ROOM)));
        if !is_hidden {
            self.set_secret(false);
        }
    }

    fn is_hidden(&self) -> bool {
        let Stand { excludes_own_windows, scale, recorded, .. } = self.stand;
        let is_moving = self.hands.is_dragging() || self.is_pulled;
        placing::is_hidden(excludes_own_windows, self.place, scale, recorded, is_moving)
    }

    fn set_secret(&mut self, is_secret: bool) {
        if self.is_secret != is_secret {
            self.is_secret = is_secret;
            self.look.set_secret(is_secret);
            self.touch.set_secret(is_secret);
        }
    }

    /// The user has changed their mind about windows of this app in pictures.
    pub fn exclude(&mut self, excludes_own_windows: bool) {
        self.stand.excludes_own_windows = excludes_own_windows;
        self.set_secret(self.is_hidden());
    }

    pub(super) fn stand_on(&mut self, easel: &Easel, stand: Stand) -> Result<()> {
        let is_other = stand.scale != self.stand.scale;
        self.stand = stand;
        if is_other {
            // Everything on it has another size there.
            self.pieces.clear();
            self.arrange(easel)?;
        }
        Ok(())
    }

    /// Goes next to another bar, and wherever that one goes.
    pub fn follow(&mut self, easel: &Easel, other: &Self) -> Result<()> {
        self.is_pulled = other.hands.is_dragging();
        self.stand_on(easel, other.stand)?;
        let Stand { work, scale, .. } = self.stand;
        let origin = placing::next_to(other.place, self.size(), other.far_side(), work, scale);
        self.put(Area::new(origin, self.size()));
        Ok(())
    }
}
