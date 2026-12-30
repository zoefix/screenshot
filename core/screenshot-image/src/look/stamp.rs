//! A small picture on top of the finished image, such as a line of text.

use super::Canvas;
use crate::image::Image;
use crate::pixel::{self, Pixel};

#[derive(Debug, Clone, Copy)]
pub struct Stamp<'a> {
    pub image: Image<'a>,
    /// Where it begins on the canvas, in pixels. All of it has to lie there.
    pub left: usize,
    pub top: usize,
}

impl Stamp<'_> {
    pub(super) fn fits(&self, canvas: Canvas) -> bool {
        let fits = |start: usize, length: usize, side: usize| start.saturating_add(length) <= side;
        fits(self.left, self.image.width(), canvas.width) && fits(self.top, self.image.height(), canvas.height)
    }

    /// Lays its part of row `y` over `row`, which is as wide as the canvas.
    pub(super) fn paint(&self, y: usize, row: &mut [Pixel]) {
        let Some(line) = y.checked_sub(self.top).filter(|&line| line < self.image.height()) else { return };
        for (below, above) in row[self.left..].iter_mut().zip(self.image.row(line)) {
            *below = pixel::over(*above, *below);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_to_lie_on_the_canvas() {
        let data = [0; 3 * 2 * 4];
        let fits = |left, top| {
            let stamp = Stamp { image: Image::new(&data, 3, 2, 12).unwrap(), left, top };
            stamp.fits(Canvas { width: 10, height: 10, left: 0, top: 0 })
        };
        assert!(fits(0, 0));
        assert!(fits(7, 8));
        assert!(!fits(8, 8));
        assert!(!fits(7, 9));
        assert!(!fits(usize::MAX, 0));
        assert!(!fits(0, usize::MAX));
    }

    #[test]
    fn lets_through_what_it_does_not_cover() {
        let data = [0, 0, 0, 0, 100, 100, 100, 128, 1, 2, 3, 255];
        let stamp = Stamp { image: Image::new(&data, 3, 1, 12).unwrap(), left: 1, top: 4 };
        let paper = [255; 4];
        for y in [0, 3, 5] {
            let mut row = [paper; 5];
            stamp.paint(y, &mut row);
            assert_eq!(row, [paper; 5], "row {y}");
        }
        let mut row = [paper; 5];
        stamp.paint(4, &mut row);
        assert_eq!(row, [paper, paper, [227, 227, 227, 255], [1, 2, 3, 255], paper]);
    }
}
