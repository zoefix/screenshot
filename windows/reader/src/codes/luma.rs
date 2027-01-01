//! How bright every pixel is, which is all that a code consists of.

use std::ops::Range;

use screenshot_reading::Area;

use crate::pixels::Pixels;

pub struct Luma {
    pub width: usize,
    pub height: usize,
    pub values: Vec<u8>,
}

fn brightness(pixel: &[u8]) -> u8 {
    let [blue, green, red] = [pixel[0], pixel[1], pixel[2]].map(u32::from);
    ((29 * blue + 150 * green + 77 * red) >> 8) as u8
}

impl Luma {
    pub fn of(picture: &Pixels<'_>, columns: &Range<usize>, rows: &Range<usize>) -> Self {
        let row = |y| &picture.row(y)[columns.start * 4..columns.end * 4];
        let values = rows.clone().flat_map(|y| row(y).chunks_exact(4).map(brightness)).collect();
        Self { width: columns.len(), height: rows.len(), values }
    }

    /// All of the picture in another size.
    pub fn overview(picture: &Pixels<'_>, width: usize, height: usize) -> Self {
        let whole = Area { x: 0.0, y: 0.0, width: picture.width as f32, height: picture.height as f32 };
        Self::of(&picture.part(whole, width, height), &(0..width), &(0..height))
    }

    pub fn row(&self, y: usize) -> &[u8] {
        &self.values[y * self.width..][..self.width]
    }

    /// Nobody finds anything there any more.
    pub fn erase(&mut self, area: Area) {
        let side = |start: f32, end: f32, length: usize| {
            (start.max(0.0) as usize).min(length)..(end.max(0.0).ceil() as usize).min(length)
        };
        let columns = side(area.x, area.right(), self.width);
        for y in side(area.y, area.bottom(), self.height) {
            self.values[y * self.width..][columns.clone()].fill(u8::MAX);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::testing::drawn;

    #[test]
    fn a_part_can_be_erased() {
        let picture = drawn(&["####", "####", "####"]);
        let mut luma = Luma::of(&picture, &(1..4), &(1..3));
        assert_eq!((luma.width, luma.height, luma.values.clone()), (3, 2, vec![20; 6]));
        luma.erase(Area { x: -5.0, y: 0.5, width: 6.2, height: 9.0 });
        assert_eq!(luma.values, [255, 255, 20, 255, 255, 20]);
        luma.erase(Area { x: 2.0, y: 1.0, width: 9.0, height: 9.0 });
        assert_eq!(luma.row(1), [255; 3]);
    }
}
