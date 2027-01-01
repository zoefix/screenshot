//! Shows which keys are pressed, at the lower edge of what is recorded. The window is part of the picture, and every
//! click goes through it. It is there all the time, so that only what is on it has to be drawn when a key is pressed.

use std::fmt;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, MSG, SetTimer, WM_TIMER};
use windows::core::{Result, h};

use super::line::{Line, Part};
use super::row::{self, Cell, Kind, Row};
use super::stroke::Stroke;
use crate::canvas::{Easel, Font, Pen, Weight, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::overlay::Glass;
use crate::recording::raise;

/// Around the glass, in points.
const MARGIN: f32 = 24.0;
/// A key is as high as this share of the area, within limits.
const SHARE: f32 = 0.07;
const SIDES: (f32, f32) = (26.0, 46.0);
/// How round a key is, as a share of its side.
const ROUNDNESS: f32 = 0.23;

const TIMER: usize = 1;
/// After the last key, in milliseconds.
const REST: u32 = 1400;
/// Keys that usually have another one follow are shown only when somebody holds them down for a while.
const HOLD: u32 = 350;
const FADE: u32 = 200;

/// What happens when the time has come.
enum Next {
    Leave,
    Show(Vec<String>),
    Forget,
}

pub struct Panel {
    glass: Glass,
    line: Line,
    next: Option<Next>,
    is_visible: bool,
    /// Of a key, in points.
    side: f32,
    scale: f32,
    /// Of the window, in pixels.
    size: Size,
    is_calm: bool,
    // Goes last.
    floating: Floating,
}

/// Says nothing about what is on it.
impl fmt::Debug for Panel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Panel").field("size", &self.size).finish_non_exhaustive()
    }
}

fn words(size: f32) -> Font {
    Font::Words(size, Weight::Strong)
}

fn draw(pen: &Pen<'_>, cell: &Cell, side: f32) -> Result<()> {
    let (top, middle) = (row::top(), row::top() + side / 2.0);
    if cell.kind == Kind::Key {
        let (place, radius) = ([cell.left, top, cell.width, side], (side * ROUNDNESS).round());
        pen.fill(place, radius, white(0.16))?;
        // A thin light around it, as on a real key.
        pen.outline(place, radius, 1.0, white(0.2))?;
    }
    let ink = white(if cell.kind == Kind::Count { 0.85 } else { 1.0 });
    pen.write_centered(&cell.text, words(cell.size), cell.left + cell.width / 2.0, middle, ink)
}

impl Panel {
    /// `stage` is where it may be, on the desktop.
    pub fn new(easel: &Easel, stage: Area, scale: f32, is_calm: bool) -> Result<Self> {
        let side = (stage.height() as f32 / scale * SHARE).clamp(SIDES.0, SIDES.1).round();
        let height = ((row::height(side) + 2.0 * MARGIN) * scale).round() as i32;
        let place = Area { top: stage.bottom - height.min(stage.height()), ..stage };
        let floating = Floating::new(easel, "", place, Touch::None, false)?;
        let glass = Glass::new(easel, &floating.target.as_ref().expect("a new window has one").root, scale)?;
        floating.show();
        let (line, next, is_visible, size) = (Line::default(), None, false, place.size());
        Ok(Self { glass, line, next, is_visible, side, scale, size, is_calm, floating })
    }

    pub fn owns(&self, window: HWND) -> bool {
        window == self.floating.window
    }

    /// A key that somebody has pressed.
    pub fn show(&mut self, easel: &Easel, stroke: Stroke) -> Result<()> {
        self.line.add(stroke);
        self.draw(easel, &self.row(easel, self.line.parts()))?;
        self.wait(REST, Next::Leave);
        Ok(())
    }

    /// Only these keys are held down. As long as there is something to read, it is not disturbed by what may come next.
    pub fn hold(&mut self, easel: &Easel, caps: Vec<String>) -> Result<()> {
        if !self.line.is_empty() {
            return Ok(());
        }
        if !caps.is_empty() {
            self.wait(HOLD, Next::Show(caps));
        } else if self.is_visible {
            return self.leave(easel);
        } else {
            self.next = None;
        }
        Ok(())
    }

    fn wait(&mut self, time: u32, next: Next) {
        self.next = Some(next);
        // SAFETY: A timer of this window, which takes the place of the one before.
        unsafe { SetTimer(Some(self.floating.window), TIMER, time, None) };
    }

    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<()> {
        if message.message != WM_TIMER {
            return Ok(());
        }
        // SAFETY: A timer of this window.
        let _ = unsafe { KillTimer(Some(self.floating.window), TIMER) };
        match self.next.take() {
            Some(Next::Leave) => self.leave(easel),
            Some(Next::Show(caps)) => self.draw(easel, &self.row(easel, &[Part::Keys { caps, count: 1 }])),
            Some(Next::Forget) => self.clear(),
            None => Ok(()),
        }
    }

    fn row(&self, easel: &Easel, parts: &[Part]) -> Row {
        let most = self.size.width as f32 / self.scale - 2.0 * MARGIN;
        Row::new(parts, self.side, most, |text, size| {
            easel.letters.lay_out(text, words(size)).map_or(0.0, |(_, width, _)| width)
        })
    }

    fn draw(&mut self, easel: &Easel, row: &Row) -> Result<()> {
        let side = self.side;
        let pixels = |points: f32| (points * self.scale).round() as i32;
        let size = Size { width: pixels(row.width), height: pixels(row::height(side)) };
        let radius = (side * ROUNDNESS).round() + row::top();
        self.glass.visual.StopAnimation(h!("Opacity"))?;
        self.glass.visual.SetOpacity(1.0)?;
        self.glass.draw(easel, size, radius, |pen| row.cells.iter().try_for_each(|cell| draw(pen, cell, side)))?;
        let (x, y) = ((self.size.width - size.width) / 2, (self.size.height - size.height) / 2);
        self.glass.move_to(Point::new(x, y))?;
        // Other windows may have come to lie above it.
        raise(self.floating.window);
        self.is_visible = true;
        self.glass.show(true)
    }

    fn leave(&mut self, easel: &Easel) -> Result<()> {
        self.line.clear();
        if self.is_calm {
            return self.clear();
        }
        self.glass.visual.StartAnimation(h!("Opacity"), &easel.glide(1.0, 0.0, FADE.into())?)?;
        // Nothing stays of it, not even where nobody can see it.
        self.wait(FADE, Next::Forget);
        Ok(())
    }

    /// Nothing of it is to be seen any more, and nothing is kept.
    pub fn clear(&mut self) -> Result<()> {
        self.line.clear();
        self.next = None;
        self.is_visible = false;
        self.glass.clear()
    }
}
