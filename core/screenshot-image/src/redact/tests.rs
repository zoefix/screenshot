use super::*;

const WHITE: Pixel = [255; 4];
const INK: Pixel = [30, 20, 10, 255];
const PIXELATE: Redaction = Redaction { mode: RedactionMode::Pixelate, strength: 0.0, scale: 1.0, seed: 7 };
const BLUR: Redaction = Redaction { mode: RedactionMode::Blur, ..PIXELATE };

/// Letters of 5 × 7 dots, a row in each number.
const LETTERS: [[u8; 7]; 8] = [
    [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
    [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
    [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
    [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
    [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
    [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
];

/// The side of a dot, for letters 42 pixels high, and the room around the word.
const DOT: usize = 6;
const MARGIN: usize = 12;

#[derive(Clone, PartialEq)]
struct Picture {
    pixels: Vec<Pixel>,
    width: usize,
    height: usize,
}

impl Picture {
    fn new(width: usize, height: usize, mut color: impl FnMut(usize, usize) -> Pixel) -> Self {
        let pixels = (0..width * height).map(|index| color(index % width, index / width)).collect();
        Self { pixels, width, height }
    }

    /// Colors without a pattern.
    fn noise(width: usize, height: usize) -> Self {
        let mut random = Random::new(99, 0, 0);
        let mut channel = move || ((random.draw() + 1.0) * 127.5) as u8;
        Self::new(width, height, |_, _| [channel(), channel(), channel(), 255])
    }

    /// A word that fills the picture up to a margin.
    fn word(letters: &[usize]) -> Self {
        let (advance, height) = (6 * DOT, 7 * DOT);
        Self::new(letters.len() * advance + 2 * MARGIN, height + 2 * MARGIN, |x, y| {
            let place = x.checked_sub(MARGIN).zip(y.checked_sub(MARGIN)).filter(|&(_, y)| y < height);
            let Some((x, y)) = place else { return WHITE };
            let Some(&letter) = letters.get(x / advance) else { return WHITE };
            let column = x % advance / DOT;
            if column < 5 && (LETTERS[letter][y / DOT] >> (4 - column)) & 1 == 1 { INK } else { WHITE }
        })
    }

    fn at(&self, x: usize, y: usize) -> Pixel {
        self.pixels[y * self.width + x]
    }

    fn redacted(&self, [x, y, width, height]: [i32; 4], redaction: Redaction) -> Self {
        let mut result = self.clone();
        let mut image =
            ImageMut::new(result.pixels.as_flattened_mut(), self.width, self.height, self.width * 4).unwrap();
        redact(&mut image, Rect { x, y, width, height }, &redaction).unwrap();
        result
    }

    fn redacted_whole(&self, redaction: Redaction) -> Self {
        self.redacted([0, 0, self.width as i32, self.height as i32], redaction)
    }

    fn distance(&self, other: &Self) -> u64 {
        let channels = self.pixels.as_flattened().iter().zip(other.pixels.as_flattened());
        channels.map(|(a, b)| u64::from(a.abs_diff(*b)).pow(2)).sum()
    }
}

#[test]
fn comparing_with_drawn_text_does_not_tell_the_letters() {
    for redaction in [PIXELATE, BLUR] {
        let word = |place: usize, letter: usize| {
            let mut letters = [2, 5, 0, 7];
            letters[place] = letter;
            Picture::word(&letters)
        };
        let (mut hits, mut guesses) = (0, 0);
        for place in 0..4 {
            // Somebody who knows everything but one letter and the seed tries all the letters there are.
            let drawn: Vec<Picture> =
                (0..8).map(|letter| word(place, letter).redacted_whole(Redaction { seed: 1, ..redaction })).collect();
            for letter in 0..8 {
                let seed = 1000 + (place * 8 + letter) as u64;
                let secret = word(place, letter).redacted_whole(Redaction { seed, ..redaction });
                let guess = (0..8).min_by_key(|&guess| drawn[guess].distance(&secret)).unwrap();
                hits += usize::from(guess == letter);
                guesses += 1;
            }
        }
        assert!(2 * hits <= guesses, "{hits} of {guesses} letters were found out after {:?}", redaction.mode);
    }
}

#[test]
fn a_blur_leaves_no_edges() {
    let blurred = Picture::word(&[0, 1, 2, 3, 4, 5]).redacted_whole(BLUR);
    for y in 1..blurred.height {
        for x in 1..blurred.width {
            let step = |other: Pixel| crate::pixel::difference(blurred.at(x, y), other);
            assert!(step(blurred.at(x - 1, y)) <= 3 && step(blurred.at(x, y - 1)) <= 3, "at {x}, {y}");
        }
    }
}

#[test]
fn blocks_are_even_and_have_few_colors() {
    for (scale, strength, across, down) in [(1.0, 0.0, 17, 6), (2.0, 0.0, 8, 3), (1.0, 1.0, 6, 2), (3.0, 1.0, 2, 1)] {
        let (width, height) = (200, 66);
        let redaction = Redaction { scale, strength, ..PIXELATE };
        let result = Picture::noise(width, height).redacted_whole(redaction);
        for y in 0..height {
            for x in 0..width {
                let column = boundary(part_at(x, across, width), across, width);
                let row = boundary(part_at(y, down, height), down, height);
                assert_eq!(result.at(x, y), result.at(column, row), "at {x}, {y}, scale {scale}, strength {strength}");
            }
        }
        let mut levels: Vec<u8> = result.pixels.iter().map(|pixel| pixel[0]).collect();
        levels.sort_unstable();
        levels.dedup();
        assert!(levels.len() <= LEVELS as usize);
    }
}

#[test]
fn overwrites_the_area_and_nothing_else() {
    let picture = Picture::noise(90, 70);
    let fill = Redaction { mode: RedactionMode::Fill { red: 1, green: 2, blue: 3 }, ..PIXELATE };
    for redaction in [PIXELATE, BLUR, fill] {
        for area in [[10, 20, 50, 30], [-20, -15, 60, 40], [60, 50, i32::MAX, i32::MAX], [80, 60, 10, 10]] {
            let result = picture.redacted(area, redaction);
            let [left, top, width, height] = area.map(i64::from);
            for (index, (before, after)) in picture.pixels.iter().zip(&result.pixels).enumerate() {
                let (x, y) = ((index % 90) as i64, (index / 90) as i64);
                let is_inside = (left..left + width).contains(&x) && (top..top + height).contains(&y);
                assert_eq!(before != after, is_inside, "{x}, {y} after {redaction:?} of {area:?}");
                assert!(redaction != fill || !is_inside || *after == [3, 2, 1, 255]);
            }
        }
        assert!(picture.redacted([200, 0, 10, 10], redaction) == picture);
        assert!(picture.redacted([i32::MIN, 0, 10, 10], redaction) == picture);
    }
}

#[test]
fn nothing_around_the_area_shows_in_it() {
    let inside = |x: usize, y: usize| (20..60).contains(&x) && (10..40).contains(&y);
    let letters = Picture::word(&[0, 1]);
    let bright = Picture::new(80, 50, |x, y| if inside(x, y) { letters.at(x, y) } else { WHITE });
    let dark = Picture::new(80, 50, |x, y| if inside(x, y) { letters.at(x, y) } else { [0, 0, 0, 255] });
    for redaction in [PIXELATE, BLUR] {
        let (bright, dark) = (bright.redacted([20, 10, 40, 30], redaction), dark.redacted([20, 10, 40, 30], redaction));
        for (x, y) in (20..60).flat_map(|x| (10..40).map(move |y| (x, y))) {
            assert_eq!(bright.at(x, y), dark.at(x, y));
        }
    }
}

#[test]
fn the_seed_decides_about_the_noise() {
    let picture = Picture::word(&[3, 4, 5]);
    for redaction in [PIXELATE, BLUR] {
        let result = picture.redacted_whole(redaction);
        assert!(result == picture.redacted_whole(redaction));
        assert!(result != picture.redacted_whole(Redaction { seed: 8, ..redaction }));
    }
}

#[test]
fn translucent_pixels_stay_premultiplied() {
    let mut random = Random::new(5, 0, 0);
    let picture = Picture::new(120, 80, |x, _| {
        let alpha = (x * 2) as u8;
        let mut channel = || ((random.draw() + 1.0) / 2.0 * f64::from(alpha)) as u8;
        [channel(), channel(), channel(), alpha]
    });
    for redaction in [PIXELATE, BLUR, Redaction { strength: 1.0, scale: 0.5, ..PIXELATE }] {
        let result = picture.redacted_whole(redaction);
        assert!(result.pixels.iter().all(|pixel| pixel[..3].iter().all(|channel| *channel <= pixel[3])));
        assert!(result.at(0, 40)[3] < result.at(119, 40)[3]);
    }
}

#[test]
fn opaque_images_stay_opaque() {
    for redaction in [PIXELATE, BLUR] {
        let result = Picture::noise(300, 200).redacted_whole(redaction);
        assert!(result.pixels.iter().all(|pixel| pixel[3] == 255));
    }
}

#[test]
fn threads_leave_no_seams() {
    // Large enough for several of them.
    let picture = Picture::new(900, 700, |x, y| [(x / 4) as u8, (y / 3) as u8, 90, 255]);
    for redaction in [PIXELATE, BLUR] {
        let result = picture.redacted_whole(redaction);
        for y in 1..700 {
            let step = crate::pixel::difference(result.at(450, y), result.at(450, y - 1));
            assert!(redaction.mode == RedactionMode::Pixelate || step <= 3, "a seam at {y}");
        }
        assert!(result == picture.redacted_whole(redaction));
    }
}

#[test]
fn refuses_what_makes_no_sense() {
    let mut data = vec![255; 400];
    let mut image = ImageMut::new(&mut data, 10, 10, 40).unwrap();
    let area = Rect { x: 0, y: 0, width: 5, height: 5 };
    let bad = [
        (area, Redaction { strength: f64::NAN, ..BLUR }),
        (area, Redaction { strength: -0.1, ..BLUR }),
        (area, Redaction { strength: 1.1, ..BLUR }),
        (area, Redaction { scale: 0.0, ..PIXELATE }),
        (area, Redaction { scale: f64::INFINITY, ..PIXELATE }),
        (Rect { width: 0, ..area }, BLUR),
        (Rect { height: -5, ..area }, BLUR),
    ];
    for (area, redaction) in bad {
        assert_eq!(redact(&mut image, area, &redaction), Err(InvalidArgument), "{redaction:?} of {area:?}");
    }
}
