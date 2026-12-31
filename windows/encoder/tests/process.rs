//! The program as the app uses it: a process of its own, which gets a job and answers.
//!
//! `SCREENSHOT_ENCODER` is for tests that run on another computer than the one that has compiled them.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Instant;

use screenshot_output::encoder::Program;
use screenshot_output::{FileOrder, Finished, Order, Shot, Style, Surroundings};
use screenshot_settings::{BackdropChoice, ImageFormat, OutputStyle, Settings, ShadowChoice, key};

fn program() -> Program {
    let other = std::env::var_os("SCREENSHOT_ENCODER").map(PathBuf::from);
    Program::at(&other.unwrap_or_else(|| env!("CARGO_BIN_EXE_screenshot-encoder").into()))
}

/// Vanishes with the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("screenshot-encoder-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn surroundings(&self) -> Surroundings {
        Surroundings {
            backdrops: self.0.join("Backdrops"),
            wallpaper: Some(self.0.join("wallpaper")),
            ..Surroundings::default()
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Red, 200 by 100 points at two pixels per point.
fn shot() -> Shot {
    Shot { pixels: [0, 0, 255, 255].repeat(400 * 200), width: 400, height: 200, scale: 2.0, is_shaped: false }
}

/// On a backdrop without a shadow, with 40 points around the image.
fn settings(backdrop: BackdropChoice) -> Settings {
    let mut settings = Settings::default();
    settings.set(&key::STYLE, OutputStyle::Backdrop);
    settings.set(&key::SHADOW, ShadowChoice::None);
    settings.set(&key::BACKDROP, backdrop);
    settings.set(&key::BACKDROP_PADDING, 40.0);
    settings
}

fn copied(settings: &Settings, folder: &Folder) -> Finished {
    let style = Style::new(settings, &folder.surroundings(), None);
    program().finish(shot(), &Order { style, for_clipboard: true, file: None, thumbnail: Some((56, 56)) }).unwrap()
}

fn saved(settings: &Settings, folder: &Folder, format: ImageFormat) -> Vec<u8> {
    let style = Style::new(settings, &folder.surroundings(), None);
    let file = FileOrder { path: folder.0.join(format!("Shot.{}", format.extension())), format, quality: 0.9 };
    let order = Order { style, for_clipboard: false, file: Some(file), thumbnail: None };
    fs::read(program().finish(shot(), &order).unwrap().file.unwrap()).unwrap()
}

fn png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&color.repeat((width * height) as usize)).unwrap();
    writer.finish().unwrap();
    file
}

/// Red, green and blue of every pixel of an opaque PNG, and how many there are in a row.
fn decoded(png: &[u8]) -> (usize, Vec<[u8; 3]>) {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgb);
    (info.width as usize, bytes.as_chunks::<3>().0.to_vec())
}

#[test]
fn writes_what_needs_no_library() {
    let folder = Folder::new("own");
    let webp = saved(&Settings::default(), &folder, ImageFormat::Webp);
    assert!(webp.starts_with(b"RIFF") && webp[8..12] == *b"WEBP");
    let pdf = saved(&Settings::default(), &folder, ImageFormat::Pdf);
    // 256 by 156 points, of which 96 are an inch.
    assert!(String::from_utf8_lossy(&pdf).contains("/MediaBox [0 0 192.000 117.000]"));
}

#[test]
fn a_wallpaper_may_be_gone() {
    let folder = Folder::new("gone");
    let finished = copied(&settings(BackdropChoice::Wallpaper), &folder);
    let (width, pixels) = decoded(&finished.png);
    assert_eq!((finished.size, width, pixels[0]), ((560, 360), 560, [0x3A, 0x3D, 0x46]));
    assert_eq!(pixels[180 * 560 + 280], [255, 0, 0]);
    let small = finished.thumbnail.unwrap();
    assert_eq!((small.width, small.height, &small.pixels[..4]), (56, 36, &[0x46, 0x3D, 0x3A, 255][..]));
    assert_eq!(finished.bitmap.len(), 40 + 560 * 360 * 4);
}

#[test]
fn knows_which_formats_work_here() {
    let formats = program().available_formats().unwrap();
    println!("{formats:?}");
    let always = if cfg!(windows) {
        &[ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::Webp, ImageFormat::Tiff, ImageFormat::Pdf][..]
    } else {
        &[ImageFormat::Png, ImageFormat::Webp, ImageFormat::Pdf]
    };
    assert!(always.iter().all(|format| formats.contains(format)));
}

#[cfg(windows)]
#[test]
fn a_wallpaper_lies_behind_the_image() {
    let folder = Folder::new("wallpaper");
    fs::write(folder.0.join("wallpaper"), png(300, 300, [0, 0, 255, 255])).unwrap();
    let (width, pixels) = decoded(&copied(&settings(BackdropChoice::Wallpaper), &folder).png);
    assert_eq!((pixels[0], pixels[180 * width + 280]), ([0, 0, 255], [255, 0, 0]));
    // Something that only looks like a picture.
    fs::write(folder.0.join("wallpaper"), b"\x89PNG\r\n\x1A\n and nothing else").unwrap();
    let (_, pixels) = decoded(&copied(&settings(BackdropChoice::Wallpaper), &folder).png);
    assert_eq!(pixels[0], [0x3A, 0x3D, 0x46]);
}

