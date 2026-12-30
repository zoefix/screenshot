//! The pixels of a long image. They are in a file, so that they take up no memory of the process.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::ops::Range;
use std::path::{Path, PathBuf};

use memmap2::MmapMut;

use super::MAX_LENGTH;
use super::marks::Layout;
use crate::image::{Image, InvalidArgument};
use crate::pixel::Pixel;

const PIXEL_BYTES: usize = size_of::<Pixel>();

/// The system writes to the disk in pages, on Apple silicon of this size.
const PAGE: usize = 16 * 1024;

/// Lines the disk is asked for at a time.
const STEP: usize = 2048;

/// What has to stay free on the disk, in bytes. A page without a place on the disk would be lost without a word.
const RESERVE: u64 = 256 << 20;

/// An image that can grow in one direction. The file has its greatest size from the beginning, but takes up only as
/// much of the disk as there is in it, so the pixels stay at the same address.
#[derive(Debug)]
pub(super) struct LongImage {
    pixels: MmapMut,
    file: File,
    /// Only where a file that is open cannot be deleted.
    _leftover: Option<Leftover>,
    is_horizontal: bool,
    breadth: usize,
    /// Bytes from one row to the next.
    stride: usize,
    /// Lines the disk has room for.
    secured: usize,
    /// Bytes that have to stay free. Tests change it to fill the disk.
    pub reserve: u64,
}

/// Deletes the file after everything else is done with it.
#[derive(Debug)]
struct Leftover(PathBuf);

impl Drop for Leftover {
    fn drop(&mut self) {
        // Nobody could do anything about a failure.
        let _ = fs::remove_file(&self.0);
    }
}

impl LongImage {
    /// Takes over an empty file.
    pub(super) fn create(path: &Path, layout: &Layout) -> io::Result<Self> {
        let file = File::options().read(true).write(true).open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.len() != 0 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let leftover = if cfg!(unix) {
            // The disk space comes back with the last user of the file, even if the process crashes.
            fs::remove_file(path)?;
            None
        } else {
            Some(Leftover(path.to_owned()))
        };

        let Layout { is_horizontal, lines, breadth, .. } = *layout;
        let (stride, rows) = if is_horizontal {
            ((MAX_LENGTH * PIXEL_BYTES).next_multiple_of(PAGE), breadth)
        } else {
            (breadth * PIXEL_BYTES, MAX_LENGTH)
        };
        file.set_len((stride * rows) as u64)?;
        // SAFETY: the file belongs to this image, and nobody else changes it.
        let pixels = unsafe { MmapMut::map_mut(&file)? };
        let (secured, reserve) = (0, RESERVE);
        let mut image = Self { pixels, file, _leftover: leftover, is_horizontal, breadth, stride, secured, reserve };
        if image.secure(lines) { Ok(image) } else { Err(ErrorKind::StorageFull.into()) }
    }

    /// Makes sure that this many lines fit on the disk.
    pub(super) fn secure(&mut self, lines: usize) -> bool {
        if lines > self.secured {
            let lines = lines.next_multiple_of(STEP).min(MAX_LENGTH);
            let more = self.space(lines) - self.space(self.secured);
            if free_space(&self.file).is_some_and(|free| free < more.saturating_add(self.reserve)) {
                return false;
            }
            self.secured = lines;
        }
        true
    }

    /// Bytes on the disk that lines take up.
    fn space(&self, lines: usize) -> u64 {
        let bytes = if self.is_horizontal {
            (lines * PIXEL_BYTES).next_multiple_of(PAGE) * self.breadth
        } else {
            lines * self.stride
        };
        bytes as u64
    }

    /// Copies some lines of a picture, the first of them to line `at`.
    pub(super) fn write(&mut self, picture: &Image<'_>, lines: Range<usize>, at: usize) {
        if self.is_horizontal {
            let target = at * PIXEL_BYTES..(at + lines.len()) * PIXEL_BYTES;
            for (y, row) in self.pixels.chunks_exact_mut(self.stride).enumerate() {
                row[target.clone()].copy_from_slice(picture.row(y)[lines.clone()].as_flattened());
            }
        } else {
            let target = &mut self.pixels[at * self.stride..];
            for (row, y) in target.chunks_exact_mut(self.stride).zip(lines) {
                row.copy_from_slice(picture.row(y).as_flattened());
            }
        }
    }

