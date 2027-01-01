//! Letters drawn on all kinds of pages, and what is left of them.

use std::ops::Range;

use super::*;
use crate::image::Image;

const WHITE: Pixel = [255; 4];
const BLACK: Pixel = [0, 0, 0, 255];
const DARK: Pixel = [32, 30, 30, 255];
const GRAY: Pixel = [125, 120, 120, 255];

const TEXT: &str = "Hollo Aivon pEnl";

/// How much larger than the text a box is on the left, at the top, on the right and at the bottom.
const OFF: [[i32; 4]; 8] = [
    [0, 0, 0, 0],
    [3, 3, 3, 3],
    [-2, -2, -2, -2],
    [3, -3, -3, 3],
    [-3, 3, 3, -3],
    [0, 3, 0, -3],
    [0, -3, 0, 3],
    [1, 2, 3, 0],
];

/// The parts of letters. Lengths are pixels.
enum Shape {
    /// A bar with flat ends.
    Bar {
        from: (f64, f64),
        to: (f64, f64),
        thickness: f64,
    },
    /// An ellipse, given by its outer edge.
    Ring {
        center: (f64, f64),
        radii: (f64, f64),
        thickness: f64,
    },
    Dot {
        center: (f64, f64),
        radius: f64,
    },
}

impl Shape {
    /// How far outside of it a point lies, or how far inside if that is negative.
    fn distance(&self, x: f64, y: f64) -> f64 {
        match self {
            Self::Bar { from, to, thickness } => {
                let length = f64::hypot(to.0 - from.0, to.1 - from.1);
                let (across, down) = ((to.0 - from.0) / length, (to.1 - from.1) / length);
                let along = (x - from.0) * across + (y - from.1) * down;
                let beside = ((x - from.0) * down - (y - from.1) * across).abs();
                (-along).max(along - length).max(beside - thickness / 2.0)
            }
            Self::Ring { center, radii, thickness } => {
                let (x, y) = (x - center.0, y - center.1);
                let part = f64::hypot(x / radii.0, y / radii.1);
                // In the very middle there is no direction to go by.
                let outside = if part < 1e-6 { -radii.0.min(radii.1) } else { f64::hypot(x, y) * (1.0 - 1.0 / part) };
                outside.max(-(outside + thickness))
            }
            Self::Dot { center, radius } => f64::hypot(x - center.0, y - center.1) - radius,
        }
    }

    /// The columns and rows it is in, with some room.
    fn bounds(&self) -> [Range<f64>; 2] {
        let (low, high, room) = match self {
            Self::Bar { from, to, thickness } => {
                ((from.0.min(to.0), from.1.min(to.1)), (from.0.max(to.0), from.1.max(to.1)), thickness + 2.0)
            }
            Self::Ring { center, radii, .. } => {
                ((center.0 - radii.0, center.1 - radii.1), (center.0 + radii.0, center.1 + radii.1), 2.0)
            }
            Self::Dot { center, radius } => (*center, *center, radius + 2.0),
        };
        [low.0 - room..high.0 + room, low.1 - room..high.1 + room]
    }
}

/// How letters are drawn: the height of capitals and the thickness of strokes, and how many pixels a point has.
#[derive(Clone, Copy)]
struct Font {
    height: f64,
    thickness: f64,
    scale: f64,
}

const SMALL: Font = Font { height: 9.2, thickness: 1.2, scale: 1.0 };
const MEDIUM: Font = Font { height: 18.3, thickness: 2.3, scale: 2.0 };
const LARGE: Font = Font { height: 24.0, thickness: 3.5, scale: 2.0 };
const HUGE: Font = Font { height: 48.0, thickness: 6.0, scale: 2.0 };

impl Font {
    /// The shapes of a letter that begins at `x`, and how wide it is.
    fn letter(&self, letter: char, x: f64, baseline: f64) -> (Vec<Shape>, f64) {
        let Self { height, thickness, .. } = *self;
        let (half, small) = (thickness / 2.0, 0.75 * height);
        let bar = |from: (f64, f64), to: (f64, f64)| {
            let place = |(across, up): (f64, f64)| (x + across, baseline - up);
            Shape::Bar { from: place(from), to: place(to), thickness }
        };
        let ring = |width: f64| Shape::Ring {
            center: (x + width / 2.0, baseline - small / 2.0),
            radii: (width / 2.0, small / 2.0),
            thickness,
        };
        let width = height
            * match letter {
                'H' => 0.72,
                'A' => 0.8,
                'E' => 0.55,
                'o' | 'p' => 0.74,
                'n' => 0.6,
                'v' => 0.66,
                'i' => return (self.dotted(x, baseline), 1.2 * thickness),
                'l' => return (vec![bar((half, 0.0), (half, 1.04 * height))], thickness),
                _ => return (Vec::new(), 0.35 * height),
            };
        let right = width - half;
        let shapes = match letter {
            'H' => vec![
                bar((half, 0.0), (half, height)),
                bar((right, 0.0), (right, height)),
                bar((half, height / 2.0), (right, height / 2.0)),
            ],
            'A' => vec![
                bar((half, 0.0), (width / 2.0, height)),
                bar((right, 0.0), (width / 2.0, height)),
                bar((0.2 * width, 0.3 * height), (0.8 * width, 0.3 * height)),
            ],
            'E' => vec![
                bar((half, 0.0), (half, height)),
                bar((0.0, height - half), (width, height - half)),
                bar((0.0, height / 2.0), (width, height / 2.0)),
                bar((0.0, half), (width, half)),
            ],
            'o' => vec![ring(width)],
            'p' => vec![bar((half, -0.3 * height), (half, small)), ring(width)],
            'n' => vec![
                bar((half, 0.0), (half, small)),
                bar((right, 0.0), (right, small)),
                bar((half, small - half), (right, small - half)),
            ],
            _ => vec![bar((half, small), (width / 2.0, 0.0)), bar((right, small), (width / 2.0, 0.0))],
        };
        (shapes, width)
    }

