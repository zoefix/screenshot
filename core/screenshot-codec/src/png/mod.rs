//! PNG, rendered, filtered and compressed on all cores in strips of rows. The finished image never exists as a whole.

mod filter;
mod strips;
#[cfg(test)]
mod tests;

use screenshot_image::{Image, Look, Pixel, Renderer};
use zlib_rs::{Deflate, DeflateFlush, Status};

use crate::{EncodeError, MAX_PROFILE};

const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

/// 72 points are an inch.
const POINTS_PER_METER: f64 = 72.0 / 0.0254;

#[derive(Debug, Clone, Copy)]
pub struct PngOptions<'a> {
    /// An ICC profile. Without one the image is declared as sRGB.
    pub color_profile: Option<&'a [u8]>,
    /// Written as the physical resolution; 0 leaves it out.
    pub pixels_per_point: f64,
    /// From 1, the fastest, to 9, the smallest.
    pub effort: u8,
}

/// Encodes the image, or the finished look of it.
pub fn encode_png(
    image: &Image<'_>,
    look: Option<&Look<'_>>,
    options: &PngOptions<'_>,
) -> Result<Vec<u8>, EncodeError> {
    let profile_fits = options.color_profile.is_none_or(|profile| profile.len() <= MAX_PROFILE);
    if !(1..=9).contains(&options.effort) || !(0.0..=1000.0).contains(&options.pixels_per_point) || !profile_fits {
        return Err(EncodeError::InvalidArgument);
    }
    let source = match look {
        Some(look) => Source::Look(Box::new(Renderer::new(*image, look)?)),
        None => Source::Image(*image),
    };
    let (width, height) = source.size();
    let opaque = source.is_opaque();

    let mut png = SIGNATURE.to_vec();
    let mut header = [0; 13];
    header[..4].copy_from_slice(&(width as u32).to_be_bytes());
    header[4..8].copy_from_slice(&(height as u32).to_be_bytes());
    // 8 bits per channel, RGB or RGBA, and the only methods there are.
    header[8..].copy_from_slice(&[8, if opaque { 2 } else { 6 }, 0, 0, 0]);
    write_chunk(&mut png, b"IHDR", &header);
    match options.color_profile {
        Some(profile) => write_chunk(&mut png, b"iCCP", &compressed_profile(profile)?),
        None => write_chunk(&mut png, b"sRGB", &[0]),
    }
    if options.pixels_per_point > 0.0 {
        let per_meter = (options.pixels_per_point * POINTS_PER_METER).round() as u32;
        let mut resolution = [1; 9];
        resolution[..4].copy_from_slice(&per_meter.to_be_bytes());
        resolution[4..8].copy_from_slice(&per_meter.to_be_bytes());
        write_chunk(&mut png, b"pHYs", &resolution);
    }
    strips::write(&mut png, &source, opaque, options.effort)?;
    write_chunk(&mut png, b"IEND", &[]);
    png.shrink_to_fit();
    Ok(png)
}

/// Where the rows come from: the image as it is, or the look around it.
enum Source<'a> {
    Image(Image<'a>),
    Look(Box<Renderer<'a>>),
}

impl Source<'_> {
    fn size(&self) -> (usize, usize) {
        match self {
            Self::Image(image) => (image.width(), image.height()),
            Self::Look(renderer) => (renderer.canvas().width, renderer.canvas().height),
        }
    }

    fn is_opaque(&self) -> bool {
        match self {
            Self::Image(image) => image.is_opaque(),
            Self::Look(renderer) => renderer.is_opaque(),
        }
    }

    /// A row of pixels. Those of a look are drawn into `buffer`.
    fn row<'b>(&'b self, y: usize, buffer: &'b mut [Pixel]) -> &'b [Pixel] {
        match self {
            Self::Image(image) => image.row(y),
            Self::Look(renderer) => {
                renderer.render_row(y, buffer);
                buffer
            }
        }
    }
}

fn write_chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let checksum = crc32fast::hash(&png[start..]);
    png.extend_from_slice(&checksum.to_be_bytes());
}

/// The content of an iCCP chunk: the name of the profile, a zero for the method, and the profile.
fn compressed_profile(profile: &[u8]) -> Result<Vec<u8>, EncodeError> {
    const NAME: &[u8] = b"ICC Profile\0\0";
    let mut data = vec![0; NAME.len() + bound(profile.len())];
    data[..NAME.len()].copy_from_slice(NAME);
    let mut deflate = Deflate::new(9, true, 15);
    match deflate.compress(profile, &mut data[NAME.len()..], DeflateFlush::Finish) {
        Ok(Status::StreamEnd) => {
            data.truncate(NAME.len() + deflate.total_out() as usize);
            Ok(data)
        }
        _ => Err(EncodeError::Failed),
    }
}

/// Room for `length` bytes after compression, whatever they are: deflate never needs more than 9 bits for one of them,
/// apart from a few bytes for every block.
fn bound(length: usize) -> usize {
    length + length / 4 + 1024
}
