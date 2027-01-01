//! What is around an image, and that everybody gets the same. Many of the numbers are those of
//! `FinishedLookTests.swift`.

use std::fs;
use std::io;

use screenshot_settings::{BackdropChoice, OutputStyle, Settings, key};

use super::*;
use crate::encoder::Reply;
use crate::look::{Backdrop as Behind, Padding};
use crate::style::Style;
use crate::testing::{Folder, Here, Pretended, decoded};
use crate::{FileOrder, Surroundings};

/// Whoever is asked here is asked for nothing.
struct Nobody;

impl Encoder for Nobody {
    fn ask(&self, job: &Job, _: &[&[u8]]) -> io::Result<Reply> {
        panic!("there is no need for {job:?}")
    }
}

/// Always says the same, or nothing at all.
struct Parrot(Option<Reply>);

impl Encoder for Parrot {
    fn ask(&self, _: &Job, _: &[&[u8]]) -> io::Result<Reply> {
        self.0.clone().ok_or_else(|| io::ErrorKind::TimedOut.into())
    }
}

/// 200 by 100 points at two pixels per point.
fn red() -> Shot {
    Shot { pixels: [0, 0, 255, 255].repeat(400 * 200), width: 400, height: 200, scale: 2.0, is_shaped: false }
}

/// The upper half is blue, the lower one red.
fn halves() -> Shot {
    let half = 300 * 100;
    let pixels = [[200, 80, 10, 255].repeat(half), [20, 30, 220, 255].repeat(half)].concat();
    Shot { pixels, width: 300, height: 200, scale: 1.0, is_shaped: false }
}

/// As the app comes.
fn usual() -> Style {
    Style::new(&Settings::default(), &Surroundings::default(), None)
}

fn paper() -> OutputLook {
    let backdrop = Some(Behind::chosen(BackdropChoice::Paper, ""));
    OutputLook { backdrop, padding: Padding::all(40.0), ..OutputLook::default() }
}

fn style(look: OutputLook) -> Style {
    Style { look, is_reduced: false, picture: None }
}

fn copied(style: Style) -> Order {
    Order { style, for_clipboard: true, file: None, thumbnail: None }
}

fn saved(style: Style, folder: &Folder, format: ImageFormat) -> Order {
    let path = folder.path.join(format!("Shot.{}", format.extension()));
    Order { style, for_clipboard: false, file: Some(FileOrder { path, format, quality: 0.9 }), thumbnail: None }
}

/// Of an image that is this wide.
fn at(pixels: &[[u8; 4]], width: u32, x: u32, y: u32) -> [u8; 4] {
    pixels[(y * width + x) as usize]
}

#[test]
fn the_image_is_transparent_around_the_corners() {
    let finished = finish(&Nobody, halves(), &copied(usual())).unwrap();
    let (size, pixels) = decoded(&finished.png);
    // 28 points on the left and on the right, 19 above and 37 below.
    assert_eq!((size, finished.size), ((300 + 56, 200 + 56), (356, 256)));
    let at = |x, y| at(&pixels, 356, x, y);
    assert_eq!((at(178, 60), at(178, 180)), ([10, 80, 200, 255], [220, 30, 20, 255]));
    assert_eq!(at(0, 0)[3], 0);
    // Right at the corner there is only shadow.
    assert!((1..255).contains(&at(28, 19)[3]) && at(28, 19)[..3] == [0, 0, 0], "{:?}", at(28, 19));
    assert_eq!((finished.thumbnail, finished.file), (None, None));
}

#[test]
fn the_bitmap_is_opaque_and_begins_at_the_bottom() {
    let bitmap = finish(&Nobody, halves(), &copied(usual())).unwrap().bitmap;
    let header: Vec<u32> = bitmap[..40].as_chunks().0.iter().map(|part| u32::from_le_bytes(*part)).collect();
    assert_eq!(header[..5], [40, 356, 256, 1 | 32 << 16, 0]);
    assert_eq!(bitmap.len(), 40 + 356 * 256 * 4);
    let pixels = bitmap[40..].as_chunks::<4>().0;
    let at = |x: u32, y: u32| at(pixels, 356, x, 255 - y);
    assert_eq!((at(178, 60), at(178, 180)), ([200, 80, 10, 255], [20, 30, 220, 255]));
    assert_eq!(at(0, 0), [255; 4]);
    assert!(pixels.iter().all(|pixel| pixel[3] == 255));
}

