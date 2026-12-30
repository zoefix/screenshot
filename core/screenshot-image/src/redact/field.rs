//! Averages over the cells of a grid: all that is left of the pixels before anything is drawn over them.

use super::{Area, Color, SHARE};
use crate::image::ImageMut;
use crate::parallel;

/// Standard deviations of the Gaussian that are kept.
const SUPPORT: f64 = 3.0;

#[derive(Debug, Clone)]
pub(super) struct Field {
    pub colors: Vec<Color>,
    pub columns: usize,
    pub rows: usize,
    /// The width and the height of a cell in pixels.
    cell: (f64, f64),
}

impl Field {
    /// Divides the area into cells of about `side` pixels and averages each of them.
    pub(super) fn average(image: &ImageMut<'_>, area: &Area, side: f64) -> Self {
        let (width, height) = (area.columns.len(), area.rows.len());
        let (columns, rows) = (parts(width, side), parts(height, side));
        let edges: Vec<usize> = (0..=columns).map(|column| boundary(column, columns, width)).collect();
        let edges = edges.as_slice();
        let mut colors = vec![[0.0; 4]; columns * rows];
        let workers = parallel::workers(width * height, SHARE);
        parallel::for_each(workers, colors.chunks_mut(columns).enumerate(), || {
            let mut sums = vec![[0_u32; 4]; columns];
            move |(row, colors): (usize, &mut [Color])| {
                sums.fill([0; 4]);
                let (first, end) = (boundary(row, rows, height), boundary(row + 1, rows, height));
                for y in first..end {
                    let pixels = &image.row(area.rows.start + y)[area.columns.clone()];
                    for (sum, edge) in sums.iter_mut().zip(edges.windows(2)) {
                        for pixel in &pixels[edge[0]..edge[1]] {
                            for (sum, channel) in sum.iter_mut().zip(pixel) {
                                *sum += u32::from(*channel);
                            }
                        }
                    }
                }
                for ((color, sum), edge) in colors.iter_mut().zip(&sums).zip(edges.windows(2)) {
                    let count = ((edge[1] - edge[0]) * (end - first)) as f64;
                    *color = sum.map(|sum| (f64::from(sum) / count) as f32);
                }
            }
        });
        let cell = (width as f64 / columns as f64, height as f64 / rows as f64);
        Self { colors, columns, rows, cell }
    }

    /// The same field after a Gaussian with a standard deviation of `sigma` pixels. The area is all there is: weights
    /// that would fall outside of it are left out.
    pub(super) fn blurred(&self, sigma: f64) -> Self {
        let (across, down) = (weights(sigma / self.cell.0), weights(sigma / self.cell.1));
        let sideways: Vec<Color> = (0..self.colors.len())
            .map(|index| {
                let start = index - index % self.columns;
                mix(&across, index - start, self.columns, |column| self.colors[start + column])
            })
            .collect();
        let colors = (0..self.colors.len())
            .map(|index| {
                let (row, column) = (index / self.columns, index % self.columns);
                mix(&down, row, self.rows, |row| sideways[row * self.columns + column])
            })
            .collect();
        Self { colors, ..*self }
    }

    /// How far the cells are from those of a smoother field, as the root of the mean square.
    pub(super) fn contrast(&self, smooth: &Self) -> Color {
        let mut sums = [0.0_f64; 4];
        for (color, smooth) in self.colors.iter().zip(&smooth.colors) {
            for ((sum, value), smooth) in sums.iter_mut().zip(color).zip(smooth) {
                *sum += f64::from(value - smooth).powi(2);
            }
        }
        sums.map(|sum| (sum / self.colors.len() as f64).sqrt() as f32)
    }

    /// The cell at a place in the area, or the closest one.
    pub(super) fn color(&self, x: f64, y: f64) -> Color {
        let (column, row) = ((x / self.cell.0) as usize, (y / self.cell.1) as usize);
        self.colors[row.min(self.rows - 1) * self.columns + column.min(self.columns - 1)]
    }
}