#[cfg(windows)]
#[test]
fn a_line_of_text_stands_below_the_image() {
    let folder = Folder::new("text");
    let mut settings = settings(BackdropChoice::Paper);
    let (width, without) = decoded(&copied(&settings, &folder).png);
    settings.set(&key::WATERMARK, "© Aurora 浮水印".to_owned());
    let (_, with) = decoded(&copied(&settings, &folder).png);
    let rows: Vec<usize> = (0..360).filter(|y| with[y * width..][..width] != without[y * width..][..width]).collect();
    assert!(rows.len() > 10 && rows[0] >= 280, "{rows:?}");
    let darkest = with[280 * width..].iter().map(|pixel| pixel[0]).min().unwrap();
    assert!((60..=110).contains(&darkest), "30 percent of the paper shine through, but not {darkest}");
}

#[cfg(windows)]
#[test]
fn the_system_writes_other_formats() {
    let folder = Folder::new("others");
    assert!(saved(&Settings::default(), &folder, ImageFormat::Jpeg).starts_with(b"\xFF\xD8\xFF"));
    assert!(saved(&settings(BackdropChoice::Dawn), &folder, ImageFormat::Tiff).starts_with(b"II*\0"));
    // HEIC and AVIF work, or there is a reason why not and no file.
    let formats = program().available_formats().unwrap();
    for format in [ImageFormat::Heic, ImageFormat::Avif] {
        let style = Style::new(&Settings::default(), &folder.surroundings(), None);
        let file = FileOrder { path: folder.0.join("New").with_extension(format.extension()), format, quality: 0.9 };
        let order = Order { style, for_clipboard: false, file: Some(file.clone()), thumbnail: None };
        match program().finish(shot(), &order) {
            Ok(finished) => assert_eq!(finished.file, Some(file.path)),
            Err(failure) => {
                assert!(!formats.contains(&format), "{failure}");
                assert!(failure.text == "error.save.format" && !file.path.exists(), "{failure}");
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn a_picture_of_the_user_becomes_a_backdrop() {
    let folder = Folder::new("backdrop");
    let surroundings = folder.surroundings();
    let original = folder.0.join("Holiday.png");
    fs::write(&original, png(6000, 30, [0, 200, 0, 255])).unwrap();
    let id = program().add_backdrop(&original, &surroundings).unwrap();
    let file = surroundings.backdrops.join(id.clone() + "." + screenshot_output::BACKDROP_EXTENSION);
    assert!(fs::read(&file).unwrap().starts_with(b"\xFF\xD8\xFF"));

    let mut settings = settings(BackdropChoice::Picture);
    settings.set(&key::BACKDROP_PICTURE, id);
    let (_, pixels) = decoded(&copied(&settings, &folder).png);
    assert!(pixels[0][0] < 20 && pixels[0][1].abs_diff(200) < 20 && pixels[0][2] < 20, "{:?}", pixels[0]);

    fs::write(&original, "no picture").unwrap();
    assert_eq!(program().add_backdrop(&original, &surroundings).unwrap_err().text, "backdrop.failed");
    assert_eq!(fs::read_dir(&surroundings.backdrops).unwrap().count(), 1);
}

/// `cargo test --release --package screenshot-encoder -- --ignored --nocapture`
#[test]
#[ignore = "only measures"]
fn how_long_everything_takes() {
    let folder = Folder::new("speed");
    fs::write(folder.0.join("wallpaper"), png(3840, 2160, [40, 90, 160, 255])).unwrap();
    let formats = program().available_formats().unwrap();
    for (width, height) in [(3840, 2160), (5120, 2880)] {
        // Something like windows with text: plain areas, and columns that change all the time.
        let color = |index: u32| {
            let (x, y) = (index % width, index / width);
            let is_text = (y / 20).is_multiple_of(2) && (x / 900).is_multiple_of(2);
            let is_ink = is_text && (x / 3 * 37 + y / 20 * 11) % 7 < 4;
            if is_ink { [40, 44, 56, 255] } else { [250, 248, (240 - x / 200) as u8, 255] }
        };
        let pixels: Vec<u8> = (0..width * height).flat_map(color).collect();
        let shot = Shot { pixels, width, height, scale: 2.0, is_shaped: false };
        let measure = |name: &str, order: Order| {
            let mut times: Vec<f64> = (0..7)
                .map(|_| {
                    let shot = shot.clone();
                    let start = Instant::now();
                    program().finish(shot, &order).unwrap();
                    start.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            println!("{width} x {height}, {name:<34} {:>7.0} ms, at most {:>7.0} ms", times[3], times[6]);
        };
        let style = |settings: &Settings| Style::new(settings, &folder.surroundings(), None);
        let clipboard = |style| Order { style, for_clipboard: true, file: None, thumbnail: Some((520, 360)) };
        measure("clipboard and thumbnail", clipboard(style(&Settings::default())));
        measure("the same on a wallpaper", clipboard(style(&settings(BackdropChoice::Wallpaper))));
        for &format in &formats {
            let file =
                FileOrder { path: folder.0.join("Shot").with_extension(format.extension()), format, quality: 0.9 };
            let order =
                Order { style: style(&Settings::default()), for_clipboard: false, file: Some(file), thumbnail: None };
            measure(format.text(), order);
        }
    }
}

/// The path is only for tests: the app looks for the program next to itself.
#[test]
fn a_program_that_is_not_there_is_a_failure() {
    let folder = Folder::new("missing");
    let mut settings = settings(BackdropChoice::Paper);
    settings.set(&key::WATERMARK, "Aurora".to_owned());
    let style = Style::new(&settings, &folder.surroundings(), None);
    let order = Order { style, for_clipboard: true, file: None, thumbnail: None };
    let failure = Program::at(Path::new("nowhere/screenshot-encoder.exe")).finish(shot(), &order).unwrap_err();
    assert_eq!(failure.text, "error.capture");
    assert!(!failure.detail.contains("nowhere"), "{failure}");
}
