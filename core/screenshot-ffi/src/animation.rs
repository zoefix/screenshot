//! Animations.
//!
//! An animation may move from thread to thread, but only one of them may use it at a time. It calls back only while one
//! of these functions runs, and only on the thread that has called it.

use std::ffi::c_void;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;

use screenshot_codec::{Animation, AnimationFormat, EncodeError};

use crate::pixels::ScStatus;
use crate::redact::{ScImage, value};

const SC_OK: ScStatus = 0;
const SC_INVALID_ARGUMENT: ScStatus = 1;
const SC_ENCODING_FAILED: ScStatus = 2;
const SC_PANICKED: ScStatus = 3;

const SC_ANIMATION_GIF: i32 = 0;
const SC_ANIMATION_WEBP: i32 = 1;
const SC_ANIMATION_APNG: i32 = 2;

/// Null in C is `None` here.
pub type ScWrite = Option<unsafe extern "C" fn(context: *mut c_void, bytes: *const u8, length: usize) -> bool>;

#[derive(Debug)]
pub struct ScAnimation(Animation<Box<dyn FnMut(&[u8]) -> bool>>);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_animation_create(
    format: i32,
    width: usize,
    height: usize,
    quality: f64,
    write: ScWrite,
    context: *mut c_void,
) -> *mut ScAnimation {
    let mut animation = ptr::null_mut();
    guard(|| {
        let format = match format {
            SC_ANIMATION_GIF => AnimationFormat::Gif,
            SC_ANIMATION_WEBP => AnimationFormat::Webp,
            SC_ANIMATION_APNG => AnimationFormat::Apng,
            _ => return Err(EncodeError::InvalidArgument),
        };
        let write = write.ok_or(EncodeError::InvalidArgument)?;
        let output: Box<dyn FnMut(&[u8]) -> bool> = Box::new(move |bytes| {
            // SAFETY: the caller has given both to each other, for as long as the animation is there. The bytes stay
            // where they are until the function returns.
            unsafe { write(context, bytes.as_ptr(), bytes.len()) }
        });
        let created = Animation::new(format, width, height, quality, output)?;
        animation = Box::into_raw(Box::new(ScAnimation(created)));
        Ok(())
    });
    animation
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_animation_add(
    animation: *mut ScAnimation,
    picture: *const ScImage,
    milliseconds: u32,
) -> ScStatus {
    guard(|| {
        // SAFETY: the picture is the caller's.
        let picture = unsafe { value(picture)?.image()? };
        // SAFETY: the animation comes from `sc_animation_create`, is not freed yet, and nobody else uses it meanwhile.
        let animation = unsafe { animation.as_mut() }.ok_or(EncodeError::InvalidArgument)?;
        animation.0.add(&picture, milliseconds)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_animation_finish(animation: *mut ScAnimation) -> ScStatus {
    guard(|| {
        // SAFETY: the animation comes from `sc_animation_create`, is not freed yet, and nobody else uses it meanwhile.
        let animation = unsafe { animation.as_mut() }.ok_or(EncodeError::InvalidArgument)?;
        animation.0.finish()
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_animation_free(animation: *mut ScAnimation) {
    if animation.is_null() {
        return;
    }
    guard(|| {
        // SAFETY: the animation comes from `sc_animation_create`, and the caller returns it only once.
        drop(unsafe { Box::from_raw(animation) });
        Ok(())
    });
}

/// Turns a result into a status. A panic goes no further.
fn guard(work: impl FnOnce() -> Result<(), EncodeError>) -> ScStatus {
    match panic::catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(())) => SC_OK,
        Ok(Err(EncodeError::InvalidArgument)) => SC_INVALID_ARGUMENT,
        Ok(Err(EncodeError::Failed)) => SC_ENCODING_FAILED,
        Err(_) => SC_PANICKED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::slice;

    const SIDE: usize = 40;

    /// Collects the bytes in a vector, as long as there are not too many calls.
    struct File {
        bytes: Vec<u8>,
        calls_left: usize,
    }

    unsafe extern "C" fn write(context: *mut c_void, bytes: *const u8, length: usize) -> bool {
        // SAFETY: the tests give a file as the context, and the core lends that many bytes.
        let (file, bytes) = unsafe { (&mut *context.cast::<File>(), slice::from_raw_parts(bytes, length)) };
        file.bytes.extend_from_slice(bytes);
        file.calls_left = file.calls_left.saturating_sub(1);
        file.calls_left > 0
    }

    fn picture(blue: u8) -> Vec<u8> {
        [blue, 20, 30, 255].repeat(SIDE * SIDE)
    }

    fn image(data: &[u8]) -> ScImage {
        ScImage { data: data.as_ptr(), width: SIDE, height: SIDE, stride: SIDE * 4 }
    }

    #[test]
    fn writes_every_format() {
        for (format, start) in [
            (SC_ANIMATION_GIF, &b"GIF89a\x28\0\x28\0"[..]),
            (SC_ANIMATION_WEBP, b"RIFF"),
            (SC_ANIMATION_APNG, b"\x89PNG\r\n\x1a\n"),
        ] {
            let mut file = File { bytes: Vec::new(), calls_left: usize::MAX };
            // SAFETY: all pointers lead to values of this function, and the animation is freed last.
            unsafe {
                let animation = sc_animation_create(format, SIDE, SIDE, 0.8, Some(write), (&raw mut file).cast());
                assert!(!animation.is_null());
                for blue in [0, 100, 200] {
                    let picture = picture(blue);
                    assert_eq!(sc_animation_add(animation, &image(&picture), 50), SC_OK);
                }
                assert_eq!(sc_animation_finish(animation), SC_OK);
                assert_eq!(sc_animation_finish(animation), SC_INVALID_ARGUMENT);
                assert_eq!(sc_animation_add(animation, &image(&picture(9)), 50), SC_INVALID_ARGUMENT);
                sc_animation_free(animation);
            }
            assert!(file.bytes.starts_with(start), "format {format}");
            assert!(file.bytes.len() > 80);
        }
    }

    #[test]
    fn ends_when_nobody_takes_the_bytes() {
        for format in [SC_ANIMATION_GIF, SC_ANIMATION_WEBP, SC_ANIMATION_APNG] {
            let mut file = File { bytes: Vec::new(), calls_left: 1 };
            // SAFETY: as above.
            unsafe {
                let animation = sc_animation_create(format, SIDE, SIDE, 0.8, Some(write), (&raw mut file).cast());
                let status = [sc_animation_add(animation, &image(&picture(1)), 50), sc_animation_finish(animation)];
                assert_eq!(status[1], SC_ENCODING_FAILED);
                assert_eq!(sc_animation_add(animation, &image(&picture(2)), 50), SC_ENCODING_FAILED);
                sc_animation_free(animation);
            }
        }
    }

    #[test]
    fn refuses_nonsense() {
        let data = picture(7);
        let small = ScImage { height: SIDE - 1, ..image(&data) };
        let thin = ScImage { stride: SIDE * 4 - 1, ..image(&data) };
        let nowhere = ScImage { data: ptr::null(), ..image(&data) };
        let mut file = File { bytes: Vec::new(), calls_left: usize::MAX };
        let context: *mut c_void = (&raw mut file).cast();
        let write: ScWrite = Some(write);
        // SAFETY: the pointers are null or lead to values of this function, and the animation is freed last.
        unsafe {
            for (format, width, height, quality, write) in [
                (3, SIDE, SIDE, 0.5, write),
                (-1, SIDE, SIDE, 0.5, write),
                (SC_ANIMATION_GIF, 0, SIDE, 0.5, write),
                (SC_ANIMATION_GIF, usize::MAX, usize::MAX, 0.5, write),
                (SC_ANIMATION_WEBP, SIDE, 16_384, 0.5, write),
                (SC_ANIMATION_APNG, SIDE, SIDE, f64::NAN, write),
                (SC_ANIMATION_APNG, SIDE, SIDE, 0.5, None),
            ] {
                assert!(sc_animation_create(format, width, height, quality, write, context).is_null());
            }

            let animation = sc_animation_create(SC_ANIMATION_GIF, SIDE, SIDE, 0.5, write, context);
            for bad in [&small, &thin, &nowhere] {
                assert_eq!(sc_animation_add(animation, bad, 50), SC_INVALID_ARGUMENT, "{bad:?}");
            }
            assert_eq!(sc_animation_add(animation, ptr::null(), 50), SC_INVALID_ARGUMENT);
            assert_eq!(sc_animation_add(ptr::null_mut(), &image(&data), 50), SC_INVALID_ARGUMENT);
            assert_eq!(sc_animation_finish(ptr::null_mut()), SC_INVALID_ARGUMENT);
            assert_eq!(sc_animation_finish(animation), SC_INVALID_ARGUMENT, "nothing was added");
            sc_animation_free(animation);
            sc_animation_free(ptr::null_mut());
        }
        assert!(file.bytes.is_empty());
    }

    #[test]
    fn a_panic_becomes_a_status() {
        assert_eq!(guard(|| panic!("on purpose")), SC_PANICKED);
    }
}
