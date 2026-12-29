use std::io::Cursor;

use ::png::{ColorType, Decoder, Info, Unit};
use screenshot_image::{Backdrop, ColorStop, Padding, Shadow};

use super::*;
use crate::alpha::straighten;

const OPTIONS: PngOptions<'static> = PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 4 };

/// Bands of flat color, repeated rows, a pattern and noise, premultiplied.
fn picture(width: usize, height: usize, alpha: fn(usize, usize) -> u8) -> Vec<u8> {
    let mut noise = 1_u32;
    let mut data = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let color = match y / 40 % 4 {
                0 => [240, 240, 240],
                1 => [(x / 3) as u8, (x / 7) as u8, 90],
                2 => [(x + y) as u8, (y * 2) as u8, (x * y / 50) as u8],
                _ => [(noise >> 24) as u8, (noise >> 16) as u8, (noise >> 8) as u8],
            };
            let alpha = alpha(x, y);
            data.extend(color.map(|channel| (u32::from(channel) * u32::from(alpha) / 255) as u8));
            data.push(alpha);
        }
    }
    data
}

fn opaque(_: usize, _: usize) -> u8 {
    255
}

fn translucent_in_places(x: usize, y: usize) -> u8 {
    if (x / 20 + y / 30).is_multiple_of(3) { (x * 7 + y) as u8 } else { 255 }
}

fn decode(png: &[u8]) -> (Info<'static>, Vec<u8>) {
    let mut decoder = Decoder::new(Cursor::new(png));
    decoder.ignore_checksums(false);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    reader.finish().unwrap();
    (reader.info().clone(), pixels)
}

/// What a PNG of these pixels has to contain.
fn expected(data: &[u8], channels: usize) -> Vec<u8> {
    let (pixels, _) = data.as_chunks::<4>();
    let ordered = pixels.iter().map(|pixel| {
        let [blue, green, red, alpha] = straighten(*pixel);
        [red, green, blue, alpha]
    });
    ordered.flat_map(|pixel| pixel.into_iter().take(channels)).collect()
}

fn check(width: usize, height: usize, effort: u8, alpha: fn(usize, usize) -> u8) {
    let data = picture(width, height, alpha);
    let image = Image::new(&data, width, height, width * 4).unwrap();
    let png = encode_png(&image, None, &PngOptions { effort, ..OPTIONS }).unwrap();
    let (info, pixels) = decode(&png);
    assert_eq!((info.width as usize, info.height as usize), (width, height));
    let (color, channels) = if image.is_opaque() { (ColorType::Rgb, 3) } else { (ColorType::Rgba, 4) };
    assert_eq!(info.color_type, color);
    assert!(pixels == expected(&data, channels), "{width} × {height} at effort {effort}");
}

fn kinds(png: &[u8]) -> Vec<String> {
    assert_eq!(png[..8], SIGNATURE);
    let mut kinds = Vec::new();
    let mut rest = &png[8..];
    while let Some(([a, b, c, d, kind @ ..], tail)) = rest.split_first_chunk::<8>() {
        kinds.push(String::from_utf8_lossy(kind).into_owned());
        rest = &tail[u32::from_be_bytes([*a, *b, *c, *d]) as usize + 4..];
    }
    kinds
}

#[test]
fn survives_a_round_trip_at_any_size() {
    for (width, height) in [(1, 1), (1, 700), (700, 1), (3, 5), (257, 33), (331, 170)] {
        check(width, height, 4, opaque);
        check(width, height, 4, translucent_in_places);
    }
}

#[test]
fn survives_a_round_trip_at_any_effort() {
    for effort in 1..=9 {
        check(150, 170, effort, opaque);
        check(150, 170, effort, translucent_in_places);
    }
}

#[test]
fn joins_many_strips() {
    check(1000, 700, 1, opaque);
    check(1000, 700, 4, opaque);
    check(900, 600, 4, translucent_in_places);
    // Rows longer than a strip.
    check(100_000, 9, 4, translucent_in_places);
}

