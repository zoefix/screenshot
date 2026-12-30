//! The surroundings of a line, copied out of the image, and what is put back into it.

use super::membrane::{self, Color};
use crate::elements::Rect;
use crate::image::{Image, ImageMut};
use crate::pixel::Pixel;

/// Rows of pixels that several threads may read.
pub(super) trait Rows: Sync {
    fn width(&self) -> usize;
    fn height(&self) -> usize;
    fn row(&self, y: usize) -> &[Pixel];
}

impl Rows for Image<'_> {
    fn width(&self) -> usize {
        Image::width(self)
    }

    fn height(&self) -> usize {
        Image::height(self)
    }

    fn row(&self, y: usize) -> &[Pixel] {
        Image::row(self, y)
    }
}

impl Rows for ImageMut<'_> {
    fn width(&self) -> usize {
        ImageMut::width(self)
    }

    fn height(&self) -> usize {
        ImageMut::height(self)
    }

    fn row(&self, y: usize) -> &[Pixel] {
        ImageMut::row(self, y)
    }
}

/// A rectangle with at least one pixel. The order is that of a page: from top to bottom, then from left to right.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Area {
    pub top: usize,
    pub left: usize,
    pub bottom: usize,
    pub right: usize,
}

impl Area {
    /// The part of a box that lies in an image of the given size, if there is any.
    pub fn clipped(rect: &Rect, width: usize, height: usize) -> Option<Self> {
        let side = |start: i32, length: i32, limit: usize| {
            let (start, limit) = (i64::from(start), limit as i64);
            let end = start + i64::from(length);
            (start.clamp(0, limit) as usize, end.clamp(0, limit) as usize)
        };
        let (left, right) = side(rect.x, rect.width, width);
        let (top, bottom) = side(rect.y, rect.height, height);
        (left < right && top < bottom).then_some(Self { top, left, bottom, right })
    }

    pub fn width(&self) -> usize {
        self.right - self.left
    }

    pub fn height(&self) -> usize {
        self.bottom - self.top
    }

    /// The number of pixels.
    pub fn size(&self) -> usize {
        self.width() * self.height()
    }

    pub fn contains(&self, x: usize, y: usize) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    /// Whether another area lies inside with room on all sides.
    pub fn surrounds(&self, other: &Self) -> bool {
        self.left < other.left && self.top < other.top && self.right > other.right && self.bottom > other.bottom
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.shared_columns(other) > 0 && self.shared_rows(other) > 0
    }

    pub fn shared_columns(&self, other: &Self) -> usize {
        self.right.min(other.right).saturating_sub(self.left.max(other.left))
    }

    pub fn shared_rows(&self, other: &Self) -> usize {
        self.bottom.min(other.bottom).saturating_sub(self.top.max(other.top))
    }

    /// The empty columns between two areas that lie beside each other.
    pub fn columns_between(&self, other: &Self) -> usize {
        self.left.saturating_sub(other.right).max(other.left.saturating_sub(self.right))
    }

    /// The empty rows between two areas one of which lies above the other.
    pub fn rows_between(&self, other: &Self) -> usize {
        self.top.saturating_sub(other.bottom).max(other.top.saturating_sub(self.bottom))
    }

    /// The smallest area around both.
    pub fn joined(&self, other: &Self) -> Self {
        Self {
            top: self.top.min(other.top),
            left: self.left.min(other.left),
            bottom: self.bottom.max(other.bottom),
            right: self.right.max(other.right),
        }
    }

    /// The same with `reach` more pixels on every side, as far as there are any.
    pub fn grown(&self, reach: usize, width: usize, height: usize) -> Self {
        Self {
            top: self.top.saturating_sub(reach),
            left: self.left.saturating_sub(reach),
            bottom: (self.bottom + reach).min(height),
            right: (self.right + reach).min(width),
        }
    }

    /// The part inside of another area, counted from the corner of that one.
    pub fn within(&self, other: &Self) -> Option<Self> {
        self.overlaps(other).then(|| Self {
            top: self.top.max(other.top) - other.top,
            left: self.left.max(other.left) - other.left,
            bottom: self.bottom.min(other.bottom) - other.top,
            right: self.right.min(other.right) - other.left,
        })
    }

    /// The smallest area around all of them.
    pub fn around(areas: impl IntoIterator<Item = Self>) -> Option<Self> {
        areas.into_iter().reduce(|all, area| all.joined(&area))
    }
}

/// How high the letters of a line are at most, or how wide those of a column.
pub(super) fn letter_size(line: &Area, scale: f64) -> usize {
    let (width, height) = (line.width(), line.height());
    let size = if width * 8 >= height { height } else { width * 3 / 2 };
    size.max((8.0 * scale).ceil() as usize)
}

/// How far around a line its paper is certain to look like that behind the letters, in pixels.
pub(super) fn paper_ring(size: usize) -> usize {
    (size / 4).max(4)
}

