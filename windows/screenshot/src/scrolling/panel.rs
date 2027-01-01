//! What can be seen while a long image is made: a frame around the area, and next to it a panel with the image so far
//! and the ways out.

use std::fmt;

use screenshot_output::Thumbnail;
use windows::UI::Composition::{
    CompositionBitmapInterpolationMode, CompositionRoundedRectangleGeometry, CompositionStretch, ContainerVisual,
    SpriteVisual,
};
use windows::Win32::Foundation::HWND;
use windows::core::{Result, h};
use windows_numerics::{Vector2, Vector3};
use windows_time::TimeSpan;

use super::layout::{self, Layout, Place};
use super::roll::Start;
use super::state::{State, Words, grouped};
use super::turning::Ending;
use crate::canvas::{Easel, Font, Paint, Pen, Weight, vector, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::monitors::Monitor;
use crate::overlay::Glass;
use crate::overlay::placement::pixels;
use crate::texts::{self, Text};
use crate::thumbnail::pill::{self, Label, Tone};

const WORDS: Font = Font::Words(12.5, Weight::Regular);
const NUMBERS: Font = Font::Words(11.5, Weight::Regular);
const TIP: Font = Font::Words(11.0, Weight::Regular);
const SYMBOL: Font = Font::Symbols(12.0);
/// For what has to be done something about.
const WARNING: Paint = [1.0, 0.82, 0.36, 1.0];

/// How dark it gets around the area, and how thick the line around it is.
const DARKNESS: f32 = 0.3;
const LINE: f32 = 2.0;
const CORNER: f32 = 6.0;

const PLAY: &str = "\u{E768}";
const PAUSE: &str = "\u{E769}";
const DOWN: &str = "\u{E74B}";
const RIGHT: &str = "\u{E72A}";
const CHECK: &str = "\u{E73E}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Play,
    Direction,
    Done,
    Cancel,
}

/// How the panel was drawn last.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    words: &'static str,
    is_warning: bool,
    length: Option<u32>,
    is_sideways: bool,
    is_playing: bool,
    is_finishing: bool,
    hovered: Option<Button>,
    layout: Layout,
}

pub struct Panel {
    frame: ContainerVisual,
    glass: Glass,
    small: SpriteVisual,
    corners: CompositionRoundedRectangleGeometry,
    /// Says what the button under the pointer does.
    tip: Glass,
    preview: Option<(f32, f32)>,
    look: Option<Look>,
    hovered: Option<Button>,
    /// Of the panel, on the desktop.
    place: Area,
    area: Area,
    monitor: Monitor,
    accent: [u8; 3],
    is_calm: bool,
    /// Catches the pointer, exactly where the panel is.
    touch: Floating,
    // Goes last. It lies over the whole monitor, and the pointer goes through it.
    sky: Floating,
}

impl fmt::Debug for Panel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Panel").field("place", &self.place).finish_non_exhaustive()
    }
}

fn text(words: Words) -> Text {
    match words {
        Words::Begin => texts::SCROLL_AUTO_BEGIN,
        Words::Going => texts::SCROLL_GOING,
        Words::Turning => texts::SCROLL_AUTO_GOING,
        Words::Lost => texts::SCROLL_LOST,
        Words::Full | Words::Stopped(Ending::Full) => texts::SCROLL_FULL,
        Words::Finishing => texts::SCROLL_FINISHING,
        Words::Stopped(Ending::End) => texts::SCROLL_STOPPED_END,
        Words::Stopped(Ending::Stuck) => texts::SCROLL_STOPPED_STUCK,
        Words::Stopped(Ending::Denied) => texts::SCROLL_AUTO_DENIED,
        Words::Stopped(Ending::Lost) => texts::SCROLL_STOPPED_LOST,
        Words::Stopped(Ending::Covered) => texts::SCROLL_STOPPED_COVERED,
        Words::Stopped(Ending::Paused) => texts::SCROLL_STOPPED_PAUSED,
    }
}

fn root(floating: &Floating) -> &ContainerVisual {
    &floating.target.as_ref().expect("it lives as long as the window").root
}

fn offset(at: Point) -> Vector3 {
    Vector3 { x: at.x as f32, y: at.y as f32, z: 0.0 }
}

