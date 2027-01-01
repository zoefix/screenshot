//! What the tests of several modules need.

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use screenshot_settings::ImageFormat;

use crate::encoder::{Encoder, Extent, Fit, Job, Line, Problem, Reply, System, receive_reply, send, serve};
use crate::files::random;
use crate::picture::Picture;

/// Vanishes with the test.
#[derive(Debug)]
pub struct Folder {
    pub path: PathBuf,
}

impl Folder {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!("screenshot-output-{:016x}", random()));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A system that gives the same answers everywhere.
#[derive(Debug, Default)]
pub struct Pretended {
    /// What is in every file.
    pub picture: Option<Picture>,
    pub written: RefCell<Vec<(ImageFormat, Picture)>>,
    /// There is no room for text.
    pub is_mute: bool,
}

impl Pretended {
    pub const FILE: &'static [u8] = b"a file";
}

impl System for Pretended {
    fn read(&self, _: &[u8], _: Fit) -> Result<Picture, Problem> {
        self.picture.clone().ok_or_else(|| Problem::Image("this is no picture".into()))
    }

    /// All files come from a screen with one and a half pixels per point.
    fn open(&self, file: &[u8]) -> Result<(Picture, (f64, f64)), Problem> {
        Ok((self.read(file, Fit::Within(u32::MAX))?, (143.99, 143.99)))
    }

    fn write(&self, picture: &Picture, format: ImageFormat, _: f64, _: f64) -> Result<Vec<u8>, Problem> {
        if format == ImageFormat::Avif {
            return Err(Problem::Format("nobody has an encoder for this".into()));
        }
        self.written.borrow_mut().push((format, picture.clone()));
        Ok(Self::FILE.to_vec())
    }

    /// All letters are as wide as three fifths of their height.
    fn measure(&self, line: &Line<'_>) -> Result<Option<Extent>, Problem> {
        let letter = 0.6 * line.size;
        let whole = line.text.chars().count() as f64;
        let letters = if whole * letter <= line.room { whole } else { (line.room / letter).floor() };
        let width = letters * letter;
        let extent = Extent {
            width,
            ascent: 0.95 * line.size,
            descent: 0.25 * line.size,
            left: 0.05 * line.size,
            right: width - 0.05 * line.size,
            above: 0.7 * line.size,
            below: 0.2 * line.size,
        };
        Ok((letters >= 1.0 && !self.is_mute).then_some(extent))
    }

    /// A bar of ink.
    fn draw(
        &self,
        _: &Line<'_>,
        _: f64,
        (width, height): (u32, u32),
        _: (f64, f64),
        is_white: bool,
    ) -> Result<Picture, Problem> {
        let ink = if is_white { [255; 4] } else { [0, 0, 0, 255] };
        Ok(Picture::new(width, height, ink.repeat(width as usize * height as usize)).unwrap())
    }
}

/// Does the work of the other program right here, with all that is said on the way.
#[derive(Debug)]
pub struct Here<S>(pub S);

impl<S: System> Encoder for Here<S> {
    fn ask(&self, job: &Job, parts: &[&[u8]]) -> io::Result<Reply> {
        let (mut input, mut output) = (Vec::new(), Vec::new());
        send(&mut input, job, parts)?;
        serve(&mut input.as_slice(), &mut output, &self.0, Path::new(""))?;
        receive_reply(&mut output.as_slice())
    }
}

/// The size of a PNG, and its pixels: red, green, blue and opacity.
pub fn decoded(png: &[u8]) -> ((u32, u32), Vec<[u8; 4]>) {
    let mut reader = png::Decoder::new(io::Cursor::new(png)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    bytes.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgba => bytes.as_chunks().0.to_vec(),
        png::ColorType::Rgb => {
            bytes.as_chunks::<3>().0.iter().map(|&[red, green, blue]| [red, green, blue, 255]).collect()
        }
        other => panic!("nobody writes {other:?}"),
    };
    ((info.width, info.height), pixels)
}