#[test]
fn reads_rows_through_the_stride() {
    let data = picture(41, 30, opaque);
    let mut padded = Vec::new();
    for row in data.chunks_exact(41 * 4) {
        padded.extend_from_slice(row);
        padded.extend_from_slice(&[9; 20]);
    }
    let image = Image::new(&padded, 41, 30, 41 * 4 + 20).unwrap();
    let (_, pixels) = decode(&encode_png(&image, None, &OPTIONS).unwrap());
    assert!(pixels == expected(&data, 3));
}

#[test]
fn encodes_the_finished_look() {
    let data = picture(300, 200, opaque);
    let image = Image::new(&data, 300, 200, 1200).unwrap();
    let white = [ColorStop { position: 0.0, red: 255, green: 255, blue: 255, alpha: 255 }];
    let transparent = Look {
        scale: 2.0,
        corner_radius: 16.0,
        shadow: Shadow { sigma: 20.0, offset_y: 18.0, opacity: 0.715 },
        padding: Padding { top: 38.0, left: 56.0, bottom: 74.0, right: 56.0 },
        ..Look::default()
    };
    let covered = Look { backdrop: Backdrop::Colors { stops: &white, angle: 0.0 }, ..transparent };
    for (look, color, channels) in [(transparent, ColorType::Rgba, 4), (covered, ColorType::Rgb, 3)] {
        let renderer = Renderer::new(image, &look).unwrap();
        let canvas = renderer.canvas();
        let mut rendered = vec![0; canvas.width * canvas.height * 4];
        renderer.render(&mut rendered, canvas.width * 4).unwrap();

        let (info, pixels) = decode(&encode_png(&image, Some(&look), &OPTIONS).unwrap());
        assert_eq!((info.width as usize, info.height as usize), (canvas.width, canvas.height));
        assert_eq!(info.color_type, color);
        assert!(pixels == expected(&rendered, channels));
    }
}

#[test]
fn writes_the_profile_and_the_resolution() {
    let data = picture(20, 10, opaque);
    let image = Image::new(&data, 20, 10, 80).unwrap();
    let profile: Vec<u8> = (0..3000).map(|index| (index % 7 * 30) as u8).collect();
    let options = PngOptions { color_profile: Some(&profile), pixels_per_point: 2.0, ..OPTIONS };
    let png = encode_png(&image, None, &options).unwrap();
    assert_eq!(kinds(&png), ["IHDR", "iCCP", "pHYs", "IDAT", "IDAT", "IEND"]);
    let (info, _) = decode(&png);
    assert_eq!(info.icc_profile.as_deref(), Some(&profile[..]));
    let resolution = info.pixel_dims.unwrap();
    assert_eq!((resolution.xppu, resolution.yppu), (5669, 5669));
    assert!(matches!(resolution.unit, Unit::Meter));

    let png = encode_png(&image, None, &OPTIONS).unwrap();
    assert_eq!(kinds(&png), ["IHDR", "sRGB", "IDAT", "IDAT", "IEND"]);
    assert!(decode(&png).0.srgb.is_some());
}

#[test]
fn rejects_options_that_make_no_sense() {
    let data = [0; 4];
    let image = Image::new(&data, 1, 1, 4).unwrap();
    let encode = |options: PngOptions<'_>, look: &Look<'_>| encode_png(&image, Some(look), &options);
    let plain = Look::default();
    for effort in [0, 10, 255] {
        assert_eq!(encode(PngOptions { effort, ..OPTIONS }, &plain), Err(EncodeError::InvalidArgument));
    }
    for pixels_per_point in [-1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(encode(PngOptions { pixels_per_point, ..OPTIONS }, &plain), Err(EncodeError::InvalidArgument));
    }
    assert_eq!(encode(OPTIONS, &Look { scale: f64::NAN, ..plain }), Err(EncodeError::InvalidArgument));
    assert!(encode(OPTIONS, &plain).is_ok());
}