    /// Some of its lines as an image.
    pub(super) fn image(&self, lines: Range<usize>) -> Result<Image<'_>, InvalidArgument> {
        let (start, width, height) = if self.is_horizontal {
            (lines.start * PIXEL_BYTES, lines.len(), self.breadth)
        } else {
            (lines.start * self.stride, self.breadth, lines.len())
        };
        Image::new(self.pixels.get(start..).ok_or(InvalidArgument)?, width, height, self.stride)
    }
}

/// Bytes that are free on the disk of a file, if the system tells.
#[cfg(unix)]
fn free_space(file: &File) -> Option<u64> {
    use std::mem::MaybeUninit;
    use std::os::fd::AsRawFd;

    let mut status = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the file is open, and there is room for the answer.
    let result = unsafe { libc::fstatvfs(file.as_raw_fd(), status.as_mut_ptr()) };
    if result != 0 {
        return None;
    }
    // SAFETY: the system has filled it in.
    let status = unsafe { status.assume_init() };
    #[allow(clippy::unnecessary_cast, reason = "the types of these numbers differ from system to system")]
    let (blocks, size) = (status.f_bavail as u64, status.f_frsize as u64);
    Some(blocks.saturating_mul(size))
}

/// Other systems reserve the space for the whole file when it gets its size.
#[cfg(not(unix))]
fn free_space(_: &File) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::super::tests::TemporaryFile;
    use super::*;

    fn picture(width: usize, height: usize, blue: u8) -> Vec<u8> {
        (0..width * height).flat_map(|index| [blue, (index % width) as u8, (index / width) as u8, 255]).collect()
    }

    #[test]
    fn keeps_lines_in_both_directions() {
        for is_horizontal in [false, true] {
            let layout = Layout::new(6, 5, is_horizontal, 1.0);
            let file = TemporaryFile::new();
            let mut long = LongImage::create(&file.path, &layout).unwrap();
            let (first, second) = (picture(6, 5, 1), picture(6, 5, 2));
            long.write(&Image::new(&first, 6, 5, 24).unwrap(), 0..4, 0);
            long.write(&Image::new(&second, 6, 5, 24).unwrap(), 1..5, 3);
            let part = long.image(2..5).unwrap();
            assert_eq!((part.width(), part.height()), if is_horizontal { (3, 5) } else { (6, 3) });
            assert_eq!(part.row(0)[0], if is_horizontal { [1, 2, 0, 255] } else { [1, 0, 2, 255] });
            let image = long.image(0..7).unwrap();
            let expected = if is_horizontal { (7, 5) } else { (6, 7) };
            assert_eq!((image.width(), image.height()), expected);
            for line in 0..7 {
                let (picture, at) = if line < 3 { (1, line) } else { (2, line - 2) };
                for other in 0..layout.breadth {
                    let (pixel, x, y) = if is_horizontal {
                        (image.row(other)[line], at, other)
                    } else {
                        (image.row(line)[other], other, at)
                    };
                    assert_eq!(pixel, [picture, x as u8, y as u8, 255]);
                }
            }
        }
    }

    #[test]
    fn leaves_no_file_behind() {
        let file = TemporaryFile::new();
        let long = LongImage::create(&file.path, &Layout::new(9, 9, false, 1.0)).unwrap();
        assert_eq!(file.path.exists(), !cfg!(unix));
        drop(long);
        assert!(!file.path.exists());
    }

    #[test]
    fn takes_only_an_empty_file() {
        let layout = Layout::new(9, 9, false, 1.0);
        let file = TemporaryFile::new();
        fs::write(&file.path, "something").unwrap();
        assert!(LongImage::create(&file.path, &layout).is_err());
        assert_eq!(fs::read(&file.path).unwrap(), b"something");
        fs::remove_file(&file.path).unwrap();
        assert!(LongImage::create(&file.path, &layout).is_err());
        assert!(LongImage::create(&std::env::temp_dir(), &layout).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn asks_the_disk_before_it_grows() {
        let file = TemporaryFile::new();
        let mut long = LongImage::create(&file.path, &Layout::new(9, 9, false, 1.0)).unwrap();
        long.reserve = u64::MAX;
        assert!(long.secure(STEP), "this much is there already");
        assert!(!long.secure(STEP + 1));
        long.reserve = 0;
        assert!(long.secure(STEP + 1));
        assert_eq!(long.secured, 2 * STEP);
    }
}
