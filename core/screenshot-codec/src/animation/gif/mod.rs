//! GIF: at most 255 colors for a frame, chosen in a perceptual color space.

mod frame;
mod lzw;

use screenshot_image::{Image, Pixel};

use self::frame::{Frame, TRAILER, header, set_delay};
use super::area::{Area, Bounds, copy, crop, difference, room};
use super::clock::Clock;
use super::colors::{Limits, Needs, Palette, Survey, View, draw, is_visible};
use super::queue::{Queue, Raw};
use super::{Encoder, Write, hand_over};
use crate::EncodeError;

/// Time is counted in hundredths of a second, and browsers show a frame of less than two for ten.
const UNIT: u64 = 10;
const LEAST: u64 = 2;
const LONGEST: u64 = 65_535;

/// Frames that wait to be compressed have at most as many pixels as this many pictures.
const WAITING: usize = 2;

pub(super) struct GifEncoder {
    width: usize,
    height: usize,
    limits: Limits,
    clock: Clock,
    /// The last picture.
    before: Vec<Pixel>,
    /// What is on the screen after the last frame. Every pixel is either opaque or zero.
    shown: Vec<Pixel>,
    /// The palette at the beginning of the file, and after it the last one that was made for frames it does not suit.
    palettes: Vec<Palette>,
    queue: Queue<Frame>,
}

impl GifEncoder {
    pub(super) fn new(width: usize, height: usize, quality: f64) -> Result<Self, EncodeError> {
        let size = width * height;
        Ok(Self {
            width,
            height,
            limits: Limits::new(quality),
            clock: Clock::new(UNIT, LEAST),
            before: room(size, [0; 4])?,
            shown: room(size, [0; 4])?,
            palettes: Vec::new(),
            queue: Queue::new(size * WAITING),
        })
    }

    /// Draws an area of a picture. Returns nothing when nobody would see a difference.
    fn draw(&mut self, picture: &Image<'_>, area: Area, write: &mut Write<'_>) -> Result<Option<Frame>, EncodeError> {
        let is_first = self.palettes.is_empty();
        let view = View { picture: *picture, before: &self.before, area, limits: self.limits };
        let survey = Survey::new(&view, &self.shown);
        // The first frame always has the size of the picture.
        let needed = if is_first { Some(area) } else { survey.bounds.area() };
        let Some(area) = needed else { return Ok(None) };
        let view = View { area, ..view };
        let index = choose(&mut self.palettes, Needs::new(&survey, &self.limits), &self.limits);
        let palette = &self.palettes[index];
        if is_first {
            hand_over(&header(self.width, self.height, palette), write)?;
        }
        let drawing = draw(&view, palette, &survey.histogram, &mut self.shown)?;
        let drawn = if is_first { Some(area) } else { drawing.found.bounds.area() };
        Ok(drawn.map(|drawn| Frame::new(drawing, area, drawn, palette, index > 0)))
    }

    /// Clears an area with a frame of its own, which begins at `start`.
    fn erase(&mut self, area: Area, start: u64, write: &mut Write<'_>) -> Result<(), EncodeError> {
        let Some(palette) = self.palettes.first() else { return Ok(()) };
        let eraser = Frame::eraser(area, palette);
        for row in self.shown.chunks_exact_mut(self.width).skip(area.y).take(area.height) {
            row[area.x..area.right()].fill([0; 4]);
        }
        self.push(eraser, start, write)
    }

    fn push(&mut self, frame: Frame, start: u64, write: &mut Write<'_>) -> Result<(), EncodeError> {
        if let Some(duration) = self.clock.begin(start) {
            self.queue.set_duration(duration);
        }
        if self.queue.push(frame) { self.flush(write) } else { Ok(()) }
    }

    fn flush(&mut self, write: &mut Write<'_>) -> Result<(), EncodeError> {
        let Some(palette) = self.palettes.first() else { return Ok(()) };
        self.queue.flush(|mut frame, mut duration| {
            loop {
                // What does not fit into a frame is left for others that change nothing.
                let delay = if duration > LONGEST { LONGEST.min(duration - LEAST) } else { duration };
                duration -= delay;
                set_delay(&mut frame, delay as u16);
                hand_over(&frame, write)?;
                if duration == 0 {
                    return Ok(());
                }
                frame = Frame::still(palette).compress()?;
            }
        })
    }
}

impl Encoder for GifEncoder {
    fn add(&mut self, picture: &Image<'_>, milliseconds: u32, write: &mut Write<'_>) -> Result<(), EncodeError> {
        self.clock.add(milliseconds);
        let whole = Area::whole(self.width, self.height);
        let area = if self.palettes.is_empty() { Some(whole) } else { difference(picture, &self.before) };
        let Some(area) = area else {
            self.clock.hold();
            return Ok(());
        };
        let Some(mut start) = self.clock.start() else { return Ok(()) };
        let gone = vanished(picture, area, &self.shown)?;
        if let Some(area) = gone {
            // That takes two frames. Without time for both, the next picture has to do.
            if self.clock.time_from(start) < 2 * LEAST {
                return Ok(());
            }
            self.erase(area, start, write)?;
            start += LEAST;
        }
        let mut frame = self.draw(picture, area, write)?;
        copy(picture, area, &mut self.before);
        if frame.is_none() && gone.is_some() {
            // The area is not cleared before another frame comes.
            frame = self.palettes.first().map(Frame::still);
        }
        let Some(frame) = frame else {
            self.clock.hold();
            return Ok(());
        };
        // Two changes far apart become two frames, if there is time for both. The first one cannot do without any,
        // because browsers would show it for a tenth of a second.
        let is_long = start > 0 && self.clock.time_from(start) >= 2 * LEAST;
        let parts = if is_long { frame.divided() } else { Err(frame) };
        match parts {
            Ok([one, other]) => {
                self.push(one, start, write)?;
                self.push(other, start + LEAST, write)
            }
            Err(frame) => self.push(frame, start, write),
        }
    }

    fn finish(&mut self, write: &mut Write<'_>) -> Result<(), EncodeError> {
        let duration = self.clock.rest().ok_or(EncodeError::InvalidArgument)?;
        self.queue.set_duration(duration);
        self.flush(write)?;
        hand_over(&TRAILER, write)
    }
}

/// Returns the number of a palette with everything that is needed. If there is none, a new one takes the place of the
/// last one, but never of the first.
fn choose(palettes: &mut Vec<Palette>, needs: Needs, limits: &Limits) -> usize {
    if let Some(index) = palettes.iter().position(|palette| needs.are_met_by(palette, limits)) {
        return index;
    }
    let palette = needs.palette(limits, palettes.last());
    palettes.truncate(1);
    palettes.push(palette);
    palettes.len() - 1
}

/// The smallest area around everything that is on the screen, but not in the picture any more.
fn vanished(picture: &Image<'_>, area: Area, shown: &[Pixel]) -> Result<Option<Area>, EncodeError> {
    let part = crop(picture, area)?;
    if part.is_opaque() {
        return Ok(None);
    }
    let mut bounds = Bounds::NOTHING;
    for y in 0..area.height {
        let shown = &shown[(area.y + y) * picture.width() + area.x..][..area.width];
        let has_gone = |(pixel, shown): (&Pixel, &Pixel)| shown[3] != 0 && !is_visible(*pixel);
        let first = part.row(y).iter().zip(shown).position(has_gone);
        let last = part.row(y).iter().zip(shown).rposition(has_gone);
        if let (Some(first), Some(last)) = (first, last) {
            bounds.add(area.y + y, area.x + first..area.x + last + 1);
        }
    }
    Ok(bounds.area())
}
