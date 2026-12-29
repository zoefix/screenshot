//! Long captures.
//!
//! A stitcher may move from thread to thread, but only one of them may use it at a time.

use std::ffi::{CStr, c_char};
use std::path::Path;
use std::ptr;

use screenshot_image::{InvalidArgument, StitchResult, Stitcher};

use crate::pixels::ScStatus;
use crate::redact::{ScImage, guard, value};

const SC_STITCH_APPENDED: i32 = 0;
const SC_STITCH_UNCHANGED: i32 = 1;
const SC_STITCH_LOST: i32 = 2;
const SC_STITCH_FULL: i32 = 3;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScStitchStep {
    result: i32,
    length: usize,
    position: usize,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_stitcher_create(
    path: *const c_char,
    width: usize,
    height: usize,
    horizontal: bool,
    scale: f64,
) -> *mut Stitcher {
    let mut stitcher = ptr::null_mut();
    guard(|| {
        if path.is_null() {
            return Err(InvalidArgument);
        }
        // SAFETY: the pointer leads to a string of the caller that ends with a zero.
        let path = unsafe { CStr::from_ptr(path) }.to_str().map_err(|_| InvalidArgument)?;
        let created = Stitcher::new(Path::new(path), width, height, horizontal, scale);
        stitcher = Box::into_raw(Box::new(created.map_err(|_| InvalidArgument)?));
        Ok(())
    });
    stitcher
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_stitcher_add(
    stitcher: *mut Stitcher,
    picture: *const ScImage,
    step: *mut ScStitchStep,
) -> ScStatus {
    guard(|| {
        // SAFETY: the picture is the caller's.
        let picture = unsafe { value(picture)?.image()? };
        // SAFETY: the stitcher comes from `sc_stitcher_create`, is not freed yet, and nobody else uses it meanwhile.
        let stitcher = unsafe { stitcher.as_mut() }.ok_or(InvalidArgument)?;
        if step.is_null() {
            return Err(InvalidArgument);
        }
        let done = stitcher.add(&picture)?;
        let result = match done.result {
            StitchResult::Appended => SC_STITCH_APPENDED,
            StitchResult::Unchanged => SC_STITCH_UNCHANGED,
            StitchResult::Lost => SC_STITCH_LOST,
            StitchResult::Full => SC_STITCH_FULL,
        };
        // SAFETY: the pointer is not null, and the caller has room for a step.
        unsafe { step.write(ScStitchStep { result, length: done.length, position: done.position }) };
        Ok(())
    })
}

/// The long image is complete after every picture, so this may be called at any time and as often as one likes. What it
/// lends is valid until the next picture is added or the stitcher is freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_stitcher_finish(stitcher: *mut Stitcher, image: *mut ScImage) -> ScStatus {
    guard(|| {
        // SAFETY: the stitcher comes from `sc_stitcher_create`, is not freed yet, and nobody changes it meanwhile.
        let long = unsafe { value(stitcher)? }.image()?;
        if image.is_null() {
            return Err(InvalidArgument);
        }
        let lent =
            ScImage { data: long.data().as_ptr(), width: long.width(), height: long.height(), stride: long.stride() };
        // SAFETY: the pointer is not null, and the caller has room for an image.
        unsafe { image.write(lent) };
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_stitcher_free(stitcher: *mut Stitcher) {
    if stitcher.is_null() {
        return;
    }
    guard(|| {
        // SAFETY: the stitcher comes from `sc_stitcher_create`, and the caller returns it only once.
        drop(unsafe { Box::from_raw(stitcher) });
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::path::PathBuf;
    use std::{fs, slice};

    const SC_OK: ScStatus = 0;
    const SC_INVALID_ARGUMENT: ScStatus = 1;

    const WIDTH: usize = 80;
    const HEIGHT: usize = 100;

    /// An empty file, and its path as C wants it.
    struct EmptyFile(PathBuf, CString);

    impl EmptyFile {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("screenshot-ffi-{}-{name}", std::process::id()));
            fs::write(&path, "").unwrap();
            let text = CString::new(path.to_str().unwrap()).unwrap();
            Self(path, text)
        }
    }

    impl Drop for EmptyFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    /// Rows of colors that never repeat.
    fn page(rows: usize) -> Vec<u8> {
        (0..rows)
            .flat_map(|y| {
                let [first, second, ..] = (y as u32).wrapping_mul(0x9E37_79B1).to_be_bytes();
                [first, second, y as u8, 255].repeat(WIDTH)
            })
            .collect()
    }

    fn view(page: &[u8], position: usize) -> ScImage {
        let data = page[position * WIDTH * 4..][..HEIGHT * WIDTH * 4].as_ptr();
        ScImage { data, width: WIDTH, height: HEIGHT, stride: WIDTH * 4 }
    }

    #[test]
    fn puts_pictures_together_and_lends_the_result_twice() {
        let (page, file) = (page(400), EmptyFile::new("add"));
        let mut step = ScStitchStep { result: -1, length: 0, position: 0 };
        let mut image = ScImage { data: ptr::null(), width: 0, height: 0, stride: 0 };
        // SAFETY: the pointers lead to values of this function, and the stitcher is freed last.
        unsafe {
            let stitcher = sc_stitcher_create(file.1.as_ptr(), WIDTH, HEIGHT, false, 1.0);
            assert!(!stitcher.is_null());
            assert_eq!(sc_stitcher_finish(stitcher, &mut image), SC_INVALID_ARGUMENT, "there is no picture yet");
            for (position, result, length) in [
                (0, SC_STITCH_APPENDED, 100),
                (40, SC_STITCH_APPENDED, 140),
                (40, SC_STITCH_UNCHANGED, 140),
                (300, SC_STITCH_LOST, 140),
                (100, SC_STITCH_APPENDED, 200),
            ] {
                assert_eq!(sc_stitcher_add(stitcher, &view(&page, position), &mut step), SC_OK);
                let position = if result == SC_STITCH_LOST { 40 } else { position };
                assert_eq!(step, ScStitchStep { result, length, position });
            }
            for _ in 0..2 {
                assert_eq!(sc_stitcher_finish(stitcher, &mut image), SC_OK);
                assert_eq!((image.width, image.height, image.stride), (WIDTH, 200, WIDTH * 4));
                assert!(slice::from_raw_parts(image.data, 200 * WIDTH * 4) == &page[..200 * WIDTH * 4]);
            }
            sc_stitcher_free(stitcher);
        }
        assert!(!file.0.exists());
    }

    #[test]
    fn refuses_nonsense() {
        let (page, file) = (page(200), EmptyFile::new("refuse"));
        let mut step = ScStitchStep { result: -1, length: 7, position: 7 };
        let mut image = ScImage { data: ptr::null(), width: 0, height: 0, stride: 0 };
        let no_text = c"\xFF\xFE";
        // SAFETY: the pointers are null or lead to values of this function, and the stitcher is freed last.
        unsafe {
            assert!(sc_stitcher_create(ptr::null(), WIDTH, HEIGHT, false, 1.0).is_null());
            assert!(sc_stitcher_create(no_text.as_ptr(), WIDTH, HEIGHT, false, 1.0).is_null());
            assert!(sc_stitcher_create(c"/no/such/folder/file".as_ptr(), WIDTH, HEIGHT, false, 1.0).is_null());
            assert!(sc_stitcher_create(file.1.as_ptr(), 0, HEIGHT, false, 1.0).is_null());
            assert!(sc_stitcher_create(file.1.as_ptr(), WIDTH, HEIGHT, false, f64::NAN).is_null());

            let stitcher = sc_stitcher_create(file.1.as_ptr(), WIDTH, HEIGHT, true, 1.0);
            assert!(!stitcher.is_null());
            let picture = view(&page, 0);
            let small = ScImage { height: HEIGHT - 1, ..picture };
            assert_eq!(sc_stitcher_add(ptr::null_mut(), &picture, &mut step), SC_INVALID_ARGUMENT);
            assert_eq!(sc_stitcher_add(stitcher, ptr::null(), &mut step), SC_INVALID_ARGUMENT);
            assert_eq!(sc_stitcher_add(stitcher, &small, &mut step), SC_INVALID_ARGUMENT);
            assert_eq!(sc_stitcher_add(stitcher, &picture, ptr::null_mut()), SC_INVALID_ARGUMENT);
            assert_eq!(sc_stitcher_finish(ptr::null_mut(), &mut image), SC_INVALID_ARGUMENT);
            assert_eq!(sc_stitcher_finish(stitcher, &mut image), SC_INVALID_ARGUMENT, "nothing was added");
            sc_stitcher_free(stitcher);
            sc_stitcher_free(ptr::null_mut());
        }
        assert_eq!(step, ScStitchStep { result: -1, length: 7, position: 7 });
        assert!(image.data.is_null());
    }
}
