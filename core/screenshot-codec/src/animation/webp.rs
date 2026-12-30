//! Animated WebP. libwebp compresses the frames; what belongs into them, and the file around them, is made here.
//!
//! The encoder for animations that comes with libwebp compares every picture with the last one, not with what is on the
//! screen. With differences that are tolerated, slow changes never arrive there. It also works on a single core.

use std::collections::HashSet;
use std::ffi::c_int;
use std::slice;

use libwebp_sys as libwebp;
use screenshot_image::{Image, Pixel, parallel};

use super::area::{Area, copy, crop, difference, room};
use super::clock::Clock;
use super::colors::{Limits, Needs, Palette, Survey, View, draw};
use super::queue::{Queue, Raw};
use super::spool::Spool;
use super::{Encoder, Write, hand_over};
use crate::EncodeError;
use crate::alpha::straighten;

/// Time is counted in milliseconds, and browsers show a frame of ten or less for a hundred. A frame can last for more
/// than four hours.
const UNIT: u64 = 1;
const LEAST: u64 = 11;
const LONGEST: u64 = (1 << 24) - 1;

/// Bytes of the file that wait in memory.
const WAITING: usize = 4 << 20;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 15;

/// Pixels that are drawn together, or left as they are. This is what lossy compression works on, too.
const BLOCK: usize = 8;

/// Up to this many colors can be compressed without any loss, as in text and most of an interface. When that leaves
/// less than a byte for this many pixels, nothing else is tried. It takes more only for photos.
const FEW_COLORS: usize = 256;
const PLAIN: usize = 8;

/// How hard libwebp tries without loss, from 0 to 9, for small and for large frames.
const LEVEL_SMALL: c_int = 6;
const LEVEL_LARGE: c_int = 4;
const LARGE: usize = 1 << 17;

/// The highest byte of a pixel is its alpha. Where frames have holes, all pixels are opaque, so this byte can also say
/// that one is the same as before although its block has changed, or, if it is zero, that the whole block is the same.
const OPAQUE: u32 = 0xFF00_0000;
const SAME: u32 = 0x0100_0000;

/// The magic number and the length of a file, and the magic number of the format.
const FILE_HEAD: usize = 12;
/// The chunk that begins files with alpha.
const EXTENDED_HEADER: usize = 18;

/// Where the time is in the bytes of a frame.
const DURATION: usize = 20;

/// Flags: what the file has, and that a frame replaces what is there.
const HAS_ALPHA: u8 = 0x10;
const IS_ANIMATED: u8 = 0x02;
const REPLACES: u8 = 0x02;

pub(super) struct WebpEncoder {
    width: usize,
    height: usize,
    /// From 0 to 100.
    quality: f32,
    limits: Limits,
    clock: Clock,
    /// The last picture.
    before: Vec<Pixel>,
    /// What is on the screen after the last frame, apart from the losses of the compression. Zero where that is not
    /// opaque.
    shown: Vec<Pixel>,
    /// The last colors that were few enough to be exact. Areas keep the ones they have in it.
    palette: Option<Palette>,
    is_empty: bool,
    has_alpha: bool,
    queue: Queue<Part>,
    /// The finished frames. The length of the file is at its beginning, so they wait until the end.
    file: Spool,
}

/// An area that is to be drawn.
struct Part {
    area: Area,
    /// `0xAARRGGBB`, not premultiplied.
    pixels: Vec<u32>,
    /// Laid on what is there, with holes where nothing has changed. Otherwise it replaces everything.
    has_holes: bool,
    quality: f32,
}

impl WebpEncoder {
    pub(super) fn new(width: usize, height: usize, quality: f64) -> Result<Self, EncodeError> {
        let size = width * height;
        Ok(Self {
            width,
            height,
            quality: (quality * 100.0) as f32,
            limits: Limits::without_mixing(quality),
            clock: Clock::new(UNIT, LEAST),
            before: room(size, [0; 4])?,
            shown: room(size, [0; 4])?,
            palette: None,
            is_empty: true,
            has_alpha: false,
            // As many pixels as one picture has. libwebp needs a lot of memory for each frame it compresses.
            queue: Queue::new(size),
            file: Spool::new(WAITING),
        })
    }