    fn dotted(&self, x: f64, baseline: f64) -> Vec<Shape> {
        let middle = x + 0.6 * self.thickness;
        vec![
            Shape::Bar {
                from: (middle, baseline),
                to: (middle, baseline - 0.75 * self.height),
                thickness: self.thickness,
            },
            Shape::Dot { center: (middle, baseline - self.height), radius: 0.6 * self.thickness },
        ]
    }

    /// The shapes of a text. With a pitch every letter stands in the middle of a space that wide.
    fn shapes(&self, text: &str, mut x: f64, baseline: f64, pitch: Option<f64>) -> Vec<Shape> {
        let mut shapes = Vec::new();
        for letter in text.chars() {
            let (_, width) = self.letter(letter, x, baseline);
            let start = pitch.map_or(x, |pitch| x + (pitch - width) / 2.0);
            shapes.extend(self.letter(letter, start, baseline).0);
            x += pitch.unwrap_or(width + if letter == ' ' { 0.0 } else { 0.2 * self.height });
        }
        shapes
    }
}

#[derive(Clone, PartialEq)]
struct Page {
    pixels: Vec<Pixel>,
    width: usize,
    height: usize,
}

impl Page {
    fn new(width: usize, height: usize, color: impl Fn(usize, usize) -> Pixel) -> Self {
        let pixels = (0..width * height).map(|index| color(index % width, index / width)).collect();
        Self { pixels, width, height }
    }

    /// A page with room for the usual text, and where that begins.
    fn for_text(font: &Font, number: usize, color: impl Fn(usize, usize) -> Pixel) -> (Self, (f64, f64)) {
        let (width, height) = ((12.0 * font.height) as usize + 120, (4.0 * font.height) as usize + 60);
        // Not always at the same place between two pixels.
        let start = (60.3 + number as f64 * 0.13, 40.0 + 2.0 * font.height + number as f64 * 0.21);
        (Self::new(width, height, color), start)
    }

    fn fill(&mut self, [left, top, right, bottom]: [f64; 4], color: Pixel) {
        for row in self.pixels.chunks_exact_mut(self.width).take(bottom as usize).skip(top as usize) {
            row[left as usize..(right as usize).min(self.width)].fill(color);
        }
    }

    /// Draws shapes on top, each of them larger by half of `growth` on every side. Returns the box of what has changed.
    fn draw(&mut self, shapes: &[Shape], color: Pixel, growth: f64) -> Rect {
        let mut shares = vec![0.0_f64; self.pixels.len()];
        for shape in shapes {
            let [columns, rows] = shape.bounds();
            for y in rows.start.max(0.0) as usize..(rows.end as usize).min(self.height) {
                for x in columns.start.max(0.0) as usize..(columns.end as usize).min(self.width) {
                    let distance = shape.distance(x as f64 + 0.5, y as f64 + 0.5) - growth / 2.0;
                    let share = &mut shares[y * self.width + x];
                    *share = share.max((0.5 - distance).clamp(0.0, 1.0));
                }
            }
        }
        self.blend(&shares, color);
        let drawn = shares.iter().enumerate().filter(|(_, share)| **share > 0.0).map(|(index, _)| {
            let (x, y) = (index % self.width, index / self.width);
            Area { top: y, left: x, bottom: y + 1, right: x + 1 }
        });
        let area = Area::around(drawn).unwrap_or_default();
        Rect { x: area.left as i32, y: area.top as i32, width: area.width() as i32, height: area.height() as i32 }
    }

    fn blend(&mut self, shares: &[f64], color: Pixel) {
        for (pixel, share) in self.pixels.iter_mut().zip(shares) {
            let mixed = |channel: usize| {
                let (below, above) = (f64::from(pixel[channel]), f64::from(color[channel]));
                (below + (above - below) * share + 0.5) as u8
            };
            *pixel = std::array::from_fn(mixed);
        }
    }

    fn write(&mut self, text: &str, (x, baseline): (f64, f64), font: &Font, color: Pixel) -> Rect {
        self.draw(&font.shapes(text, x, baseline, None), color, 0.0)
    }

