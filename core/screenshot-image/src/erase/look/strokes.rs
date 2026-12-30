//! How thick strokes are, in pixels, from how much of each pixel they cover.

/// Pixels with less ink end a stroke, and only those with more count.
const FAINT: f32 = 0.2;
const DARK: f32 = 0.4;

/// The part of the ink that is in strokes thinner than the usual one. Less than half, because where strokes meet they
/// seem to be thicker.
const USUAL: f64 = 0.4;

/// The thickness most strokes have: at each pixel that of the shorter of the two lines across and down through it.
pub(super) fn usual_thickness(shares: &[f32], width: usize) -> f64 {
    let height = shares.len() / width;
    let mut shorter = vec![f32::INFINITY; shares.len()];
    for y in 0..height {
        measure(shares, &mut shorter, y * width, 1, width);
    }
    for x in 0..width {
        measure(shares, &mut shorter, x, width, height);
    }
    let mut strokes: Vec<(f32, f32)> =
        shorter.into_iter().zip(shares.iter().copied()).filter(|(_, share)| *share > DARK).collect();
    strokes.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let ink: f64 = strokes.iter().map(|(_, share)| f64::from(*share)).sum();
    let mut thinner = 0.0;
    let usual = strokes.iter().find(|(_, share)| {
        thinner += f64::from(*share);
        thinner >= USUAL * ink
    });
    usual.map_or(0.0, |(thickness, _)| f64::from(*thickness))
}

/// Notes for every pixel of a row or a column how long the line of ink through it is, if that is less than before.
fn measure(shares: &[f32], shorter: &mut [f32], start: usize, step: usize, count: usize) {
    let mut place = 0;
    while place < count {
        let first = place;
        let mut length = 0.0;
        while place < count && shares[start + place * step] > FAINT {
            length += shares[start + place * step];
            place += 1;
        }
        for place in first..place {
            let shortest = &mut shorter[start + place * step];
            *shortest = shortest.min(length);
        }
        place += 1;
    }
}

/// The mean thickness: the area of all strokes compared with the length of their edges. Unlike the usual one it works
/// where strokes are close together.
pub(super) fn mean_thickness(shares: &[f32], width: usize) -> f64 {
    let (mut area, mut edges) = (0.0_f64, 0.0_f64);
    for (upper, lower) in shares.chunks_exact(width).zip(shares.chunks_exact(width).skip(1)) {
        for (upper, lower) in upper.windows(2).zip(lower.windows(2)) {
            area += f64::from(upper[0]);
            let across = f64::from(upper[1] + lower[1] - upper[0] - lower[0]) / 2.0;
            let down = f64::from(lower[0] + lower[1] - upper[0] - upper[1]) / 2.0;
            edges += across.hypot(down);
        }
    }
    let thickness = 2.0 * area / edges.max(1e-6);
    // Smooth edges of thin strokes run into each other, which makes them seem thicker.
    if thickness >= 2.12 { thickness - 0.12 } else { (2.0 - (2.12 - thickness) * 1.37).max(0.3) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 60;

    /// Upright strokes at a distance of 12 pixels, each of them `thickness` wide and `shift` to the right of a pixel.
    fn strokes(thickness: f32, shift: f32) -> Vec<f32> {
        let row: Vec<f32> = (0..WIDTH)
            .map(|x| {
                let (x, start) = ((x % 12) as f32, 4.0 + shift);
                ((x + 1.0).min(start + thickness) - x.max(start)).clamp(0.0, 1.0)
            })
            .collect();
        (0..40).flat_map(|y| if (5..35).contains(&y) { row.clone() } else { vec![0.0; WIDTH] }).collect()
    }

    #[test]
    fn measures_strokes_between_pixels() {
        for thickness in [2.0, 2.6, 3.4, 5.0] {
            for shift in [0.0, 0.3, 0.5] {
                let strokes = strokes(thickness, shift);
                let (usual, mean) = (usual_thickness(&strokes, WIDTH), mean_thickness(&strokes, WIDTH));
                assert!((usual - f64::from(thickness)).abs() < 0.25, "{usual} for {thickness} at {shift}");
                // The ends of the strokes make them seem a little thinner.
                assert!((mean - f64::from(thickness)).abs() < 0.9, "{mean} for {thickness} at {shift}");
            }
        }
    }

    #[test]
    fn nothing_has_no_thickness() {
        assert_eq!(usual_thickness(&[0.0; 100], 10), 0.0);
        assert!(mean_thickness(&[0.0; 100], 10) < 1.0);
    }
}