    /// Draws an area of a picture. Returns nothing when nobody would see a difference.
    fn draw(&mut self, picture: &Image<'_>, area: Area) -> Result<Option<Part>, EncodeError> {
        let whole = Area::whole(self.width, self.height);
        let blocks = area.aligned(BLOCK, whole);
        if !crop(picture, blocks)?.is_opaque() {
            return self.replacement(picture, blocks).map(Some);
        }
        let view = View { picture: *picture, before: &self.before, area, limits: self.limits };
        let survey = Survey::new(&view, &self.shown);
        let Some(area) = survey.bounds.area() else { return Ok(None) };
        let view = View { area, ..view };
        let blocks = area.aligned(BLOCK, whole);
        let mut pixels = self.shown_pixels(blocks)?;
        // With few colors, as in text and most of an interface, what a movie has left can be taken away. Everything
        // else is left to libwebp.
        if let Some(palette) = Needs::new(&survey, &self.limits).exact(&self.limits, self.palette.as_ref()) {
            draw(&view, &palette, &survey.histogram, &mut self.shown)?;
            self.palette = Some(palette);
        } else {
            copy_blocks(&view, blocks, &mut self.shown);
        }
        if !self.mark_changes(&mut pixels, blocks) {
            return Ok(None);
        }
        self.has_alpha |= pixels.iter().any(|pixel| *pixel < OPAQUE);
        Ok(Some(Part { area: blocks, pixels, has_holes: true, quality: self.quality }))
    }

    /// An area with something see-through in it. That can only replace what is there. Laid on it, it would be mixed
    /// with it.
    fn replacement(&mut self, picture: &Image<'_>, area: Area) -> Result<Part, EncodeError> {
        let mut pixels = room(area.size(), 0)?;
        for (y, row) in pixels.chunks_exact_mut(area.width).enumerate() {
            let new = &picture.row(area.y + y)[area.x..area.right()];
            let shown = &mut self.shown[(area.y + y) * self.width + area.x..][..area.width];
            for (pixel, (new, shown)) in row.iter_mut().zip(new.iter().zip(shown)) {
                *pixel = u32::from_le_bytes(straighten(*new));
                *shown = if new[3] == u8::MAX { *new } else { [0; 4] };
            }
        }
        self.has_alpha = true;
        Ok(Part { area, pixels, has_holes: false, quality: self.quality })
    }

    fn shown_pixels(&self, area: Area) -> Result<Vec<u32>, EncodeError> {
        let mut pixels = room(area.size(), 0)?;
        for (row, shown) in pixels.chunks_exact_mut(area.width).zip(self.shown.chunks_exact(self.width).skip(area.y)) {
            for (pixel, shown) in row.iter_mut().zip(&shown[area.x..]) {
                *pixel = u32::from_le_bytes(*shown);
            }
        }
        Ok(pixels)
    }

