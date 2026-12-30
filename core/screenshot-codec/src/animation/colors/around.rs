//! What is around a pixel, which decides how much people see of it.

use screenshot_image::{Image, Pixel};

use crate::animation::area::apart;

/// Neighbours that differ by at most as many levels of a channel are part of something smooth.
pub(super) const SMOOTH: u8 = 4;

/// Those that differ by at most this many may be the grain of a photo. Text and edges differ by more.
pub(super) const GRAIN: u8 = 24;

/// A row of a picture, and the rows next to it.
pub(super) struct Around<'a> {
    row: &'a [Pixel],
    above: &'a [Pixel],
    below: &'a [Pixel],
}

impl<'a> Around<'a> {
    pub(super) fn new(picture: &Image<'a>, y: usize) -> Self {
        let [above, below] = beside(y, picture.height()).map(|y| picture.row(y));
        Self { row: picture.row(y), above, below }
    }

    /// The largest difference between a pixel and one next to it, in levels of a channel.
    pub(super) fn contrast(&self, x: usize) -> u8 {
        let pixel = self.row[x];
        let [left, right] = beside(x, self.row.len()).map(|x| apart(pixel, self.row[x]));
        left.max(right).max(apart(pixel, self.above[x])).max(apart(pixel, self.below[x]))
    }

    /// Whether the color goes on in two opposite directions, as in areas and lines, but hardly ever in photos.
    pub(super) fn is_flat(&self, x: usize) -> bool {
        let is_same = |other: Pixel| other == self.row[x];
        beside(x, self.row.len()).iter().all(|x| is_same(self.row[*x]))
            || (is_same(self.above[x]) && is_same(self.below[x]))
    }
}

/// The places before and after another one. At the borders of a picture both are on the same side.
fn beside(place: usize, count: usize) -> [usize; 2] {
    let before = place.checked_sub(1);
    let after = Some(place + 1).filter(|after| *after < count);
    [before.or(after), after.or(before)].map(|other| other.unwrap_or(place))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_in_all_directions_but_not_beyond_the_picture() {
        let grey = |level: u8| [level, level, level, 255];
        let pixels = [[10, 10, 90], [10, 14, 90], [30, 10, 91]].map(|row| row.map(grey));
        let picture = Image::new(pixels.as_flattened().as_flattened(), 3, 3, 12).unwrap();
        let rows: Vec<Vec<(u8, bool)>> = (0..3)
            .map(|y| {
                let around = Around::new(&picture, y);
                (0..3).map(|x| (around.contrast(x), around.is_flat(x))).collect()
            })
            .collect();
        assert_eq!(rows[0], [(0, true), (80, false), (80, true)]);
        assert_eq!(rows[1], [(20, false), (76, false), (76, false)]);
        assert_eq!(rows[2], [(20, false), (81, false), (81, false)]);
        assert_eq!((beside(0, 1), beside(0, 9), beside(4, 9), beside(8, 9)), ([0, 0], [1, 1], [3, 5], [7, 7]));
    }

    #[test]
    fn lines_are_flat_and_dots_are_not() {
        let color =
            |x: usize, y: usize| if y == 2 || (y > 4 && (x + y).is_multiple_of(2)) { [0, 0, 0, 255] } else { [255; 4] };
        let pixels: Vec<Pixel> = (0..8 * 9).map(|index| color(index % 8, index / 8)).collect();
        let picture = Image::new(pixels.as_flattened(), 8, 9, 32).unwrap();
        let flat = |y: usize| (0..8).filter(|x| Around::new(&picture, y).is_flat(*x)).count();
        assert_eq!([flat(0), flat(2), flat(6)], [8, 8, 0]);
    }
}
