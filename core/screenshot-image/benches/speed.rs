//! What has to keep up with the pointer and with scrolling: `cargo bench --package screenshot-image`.

use std::hint::black_box;
use std::time::Instant;
use std::{env, fs, process};

use screenshot_image::{
    Image, ImageMut, Pixel, Rect, Redaction, RedactionMode, Stitcher, erase_text, redact, text_line_at, text_look,
};

/// Pictures of a window on a display with two pixels per point.
const WIDTH: usize = 2000;
const HEIGHT: usize = 1600;
const STRIDE: usize = WIDTH * 4;
const SCALE: f64 = 2.0;

/// How far the page moves from one picture to the next.
const STEP: usize = 280;
const ROUNDS: usize = 21;

fn main() {
    let mut page = draw_page(HEIGHT + ROUNDS * STEP);

    let path = env::temp_dir().join(format!("screenshot-speed-{}", process::id()));
    fs::write(&path, "").unwrap();
    let mut stitcher = Stitcher::new(&path, WIDTH, HEIGHT, false, SCALE).unwrap();
    let mut position = 0;
    measure("add a picture to a long image", || {
        let view = &page[position * STRIDE..][..HEIGHT * STRIDE];
        position += STEP;
        stitcher.add(&Image::new(view, WIDTH, HEIGHT, STRIDE).unwrap())
    });
    drop(stitcher);

    let screen = Image::new(&page, WIDTH, HEIGHT, STRIDE).unwrap();
    measure("find a line of text", || text_line_at(&screen, SCALE, 1000, 800));

    let mut screen = ImageMut::new(&mut page, WIDTH, HEIGHT, STRIDE).unwrap();
    let area = Rect { x: 500, y: 500, width: 1000, height: 600 };
    for (name, mode) in [("pixelate", RedactionMode::Pixelate), ("blur", RedactionMode::Blur)] {
        let redaction = Redaction { mode, strength: 0.5, scale: SCALE, seed: 1 };
        measure(&format!("{name} 1000 × 600 pixels"), || redact(&mut screen, area, &redaction));
    }

    let (width, height) = (2560, 1440);
    let lines: Vec<Rect> =
        (0..200).map(|line| Rect { x: 40 + line % 4 * 630, y: 20 + line / 4 * 28, width: 590, height: 20 }).collect();
    let mut display = vec![[255; 4]; width * height];
    for line in &lines {
        write_line(&mut display, width, line, [40, 40, 40, 255]);
    }
    measure_prepared("take 200 lines off a display", || display.clone(), |pixels| erased(pixels, width, &lines));
    let screen = Image::new(display.as_flattened(), width, height, width * 4).unwrap();
    measure("tell what a line looks like", || text_look(&screen, lines[90], SCALE, false));

    let line = Rect { x: 100, y: 100, width: 600, height: 60 };
    let mut photo = draw_photo(800, 260);
    write_line(&mut photo, 800, &line, [255; 4]);
    measure_prepared("take a line off a photo", || photo.clone(), |pixels| erased(pixels, 800, &[line]));
}

/// The picture without the text in the boxes.
fn erased(mut pixels: Vec<Pixel>, width: usize, lines: &[Rect]) -> Vec<Pixel> {
    let height = pixels.len() / width;
    let mut image = ImageMut::new(pixels.as_flattened_mut(), width, height, width * 4).unwrap();
    erase_text(&mut image, lines, SCALE).unwrap();
    pixels
}

/// Prints the median of several rounds.
fn measure<T>(name: &str, mut work: impl FnMut() -> T) {
    measure_prepared(name, || (), |()| work());
}

/// The same for work that changes what it is given. To make a new one each time does not count.
fn measure_prepared<I, T>(name: &str, mut prepare: impl FnMut() -> I, mut work: impl FnMut(I) -> T) {
    let mut times: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let input = prepare();
            let start = Instant::now();
            let _output = black_box(work(input));
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("{name:<32} {:>8.2} ms", times[ROUNDS / 2]);
}

/// White paper with lines that look like text: a stem and two strokes for every letter.
fn draw_page(height: usize) -> Vec<u8> {
    let mut pixels = vec![[255_u8; 4]; WIDTH * height];
    let mut fill = |left: usize, top: usize, width: usize, height: usize| {
        for row in pixels.chunks_exact_mut(WIDTH).skip(top).take(height) {
            row[left..left + width].fill([40, 40, 40, 255]);
        }
    };
    let mut random = 7_u32;
    let mut next = |limit: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) as usize % limit
    };
    for line in (40..height - 40).step_by(44) {
        let mut x = 60;
        while x + 120 < WIDTH {
            let (letter, tall) = (8 + next(12), 14 + next(10));
            fill(x, line + 24 - tall, 3, tall);
            fill(x, line + 12, letter, 2);
            fill(x, line + 22, letter, 2);
            x += letter + 5 + if next(6) == 0 { 12 } else { 0 };
        }
    }
    pixels.into_flattened()
}

/// Fills a box with letters of different widths: a stem and two strokes with smooth edges.
fn write_line(pixels: &mut [Pixel], width: usize, line: &Rect, ink: Pixel) {
    let [left, top, columns, height] = [line.x, line.y, line.width, line.height].map(|side| side as usize);
    let mut fill = |x: usize, y: usize, columns: usize, rows: usize| {
        for row in pixels.chunks_exact_mut(width).skip(y).take(rows) {
            for (place, pixel) in row[x..x + columns].iter_mut().enumerate() {
                let is_edge = place == 0 || place + 1 == columns;
                for (channel, ink) in pixel.iter_mut().zip(ink) {
                    *channel = if is_edge { channel.midpoint(ink) } else { ink };
                }
            }
        }
    };
    let stroke = height / 8;
    let mut x = left;
    for letter in 0.. {
        let letter = height / 3 + letter * 7 % (height / 3);
        if x + letter > left + columns {
            break;
        }
        fill(x, top, stroke + 2, height);
        fill(x, top + height / 2, letter, stroke);
        fill(x, top + height - stroke, letter, stroke);
        x += letter + height / 5;
    }
}

/// Something like a photo: waves of light with a little grain.
fn draw_photo(width: usize, height: usize) -> Vec<Pixel> {
    let mut random = 7_u32;
    (0..width * height)
        .map(|index| {
            let (x, y) = ((index % width) as f32, (index / width) as f32);
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let waves = 40.0 * (x / 37.0 + (y / 23.0).sin()).sin() + 25.0 * (y / 11.0 - x / 53.0).cos();
            let light = 110.0 + waves + (random >> 28) as f32;
            [light * 0.7, light * 0.85, light, 255.0].map(|level| level as u8)
        })
        .collect()
}
