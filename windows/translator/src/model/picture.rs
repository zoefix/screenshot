//! A small copy of the picture for a model, which only has to see what the texts are about: their places and their
//! letters come from this computer.

use screenshot_codec::{PngOptions, encode_png};
use screenshot_image::parallel;
use screenshot_reading::{Area, Picture};
use screenshot_translate::Image;

use crate::tools::Jpeg;

const LONGEST_SIDE: f64 = 2048.0;
/// Pixels per point. Small letters can still be read, and it costs a third of the picture of a sharp display.
const SHARPEST: f64 = 1.25;
/// Shrinking mixes every pixel with those around it. Beyond this many there is nothing left of what is covered.
const MARGIN: f32 = 4.0;
/// What covers it: blue, green, red, and no transparency.
const COVER: [u8; 4] = [0x60, 0x60, 0x60, u8::MAX];
/// Of a file, in bytes. Photos have to become smaller than that, and it is enough for everything else.
const LARGEST: usize = 3 << 19;
const ATTEMPTS: usize = 4;
/// Pixels that are worth a thread.
const SHARE: usize = 1 << 18;

/// Shows nothing, and only finds out whether a model takes pictures at all.
pub fn blank(jpeg: Jpeg<'_>) -> Option<Image> {
    const SIDE: usize = 64;
    let (file, media_type) = encoded(&[0xE0, 0xE0, 0xE0, u8::MAX].repeat(SIDE * SIDE), SIDE, SIDE, jpeg)?;
    Some(image(&file, media_type))
}

/// With solid boxes over the places in `covered`, which are in pixels of the picture. None when it cannot be made small
/// enough to be sent.
pub fn copy(picture: &Picture, covered: &[Area], jpeg: Jpeg<'_>) -> Option<Image> {
    let longest = f64::from(picture.width().max(picture.height()));
    let mut factor = (SHARPEST / picture.scale()).min(LONGEST_SIDE / longest).min(1.0);
    for _ in 0..ATTEMPTS {
        let side = |length: u32| ((f64::from(length) * factor).round() as usize).max(1);
        let (width, height) = (side(picture.width()), side(picture.height()));
        let mut pixels = shrunk(picture, width, height);
        covered.iter().for_each(|area| cover(&mut pixels, width, scaled(*area, factor as f32)));
        let (file, media_type) = encoded(&pixels, width, height, jpeg)?;
        if file.len() <= LARGEST {
            return Some(image(&file, media_type));
        }
        // About as many bytes for each pixel as before, give or take a little.
        factor *= 0.9 * (LARGEST as f64 / file.len() as f64).sqrt();
    }
    None
}

fn scaled(area: Area, factor: f32) -> Area {
    let Area { x, y, width, height } = area;
    Area { x: x * factor, y: y * factor, width: width * factor, height: height * factor }.grown(MARGIN).whole()
}

fn cover(pixels: &mut [u8], width: usize, area: Area) {
    let height = pixels.len() / 4 / width;
    let side = |start: f32, end: f32, length: usize| {
        (start.max(0.0) as usize).min(length)..(end.max(0.0) as usize).min(length)
    };
    let (columns, rows) = (side(area.x, area.right(), width), side(area.y, area.bottom(), height));
    for row in pixels.chunks_exact_mut(width * 4).take(rows.end).skip(rows.start) {
        row.as_chunks_mut::<4>().0[columns.clone()].fill(COVER);
    }
}

/// What a pixel of the result stands for along one axis: from which pixel of the original on, and how much of each one.
struct Span {
    first: usize,
    shares: Vec<f32>,
}

fn spans(length: usize, count: usize) -> Vec<Span> {
    let size = length as f64 / count as f64;
    let span = |index: usize| {
        let (start, end) = (index as f64 * size, (index + 1) as f64 * size);
        let first = (start as usize).min(length - 1);
        let last = (end.ceil() as usize).clamp(first + 1, length);
        let share = |at: usize| (end.min((at + 1) as f64) - start.max(at as f64)).max(0.0) / size;
        Span { first, shares: (first..last).map(|at| share(at) as f32).collect() }
    };
    (0..count).map(span).collect()
}

