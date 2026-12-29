//! The image data: strips of rows, each filtered and compressed on one thread, joined to a single zlib stream.
//!
//! Every strip but the last ends on a byte boundary, and every strip but the first starts with the window of the one
//! before it, so the seams cost next to nothing. A strip becomes a chunk of its own; to a decoder that makes no
//! difference.

use std::collections::BTreeMap;
use std::mem;
use std::sync::{Mutex, PoisonError};

use screenshot_image::{Pixel, parallel};
use zlib_rs::adler32::{adler32, adler32_combine};
use zlib_rs::{Deflate, DeflateFlush, Status};

use super::filter::{self, Filter};
use super::{Source, bound, write_chunk};
use crate::EncodeError;
use crate::alpha::straighten;

/// How far back deflate looks for repetitions.
const WINDOW: usize = 32 * 1024;

/// Bytes of filtered rows in a strip. Large images could do with larger strips, but every thread holds one.
const MIN_STRIP: usize = 256 * 1024;
const MAX_STRIP: usize = 512 * 1024;

/// Enough strips for the threads to finish at about the same time.
const STRIPS_PER_WORKER: usize = 4;

/// Deflate with a window of 32 KB, as `Deflate` uses it.
const STREAM_HEADER: [u8; 2] = [0x78, 0x9C];

/// The length and the name in front of a chunk's data, and the checksum behind it.
const CHUNK_HEAD: usize = 8;
const CHUNK_TAIL: usize = 4;

/// Appends the chunks with the image data.
pub(super) fn write(png: &mut Vec<u8>, source: &Source<'_>, opaque: bool, effort: u8) -> Result<(), EncodeError> {
    let (width, height) = source.size();
    let channels = if opaque { 3 } else { 4 };
    let line = 1 + width * channels;
    let workers = parallel::workers(line * height, MIN_STRIP);
    let strip = (line * height / (workers * STRIPS_PER_WORKER)).clamp(MIN_STRIP, MAX_STRIP);
    let layout = Layout { width, height, channels, line, rows: (strip / line).max(1) };
    let count = height.div_ceil(layout.rows);

    let assembly = Mutex::new(Assembly { png, next: 0, checksum: 1, waiting: BTreeMap::new() });
    let shared = &assembly;
    parallel::for_each(workers, 0..count, || {
        let mut encoder = StripEncoder::new(source, layout, effort);
        move |index: usize| {
            // A strip that fails is missed below.
            if let Some(strip) = encoder.encode(index) {
                shared.lock().unwrap_or_else(PoisonError::into_inner).add(index, strip);
            }
        }
    });
    let Assembly { png, next, checksum, .. } = assembly.into_inner().unwrap_or_else(PoisonError::into_inner);
    if next != count {
        return Err(EncodeError::Failed);
    }
    write_chunk(png, b"IDAT", &checksum.to_be_bytes());
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct Layout {
    width: usize,
    height: usize,
    channels: usize,
    /// Bytes of a filtered row.
    line: usize,
    /// Rows of a strip.
    rows: usize,
}

/// A finished chunk, with the checksum and the length of the data before compression.
struct Strip<C> {
    chunk: C,
    checksum: u32,
    length: usize,
}

/// Brings the strips back into order.
struct Assembly<'a> {
    png: &'a mut Vec<u8>,
    /// The strip that comes next, and the checksum of all before it.
    next: usize,
    checksum: u32,
    /// Strips that were finished before their turn.
    waiting: BTreeMap<usize, Strip<Vec<u8>>>,
}

impl Assembly<'_> {
    fn add(&mut self, index: usize, strip: Strip<&[u8]>) {
        if index != self.next {
            let Strip { chunk, checksum, length } = strip;
            self.waiting.insert(index, Strip { chunk: chunk.to_vec(), checksum, length });
            return;
        }
        self.append(&strip);
        while let Some(strip) = self.waiting.remove(&self.next) {
            self.append(&strip);
        }
    }

    fn append<C: AsRef<[u8]>>(&mut self, strip: &Strip<C>) {
        self.png.extend_from_slice(strip.chunk.as_ref());
        self.checksum = adler32_combine(self.checksum, strip.checksum, strip.length as u64);
        self.next += 1;
    }
}

/// Makes strips, one after the other, in buffers it keeps.
struct StripEncoder<'a> {
    source: &'a Source<'a>,
    layout: Layout,
    filters: &'static [Filter],
    deflate: Deflate,
    /// A row as the look draws it. Empty for a plain image, whose rows are read in place.
    pixels: Vec<Pixel>,
    /// The current row and the one above it, in the channels of the PNG.
    row: Vec<u8>,
    above: Vec<u8>,
    trial: Vec<u8>,
    filtered: Vec<u8>,
    chunk: Vec<u8>,
}