    /// The page after everything in the boxes is gone.
    fn erased(&self, lines: &[Rect], scale: f64) -> (Self, Vec<Erased>) {
        let mut page = self.clone();
        let mut image = ImageMut::new(page.pixels.as_flattened_mut(), self.width, self.height, self.width * 4).unwrap();
        let kinds = erase_text(&mut image, lines, scale).unwrap();
        (page, kinds)
    }

    fn look(&self, line: Rect, scale: f64, is_dense: bool) -> Option<TextLook> {
        let image = Image::new(self.pixels.as_flattened(), self.width, self.height, self.width * 4).unwrap();
        text_look(&image, line, scale, is_dense)
    }

    /// How many pixels differ from those of another page by more than some levels.
    fn count_different(&self, other: &Self, levels: u8) -> usize {
        let pairs = self.pixels.iter().zip(&other.pixels);
        pairs.filter(|(a, b)| pixel::difference(**a, **b) > levels).count()
    }
}

fn enlarged(rect: Rect, [left, top, right, bottom]: [i32; 4]) -> Rect {
    let (width, height) = (rect.width + left + right, rect.height + top + bottom);
    Rect { x: rect.x - left, y: rect.y - top, width, height }
}

/// A color given by levels that may lie between two of them. `threshold` decides which one it is.
fn pixel_of([blue, green, red]: [f64; 3], threshold: f64) -> Pixel {
    let [blue, green, red] = [blue, green, red].map(|level| (level + threshold) as u8);
    [blue, green, red, 255]
}

/// Numbers from 0 to 1 without a pattern, always the same one for a place.
fn random_at(x: f64, y: f64, seed: u32) -> f64 {
    let place = (x as u32).wrapping_mul(374_761_393).wrapping_add((y as u32).wrapping_mul(668_265_263));
    let mixed = place.wrapping_add(seed.wrapping_mul(2_246_822_519));
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    f64::from(mixed ^ (mixed >> 16)) / f64::from(u32::MAX)
}

/// Numbers around 0 with a standard deviation of 1.
fn noise(x: f64, y: f64, seed: u32) -> f64 {
    ((0..6).map(|number| random_at(x, y, seed + number)).sum::<f64>() - 3.0) / 0.5_f64.sqrt()
}

/// Soft spots from 0 to 1.
fn cloud(x: f64, y: f64, seed: u32) -> f64 {
    let corner = |across: f64, down: f64| random_at(x.floor() + across, y.floor() + down, seed);
    let eased = |place: f64| place.fract().powi(2) * (3.0 - 2.0 * place.fract());
    let upper = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * eased(x);
    let lower = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * eased(x);
    upper + (lower - upper) * eased(y)
}

/// Something like a photo: spots of all sizes and a little grain.
fn photo(x: usize, y: usize, scale: f64, seed: u32) -> Pixel {
    let (x, y) = (x as f64, y as f64);
    let channel = |number: u32, base: f64| {
        let spots = [(90.0, 60.0), (31.0, 50.0), (11.0, 36.0), (5.0, 18.0)].into_iter().zip(0..);
        let light: f64 = spots
            .map(|((size, strength), order)| {
                let seed = seed + 7 * order + if order == 0 { number } else { 0 };
                strength * (cloud(x / size / scale, y / size / scale, seed) - 0.5)
            })
            .sum();
        (base + 3.0 * noise(x, y, seed + 100) + light).clamp(0.0, 254.0)
    };
    pixel_of([channel(2, 75.0), channel(1, 95.0), channel(0, 110.0)], 0.5)
}

#[test]
fn flat_colors_come_back_exactly() {
    let colors = [
        (WHITE, BLACK),
        (DARK, WHITE),
        ([255, 122, 0, 255], WHITE),
        (WHITE, [147, 142, 142, 255]),
        ([46, 44, 44, 255], [157, 152, 152, 255]),
    ];
    for font in [SMALL, MEDIUM, LARGE, HUGE] {
        for (paper, ink) in colors {
            for (number, off) in OFF.into_iter().enumerate() {
                let (clean, start) = Page::for_text(&font, number, |_, _| paper);
                let mut page = clean.clone();
                let line = page.write(TEXT, start, &font, ink);
                let (page, kinds) = page.erased(&[enlarged(line, off)], font.scale);
                assert_eq!(kinds, [Erased::Flat]);
                assert!(page == clean, "{ink:?} on {paper:?}, {} high, {off:?}", font.height);
            }
        }
    }
}

#[test]
fn a_soft_shadow_goes_as_well() {
    let paper = [220, 110, 30, 255];
    for font in [SMALL, MEDIUM, LARGE] {
        for (number, off) in OFF.into_iter().enumerate() {
            let (clean, start) = Page::for_text(&font, number, |_, _| paper);
            let mut page = clean.clone();
            let line = page.write(TEXT, start, &font, WHITE);
            // The letters once more, soft and faint and a pixel further down.
            let letters: Vec<f32> = page.pixels.iter().map(|pixel| f32::from(pixel[2] - 30) / 225.0).collect();
            let radius = 2 * font.scale as usize;
            let part = 1.0 / ((2 * radius + 1) * (2 * radius + 1)) as f32;
            let soften = |values: Vec<f32>| -> Vec<f32> {
                squares::sums(&values, page.width, radius).into_iter().map(|sum| sum * part).collect()
            };
            let soft = soften(soften(soften(letters)));
            let shadow: Vec<f64> =
                vec![0.0; page.width].into_iter().chain(soft.into_iter().map(|share| f64::from(share) * 0.6)).collect();
            let mut page = clean.clone();
            page.blend(&shadow[..clean.pixels.len()], BLACK);
            page.write(TEXT, start, &font, WHITE);
            let (page, _) = page.erased(&[enlarged(line, off)], font.scale);
            assert_eq!(page.count_different(&clean, 0), 0, "{} high, {off:?}", font.height);
        }
    }
}

