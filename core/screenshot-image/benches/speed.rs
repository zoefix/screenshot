//! What has to keep up with the pointer and with scrolling: `cargo bench --package screenshot-image`.

use std::hint::black_box;
use std::time::Instant;
use std::{env, fs, process};

use screenshot_image::{Image, ImageMut, Rect, Redaction, RedactionMode, Stitcher, redact, text_line_at};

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
}

/// Prints the median of several rounds.
fn measure<T>(name: &str, mut work: impl FnMut() -> T) {
    let mut times: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            black_box(work());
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