/// A line and what is around it.
pub(super) struct Region {
    pub pixels: Vec<Pixel>,
    pub width: usize,
    pub height: usize,
    /// Where it lies in the image. Everything below is counted from its corner.
    pub area: Area,
    /// The box of the line.
    pub frame: Area,
    /// See `letter_size`.
    pub size: usize,
    /// Pixels per point.
    pub scale: f64,
    /// Whether a pixel belongs to the box of any line.
    pub taken: Vec<bool>,
    /// Whether the image ends on the left, at the top, on the right and at the bottom.
    pub ends: [bool; 4],
}

impl Region {
    /// Copies one of the lines with half a line around it, and `more` pixels on every side.
    pub fn read(screen: &impl Rows, lines: &[Area], index: usize, scale: f64, more: usize) -> Self {
        let line = lines[index];
        let size = letter_size(&line, scale);
        let area = line.grown(size / 2 + 4 + more, screen.width(), screen.height());
        let (width, height) = (area.width(), area.height());
        let mut pixels = Vec::with_capacity(area.size());
        for y in area.top..area.bottom {
            pixels.extend_from_slice(&screen.row(y)[area.left..area.right]);
        }
        let taken = covered(lines.iter().filter_map(|line| line.within(&area)), width, height);
        let ends = [area.left == 0, area.top == 0, area.right == screen.width(), area.bottom == screen.height()];
        let frame = line.within(&area).unwrap_or_default();
        Self { pixels, width, height, area, frame, size, scale, taken, ends }
    }

    pub fn whole(&self) -> Area {
        Area { top: 0, left: 0, bottom: self.height, right: self.width }
    }

    /// The color of a pixel, to calculate with.
    pub fn color(&self, index: usize) -> Color {
        membrane::color(self.pixels[index])
    }

    /// The pixels around the box that are at most this far away, or all there are if it fills the image.
    pub fn ring(&self, reach: usize) -> impl Iterator<Item = &Pixel> {
        let outer = self.frame.grown(reach, self.width, self.height);
        let is_full = outer == self.frame;
        let rows = (outer.top..outer.bottom).flat_map(move |y| (outer.left..outer.right).map(move |x| (x, y)));
        rows.filter(move |(x, y)| is_full || !self.frame.contains(*x, *y))
            .map(move |(x, y)| &self.pixels[y * self.width + x])
    }

    /// Whether an area reaches a side of another one at which the image goes on.
    pub fn is_cut(&self, area: &Area, limits: &Area) -> bool {
        let [left, top, right, bottom] = self.ends;
        (area.left <= limits.left && !(left && limits.left == 0))
            || (area.top <= limits.top && !(top && limits.top == 0))
            || (area.right >= limits.right && !(right && limits.right == self.width))
            || (area.bottom >= limits.bottom && !(bottom && limits.bottom == self.height))
    }
}

/// The pixels that lie in at least one of the areas.
pub(super) fn covered(areas: impl Iterator<Item = Area>, width: usize, height: usize) -> Vec<bool> {
    // How much larger the number of areas over a pixel is than over the ones on its left and above it.
    let stride = width + 1;
    let mut changes = vec![0_i32; stride * (height + 1)];
    for area in areas {
        changes[area.top * stride + area.left] += 1;
        changes[area.top * stride + area.right] -= 1;
        changes[area.bottom * stride + area.left] -= 1;
        changes[area.bottom * stride + area.right] += 1;
    }
    let mut counts = vec![0_i32; width];
    let mut covered = Vec::with_capacity(width * height);
    for changes in changes.chunks_exact(stride).take(height) {
        let mut change = 0;
        for (count, step) in counts.iter_mut().zip(changes) {
            change += step;
            *count += change;
            covered.push(*count > 0);
        }
    }
    covered
}

/// The up to eight pixels around one.
pub(super) fn around(index: usize, width: usize, count: usize) -> impl Iterator<Item = usize> {
    let x = index % width;
    let columns = usize::from(x == 0)..if x + 1 < width { 3 } else { 2 };
    let rows = [index.checked_sub(width), Some(index), Some(index + width).filter(|&below| below < count)];
    let row = move |middle: usize| columns.clone().map(move |column| middle + column - 1);
    rows.into_iter().flatten().flat_map(row).filter(move |&other| other != index)
}