/// Each pixel is the average of the area that it stands for, so that thin strokes do not vanish.
fn shrunk(picture: &Picture, width: usize, height: usize) -> Vec<u8> {
    let (length, source) = (picture.width() as usize, picture.pixels());
    let (across, down) = (spans(length, width), spans(picture.height() as usize, height));
    let across = across.as_slice();
    let mut pixels = vec![u8::MAX; width * height * 4];
    let rows = pixels.chunks_exact_mut(width * 4).zip(&down);
    parallel::for_each(parallel::workers(source.len() / 4, SHARE), rows, || {
        let mut sums = vec![[0.0_f32; 3]; width];
        move |(row, span): (&mut [u8], &Span)| {
            sums.fill([0.0; 3]);
            for (line, part) in source.chunks_exact(length * 4).skip(span.first).zip(&span.shares) {
                let line = line.as_chunks::<4>().0;
                for (sum, span) in sums.iter_mut().zip(across) {
                    for (pixel, share) in line[span.first..].iter().zip(&span.shares) {
                        for (sum, &color) in sum.iter_mut().zip(pixel) {
                            *sum += f32::from(color) * share * part;
                        }
                    }
                }
            }
            for (pixel, sum) in row.as_chunks_mut::<4>().0.iter_mut().zip(&sums) {
                for (color, sum) in pixel.iter_mut().zip(sum) {
                    *color = (sum + 0.5) as u8;
                }
            }
        }
    });
    pixels
}

/// Without anything about where it comes from. Every service takes both formats.
fn encoded(pixels: &[u8], width: usize, height: usize, jpeg: Jpeg<'_>) -> Option<(Vec<u8>, &'static str)> {
    if let Some(file) = jpeg(pixels, width as u32, height as u32) {
        return Some((file, "image/jpeg"));
    }
    let image = screenshot_image::Image::new(pixels, width, height, width * 4).ok()?;
    let options = PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 6 };
    Some((encode_png(&image, None, &options).ok()?, "image/png"))
}

