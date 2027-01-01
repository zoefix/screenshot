//! Draws the window of the camera: a circle or a square with round corners, a light border around it, and a soft
//! shadow. All pixels are blue, green, red and how much they cover, and the colors are multiplied by that already.

use screenshot_settings::CameraShape;

/// In points.
const BORDER: f64 = 3.0;
/// The corners of the square, compared with its side.
const ROUNDNESS: f64 = 0.23;
/// How far the shadow reaches, and how far it lies below the shape, in points.
const REACH: f64 = 22.0;
const DEPTH: f64 = 5.0;
/// How dark it is where it begins.
const DARKNESS: f64 = 0.38;
/// Behind the symbol, when there is no picture.
const GROUND: [u8; 3] = [44, 42, 42];

/// A shape in a square with this side, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub shape: CameraShape,
    pub side: u32,
    /// Pixels for each point.
    pub scale: f64,
}

/// What to show without a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    /// The camera is getting ready.
    Camera,
    /// It has nothing to show.
    CrossedOut,
}

impl Outline {
    /// How far a place is from the edge. Less than 0 is inside.
    fn distance(&self, x: f64, y: f64) -> f64 {
        let half = f64::from(self.side) / 2.0;
        let radius = half * if self.shape == CameraShape::Circle { 1.0 } else { 2.0 * ROUNDNESS };
        rounded(x - half, y - half, half, half, radius)
    }

    /// From one edge of the window with the shadow to the shape, in pixels.
    pub fn room(&self) -> u32 {
        ((REACH + DEPTH) * self.scale).ceil() as u32
    }

    /// The shadow alone, in a square that has room for it on every side.
    pub fn shadow(&self) -> Vec<u8> {
        let (room, side) = (f64::from(self.room()), self.side + 2 * self.room());
        let (reach, depth) = (REACH * self.scale, DEPTH * self.scale);
        let pixel = |x: u32, y: u32| {
            let (x, y) = (f64::from(x) + 0.5 - room, f64::from(y) + 0.5 - room);
            // Nothing of it is to be seen through the shape, whose edge lets a little through.
            let inside = (-1.0 - self.distance(x, y)).clamp(0.0, 1.0);
            let near = (1.0 - (self.distance(x, y - depth) / reach).clamp(0.0, 1.0)).powi(2);
            [0, 0, 0, (near * DARKNESS * (1.0 - inside) * 255.0).round() as u8]
        };
        (0..side).flat_map(|y| (0..side).flat_map(move |x| pixel(x, y))).collect()
    }
}

/// How far a place is from the edge of a rectangle with round corners whose middle is at 0.
fn rounded(x: f64, y: f64, half_width: f64, half_height: f64, radius: f64) -> f64 {
    let (x, y) = (x.abs() - half_width + radius, y.abs() - half_height + radius);
    x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - radius
}

/// How much of each pixel is covered, and how much of that is the picture and not the border. Stays the same as long as
/// the window has its size.
#[derive(Debug)]
pub struct Mask {
    pub outline: Outline,
    covered: Vec<(u8, u8)>,
}

impl Mask {
    pub fn new(outline: Outline) -> Self {
        let border = (BORDER * outline.scale).min(f64::from(outline.side) / 8.0);
        let side = 0..outline.side;
        let cover = |distance: f64| ((0.5 - distance).clamp(0.0, 1.0) * 255.0).round() as u8;
        let pixel = |x: u32, y: u32| {
            let distance = outline.distance(f64::from(x) + 0.5, f64::from(y) + 0.5);
            (cover(distance), cover(distance + border))
        };
        let covered = side.clone().flat_map(|y| side.clone().map(move |x| pixel(x, y))).collect();
        Self { outline, covered }
    }

    /// Puts the border around a picture that fills the whole square, and cuts it out. All of it covers as much as
    /// `opacity` says, from 0 to 1.
    pub fn cut(&self, picture: &[u8], opacity: f64, target: &mut [u8]) {
        let opacity = (opacity.clamp(0.0, 1.0) * 256.0) as u32;
        let pixels = picture.as_chunks::<4>().0.iter().zip(target.as_chunks_mut::<4>().0);
        for ((pixel, out), (outer, inner)) in pixels.zip(&self.covered) {
            let (outer, inner) = (u32::from(*outer) * opacity / 256, u32::from(*inner));
            let part = |value: u8| {
                let value = (u32::from(value) * inner + 255 * (255 - inner) + 127) / 255;
                ((value * outer + 127) / 255) as u8
            };
            *out = [part(pixel[0]), part(pixel[1]), part(pixel[2]), outer as u8];
        }
    }
}

