//! A few words at the bottom of the screen that go away by themselves, and the seconds before a delayed capture.

use windows::core::Result;

use crate::canvas::{Easel, Font, Weight, white};
use crate::floating::{Floating, Touch};
use crate::geometry::{Area, Point, Size};
use crate::monitors::Monitor;
use crate::overlay::Glass;
use crate::overlay::placement::pixels;
use crate::texts;

const WORDS: Font = Font::Words(13.0, Weight::Regular);
const NUMBER: Font = Font::Words(46.0, Weight::Strong);
const WIDEST: f32 = 440.0;
/// Room for the shadow.
const ROOM: f32 = 24.0;
const DISC: f32 = 112.0;

#[derive(Debug)]
pub struct Notice {
    glass: Glass,
    // Goes last.
    floating: Floating,
    scale: f32,
}

impl Notice {
    /// Says something. Long texts take several lines.
    pub fn words(easel: &Easel, monitor: &Monitor, text: &str, is_secret: bool, is_calm: bool) -> Result<Self> {
        let (_, width, height) = easel.letters.lay_out_within(text, WORDS, WIDEST)?;
        let (wide, high) = (width + 32.0, height + 20.0);
        let radius = (high / 2.0).min(19.0);
        let notice = Self::new(easel, monitor, text, is_secret, (wide, high), |visible, size, scale| {
            Point::new(
                visible.left + (visible.width() - size.width) / 2,
                visible.bottom - pixels(64.0, scale) - size.height,
            )
        })?;
        notice.finish(easel, (wide, high), radius, is_calm, |pen| {
            pen.write_block(text, WORDS, [16.0, 10.0, width + 1.0], white(1.0))
        })
    }

    /// The seconds that are left, in the middle of the screen.
    pub fn seconds(easel: &Easel, monitor: &Monitor, seconds: u32, is_secret: bool) -> Result<Self> {
        let title = texts::COUNTDOWN.get();
        let notice = Self::new(easel, monitor, title, is_secret, (DISC, DISC), |visible, size, _| {
            let (x, y) = ((visible.width() - size.width) / 2, (visible.height() - size.height) / 2);
            visible.origin().moved(x, y)
        })?;
        notice.finish(easel, (DISC, DISC), DISC / 2.0, true, |pen| number(pen, seconds))
    }

    pub fn count(&mut self, easel: &Easel, seconds: u32) -> Result<()> {
        let side = pixels(DISC, self.scale);
        self.glass.draw(easel, Size { width: side, height: side }, DISC / 2.0, |pen| number(pen, seconds))
    }

    fn new(
        easel: &Easel,
        monitor: &Monitor,
        title: &str,
        is_secret: bool,
        (width, height): (f32, f32),
        place: impl FnOnce(Area, Size, f32) -> Point,
    ) -> Result<Self> {
        let scale = monitor.scale;
        let size = Size { width: pixels(width, scale), height: pixels(height, scale) };
        let visible = monitor.work.moved(monitor.place.left, monitor.place.top);
        let place = Area::new(place(visible, size, scale), size).grown(pixels(ROOM, scale));
        let floating = Floating::new(easel, title, place, Touch::None, is_secret)?;
        let target = floating.target.as_ref().expect("a new window has one");
        let mut glass = Glass::new(easel, &target.root, scale)?;
        glass.move_to(Point::new(pixels(ROOM, scale), pixels(ROOM, scale)))?;
        Ok(Self { glass, floating, scale })
    }

    fn finish(
        mut self,
        easel: &Easel,
        (width, height): (f32, f32),
        radius: f32,
        is_calm: bool,
        paint: impl FnOnce(&crate::canvas::Pen<'_>) -> Result<()>,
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

fn number(pen: &crate::canvas::Pen<'_>, seconds: u32) -> Result<()> {
    pen.write_centered(&seconds.to_string(), NUMBER, DISC / 2.0, DISC / 2.0 - 2.0, white(1.0))
}

/// How long somebody needs to read a text, in milliseconds.
pub fn reading_time(text: &str) -> u32 {
    (1400 + text.chars().count() as u32 * 55).clamp(1800, 9000)
}