fn image(file: &[u8], media_type: &str) -> Image {
    Image { base64: base64(file), media_type: media_type.to_owned() }
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let number = [0, 1, 2].iter().fold(0_u32, |number, &at| (number << 8) + u32::from(*part.get(at).unwrap_or(&0)));
        for (place, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let letter = if place <= part.len() { LETTERS[(number >> shift) as usize % 64] } else { b'=' };
            text.push(letter.into());
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::area;

    const NO_JPEG: Jpeg<'static> = &|_, _, _| None;

    fn picture(width: u32, height: u32, scale: f64, color: impl Fn(u32, u32) -> [u8; 4]) -> Picture {
        let color = &color;
        let pixels = (0..height).flat_map(|y| (0..width).flat_map(move |x| color(x, y))).collect();
        Picture::new(width, height, scale, pixels).unwrap()
    }

    fn bytes(text: &str) -> Vec<u8> {
        let value = |letter: u8| match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            _ => 63,
        };
        let letters: Vec<u32> = text.trim_end_matches('=').bytes().map(|letter| value(letter).into()).collect();
        let part = |letters: &[u32]| {
            let number = [0, 1, 2, 3].iter().fold(0_u32, |number, &at| (number << 6) + *letters.get(at).unwrap_or(&0));
            number.to_be_bytes()[1..letters.len()].to_vec()
        };
        letters.chunks(4).flat_map(part).collect()
    }

    /// The size, and red, green and blue of every pixel.
    fn decoded(image: &Image) -> (usize, usize, Vec<[u8; 3]>) {
        assert_eq!(image.media_type, "image/png");
        let file = bytes(&image.base64);
        let mut reader = png::Decoder::new(std::io::Cursor::new(file)).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgb);
        (info.width as usize, info.height as usize, pixels.as_chunks::<3>().0.to_vec())
    }

    #[test]
    fn writes_bytes_as_letters() {
        for (text, expected) in
            [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE=")]
        {
            assert_eq!(base64(text.as_bytes()), expected);
            assert_eq!(bytes(expected), text.as_bytes());
        }
        assert_eq!(base64(&[0xFB, 0xEF, 0xFF]), "++//");
    }

    /// White on the left and black on the right, with a pattern of single red pixels that nobody may recognize later.
    #[test]
    fn covers_what_is_nobodys_business() {
        let secret = area(100.0, 60.0, 200.0, 40.0);
        let picture = picture(1200, 400, 2.0, |x, y| match secret.contains((x as f32, y as f32)) {
            true if (x + y).is_multiple_of(2) => [0, 0, 255, 255],
            true => [255; 4],
            false if x < 600 => [255; 4],
            false => [0, 0, 0, 255],
        });
        let (width, height, pixels) = decoded(&copy(&picture, &[secret], NO_JPEG).unwrap());
        assert_eq!((width, height), (750, 250));
        // Nothing red is left, neither in the box nor around it.
        assert!(pixels.iter().all(|[red, green, blue]| red == green && green == blue));
        assert_eq!(
            [pixels[50 * 750 + 125], pixels[200 * 750 + 300], pixels[200 * 750 + 600]],
            [[0x60; 3], [255; 3], [0; 3]]
        );
    }

    #[test]
    fn stays_small_enough_and_never_grows() {
        let size = |width, height, scale| {
            let image = copy(&picture(width, height, scale, |x, _| [x as u8, 9, 9, 255]), &[], NO_JPEG).unwrap();
            let (width, height, _) = decoded(&image);
            (width, height)
        };
        assert_eq!(size(5120, 400, 1.0), (2048, 160));
        assert_eq!(size(120, 60, 1.0), (120, 60));
        assert_eq!(size(1, 1, 2.0), (1, 1));
    }

    #[test]
    fn a_picture_full_of_noise_becomes_smaller() {
        let mut seed = 1_u32;
        let pixels = (0..1600 * 1200 * 4).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        });
        let picture = Picture::new(1600, 1200, 1.0, pixels.collect()).unwrap();
        let image = copy(&picture, &[], NO_JPEG).unwrap();
        assert!(image.base64.len() <= LARGEST.div_ceil(3) * 4);
        assert!(decoded(&image).0 < 1600);
    }

    #[test]
    fn averages_whole_and_partial_pixels() {
        let grey = |levels: &'static [u8]| {
            move |x: u32, _: u32| {
                let level = levels[x as usize];
                [level, level, level, 255]
            }
        };
        let levels =
            |picture: &Picture, width| shrunk(picture, width, 1).iter().step_by(4).copied().collect::<Vec<u8>>();
        assert_eq!(levels(&picture(4, 1, 1.0, grey(&[0, 100, 200, 40])), 2), [50, 120]);
        // The one in the middle belongs to both.
        assert_eq!(levels(&picture(3, 1, 1.0, grey(&[0, 90, 240])), 2), [30, 190]);
        assert_eq!(levels(&picture(3, 1, 1.0, grey(&[0, 90, 240])), 3), [0, 90, 240]);
        for (length, count) in [(1, 1), (7, 3), (5, 4), (1000, 999), (3840, 2048)] {
            let mut sums = spans(length, count).into_iter().map(|span| span.shares.iter().sum::<f32>());
            assert!(sums.all(|sum| (sum - 1.0).abs() < 1e-3), "{count} of {length}");
        }
    }

    #[test]
    fn the_system_may_have_a_better_format() {
        let jpeg: Jpeg<'_> =
            &|pixels, width, height| (pixels.len() as u32 == width * height * 4).then(|| vec![1, 2, 3]);
        let image = blank(jpeg).unwrap();
        assert_eq!((image.base64.as_str(), image.media_type.as_str()), ("AQID", "image/jpeg"));
        assert_eq!(decoded(&blank(NO_JPEG).unwrap()).2[0], [0xE0; 3]);
    }
}