#[test]
fn stripes_go_on_behind_letters() {
    for font in [SMALL, LARGE, HUGE] {
        let scale = font.scale as usize;
        let stripes = |height: usize, colors: [Pixel; 2]| move |_: usize, y: usize| colors[y / height % 2];
        let rows = stripes(14 * scale, [[250, 250, 250, 255], [243, 240, 238, 255]]);
        let bars = stripes(5 * scale, [[120, 90, 70, 255], [145, 112, 90, 255]]);
        let colors: [&dyn Fn(usize, usize) -> Pixel; 2] = [&rows, &bars];
        for color in colors {
            for (number, off) in OFF.into_iter().enumerate() {
                let (clean, start) = Page::for_text(&font, number, color);
                let mut page = clean.clone();
                let line = page.write(TEXT, start, &font, BLACK);
                let letters = page.count_different(&clean, 2);
                let (page, kinds) = page.erased(&[enlarged(line, off)], font.scale);
                assert_eq!(kinds, [Erased::Flat]);
                // The faint edge of a letter may look like that of a stripe.
                let wrong = page.count_different(&clean, 2);
                assert!(wrong * 33 <= letters, "{wrong} of {letters} pixels, {} high, {off:?}", font.height);
            }
        }
    }
}

#[test]
fn gradients_come_back_smoothly() {
    /// The colors at a place, both coordinates given as parts of the width.
    type Gradient = fn(f64, f64) -> [f64; 3];
    let linear: Gradient = |x, y| [200.0 - 80.0 * x, 90.0 + 180.0 * y, 60.0 + 120.0 * x];
    let slow: Gradient = |x, y| [236.0 + 16.0 * x, 230.0 + 50.0 * y, 226.0 + 60.0 * y];
    let radial: Gradient = |x, y| {
        let distance = f64::hypot(x - 0.3, y - 0.05);
        [60.0 + 140.0 * distance, 120.0 + 60.0 * distance, 250.0 - 120.0 * distance]
    };
    for (order, gradient) in [linear, slow, radial].into_iter().enumerate() {
        for font in [SMALL, MEDIUM, HUGE] {
            for (number, off) in OFF.into_iter().enumerate() {
                let (page, start) = Page::for_text(&font, number, |_, _| BLACK);
                let is_dithered = number % 2 == 1;
                let clean = Page::new(page.width, page.height, |x, y| {
                    let order = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5][y % 4 * 4 + x % 4];
                    let threshold = if is_dithered { f64::from(order) / 16.0 + 1.0 / 32.0 } else { 0.5 };
                    let part = |place: usize| place as f64 / page.width as f64;
                    pixel_of(gradient(part(x), part(y)), threshold)
                });
                let mut page = clean.clone();
                let ink = if number % 4 < 2 || order == 1 { BLACK } else { WHITE };
                let line = page.write(TEXT, start, &font, ink);
                let (page, kinds) = page.erased(&[enlarged(line, off)], font.scale);
                assert!(matches!(kinds[..], [Erased::Gradient | Erased::Flat]), "{kinds:?}");
                let count = page.count_different(&clean, 2);
                assert_eq!(count, 0, "gradient {order}, {} high, {off:?}", font.height);
            }
        }
    }
}

#[test]
fn patterns_go_on_behind_letters() {
    for font in [Font { height: 12.0, thickness: 1.7, scale: 1.0 }, MEDIUM] {
        let side = 5 * font.scale as usize;
        let colors: [Pixel; 2] = [[120, 90, 70, 255], [145, 112, 90, 255]];
        let upright = move |x: usize, _: usize| colors[x / side % 2];
        let slanted = move |x: usize, y: usize| colors[(x + y) / side % 2];
        let checks = move |x: usize, y: usize| colors[(x / side + y / side) % 2];
        let patterns: [&dyn Fn(usize, usize) -> Pixel; 3] = [&upright, &slanted, &checks];
        for (number, pattern) in patterns.into_iter().enumerate() {
            let (clean, start) = Page::for_text(&font, number, pattern);
            let mut page = clean.clone();
            let line = page.write(TEXT, start, &font, WHITE);
            let letters = page.count_different(&clean, 2);
            let (page, kinds) = page.erased(&[enlarged(line, OFF[number])], font.scale);
            assert_eq!(kinds, [Erased::Texture]);
            let wrong = page.count_different(&clean, 4);
            assert!(wrong * 12 <= letters, "{wrong} of {letters} pixels of pattern {number}");
        }
    }
}