/// How many parts of about this size a length has: at least one, and none without a pixel.
pub(super) fn parts(length: usize, size: f64) -> usize {
    ((length as f64 / size).round() as usize).clamp(1, length)
}

/// Where a part of an evenly divided length begins.
pub(super) fn boundary(part: usize, parts: usize, length: usize) -> usize {
    part * length / parts
}

/// The part of an evenly divided length that a position belongs to.
pub(super) fn part_at(position: usize, parts: usize, length: usize) -> usize {
    ((position + 1) * parts - 1) / length
}

/// The upper half of a Gaussian, its middle first.
fn weights(sigma: f64) -> Vec<f32> {
    let reach = (sigma * SUPPORT).ceil() as usize;
    (0..=reach).map(|distance| (-0.5 * (distance as f64 / sigma).powi(2)).exp() as f32).collect()
}

/// The average of the values around `index`, weighted by their distance.
fn mix(weights: &[f32], index: usize, count: usize, value: impl Fn(usize) -> Color) -> Color {
    let (mut sum, mut total) = ([0.0; 4], 0.0);
    for place in index.saturating_sub(weights.len() - 1)..count.min(index + weights.len()) {
        let weight = weights[place.abs_diff(index)];
        total += weight;
        for (sum, channel) in sum.iter_mut().zip(value(place)) {
            *sum += weight * channel;
        }
    }
    sum.map(|sum| sum / total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(columns: usize, rows: usize, colors: Vec<Color>) -> Field {
        Field { colors, columns, rows, cell: (4.0, 4.0) }
    }

    #[test]
    fn divides_a_length_without_gaps() {
        for (length, size) in [(1, 9.0), (7, 2.0), (100, 13.4), (640, 24.0), (3, 0.01)] {
            let parts = parts(length, size);
            assert_eq!(boundary(0, parts, length), 0);
            assert_eq!(boundary(parts, parts, length), length);
            for position in 0..length {
                let part = part_at(position, parts, length);
                assert!((boundary(part, parts, length)..boundary(part + 1, parts, length)).contains(&position));
            }
        }
    }

    #[test]
    fn averages_only_the_area() {
        let mut data = vec![200; 12 * 8 * 4];
        let area = Area { columns: 2..10, rows: 1..7 };
        for y in area.rows.clone() {
            for x in area.columns.clone() {
                let level = if x < 6 { 10 } else { 30 };
                data[(y * 12 + x) * 4..][..4].copy_from_slice(&[level, level, level, 255]);
            }
        }
        let image = ImageMut::new(&mut data, 12, 8, 48).unwrap();
        let field = Field::average(&image, &area, 4.0);
        assert_eq!((field.columns, field.rows), (2, 2));
        assert_eq!(field.colors[0], [10.0, 10.0, 10.0, 255.0]);
        assert_eq!(field.colors[3], [30.0, 30.0, 30.0, 255.0]);
        assert_eq!(field.color(-3.0, 100.0), field.colors[2]);
    }

    #[test]
    fn blurring_keeps_a_flat_field_and_softens_an_edge() {
        let flat = field(5, 4, vec![[80.0, 90.0, 100.0, 255.0]; 20]);
        for color in flat.blurred(20.0).colors {
            assert!(color.iter().zip([80.0, 90.0, 100.0, 255.0]).all(|(a, b)| (a - b).abs() < 0.001));
        }
        let edge = field(10, 1, (0..10).map(|column| [if column < 5 { 0.0 } else { 255.0 }; 4]).collect());
        let blurred = edge.blurred(8.0);
        let levels: Vec<f32> = blurred.colors.iter().map(|color| color[0]).collect();
        assert!(levels.is_sorted());
        assert!((levels[4] + levels[5] - 255.0).abs() < 0.01, "{levels:?} is not symmetric");
        assert!(levels[4] > 60.0);
        assert!(edge.contrast(&blurred)[0] > 20.0);
        assert_eq!(flat.contrast(&flat), [0.0; 4]);
    }
}