impl<'a> StripEncoder<'a> {
    fn new(source: &'a Source<'a>, layout: Layout, effort: u8) -> Self {
        let Layout { width, channels, line, rows, .. } = layout;
        let drawn = if matches!(source, Source::Look(_)) { width } else { 0 };
        let bytes = || vec![0; width * channels];
        Self {
            source,
            layout,
            filters: filter::for_effort(effort),
            deflate: Deflate::new(i32::from(effort), false, 15),
            pixels: vec![[0; 4]; drawn],
            row: bytes(),
            above: bytes(),
            trial: bytes(),
            filtered: vec![0; (WINDOW.div_ceil(line) + rows) * line],
            chunk: vec![0; CHUNK_HEAD + STREAM_HEADER.len() + bound(rows * line) + CHUNK_TAIL],
        }
    }

    fn encode(&mut self, index: usize) -> Option<Strip<&[u8]>> {
        let Layout { height, channels, line, rows, .. } = self.layout;
        let first = index * rows;
        let end = height.min(first + rows);
        // The end of the strip before belongs to the window. Filtering it again is faster than waiting for it.
        let start = first.saturating_sub(WINDOW.div_ceil(line));
        if start > 0 {
            self.load(start - 1);
        } else {
            self.row.fill(0);
        }
        for y in start..end {
            self.load(y);
            let out = &mut self.filtered[(y - start) * line..][..line];
            filter::apply(self.filters, &self.row, &self.above, channels, out, &mut self.trial);
        }
        let (before, data) = self.filtered[..(end - start) * line].split_at((first - start) * line);
        let window = &before[before.len().saturating_sub(WINDOW)..];

        self.deflate.reset();
        if !window.is_empty() {
            self.deflate.set_dictionary(window).ok()?;
        }
        let (flush, done) = if end == height {
            (DeflateFlush::Finish, Status::StreamEnd)
        } else {
            (DeflateFlush::SyncFlush, Status::Ok)
        };
        let head = if index == 0 { CHUNK_HEAD + STREAM_HEADER.len() } else { CHUNK_HEAD };
        self.chunk[CHUNK_HEAD..][..STREAM_HEADER.len()].copy_from_slice(&STREAM_HEADER);
        let room = &mut self.chunk[head..];
        let limit = room.len() - CHUNK_TAIL;
        let status = self.deflate.compress(data, room, flush).ok()?;
        let written = self.deflate.total_out() as usize;
        if status != done || self.deflate.total_in() != data.len() as u64 || written > limit {
            return None;
        }

        let tail = head + written;
        self.chunk[..4].copy_from_slice(&((tail - CHUNK_HEAD) as u32).to_be_bytes());
        self.chunk[4..CHUNK_HEAD].copy_from_slice(b"IDAT");
        let checksum = crc32fast::hash(&self.chunk[4..tail]);
        self.chunk[tail..][..CHUNK_TAIL].copy_from_slice(&checksum.to_be_bytes());
        Some(Strip { chunk: &self.chunk[..tail + CHUNK_TAIL], checksum: adler32(1, data), length: data.len() })
    }

    /// Moves on to row `y`; what was the current row is then the one above.
    fn load(&mut self, y: usize) {
        mem::swap(&mut self.row, &mut self.above);
        let pixels = self.source.row(y, &mut self.pixels);
        if self.layout.channels == 3 {
            copy_opaque(pixels, &mut self.row);
        } else {
            copy_straight(pixels, &mut self.row);
        }
    }
}

fn copy_opaque(pixels: &[Pixel], out: &mut [u8]) {
    for ([blue, green, red, _], out) in pixels.iter().zip(out.as_chunks_mut::<3>().0) {
        *out = [*red, *green, *blue];
    }
}

fn copy_straight(pixels: &[Pixel], out: &mut [u8]) {
    const BLOCK: usize = 16;
    for (pixels, out) in pixels.chunks(BLOCK).zip(out.as_chunks_mut::<4>().0.chunks_mut(BLOCK)) {
        // Nearly all pixels are opaque, and those only change their order.
        let opaque = pixels.iter().fold(u8::MAX, |alpha, pixel| alpha & pixel[3]) == u8::MAX;
        for (pixel, out) in pixels.iter().zip(out) {
            let [blue, green, red, alpha] = if opaque { *pixel } else { straighten(*pixel) };
            *out = [red, green, blue, alpha];
        }
    }
}
