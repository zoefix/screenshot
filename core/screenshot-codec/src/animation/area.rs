//! Parts of pictures, and what has changed from one picture to the next.

use std::ops::Range;
use std::sync::{Mutex, PoisonError};

use screenshot_image::{Image, Pixel, parallel};

use crate::EncodeError;

/// Rows a thread takes at a time, and pixels that are worth a thread.
const BAND: usize = 32;
const SHARE: usize = 1 << 17;

/// A part of a picture that is not empty, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Area {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Area {
    pub(super) fn whole(width: usize, height: usize) -> Self {
        Self { x: 0, y: 0, width, height }
    }

    pub(super) fn right(&self) -> usize {
        self.x + self.width
    }

    pub(super) fn bottom(&self) -> usize {
        self.y + self.height
    }

    pub(super) fn size(&self) -> usize {
        self.width * self.height
    }

    /// The smallest area around this one that begins and ends at multiples of `step`, or at the end of the picture.
    pub(super) fn aligned(&self, step: usize, picture: Self) -> Self {
        let (x, y) = (self.x / step * step, self.y / step * step);
        let right = self.right().next_multiple_of(step).min(picture.right());
        let bottom = self.bottom().next_multiple_of(step).min(picture.bottom());
        Self { x, y, width: right - x, height: bottom - y }
    }
}

/// Grows around everything that is added to it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bounds {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

impl Bounds {
    pub(super) const NOTHING: Self = Self { left: usize::MAX, top: usize::MAX, right: 0, bottom: 0 };

    /// Adds a part of a row.
    pub(super) fn add(&mut self, y: usize, columns: Range<usize>) {
        self.join(Self { left: columns.start, top: y, right: columns.end, bottom: y + 1 });
    }

    pub(super) fn join(&mut self, other: Self) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
    }

    pub(super) fn area(self) -> Option<Area> {
        let Self { left, top, right, bottom } = self;
        (left < right && top < bottom).then(|| Area { x: left, y: top, width: right - left, height: bottom - top })
    }
}

/// The smallest area around all pixels that differ from those before.
pub(super) fn difference(picture: &Image<'_>, before: &[Pixel]) -> Option<Area> {
    let (width, height) = (picture.width(), picture.height());
    let bounds = Mutex::new(Bounds::NOTHING);
    let shared = &bounds;
    parallel::for_each(parallel::workers(width * height, SHARE), 0..height.div_ceil(BAND), || {
        move |band: usize| {
            let mut found = Bounds::NOTHING;
            for y in band * BAND..height.min((band + 1) * BAND) {
                if let Some(columns) = differing(picture.row(y), &before[y * width..][..width]) {
                    found.add(y, columns);
                }
            }
            shared.lock().unwrap_or_else(PoisonError::into_inner).join(found);
        }
    });
    bounds.into_inner().unwrap_or_else(PoisonError::into_inner).area()
}

/// From the first pixel of a row that differs to the last one.
fn differing(new: &[Pixel], old: &[Pixel]) -> Option<Range<usize>> {
    // Most rows are the same, and nothing is faster than comparing bytes.
    if new.as_flattened() == old.as_flattened() {
        return None;
    }
    let differs = |(new, old): (&Pixel, &Pixel)| new != old;
    let first = new.iter().zip(old).position(differs)?;
    let last = new.iter().zip(old).rposition(differs)?;
    Some(first..last + 1)
}

/// The largest difference in any channel.
#[inline(always)]
pub(super) fn apart(a: Pixel, b: Pixel) -> u8 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])).max(a[2].abs_diff(b[2])).max(a[3].abs_diff(b[3]))
}

/// Lends a part of a picture as a picture of its own.
pub(super) fn crop<'a>(picture: &Image<'a>, area: Area) -> Result<Image<'a>, EncodeError> {
    let start = area.y * picture.stride() + area.x * size_of::<Pixel>();
    Ok(Image::new(&picture.data()[start..], area.width, area.height, picture.stride())?)
}

/// Copies a part of a picture to the same place of a canvas of the same size.
pub(super) fn copy(picture: &Image<'_>, area: Area, canvas: &mut [Pixel]) {
    let columns = area.x..area.right();
    for (y, row) in canvas.chunks_exact_mut(picture.width()).enumerate().take(area.bottom()).skip(area.y) {
        row[columns.clone()].copy_from_slice(&picture.row(y)[columns.clone()]);
    }
}

/// Room for a picture. When there is not that much memory, that is no reason to end the process.
pub(super) fn room<T: Clone>(length: usize, value: T) -> Result<Vec<T>, EncodeError> {
    let mut room = Vec::new();
    room.try_reserve_exact(length).map_err(|_| EncodeError::Failed)?;
    room.resize(length, value);
    Ok(room)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 70;
    const HEIGHT: usize = 90;

    fn changed(pixels: &[(usize, usize, u8)]) -> Option<Area> {
        let before = vec![[100, 100, 100, 255]; WIDTH * HEIGHT];
        let mut after = before.clone();
        for &(x, y, level) in pixels {
            after[y * WIDTH + x][1] = level;
        }
        let picture = Image::new(after.as_flattened(), WIDTH, HEIGHT, WIDTH * 4).unwrap();
        difference(&picture, &before)
    }

    #[test]
    fn finds_the_smallest_area_around_all_changes() {
        assert_eq!(changed(&[]), None);
        assert_eq!(changed(&[(0, 0, 101)]), Some(Area { x: 0, y: 0, width: 1, height: 1 }));
        assert_eq!(changed(&[(69, 89, 0)]), Some(Area { x: 69, y: 89, width: 1, height: 1 }));
        let area = Area { x: 5, y: 3, width: 60, height: 85 };
        assert_eq!(changed(&[(64, 40, 0), (5, 87, 255), (30, 3, 99)]), Some(area));
    }

    #[test]
    fn aligns_areas_inside_of_the_picture() {
        let whole = Area::whole(WIDTH, HEIGHT);
        let area = Area { x: 9, y: 16, width: 7, height: 1 };
        assert_eq!(area.aligned(8, whole), Area { x: 8, y: 16, width: 8, height: 8 });
        let area = Area { x: 60, y: 85, width: 10, height: 5 };
        assert_eq!(area.aligned(8, whole), Area { x: 56, y: 80, width: 14, height: 10 });
        assert_eq!(whole.aligned(8, whole), whole);
    }

    #[test]
    fn crops_and_copies_through_the_stride() {
        let data: Vec<u8> = (0..=255).collect();
        let picture = Image::new(&data, 5, 8, 32).unwrap();
        let area = Area { x: 3, y: 6, width: 2, height: 2 };
        let part = crop(&picture, area).unwrap();
        assert_eq!(part.row(1), [[236, 237, 238, 239], [240, 241, 242, 243]]);

        let mut canvas = vec![[0; 4]; 40];
        copy(&picture, area, &mut canvas);
        assert_eq!(canvas[33..35], picture.row(6)[3..]);
        assert_eq!(canvas[38..], picture.row(7)[3..]);
        assert_eq!(canvas.iter().filter(|pixel| **pixel != [0; 4]).count(), 4);
    }

    #[test]
    fn too_much_memory_is_an_error() {
        assert_eq!(room(3, 7).unwrap(), [7, 7, 7]);
        assert_eq!(room(usize::MAX / 4, [0_u8; 4]), Err(EncodeError::Failed));
    }
}
