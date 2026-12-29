//! Draws over an area, and enlarges averages to its size without a visible seam.

use super::field::Field;
use super::{Area, Color, SHARE};
use crate::image::ImageMut;
use crate::parallel;
use crate::pixel::Pixel;

/// Rows a thread takes at a time.
const BAND: usize = 64;

/// Overwrites every pixel of the area, on several threads. `start` makes for each of them what fills a row, given its
/// position in the area.
pub(super) fn overwrite<F: FnMut(usize, &mut [Pixel])>(
    image: &mut ImageMut<'_>,
    area: &Area,
    start: impl Fn() -> F + Sync,
) {
    let stride = image.stride();
    let columns = area.columns.start * size_of::<Pixel>()..area.columns.end * size_of::<Pixel>();
    let workers = parallel::workers(area.columns.len() * area.rows.len(), SHARE);
    let bands = image.rows_mut(area.rows.clone()).chunks_mut(stride.saturating_mul(BAND)).enumerate();
    parallel::for_each(workers, bands, || {
        let (mut fill, columns) = (start(), columns.clone());
        move |(band, rows): (usize, &mut [u8])| {
            for (index, row) in rows.chunks_mut(stride).enumerate() {
                fill(band * BAND + index, row[columns.clone()].as_chunks_mut().0);
            }
        }
    });
}

/// The four cells around a pixel and their weights: a cubic B-spline, which is as soft as the blur itself.
#[derive(Debug, Clone, Copy)]
pub(super) struct Spline {
    /// Counted from two cells before the first one.
    first: usize,
    weights: [f32; 4],
}

impl Spline {
    fn new(position: usize, cells: usize, length: usize) -> Self {
        // In cells, from the middle of the first one.
        let place = (position as f64 + 0.5) * cells as f64 / length as f64 - 0.5;
        let after = (place - place.floor()) as f32;
        let before = 1.0 - after;
        let outer = |distance: f32| distance * distance * distance / 6.0;
        let inner = |distance: f32| (3.0 * distance - 6.0) * distance * distance / 6.0 + 2.0 / 3.0;
        Self {
            first: (place.floor() + 1.0) as usize,
            weights: [outer(before), inner(after), inner(before), outer(after)],
        }
    }
}

/// Enlarges a field to an area, row by row.
pub(super) struct Enlarger<'a> {
    field: &'a Field,
    height: usize,
    /// For each column of the area.
    splines: &'a [Spline],
    /// Rows of cells at the width of the area. Four of them make a row of pixels, and those of the next row are mostly
    /// the same.
    lines: [Vec<Color>; 4],
    held: [usize; 4],
    /// A row of cells, the first and the last one repeated twice.
    cells: Vec<Color>,
}

impl<'a> Enlarger<'a> {
    pub(super) fn splines(cells: usize, width: usize) -> Vec<Spline> {
        (0..width).map(|x| Spline::new(x, cells, width)).collect()
    }

    pub(super) fn new(field: &'a Field, splines: &'a [Spline], height: usize) -> Self {
        Self {
            field,
            height,
            splines,
            lines: std::array::from_fn(|_| vec![[0.0; 4]; splines.len()]),
            held: [usize::MAX; 4],
            cells: Vec::with_capacity(field.columns + 4),
        }
    }

    pub(super) fn draw(&mut self, y: usize, out: &mut [Pixel]) {
        let Spline { first, weights: [first_weight, second_weight, third_weight, fourth_weight] } =
            Spline::new(y, self.field.rows, self.height);
        for row in first..first + 4 {
            self.hold(row);
        }
        let lines: [&[Color]; 4] = std::array::from_fn(|index| self.lines[(first + index) % 4].as_slice());
        let [one, two, three, four] = lines;
        for ((((pixel, one), two), three), four) in out.iter_mut().zip(one).zip(two).zip(three).zip(four) {
            *pixel = std::array::from_fn(|channel| {
                let upper = first_weight * one[channel] + second_weight * two[channel];
                let lower = third_weight * three[channel] + fourth_weight * four[channel];
                (upper + lower + 0.5) as u8
            });
        }
    }

    /// Enlarges a row of cells, counted like in `Spline`, unless it is there already.
    fn hold(&mut self, row: usize) {
        if self.held[row % 4] == row {
            return;
        }
        self.held[row % 4] = row;
        let columns = self.field.columns;
        let row_of_field = row.saturating_sub(2).min(self.field.rows - 1);
        let colors = &self.field.colors[row_of_field * columns..][..columns];
        self.cells.clear();
        self.cells.extend([colors[0]; 2]);
        self.cells.extend_from_slice(colors);
        self.cells.extend([colors[columns - 1]; 2]);
        for (color, spline) in self.lines[row % 4].iter_mut().zip(self.splines) {
            *color = [0.0; 4];
            for (cell, weight) in self.cells[spline.first..spline.first + 4].iter().zip(spline.weights) {
                for (channel, value) in color.iter_mut().zip(cell) {
                    *channel += weight * value;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_weights_of_a_spline_add_up_to_one() {
        for (cells, length) in [(1, 1), (1, 50), (7, 100), (30, 401), (9, 9)] {
            for position in 0..length {
                let spline = Spline::new(position, cells, length);
                assert!(spline.first <= cells, "{spline:?}");
                assert!((spline.weights.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{spline:?}");
                assert!(spline.weights.iter().all(|&weight| (0.0..0.7).contains(&weight)), "{spline:?}");
            }
        }
    }

    #[test]
    fn a_spline_lies_in_the_middle_between_its_cells() {
        // The third of four cells of 10 pixels, right between its middle and that of the fourth.
        let spline = Spline::new(29, 4, 40);
        assert_eq!(spline.first, 3);
        let [first, second, third, fourth] = spline.weights;
        assert!((second - third).abs() < 0.1 && (first - fourth).abs() < 0.1);
        assert!(second > first && third > fourth);
    }
}
