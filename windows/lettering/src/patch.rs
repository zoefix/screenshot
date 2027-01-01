//! The pixels of a block that are different once its letters are gone, and nothing else. Neighbors and everything
//! between them stay out of it, however close they are.

use screenshot_image::{Image, Pixel};

use crate::frame::{Frame, Part};

/// Pixels beside each other. Places are in pixels of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stretch {
    pub x: i32,
    pub y: i32,
    pub count: usize,
}

/// A line of another block whose letters are gone as well, or something that stays.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Neighbor {
    pub area: Part,
    /// It gets the pixels that are equally close to both.
    pub is_earlier: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Patch {
    stretches: Vec<Stretch>,
    /// Of all stretches, one after the other. Nothing shines through them.
    colors: Vec<Pixel>,
    /// Around all of them. Empty when nothing has changed.
    area: Part,
}

/// A part of the picture before and after its letters went, both of the same size.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pair<'a> {
    pub original: Image<'a>,
    pub erased: Image<'a>,
}

impl Pair<'_> {
    pub fn whole(&self) -> Part {
        Part::new(0, 0, self.original.width() as i32, self.original.height() as i32)
    }

    fn has_changed(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x as usize, y as usize);
        self.original.row(y)[x] != self.erased.row(y)[x]
    }
}

impl Patch {
    /// `lines` are those of the block, in pixels of a part of the picture that begins at `origin`. Each pixel belongs
    /// to the closest line.
    pub fn new(lines: &[Part], neighbors: &[Neighbor], pair: &Pair<'_>, origin: (i32, i32), scale: f64) -> Self {
        let mut patch = Self::default();
        let reach = lines.iter().map(|line| reach(line, scale)).max().unwrap_or_default();
        let around = lines.iter().fold(Part::default(), |all, line| all.joined(*line));
        let part = around.grown(reach).shared_with(pair.whole());
        for y in part.top..part.bottom {
            let is_near = |area: &Part| (area.top - reach..area.bottom + reach).contains(&y);
            let own: Vec<&Part> = lines.iter().filter(|line| is_near(line)).collect();
            if own.is_empty() {
                continue;
            }
            let others: Vec<&Neighbor> = neighbors.iter().filter(|neighbor| is_near(&neighbor.area)).collect();
            let (before, after) = (pair.original.row(y as usize), pair.erased.row(y as usize));
            for x in part.left..part.right {
                let color = after[x as usize];
                if color == before[x as usize] {
                    continue;
                }
                let closest = own.iter().map(|line| distance(line, x, y)).min().unwrap_or(i64::MAX);
                let is_foreign = others.iter().any(|other| {
                    let theirs = distance(&other.area, x, y);
                    theirs < closest || (theirs == closest && other.is_earlier)
                });
                if !is_foreign && closest <= i64::from(reach).pow(2) {
                    patch.add(opaque(color), origin.0 + x, origin.1 + y);
                }
            }
        }
        patch
    }

    fn add(&mut self, color: Pixel, x: i32, y: i32) {
        self.colors.push(color);
        self.area = self.area.joined(Part::new(x, y, 1, 1));
        match self.stretches.last_mut() {
            Some(last) if last.y == y && last.x + last.count as i32 == x => last.count += 1,
            _ => self.stretches.push(Stretch { x, y, count: 1 }),
        }
    }

    pub fn area(&self) -> Part {
        self.area
    }

    pub fn is_empty(&self) -> bool {
        self.stretches.is_empty()
    }

    /// The colors of each stretch.
    pub fn stretches(&self) -> impl Iterator<Item = (Stretch, &[Pixel])> {
        let mut rest = self.colors.as_slice();
        self.stretches.iter().map(move |stretch| {
            let (colors, others) = rest.split_at(stretch.count);
            rest = others;
            (*stretch, colors)
        })
    }
}

/// Finds where a line begins behind a mark that is as close to it as a letter. By the box of its first character a line
/// may begin a little too late, but never within the mark. So on the way from there to the mark, the gap is where the
/// fewest pixels are different. Returns both without what belongs to the other one.
pub(crate) fn divided(line: Part, mark: Part, pair: &Pair<'_>) -> (Part, Part) {
    let changes = |x: &i32| (line.top..line.bottom).filter(|&y| pair.has_changed(*x, y)).count();
    let farthest = (line.left - (line.height() / 4).max(3)).max(mark.left);
    // Of several that are as good, the one closest to the line.
    let Some(gap) = (farthest..=line.left).rev().min_by_key(changes) else { return (line, mark) };
    (Part { left: gap, ..line }, Part { right: gap, ..mark })
}

/// Light and shadows of letters end within this distance of their line, in pixels.
pub(crate) fn reach(line: &Part, scale: f64) -> i32 {
    let (width, height) = (line.width(), line.height());
    let size = if 8 * width >= height { height } else { 3 * width / 2 };
    size.max((8.0 * scale).ceil() as i32) * 3 / 2 + 4
}

/// How far away a pixel is, squared, and below zero inside of the box: the further in, the lower.
fn distance(area: &Part, x: i32, y: i32) -> i64 {
    let (across, down) = ((area.left - x).max(x - area.right + 1), (area.top - y).max(y - area.bottom + 1));
    if across <= 0 && down <= 0 {
        return i64::from(across.max(down)) - 1;
    }
    i64::from(across.max(0)).pow(2) + i64::from(down.max(0)).pow(2)
}

/// The same color without any transparency: on white, as it would be read.
fn opaque(pixel: Pixel) -> Pixel {
    let missing = u8::MAX - pixel[3];
    pixel.map(|channel| channel.saturating_add(missing))
}

/// The darkest and the lightest gray in some boxes, without the few pixels that are far off.
pub(crate) fn grays(image: &Image<'_>, boxes: &[Part]) -> Option<(u8, u8)> {
    /// So many pixels and rows are left out between two that are looked at.
    const STEP: usize = 3;
    let mut levels = Vec::new();
    for area in boxes {
        for y in (area.top..area.bottom).step_by(STEP) {
            let row = &image.row(y as usize)[area.left as usize..area.right as usize];
            levels.extend(row.iter().step_by(STEP).map(|&[blue, green, red, _]| {
                ((54 * u32::from(red) + 183 * u32::from(green) + 19 * u32::from(blue)) >> 8) as u8
            }));
        }
    }
    levels.sort_unstable();
    let (far, last) = (levels.len() / 20, levels.len().checked_sub(1)?);
    Some((levels[far], levels[last - far]))
}

/// All of a picture, or a part of it, with everything in it that an image needs.
pub(crate) fn image(pixels: &[u8], width: i32, part: Part) -> Option<Image<'_>> {
    let stride = width as usize * size_of::<Pixel>();
    let start = part.top as usize * stride + part.left as usize * size_of::<Pixel>();
    Image::new(pixels.get(start..)?, part.width() as usize, part.height() as usize, stride).ok()
}

/// The box around some lines with everything that may be different once their letters are gone.
pub(crate) fn surroundings(lines: &[Frame], whole: Part, scale: f64) -> Part {
    let reach = lines.iter().map(|line| reach(&Part::around(*line, whole), scale)).max().unwrap_or_default();
    let around = Frame::around(lines.iter().copied()).unwrap_or_default();
    Part::around(around.grown(reach.into(), reach.into()), whole)
}

#[cfg(test)]
mod tests;
