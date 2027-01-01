//! Pictures that come from elsewhere: files, and what other programs have put on the clipboard. Only the encoder ever
//! decodes them, because nobody knows what they do to the decoders.

use crate::encoder::{Answer, Encoder, Job};
use crate::{Failure, Foreign, Shot, files, limits};

/// Of a BITMAPFILEHEADER.
const FILE_HEADER: usize = 14;

/// Of the headers that a bitmap can have: BITMAPINFOHEADER, two that only programs of Adobe write, and its successors.
const HEADERS: [usize; 5] = [40, 52, 56, 108, 124];

/// The masks for red, green and blue come behind the first of the headers, and in one case one for opacity as well.
const MASKS: u32 = 3;
const MASKS_WITH_OPACITY: u32 = 6;

/// Where the larger headers say which bits of a pixel are its opacity.
const OPACITY: usize = 52;

pub fn open(encoder: &dyn Encoder, picture: Foreign) -> Result<Shot, Failure> {
    let failed = |detail: &str| Failure { text: "open.failed", detail: detail.to_owned() };
    let file = match picture {
        Foreign::File(path) => files::read(&path).map_err(|error| failed(&error.to_string()))?,
        Foreign::Bytes(bytes) => bytes,
        Foreign::Bitmap(bitmap) => as_file(&bitmap).ok_or_else(|| failed("this is no bitmap"))?,
    };
    if file.len() as u64 > limits::LARGEST_FILE {
        return Err(failed("the file is too large"));
    }
    let job = Job::Open { picture: file.len() as u64 };
    let (answer, mut parts) = encoder.ask(&job, &[&file]).map_err(|error| failed(&error.to_string()))?;
    let (width, height, scale) = match answer {
        Answer::Opened { width, height, scale } => (width, height, scale),
        Answer::Failed { problem } => return Err(failed(&problem.to_string())),
        _ => return Err(failed("the encoder has answered another question")),
    };
    let pixels = parts.pop().filter(|pixels| limits::length(width, height) == Some(pixels.len()));
    let pixels = pixels.filter(|_| limits::SCALES.contains(&scale));
    let pixels = pixels.ok_or_else(|| failed("the encoder has sent nonsense"))?;
    let is_shaped = has_open_corner(&pixels, width as usize);
    Ok(Shot { pixels, width, height, scale, is_shaped })
}

/// Whether the picture has a shape of its own, such as a window with round corners.
fn has_open_corner(pixels: &[u8], width: usize) -> bool {
    let pixels = pixels.as_chunks::<4>().0;
    let corners = [0, width - 1, pixels.len() - width, pixels.len() - 1];
    corners.iter().any(|&corner| pixels[corner][3] < 128)
}

/// How many pixels make a point, if the file says so. Screens are set to whole quarters of the usual size. Anything
/// else, such as the 300 dots per inch of a photo, is about paper.
pub fn scale((across, down): (f64, f64)) -> f64 {
    let quarters = across / 24.0;
    let whole = quarters.round();
    let is_screen = (across - down).abs() < 1.0 && (quarters - whole).abs() < 0.02 && (5.0..=16.0).contains(&whole);
    if is_screen { whole / 4.0 } else { 1.0 }
}