fn extent(size: Size) -> Vector2 {
    vector(size.width.max(0) as f32, size.height.max(0) as f32)
}

/// Darkens everything around an area of the monitor a little, and draws a line around it. Nothing of this lies inside.
fn surround(easel: &Easel, frame: &ContainerVisual, all: Area, area: Area, line: i32, accent: [u8; 3]) -> Result<()> {
    let outer = area.grown(line);
    let around = |hole: Area, all: Area| {
        [
            Area { bottom: hole.top, ..all },
            Area { top: hole.bottom, ..all },
            Area { top: hole.top, bottom: hole.bottom, right: hole.left, ..all },
            Area { top: hole.top, bottom: hole.bottom, left: hole.right, ..all },
        ]
    };
    let (dark, bright) = (easel.color([0; 3], DARKNESS)?, easel.color(accent, 1.0)?);
    for (parts, brush) in [(around(outer, all), &dark), (around(area, outer), &bright)] {
        for part in parts {
            let sprite = easel.sprite(frame)?;
            sprite.SetBrush(brush)?;
            sprite.SetOffset(offset(part.origin()))?;
            sprite.SetSize(extent(part.size()))?;
        }
    }
    Ok(())
}

impl Panel {
    pub fn new(easel: &Easel, start: Start) -> Result<Self> {
        let Start { monitor, area, accent, is_secret, is_calm, .. } = start;
        let scale = monitor.scale;
        let sky = Floating::new(easel, "", monitor.place, Touch::None, is_secret)?;
        let frame = easel.container()?;
        root(&sky).Children()?.InsertAtTop(&frame)?;
        let inside = area.moved(-monitor.place.left, -monitor.place.top);
        surround(easel, &frame, monitor.bounds(), inside, pixels(LINE, scale).max(1), accent)?;
        let glass = Glass::new(easel, root(&sky), scale)?;
        let small = easel.sprite(root(&sky))?;
        let corners = easel.compositor.CreateRoundedRectangleGeometry()?;
        corners.SetCornerRadius(vector(CORNER * scale, CORNER * scale))?;
        small.SetClip(&easel.compositor.CreateGeometricClipWithGeometry(&corners)?)?;
        let tip = Glass::new(easel, root(&sky), scale)?;
        // Made later, so it lies above everything that can be seen.
        let touch = Floating::new(easel, texts::SELECTION_SCROLL.get(), area, Touch::Takes, is_secret)?;
        let (preview, look, hovered, place) = (None, None, None, Area::default());
        Ok(Self {
            frame,
            glass,
            small,
            corners,
            tip,
            preview,
            look,
            hovered,
            place,
            area,
            monitor,
            accent,
            is_calm,
            touch,
            sky,
        })
    }

    /// Gets all messages about the panel.
    pub fn window(&self) -> HWND {
        self.touch.window
    }

    pub fn owns(&self, window: HWND) -> bool {
        window == self.touch.window || window == self.sky.window
    }

    pub fn monitor(&self) -> &Monitor {
        &self.monitor
    }

    fn work(&self) -> Area {
        self.monitor.work.moved(self.monitor.place.left, self.monitor.place.top)
    }

    /// Where a point of the desktop is on the monitor.
    fn on_monitor(&self, at: Point) -> Point {
        at.moved(-self.monitor.place.left, -self.monitor.place.top)
    }

    /// Comes in with the first words.
    pub fn appear(&mut self, easel: &Easel, state: &State) -> Result<()> {
        self.show(easel, state)?;
        self.glass.show(true)?;
        self.sky.show();
        self.touch.show();
        if !self.is_calm {
            self.glass.rise(easel)?;
            let fade = easel.compositor.CreateScalarKeyFrameAnimation()?;
            fade.InsertKeyFrame(0.0, 0.0)?;
            fade.InsertKeyFrame(1.0, 1.0)?;
            fade.SetDuration(TimeSpan::from_millis(150))?;
            self.frame.StartAnimation(h!("Opacity"), &fade)?;
        }
        Ok(())
    }

    /// The area is of no interest any more.
    pub fn take_frame_away(&self) -> Result<()> {
        self.frame.SetIsVisible(false)
    }

