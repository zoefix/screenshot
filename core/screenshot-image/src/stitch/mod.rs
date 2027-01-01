//! Puts pictures of an area that scrolls together to one long image.
//!
//! The long image is complete at any time: it begins with the first picture and ends with the one that reached
//! furthest, with whatever does not scroll at the top of the one and at the bottom of the other. Each picture that goes
//! further replaces the end, from a line on that is clearly part of the page in both of them. So nothing that covers
//! the page stays in the middle.

mod long_image;
mod marks;
mod matching;
#[cfg(test)]
mod tests;

use std::fmt;
use std::io::{self, ErrorKind};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use crate::image::{Image, InvalidArgument};
use long_image::LongImage;
use marks::{Layout, Mark, Marks};
use matching::{Limits, Movement, Seam};

/// The greatest length of a long image, in pixels.
const MAX_LENGTH: usize = 60_000;

/// The longest side of a picture. No screen has more.
const MAX_SIDE: usize = 16_384;

/// The least two pictures have to have in common, as a part of their length and in points.
const OVERLAP: usize = 8;
const LEAST_OVERLAP: f64 = 16.0;

/// The height of the tiles pictures are compared by, in points.
const TILE: f64 = 24.0;

/// Where in a picture the next one takes over, as a part of its length: far away from headers and footers, even if
/// nobody has noticed them, and late enough for content that takes a moment to load.
const SETTLED: usize = 2;

