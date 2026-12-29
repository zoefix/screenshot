//! What the user waits for, measured on a 5K screen: `cargo bench --package screenshot-codec`.

use std::hint::black_box;
use std::time::Instant;

use screenshot_codec::{PngOptions, WebpOptions, encode_png, encode_webp};
use screenshot_image::{ElementMap, Image, Look, Padding, Rect, Renderer, Shadow};

const WIDTH: usize = 5120;
const HEIGHT: usize = 2880;
const ROUNDS: usize = 11;

fn main() {
    let pixels = draw_screen();
    let screen = Image::new(&pixels, WIDTH, HEIGHT, WIDTH * 4).unwrap();
    let look = Look {
        scale: 2.0,
        corner_radius: 16.0,
        shadow: Shadow { sigma: 20.0, offset_y: 18.0, opacity: 0.715 },
        padding: Padding { top: 38.0, left: 56.0, bottom: 74.0, right: 56.0 },
        ..Look::default()
    };

    let canvas = look.canvas(WIDTH, HEIGHT).unwrap();
    let mut output = vec![0; canvas.width * canvas.height * 4];
    measure("draw the look", || Renderer::new(screen, &look).unwrap().render(&mut output, canvas.width * 4));

    for effort in [1, 2, 4, 6, 9] {
        let options = PngOptions { color_profile: None, pixels_per_point: 2.0, effort };
        let mut size = 0;
        measure(&format!("PNG, effort {effort}"), || size = encode_png(&screen, None, &options).unwrap().len());
        println!("{:>40} KB", size / 1024);
    }
    let options = PngOptions { color_profile: None, pixels_per_point: 2.0, effort: 4 };
    measure("PNG of the look", || encode_png(&screen, Some(&look), &options));

    let lossy = WebpOptions { color_profile: None, quality: 90.0, lossless: false };
    measure("WebP", || encode_webp(&screen, &lossy));

    measure("find the edges on a screen", || ElementMap::new(&screen, 2.0));
    let map = ElementMap::new(&screen, 2.0).unwrap();
    let bounds = Rect { x: 0, y: 0, width: WIDTH as i32, height: HEIGHT as i32 };
    for (x, y) in [(300, 300), (2560, 1440), (4000, 2000)] {
        measure(&format!("boxes around {x}, {y}"), || map.at(x, y, bounds));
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
    println!("{name:<30} {:>8.2} ms", times[ROUNDS / 2]);
}

/// Windows full of lines that look like text to a compressor, and a picture, on a gradient.
fn draw_screen() -> Vec<u8> {
    let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let (x, y) = (index % WIDTH, index / WIDTH);
        *pixel = [(x / 24) as u8, (y / 16) as u8, 120, 255];
    }
    let mut fill = |left: usize, top: usize, width: usize, height: usize, color: [u8; 4]| {
        for row in pixels.chunks_exact_mut(WIDTH).skip(top).take(height) {
            row[left..left + width].fill(color);
        }
    };
    let mut random = 7_u32;
    let mut next = |limit: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 16) as usize % limit
    };
    for (left, top, width, height) in [(160, 160, 2200, 2400), (2500, 200, 2400, 1500), (2900, 1500, 2000, 1200)] {
        fill(left, top, width, height, [255; 4]);
        fill(left, top, 440, height, [244, 242, 240, 255]);
        for line in (top + 60..top + height - 60).step_by(44) {
            let mut x = left + 480;
            while x + 80 < left + width {
                // A stem and two strokes for every letter.
                let (letter, tall) = (8 + next(12), 14 + next(10));
                fill(x, line + 24 - tall, 3, tall, [40, 40, 40, 255]);
                fill(x, line + 12, letter, 2, [40, 40, 40, 255]);
                fill(x, line + 22, letter, 2, [40, 40, 40, 255]);
                x += letter + 5 + if next(6) == 0 { 12 } else { 0 };
            }
        }
    }
    for y in 1700..2500 {
        for x in 3400..4600 {
            let light = ((x - 3400) / 8 + (y - 1700) / 9) as u8;
            let grain = next(9) as u8;
            fill(x, y, 1, 1, [light.wrapping_add(grain), light / 2 + grain, 200 - light / 2, 255]);
        }
    }
    pixels.into_flattened()
}