#[test]
fn the_file_has_the_ratio() {
    let look = OutputLook { ratio: Some(1.0), ..paper() };
    let (size, pixels) = decoded(&finish(&Nobody, red(), &copied(style(look))).unwrap().png);
    assert_eq!(size, (560, 560));
    let at = |x, y| at(&pixels, 560, x, y);
    assert_eq!((at(280, 280), at(80, 180)), ([255, 0, 0, 255], [255, 0, 0, 255]));
    assert!(at(280, 179)[1] > 200 && at(280, 380)[1] > 200, "in the middle");
}

/// However little room there is, the shadow has faded away where the file ends.
#[test]
fn nothing_cuts_the_shadow_off() {
    for (points, width, height) in
        [(0.0, 400, 200), (2.0, 408, 208), (14.0, 456, 256), (28.0, 512, 312), (56.0, 624, 424)]
    {
        let mut settings = Settings::default();
        settings.set(&key::SHADOW_ROOM, points);
        let style = Style::new(&settings, &Surroundings::default(), Some(OutputStyle::Transparent));
        let bottom = (style.look.padding.bottom * 2.0).round() as u32;
        let (size, pixels) = decoded(&finish(&Nobody, red(), &copied(style)).unwrap().png);
        assert_eq!(size, (width, height));
        if points == 0.0 {
            continue;
        }
        let opacity = |x, y| at(&pixels, width, x, y)[3];
        assert!((0..width).all(|x| opacity(x, 0) <= 2 && opacity(x, height - 1) <= 2), "{points}");
        assert!((0..height).all(|y| opacity(0, y) <= 2 && opacity(width - 1, y) <= 2), "{points}");
        let strongest = opacity(width / 2, height - bottom);
        assert!((60..=160).contains(&strongest), "{strongest} right below the image with {points}");
    }
}

#[test]
fn an_image_can_be_written_once_more() {
    let folder = Folder::new();
    let image = folder.path.join("finished.png");
    fs::write(&image, b"a PNG").unwrap();
    let order = |format: ImageFormat| {
        let path = folder.path.join(format!("Copy.{}", format.extension()));
        FileOrder { path, format, quality: 0.9 }
    };
    // The same format takes nobody.
    let copy = convert(&Nobody, &image, &order(ImageFormat::Png)).unwrap();
    assert_eq!(fs::read(copy).unwrap(), b"a PNG");

    let encoder = Here(Pretended { picture: Picture::new(1, 1, vec![0; 4]), ..Pretended::default() });
    let other = convert(&encoder, &image, &order(ImageFormat::Jpeg)).unwrap();
    assert_eq!(fs::read(other).unwrap(), Pretended::FILE);
    assert_eq!(encoder.0.written.borrow()[0].1.pixels(), [255; 4], "paper instead of nothing");
    let failure = convert(&encoder, &image, &order(ImageFormat::Avif)).unwrap_err();
    assert_eq!(failure.text, "error.save.format");
    assert!(!order(ImageFormat::Avif).path.exists());
}

#[test]
fn the_line_of_text_is_in_every_file() {
    let look = OutputLook { watermark: Some("Aurora".into()), ..paper() };
    let encoder = Here(Pretended::default());
    let (_, with) = decoded(&finish(&encoder, red(), &copied(style(look.clone()))).unwrap().png);
    let (size, without) = decoded(&finish(&Nobody, red(), &copied(style(paper()))).unwrap().png);
    assert_eq!(size, (560, 360));
    let rows: Vec<usize> = (0..360).filter(|y| with[y * 560..][..560] != without[y * 560..][..560]).collect();
    assert!(rows.len() > 10 && rows[0] >= 280, "{rows:?}");
    // Encoders of other formats get the same.
    let folder = Folder::new();
    finish(&encoder, red(), &saved(style(look), &folder, ImageFormat::Jpeg)).unwrap();
    let written = encoder.0.written.borrow();
    let caught = written[0].1.pixels().as_chunks::<4>().0;
    assert!(caught.iter().zip(&with).all(|(&[blue, green, red, _], pixel)| pixel[..3] == [red, green, blue]));
}

#[test]
fn a_thumbnail_is_the_whole_result_in_small() {
    let look = OutputLook { ratio: Some(9.0 / 16.0), ..paper() };
    let order = Order { thumbnail: Some((100, 100)), for_clipboard: false, ..copied(style(look)) };
    let finished = finish(&Nobody, red(), &order).unwrap();
    assert_eq!((finished.size, finished.png.len(), finished.bitmap.len()), ((560, 996), 0, 0));
    let small = finished.thumbnail.unwrap();
    assert_eq!((small.width, small.height, small.pixels.len()), (56, 100, 56 * 100 * 4));
    let pixels = small.pixels.as_chunks::<4>().0;
    assert_eq!(at(pixels, 56, 28, 50), [0, 0, 255, 255]);
    assert!(at(pixels, 56, 2, 2)[0] > 220 && at(pixels, 56, 28, 95)[0] > 220);
}