/// A device independent bitmap becomes a file as soon as somebody writes down where its pixels begin.
fn as_file(bitmap: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize| -> Option<u32> { Some(u32::from_le_bytes(*bitmap.get(at..)?.first_chunk()?)) };
    let header = number(0)? as usize;
    if !HEADERS.contains(&header) {
        return None;
    }
    let (width, height) = (number(4)?.cast_signed(), number(8)?.cast_signed());
    // The number of planes comes first.
    let (depth, compression, colors) = (number(12)? >> 16, number(16)?, number(32)? as usize);
    if width <= 0 || height == 0 || !matches!(depth, 0 | 1 | 4 | 8 | 16 | 24 | 32) || colors > 256 {
        return None;
    }
    let colors = if colors == 0 && (1..=8).contains(&depth) { 1 << depth } else { colors };
    let masks = match compression {
        MASKS if header == HEADERS[0] => 12,
        MASKS_WITH_OPACITY if header == HEADERS[0] => 16,
        _ => 0,
    };
    let mut start = header + masks + 4 * colors;
    let row = (u64::from(width.unsigned_abs()) * u64::from(depth)).div_ceil(32) * 4;
    let rows = row * u64::from(height.unsigned_abs());
    // Some programs write the masks once more behind a header that has them already.
    if compression == MASKS && header > HEADERS[0] && bitmap.len() as u64 >= (start + 12) as u64 + rows {
        start += 12;
    }
    if start >= bitmap.len() {
        return None;
    }
    // Some programs say that there is opacity and then leave all of it at zero. Nobody would see anything.
    let opacity = if depth == 32 && header > OPACITY { number(OPACITY)? } else { 0 };
    let is_visible = |pixel: &[u8; 4]| u32::from_le_bytes(*pixel) & opacity != 0;
    let is_blank = opacity != 0 && !bitmap[start..].as_chunks::<4>().0.iter().any(is_visible);

    let length = u32::try_from(FILE_HEADER + bitmap.len()).ok()?;
    let mut file = Vec::with_capacity(length as usize);
    file.extend(b"BM");
    file.extend(length.to_le_bytes());
    file.extend([0; 4]);
    file.extend(((FILE_HEADER + start) as u32).to_le_bytes());
    file.extend_from_slice(bitmap);
    if is_blank {
        file[FILE_HEADER + OPACITY..][..4].fill(0);
    }
    Some(file)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::encoder::{NoSystem, Picture};
    use crate::testing::{Folder, Here, Pretended};

    /// Two by two pixels. The last one lets something shine through.
    fn system() -> Here<Pretended> {
        let pixels = [[1, 2, 3, 255], [4, 5, 6, 255], [7, 8, 9, 255], [5, 5, 5, 90]].concat();
        Here(Pretended { picture: Picture::new(2, 2, pixels), ..Pretended::default() })
    }

    #[test]
    fn a_picture_comes_back_as_it_is() {
        let shot = open(&system(), Foreign::Bytes(b"anything".to_vec())).unwrap();
        assert_eq!((shot.width, shot.height, shot.scale, shot.is_shaped), (2, 2, 1.5, true));
        assert_eq!(shot.pixels[12..], [5, 5, 5, 90]);

        let folder = Folder::new();
        let path = folder.path.join("picture.png");
        fs::write(&path, "anything").unwrap();
        assert_eq!(open(&system(), Foreign::File(path)).unwrap(), shot);
    }

    #[test]
    fn what_is_no_picture_is_a_failure() {
        let folder = Folder::new();
        for strange in [
            Foreign::File(folder.path.join("secret name.png")),
            Foreign::Bytes(b"hello".to_vec()),
            Foreign::Bitmap(b"hello".to_vec()),
        ] {
            let failure = open(&Here(NoSystem), strange).unwrap_err();
            assert_eq!(failure.text, "open.failed");
            assert!(!failure.detail.contains("secret"), "{failure}");
        }
    }

    #[test]
    fn only_screens_have_more_than_one_pixel_per_point() {
        for (resolution, expected) in [
            (96.0, 1.0),
            (72.0, 1.0),
            (119.99, 1.25),
            (143.99, 1.5),
            (192.0, 2.0),
            (384.0, 4.0),
            (300.0, 1.0),
            (350.0, 1.0),
            (0.0, 1.0),
            (1e9, 1.0),
            (f64::NAN, 1.0),
        ] {
            assert_eq!(scale((resolution, resolution)), expected, "{resolution}");
        }
        assert_eq!(scale((192.0, 96.0)), 1.0, "nothing of a screen is twice as wide as it is high");
    }

    /// Two by one pixels behind a header of this length.
    fn bitmap(header: u32, depth: u32, compression: u32, colors: u32, rest: usize) -> Vec<u8> {
        let values = [header, 2, 1, 1 | (depth << 16), compression, 0, 0, 0, colors, 0];
        let mut bytes: Vec<u8> = values.into_iter().flat_map(u32::to_le_bytes).collect();
        bytes.resize(header as usize + rest, 7);
        bytes
    }

    fn start(file: &[u8]) -> usize {
        assert_eq!((&file[..2], &file[2..6]), (b"BM".as_slice(), (file.len() as u32).to_le_bytes().as_slice()));
        u32::from_le_bytes(file[10..14].try_into().unwrap()) as usize
    }

    #[test]
    fn finds_the_pixels_of_a_bitmap() {
        for (bitmap, expected) in [
            (bitmap(40, 32, 0, 0, 8), 40),
            (bitmap(40, 32, MASKS, 0, 12 + 8), 52),
            (bitmap(40, 32, MASKS_WITH_OPACITY, 0, 16 + 8), 56),
            (bitmap(40, 8, 0, 0, 1024 + 4), 40 + 1024),
            (bitmap(40, 8, 0, 16, 64 + 4), 40 + 64),
            (bitmap(124, 32, MASKS, 0, 8), 124),
            (bitmap(124, 32, MASKS, 0, 12 + 8), 136),
            (bitmap(108, 24, 0, 0, 8), 108),
        ] {
            let file = as_file(&bitmap).unwrap();
            assert_eq!(start(&file), FILE_HEADER + expected);
            assert_eq!(file[FILE_HEADER..], bitmap);
        }
    }

    #[test]
    fn a_picture_is_not_all_transparent_because_a_program_was_lazy() {
        let opacity = FILE_HEADER + OPACITY..FILE_HEADER + OPACITY + 4;
        for (last, mask) in [(0, [0; 4]), (9, [0, 0, 0, 255])] {
            let mut bitmap = bitmap(124, 32, MASKS, 0, 0);
            bitmap[OPACITY..OPACITY + 4].copy_from_slice(&[0, 0, 0, 255]);
            bitmap.extend([1, 2, 3, 0, 4, 5, 6, last]);
            assert_eq!(as_file(&bitmap).unwrap()[opacity.clone()], mask);
        }
    }

    #[test]
    fn a_strange_bitmap_is_none() {
        let mut flat = bitmap(40, 32, 0, 0, 8);
        flat[8..12].fill(0);
        for strange in [
            Vec::new(),
            vec![40, 0, 0, 0],
            bitmap(41, 32, 0, 0, 8),
            bitmap(40, 32, 0, 0, 0),
            bitmap(40, 32, 0, u32::MAX, 8),
            bitmap(40, 9, 0, 0, 8),
            flat,
        ] {
            assert_eq!(as_file(&strange), None, "{} bytes", strange.len());
        }
    }
}