    /// Says how it is going.
    pub fn show(&mut self, easel: &Easel, state: &State) -> Result<()> {
        let (words, is_warning) = state.words();
        let words = text(words).get();
        let height = easel.letters.lay_out_within(words, WORDS, layout::ROOM)?.2;
        let layout = Layout::new(height.ceil(), self.preview);
        let look = Look {
            words,
            is_warning,
            length: state.length().filter(|_| self.preview.is_some()),
            is_sideways: state.is_sideways,
            is_playing: state.is_playing,
            is_finishing: state.is_finishing,
            hovered: self.hovered,
            layout,
        };
        if self.look == Some(look) {
            return Ok(());
        }
        let size = Size { width: self.pixels(layout::WIDTH), height: self.pixels(layout.height) };
        let place = if self.look.is_none() {
            Area::new(layout::beside(size, self.area, self.work(), self.monitor.scale), size)
        } else {
            layout::resized(self.place, size, self.work(), self.monitor.scale)
        };
        self.look = Some(look);
        self.put(place)?;
        let accent = self.accent;
        self.glass.draw(easel, size, layout::RADIUS, |pen| draw(easel, pen, &look, accent))?;
        self.explain(easel)
    }

    /// All of the image in small, so that the end is in sight. None when it begins anew.
    pub fn show_image(&mut self, easel: &Easel, image: Option<&Thumbnail>) -> Result<()> {
        let Some(image) = image else {
            self.preview = None;
            return self.small.SetIsVisible(false);
        };
        let size = Size { width: image.width as i32, height: image.height as i32 };
        let brush = easel.brush(&easel.upload(&image.pixels, size)?)?;
        brush.SetStretch(CompositionStretch::Fill)?;
        brush.SetBitmapInterpolationMode(CompositionBitmapInterpolationMode::Linear)?;
        self.small.SetBrush(&brush)?;
        self.small.SetIsVisible(true)?;
        self.preview = Some(layout::preview(image.width, image.height, self.monitor.scale));
        Ok(())
    }

    fn pixels(&self, points: f32) -> i32 {
        pixels(points, self.monitor.scale)
    }

    /// Moves everything that belongs to the panel. `place` is on the desktop.
    fn put(&mut self, place: Area) -> Result<()> {
        self.place = place;
        self.touch.move_to(place);
        let corner = self.on_monitor(place.origin());
        self.glass.move_to(corner)?;
        if let Some([left, top, width, height]) = self.look.and_then(|look| look.layout.preview) {
            let size = Size { width: self.pixels(width), height: self.pixels(height) };
            self.small.SetOffset(offset(corner.moved(self.pixels(left), self.pixels(top))))?;
            self.small.SetSize(extent(size))?;
            self.corners.SetSize(extent(size))?;
        }
        Ok(())
    }

    pub fn place(&self) -> Area {
        self.place
    }

    /// The user drags it, but not off the monitor.
    pub fn move_to(&mut self, easel: &Easel, origin: Point) -> Result<()> {
        let place = Area::new(origin, self.place.size()).kept_within(self.work());
        if place != self.place {
            self.put(place)?;
            self.explain(easel)?;
        }
        Ok(())
    }

    /// Where a button is on the desktop.
    pub fn place_of(&self, button: Button) -> Area {
        let Some(Look { layout, .. }) = self.look else { return Area::default() };
        let [left, top, width, height] = match button {
            Button::Play => layout.play,
            Button::Direction => layout.direction,
            Button::Done => layout.done,
            Button::Cancel => layout.cancel,
        };
        let origin = self.place.origin().moved(self.pixels(left), self.pixels(top));
        Area::new(origin, Size { width: self.pixels(width), height: self.pixels(height) })
    }

    /// `at` counts from the corner of the panel.
    pub fn button_at(&self, at: Point) -> Option<Button> {
        let at = at.moved(self.place.left, self.place.top);
        let is_finishing = self.look.is_some_and(|look| look.is_finishing);
        [Button::Play, Button::Direction, Button::Done, Button::Cancel]
            .into_iter()
            .filter(|&button| !is_finishing || button == Button::Cancel)
            .find(|&button| self.place_of(button).contains(at))
    }