/// Lets a mask grow a pixel at a time into what is allowed, corners included.
pub(super) fn flooded(
    mut mask: Vec<bool>,
    width: usize,
    steps: usize,
    is_allowed: impl Fn(usize) -> bool,
) -> Vec<bool> {
    let mut front: Vec<usize> = (0..mask.len()).filter(|&index| mask[index]).collect();
    for _ in 0..steps {
        let mut next = Vec::new();
        for index in front {
            for neighbor in around(index, width, mask.len()) {
                if !mask[neighbor] && is_allowed(neighbor) {
                    mask[neighbor] = true;
                    next.push(neighbor);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        front = next;
    }
    mask
}

/// New colors for some pixels of the image.
pub(super) struct Patch {
    stretches: Vec<Stretch>,
    colors: Vec<Pixel>,
}

/// Pixels beside each other.
struct Stretch {
    row: usize,
    start: usize,
    length: usize,
}

impl Patch {
    /// Takes the colors of an area of the image wherever the mask is set.
    pub fn new(area: &Area, mask: &[bool], colors: &[Pixel]) -> Self {
        let width = area.width();
        let mut patch = Self { stretches: Vec::new(), colors: Vec::new() };
        for (y, (mask, colors)) in mask.chunks_exact(width).zip(colors.chunks_exact(width)).enumerate() {
            let mut x = 0;
            while x < width {
                let length = mask[x..].iter().take_while(|is_set| **is_set).count();
                if length > 0 {
                    patch.stretches.push(Stretch { row: area.top + y, start: area.left + x, length });
                    patch.colors.extend_from_slice(&colors[x..x + length]);
                }
                x += length + 1;
            }
        }
        patch
    }

    pub fn apply(&self, image: &mut ImageMut<'_>) {
        let mut rest = self.colors.as_slice();
        for Stretch { row, start, length } in &self.stretches {
            let (colors, others) = rest.split_at(*length);
            let bytes = start * size_of::<Pixel>()..(start + length) * size_of::<Pixel>();
            image.rows_mut(*row..row + 1)[bytes].copy_from_slice(colors.as_flattened());
            rest = others;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: usize, top: usize, right: usize, bottom: usize) -> Area {
        Area { top, left, bottom, right }
    }

    #[test]
    fn clips_boxes_to_the_image() {
        let clipped = |x, y, width, height| Area::clipped(&Rect { x, y, width, height }, 100, 50);
        assert_eq!(clipped(10, 5, 20, 10), Some(area(10, 5, 30, 15)));
        assert_eq!(clipped(-10, -5, 20, 10), Some(area(0, 0, 10, 5)));
        assert_eq!(clipped(90, 40, i32::MAX, i32::MAX), Some(area(90, 40, 100, 50)));
        assert_eq!(clipped(i32::MIN, i32::MIN, i32::MAX, i32::MAX), None);
        for nothing in [clipped(100, 0, 5, 5), clipped(0, 50, 5, 5), clipped(5, 5, 0, 5), clipped(5, 5, 5, -5)] {
            assert_eq!(nothing, None);
        }
    }

    #[test]
    fn measures_the_distance_of_areas() {
        let (first, second) = (area(0, 0, 10, 10), area(15, 4, 20, 30));
        assert_eq!((first.shared_columns(&second), first.shared_rows(&second)), (0, 6));
        assert_eq!((first.columns_between(&second), second.columns_between(&first)), (5, 5));
        assert_eq!(first.rows_between(&second), 0);
        assert!(!first.overlaps(&second) && first.joined(&second).surrounds(&area(1, 1, 19, 29)));
        assert_eq!(second.within(&area(16, 10, 40, 12)), Some(area(0, 0, 4, 2)));
        assert_eq!(second.within(&first), None);
    }

    #[test]
    fn covers_what_lies_in_any_area() {
        let areas = [area(1, 1, 4, 3), area(3, 2, 6, 4), area(0, 0, 6, 1)];
        let covered = covered(areas.into_iter(), 6, 5);
        for (index, is_covered) in covered.into_iter().enumerate() {
            let (x, y) = (index % 6, index / 6);
            assert_eq!(is_covered, areas.iter().any(|area| area.contains(x, y)), "{x}, {y}");
        }
    }

    #[test]
    fn finds_the_neighbors_of_a_pixel() {
        let neighbors = |index| around(index, 3, 9).collect::<Vec<usize>>();
        assert_eq!(neighbors(4), [0, 1, 2, 3, 5, 6, 7, 8]);
        assert_eq!(neighbors(0), [1, 3, 4]);
        assert_eq!(neighbors(8), [4, 5, 7]);
        assert_eq!(around(1, 1, 3).collect::<Vec<usize>>(), [0, 2]);
        assert_eq!(around(0, 1, 1).count(), 0);
    }

    #[test]
    fn a_flood_stays_where_it_is_allowed() {
        let mut mask = vec![false; 25];
        mask[0] = true;
        let flooded = flooded(mask, 5, 3, |index| index % 5 != 2);
        let expected = |index: usize| index % 5 < 2 && index / 5 < 4;
        assert!((0..25).all(|index| flooded[index] == expected(index)), "{flooded:?}");
    }

    #[test]
    fn puts_back_only_what_the_mask_says() {
        let mut data = [0; 6 * 4 * 4 + 8];
        let mut image = ImageMut::new(&mut data, 6, 4, 25).unwrap();
        let mask = [true, false, true, false, true, true];
        let colors: Vec<Pixel> = (1..7).map(|level| [level; 4]).collect();
        Patch::new(&area(2, 1, 5, 3), &mask, &colors).apply(&mut image);
        assert_eq!(image.row(1), [[0; 4], [0; 4], [1; 4], [0; 4], [3; 4], [0; 4]]);
        assert_eq!(image.row(2), [[0; 4], [0; 4], [0; 4], [5; 4], [6; 4], [0; 4]]);
        assert_eq!((image.row(0), image.row(3)), ([[0; 4]; 6].as_slice(), [[0; 4]; 6].as_slice()));
    }
}