/// What can be said about the pixels in a mask: their mean, their standard deviation, and how often steps of some
/// heights are from one of them to the next.
struct Statistics {
    mean: f64,
    deviation: f64,
    steps: Vec<f64>,
}

impl Statistics {
    fn new(page: &Page, mask: &[bool]) -> Self {
        let level = |index: usize| page.pixels[index][..3].iter().map(|channel| f64::from(*channel)).sum::<f64>() / 3.0;
        let places: Vec<usize> = (0..mask.len()).filter(|&index| mask[index]).collect();
        let count = places.len() as f64;
        let mean = places.iter().map(|&index| level(index)).sum::<f64>() / count;
        let variance = places.iter().map(|&index| (level(index) - mean).powi(2)).sum::<f64>() / count;
        let mut steps = vec![0.0; 6];
        let mut all = 0.0;
        for index in places.into_iter().filter(|&index| index > 0 && mask[index - 1]) {
            let step = (level(index) - level(index - 1)).abs();
            steps[[1.0, 3.0, 7.0, 15.0, 31.0].iter().filter(|limit| step >= **limit).count()] += 1.0;
            all += 1.0;
        }
        steps.iter_mut().for_each(|count| *count /= all);
        Self { mean, deviation: variance.sqrt(), steps }
    }
}

#[test]
fn filled_places_look_like_their_surroundings() {
    let fine = |x: usize, y: usize, seed: u32| {
        let grain = 9.0 * noise(x as f64, y as f64, seed);
        pixel_of([132.0 + grain, 126.0 + grain, 120.0 + grain], 0.5)
    };
    let coarse = |x: usize, y: usize, seed: u32| {
        let grain = |channel: u32| 20.0 * noise(x as f64, y as f64, seed + 10 * channel);
        pixel_of([130.0 + grain(2), 110.0 + grain(1), 90.0 + grain(0)].map(|level| level.clamp(0.0, 254.0)), 0.5)
    };
    for font in [Font { height: 12.0, thickness: 1.7, scale: 1.0 }, MEDIUM] {
        let spots = |x: usize, y: usize, seed: u32| photo(x, y, font.scale, seed);
        let pictures: [&dyn Fn(usize, usize, u32) -> Pixel; 3] = [&fine, &coarse, &spots];
        for (number, picture) in pictures.into_iter().enumerate() {
            let seed = 1 + number as u32;
            let (clean, start) = Page::for_text(&font, number, |x, y| picture(x, y, seed));
            let mut page = clean.clone();
            let line = page.write(TEXT, start, &font, if number == 1 { [10, 10, 10, 255] } else { WHITE });
            let (filled, kinds) = page.erased(&[enlarged(line, OFF[number])], font.scale);
            assert_eq!(kinds, [Erased::Texture], "picture {number}");

            let hole: Vec<bool> = page.pixels.iter().zip(&filled.pixels).map(|(a, b)| a != b).collect();
            let is_left =
                |index: usize| pixel::difference(page.pixels[index], clean.pixels[index]) > 24 && !hole[index];
            assert_eq!((0..hole.len()).filter(|&index| is_left(index)).count(), 0, "picture {number}");
            let mut ring = region::flooded(hole.clone(), page.width, 6, |_| true);
            ring.iter_mut().zip(&hole).for_each(|(is_around, is_hole)| *is_around &= !is_hole);

            let (inside, around) = (Statistics::new(&filled, &hole), Statistics::new(&filled, &ring));
            let unlike: f64 = inside.steps.iter().zip(&around.steps).map(|(a, b)| (a - b).abs()).sum();
            let ratio = inside.deviation / around.deviation;
            let name = format!("picture {number}, {} high", font.height);
            assert!((inside.mean - around.mean).abs() < 4.0, "{name}: {} and {}", inside.mean, around.mean);
            assert!((0.7..1.3).contains(&ratio), "{name}: {ratio}");
            assert!(unlike < 0.3, "{name}: {unlike}");

            // The steps into and out of the hole are no higher than others.
            let steps = |is_counted: &dyn Fn(usize) -> bool| {
                let places: Vec<usize> = (1..hole.len()).filter(|&index| is_counted(index)).collect();
                let height =
                    |index: usize| f64::from(pixel::difference(filled.pixels[index], filled.pixels[index - 1]));
                places.iter().map(|&index| height(index)).sum::<f64>() / places.len() as f64
            };
            let border = steps(&|index: usize| hole[index] != hole[index - 1]);
            let usual = steps(&|index: usize| ring[index] && ring[index - 1]);
            assert!(border < 1.25 * usual, "{name}: {border} at the border and {usual} elsewhere");
        }
    }
}

/// Things on a page that have to stay. They are given the font, where the text begins, and the color of the paper.
type Furniture = fn(&mut Page, &Font, (f64, f64), Pixel);

