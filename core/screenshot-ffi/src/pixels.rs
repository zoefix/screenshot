//! The C ABI described in `include/screenshot_core.h`.
//!
//! What can be checked is checked. Beyond that these functions trust their callers: a pointer that is not null leads to
//! as much memory as the arguments say, aligned, and changed by nobody else before the call returns.

use std::panic::{self, AssertUnwindSafe};
use std::{ptr, slice};

use screenshot_codec::{EncodeError, PngOptions, WebpOptions, encode_png, encode_webp};
use screenshot_image::{
    Backdrop, ColorStop, ElementMap, Image, InvalidArgument, Look, Padding, Rect, Renderer, Shadow,
};

pub type ScStatus = i32;

const SC_OK: ScStatus = 0;
const SC_INVALID_ARGUMENT: ScStatus = 1;
const SC_ENCODING_FAILED: ScStatus = 2;
const SC_PANICKED: ScStatus = 3;

/// Nobody draws a gradient of more colors. A larger number is a mistake.
const MAX_STOPS: usize = 4096;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ScImage {
    data: *const u8,
    width: usize,
    height: usize,
    stride: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ScImageMut {
    data: *mut u8,
    width: usize,
    height: usize,
    stride: usize,
}

/// A vector taken apart.
#[repr(C)]
#[derive(Debug)]
pub struct ScBuffer {
    data: *mut u8,
    length: usize,
    capacity: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ScLook {
    scale: f64,
    corner_radius: f64,
    content_is_shaped: bool,
    shadow_sigma: f64,
    shadow_offset_y: f64,
    shadow_opacity: f64,
    padding_top: f64,
    padding_left: f64,
    padding_bottom: f64,
    padding_right: f64,
    stops: *const ColorStop,
    stop_count: usize,
    gradient_angle: f64,
    backdrop: ScImage,
    stamp: ScImage,
    stamp_left: usize,
    stamp_top: usize,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ScPngOptions {
    icc_profile: *const u8,
    icc_length: usize,
    pixels_per_point: f64,
    effort: u8,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct ScWebpOptions {
    icc_profile: *const u8,
    icc_length: usize,
    quality: f32,
    lossless: bool,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_buffer_free(buffer: ScBuffer) {
    if buffer.data.is_null() {
        return;
    }
    guard(|| {
        // SAFETY: these are the parts of the vector `hand_over` took apart, and the caller returns them only once.
        drop(unsafe { Vec::from_raw_parts(buffer.data, buffer.length, buffer.capacity) });
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_look_size(
    content_width: usize,
    content_height: usize,
    look: *const ScLook,
    width: *mut usize,
    height: *mut usize,
) -> ScStatus {
    guard(|| {
        if width.is_null() || height.is_null() {
            return Err(EncodeError::InvalidArgument);
        }
        // SAFETY: the look is the caller's.
        let look = unsafe { value(look)?.look()? };
        let canvas = look.canvas(content_width, content_height)?;
        // SAFETY: neither pointer is null, and the caller has room for both numbers.
        unsafe {
            width.write(canvas.width);
            height.write(canvas.height);
        }
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_look_render(
    content: *const ScImage,
    look: *const ScLook,
    output: *const ScImageMut,
) -> ScStatus {
    guard(|| {
        // SAFETY: all three are the caller's.
        let (content, look, output) = unsafe { (value(content)?.image()?, value(look)?.look()?, value(output)?) };
        let renderer = Renderer::new(content, &look)?;
        let canvas = renderer.canvas();
        if (output.width, output.height) != (canvas.width, canvas.height) {
            return Err(EncodeError::InvalidArgument);
        }
        let backdrop = if let Backdrop::Image(image) = look.backdrop { image } else { content };
        let stamp = look.stamp.map_or(content, |stamp| stamp.image);
        // SAFETY: the output is the caller's, and these are all the pixels anyone reads meanwhile.
        let pixels = unsafe { output.pixels([content, backdrop, stamp])? };
        renderer.render(pixels, output.stride)?;
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_png_encode(
    image: *const ScImage,
    look: *const ScLook,
    options: *const ScPngOptions,
    png: *mut ScBuffer,
) -> ScStatus {
    let encode = || {
        // SAFETY: both are the caller's.
        let (image, options) = unsafe { (value(image)?.image()?, value(options)?) };
        // SAFETY: the caller may leave out the look.
        let look = if look.is_null() { None } else { Some(unsafe { value(look)?.look()? }) };
        // SAFETY: the profile is the caller's.
        let color_profile = unsafe { profile(options.icc_profile, options.icc_length)? };
        let options = PngOptions { color_profile, pixels_per_point: options.pixels_per_point, effort: options.effort };
        encode_png(&image, look.as_ref(), &options)
    };
    // SAFETY: the caller has room for a buffer.
    unsafe { hand_over(png, encode) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_webp_encode(
    image: *const ScImage,
    options: *const ScWebpOptions,
    webp: *mut ScBuffer,
) -> ScStatus {
    let encode = || {
        // SAFETY: both are the caller's.
        let (image, options) = unsafe { (value(image)?.image()?, value(options)?) };
        // SAFETY: the profile is the caller's.
        let color_profile = unsafe { profile(options.icc_profile, options.icc_length)? };
        let options = WebpOptions { color_profile, quality: options.quality, lossless: options.lossless };
        encode_webp(&image, &options)
    };
    // SAFETY: the caller has room for a buffer.
    unsafe { hand_over(webp, encode) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_elements_create(screen: *const ScImage, scale: f64) -> *mut ElementMap {
    let mut elements = ptr::null_mut();
    guard(|| {
        // SAFETY: the picture is the caller's.
        let screen = unsafe { value(screen)?.image()? };
        elements = Box::into_raw(Box::new(ElementMap::new(&screen, scale)?));
        Ok(())
    });
    elements
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_elements_at(
    elements: *const ElementMap,
    x: i32,
    y: i32,
    bounds: Rect,
    rects: *mut Rect,
    capacity: usize,
) -> usize {
    let mut count = 0;
    guard(|| {
        if rects.is_null() {
            return Err(EncodeError::InvalidArgument);
        }
        // SAFETY: the map comes from `sc_elements_create` and is not freed yet.
        let found = unsafe { value(elements)? }.at(x, y, bounds);
        count = found.len().min(capacity);
        // SAFETY: the caller has room for `capacity` boxes, and the new ones are nowhere near them.
        unsafe { ptr::copy_nonoverlapping(found.as_ptr(), rects, count) };
        Ok(())
    });
    count
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn sc_elements_free(elements: *mut ElementMap) {
    if elements.is_null() {
        return;
    }
    guard(|| {
        // SAFETY: the map comes from `sc_elements_create`, and the caller returns it only once.
        drop(unsafe { Box::from_raw(elements) });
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

/// Runs an encoder and gives its result away. After a failure the buffer is empty, and freeing it does no harm.
///
/// # Safety
/// `buffer` has to be null or lead to room for a buffer.
unsafe fn hand_over(buffer: *mut ScBuffer, encode: impl FnOnce() -> Result<Vec<u8>, EncodeError>) -> ScStatus {
    if buffer.is_null() {
        return SC_INVALID_ARGUMENT;
    }
    // SAFETY: there is room.
    unsafe { buffer.write(ScBuffer { data: ptr::null_mut(), length: 0, capacity: 0 }) };
    guard(|| {
        let (data, length, capacity) = encode()?.into_raw_parts();
        // SAFETY: there is still room.
        unsafe { buffer.write(ScBuffer { data, length, capacity }) };
        Ok(())
    })
}

/// # Safety
/// `pointer` has to be null or lead to a value that stays as it is for `'a`.
unsafe fn value<'a, T>(pointer: *const T) -> Result<&'a T, InvalidArgument> {
    // SAFETY: what is asked for here is asked of the caller above.
    unsafe { pointer.as_ref() }.ok_or(InvalidArgument)
}

/// # Safety
/// `data` has to be null or lead to `count` values that stay as they are for `'a`.
unsafe fn values<'a, T>(data: *const T, count: usize) -> Result<&'a [T], InvalidArgument> {
    if count == 0 {
        return Ok(&[]);
    }
    if data.is_null() || count > isize::MAX as usize / size_of::<T>() {
        return Err(InvalidArgument);
    }
    // SAFETY: neither null nor too long for a slice, and the rest is asked of the caller above.
    Ok(unsafe { slice::from_raw_parts(data, count) })
}

/// # Safety
/// As for `values`.
unsafe fn profile<'a>(data: *const u8, length: usize) -> Result<Option<&'a [u8]>, InvalidArgument> {
    if data.is_null() || length == 0 {
        return Ok(None);
    }
    // SAFETY: the caller promises the same.
    unsafe { values(data, length) }.map(Some)
}

impl ScImage {
    /// # Safety
    /// The pixels have to stay as they are for `'a`.
    unsafe fn image<'a>(&self) -> Result<Image<'a>, InvalidArgument> {
        let length = Image::byte_length(self.width, self.height, self.stride)?;
        // SAFETY: an image of this size has that many bytes.
        let data = unsafe { values(self.data, length)? };
        Image::new(data, self.width, self.height, self.stride)
    }
}

impl ScImageMut {
    /// The bytes to draw into. They must not be those of an input.
    ///
    /// # Safety
    /// For `'a` nobody else may use them.
    unsafe fn pixels<'a>(&self, inputs: [Image<'_>; 3]) -> Result<&'a mut [u8], InvalidArgument> {
        let length = Image::byte_length(self.width, self.height, self.stride)?;
        let start = self.data.addr();
        let overlaps = |input: &Image<'_>| {
            let input = input.data().as_ptr_range();
            start < input.end.addr() && input.start.addr() < start.saturating_add(length)
        };
        if self.data.is_null() || inputs.iter().any(overlaps) {
            return Err(InvalidArgument);
        }
        // SAFETY: neither null nor too long for a slice, apart from the inputs, and otherwise the caller's promise.
        Ok(unsafe { slice::from_raw_parts_mut(self.data, length) })
    }
}

impl ScLook {
    /// # Safety
    /// The stops, the backdrop and the stamp have to stay as they are for `'a`.
    unsafe fn look<'a>(&self) -> Result<Look<'a>, InvalidArgument> {
        let backdrop = if !self.backdrop.data.is_null() {
            // SAFETY: the caller promises that for the picture,
            Backdrop::Image(unsafe { self.backdrop.image()? })
        } else if self.stop_count <= MAX_STOPS {
            // SAFETY: and for the colors.
            let stops = unsafe { values(self.stops, self.stop_count)? };
            Backdrop::Colors { stops, angle: self.gradient_angle }
        } else {
            return Err(InvalidArgument);
        };
        let look = Look {
            scale: self.scale,
            corner_radius: self.corner_radius,
            content_is_shaped: self.content_is_shaped,
            shadow: Shadow { sigma: self.shadow_sigma, offset_y: self.shadow_offset_y, opacity: self.shadow_opacity },
            padding: Padding {
                top: self.padding_top,
                left: self.padding_left,
                bottom: self.padding_bottom,
                right: self.padding_right,
            },
            backdrop,
            stamp: None,
        };
        if self.stamp.data.is_null() {
            return Ok(look);
        }
        // SAFETY: the caller promises the same for the stamp.
        Ok(look.stamped(unsafe { self.stamp.image()? }, self.stamp_left, self.stamp_top))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_IMAGE: ScImage = ScImage { data: ptr::null(), width: 0, height: 0, stride: 0 };
    const LOOK: ScLook = ScLook {
        scale: 2.0,
        corner_radius: 3.0,
        content_is_shaped: false,
        shadow_sigma: 2.0,
        shadow_offset_y: 1.0,
        shadow_opacity: 0.5,
        padding_top: 1.0,
        padding_left: 2.0,
        padding_bottom: 3.0,
        padding_right: 4.0,
        stops: ptr::null(),
        stop_count: 0,
        gradient_angle: 0.0,
        backdrop: NO_IMAGE,
        stamp: NO_IMAGE,
        stamp_left: 0,
        stamp_top: 0,
    };
    const PNG: ScPngOptions =
        ScPngOptions { icc_profile: ptr::null(), icc_length: 0, pixels_per_point: 2.0, effort: 4 };
    const WEBP: ScWebpOptions =
        ScWebpOptions { icc_profile: ptr::null(), icc_length: 0, quality: 80.0, lossless: false };

    fn image(data: &[u8], width: usize, height: usize) -> ScImage {
        assert_eq!(data.len(), width * height * 4);
        ScImage { data: data.as_ptr(), width, height, stride: width * 4 }
    }

    /// Something other than an empty buffer, to see whether it is overwritten.
    fn stale() -> ScBuffer {
        ScBuffer { data: ptr::dangling_mut(), length: 5, capacity: 7 }
    }

    /// Draws a grey image of 40 × 30 pixels, 52 × 38 with the padding.
    fn draw(look: &ScLook) -> Vec<u8> {
        let data = [90, 100, 110, 255].repeat(40 * 30);
        let (mut width, mut height) = (0, 0);
        // SAFETY: all pointers lead to values of this function.
        let status = unsafe { sc_look_size(40, 30, look, &mut width, &mut height) };
        assert_eq!((status, width, height), (SC_OK, 52, 38));
        let mut pixels = vec![9; width * height * 4];
        let output = ScImageMut { data: pixels.as_mut_ptr(), width, height, stride: width * 4 };
        // SAFETY: the same goes for these.
        assert_eq!(unsafe { sc_look_render(&image(&data, 40, 30), look, &output) }, SC_OK);
        assert_eq!(pixels[(17 * width + 24) * 4..][..4], [90, 100, 110, 255]);
        pixels
    }

    #[test]
    fn draws_every_kind_of_backdrop() {
        let clear = draw(&LOOK);
        assert_eq!(clear[..3], [0; 3]);
        assert!(clear[3] < 128);

        let plain = ScLook { shadow_opacity: 0.0, ..LOOK };
        let stop = ColorStop { position: 0.0, red: 10, green: 20, blue: 30, alpha: 255 };
        assert_eq!(draw(&ScLook { stops: &stop, stop_count: 1, ..plain })[..4], [30, 20, 10, 255]);

        let picture = [1, 2, 3, 255].repeat(6);
        let covered = ScLook { stops: &stop, stop_count: 1, backdrop: image(&picture, 3, 2), ..plain };
        assert_eq!(draw(&covered)[..4], [1, 2, 3, 255]);
    }

    #[test]
    fn draws_a_stamp_over_everything_else() {
        let line = [7, 8, 9, 255].repeat(5);
        let stamped = draw(&ScLook { stamp: image(&line, 5, 1), stamp_left: 47, stamp_top: 37, ..LOOK });
        let before = draw(&LOOK);
        let start = (37 * 52 + 47) * 4;
        assert_eq!(stamped[..start], before[..start]);
        assert_eq!(stamped[start..], line);
    }

    #[test]
    fn refuses_an_output_that_does_not_fit() {
        let data = vec![255; 40 * 30 * 4];
        let content = image(&data, 40, 30);
        let mut pixels = vec![0; 52 * 38 * 4];
        let output = ScImageMut { data: pixels.as_mut_ptr(), width: 52, height: 38, stride: 52 * 4 };
        let own = ScImage { data: pixels.as_ptr(), width: 5, height: 1, stride: 20 };
        // SAFETY: the pointers lead to values of this function.
        let status = unsafe { sc_look_render(&content, &ScLook { stamp: own, ..LOOK }, &output) };
        assert_eq!(status, SC_INVALID_ARGUMENT, "a stamp out of the output itself");
        for output in [
            ScImageMut { width: 51, ..output },
            ScImageMut { height: 39, ..output },
            ScImageMut { stride: 52 * 4 - 1, ..output },
            ScImageMut { data: ptr::null_mut(), ..output },
            // Never written to: the content is recognized first.
            ScImageMut { data: data.as_ptr().cast_mut(), ..output },
        ] {
            // SAFETY: the pointers are null or lead to values of this function.
            let status = unsafe { sc_look_render(&content, &LOOK, &output) };
            assert_eq!(status, SC_INVALID_ARGUMENT, "{output:?}");
        }
    }

    #[test]
    fn encodes_and_frees() {
        let data = [10, 20, 30, 255].repeat(64);
        let content = image(&data, 8, 8);
        let (mut png, mut finished, mut webp) = (stale(), stale(), stale());
        // SAFETY: all pointers lead to values of this function, or are the null of a missing look.
        unsafe {
            assert_eq!(sc_png_encode(&content, ptr::null(), &PNG, &mut png), SC_OK);
            assert_eq!(sc_png_encode(&content, &LOOK, &PNG, &mut finished), SC_OK);
            assert_eq!(sc_webp_encode(&content, &WEBP, &mut webp), SC_OK);
        }
        for (buffer, width) in [(&png, 8), (&finished, 20)] {
            // SAFETY: the buffer is not freed yet.
            let bytes = unsafe { slice::from_raw_parts(buffer.data, buffer.length) };
            assert_eq!(bytes[..8], *b"\x89PNG\r\n\x1a\n");
            assert_eq!(bytes[16..20], [0, 0, 0, width]);
        }
        // SAFETY: as before.
        assert_eq!(unsafe { slice::from_raw_parts(webp.data, 4) }, b"RIFF");
        for buffer in [png, finished, webp] {
            // SAFETY: every buffer is returned once.
            unsafe { sc_buffer_free(buffer) };
        }
    }

    #[test]
    fn leaves_an_empty_buffer_after_a_failure() {
        let data = [255; 4];
        let content = image(&data, 1, 1);
        let encoders: [&dyn Fn(*mut ScBuffer) -> ScStatus; 6] = [
            // SAFETY: the pointers of all six are null or lead to values of this function.
            &|buffer| unsafe { sc_png_encode(ptr::null(), ptr::null(), &PNG, buffer) },
            // SAFETY: as above.
            &|buffer| unsafe { sc_png_encode(&content, ptr::null(), ptr::null(), buffer) },
            // SAFETY: as above.
            &|buffer| unsafe { sc_png_encode(&NO_IMAGE, ptr::null(), &PNG, buffer) },
            // SAFETY: as above.
            &|buffer| unsafe { sc_png_encode(&content, &ScLook { stop_count: 1, ..LOOK }, &PNG, buffer) },
            // SAFETY: as above.
            &|buffer| unsafe { sc_webp_encode(ptr::null(), &WEBP, buffer) },
            // SAFETY: as above.
            &|buffer| unsafe { sc_webp_encode(&content, &ScWebpOptions { quality: 101.0, ..WEBP }, buffer) },
        ];
        for encode in encoders {
            let mut buffer = stale();
            assert_eq!(encode(&mut buffer), SC_INVALID_ARGUMENT);
            assert!(buffer.data.is_null() && buffer.length == 0 && buffer.capacity == 0);
            assert_eq!(encode(ptr::null_mut()), SC_INVALID_ARGUMENT);
            // SAFETY: an empty buffer may be returned as well.
            unsafe { sc_buffer_free(buffer) };
        }
    }

    #[test]
    fn finds_boxes_up_to_the_capacity() {
        const SIDE: usize = 200;
        let mut data = vec![255; SIDE * SIDE * 4];
        for (margin, level) in [(20, 200), (60, 120)] {
            for row in data.chunks_exact_mut(SIDE * 4).take(SIDE - margin).skip(margin) {
                for pixel in row[margin * 4..(SIDE - margin) * 4].chunks_exact_mut(4) {
                    pixel[..3].fill(level);
                }
            }
        }
        let (inner, outer) = (rect(60, 80), rect(20, 160));
        let bounds = rect(0, 200);
        let mut found = [rect(0, 0); 3];
        // SAFETY: all pointers lead to values of this function, and the map is freed last.
        unsafe {
            let elements = sc_elements_create(&image(&data, SIDE, SIDE), 1.0);
            assert!(!elements.is_null());
            assert_eq!(sc_elements_at(elements, 100, 100, bounds, found.as_mut_ptr(), 3), 2);
            assert_eq!(found, [inner, outer, rect(0, 0)]);
            assert_eq!(sc_elements_at(elements, 30, 30, bounds, found.as_mut_ptr(), 1), 1);
            assert_eq!(found, [outer, outer, rect(0, 0)]);
            assert_eq!(sc_elements_at(elements, 100, 100, bounds, found.as_mut_ptr(), 0), 0);
            assert_eq!(sc_elements_at(elements, 100, 100, bounds, ptr::null_mut(), 3), 0);
            sc_elements_free(elements);
        }
    }

    fn rect(origin: i32, side: i32) -> Rect {
        Rect { x: origin, y: origin, width: side, height: side }
    }

    #[test]
    fn does_without_a_map() {
        let mut found = [rect(0, 0)];
        // SAFETY: the pointers are null or lead to a value of this function.
        unsafe {
            assert!(sc_elements_create(ptr::null(), 1.0).is_null());
            assert!(sc_elements_create(&NO_IMAGE, 1.0).is_null());
            assert_eq!(sc_elements_at(ptr::null(), 0, 0, rect(0, 9), found.as_mut_ptr(), 1), 0);
            sc_elements_free(ptr::null_mut());
        }
    }

    #[test]
    fn refuses_a_look_that_leads_nowhere() {
        let (mut width, mut height) = (0, 0);
        let stop = ColorStop { position: 0.0, red: 0, green: 0, blue: 0, alpha: 0 };
        let looks = [
            ScLook { stop_count: 1, ..LOOK },
            ScLook { stops: &stop, stop_count: usize::MAX, ..LOOK },
            ScLook { backdrop: ScImage { data: &stop.red, ..NO_IMAGE }, ..LOOK },
            ScLook { stamp: ScImage { data: &stop.red, ..NO_IMAGE }, ..LOOK },
            ScLook { stamp: image(&[0; 4], 1, 1), stamp_left: usize::MAX, ..LOOK },
            ScLook { stamp: image(&[0; 4], 1, 1), stamp_top: 9 + 8, ..LOOK },
            ScLook { scale: f64::NAN, ..LOOK },
        ];
        // SAFETY: the pointers are null or lead to values of this function.
        unsafe {
            for look in looks {
                assert_eq!(sc_look_size(9, 9, &look, &mut width, &mut height), SC_INVALID_ARGUMENT, "{look:?}");
            }
            assert_eq!(sc_look_size(9, 9, ptr::null(), &mut width, &mut height), SC_INVALID_ARGUMENT);
            assert_eq!(sc_look_size(9, 9, &LOOK, ptr::null_mut(), &mut height), SC_INVALID_ARGUMENT);
            assert_eq!(sc_look_size(9, 9, &LOOK, &mut width, ptr::null_mut()), SC_INVALID_ARGUMENT);
        }
        assert_eq!((width, height), (0, 0));
    }

    #[test]
    fn a_panic_becomes_a_status() {
        assert_eq!(guard(|| panic!("on purpose")), SC_PANICKED);
        assert_eq!(guard(|| Err(EncodeError::Failed)), SC_ENCODING_FAILED);
    }
}
