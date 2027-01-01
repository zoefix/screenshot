//! Compares every kind of mark with what the app for macOS makes of the same document.
//!
//! The pictures in `spec/fixtures/marks` come from `ScreenshotProbe marks`, the documents from the example `scenes` of the
//! model. With `MARKS_OUTPUT` set to a folder, the pictures of Windows and their differences are written there.

#![cfg(windows)]

use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};

use screenshot_model::{MarkArea, MarkCommand, MarkDocument};
use screenshot_painter::{Easel, Picture};

const WIDTH: usize = 480;
const HEIGHT: usize = 320;
const SCALE: f64 = 2.0;

/// How different two pictures are. Edges are smoothed a little differently on each system, which nobody can see.
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// Of all channels, from 0 to 255.
    mean: f64,
    /// The share of pixels with a channel that is off by more than 16.
    clearly_off: f64,
}

const SHAPES: Limits = Limits { mean: 0.45, clearly_off: 0.005 };
/// Every system enlarges in its own way.
const LENSES: Limits = Limits { mean: 1.0, clearly_off: 0.006 };

/// Something like a page with text. `MarksCheck.swift` has the same.
fn background() -> Picture {
    let mut pixels = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (row, column) = (y / 12, x / 4);
            let is_ink = row % 2 == 1 && (2..10).contains(&(y % 12)) && (column * 37 + row * 11) % 7 < 5;
            let paper = [250, 240 - (y * 50 / HEIGHT) as u8, 235 - (x * 60 / WIDTH) as u8, 255];
            pixels.extend(if is_ink { [56, 44, 40, 255] } else { paper });
        }
    }
    Picture::new(WIDTH, HEIGHT, pixels).expect("the right number of pixels")
}

/// `MARKS_FIXTURES` is for a test that runs on another computer than the one that has compiled it.
fn folder() -> PathBuf {
    let here = || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/fixtures/marks");
    std::env::var_os("MARKS_FIXTURES").map_or_else(here, PathBuf::from)
}

fn read(path: &Path) -> Vec<[u8; 3]> {
    let file = File::open(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!((info.width as usize, info.height as usize), (WIDTH, HEIGHT));
    let samples = info.color_type.samples();
    bytes[..info.buffer_size()].chunks_exact(samples).map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect()
}

fn write(name: &str, pixels: impl Iterator<Item = [u8; 3]>) {
    let Some(folder) = std::env::var_os("MARKS_OUTPUT") else { return };
    fs::create_dir_all(&folder).unwrap();
    let file = BufWriter::new(File::create(Path::new(&folder).join(format!("{name}.png"))).unwrap());
    let mut encoder = png::Encoder::new(file, WIDTH as u32, HEIGHT as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&pixels.flatten().collect::<Vec<u8>>()).unwrap();
}

/// Where letters are, which every system draws with its own font. Their shadows reach a little further.
fn words(document: &MarkDocument) -> Vec<MarkArea> {
    let place = |command: &MarkCommand| {
        let MarkCommand::Text { area, shadow, .. } = command else { return None };
        let room = if *shadow { 10.0 } else { 2.0 };
        Some(MarkArea {
            x: area.x - room,
            y: area.y - room,
            width: area.width + 2.0 * room,
            height: area.height + 2.0 * room,
        })
    };
    document.marks().iter().flat_map(|mark| mark.commands.iter().filter_map(place)).collect()
}

fn compare(name: &str, limits: Limits) {
    let json = fs::read_to_string(folder().join(format!("{name}.json"))).unwrap();
    let mut document = MarkDocument::from_json(&json).unwrap();
    let mut picture = background();
    Easel::new().unwrap().flatten(&mut document, &mut picture, (0.0, 0.0), SCALE).unwrap();
    let ours: Vec<[u8; 3]> = picture.pixels.chunks_exact(4).map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect();
    write(name, ours.iter().copied());

    let theirs = read(&folder().join(format!("{name}.png")));
    let words = words(&document);
    let is_word = |index: usize| {
        let (x, y) = ((index % WIDTH) as f64 / SCALE, (index / WIDTH) as f64 / SCALE);
        words.iter().any(|area| x >= area.x && y >= area.y && x < area.x + area.width && y < area.y + area.height)
    };
    let differences: Vec<u8> =
        ours.iter()
            .zip(&theirs)
            .enumerate()
            .map(|(index, (a, b))| {
                if is_word(index) {
                    0
                } else {
                    (0..3).map(|channel| a[channel].abs_diff(b[channel])).max().unwrap_or(0)
                }
            })
            .collect();
    write(&format!("{name} difference"), differences.iter().map(|&value| [value.saturating_mul(4); 3]));

    let count = differences.len() as f64;
    let mean = differences.iter().map(|&value| f64::from(value)).sum::<f64>() / count;
    let share = |limit: u8| differences.iter().filter(|&&value| value > limit).count() as f64 / count;
    let largest = differences.iter().max().copied().unwrap_or(0);
    println!(
        "{name}: mean {mean:.3}, off by more than 4: {:.3}%, by more than 16: {:.3}%, at most {largest}",
        100.0 * share(4),
        100.0 * share(16)
    );
    assert!(mean <= limits.mean && share(16) <= limits.clearly_off, "{name} looks different, see above");
}

#[test]
fn arrows() {
    compare("arrows", SHAPES);
}

#[test]
fn shapes() {
    compare("shapes", SHAPES);
}

#[test]
fn strokes() {
    compare("strokes", SHAPES);
}

#[test]
fn highlights() {
    compare("highlights", SHAPES);
}

#[test]
fn redactions() {
    // The core paints these, so there is no difference at all.
    compare("redactions", Limits { mean: 0.0, clearly_off: 0.0 });
}

#[test]
fn spotlights() {
    compare("spotlights", SHAPES);
}

#[test]
fn lenses() {
    compare("lenses", LENSES);
}

#[test]
fn words_and_numbers() {
    compare("words", SHAPES);
}

#[test]
fn everything_at_once() {
    compare("everything", LENSES);
}