#[test]
fn borders_icons_and_lines_stay() {
    fn frame(page: &mut Page, font: &Font, (x, baseline): (f64, f64), inside: Pixel) {
        let (height, thin) = (font.height, font.scale);
        let [left, top, right, bottom] =
            [x - 0.7 * height, baseline - 1.6 * height, x + 11.2 * height, baseline + 0.75 * height].map(f64::floor);
        page.fill([left, top, right, bottom], GRAY);
        page.fill([left + thin, top + thin, right - thin, bottom - thin], inside);
    }
    let border: Furniture = frame;
    let button: Furniture = |page, font, start, _| frame(page, font, start, [230, 100, 10, 255]);
    let icon: Furniture = |page, font, (x, baseline), _| {
        let (height, center) = (font.height, (x - 1.35 * font.height, baseline - 0.5 * font.height));
        page.draw(&[Shape::Dot { center, radius: 0.7 * height }], [40, 90, 255, 255], 0.0);
        page.fill([x - 1.6 * height, baseline - 0.6 * height, x - 1.1 * height, baseline - 0.4 * height], WHITE);
    };
    let ruler: Furniture = |page, font, (_, baseline), _| {
        let top = (baseline + 0.22 * font.height).floor();
        page.fill([0.0, top, page.width as f64, top + font.scale], GRAY);
    };
    for (order, furniture) in [border, button, icon, ruler].into_iter().enumerate() {
        for font in [SMALL, MEDIUM, LARGE] {
            for (paper, ink) in [(WHITE, BLACK), (DARK, [235, 235, 235, 255])] {
                for (number, off) in OFF.into_iter().enumerate() {
                    let (mut clean, start) = Page::for_text(&font, number, |_, _| paper);
                    furniture(&mut clean, &font, start, paper);
                    let mut page = clean.clone();
                    let line = page.write(TEXT, start, &font, ink);
                    let (page, _) = page.erased(&[enlarged(line, off)], font.scale);
                    // A faint edge of a letter on a line cannot be told from the line.
                    let count = page.count_different(&clean, if order == 3 { 4 } else { 0 });
                    assert_eq!(count, 0, "thing {order}, {} high, {off:?}", font.height);
                }
            }
        }
    }
}

#[test]
fn an_icon_stays_even_if_the_box_is_around_it() {
    for font in [SMALL, MEDIUM, LARGE] {
        for (number, off) in OFF.into_iter().enumerate() {
            let (mut clean, start) = Page::for_text(&font, number, |_, _| WHITE);
            let center = (start.0 - 1.35 * font.height, start.1 - 0.5 * font.height);
            clean.draw(&[Shape::Dot { center, radius: 0.7 * font.height }], [40, 90, 255, 255], 0.0);
            let mut page = clean.clone();
            let line = page.write(TEXT, start, &font, BLACK);
            let more = (2.05 * font.height) as i32;
            let (page, _) = page.erased(&[enlarged(enlarged(line, [more, 0, 0, 0]), off)], font.scale);
            assert_eq!(page.count_different(&clean, 0), 0, "{} high, {off:?}", font.height);
        }
    }
}

/// The last line of a paragraph in Chinese: 路。
#[test]
fn a_single_character_is_no_icon_beside_its_full_stop() {
    for font in [SMALL, MEDIUM, LARGE] {
        let size = 1.3 * font.height;
        for (number, off) in OFF.into_iter().enumerate() {
            let (clean, (x, baseline)) = Page::for_text(&font, number, |_, _| WHITE);
            let mut page = clean.clone();
            let bar = |from: (f64, f64), to: (f64, f64)| Shape::Bar {
                from: (x + from.0 * size, baseline - from.1 * size),
                to: (x + to.0 * size, baseline - to.1 * size),
                thickness: 0.08 * size,
            };
            let center = (x + 1.5 * size, baseline - 0.5 * size);
            let shapes = [
                bar((0.0, 0.0), (1.0, 0.0)),
                bar((0.0, 0.5), (1.0, 0.5)),
                bar((0.0, 1.0), (1.0, 1.0)),
                bar((0.1, 0.0), (0.1, 1.0)),
                bar((0.5, 0.0), (0.5, 1.0)),
                bar((0.9, 0.0), (0.9, 1.0)),
                Shape::Ring { center, radii: (0.15 * size, 0.15 * size), thickness: 0.08 * size },
            ];
            let line = page.draw(&shapes, BLACK, 0.0);
            let look = page.look(line, font.scale, true).unwrap();
            assert!(f64::from(look.ink.width) > 1.5 * size, "{} high, {off:?}", font.height);
            let (page, _) = page.erased(&[enlarged(line, off)], font.scale);
            assert_eq!(page.count_different(&clean, 0), 0, "{} high, {off:?}", font.height);
        }
    }
}

#[test]
fn a_link_loses_its_line() {
    for font in [SMALL, MEDIUM, LARGE] {
        for (number, off) in OFF.into_iter().enumerate() {
            let (clean, start) = Page::for_text(&font, number, |_, _| WHITE);
            let mut page = clean.clone();
            let ink = [220, 90, 10, 255];
            let line = page.write(TEXT, start, &font, ink);
            let top = (start.1 + 0.16 * font.height).floor() + 1.0;
            page.fill([f64::from(line.x), top, f64::from(line.x + line.width), top + font.scale], ink);
            let height = line.height.max((top + font.scale) as i32 - line.y);
            let (page, kinds) = page.erased(&[enlarged(Rect { height, ..line }, off)], font.scale);
            assert_eq!(kinds, [Erased::Flat]);
            assert_eq!(page.count_different(&clean, 0), 0, "{} high, {off:?}", font.height);
        }
    }
}

