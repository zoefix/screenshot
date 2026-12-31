//! The finished image: round corners and a shadow, like those that the app for macOS makes.

use screenshot_codec::{EncodeError, PngOptions, encode_png};
use screenshot_image::{Backdrop, ColorStop, Image, Look, Padding, Renderer, Shadow};

use crate::geometry::Size;

const RADIUS: f64 = 16.0;
const SHADOW: Shadow = Shadow { sigma: 20.0, offset_y: 18.0, opacity: 0.715 };
/// How far a shadow reaches before it is invisible, as a multiple of its sigma.
const REACH: f64 = 2.8;
const WHITE: [ColorStop; 1] = [ColorStop { position: 0.0, red: 255, green: 255, blue: 255, alpha: 255 }];

/// What goes to the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// With a transparent background.
    pub png: Vec<u8>,
    /// A device independent bitmap on white, for programs that know nothing better: BITMAPINFOHEADER and the rows, the last
    /// one first. Transparent parts would turn black in most of them.
    pub bitmap: Vec<u8>,
}

fn look(size: Size, scale: f64) -> Look<'static> {
    let reach = SHADOW.sigma * REACH;
    let shorter = f64::from(size.width.min(size.height)) / scale;
    Look {
        scale,
        corner_radius: RADIUS.min(shorter * 0.13),
        shadow: SHADOW,
        padding: Padding { top: reach - SHADOW.offset_y, bottom: reach + SHADOW.offset_y, left: reach, right: reach },
        ..Look::default()
    }
}

impl Finished {
    /// `pixels` are BGRA without gaps, `scale` is how many of them make a point.
    pub fn new(pixels: &[u8], size: Size, scale: f32) -> Result<Self, EncodeError> {
        let (width, height) = (size.width as usize, size.height as usize);
        let image = Image::new(pixels, width, height, width * 4)?;
        let look = look(size, scale.into());
        let options = PngOptions { color_profile: None, pixels_per_point: scale.into(), effort: 2 };
        let png = encode_png(&image, Some(&look), &options)?;
        let on_white = Look { backdrop: Backdrop::Colors { stops: &WHITE, angle: 0.0 }, ..look };
        let renderer = Renderer::new(image, &on_white)?;
        Ok(Self { png, bitmap: bitmap(&renderer, scale) })
    }
}

fn bitmap(renderer: &Renderer<'_>, scale: f32) -> Vec<u8> {
    let canvas = renderer.canvas();
    let row = canvas.width * 4;
    let mut bytes = Vec::with_capacity(40 + row * canvas.height);
    let per_meter = (f64::from(scale) * 96.0 / 0.0254).round() as u32;
    let size = (row * canvas.height) as u32;
    for value in [40, canvas.width as u32, canvas.height as u32, 1 | 32 << 16, 0, size, per_meter, per_meter, 0, 0] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.resize(40 + row * canvas.height, 0);
    renderer.render_rows(0..canvas.height, &mut bytes[40..], row);
    let (upper, lower) = bytes[40..].split_at_mut(row * (canvas.height / 2));
    let mirrored = lower.rchunks_exact_mut(row).take(canvas.height / 2);
    upper.chunks_exact_mut(row).zip(mirrored).for_each(|(high, low)| high.swap_with_slice(low));
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size { width: 300, height: 200 };

    fn finished() -> Finished {
        // The upper half is blue, the lower one red.
        let half = (SIZE.width * SIZE.height / 2) as usize;
        let pixels = [[200, 80, 10, 255].repeat(half), [20, 30, 220, 255].repeat(half)].concat();
        Finished::new(&pixels, SIZE, 1.0).unwrap()
    }

    #[test]
    fn the_image_is_transparent_around_the_corners() {
        let decoder = png::Decoder::new(std::io::Cursor::new(finished().png));
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (300 + 112, 200 + 112));
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&pixels[(y * 412 + x) * 4..][..4]).unwrap();
        assert_eq!(at(206, 60), [10, 80, 200, 255]);
        assert_eq!(at(206, 200), [220, 30, 20, 255]);
        assert_eq!(at(0, 0)[3], 0);
        // Right at the corner there is only shadow.
        assert!(at(56, 38)[3] < 255 && at(56, 38)[..3] == [0, 0, 0]);
    }

    #[test]
    fn the_bitmap_is_opaque_and_begins_at_the_bottom() {
        let bitmap = finished().bitmap;
        let header: Vec<u32> =
            bitmap[..40].chunks_exact(4).map(|part| u32::from_le_bytes(part.try_into().unwrap())).collect();
        assert_eq!(header[..5], [40, 412, 312, 1 | 32 << 16, 0]);
        assert_eq!(bitmap.len(), 40 + 412 * 312 * 4);
        let at = |x: usize, y: usize| <[u8; 4]>::try_from(&bitmap[40 + ((311 - y) * 412 + x) * 4..][..4]).unwrap();
        assert_eq!(at(206, 60), [200, 80, 10, 255]);
        assert_eq!(at(206, 200), [20, 30, 220, 255]);
        assert_eq!(at(0, 0), [255; 4]);
    }
}
