//! Pictures as files.

use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use screenshot_image::Pixel;

use crate::sheet::Sheet;

/// Between the two pictures, in pixels.
const GAP: usize = 40;
const GRAY: [u8; 3] = [128; 3];

/// Writes the pictures before and after a translation next to each other.
pub fn write(file: &Path, before: &Sheet, after: &[Pixel]) -> io::Result<()> {
    let (width, height) = (before.whole().width() as usize, before.whole().height() as usize);
    let color = |[blue, green, red, _]: &Pixel| [*red, *green, *blue];
    let mut colors = Vec::with_capacity((2 * width + GAP) * height);
    for (before, after) in before.pixels.chunks_exact(width).zip(after.chunks_exact(width)) {
        colors.extend(before.iter().map(color));
        colors.extend([GRAY; GAP]);
        colors.extend(after.iter().map(color));
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(file)?), (2 * width + GAP) as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(io::Error::other)?;
    writer.write_image_data(colors.as_flattened()).map_err(io::Error::other)?;
    writer.finish().map_err(io::Error::other)
}
