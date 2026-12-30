//! Closes holes with colors that change as little as possible between what is around them.

use crate::pixel::Pixel;

/// Blue, green, red and alpha from 0 to 255.
pub(super) type Color = [f32; 4];

/// How often the colors are evened out at every size.
const ROUNDS: usize = 5;

pub(super) fn color(pixel: Pixel) -> Color {
    pixel.map(f32::from)
}

pub(super) fn brightness(pixel: &Pixel) -> f32 {
    let [blue, green, red, _] = pixel.map(f32::from);
    (blue + green + red) / 3.0
}

/// The closest pixel, which stays premultiplied.
pub(super) fn rounded(color: &Color) -> Pixel {
    let [blue, green, red, alpha] = color.map(|channel| (channel + 0.5) as u8);
    [blue.min(alpha), green.min(alpha), red.min(alpha), alpha]
}

/// The largest difference in any channel.
pub(super) fn distance(a: &Color, b: &Color) -> f32 {
    a.iter().zip(b).fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()))
}

/// Fills the holes. What is in them before has no influence. Without anything around them they become empty.
pub(super) fn close(colors: &mut [Color], holes: &[bool], width: usize) {
    if !holes.contains(&true) {
        return;
    }
    if width == 1 || holes.len() == width {
        let known = colors.iter().zip(holes).filter(|(_, is_hole)| !**is_hole).map(|(color, _)| *color);
        let mean = mean(known).unwrap_or_default();
        for (color, _) in colors.iter_mut().zip(holes).filter(|(_, is_hole)| **is_hole) {
            *color = mean;
        }
        return;
    }
    let (mut small, small_holes, small_width) = halved(colors, holes, width);
    close(&mut small, &small_holes, small_width);
    enlarge(&small, small_width, colors, holes, width);
    even_out(colors, holes, width, ROUNDS);
}

/// The mean of some colors, or none.
pub(super) fn mean(colors: impl Iterator<Item = Color>) -> Option<Color> {
    let (mut sum, mut count) = ([0.0_f64; 4], 0.0);
    for color in colors {
        for (sum, channel) in sum.iter_mut().zip(color) {
            *sum += f64::from(channel);
        }
        count += 1.0;
    }
    (count > 0.0).then(|| sum.map(|sum| (sum / count) as f32))
}

/// Half the size. Of four pixels only the known ones count, and without any the result is a hole. Returns the colors,
/// the holes and the width.
pub(super) fn halved(colors: &[Color], holes: &[bool], width: usize) -> (Vec<Color>, Vec<bool>, usize) {
    let (columns, rows) = (width.div_ceil(2), (colors.len() / width).div_ceil(2));
    let (mut small, mut small_holes) = (Vec::with_capacity(columns * rows), Vec::with_capacity(columns * rows));
    for (colors, holes) in colors.chunks(2 * width).zip(holes.chunks(2 * width)) {
        for x in (0..width).step_by(2) {
            let (mut sum, mut count) = ([0.0_f32; 4], 0.0_f32);
            for (colors, holes) in colors.chunks_exact(width).zip(holes.chunks_exact(width)) {
                let end = width.min(x + 2);
                for (color, _) in colors[x..end].iter().zip(&holes[x..end]).filter(|(_, is_hole)| !**is_hole) {
                    for (sum, channel) in sum.iter_mut().zip(color) {
                        *sum += channel;
                    }
                    count += 1.0;
                }
            }
            small.push(if count > 0.0 { sum.map(|sum| sum / count) } else { [0.0; 4] });
            small_holes.push(count == 0.0);
        }
    }
    (small, small_holes, columns)
}