    /// Turns the pixels that were shown before into those that are shown now, and marks those that are the same.
    /// Returns whether there are any others.
    fn mark_changes(&self, pixels: &mut [u32], area: Area) -> bool {
        let columns = area.width.div_ceil(BLOCK);
        let block = |x: usize, y: usize| y / BLOCK * columns + x / BLOCK;
        let mut is_new = vec![false; columns * area.height.div_ceil(BLOCK)];
        for (y, row) in pixels.chunks_exact_mut(area.width).enumerate() {
            let shown = &self.shown[(area.y + y) * self.width + area.x..][..area.width];
            for (x, (pixel, shown)) in row.iter_mut().zip(shown).enumerate() {
                let now = u32::from_le_bytes(*shown);
                if *pixel == now {
                    *pixel &= !OPAQUE;
                } else {
                    *pixel = now;
                    is_new[block(x, y)] = true;
                }
            }
        }
        for (y, row) in pixels.chunks_exact_mut(area.width).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate().filter(|(_, pixel)| **pixel < OPAQUE) {
                if is_new[block(x, y)] {
                    *pixel |= SAME;
                }
            }
        }
        is_new.contains(&true)
    }

    fn flush(&mut self) -> Result<(), EncodeError> {
        let file = &mut self.file;
        self.queue.flush(|mut frame, duration| {
            let duration = duration.min(LONGEST) as u32;
            frame[DURATION..DURATION + 3].copy_from_slice(&duration.to_le_bytes()[..3]);
            file.append(&frame)
        })
    }

    /// Everything before the first frame: the length, the size, and that the animation repeats forever.
    fn header(&self) -> Result<Vec<u8>, EncodeError> {
        let mut header = b"RIFF\0\0\0\0WEBPVP8X\x0A\0\0\0".to_vec();
        header.extend_from_slice(&[IS_ANIMATED | if self.has_alpha { HAS_ALPHA } else { 0 }, 0, 0, 0]);
        push_24_bits(&mut header, self.width - 1);
        push_24_bits(&mut header, self.height - 1);
        // The background, which nobody ever sees, and zero for repeating without an end.
        header.extend_from_slice(b"ANIM\x06\0\0\0\0\0\0\0\0\0");
        let length = u32::try_from(header.len() as u64 - 8 + self.file.length()).map_err(|_| EncodeError::Failed)?;
        header[4..8].copy_from_slice(&length.to_le_bytes());
        Ok(header)
    }
}

impl Encoder for WebpEncoder {
    fn add(&mut self, picture: &Image<'_>, milliseconds: u32, _: &mut Write<'_>) -> Result<(), EncodeError> {
        self.clock.add(milliseconds);
        let whole = Area::whole(self.width, self.height);
        let area = if self.is_empty { Some(whole) } else { difference(picture, &self.before) };
        let Some(area) = area else {
            self.clock.hold();
            return Ok(());
        };
        let Some(start) = self.clock.start() else { return Ok(()) };
        let part = self.draw(picture, area)?;
        copy(picture, area, &mut self.before);
        let Some(part) = part else {
            self.clock.hold();
            return Ok(());
        };
        self.is_empty = false;
        if let Some(duration) = self.clock.begin(start) {
            self.queue.set_duration(duration);
        }
        if self.queue.push(part) { self.flush() } else { Ok(()) }
    }

    fn finish(&mut self, write: &mut Write<'_>) -> Result<(), EncodeError> {
        let duration = self.clock.rest().ok_or(EncodeError::InvalidArgument)?;
        self.queue.set_duration(duration);
        self.flush()?;
        hand_over(&self.header()?, write)?;
        self.file.hand_over(write)
    }
}

/// Copies all blocks of an area in which something has to change.
fn copy_blocks(view: &View<'_>, area: Area, shown: &mut [Pixel]) {
    let width = view.picture.width();
    let bands = shown[area.y * width..area.bottom() * width].chunks_mut(BLOCK * width).enumerate();
    parallel::for_each(parallel::workers(area.size(), SHARE), bands, || {
        let mut changes = Vec::new();
        move |(band, shown): (usize, &mut [Pixel])| {
            let top = area.y + band * BLOCK;
            let mut is_new = vec![false; area.width.div_ceil(BLOCK)];
            for (y, shown) in (top..).zip(shown.chunks(width)) {
                if (view.area.y..view.area.bottom()).contains(&y) {
                    view.changes(y, shown, &mut changes);
                    for (x, change) in changes.iter().enumerate() {
                        is_new[(view.area.x - area.x + x) / BLOCK] |= change.is_some();
                    }
                }
            }
            for (y, shown) in (top..).zip(shown.chunks_mut(width)) {
                for left in (area.x..area.right()).step_by(BLOCK) {
                    if is_new[(left - area.x) / BLOCK] {
                        let columns = left..area.right().min(left + BLOCK);
                        shown[columns.clone()].copy_from_slice(&view.picture.row(y)[columns]);
                    }
                }
            }
        }
    });
}

