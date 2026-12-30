//! APNG: a PNG with more pictures behind the first one, which older programs show as a still image. Nothing is lost.
//!
//! The number of frames is at the beginning of the file, so everything else waits until the end is known.

use screenshot_image::{Backdrop, ColorStop, Image, Look, Padding, Pixel, Shadow};

use super::area::{Area, copy, crop, difference, room};
use super::clock::Clock;
use super::spool::Spool;
use super::{Encoder, Write, hand_over};
use crate::{EncodeError, PngOptions, encode_png};

const SIGNATURE: [u8; 8] = *b"\x89PNG\r\n\x1a\n";

/// Time is counted in milliseconds, and browsers show a frame of ten or less for a hundred.
const UNIT: u64 = 1;
const LEAST: u64 = 11;

/// Bytes of the file that wait in memory.
const WAITING: usize = 4 << 20;

/// A little slower than for still images, to make up for the large format.
const OPTIONS: PngOptions<'static> = PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 7 };

/// All frames of a file need the same channels, but the encoder leaves out alpha when an image is opaque. It does not
/// when the image has round corners, and these are far too small to cut anything off.
const WITH_ALPHA: Look<'static> = Look {
    scale: 1.0,
    corner_radius: 1e-6,
    content_is_shaped: false,
    shadow: Shadow { sigma: 0.0, offset_y: 0.0, opacity: 0.0 },
    padding: Padding { top: 0.0, left: 0.0, bottom: 0.0, right: 0.0 },
    backdrop: Backdrop::None,
    stamp: None,
};

/// A picture that is only one pixel wide or high has no corners. It is laid on white, so that it never has alpha.
const WITHOUT_ALPHA: Look<'static> =
    Look { corner_radius: 0.0, backdrop: Backdrop::Colors { stops: &WHITE, angle: 0.0 }, ..WITH_ALPHA };
const WHITE: [ColorStop; 1] = [ColorStop { position: 0.0, red: 255, green: 255, blue: 255, alpha: 255 }];

/// Color types.
const RGB: u8 = 2;
const RGBA: u8 = 6;

/// How a frame is laid on the one before.
const REPLACE: u8 = 0;
const BLEND: u8 = 1;

pub(super) struct ApngEncoder {
    width: usize,
    height: usize,
    clock: Clock,
    /// The last picture that has a frame.
    shown: Vec<Pixel>,
    /// The last frame, as long as nobody knows its time.
    waiting: Option<Frame>,
    /// Everything between the header and the end.
    file: Spool,
    frames: u32,
    /// The number of the next chunk that belongs to the animation.
    sequence: u32,
}

struct Frame {
    area: Area,
    blending: u8,
    /// The compressed pixels.
    data: Vec<u8>,
}

impl ApngEncoder {
    pub(super) fn new(width: usize, height: usize) -> Result<Self, EncodeError> {
        Ok(Self {
            width,
            height,
            clock: Clock::new(UNIT, LEAST),
            shown: room(width * height, [0; 4])?,
            waiting: None,
            file: Spool::new(WAITING),
            frames: 0,
            sequence: 0,
        })
    }

    fn has_alpha(&self) -> bool {
        self.width > 1 && self.height > 1
    }

    /// Compresses an area of a picture as it is, or with holes where nothing has changed, whichever is smaller.
    fn frame(&self, picture: &Image<'_>, area: Area) -> Result<Frame, EncodeError> {
        let part = crop(picture, area)?;
        let frame = Frame { area, blending: REPLACE, data: self.compress(&part)? };
        let Some(changes) = self.changes(&part, area) else { return Ok(frame) };
        let changes = Image::new(changes.as_flattened(), area.width, area.height, area.width * size_of::<Pixel>())?;
        let data = self.compress(&changes)?;
        Ok(if data.len() < frame.data.len() { Frame { area, blending: BLEND, data } } else { frame })
    }

    /// The pixels that have changed, and nothing where the others are. None if there are no others, or if a pixel is
    /// not opaque, because it would only be mixed with what is there.
    fn changes(&self, part: &Image<'_>, area: Area) -> Option<Vec<Pixel>> {
        if self.waiting.is_none() || !self.has_alpha() {
            return None;
        }
        let mut changes = room(area.size(), [0; 4]).ok()?;
        let mut count = 0;
        for (y, row) in changes.chunks_exact_mut(area.width).enumerate() {
            let shown = &self.shown[(area.y + y) * self.width + area.x..][..area.width];
            for (change, (new, old)) in row.iter_mut().zip(part.row(y).iter().zip(shown)) {
                if new == old {
                    continue;
                }
                if new[3] != u8::MAX {
                    return None;
                }
                *change = *new;
                count += 1;
            }
        }
        (count < area.size()).then_some(changes)
    }

