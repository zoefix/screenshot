//! Everything of a translation that can be seen: one or two pictures, what is written above them, and a few words next to
//! a block. All of it is in a window that lies over the whole desktop and lets everything through. Others, in which there
//! is nothing to see, catch the pointer exactly where the pictures are.

mod places;
mod slide;

use std::fmt;

use screenshot_output::Edge;
use screenshot_reading::Area as Part;
use screenshot_translation::PageBlock;
use windows::UI::Composition::ContainerVisual;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::Ime::{HIMC, ImmAssociateContext};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW,
};
use windows::core::{HSTRING, Result, h};

use self::slide::Slide;
use super::content::{Content, Words};
use super::places::Ground;
use crate::canvas::{Easel, Font, Weight, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::overlay::Glass;
use crate::overlay::placement::{self, pixels};
use crate::texts;

/// What is written next to a block, in points: the widest and the highest that it gets, and the room around it.
const NOTE: Font = Font::Words(13.0, Weight::Regular);
const WIDEST: f32 = 360.0;
const HIGHEST: f32 = 250.0;
const AROUND: (f32, f32) = (12.0, 7.0);
/// How long everything takes to vanish, in milliseconds.
const LEAVING: u32 = 140;

/// How everything has to look and to behave.
#[derive(Debug, Clone, Copy)]
pub struct Manner {
    pub accent: [u8; 3],
    /// The corners and the shadow of a picture that lies on the screen by itself.
    pub edge: Edge,
    pub is_secret: bool,
    pub is_calm: bool,
}

pub struct Stage {
    translation: Slide,
    /// Next to it, as long as both are in sight.
    original: Option<(Slide, Floating)>,
    titles: Vec<Glass>,
    /// What does not fit into its place.
    note: Glass,
    pictures: ContainerVisual,
    /// Titles and the bar, and above them what explains something.
    glass: ContainerVisual,
    notes: ContainerVisual,
    manner: Manner,
    ground: Ground,
    /// The picture lies on a whole monitor, without corners and without a shadow.
    covers_all: bool,
    /// Gets the messages about the translation, and its menus belong to it.
    touch: Floating,
    /// Of all monitors together. Everything in there counts from its corner.
    bounds: Area,
    // Goes last.
    sky: Floating,
}

impl fmt::Debug for Stage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Stage").field("translation", &self.translation).finish_non_exhaustive()
    }
}

fn root(floating: &Floating) -> &ContainerVisual {
    &floating.target.as_ref().expect("it lives as long as the window").root
}

/// A window that catches the pointer. Letters are commands there, and an input method would keep them to write Chinese or
/// Japanese.
fn catcher(easel: &Easel, title: &str, place: Area, is_secret: bool) -> Result<Floating> {
    let touch = Floating::new(easel, title, place, Touch::Takes, is_secret)?;
    // SAFETY: The window belongs to this thread.
    unsafe { ImmAssociateContext(touch.window, HIMC::default()) };
    Ok(touch)
}

impl Stage {
    /// The picture at its place on the desktop. Nobody can see it yet. `bounds` are those of all monitors together.
    pub fn new(
        easel: &Easel,
        content: &Content,
        place: Area,
        (ground, bounds): (Ground, Area),
        covers_all: bool,
        manner: Manner,
    ) -> Result<Self> {
        let sky = Floating::new(easel, "", bounds, Touch::None, manner.is_secret)?;
        let layer = || -> Result<ContainerVisual> {
            let layer = easel.container()?;
            root(&sky).Children()?.InsertAtTop(&layer)?;
            Ok(layer)
        };
        let (pictures, glass, notes) = (layer()?, layer()?, layer()?);
        let note = Glass::new(easel, &notes, ground.scale)?;
        let touch = catcher(easel, texts::TRANSLATE_NAME.get(), place, manner.is_secret)?;
        let translation = Slide::new(easel, &pictures, bounds.origin(), manner.accent, manner.is_calm)?;
        let mut stage = Self {
            translation,
            original: None,
            titles: Vec::new(),
            note,
            pictures,
            glass,
            notes,
            manner,
            ground,
            covers_all,
            touch,
            bounds,
            sky,
        };
        stage.put(easel, content, place)?;
        Ok(stage)
    }

    /// Where other pieces of glass belong, what explains them, and the corner from which everything in there counts.
    pub fn layers(&self) -> (&ContainerVisual, &ContainerVisual, Point) {
        (&self.glass, &self.notes, self.bounds.origin())
    }

    pub fn window(&self) -> HWND {
        self.touch.window
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.slide(window).is_some() || window == self.sky.window
    }

    /// The picture whose window this is.
    fn slide(&self, window: HWND) -> Option<&Slide> {
        if window == self.touch.window {
            return Some(&self.translation);
        }
        self.original.as_ref().filter(|(_, touch)| touch.window == window).map(|(slide, _)| slide)
    }

    fn pixels(&self, points: f32) -> i32 {
        pixels(points, self.ground.scale)
    }

    // MARK: The windows

    /// From the lowest one upwards.
    fn windows(&self) -> impl Iterator<Item = HWND> {
        let other = self.original.as_ref().map(|(_, touch)| touch.window);
        [self.sky.window].into_iter().chain(other).chain([self.touch.window])
    }

    /// `cover` is the window that covers the screen right now, if there is one. Nothing comes in front of that.
    pub fn show(&self, cover: Option<HWND>) {
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        for window in self.windows() {
            // SAFETY: The window belongs to this thread. Each one comes in front of the one before.
            let _ = unsafe { SetWindowPos(window, Some(cover.unwrap_or(HWND_TOPMOST)), 0, 0, 0, 0, flags) };
        }
    }