impl Raw for Part {
    fn size(&self) -> usize {
        self.pixels.len()
    }

    fn compress(mut self) -> Result<Vec<u8>, EncodeError> {
        let exact = if self.count_colors() <= FEW_COLORS { Some(self.without_loss()?) } else { None };
        let image = match exact {
            Some(exact) if exact.data.len() * PLAIN < self.pixels.len() => exact,
            exact => {
                let lossy = self.lossy()?;
                // The better picture may be a little larger.
                exact.filter(|exact| exact.data.len() <= lossy.data.len() + lossy.data.len() / 4).unwrap_or(lossy)
            }
        };
        image.frame(self.area)
    }
}

/// A compressed image.
struct Compressed {
    /// Its chunks.
    data: Vec<u8>,
    has_holes: bool,
}

impl Part {
    /// How many different colors have to be drawn, up to one more than a few.
    fn count_colors(&self) -> usize {
        let mut colors = HashSet::new();
        let mut last = None;
        for pixel in self.pixels.iter().filter(|pixel| !self.has_holes || **pixel >= OPAQUE) {
            if last != Some(pixel) && colors.insert(pixel) && colors.len() > FEW_COLORS {
                break;
            }
            last = Some(pixel);
        }
        colors.len()
    }

    /// Everything as it is, with a hole for every pixel that is the same as before.
    fn without_loss(&self) -> Result<Compressed, EncodeError> {
        let mut pixels = self.pixels.clone();
        let mut has_holes = false;
        if self.has_holes {
            for pixel in pixels.iter_mut().filter(|pixel| **pixel < OPAQUE) {
                *pixel = 0;
                has_holes = true;
            }
        }
        let mut configuration = libwebp::WebPConfig::new().map_err(|()| EncodeError::Failed)?;
        let level = if pixels.len() < LARGE { LEVEL_SMALL } else { LEVEL_LARGE };
        // SAFETY: the configuration is initialized, and the level is one of those libwebp knows.
        unsafe { libwebp::WebPConfigLosslessPreset(&mut configuration, level) };
        configuration.thread_level = 1;
        Ok(Compressed { data: encode(&mut pixels, self.area, &configuration)?, has_holes })
    }

    /// With the losses the quality allows, and with holes only for whole blocks.
    fn lossy(&mut self) -> Result<Compressed, EncodeError> {
        // For drawings: keeps lines sharp instead of saving bits around them.
        let preset = libwebp::WebPPreset::WEBP_PRESET_DRAWING;
        let mut configuration =
            libwebp::WebPConfig::new_with_preset(preset, self.quality).map_err(|()| EncodeError::Failed)?;
        // Keeps colored text sharp, too, although colors have half the resolution.
        configuration.use_sharp_yuv = 1;
        configuration.thread_level = 1;
        let has_holes = self.has_holes && self.fill_holes();
        if has_holes {
            // The filter would mix what is in the holes with the pixels around them.
            configuration.filter_strength = 0;
            configuration.exact = 1;
        }
        Ok(Compressed { data: encode(&mut self.pixels, self.area, &configuration)?, has_holes })
    }