    /// Lights up the button under the pointer.
    pub fn hover(&mut self, easel: &Easel, state: &State, button: Option<Button>) -> Result<()> {
        if self.hovered == button {
            return Ok(());
        }
        self.hovered = button;
        self.show(easel, state)
    }

    /// The name of a button that has none on it, above the panel, or below the button when there is no room.
    fn explain(&mut self, easel: &Easel) -> Result<()> {
        const HEIGHT: f32 = 24.0;
        let name = match (self.hovered, self.look) {
            (Some(Button::Play), Some(look)) if look.is_playing => texts::SCROLL_AUTO_PAUSE,
            (Some(Button::Play), Some(_)) => texts::SCROLL_AUTO_START,
            (Some(Button::Direction), Some(_)) => texts::SCROLL_TURN,
            _ => return self.tip.show(false),
        };
        let width = easel.letters.lay_out(name.get(), TIP)?.1;
        let size = Size { width: self.pixels(width + 20.0), height: self.pixels(HEIGHT) };
        self.tip.draw(easel, size, HEIGHT / 2.0, |pen| {
            pen.write(name.get(), TIP, 10.0, HEIGHT / 2.0, white(1.0)).map(|_| ())
        })?;
        let button = self.place_of(self.hovered.unwrap_or(Button::Play));
        let (gap, limits) = (self.pixels(6.0), self.work());
        let above = self.place.top - gap - size.height;
        let y = if above >= limits.top { above } else { button.bottom + gap };
        let x = (button.left + (button.width() - size.width) / 2).min(limits.right - size.width).max(limits.left);
        let corner = self.on_monitor(Point::new(x, y));
        self.tip.move_to(corner)?;
        self.tip.show(true)
    }
}

fn draw(easel: &Easel, pen: &Pen<'_>, look: &Look, accent: [u8; 3]) -> Result<()> {
    let layout = &look.layout;
    let is_on = |button: Button| look.hovered == Some(button) && !look.is_finishing;
    let tone = |usual: Tone| if look.is_finishing { Tone::Off } else { usual };

    let [left, top, side, _] = layout.play;
    let (fill, ink) = match (look.is_finishing, is_on(Button::Play)) {
        (true, _) => (0.08, 0.4),
        (false, true) => (0.3, 1.0),
        (false, false) => (0.16, 1.0),
    };
    pen.fill(layout.play, side / 2.0, white(fill))?;
    let symbol = if look.is_playing { PAUSE } else { PLAY };
    pen.write_centered(symbol, SYMBOL, left + side / 2.0, top + side / 2.0, white(ink))?;

    let (symbol, word) =
        if look.is_sideways { (RIGHT, texts::SCROLL_SIDEWAYS) } else { (DOWN, texts::SCROLL_DOWN) };
    let label = Label { symbol: Some(symbol), word: word.get() };
    pill::draw(easel, pen, layout.direction, tone(Tone::Faint), label, is_on(Button::Direction))?;

    let paint = if look.is_warning { WARNING } else { white(0.96) };
    let (left, top) = layout.words;
    pen.write_block(look.words, WORDS, [left, top, layout::ROOM], paint)?;
    if let Some([left, top, width, height]) = layout.preview {
        // Just outside of the picture, which lies on the panel.
        let around: Place = [left - 1.0, top - 1.0, width + 2.0, height + 2.0];
        pen.outline(around, CORNER + 1.0, 1.0, white(0.3))?;
    }
    if let Some(length) = look.length {
        let text = texts::SCROLL_LENGTH.with(&grouped(length));
        pen.write_centered(&text, NUMBERS, layout::WIDTH / 2.0, layout.length, white(0.76))?;
    }
    let done = Label { symbol: Some(CHECK), word: texts::ACTION_DONE.get() };
    pill::draw(easel, pen, layout.done, tone(Tone::Accent(accent)), done, is_on(Button::Done))?;
    let cancel = Label { symbol: None, word: texts::CANCEL.get() };
    pill::draw(easel, pen, layout.cancel, Tone::Faint, cancel, look.hovered == Some(Button::Cancel))
}
