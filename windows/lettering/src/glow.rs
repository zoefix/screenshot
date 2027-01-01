//! Soft light or a soft shadow behind letters that are on a photo, so that they can be read wherever it is about as
//! light as they are.

use screenshot_image::Pixel;

/// How much of the photo it hides at most.
const STRENGTH: f32 = 0.7;
/// Thin strokes spread over so many pixels would hardly be seen without this.
const GAIN: f32 = 1.6;
/// So often every pixel gets the mean of its neighbors. Three times look as soft as light does.
const ROUNDS: usize = 3;

/// How far it goes beyond the letters, in pixels.
pub(crate) fn reach(scale: f64) -> i32 {
    radius(scale) as i32 * ROUNDS as i32
}

/// The distance over which pixels are mixed in each round. This is as soft as a shadow of two and a half points on a
/// Mac.
fn radius(scale: f64) -> usize {
    (scale.round() as usize).max(1)
}

/// A pixel for every letter pixel, white or black and premultiplied. `width` is that of a row.
pub(crate) fn behind(letters: &[Pixel], width: usize, scale: f64, is_white: bool) -> Vec<Pixel> {
    let mut shares: Vec<f32> = letters.iter().map(|pixel| f32::from(pixel[3]) / 255.0).collect();
    for _ in 0..ROUNDS {
        shares = softened(&shares, width, radius(scale), false);
        shares = softened(&shares, width, radius(scale), true);
    }
    let pixel = |share: f32| {
        let level = ((GAIN * share).min(1.0) * STRENGTH * 255.0).round() as u8;
        let color = if is_white { level } else { 0 };
        [color, color, color, level]
    };
    shares.into_iter().map(pixel).collect()
}

/// The mean of each value and its neighbors in the same row or column. Beyond the edges there is nothing.
fn softened(values: &[f32], width: usize, radius: usize, is_column: bool) -> Vec<f32> {
    let height = values.len() / width.max(1);
    let share = 1.0 / (2 * radius + 1) as f32;
    let mean = |x: usize, y: usize| {
        let (place, count) = if is_column { (y, height) } else { (x, width) };
        let near = place.saturating_sub(radius)..(place + radius + 1).min(count);
        let value = |other: usize| values[if is_column { other * width + x } else { y * width + other }];
        near.map(value).sum::<f32>() * share
    };
    (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| mean(x, y)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_gets_weaker_with_the_distance() {
        const WIDTH: usize = 31;
        // A stroke of two pixels from top to bottom, on nothing.
        let letters: Vec<Pixel> =
            (0..WIDTH * 20).map(|index| if (15..17).contains(&(index % WIDTH)) { [255; 4] } else { [0; 4] }).collect();
        let light = behind(&letters, WIDTH, 2.0, true);
        let row: Vec<u8> = light[10 * WIDTH..11 * WIDTH].iter().map(|pixel| pixel[3]).collect();
        assert!(row[16] > 60 && row[16] <= 179 && row[16].abs_diff(row[15]) <= 1, "{row:?}");
        assert!(row[16..23].windows(2).all(|pair| pair[1] < pair[0]), "{row:?}");
        assert!(row[17 + reach(2.0) as usize..].iter().all(|level| *level == 0), "{row:?}");
        assert!(light.iter().all(|[blue, green, red, level]| blue == level && green == level && red == level));
        assert!(behind(&letters, WIDTH, 2.0, false).iter().all(|pixel| pixel[..3] == [0; 3]));
    }

    #[test]
    fn nothing_has_no_light() {
        assert!(behind(&[], 0, 1.0, true).is_empty());
        assert_eq!(behind(&[[0; 4]; 6], 3, 1.0, true), [[0; 4]; 6]);
    }
}