    /// Gives all holes the average color of their blocks, which costs next to nothing and does not show at the edges,
    /// where colors with half the resolution reach into the next block. Returns whether there are any.
    fn fill_holes(&mut self) -> bool {
        let Area { width, height, .. } = self.area;
        for pixel in self.pixels.iter_mut().filter(|pixel| **pixel & OPAQUE == SAME) {
            *pixel |= OPAQUE;
        }
        let mut has_holes = false;
        for top in (0..height).step_by(BLOCK) {
            for left in (0..width).step_by(BLOCK) {
                if self.pixels[top * width + left] & OPAQUE != 0 {
                    continue;
                }
                has_holes = true;
                let columns = left..width.min(left + BLOCK);
                let rows = top..height.min(top + BLOCK);
                let count = (columns.len() * rows.len()) as u32;
                let mut sums = [0; 3];
                for y in rows.clone() {
                    for pixel in &self.pixels[y * width..][columns.clone()] {
                        let [blue, green, red, _] = pixel.to_le_bytes();
                        for (sum, channel) in sums.iter_mut().zip([blue, green, red]) {
                            *sum += u32::from(channel);
                        }
                    }
                }
                let [blue, green, red] = sums.map(|sum| (sum / count) as u8);
                for y in rows {
                    self.pixels[y * width..][columns.clone()].fill(u32::from_le_bytes([blue, green, red, 0]));
                }
            }
        }
        has_holes
    }
}

impl Compressed {
    /// The chunk of a frame, still without its time.
    fn frame(self, area: Area) -> Result<Vec<u8>, EncodeError> {
        let mut frame = Vec::with_capacity(24 + self.data.len());
        frame.extend_from_slice(b"ANMF");
        let length = u32::try_from(16 + self.data.len()).map_err(|_| EncodeError::Failed)?;
        frame.extend_from_slice(&length.to_le_bytes());
        for value in [area.x / 2, area.y / 2, area.width - 1, area.height - 1, 0] {
            push_24_bits(&mut frame, value);
        }
        frame.push(if self.has_holes { 0 } else { REPLACES });
        frame.extend_from_slice(&self.data);
        Ok(frame)
    }
}

fn push_24_bits(bytes: &mut Vec<u8>, value: usize) {
    bytes.extend_from_slice(&(value as u32).to_le_bytes()[..3]);
}

/// Compresses the pixels of an area, and returns the chunks of the image. libwebp may change pixels nobody can see.
fn encode(pixels: &mut [u32], area: Area, configuration: &libwebp::WebPConfig) -> Result<Vec<u8>, EncodeError> {
    debug_assert_eq!(pixels.len(), area.size());
    let mut file: Vec<u8> = Vec::new();
    let mut picture = libwebp::WebPPicture::new().map_err(|()| EncodeError::Failed)?;
    picture.width = area.width as c_int;
    picture.height = area.height as c_int;
    picture.use_argb = 1;
    picture.argb = pixels.as_mut_ptr();
    picture.argb_stride = area.width as c_int;
    picture.writer = Some(append);
    picture.custom_ptr = (&raw mut file).cast();
    // SAFETY: both arguments are initialized, and the pixels and the vector stay where they are until libwebp is done.
    let done = unsafe { libwebp::WebPEncode(configuration, &mut picture) };
    // SAFETY: frees what libwebp has allocated for this picture. The pixels are not among it.
    unsafe { libwebp::WebPPictureFree(&mut picture) };
    if done == 0 {
        return Err(EncodeError::Failed);
    }
    let start = if file.get(FILE_HEAD..).is_some_and(|chunks| chunks.starts_with(b"VP8X")) {
        FILE_HEAD + EXTENDED_HEADER
    } else {
        FILE_HEAD
    };
    if file.len() <= start {
        return Err(EncodeError::Failed);
    }
    file.drain(..start);
    Ok(file)
}

