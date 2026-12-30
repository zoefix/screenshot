//! How long it takes to make an animation of a recording, and how large it is:
//! `cargo bench --package screenshot-codec --bench animation`.

use std::time::Instant;

use screenshot_codec::{Animation, AnimationFormat};
use screenshot_image::Image;

#[path = "../src/animation/tests/recordings.rs"]
mod recordings;

use recordings::Recording;

const WIDTH: usize = 1000;
const HEIGHT: usize = 700;
const PICTURES: usize = 45;

fn main() {
    println!("{PICTURES} pictures of {WIDTH} × {HEIGHT} pixels");
    for recording in Recording::all(WIDTH, HEIGHT, PICTURES) {
        println!("\n{}", recording.name);
        let pictures: Vec<Vec<u8>> = (0..recording.pictures).map(|index| recording.picture(index)).collect();
        for (format, quality) in [
            (AnimationFormat::Gif, 1.0),
            (AnimationFormat::Gif, 0.8),
            (AnimationFormat::Gif, 0.5),
            (AnimationFormat::Webp, 0.8),
            (AnimationFormat::Apng, 1.0),
        ] {
            measure(&recording, &pictures, format, quality);
        }
    }
}

fn measure(recording: &Recording, pictures: &[Vec<u8>], format: AnimationFormat, quality: f64) {
    let mut size = 0;
    let start = Instant::now();
    let write = |bytes: &[u8]| {
        size += bytes.len();
        true
    };
    let mut animation = Animation::new(format, recording.width, recording.height, quality, write).unwrap();
    for picture in pictures {
        let picture = Image::new(picture, recording.width, recording.height, recording.width * 4).unwrap();
        animation.add(&picture, recording.milliseconds).unwrap();
    }
    animation.finish().unwrap();
    drop(animation);
    let rate = pictures.len() as f64 / start.elapsed().as_secs_f64();
    println!("  {:<18} {rate:>8.0} pictures per second {:>8} KB", format!("{format:?}, {quality}"), size / 1024);
}