    /// The compressed pixels of an image.
    fn compress(&self, image: &Image<'_>) -> Result<Vec<u8>, EncodeError> {
        let look = if self.has_alpha() { &WITH_ALPHA } else { &WITHOUT_ALPHA };
        image_data(&encode_png(image, Some(look), &OPTIONS)?)
    }

    /// Writes the frame that waits.
    fn write_frame(&mut self, milliseconds: u64) -> Result<(), EncodeError> {
        let Some(Frame { area, blending, data }) = self.waiting.take() else { return Ok(()) };
        let (delay, unit) = fraction(milliseconds);
        let mut control = Vec::with_capacity(26);
        control.extend_from_slice(&self.sequence.to_be_bytes());
        for value in [area.width, area.height, area.x, area.y] {
            control.extend_from_slice(&(value as u32).to_be_bytes());
        }
        control.extend_from_slice(&delay.to_be_bytes());
        control.extend_from_slice(&unit.to_be_bytes());
        // It stays until the next frame.
        control.extend_from_slice(&[0, blending]);
        let mut append = |bytes: &[u8]| self.file.append(bytes);
        write_chunk(b"fcTL", &[&control], &mut append)?;
        self.sequence += 1;
        if self.frames == 0 {
            write_chunk(b"IDAT", &[&data], &mut append)?;
        } else {
            write_chunk(b"fdAT", &[&self.sequence.to_be_bytes(), &data], &mut append)?;
            self.sequence += 1;
        }
        self.frames += 1;
        Ok(())
    }

    /// Everything before the first frame: the size and the channels, the number of frames, and the color space.
    fn header(&self) -> Result<Vec<u8>, EncodeError> {
        let mut size = Vec::with_capacity(13);
        size.extend_from_slice(&(self.width as u32).to_be_bytes());
        size.extend_from_slice(&(self.height as u32).to_be_bytes());
        size.extend_from_slice(&[8, if self.has_alpha() { RGBA } else { RGB }, 0, 0, 0]);
        // It repeats zero times, which means forever.
        let animation = [self.frames.to_be_bytes(), [0; 4]].concat();

        let mut header = SIGNATURE.to_vec();
        let mut append = |bytes: &[u8]| -> Result<(), EncodeError> {
            header.extend_from_slice(bytes);
            Ok(())
        };
        write_chunk(b"IHDR", &[&size], &mut append)?;
        write_chunk(b"acTL", &[&animation], &mut append)?;
        write_chunk(b"sRGB", &[&[0]], &mut append)?;
        Ok(header)
    }
}

impl Encoder for ApngEncoder {
    fn add(&mut self, picture: &Image<'_>, milliseconds: u32, _: &mut Write<'_>) -> Result<(), EncodeError> {
        self.clock.add(milliseconds);
        let whole = Area::whole(self.width, self.height);
        let area = if self.waiting.is_none() { Some(whole) } else { difference(picture, &self.shown) };
        let Some(area) = area else {
            self.clock.hold();
            return Ok(());
        };
        let Some(start) = self.clock.start() else { return Ok(()) };
        let area = with_corners(area, whole);
        let frame = self.frame(picture, area)?;
        if let Some(duration) = self.clock.begin(start) {
            self.write_frame(duration)?;
        }
        self.waiting = Some(frame);
        copy(picture, area, &mut self.shown);
        Ok(())
    }

    fn finish(&mut self, write: &mut Write<'_>) -> Result<(), EncodeError> {
        let duration = self.clock.rest().ok_or(EncodeError::InvalidArgument)?;
        self.write_frame(duration)?;
        write_chunk(b"IEND", &[], &mut |bytes: &[u8]| self.file.append(bytes))?;
        hand_over(&self.header()?, write)?;
        self.file.hand_over(write)
    }
}

/// The same area, but at least two pixels wide and high if the picture is. Only then it can have corners.
fn with_corners(area: Area, picture: Area) -> Area {
    let (x, y) = (area.x.min(picture.width.saturating_sub(2)), area.y.min(picture.height.saturating_sub(2)));
    let right = area.right().max(x + 2).min(picture.width);
    let bottom = area.bottom().max(y + 2).min(picture.height);
    Area { x, y, width: right - x, height: bottom - y }
}

