//! What a line of text looks like, and pictures without their text.
//!
//! As in `pixels`, a pointer that is not null has to lead to as much memory as the arguments say.

use std::slice;

use screenshot_image::{Erased, Image, ImageMut, InvalidArgument, Rect, TextLook, erase_text, text_look};

use crate::pixels::ScStatus;
use crate::redact::{ScImage, ScImageMut, guard, value};

const SC_ERASED_NOTHING: i32 = 0;
const SC_ERASED_FLAT: i32 = 1;
const SC_ERASED_GRADIENT: i32 = 2;
const SC_ERASED_TEXTURE: i32 = 3;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScTextLook {
    color: u32,
    background: u32,
    weight: f64,
    height: f64,
    is_monospaced: bool,
    ink: Rect,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_text_look(
    screen: *const ScImage,
    line: Rect,
    scale: f64,
    is_dense: bool,
    look: *mut ScTextLook,
) -> bool {
    let mut is_there = false;
    guard(|| {
        // SAFETY: the picture is the caller's.
        let screen = unsafe { value(screen)?.image()? };
        if look.is_null() {
            return Err(InvalidArgument);
        }
        if let Some(found) = text_look(&screen, line, scale, is_dense) {
            // SAFETY: the pointer is not null, and the caller has room for a look.
            unsafe { look.write(found.into()) };
            is_there = true;
        }
        Ok(())
    });
    is_there
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_erase_text(
    image: *const ScImageMut,
    lines: *const Rect,
    count: usize,
    scale: f64,
    results: *mut i32,
) -> ScStatus {
    guard(|| {
        // SAFETY: the pixels are the caller's, and nobody else uses them meanwhile. So are the boxes.
        let (mut image, lines) = unsafe { (pixels(value(image)?)?, boxes(lines, count)?) };
        if results.is_null() && count > 0 {
            return Err(InvalidArgument);
        }
        for (index, erased) in erase_text(&mut image, lines, scale)?.into_iter().enumerate() {
            let result = match erased {
                Erased::Nothing => SC_ERASED_NOTHING,
                Erased::Flat => SC_ERASED_FLAT,
                Erased::Gradient => SC_ERASED_GRADIENT,
                Erased::Texture => SC_ERASED_TEXTURE,
            };
            // SAFETY: the pointer is not null, and the caller has room for a number for each box.
            unsafe { results.add(index).write(result) };
        }
        Ok(())
    })
}

/// # Safety
/// For `'a` nobody else may use the pixels.
unsafe fn pixels<'a>(image: &ScImageMut) -> Result<ImageMut<'a>, InvalidArgument> {
    let length = Image::byte_length(image.width, image.height, image.stride)?;
    if image.data.is_null() {
        return Err(InvalidArgument);
    }
    // SAFETY: not null, not too long for a slice, and an image of this size has that many bytes.
    let data = unsafe { slice::from_raw_parts_mut(image.data, length) };
    ImageMut::new(data, image.width, image.height, image.stride)
}

/// # Safety
/// `lines` has to be null or lead to `count` boxes that stay as they are for `'a`.
unsafe fn boxes<'a>(lines: *const Rect, count: usize) -> Result<&'a [Rect], InvalidArgument> {
    if count == 0 {
        return Ok(&[]);
    }
    if lines.is_null() || count > isize::MAX as usize / size_of::<Rect>() {
        return Err(InvalidArgument);
    }
    // SAFETY: neither null nor too long for a slice, and the rest is asked of the caller above.
    Ok(unsafe { slice::from_raw_parts(lines, count) })
}

impl From<TextLook> for ScTextLook {
    fn from(look: TextLook) -> Self {
        let packed = |[red, green, blue]: [u8; 3]| u32::from_be_bytes([0, red, green, blue]);
        Self {
            color: packed(look.color),
            background: packed(look.background),
            weight: look.weight,
            height: look.height,
            is_monospaced: look.is_monospaced,
            ink: look.ink,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    const SC_OK: ScStatus = 0;
    const SC_INVALID_ARGUMENT: ScStatus = 1;

    const WIDTH: usize = 180;
    const HEIGHT: usize = 60;
    const LINE: Rect = Rect { x: 30, y: 25, width: 114, height: 9 };
    const NOTHING: ScTextLook = ScTextLook {
        color: 1,
        background: 2,
        weight: 3.0,
        height: 4.0,
        is_monospaced: false,
        ink: Rect { x: 5, y: 6, width: 7, height: 8 },
    };

    /// White, with thirteen dark blue letters like "n" in the line, 6 wide and 3 apart.
    fn page() -> Vec<u8> {
        let ink = |x: usize, y: usize| {
            let in_line = (30..147).contains(&x) && (25..34).contains(&y);
            in_line && if y == 25 { (x - 30) % 9 < 6 } else { matches!((x - 30) % 9, 0 | 5) }
        };
        (0..WIDTH * HEIGHT)
            .flat_map(|index| if ink(index % WIDTH, index / WIDTH) { [90, 30, 10, 255] } else { [255; 4] })
            .collect()
    }

    fn picture(data: &[u8]) -> ScImage {
        ScImage { data: data.as_ptr(), width: WIDTH, height: HEIGHT, stride: WIDTH * 4 }
    }

    fn canvas(data: &mut [u8]) -> ScImageMut {
        ScImageMut { data: data.as_mut_ptr(), width: WIDTH, height: HEIGHT, stride: WIDTH * 4 }
    }

    #[test]
    fn tells_what_a_line_looks_like() {
        let data = page();
        let mut look = NOTHING;
        // SAFETY: the pointers lead to values of this function.
        assert!(unsafe { sc_text_look(&picture(&data), LINE, 1.0, false, &mut look) });
        assert_eq!((look.color, look.background, look.ink), (0x000A_1E5A, 0x00FF_FFFF, LINE));
        assert!((100.0..=900.0).contains(&look.weight) && (8.0..10.0).contains(&look.height), "{look:?}");
    }

    #[test]
    fn sees_nothing_where_nothing_is() {
        let data = page();
        let mut look = NOTHING;
        // SAFETY: the pointers are null or lead to values of this function.
        unsafe {
            assert!(!sc_text_look(&picture(&data), Rect { y: 45, ..LINE }, 1.0, false, &mut look));
            assert!(!sc_text_look(&picture(&data), Rect { width: 0, ..LINE }, 1.0, false, &mut look));
            assert!(!sc_text_look(&picture(&data), LINE, f64::NAN, false, &mut look));
            assert!(!sc_text_look(ptr::null(), LINE, 1.0, false, &mut look));
            assert!(!sc_text_look(&picture(&data), LINE, 1.0, false, ptr::null_mut()));
        }
        assert_eq!(look, NOTHING);
    }

    #[test]
    fn takes_text_off() {
        let mut data = page();
        let lines = [Rect { y: 45, ..LINE }, LINE, Rect { x: 5000, ..LINE }, LINE];
        let mut results = [-1; 4];
        // SAFETY: the pointers lead to values of this function.
        let status = unsafe { sc_erase_text(&canvas(&mut data), lines.as_ptr(), 4, 1.0, results.as_mut_ptr()) };
        assert_eq!(status, SC_OK);
        assert_eq!(results, [SC_ERASED_NOTHING, SC_ERASED_FLAT, SC_ERASED_NOTHING, SC_ERASED_FLAT]);
        assert!(data.iter().all(|level| *level == 255));
    }

    #[test]
    fn refuses_nonsense() {
        let mut data = page();
        let image = canvas(&mut data);
        let nowhere = ScImageMut { data: ptr::null_mut(), ..image };
        let mut result = -1;
        // SAFETY: the pointers are null or lead to values of this function.
        unsafe {
            assert_eq!(sc_erase_text(ptr::null(), &LINE, 1, 1.0, &mut result), SC_INVALID_ARGUMENT);
            assert_eq!(sc_erase_text(&nowhere, &LINE, 1, 1.0, &mut result), SC_INVALID_ARGUMENT);
            assert_eq!(sc_erase_text(&image, ptr::null(), 1, 1.0, &mut result), SC_INVALID_ARGUMENT);
            assert_eq!(sc_erase_text(&image, &LINE, 1, 1.0, ptr::null_mut()), SC_INVALID_ARGUMENT);
            assert_eq!(sc_erase_text(&image, &LINE, usize::MAX, 1.0, &mut result), SC_INVALID_ARGUMENT);
            assert_eq!(sc_erase_text(&image, &LINE, 1, 0.0, &mut result), SC_INVALID_ARGUMENT);
            assert_eq!(sc_erase_text(&image, ptr::null(), 0, 1.0, ptr::null_mut()), SC_OK);
        }
        assert_eq!(result, -1);
        assert!(data == page(), "nothing was changed");
    }
}
