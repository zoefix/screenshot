//! The corner of Apple's continuous rounded rectangle, which leaves the straight edges more gently than a circle.

/// How far the curve reaches along each edge, as a multiple of the radius.
pub(super) const EXTENT: f64 = 1.528665;

/// The curve from its end on the top edge to its end on the left one, as cubics of `(x, y)`, for a radius of 1 and a
/// corner at the origin. It is symmetric about the diagonal.
const CURVES: [[(f64, f64); 4]; 3] = [
    [(1.528665, 0.0), (1.088490, 0.0), (0.868407, 0.0), (0.631494, 0.074911)],
    [(0.631494, 0.074911), (0.372824, 0.169060), (0.169060, 0.372824), (0.074911, 0.631494)],
    [(0.074911, 0.631494), (0.0, 0.868407), (0.0, 1.088490), (0.0, 1.528665)],
];

/// Sampled heights per row of pixels. Along a row the covered part is exact.
const STEPS: usize = 16;

/// How much of each pixel in the top left corner lies inside the shape: `size` × `size` values from 0 to 1.
pub(super) fn coverage(radius: f64, size: usize) -> Vec<f32> {
    let mut tile = vec![0.0; size * size];
    for y in 0..size {
        for step in 0..STEPS {
            let height = y as f64 + (step as f64 + 0.5) / STEPS as f64;
            let edge = edge(height / radius) * radius;
            // Below the diagonal the curve is steep enough for the sampling; the rest is the mirror image.
            for x in edge as usize..=y {
                tile[y * size + x] += ((x + 1) as f64 - edge).min(1.0) as f32 / STEPS as f32;
            }
        }
    }
    for y in 0..size {
        for x in y + 1..size {
            tile[y * size + x] = tile[x * size + y];
        }
    }
    tile
}

/// Where the shape begins at a height, for a radius of 1.
fn edge(height: f64) -> f64 {
    let Some(curve) = CURVES.iter().find(|curve| height < curve[3].1) else { return 0.0 };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..40 {
        let middle = (low + high) / 2.0;
        if cubic(curve.map(|point| point.1), middle) < height {
            low = middle;
        } else {
            high = middle;
        }
    }
    cubic(curve.map(|point| point.0), low)
}

fn cubic([a, b, c, d]: [f64; 4], t: f64) -> f64 {
    let s = 1.0 - t;
    s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_curve() {
        assert!((edge(0.0) - EXTENT).abs() < 1e-3);
        assert!((edge(0.074911) - 0.631494).abs() < 1e-6);
        assert!((edge(0.631494) - 0.074911).abs() < 1e-6);
        assert_eq!(edge(EXTENT), 0.0);
        // Where it crosses the diagonal, in the middle of the second cubic.
        let middle = 0.125 * (0.631494 + 0.074911) + 0.375 * (0.372824 + 0.169060);
        assert!((edge(middle) - middle).abs() < 1e-6);
    }

    #[test]
    fn covers_everything_but_the_corner() {
        let (radius, size) = (32.0, 49);
        let tile = coverage(radius, size);
        let at = |x: usize, y: usize| tile[y * size + x];
        assert_eq!(at(0, 0), 0.0);
        assert!(at(size - 1, size - 1) > 0.999);
        assert!(at(0, size - 1) > 0.99);
        for y in 0..size {
            for x in 0..size {
                assert!((0.0..=1.0001).contains(&at(x, y)));
                assert_eq!(at(x, y), at(y, x));
                assert!(x == 0 || at(x, y) >= at(x - 1, y));
            }
        }
        // A circle of this radius cuts away (1 - π/4) r²; the continuous corner is a little sharper at the diagonal
        // and reaches further along the edges.
        let cut: f64 = tile.iter().map(|&value| 1.0 - f64::from(value)).sum();
        let circle = (1.0 - std::f64::consts::FRAC_PI_4) * radius * radius;
        assert!((cut / circle - 1.0).abs() < 0.1, "{cut} against {circle}");
    }

    #[test]
    fn square_corners_need_no_tile() {
        assert!(coverage(0.0, 0).is_empty());
    }
}
