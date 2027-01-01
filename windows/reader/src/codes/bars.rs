//! How high a bar code is. It is found in a single row, and goes on as far as the rows above and below look the same.

use std::ops::Range;

use screenshot_reading::Area;

use super::luma::Luma;

/// One pixel in so many may be another one in the next row.
const ALIKE: usize = 20;
/// Letters look like bars as well, but only for a few rows. A code has at least so many of them.
const LOWEST: usize = 10;
/// It is no more than so many times as wide as high.
const FLATTEST: usize = 12;

/// The whole code, or nothing when it is too low to be one.
pub fn area(luma: &Luma, columns: Range<usize>, row: usize) -> Option<Area> {
    if columns.is_empty() || columns.end > luma.width || row >= luma.height {
        return None;
    }
    let part = |y: usize| &luma.row(y)[columns.clone()];
    let (least, most) =
        part(row).iter().fold((u8::MAX, u8::MIN), |(least, most), &value| (least.min(value), most.max(value)));
    let middle = least.midpoint(most);
    let is_same = |&y: &usize| {
        let changes = part(y).iter().zip(part(row)).filter(|&(&a, &b)| (a > middle) != (b > middle)).count();
        changes * ALIKE <= columns.len()
    };
    let top = (0..row).rev().take_while(is_same).last().unwrap_or(row);
    let bottom = (row + 1..luma.height).take_while(is_same).last().unwrap_or(row) + 1;
    let (width, height) = (columns.len(), bottom - top);
    (height >= LOWEST && height * FLATTEST >= width).then_some(Area {
        x: columns.start as f32,
        y: top as f32,
        width: width as f32,
        height: height as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::testing::drawn;

    #[test]
    fn goes_as_far_as_the_rows_look_the_same() {
        let bars = "..##.#.###.#.##.#..#.#..";
        let empty = ".".repeat(bars.len());
        let mut rows = vec![empty.as_str(); 4];
        rows.extend(vec![bars; 14]);
        rows.extend(["..#.#.###.#.#.#.#.##.#..", empty.as_str()]);
        let picture = drawn(&rows);
        let luma = Luma::of(&picture, &(0..picture.width), &(0..picture.height));
        assert_eq!(area(&luma, 2..22, 9), Some(Area { x: 2.0, y: 4.0, width: 20.0, height: 14.0 }));
    }

    #[test]
    fn letters_are_no_bars() {
        let rows = ["........", ".#.#.##.", ".#.#.##.", ".#.#.##.", ".#.#.##.", ".#.#....", "........"];
        let picture = drawn(&rows);
        let luma = Luma::of(&picture, &(0..8), &(0..7));
        assert_eq!(area(&luma, 1..7, 3), None);
        assert_eq!(area(&luma, 1..70, 3), None);
        assert_eq!(area(&luma, 3..3, 3), None);
    }
}
