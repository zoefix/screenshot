//! Finds the lines in a picture, with a model that says how likely each pixel is in the core of one.

mod map;

use screenshot_reading::Area;
use screenshot_reading::reader::Waiting;

use self::map::Map;
use crate::net::Net;
use crate::pixels::Pixels;
use crate::tiles::tiles;
use crate::trouble::Trouble;

/// The model makes a picture half as large five times.
const STEP: usize = 32;
/// The largest part that it looks at.
const TILE: usize = 1280;

pub struct Finder {
    net: Net,
}

impl Finder {
    pub fn new(net: Net) -> Self {
        Self { net }
    }

    /// From top to bottom. What the model says about the parts of a picture comes together before anybody looks for
    /// lines, so no line ends where two parts meet.
    pub fn lines(&self, picture: &Pixels, waiting: &Waiting<'_>) -> Result<Vec<Area>, Trouble> {
        let mut map = Map::new(picture.width, picture.height);
        for tile in tiles(map.width, map.height, TILE, STEP) {
            waiting.check()?;
            let part = picture.part(tile.area, tile.area.width as usize, tile.area.height as usize);
            let (width, height) = (part.width.next_multiple_of(STEP), part.height.next_multiple_of(STEP));
            let (shape, values) = self.net.run([1, 3, height, width], numbers(&part, width, height))?;
            if shape != [1, 1, height, width] {
                return Err(Trouble::Failed(format!("the model that finds lines answers with {shape:?}")));
            }
            map.take(&tile, &values, width);
        }
        Ok(map.boxes())
    }
}

/// One plane each for blue, green and red, with the average of many pictures taken away. The last pixels go on where
/// the model wants more than there are.
fn numbers(part: &Pixels, width: usize, height: usize) -> Vec<f32> {
    const AVERAGE: [f32; 3] = [0.485, 0.456, 0.406];
    const DEVIATION: [f32; 3] = [0.229, 0.224, 0.225];
    let mut numbers = Vec::with_capacity(3 * width * height);
    for channel in 0..3 {
        let table: [f32; 256] =
            std::array::from_fn(|color| (color as f32 / 255.0 - AVERAGE[channel]) / DEVIATION[channel]);
        for y in 0..height {
            let row = part.row(y.min(part.height - 1));
            numbers.extend(row.chunks_exact(4).map(|pixel| table[usize::from(pixel[channel])]));
            let last = table[usize::from(row[row.len() - 4 + channel])];
            numbers.resize(numbers.len() + width - part.width, last);
        }
    }
    numbers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::testing::drawn;

    #[test]
    fn the_last_pixels_go_on() {
        let numbers = numbers(&drawn(&["#.", ".#"]), 4, 3);
        assert_eq!(numbers.len(), 3 * 4 * 3);
        let dark = (20.0 / 255.0 - 0.485) / 0.229;
        let is_dark: Vec<bool> = numbers[..12].iter().map(|number| number - dark < 0.01).collect();
        let row = |letters: &str| letters.chars().map(|letter| letter == '#').collect::<Vec<_>>();
        assert_eq!(is_dark, [row("#..."), row(".###"), row(".###")].concat());
    }
}