    /// In front of all others, or only in front of ordinary ones, so that another one can lie above it.
    pub fn raise(&self, is_topmost: bool) {
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
        let place = if is_topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
        for window in self.windows() {
            // SAFETY: As above.
            let _ = unsafe { SetWindowPos(window, Some(place), 0, 0, 0, 0, flags) };
        }
    }

    pub fn has_keyboard(&self) -> bool {
        // SAFETY: Only asks.
        unsafe { GetForegroundWindow() == self.touch.window }
    }

    /// So that the keys work.
    pub fn take_keyboard(&self) {
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { SetForegroundWindow(self.touch.window) };
    }

    /// What programs say that read the screen to people.
    pub fn announce(&self, words: &str) {
        // SAFETY: The window belongs to this thread, and the text lives until the call returns.
        let _ = unsafe { SetWindowTextW(self.touch.window, &HSTRING::from(words)) };
    }

    /// Nobody can press anything any more, and everything fades away. What is left can go as soon as its `timer` rings.
    pub fn leave(self, easel: &Easel, timer: usize) -> Result<Floating> {
        let Self { sky, manner, .. } = self;
        let time = if manner.is_calm { 1 } else { LEAVING };
        if !manner.is_calm {
            root(&sky).StartAnimation(h!("Opacity"), &easel.glide(1.0, 0.0, i64::from(LEAVING) - 20)?)?;
        }
        // SAFETY: A timer of this window.
        unsafe { SetTimer(Some(sky.window), timer, time, None) };
        Ok(sky)
    }

    // MARK: What is in the pictures

    pub fn set_reading(&mut self, easel: &Easel, is_reading: bool) -> Result<()> {
        self.translation.set_reading(easel, is_reading)
    }

    /// The places of texts that are going to be translated.
    pub fn glow(&mut self, easel: &Easel, content: &Content, blocks: &[&PageBlock]) -> Result<()> {
        self.translation.glow(easel, content, blocks)
    }

    pub fn end_glow(&mut self, easel: &Easel) -> Result<()> {
        self.translation.end_glow(easel)
    }

    /// Puts words into the picture, or takes them away.
    pub fn change(&mut self, easel: &Easel, content: &Content, changes: &[(u32, Option<&Words>)]) -> Result<()> {
        self.translation.change(easel, content, changes)
    }

    /// The original shows in place of the translation, although there are words.
    pub fn show_original(&self, is_shown: bool) -> Result<()> {
        self.translation.show_original(is_shown)
    }

    /// Outlines what the pointer and the keyboard have reached, in every picture that is shown.
    pub fn mark(&self, easel: &Easel, content: &Content, parts: [Option<Part>; 2]) -> Result<()> {
        let original = self.original.as_ref().map(|(slide, _)| slide);
        let mut slides = [&self.translation].into_iter().chain(original);
        slides.try_for_each(|slide| slide.mark(easel, content, parts, self.ground.scale))
    }

    /// Whether `sweep` will have something to do soon.
    pub fn is_fading(&self) -> bool {
        self.translation.is_fading()
    }

    /// Takes away what has faded by now.
    pub fn sweep(&mut self) -> Result<()> {
        self.translation.sweep()
    }

    /// The pixel of the picture at a point of one of the windows.
    pub fn pixel_at(&self, window: HWND, at: Point, content: &Content) -> Option<(f32, f32)> {
        self.slide(window).map(|slide| slide.pixel_at(at, content))
    }

    /// Where a part of the picture is in the translation, on the desktop.
    pub fn area_of(&self, part: Part, content: &Content) -> Area {
        self.translation.area_of(part, content)
    }

    // MARK: Words next to a block

    /// Shows all of a text that does not fit into its place, next to that. Both areas are on the desktop.
    pub fn explain(&mut self, easel: &Easel, text: &str, block: Area, limits: Area) -> Result<()> {
        let (text, width, height) = fitted(easel, text)?;
        let (across, down) = AROUND;
        let size = Size { width: self.pixels(width + 2.0 * across), height: self.pixels(height + 2.0 * down) };
        self.note
            .draw(easel, size, 13.0, |pen| pen.write_block(&text, NOTE, [across, down, width + 1.0], white(0.96)))?;
        let corner = placement::badge(size, block, limits, self.ground.scale);
        self.note.move_to(corner.moved(-self.bounds.left, -self.bounds.top))?;
        self.note.show(true)
    }

    pub fn hush(&self) -> Result<()> {
        self.note.show(false)
    }
}

/// As much of a text as there is room for, and how large that is in points.
fn fitted(easel: &Easel, text: &str) -> Result<(String, f32, f32)> {
    let measured =
        |text: &str| easel.letters.lay_out_within(text, NOTE, WIDEST).map(|(_, width, height)| (width, height));
    let (width, height) = measured(text)?;
    if height <= HIGHEST {
        return Ok((text.to_owned(), width, height));
    }
    let letters: Vec<char> = text.chars().collect();
    let beginning = |count: usize| letters[..count].iter().chain(&['…']).collect::<String>();
    let (mut fitting, mut more) = (0, letters.len());
    while more - fitting > 1 {
        let middle = fitting.midpoint(more);
        if measured(&beginning(middle))?.1 <= HIGHEST { fitting = middle } else { more = middle }
    }
    let text = beginning(fitting);
    let (width, height) = measured(&text)?;
    Ok((text, width, height))
}