/// Takes what libwebp writes.
unsafe extern "C" fn append(bytes: *const u8, length: usize, picture: *const libwebp::WebPPicture) -> c_int {
    if length > 0 {
        // SAFETY: `encode` has put a vector there that nobody else uses meanwhile, and libwebp lends that many bytes.
        unsafe {
            let file = &mut *(*picture).custom_ptr.cast::<Vec<u8>>();
            file.extend_from_slice(slice::from_raw_parts(bytes, length));
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(area: Area, has_holes: bool, pixel: impl Fn(usize, usize) -> u32) -> Part {
        let pixels = (0..area.size()).map(|index| pixel(index % area.width, index / area.width)).collect();
        Part { area, pixels, has_holes, quality: 80.0 }
    }

    #[test]
    fn copies_whole_blocks_around_changes() {
        const WIDTH: usize = 20;
        let before = vec![[100, 100, 100, 255]; WIDTH * WIDTH];
        let mut after = before.clone();
        after[9 * WIDTH + 17] = [0, 0, 255, 255];
        let view = View {
            picture: Image::new(after.as_flattened(), WIDTH, WIDTH, WIDTH * 4).unwrap(),
            before: &before,
            area: Area { x: 17, y: 9, width: 1, height: 1 },
            limits: Limits::new(1.0),
        };
        // Everything has a slightly different color on the screen.
        let mut shown = vec![[102, 102, 102, 255]; WIDTH * WIDTH];
        copy_blocks(&view, Area { x: 16, y: 8, width: 4, height: 8 }, &mut shown);
        for (index, pixel) in shown.iter().enumerate() {
            let is_inside = index % WIDTH >= 16 && (8..16).contains(&(index / WIDTH));
            assert_eq!(*pixel, if is_inside { after[index] } else { [102, 102, 102, 255] }, "{index}");
        }
    }

    #[test]
    fn counts_colors_that_have_to_be_drawn() {
        let area = Area::whole(40, 40);
        assert_eq!(sample(area, false, |x, y| OPAQUE | (x / 4 + y / 20) as u32).count_colors(), 11);
        assert_eq!(sample(area, true, |x, y| if y < 20 { OPAQUE | 7 } else { (x * y) as u32 }).count_colors(), 1);
        assert_eq!(sample(area, false, |x, y| OPAQUE | (x * 64 + y) as u32).count_colors(), FEW_COLORS + 1);
    }

    #[test]
    fn holes_get_the_average_color_of_their_blocks() {
        // Two blocks and a half. The first and the last one are the same as before, and so is one pixel of the second.
        let mut part = sample(Area::whole(20, 9), true, |x, y| match x {
            0..8 if (x + y).is_multiple_of(2) => 0x0010_2030,
            0..8 => 0x0030_4050,
            8 if y == 0 => SAME | 9,
            8..16 => OPAQUE | 0x0011_2233,
            _ => 0xFF,
        });
        assert!(part.fill_holes());
        assert_eq!(part.pixels[..8], [0x0020_3040; 8]);
        assert_eq!(part.pixels[8..10], [OPAQUE | 9, OPAQUE | 0x0011_2233]);
        assert_eq!(part.pixels[16..20], [0xFF; 4]);
        assert_eq!(part.pixels[8 * 20], 0x0020_3040, "blocks at the end of the area may be smaller");

        assert!(!sample(Area::whole(9, 9), true, |_, _| SAME).fill_holes());
    }

    #[test]
    fn a_frame_is_a_chunk_of_its_own() {
        let area = Area { x: 16, y: 400, width: 48, height: 39 };
        for (has_holes, colors, kind) in
            [(false, 5, b"VP8L"), (true, 5, b"VP8L"), (false, 5000, b"VP8 "), (true, 5000, b"ALPH")]
        {
            let part = sample(area, has_holes, |x, y| {
                let color = ((x * 5419 + y * 7907) % colors * 40_503 % 0x0100_0000) as u32;
                if has_holes && x < 8 { color } else { OPAQUE | color }
            });
            let frame = part.compress().unwrap();
            assert_eq!(frame[..4], *b"ANMF");
            assert_eq!(u32::from_le_bytes(frame[4..8].try_into().unwrap()) as usize, frame.len() - 8);
            assert!(frame.len().is_multiple_of(2));
            assert_eq!(frame[8..23], [8, 0, 0, 200, 0, 0, 47, 0, 0, 38, 0, 0, 0, 0, 0]);
            assert_eq!(frame[23], if has_holes { 0 } else { REPLACES });
            assert_eq!(frame[24..28], *kind);
        }
    }
}