/// What the whole square shows without a picture of the camera.
pub fn symbol(symbol: Symbol, side: u32) -> Vec<u8> {
    let unit = f64::from(side);
    let pixel = |x: u32, y: u32| {
        // The middle is at 0, and the whole side is 1.
        let (x, y) = ((f64::from(x) + 0.5) / unit - 0.5, (f64::from(y) + 0.5) / unit - 0.5);
        let body = rounded(x + 0.045, y, 0.115, 0.085, 0.028);
        // The lens gets wider to the right, and its corners are round.
        let lens = (0.088 - x).max(x - 0.148).max(y.abs() - 0.02 - (x - 0.088) * 0.75) - 0.008;
        let mut light = body.min(lens);
        if symbol == Symbol::CrossedOut {
            // From the upper left to the lower right, with a gap on both sides.
            let (along, across) = ((x + y) / 2.0_f64.sqrt(), ((x - y) / 2.0_f64.sqrt()).abs());
            let line = (along.abs() - 0.16).max(0.0).hypot(across) - 0.011;
            light = light.max(0.016 - line).min(line);
        }
        let share = (0.5 - light * unit).clamp(0.0, 1.0) * 0.85;
        let mix = |ground: u8| (f64::from(ground) * (1.0 - share) + 255.0 * share).round() as u8;
        [mix(GROUND[0]), mix(GROUND[1]), mix(GROUND[2]), 255]
    };
    (0..side).flat_map(|y| (0..side).flat_map(move |x| pixel(x, y))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(shape: CameraShape, side: u32) -> Outline {
        Outline { shape, side, scale: 1.0 }
    }

    fn cut(shape: CameraShape, side: u32, opacity: f64) -> Vec<[u8; 4]> {
        let picture = [10, 20, 30, 255].repeat((side * side) as usize);
        let mut target = vec![7; picture.len()];
        Mask::new(outline(shape, side)).cut(&picture, opacity, &mut target);
        target.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn a_circle_has_a_light_border() {
        let pixels = cut(CameraShape::Circle, 100, 1.0);
        let pixel = |x: usize, y: usize| pixels[y * 100 + x];
        assert_eq!((pixel(0, 0), pixel(10, 10)), ([0; 4], [0; 4]));
        assert_eq!(pixel(50, 50), [10, 20, 30, 255]);
        // Three pixels wide, and then the picture begins.
        assert_eq!([pixel(1, 50), pixel(50, 1), pixel(98, 50)], [[255; 4]; 3]);
        assert_eq!([pixel(4, 50), pixel(95, 50)], [[10, 20, 30, 255]; 2]);
        // Colors never are more than what they cover.
        assert!(pixels.iter().all(|[blue, green, red, cover]| blue.max(green).max(red) <= cover));
        assert!(pixels.iter().any(|pixel| (1..255).contains(&pixel[3])));
    }

    #[test]
    fn a_square_has_round_corners() {
        let pixels = cut(CameraShape::Square, 100, 1.0);
        let pixel = |x: usize, y: usize| pixels[y * 100 + x];
        assert_eq!((pixel(0, 0), pixel(2, 2)), ([0; 4], [0; 4]));
        assert_eq!((pixel(1, 30), pixel(10, 10)), ([255; 4], [10, 20, 30, 255]));
    }

    #[test]
    fn everything_can_shine_through() {
        let pixels = cut(CameraShape::Square, 100, 0.5);
        assert_eq!(pixels[50 * 100 + 50], [5, 10, 15, 127]);
        assert!(cut(CameraShape::Square, 100, 0.0).iter().all(|pixel| *pixel == [0; 4]));
    }

    #[test]
    fn the_shadow_gets_lighter_to_the_outside() {
        let outline = outline(CameraShape::Circle, 100);
        let (room, side) = (outline.room() as usize, (100 + 2 * outline.room()) as usize);
        let shadow = outline.shadow();
        assert_eq!((room, shadow.len()), (27, side * side * 4));
        let dark = |x: usize, y: usize| shadow[(y * side + x) * 4 + 3];
        let middle = room + 50;
        let below: Vec<u8> = (room + 100..side).map(|y| dark(middle, y)).collect();
        assert!(below[0] > 60 && below.is_sorted_by(|one, next| one >= next) && below[26] < 2);
        // None of it lies behind the picture, and there is less of it above.
        assert!(dark(middle, middle) == 0 && dark(middle, room - 3) < dark(middle, room + 102));
        assert_eq!(dark(0, 0), 0);
    }

    #[test]
    fn symbols_lie_in_the_middle() {
        let light = |symbol_kind| {
            let pixels = symbol(symbol_kind, 200);
            move |x: usize, y: usize| pixels[(y * 200 + x) * 4]
        };
        let camera = light(Symbol::Camera);
        assert!(camera(90, 100) > 200 && camera(125, 100) > 200);
        assert!(camera(10, 10) == GROUND[0] && camera(114, 100) < 120 && camera(90, 60) == GROUND[0]);
        let crossed = light(Symbol::CrossedOut);
        assert!(crossed(100, 100) > 200 && crossed(80, 80) > 200 && crossed(100, 105) < 120);
    }
}