#[test]
fn neighbors_stay_and_the_order_does_not_matter() {
    for font in [SMALL, MEDIUM, LARGE] {
        for (number, off) in OFF.into_iter().enumerate() {
            let (clean, (x, baseline)) = Page::for_text(&font, number, |_, _| WHITE);
            let lines = [
                ("Eno pAHl oEno", (x - 6.0, baseline - 1.75 * font.height)),
                (TEXT, (x, baseline)),
                ("Aloha nE viol", (x - 10.0, baseline + 1.75 * font.height)),
            ];
            let write = |numbers: &[usize]| {
                let mut page = clean.clone();
                let write = |number: &usize| page.write(lines[*number].0, lines[*number].1, &font, BLACK);
                let boxes: Vec<Rect> = numbers.iter().map(write).map(|line| enlarged(line, off)).collect();
                (page, boxes)
            };
            let ((page, boxes), (others, _)) = (write(&[0, 1, 2]), write(&[0, 2]));
            let (one, _) = page.erased(&boxes[1..2], font.scale);
            assert_eq!(one.count_different(&others, 0), 0, "{} high, {off:?}", font.height);

            let (all, kinds) = page.erased(&boxes, font.scale);
            assert!(all == clean && kinds == [Erased::Flat; 3], "{} high, {off:?}", font.height);
            let shuffled = [boxes[2], boxes[0], boxes[1], boxes[0]];
            assert!(page.erased(&shuffled, font.scale) == (all, vec![Erased::Flat; 4]));
        }
    }
}

#[test]
fn boxes_may_be_anything() {
    let mut page = Page::new(150, 90, |x, y| photo(x, y, 1.0, 3));
    page.fill([0.0, 0.0, 150.0, 45.0], WHITE);
    page.write(TEXT, (8.0, 25.0), &SMALL, BLACK);
    page.write(TEXT, (8.0, 70.0), &SMALL, WHITE);
    let rect = |x: i32, y: i32, width: i32, height: i32| Rect { x, y, width, height };

    let nowhere = [
        rect(150, 0, 9, 9),
        rect(0, 90, 9, 9),
        rect(-20, 5, 20, 9),
        rect(5, 5, 0, 9),
        rect(5, 5, 9, -9),
        rect(i32::MIN, i32::MIN, i32::MAX, i32::MAX),
        rect(i32::MAX, i32::MAX, i32::MAX, i32::MAX),
        // Nothing but paper.
        rect(120, 2, 12, 8),
    ];
    let (same, kinds) = page.erased(&nowhere, 1.0);
    assert!(same == page);
    assert_eq!(kinds, [Erased::Nothing; 8]);
    assert!(page.erased(&[], 1.0).1.is_empty());

    for scale in [0.5, 1.0, 8.0] {
        let hostile = [
            rect(0, 0, 150, 90),
            rect(-1000, -1000, i32::MAX, i32::MAX),
            rect(149, 89, 1, 1),
            rect(0, 0, 1, 90),
            rect(0, 44, 150, 2),
            rect(3, 60, 140, 14),
            rect(5, 58, 140, 14),
        ];
        assert_eq!(page.erased(&hostile, scale).1.len(), hostile.len());
    }
    // Thousands on the paper, and some on the picture.
    let top = |index: i32| if index % 60 == 0 { 60 } else { index * 13 % 40 - 10 };
    let many: Vec<Rect> = (0..3000).map(|index| rect(index * 7 % 170 - 10, top(index), 11, 7)).collect();
    assert_eq!(page.erased(&many, 1.0).1.len(), many.len());

    for (width, height) in [(1, 1), (1, 30), (30, 1), (2, 2), (9, 9)] {
        for number in 0..3 {
            let page = Page::new(width, height, |x, y| photo(x * 40, y * 40, 1.0, number));
            let line = rect(0, 0, width as i32, height as i32);
            assert_eq!(page.erased(&[line], 1.0).1.len(), 1);
            page.look(line, 1.0, number == 0);
        }
    }
}

#[test]
fn rejects_impossible_scales() {
    let mut data = [255; 64];
    let line = Rect { x: 0, y: 0, width: 4, height: 4 };
    for scale in [0.0, -2.0, 0.4, 9.0, f64::NAN, f64::INFINITY] {
        let mut image = ImageMut::new(&mut data, 4, 4, 16).unwrap();
        assert_eq!(erase_text(&mut image, &[line], scale), Err(InvalidArgument));
        assert_eq!(text_look(&Image::new(&data, 4, 4, 16).unwrap(), line, scale, false), None);
    }
}

/// How much thicker the system draws letters than their outlines are.
fn boldness(height: f64, is_light: bool) -> f64 {
    (height * if is_light { 0.044 } else { 0.0164 }).min(0.6)
}