/// How far something that covers the page may reach beyond its last visible trace, in points.
const FRINGE: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StitchResult {
    /// There was something new at the end.
    Appended,
    /// Nothing moved, or it went back over what is there already.
    Unchanged,
    /// There is no overlap to rely on. The picture was left out, and the next ones may fit again.
    Lost,
    /// The image has reached its greatest length, or the disk is full.
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StitchStep {
    pub result: StitchResult,
    /// Of the long image so far, in pixels along the direction of scrolling.
    pub length: usize,
    /// Where the last picture that fitted begins in it.
    pub position: usize,
}

/// A picture that has its place in the long image. It may lie before the beginning.
#[derive(Clone)]
struct Seen {
    marks: Arc<Marks>,
    position: isize,
}

pub struct Stitcher {
    layout: Layout,
    limits: Limits,
    fringe: usize,
    image: LongImage,
    length: usize,
    /// The marks of the long image, a list for each band.
    marks: Vec<Vec<u32>>,
    /// The picture at the end of the image, and the last one that fitted.
    furthest: Option<Seen>,
    last: Option<Seen>,
    /// The lines of a picture that scroll, as far as that is known.
    moving: Range<usize>,
    /// The lines of the last picture that were seen to scroll, and whether each band does.
    page: Range<usize>,
    scrolls: Vec<bool>,
    /// Pictures may show a page of which only a part is painted.
    expects_halves: bool,
    /// The last picture seems to be one of those, so it does not count.
    is_held_back: bool,
    is_full: bool,
}

impl Stitcher {
    /// `path` names an empty file that belongs to the stitcher from now on. All pictures have the given size.
    pub fn new(path: &Path, width: usize, height: usize, is_horizontal: bool, scale: f64) -> io::Result<Self> {
        let sides = 2..=MAX_SIDE;
        if !sides.contains(&width) || !sides.contains(&height) || !(0.5..=8.0).contains(&scale) {
            return Err(ErrorKind::InvalidInput.into());
        }
        let layout = Layout::new(width, height, is_horizontal, scale);
        let pixels = |points: f64| (points * scale).round() as usize;
        let overlap = (layout.lines / OVERLAP).max(pixels(LEAST_OVERLAP));
        Ok(Self {
            limits: Limits { overlap, tile: pixels(TILE) },
            fringe: pixels(FRINGE),
            image: LongImage::create(path, &layout)?,
            length: 0,
            marks: vec![Vec::new(); layout.bands()],
            furthest: None,
            last: None,
            moving: 1..layout.lines,
            page: 0..0,
            scrolls: vec![false; layout.bands()],
            expects_halves: false,
            is_held_back: false,
            is_full: false,
            layout,
        })
    }

    pub fn add(&mut self, picture: &Image<'_>) -> Result<StitchStep, InvalidArgument> {
        if (picture.width(), picture.height()) != self.size() {
            return Err(InvalidArgument);
        }
        self.is_held_back = false;
        let result = self.fit(picture, Arc::new(Marks::read(picture, &self.layout)));
        Ok(self.step(result))
    }

    fn step(&self, result: StitchResult) -> StitchStep {
        let position = self.last.as_ref().map_or(0, |last| last.position.max(0) as usize);
        StitchStep { result, length: self.length, position }
    }

    /// Some systems show a page that has moved on before all of it is painted. In such a picture the lower part is still
    /// where it was, and that would mislead all that follow. From now on it does not count, unless `settle` confirms it.
    pub fn expect_halves(&mut self) {
        self.expects_halves = true;
    }

    /// Nothing has changed for a while, and this is what it looks like. If it is the place where the image ends, its end
    /// becomes that of the picture: some systems show a page that has moved on before all of it is painted, and an image
    /// on it may arrive late. Returns nothing if it is another place.
    pub fn settle(&mut self, picture: &Image<'_>) -> Result<Option<StitchStep>, InvalidArgument> {
        if (picture.width(), picture.height()) != self.size() {
            return Err(InvalidArgument);
        }
        let marks = Arc::new(Marks::read(picture, &self.layout));
        if std::mem::take(&mut self.is_held_back) {
            // No page takes that long to be painted, so this one really looks like that.
            let doubts = std::mem::take(&mut self.expects_halves);
            let result = self.fit(picture, marks.clone());
            self.expects_halves = doubts;
            if result == StitchResult::Appended {
                return Ok(Some(self.step(result)));
            }
        }
        let is_there = |seen: &&Seen| self.is_in_place(&seen.marks, &marks);
        let Some(position) = self.furthest.as_ref().filter(is_there).map(|seen| seen.position) else {
            return Ok(None);
        };
        let middle = self.layout.lines / SETTLED;
        self.write(picture, &marks, middle, position as usize + middle);
        let seen = Seen { marks, position };
        (self.last, self.furthest) = (Some(seen.clone()), Some(seen));
        Ok(Some(self.step(StitchResult::Unchanged)))
    }

    /// Whether the page is exactly where it was. Only lines that have scrolled can tell, and only those before the one from
    /// which on a picture replaces the last.
    fn is_in_place(&self, before: &Marks, now: &Marks) -> bool {
        let lines = self.page.start..self.page.end.min(self.layout.lines / SETTLED);
        matching::is_in_place(before, now, &lines, &self.scrolls)
    }

    /// The width and the height of a picture.
    fn size(&self) -> (usize, usize) {
        let Layout { lines, breadth, .. } = self.layout;
        if self.layout.is_horizontal { (lines, breadth) } else { (breadth, lines) }
    }

    /// The long image as it is now, which is complete at any time. Fails as long as there is no picture.
    pub fn image(&self) -> Result<Image<'_>, InvalidArgument> {
        self.image.image(0..self.length)
    }

    fn fit(&mut self, picture: &Image<'_>, marks: Arc<Marks>) -> StitchResult {
        let Some(furthest) = &self.furthest else {
            self.write(picture, &marks, 0, 0);
            return self.arrive(marks, 0);
        };
        let seen = match matching::movement(&furthest.marks, &marks, &self.limits) {
            Movement::By(movement) if movement > 0 => {
                let before = furthest.marks.clone();
                return self.append(picture, marks.clone(), movement as usize, &before, &marks);
            }
            Movement::By(movement) => Seen { marks, position: furthest.position + movement },
            // The last lines of the picture there may not have been painted yet.
            Movement::Still if self.expects_halves && self.is_in_place(&furthest.marks, &marks) => {
                let seen = Seen { marks, position: furthest.position };
                self.furthest = Some(seen.clone());
                seen
            }
            // Without the new marks, so that movements too small to be noticed add up.
            Movement::Still => furthest.clone(),
            Movement::Unknown => match self.find(marks.clone()) {
                Some(seen) => seen,
                None => return self.fit_roughly(picture, marks),
            },
        };
        self.last = Some(seen);
        StitchResult::Unchanged
    }

    /// The place of a picture that has nothing in common with the one at the end of the image.
    fn find(&self, marks: Arc<Marks>) -> Option<Seen> {
        let (furthest, last) = (self.furthest.as_ref()?, self.last.as_ref()?);
        let movement = if Arc::ptr_eq(&last.marks, &furthest.marks) {
            Movement::Unknown
        } else {
            matching::movement(&last.marks, &marks, &self.limits)
        };
        let position = match movement {
            Movement::Still => return Some(last.clone()),
            Movement::By(movement) => last.position + movement,
            Movement::Unknown => matching::place(&self.marks, &last.marks, &marks, &self.moving, &self.limits)?,
        };
        // Beyond the end it would have something in common with the picture there.
        (position <= furthest.position).then_some(Seen { marks, position })
    }

    /// The same for a picture that may be a little different everywhere. What the long image has at the places of the
    /// last pictures is all that is needed to compare.
    fn fit_roughly(&mut self, picture: &Image<'_>, marks: Arc<Marks>) -> StitchResult {
        let (Some(furthest), Some(last)) = (self.furthest.clone(), self.last.clone()) else { return self.give_up() };
        let now = Marks::read_roughly(picture, &self.layout);
        for seen in [&furthest, &last] {
            let start = seen.position.clamp(0, (self.length - self.layout.lines) as isize);
            let Ok(part) = self.image.image(start as usize..start as usize + self.layout.lines) else { break };
            let before = Marks::read_roughly(&part, &self.layout);
            let position = match matching::movement(&before, &now, &self.limits) {
                Movement::By(movement) => start + movement,
                Movement::Still => {
                    self.last = Some(seen.clone());
                    return StitchResult::Unchanged;
                }
                Movement::Unknown => continue,
            };
            if position <= furthest.position {
                self.last = Some(Seen { marks, position });
                return StitchResult::Unchanged;
            }
            if start == furthest.position {
                return self.append(picture, marks, (position - start) as usize, &before, &now);
            }
        }
        self.give_up()
    }

    /// Goes on where the image ends: `movement` lines after the picture that is there. `before` and `now` are marks of
    /// that picture and of the new one, of either kind.
    fn append<M: Mark>(
        &mut self,
        picture: &Image<'_>,
        marks: Arc<Marks>,
        movement: usize,
        before: &Marks<M>,
        now: &Marks<M>,
    ) -> StitchResult {
        let Some(furthest) = &self.furthest else { return self.give_up() };
        let Seam { shared, moving } = Seam::new(before, now, movement, &self.limits);
        if shared.is_empty() {
            return self.give_up();
        }
        let scrolls = matching::scrolling(before, now, movement, &self.limits);
        if self.expects_halves && matching::is_half_painted(before, now, &shared, movement, &scrolls, self.limits.tile)
        {
            self.is_held_back = true;
            return StitchResult::Unchanged;
        }
        let (lines, position) = (self.layout.lines, furthest.position as usize + movement);
        if position + lines > MAX_LENGTH || !self.image.secure(position + lines) {
            self.is_full = true;
            return StitchResult::Full;
        }
        (self.scrolls, self.page) = (scrolls, shared.clone());
        let fringe = self.fringe.min(shared.len() / 2);
        let from = (lines / SETTLED).saturating_sub(movement).clamp(shared.start + fringe, shared.end - fringe);
        self.moving = moving;
        self.write(picture, &marks, from, position + from);
        self.arrive(marks, position as isize)
    }

    /// Replaces everything from line `at` on by the lines of the picture from `from` on.
    fn write(&mut self, picture: &Image<'_>, marks: &Marks, from: usize, at: usize) {
        self.image.write(picture, from..self.layout.lines, at);
        for (band, marks) in self.marks.iter_mut().zip(marks.bands(&(from..self.layout.lines))) {
            band.truncate(at);
            band.extend_from_slice(marks);
        }
        self.length = at + self.layout.lines - from;
    }

    /// Remembers the picture the image ends with now.
    fn arrive(&mut self, marks: Arc<Marks>, position: isize) -> StitchResult {
        let seen = Seen { marks, position };
        self.last = Some(seen.clone());
        self.furthest = Some(seen);
        self.is_full = false;
        StitchResult::Appended
    }

    fn give_up(&self) -> StitchResult {
        // Beyond the end of a full image nothing can fit.
        if self.is_full { StitchResult::Full } else { StitchResult::Lost }
    }
}

impl fmt::Debug for Stitcher {
    /// Without anything that comes from the pictures.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Layout { lines, breadth, .. } = self.layout;
        write!(formatter, "Stitcher({} of {lines} × {breadth} at a time)", self.length)
    }
}