#[test]
fn a_picture_of_the_user_lies_behind_the_image() {
    let folder = Folder::new();
    let file = folder.path.join("picture");
    fs::write(&file, "something").unwrap();
    let look = OutputLook { backdrop: Some(Behind::Picture), ..paper() };
    let style = Style { picture: Some(file.clone()), ..style(look) };
    let blue = Picture::new(300, 300, [255, 0, 0, 255].repeat(300 * 300)).unwrap();
    let encoder = Here(Pretended { picture: Some(blue), ..Pretended::default() });
    let look_at = |encoder: &dyn Encoder| {
        let (size, pixels) = decoded(&finish(encoder, red(), &copied(style.clone())).unwrap().png);
        assert_eq!(size, (560, 360));
        (at(&pixels, 560, 5, 5), at(&pixels, 560, 280, 180))
    };
    let (blue, red, missing) = ([0, 0, 255, 255], [255, 0, 0, 255], [0x3A, 0x3D, 0x46, 255]);
    assert_eq!(look_at(&encoder), (blue, red));
    // It is something else, or gone.
    assert_eq!(look_at(&Here(Pretended::default())), (missing, red));
    fs::remove_file(&file).unwrap();
    assert_eq!(look_at(&Nobody), (missing, red));
}

#[test]
fn whoever_only_saves_gets_nothing_for_the_clipboard() {
    let folder = Folder::new();
    let png = finish(&Nobody, halves(), &copied(usual())).unwrap().png;
    let order = saved(usual(), &folder, ImageFormat::Png);
    let finished = finish(&Nobody, halves(), &order).unwrap();
    assert!(finished.png.is_empty() && finished.bitmap.is_empty() && finished.thumbnail.is_none());
    assert_eq!(finished.file, Some(folder.path.join("Shot.png")));
    assert_eq!(fs::read(folder.path.join("Shot.png")).unwrap(), png);
    // The name is taken now.
    let again = finish(&Nobody, halves(), &order).unwrap();
    assert_eq!(again.file, Some(folder.path.join("Shot 2.png")));
}

#[test]
fn only_jpeg_has_white_where_nothing_is() {
    let folder = Folder::new();
    let encoder = Here(Pretended::default());
    for (format, corner) in [(ImageFormat::Jpeg, [255; 4]), (ImageFormat::Tiff, [0; 4]), (ImageFormat::Heic, [0; 4])] {
        let finished = finish(&encoder, halves(), &saved(usual(), &folder, format)).unwrap();
        assert_eq!(fs::read(finished.file.unwrap()).unwrap(), Pretended::FILE);
        let (written, picture) = encoder.0.written.borrow_mut().pop().unwrap();
        assert_eq!((written, picture.width(), picture.height()), (format, 356, 256));
        assert_eq!(picture.pixels()[..4], corner);
    }
}

#[test]
fn some_formats_need_nothing_from_the_system() {
    let folder = Folder::new();
    let encoder = Here(NoSystem);
    let read = |format| {
        let finished = finish(&encoder, halves(), &saved(usual(), &folder, format)).unwrap();
        fs::read(finished.file.unwrap()).unwrap()
    };
    let webp = read(ImageFormat::Webp);
    assert_eq!((&webp[..4], &webp[8..16], &webp[30..34]), (&b"RIFF"[..], &b"WEBPVP8X"[..], &b"ICCP"[..]));
    let pdf = read(ImageFormat::Pdf);
    // 96 pixels are an inch, and 72 units of a page as well.
    assert!(pdf.starts_with(b"%PDF-") && String::from_utf8_lossy(&pdf).contains("/MediaBox [0 0 267.000 192.000]"));
}

#[test]
fn one_pixel_per_point_is_enough_for_some() {
    let style = Style { is_reduced: true, ..style(paper()) };
    let (size, pixels) = decoded(&finish(&Nobody, red(), &copied(style.clone())).unwrap().png);
    assert_eq!((size, at(&pixels, 280, 140, 90)), ((280, 180), [255, 0, 0, 255]));
    // There is nothing to leave out.
    let shot = Shot { scale: 1.0, ..red() };
    assert_eq!(finish(&Nobody, shot, &copied(style)).unwrap().size, (480, 280));
}