/// Fills the holes with what is there at half the size, as evenly as possible.
pub(super) fn enlarge(small: &[Color], small_width: usize, colors: &mut [Color], holes: &[bool], width: usize) {
    let small_height = small.len() / small_width;
    // The two rows or columns around a place, and the share of the second one.
    let split = |place: usize, limit: usize| {
        let position = ((place as f32 - 0.5) / 2.0).clamp(0.0, (limit - 1) as f32);
        let first = position as usize;
        (first, (first + 1).min(limit - 1), position - first as f32)
    };
    for (y, (colors, holes)) in colors.chunks_exact_mut(width).zip(holes.chunks_exact(width)).enumerate() {
        let (above, below, down) = split(y, small_height);
        let rows = [&small[above * small_width..][..small_width], &small[below * small_width..][..small_width]];
        for (x, (color, _)) in colors.iter_mut().zip(holes).enumerate().filter(|(_, (_, is_hole))| **is_hole) {
            let (left, right, across) = split(x, small_width);
            let [upper, lower] = rows.map(|row| mixed(&row[left], &row[right], across));
            *color = mixed(&upper, &lower, down);
        }
    }
}

/// A color between two others. `share` is that of the second one.
pub(super) fn mixed(first: &Color, second: &Color, share: f32) -> Color {
    std::array::from_fn(|channel| first[channel] + (second[channel] - first[channel]) * share)
}

/// Every pixel in a hole becomes the mean of those beside, above and below it, one after the other.
pub(super) fn even_out(colors: &mut [Color], holes: &[bool], width: usize, rounds: usize) {
    for _ in 0..rounds {
        for index in (0..colors.len()).filter(|&index| holes[index]) {
            let x = index % width;
            let neighbors = [
                (x > 0).then(|| index - 1),
                (x + 1 < width).then_some(index + 1),
                index.checked_sub(width),
                Some(index + width).filter(|&below| below < colors.len()),
            ];
            let (mut sum, mut count) = ([0.0_f32; 4], 0.0_f32);
            for neighbor in neighbors.into_iter().flatten() {
                for (sum, channel) in sum.iter_mut().zip(colors[neighbor]) {
                    *sum += channel;
                }
                count += 1.0;
            }
            colors[index] = sum.map(|sum| sum / count.max(1.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_in_an_even_slope_disappears() {
        let (width, height) = (40, 24);
        let slope = |index: usize| {
            let (x, y) = ((index % width) as f32, (index / width) as f32);
            [2.0 * x + y, 100.0 - x, 3.0 * y, 255.0]
        };
        let is_hole = |index: usize| (10..18).contains(&(index % width)) && (6..16).contains(&(index / width));
        let holes: Vec<bool> = (0..width * height).map(is_hole).collect();
        let mut colors: Vec<Color> =
            (0..width * height).map(|index| if is_hole(index) { [999.0; 4] } else { slope(index) }).collect();
        close(&mut colors, &holes, width);
        for (index, color) in colors.iter().enumerate() {
            assert!(distance(color, &slope(index)) < 1.5, "{color:?} at {}, {}", index % width, index / width);
            assert!(is_hole(index) || *color == slope(index));
        }
    }

    #[test]
    fn stays_calm_without_anything_to_go_by() {
        for (width, height) in [(1, 1), (1, 9), (9, 1), (5, 7)] {
            let mut colors = vec![[7.0; 4]; width * height];
            close(&mut colors, &vec![true; width * height], width);
            assert_eq!(colors, vec![[0.0; 4]; width * height]);
        }
        let mut colors = [[7.0; 4], [9.0; 4], [80.0; 4]];
        close(&mut colors, &[false, false, true], 3);
        assert_eq!(colors[2], [8.0; 4]);
    }

    #[test]
    fn halves_what_is_known() {
        let colors: Vec<Color> = (0..15).map(|level| [level as f32; 4]).collect();
        let mut holes = [false; 15];
        for index in [0, 1, 5, 6, 2] {
            holes[index] = true;
        }
        let (small, small_holes, width) = halved(&colors, &holes, 5);
        assert_eq!((width, small.len()), (3, 6));
        assert_eq!(small_holes, [true, false, false, false, false, false]);
        assert_eq!(small.iter().map(|color| color[0]).collect::<Vec<f32>>(), [0.0, 6.0, 6.5, 10.5, 12.5, 14.0]);
    }

    #[test]
    fn rounds_to_a_valid_pixel() {
        assert_eq!(rounded(&[12.4, 12.5, 300.0, 255.0]), [12, 13, 255, 255]);
        assert_eq!(rounded(&[-3.0, 90.0, 20.0, 40.2]), [0, 40, 20, 40]);
    }
}