fn check_look(look: &TextLook, drawn: &Rect, ink: Pixel, paper: Pixel, height: f64, weight: f64) {
    let is_close = |found: [u8; 3], [blue, green, red, _]: Pixel| {
        found.into_iter().zip([red, green, blue]).all(|(found, expected)| found.abs_diff(expected) <= 5)
    };
    assert!(is_close(look.color, ink) && is_close(look.background, paper), "{look:?}");
    assert!((look.height - height).abs() < 0.75, "{look:?}, {height} high");
    assert!((look.weight - weight).abs() < 50.0, "{look:?}, {weight} heavy");
    let sides = |rect: &Rect| [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height];
    assert!(sides(&look.ink).into_iter().zip(sides(drawn)).all(|(a, b)| a.abs_diff(b) <= 1), "{look:?}, {drawn:?}");
}

#[test]
fn letters_are_measured() {
    let colors = [(WHITE, [40, 30, 20, 255]), (DARK, WHITE), ([200, 90, 0, 255], WHITE)];
    for (scale, height) in [(1.0, 9.2), (2.0, 12.7), (2.0, 18.3), (2.0, 24.0)] {
        for (thickness, weight) in [(0.121, 400.0), (0.1505, 500.0), (0.1722, 600.0), (0.202, 700.0)] {
            for (paper, ink) in colors {
                let font = Font { height, thickness: thickness * height, scale };
                let (mut page, start) = Page::for_text(&font, 0, |_, _| paper);
                let shapes = font.shapes(TEXT, start.0, start.1, None);
                let drawn = page.draw(&shapes, ink, boldness(height, ink == WHITE));
                let look = page.look(enlarged(drawn, [1, 2, 1, 1]), scale, false).unwrap();
                check_look(&look, &drawn, ink, paper, height, weight);
                assert!(!look.is_monospaced, "{look:?}");
                assert!((look.base.unwrap() - start.1).abs() < 0.75, "{look:?}, on {}", start.1);
            }
        }
    }
}

#[test]
fn letters_in_a_grid_are_noticed() {
    for (scale, height) in [(1.0, 9.2), (2.0, 18.3), (2.0, 24.0)] {
        let font = Font { height, thickness: 0.121 * height, scale };
        let (mut page, start) = Page::for_text(&font, 0, |_, _| WHITE);
        let shapes = font.shapes("HonAvonEpnoH", start.0, start.1, Some(0.852 * height));
        let drawn = page.draw(&shapes, BLACK, boldness(height, false));
        let look = page.look(enlarged(drawn, [1, 1, 1, 1]), scale, false).unwrap();
        assert!(look.is_monospaced, "{look:?}");
        check_look(&look, &drawn, BLACK, WHITE, height, 400.0);
    }
}

/// A square character with strokes at its ends, each a little different.
fn sign(number: usize, x: f64, top: f64, side: f64, thickness: f64) -> Vec<Shape> {
    let (half, part) = (thickness / 2.0, 0.1 * (number % 3) as f64);
    let bar = |from: (f64, f64), to: (f64, f64)| Shape::Bar {
        from: (x + from.0, top + from.1),
        to: (x + to.0, top + to.1),
        thickness,
    };
    let first = half + if number % 2 == 1 { 0.07 * side } else { 0.0 };
    let last = side - half - if number.is_multiple_of(2) { 0.07 * side } else { 0.0 };
    let mut shapes = vec![
        bar((part * side, first), (side, first)),
        bar((0.0, last), (side - 0.1 * ((number + 1) % 3) as f64 * side, last)),
        bar((0.1 * side, (0.4 + part) * side), (0.9 * side, (0.4 + part) * side)),
        bar(((0.3 + part) * side, 0.0), ((0.3 + part) * side, side)),
    ];
    if number % 2 == 1 {
        shapes.push(bar((half, first), (half, last)));
        shapes.push(bar((side - half, first), (side - half, last)));
    }
    shapes
}

#[test]
fn characters_are_measured() {
    let ink = [40, 30, 20, 255];
    for side in [23.9, 31.3, 55.2] {
        for (thickness, weight) in [(0.0765, 400.0), (0.0925, 500.0), (0.104, 600.0), (0.12, 700.0)] {
            let mut page = Page::new((9.0 * side) as usize, (3.0 * side) as usize, |_, _| WHITE);
            let shapes: Vec<Shape> = (0..7)
                .flat_map(|number| {
                    sign(number, 10.3 + number as f64 * side * 1.087, side * 0.9, side, thickness * side)
                })
                .collect();
            let drawn = page.draw(&shapes, ink, boldness(side, false));
            let look = page.look(enlarged(drawn, [1, 1, 1, 1]), 2.0, true).unwrap();
            check_look(&look, &drawn, ink, WHITE, side, weight);
        }
    }
}

#[test]
fn there_is_no_look_without_letters() {
    let page = Page::new(80, 40, |_, _| WHITE);
    let line = Rect { x: 10, y: 10, width: 50, height: 16 };
    assert_eq!(page.look(line, 2.0, false), None);
    assert_eq!(page.look(Rect { x: 500, ..line }, 2.0, false), None);
}
