//! How far a color reaches around a pixel, for the ruler.

use crate::image::Image;
use crate::pixel::{self, Pixel};

/// Pixels in each direction, without the one in the middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    pub left: usize,
    pub up: usize,
    pub right: usize,
    pub down: usize,
}

/// Counts the pixels in all four directions that look like the one at `x`, `y`, up to the first that does not.
/// `tolerance` is the largest difference in any channel. None when the pixel lies outside of the image.
pub fn reach_at(screen: &Image<'_>, x: usize, y: usize, tolerance: u8) -> Option<Reach> {
    if x >= screen.width() || y >= screen.height() {
        return None;
    }
    let row = screen.row(y);
    let color = row[x];
    let alike = |pixel: Pixel| pixel::difference(pixel, color) <= tolerance;
    let alike_at = |y: &usize| alike(screen.row(*y)[x]);
    Some(Reach {
        left: row[..x].iter().rev().take_while(|pixel| alike(**pixel)).count(),
        up: (0..y).rev().take_while(alike_at).count(),
        right: row[x + 1..].iter().take_while(|pixel| alike(**pixel)).count(),
        down: (y + 1..screen.height()).take_while(alike_at).count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 40;
    const HEIGHT: usize = 30;

    /// A box of 20 × 10 pixels at 10, 5, hardly lighter in its right half.
    fn screen() -> Vec<Pixel> {
        let color = |x: usize, y: usize| match (x, y) {
            (10..20, 5..15) => [100, 100, 100, 255],
            (20..30, 5..15) => [100, 103, 100, 255],
            _ => [255; 4],
        };
        (0..WIDTH * HEIGHT).map(|index| color(index % WIDTH, index / WIDTH)).collect()
    }

    fn reach(x: usize, y: usize, tolerance: u8) -> Option<[usize; 4]> {
        let pixels = screen();
        let image = Image::new(pixels.as_flattened(), WIDTH, HEIGHT, WIDTH * 4).unwrap();
        reach_at(&image, x, y, tolerance).map(|reach| [reach.left, reach.up, reach.right, reach.down])
    }

    #[test]
    fn stops_where_the_color_changes() {
        assert_eq!(reach(12, 7, 0), Some([2, 2, 7, 7]));
        assert_eq!(reach(12, 7, 2), Some([2, 2, 7, 7]));
        assert_eq!(reach(12, 7, 3), Some([2, 2, 17, 7]));
        assert_eq!(reach(25, 14, 0), Some([5, 9, 4, 0]));
    }

    #[test]
    fn stops_at_the_edges_of_the_image() {
        assert_eq!(reach(0, 0, 0), Some([0, 0, 39, 29]));
        assert_eq!(reach(39, 29, 0), Some([39, 29, 0, 0]));
        assert_eq!(reach(12, 7, 255), Some([12, 7, 27, 22]));
    }

    #[test]
    fn there_is_nothing_outside() {
        assert_eq!(reach(40, 0, 9), None);
        assert_eq!(reach(0, 30, 9), None);
    }
}