/// A time as a fraction of a second. Neither number has more than 16 bits, so very long times lose some precision.
fn fraction(milliseconds: u64) -> (u16, u16) {
    for (unit, length) in [(1000, 1), (100, 10), (10, 100)] {
        if let Ok(count) = u16::try_from((milliseconds + length / 2) / length) {
            return (count, unit);
        }
    }
    (u16::try_from((milliseconds + 500) / 1000).unwrap_or(u16::MAX), 1)
}

/// Puts together what is in the IDAT chunks of a PNG.
fn image_data(png: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let mut data = Vec::new();
    let mut rest = png.get(SIGNATURE.len()..).unwrap_or_default();
    while let Some(([a, b, c, d, kind @ ..], tail)) = rest.split_first_chunk::<8>() {
        let length = u32::from_be_bytes([*a, *b, *c, *d]) as usize;
        let content = tail.get(..length).ok_or(EncodeError::Failed)?;
        if kind == b"IDAT" {
            data.extend_from_slice(content);
        }
        // The checksum follows.
        rest = tail.get(length + 4..).ok_or(EncodeError::Failed)?;
    }
    if data.is_empty() { Err(EncodeError::Failed) } else { Ok(data) }
}

/// Appends a chunk: its length, its name, its content, and a checksum of the name and the content.
fn write_chunk(
    kind: &[u8; 4],
    content: &[&[u8]],
    append: &mut dyn FnMut(&[u8]) -> Result<(), EncodeError>,
) -> Result<(), EncodeError> {
    let length: usize = content.iter().map(|part| part.len()).sum();
    // The format does not allow more.
    let length = i32::try_from(length).map_err(|_| EncodeError::Failed)?;
    append(&length.to_be_bytes())?;
    let mut checksum = crc32fast::Hasher::new();
    checksum.update(kind);
    append(kind)?;
    for part in content {
        checksum.update(part);
        append(part)?;
    }
    append(&checksum.finalize().to_be_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_have_room_for_corners() {
        let area = |[x, y, width, height]: [usize; 4]| Area { x, y, width, height };
        for (small, expected) in [
            ([3, 4, 1, 1], [3, 4, 2, 2]),
            ([9, 7, 1, 1], [8, 6, 2, 2]),
            ([0, 0, 10, 1], [0, 0, 10, 2]),
            ([9, 0, 1, 8], [8, 0, 2, 8]),
            ([2, 3, 4, 5], [2, 3, 4, 5]),
        ] {
            assert_eq!(with_corners(area(small), Area::whole(10, 8)), area(expected));
        }
        assert_eq!(with_corners(area([0, 5, 1, 1]), Area::whole(1, 9)), area([0, 5, 1, 2]));
    }

    #[test]
    fn long_times_fit_as_well() {
        assert_eq!(fraction(67), (67, 1000));
        assert_eq!(fraction(65_535), (65_535, 1000));
        assert_eq!(fraction(65_536), (6554, 100));
        assert_eq!(fraction(700_000), (7000, 10));
        assert_eq!(fraction(7_200_000), (7200, 1));
        assert_eq!(fraction(u64::from(u32::MAX) * 9), (65_535, 1));
    }

    #[test]
    fn small_corners_cut_nothing_off() {
        let pixels = [[10, 20, 30, 255], [1, 2, 3, 255], [5, 5, 5, 9], [0, 0, 0, 0]];
        let image = Image::new(pixels.as_flattened(), 2, 2, 8).unwrap();
        let plain = encode_png(&image, None, &OPTIONS).unwrap();
        let shaped = encode_png(&image, Some(&WITH_ALPHA), &OPTIONS).unwrap();
        assert_eq!(image_data(&shaped).unwrap(), image_data(&plain).unwrap());

        let opaque = Image::new(&[7; 16], 1, 4, 4).unwrap();
        assert_eq!(encode_png(&opaque, Some(&WITHOUT_ALPHA), &OPTIONS).unwrap()[25], RGB);
        let opaque = [255; 16];
        let opaque = Image::new(&opaque, 2, 2, 8).unwrap();
        assert_eq!(encode_png(&opaque, Some(&WITH_ALPHA), &OPTIONS).unwrap()[25], RGBA);
    }

    #[test]
    fn broken_files_have_no_data() {
        for png in [
            &b""[..],
            b"\x89PNG\r\n\x1a\n",
            b"\x89PNG\r\n\x1a\n\0\0\0\x09IDATabc",
            b"\x89PNG\r\n\x1a\n\0\0\0\x03IDATabc",
        ] {
            assert_eq!(image_data(png), Err(EncodeError::Failed));
        }
        assert_eq!(image_data(b"\x89PNG\r\n\x1a\n\0\0\0\x03IDATabc1234"), Ok(b"abc".to_vec()));
    }
}