#[test]
fn a_window_keeps_its_own_corners() {
    let mut window = halves();
    window.pixels[..4].fill(0);
    window.is_shaped = true;
    let (_, pixels) = decoded(&finish(&Nobody, window, &copied(usual())).unwrap().png);
    assert!(at(&pixels, 356, 28, 19)[3] < 40, "there is only shadow");
    assert_eq!(at(&pixels, 356, 29, 19), [10, 80, 200, 255]);
}

#[test]
fn what_is_no_shot_is_refused() {
    for shot in [
        Shot { width: 401, ..red() },
        Shot { width: 0, height: 0, pixels: Vec::new(), ..red() },
        Shot { scale: f64::NAN, ..red() },
        Shot { scale: 0.0, ..red() },
        // Finished it would be too large.
        Shot { width: 32_768, height: 1, pixels: vec![255; 32_768 * 4], ..red() },
    ] {
        assert_eq!(finish(&Nobody, shot, &copied(usual())).unwrap_err().text, "error.capture");
    }
}

#[test]
fn a_format_that_nobody_can_write_says_so() {
    let folder = Folder::new();
    let failure =
        finish(&Here(Pretended::default()), halves(), &saved(usual(), &folder, ImageFormat::Avif)).unwrap_err();
    assert_eq!(failure.text, "error.save.format");
    // WebP has no room for this many columns.
    let shot = Shot { width: 16_384, height: 1, pixels: vec![255; 16_384 * 4], scale: 1.0, is_shaped: false };
    let order = saved(style(OutputLook::default()), &folder, ImageFormat::Webp);
    assert_eq!(finish(&Here(NoSystem), shot, &order).unwrap_err().text, "error.save.format");
    assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 0);
}

#[test]
fn says_why_a_file_is_not_there() {
    let folder = Folder::new();
    let mut order = saved(usual(), &folder, ImageFormat::Png);
    order.file.as_mut().unwrap().path = folder.path.join("nowhere").join("Shot.png");
    let failure = finish(&Nobody, halves(), &order).unwrap_err();
    assert!(failure.text == "error.save.other" && !failure.detail.contains("nowhere"), "{failure}");
}

#[test]
fn nobody_believes_an_encoder_that_makes_no_sense() {
    let folder = Folder::new();
    let look = OutputLook { watermark: Some("Aurora".into()), ..paper() };
    let copied = Order { thumbnail: Some((56, 36)), ..copied(style(look.clone())) };
    let saved = saved(style(look), &folder, ImageFormat::Jpeg);
    let (width, height) = (560, 360);
    let answer = |thumbnail| Answer::Finished { width, height, png: 1, bitmap: 1, thumbnail, file: 0 };
    let bitmap = [bitmap::header(width, height, 2.0).to_vec(), vec![0; 560 * 360 * 4]].concat();
    let small = vec![0; 56 * 36 * 4];
    let right = vec![vec![1], bitmap.clone(), small.clone(), Vec::new()];
    assert!(finish(&Parrot(Some((answer(Some((56, 36))), right))), red(), &copied).is_ok());

    let mut other_header = bitmap.clone();
    other_header[4] += 1;
    for (thumbnail, parts) in [
        (Some((56, 36)), vec![Vec::new(), bitmap.clone(), small.clone(), Vec::new()]),
        (Some((56, 36)), vec![vec![1], bitmap[..99].to_vec(), small.clone(), Vec::new()]),
        (Some((56, 36)), vec![vec![1], other_header, small.clone(), Vec::new()]),
        (Some((36, 56)), vec![vec![1], bitmap.clone(), small.clone(), Vec::new()]),
        (None, vec![vec![1], bitmap, Vec::new(), Vec::new()]),
        (Some((56, 36)), vec![vec![1]]),
    ] {
        let failure = finish(&Parrot(Some((answer(thumbnail), parts))), red(), &copied).unwrap_err();
        assert_eq!(failure.text, "error.capture");
    }
    // No file, no answer to the question, and no answer at all. A PNG would not need the encoder.
    let empty = vec![Vec::new(); 4];
    for reply in [Some((answer(None), empty)), Some((Answer::Backdrop { file: 0 }, vec![Vec::new()])), None] {
        assert_eq!(finish(&Parrot(reply), red(), &saved).unwrap_err().text, "error.save.format");
    }
    assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 0);
}

#[test]
fn knows_which_formats_there_are() {
    use ImageFormat::{Heic, Jpeg, Pdf, Png, Tiff, Webp};
    assert_eq!(formats(&Here(Pretended::default())).unwrap(), [Png, Jpeg, Heic, Webp, Tiff, Pdf]);
    assert_eq!(formats(&Here(NoSystem)).unwrap(), [Png, Webp, Pdf]);
    assert_eq!(formats(&Parrot(None)).unwrap_err().text, "error.save.format");
}
