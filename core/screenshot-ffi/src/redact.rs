//! Making parts of an image unreadable, and what the ruler and the highlighter want to know about pixels.
//!
//! As in `pixels`, a pointer that is not null has to lead to as much memory as the arguments say.

use std::panic::{self, AssertUnwindSafe};
use std::slice;

use screenshot_image::{
    Image, ImageMut, InvalidArgument, Rect, Redaction, RedactionMode, reach_at, redact, text_line_at,
};

use crate::pixels::ScStatus;

const SC_OK: ScStatus = 0;
const SC_INVALID_ARGUMENT: ScStatus = 1;
const SC_PANICKED: ScStatus = 3;

const SC_REDACT_PIXELATE: i32 = 0;
const SC_REDACT_BLUR: i32 = 1;
const SC_REDACT_FILL: i32 = 2;

/// `ScImage` or `ScImageMut`, depending on the pointer.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Pixels<P> {
    pub data: P,
    pub width: usize,
    pub height: usize,
    pub stride: usize,
}

pub type ScImage = Pixels<*const u8>;
pub type ScImageMut = Pixels<*mut u8>;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ScRedaction {
    mode: i32,
    strength: f64,
    scale: f64,
    seed: u64,
    color: u32,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_redact(image: *const ScImageMut, area: Rect, redaction: *const ScRedaction) -> ScStatus {
    guard(|| {
        // SAFETY: both are the caller's, and nobody else uses the pixels meanwhile.
        let (mut image, redaction) = unsafe { (value(image)?.image_mut()?, value(redaction)?) };
        redact(&mut image, area, &redaction.redaction()?)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_text_line_at(screen: *const ScImage, scale: f64, x: i32, y: i32, line: *mut Rect) -> bool {
    let mut is_there = false;
    guard(|| {
        // SAFETY: the picture is the caller's.
        let screen = unsafe { value(screen)?.image()? };
        let (x, y) = (position(x)?, position(y)?);
        if line.is_null() {
            return Err(InvalidArgument);
        }
        if let Some(found) = text_line_at(&screen, scale, x, y) {
            // SAFETY: the pointer is not null, and the caller has room for a box.
            unsafe { line.write(found) };
            is_there = true;
        }
        Ok(())
    });
    is_there
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_reach_at(
    screen: *const ScImage,
    x: i32,
    y: i32,
    tolerance: u8,
    reach: *mut [i32; 4],
) -> bool {
    let status = guard(|| {
        // SAFETY: the picture is the caller's.
        let screen = unsafe { value(screen)?.image()? };
        let found = reach_at(&screen, position(x)?, position(y)?, tolerance).ok_or(InvalidArgument)?;
        if reach.is_null() {
            return Err(InvalidArgument);
        }
        let numbers = [found.left, found.up, found.right, found.down].map(|count| count as i32);
        // SAFETY: the pointer is not null, and the caller has room for four numbers.
        unsafe { reach.write(numbers) };
        Ok(())
    });
    status == SC_OK
}

/// Turns a result into a status. A panic goes no further.
pub(crate) fn guard(work: impl FnOnce() -> Result<(), InvalidArgument>) -> ScStatus {
    match panic::catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(())) => SC_OK,
        Ok(Err(InvalidArgument)) => SC_INVALID_ARGUMENT,
        Err(_) => SC_PANICKED,
    }
}

/// # Safety
/// `pointer` has to be null or lead to a value that stays as it is for `'a`.
pub(crate) unsafe fn value<'a, T>(pointer: *const T) -> Result<&'a T, InvalidArgument> {
    // SAFETY: what is asked for here is asked of the caller above.
    unsafe { pointer.as_ref() }.ok_or(InvalidArgument)
}

fn position(coordinate: i32) -> Result<usize, InvalidArgument> {
    usize::try_from(coordinate).map_err(|_| InvalidArgument)
}

impl ScImage {
    /// # Safety
    /// The pixels have to stay as they are for `'a`.
    pub(crate) unsafe fn image<'a>(&self) -> Result<Image<'a>, InvalidArgument> {
        let length = Image::byte_length(self.width, self.height, self.stride)?;
        if self.data.is_null() {
            return Err(InvalidArgument);
        }
        // SAFETY: not null, not too long for a slice, and an image of this size has that many bytes.
        let data = unsafe { slice::from_raw_parts(self.data, length) };
        Image::new(data, self.width, self.height, self.stride)
    }
}

impl ScImageMut {
    /// # Safety
    /// For `'a` nobody else may use the pixels.
    unsafe fn image_mut<'a>(&self) -> Result<ImageMut<'a>, InvalidArgument> {
        let length = Image::byte_length(self.width, self.height, self.stride)?;
        if self.data.is_null() {
            return Err(InvalidArgument);
        }
        // SAFETY: not null, not too long for a slice, and an image of this size has that many bytes.
        let data = unsafe { slice::from_raw_parts_mut(self.data, length) };
        ImageMut::new(data, self.width, self.height, self.stride)
    }
}

impl ScRedaction {
    fn redaction(&self) -> Result<Redaction, InvalidArgument> {
        let [_, red, green, blue] = self.color.to_be_bytes();
        let mode = match self.mode {
            SC_REDACT_PIXELATE => RedactionMode::Pixelate,
            SC_REDACT_BLUR => RedactionMode::Blur,
            SC_REDACT_FILL => RedactionMode::Fill { red, green, blue },
            _ => return Err(InvalidArgument),
        };
        Ok(Redaction { mode, strength: self.strength, scale: self.scale, seed: self.seed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    const SIDE: usize = 40;
    const AREA: Rect = Rect { x: 10, y: 10, width: 20, height: 5 };
    const FILL: ScRedaction =
        ScRedaction { mode: SC_REDACT_FILL, strength: 0.5, scale: 2.0, seed: 1, color: 0x00FF_453A };

    /// White, with a black bar at x 12, 3 pixels wide and 10 high, from y 15 on.
    fn screen() -> Vec<u8> {
        let ink = |x: usize, y: usize| (12..15).contains(&x) && (15..25).contains(&y);
        (0..SIDE * SIDE)
            .flat_map(|index| if ink(index % SIDE, index / SIDE) { [0, 0, 0, 255] } else { [255; 4] })
            .collect()
    }

    fn image(data: &[u8]) -> ScImage {
        ScImage { data: data.as_ptr(), width: SIDE, height: SIDE, stride: SIDE * 4 }
    }

    fn redacted(area: Rect, redaction: &ScRedaction) -> (ScStatus, Vec<u8>) {
        let mut data = screen();
        let image = ScImageMut { data: data.as_mut_ptr(), width: SIDE, height: SIDE, stride: SIDE * 4 };
        // SAFETY: the pointers lead to values of this function.
        let status = unsafe { sc_redact(&image, area, redaction) };
        (status, data)
    }

    #[test]
    fn overwrites_in_every_mode() {
        let (status, filled) = redacted(AREA, &FILL);
        assert_eq!(status, SC_OK);
        assert_eq!(filled[(10 * SIDE + 10) * 4..][..4], [0x3A, 0x45, 0xFF, 255]);
        assert_eq!(filled[(9 * SIDE + 10) * 4..][..4], [255; 4]);

        let around_the_bar = Rect { x: 5, y: 12, width: 20, height: 16 };
        for mode in [SC_REDACT_PIXELATE, SC_REDACT_BLUR] {
            let (status, data) = redacted(around_the_bar, &ScRedaction { mode, ..FILL });
            assert_eq!(status, SC_OK);
            assert!(data[(20 * SIDE + 13) * 4] > 100, "the bar is gone after mode {mode}");
            assert_eq!(data[(28 * SIDE + 13) * 4..][..4], [255; 4]);
        }
    }

    #[test]
    fn refuses_to_redact_nonsense() {
        let bad = [
            (AREA, ScRedaction { mode: 3, ..FILL }),
            (AREA, ScRedaction { mode: -1, ..FILL }),
            (AREA, ScRedaction { strength: f64::NAN, ..FILL }),
            (AREA, ScRedaction { scale: 0.0, ..FILL }),
            (Rect { width: -1, ..AREA }, FILL),
        ];
        for (area, redaction) in bad {
            let (status, data) = redacted(area, &redaction);
            assert_eq!(status, SC_INVALID_ARGUMENT, "{redaction:?}");
            assert!(data == screen(), "nothing was changed");
        }
        let nowhere = ScImageMut { data: ptr::null_mut(), width: 1, height: 1, stride: 4 };
        // SAFETY: the pointers are null or lead to values of this function.
        unsafe {
            assert_eq!(sc_redact(ptr::null(), AREA, &FILL), SC_INVALID_ARGUMENT);
            assert_eq!(sc_redact(&nowhere, AREA, &FILL), SC_INVALID_ARGUMENT);
            assert_eq!(sc_redact(&nowhere, AREA, ptr::null()), SC_INVALID_ARGUMENT);
        }
    }

    #[test]
    fn measures_in_all_directions() {
        let data = screen();
        let mut reach = [-1; 4];
        // SAFETY: the pointers are null or lead to values of this function.
        unsafe {
            assert!(sc_reach_at(&image(&data), 13, 20, 5, &mut reach));
            assert_eq!(reach, [1, 5, 1, 4]);
            assert!(sc_reach_at(&image(&data), 2, 20, 5, &mut reach));
            assert_eq!(reach, [2, 20, 9, 19]);
            for (x, y) in [(-1, 0), (0, -1), (40, 0), (0, 40), (i32::MIN, i32::MAX)] {
                assert!(!sc_reach_at(&image(&data), x, y, 5, &mut reach));
            }
            assert!(!sc_reach_at(ptr::null(), 1, 1, 5, &mut reach));
            assert!(!sc_reach_at(&image(&data), 1, 1, 5, ptr::null_mut()));
        }
        assert_eq!(reach, [2, 20, 9, 19]);
    }

    #[test]
    fn finds_the_line_of_text_or_nothing() {
        const WIDTH: usize = 200;
        // Thirteen letters like "n", 6 wide and 8 high, 3 apart.
        let ink = |x: usize, y: usize| {
            let in_line = (20..137).contains(&x) && (20..28).contains(&y);
            in_line && if y == 20 { (x - 20) % 9 < 6 } else { matches!((x - 20) % 9, 0 | 5) }
        };
        let data: Vec<u8> = (0..WIDTH * SIDE)
            .flat_map(|index| if ink(index % WIDTH, index / WIDTH) { [0, 0, 0, 255] } else { [255; 4] })
            .collect();
        let screen = ScImage { data: data.as_ptr(), width: WIDTH, height: SIDE, stride: WIDTH * 4 };
        let nothing = Rect { x: 0, y: 0, width: 0, height: 0 };
        let mut line = nothing;
        // SAFETY: the pointers are null or lead to values of this function.
        unsafe {
            assert!(!sc_text_line_at(&screen, 1.0, 60, 38, &mut line));
            assert!(!sc_text_line_at(&screen, 1.0, -1, 24, &mut line));
            assert!(!sc_text_line_at(&screen, f64::NAN, 60, 24, &mut line));
            assert!(!sc_text_line_at(ptr::null(), 1.0, 60, 24, &mut line));
            assert!(!sc_text_line_at(&screen, 1.0, 60, 24, ptr::null_mut()));
            assert_eq!(line, nothing);
            assert!(sc_text_line_at(&screen, 1.0, 60, 24, &mut line));
        }
        assert_eq!(line, Rect { x: 20, y: 20, width: 114, height: 8 });
    }

    #[test]
    fn a_panic_becomes_a_status() {
        assert_eq!(guard(|| panic!("on purpose")), SC_PANICKED);
    }
}
