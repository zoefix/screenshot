//! The image as a device independent bitmap, for programs that know nothing better on the clipboard.

use screenshot_image::{Renderer, parallel};

use crate::picture::zeros;

/// Pixels of an inch where a point has one pixel.
pub const DOTS_PER_INCH: f64 = 96.0;

/// Of a BITMAPINFOHEADER.
pub const HEADER: usize = 40;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 18;

/// A positive height says that the last row comes first, which every program understands.
pub fn header(width: u32, height: u32, scale: f64) -> [u8; HEADER] {
    let per_meter = (scale * DOTS_PER_INCH / 0.0254).round() as u32;
    // One plane with 32 bits for each pixel, and no compression.
    let values = [40, width, height, 1 | 32 << 16, 0, width * height * 4, per_meter, per_meter, 0, 0];
    let mut header = [0; HEADER];
    for (bytes, value) in header.as_chunks_mut::<4>().0.iter_mut().zip(values) {
        *bytes = value.to_le_bytes();
    }
    header
}

/// The header and the rows. The image has to be opaque: most programs would show black where it is not. Nothing when
/// there is not enough memory.
pub fn draw(renderer: &Renderer<'_>, scale: f64) -> Option<Vec<u8>> {
    let canvas = renderer.canvas();
    let row = canvas.width * 4;
    let mut bytes = zeros(HEADER + row * canvas.height)?;
    bytes[..HEADER].copy_from_slice(&header(canvas.width as u32, canvas.height as u32, scale));
    let rows = bytes[HEADER..].chunks_exact_mut(row).rev().enumerate();
    parallel::for_each(parallel::workers(canvas.width * canvas.height, SHARE), rows, || {
        move |(y, out): (usize, &mut [u8])| renderer.render_row(y, out.as_chunks_mut().0)
    });
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use screenshot_image::{Image, Look};

    use super::*;

    #[test]
    fn begins_with_the_last_row() {
        let pixels: Vec<u8> = (0..3).flat_map(|y| [y, 0, 0, 255, y, 1, 0, 255]).collect();
        let image = Image::new(&pixels, 2, 3, 8).unwrap();
        let bitmap = draw(&Renderer::new(image, &Look::default()).unwrap(), 1.5).unwrap();
        assert_eq!(bitmap[HEADER..HEADER + 8], [2, 0, 0, 255, 2, 1, 0, 255]);
        assert_eq!(bitmap[HEADER + 16..], [0, 0, 0, 255, 0, 1, 0, 255]);
        let values: Vec<u32> = bitmap[..HEADER].as_chunks().0.iter().map(|part| u32::from_le_bytes(*part)).collect();
        // 144 pixels per inch.
        assert_eq!(values, [40, 2, 3, 0x0020_0001, 0, 24, 5669, 5669, 0, 0]);
    }
}
