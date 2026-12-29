//! WebP, encoded by libwebp and wrapped up here when it carries a color profile.

use std::ffi::c_int;
use std::mem::MaybeUninit;
use std::{ptr, slice};

use libwebp_sys as libwebp;
use screenshot_image::Image;

use crate::alpha::straighten;
use crate::{EncodeError, MAX_PROFILE};

/// From 0, the fastest, to 9, the smallest. Beyond this it takes seconds longer to save a few percent.
const LOSSLESS_LEVEL: c_int = 4;

/// The magic number and the length of the file, then the magic number of the format.
const FILE_HEAD: usize = 12;

/// Flags of the extended header.
const HAS_PROFILE: u8 = 0x20;
const HAS_ALPHA: u8 = 0x10;

#[derive(Debug, Clone, Copy)]
pub struct WebpOptions<'a> {
    /// An ICC profile. Without one the image is taken for sRGB.
    pub color_profile: Option<&'a [u8]>,
    /// From 0 to 100, without a meaning for lossless images.
    pub quality: f32,
    pub lossless: bool,
}

/// Encodes an image of up to 16383 pixels in each direction.
pub fn encode_webp(image: &Image<'_>, options: &WebpOptions<'_>) -> Result<Vec<u8>, EncodeError> {
    let limit = libwebp::WEBP_MAX_DIMENSION as usize;
    let quality_fits = options.lossless || (0.0..=100.0).contains(&options.quality);
    let profile = options.color_profile.unwrap_or_default();
    if image.width() > limit || image.height() > limit || !quality_fits || profile.len() > MAX_PROFILE {
        return Err(EncodeError::InvalidArgument);
    }
    let opaque = image.is_opaque();
    let mut picture = Picture::new(image, opaque, options.lossless)?;
    let file = picture.encode(&configuration(options)?)?;
    if profile.is_empty() {
        return Ok(file.bytes().to_vec());
    }
    with_profile(file.bytes(), image, opaque, profile)
}

fn configuration(options: &WebpOptions<'_>) -> Result<libwebp::WebPConfig, EncodeError> {
    let mut configuration = libwebp::WebPConfig::new().map_err(|()| EncodeError::Failed)?;
    configuration.thread_level = 1;
    configuration.quality = options.quality;
    if options.lossless {
        // SAFETY: the configuration is initialized, and the level is one of those libwebp knows.
        unsafe { libwebp::WebPConfigLosslessPreset(&mut configuration, LOSSLESS_LEVEL) };
        // Without this libwebp would overwrite transparent pixels in the picture it is given.
        configuration.exact = 1;
    }
    Ok(configuration)
}

/// The input of libwebp. Knows the image it was made from for as long as it may point into it.
struct Picture<'a> {
    picture: libwebp::WebPPicture,
    image: Image<'a>,
}

impl<'a> Picture<'a> {
    fn new(image: &Image<'a>, opaque: bool, lossless: bool) -> Result<Self, EncodeError> {
        let mut picture = libwebp::WebPPicture::new().map_err(|()| EncodeError::Failed)?;
        picture.width = image.width() as c_int;
        picture.height = image.height() as c_int;
        let mut picture = Self { picture, image: *image };
        if !opaque {
            picture.copy()?;
        } else if !lossless {
            picture.convert()?;
        } else if !picture.borrow() {
            picture.copy()?;
        }
        Ok(picture)
    }

    /// Converts opaque pixels to the YUV planes a lossy image is made from.
    fn convert(&mut self) -> Result<(), EncodeError> {
        let stride = c_int::try_from(self.image.stride()).map_err(|_| EncodeError::InvalidArgument)?;
        let pixels = self.image.data().as_ptr();
        // SAFETY: the picture is initialized and as large as the image, whose rows are `stride` bytes apart.
        let converted = unsafe { libwebp::WebPPictureImportBGRX(&mut self.picture, pixels, stride) };
        if converted == 0 { Err(EncodeError::Failed) } else { Ok(()) }
    }

    /// Points to the pixels of the image where they are, if they are aligned like libwebp's own. Only good for lossless
    /// encoding with `exact` set, which never writes to them.
    fn borrow(&mut self) -> bool {
        let pixels = self.image.data().as_ptr().cast::<u32>();
        let stride = self.image.stride();
        let Ok(argb_stride) = c_int::try_from(stride / size_of::<u32>()) else { return false };
        if !pixels.is_aligned() || !stride.is_multiple_of(size_of::<u32>()) || cfg!(target_endian = "big") {
            return false;
        }
        self.picture.use_argb = 1;
        self.picture.argb = pixels.cast_mut();
        self.picture.argb_stride = argb_stride;
        true
    }

    /// Copies the pixels, which WebP does not want premultiplied.
    fn copy(&mut self) -> Result<(), EncodeError> {
        self.picture.use_argb = 1;
        // SAFETY: the picture is initialized and has its size.
        let allocated = unsafe { libwebp::WebPPictureAlloc(&mut self.picture) };
        if allocated == 0 {
            return Err(EncodeError::Failed);
        }
        let stride = self.picture.argb_stride as usize;
        // SAFETY: libwebp has just allocated `height` rows of `argb_stride` pixels, and nothing else refers to them.
        let pixels = unsafe {
            slice::from_raw_parts_mut(self.picture.argb.cast::<MaybeUninit<u32>>(), stride * self.image.height())
        };
        for (y, row) in pixels.chunks_exact_mut(stride).enumerate() {
            for (target, pixel) in row.iter_mut().zip(self.image.row(y)) {
                target.write(u32::from_le_bytes(straighten(*pixel)));
            }
        }
        Ok(())
    }

    fn encode(&mut self, configuration: &libwebp::WebPConfig) -> Result<File, EncodeError> {
        let mut file = File(libwebp::WebPMemoryWriter { mem: ptr::null_mut(), size: 0, max_size: 0, pad: [0] });
        self.picture.writer = Some(libwebp::WebPMemoryWrite);
        self.picture.custom_ptr = (&raw mut file.0).cast();
        // SAFETY: both arguments are initialized, and the writer stays where it is until libwebp is done.
        let done = unsafe { libwebp::WebPEncode(configuration, &mut self.picture) };
        if done == 0 || file.0.mem.is_null() { Err(EncodeError::Failed) } else { Ok(file) }
    }
}

impl Drop for Picture<'_> {
    fn drop(&mut self) {
        // SAFETY: frees what libwebp allocated for this picture. Borrowed pixels are not among it.
        unsafe { libwebp::WebPPictureFree(&mut self.picture) };
    }
}

/// What libwebp has written, in its own memory.
struct File(libwebp::WebPMemoryWriter);

impl File {
    fn bytes(&self) -> &[u8] {
        // SAFETY: `encode` returns no file without memory, and libwebp has filled `size` bytes of it.
        unsafe { slice::from_raw_parts(self.0.mem, self.0.size) }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: the memory belongs to this writer alone.
        unsafe { libwebp::WebPMemoryWriterClear(&mut self.0) };
    }
}

/// Rebuilds a file with the extended header that a profile requires.
fn with_profile(file: &[u8], image: &Image<'_>, opaque: bool, profile: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let chunks = file.get(FILE_HEAD..).ok_or(EncodeError::Failed)?;
    // Lossy images with alpha have that header already.
    let chunks = if chunks.starts_with(b"VP8X") { chunks.get(18..).ok_or(EncodeError::Failed)? } else { chunks };

    let mut header = [0; 10];
    header[0] = if opaque { HAS_PROFILE } else { HAS_PROFILE | HAS_ALPHA };
    header[4..7].copy_from_slice(&(image.width() as u32 - 1).to_le_bytes()[..3]);
    header[7..].copy_from_slice(&(image.height() as u32 - 1).to_le_bytes()[..3]);

    let mut result = Vec::with_capacity(file.len() + profile.len() + 64);
    result.extend_from_slice(b"RIFF\0\0\0\0WEBP");
    write_chunk(&mut result, b"VP8X", &header);
    write_chunk(&mut result, b"ICCP", profile);
    result.extend_from_slice(chunks);
    let length = u32::try_from(result.len() - 8).map_err(|_| EncodeError::Failed)?;
    result[4..8].copy_from_slice(&length.to_le_bytes());
    Ok(result)
}

/// Chunks begin at even positions.
fn write_chunk(file: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    file.extend_from_slice(kind);
    file.extend_from_slice(&(data.len() as u32).to_le_bytes());
    file.extend_from_slice(data);
    if !data.len().is_multiple_of(2) {
        file.push(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOSSLESS: WebpOptions<'static> = WebpOptions { color_profile: None, quality: 0.0, lossless: true };
    const LOSSY: WebpOptions<'static> = WebpOptions { color_profile: None, quality: 90.0, lossless: false };

    fn picture(width: usize, height: usize, alpha: fn(usize) -> u8) -> Vec<u8> {
        let mut data = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let alpha = alpha(x);
                let color = [x * 5, y * 3, x + y].map(|channel| (channel % 256) as u32 * u32::from(alpha) / 255);
                data.extend(color.map(|channel| channel as u8));
                data.push(alpha);
            }
        }
        data
    }

    fn opaque(_: usize) -> u8 {
        255
    }

    fn fading(x: usize) -> u8 {
        (x * 6).min(255) as u8
    }

    /// The pixels as they are in memory here, but not premultiplied.
    fn decode(file: &[u8]) -> (usize, usize, Vec<u8>) {
        let (mut width, mut height) = (0, 0);
        // SAFETY: the slice describes itself, and libwebp returns width × height pixels or null.
        unsafe {
            let pixels = libwebp::WebPDecodeBGRA(file.as_ptr(), file.len(), &mut width, &mut height);
            assert!(!pixels.is_null());
            let (width, height) = (width as usize, height as usize);
            let copy = slice::from_raw_parts(pixels, width * height * 4).to_vec();
            libwebp::WebPFree(pixels.cast());
            (width, height, copy)
        }
    }

    /// The chunks of a file: their names, where their data begins and how long it is.
    fn chunks(file: &[u8]) -> Vec<(String, &[u8])> {
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize, file.len() - 8);
        assert_eq!(&file[8..12], b"WEBP");
        let mut chunks = Vec::new();
        let mut rest = &file[12..];
        while let Some((head, tail)) = rest.split_first_chunk::<8>() {
            let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
            chunks.push((String::from_utf8_lossy(&head[..4]).into_owned(), &tail[..length]));
            rest = &tail[length.next_multiple_of(2)..];
        }
        assert!(rest.is_empty());
        chunks
    }

    fn straightened(data: &[u8]) -> Vec<u8> {
        data.as_chunks::<4>().0.iter().flat_map(|pixel| straighten(*pixel)).collect()
    }

    #[test]
    fn lossless_images_come_back_unchanged() {
        for alpha in [opaque, fading] {
            let data = picture(61, 40, alpha);
            let image = Image::new(&data, 61, 40, 244).unwrap();
            let file = encode_webp(&image, &LOSSLESS).unwrap();
            assert_eq!(chunks(&file).iter().map(|chunk| &chunk.0).collect::<Vec<_>>(), ["VP8L"]);
            let (width, height, pixels) = decode(&file);
            assert_eq!((width, height), (61, 40));
            assert!(pixels == straightened(&data));
        }
    }

    #[test]
    fn reads_pixels_that_are_not_aligned() {
        let data = picture(20, 10, opaque);
        let mut shifted = vec![0; 3];
        for row in data.chunks_exact(80) {
            shifted.extend_from_slice(row);
            shifted.extend_from_slice(&[0; 5]);
        }
        let image = Image::new(&shifted[3..], 20, 10, 85).unwrap();
        for options in [LOSSLESS, LOSSY] {
            let (width, height, pixels) = decode(&encode_webp(&image, &options).unwrap());
            assert_eq!((width, height), (20, 10));
            assert!(!options.lossless || pixels == data);
        }
    }

    #[test]
    fn lossy_images_stay_close() {
        let data = [30, 120, 200, 255].repeat(64 * 48);
        let image = Image::new(&data, 64, 48, 256).unwrap();
        let (width, height, pixels) = decode(&encode_webp(&image, &LOSSY).unwrap());
        assert_eq!((width, height), (64, 48));
        assert!(pixels.iter().zip(&data).all(|(a, b)| a.abs_diff(*b) < 8));
    }

    #[test]
    fn puts_the_profile_in_front_of_the_image() {
        let profile: Vec<u8> = (0..301).map(|index| index as u8).collect();
        for (options, alpha, image_chunks, flags) in [
            (LOSSLESS, opaque as fn(usize) -> u8, &["VP8L"][..], HAS_PROFILE),
            (LOSSLESS, fading, &["VP8L"], HAS_PROFILE | HAS_ALPHA),
            (LOSSY, opaque, &["VP8 "], HAS_PROFILE),
            (LOSSY, fading, &["ALPH", "VP8 "], HAS_PROFILE | HAS_ALPHA),
        ] {
            let data = picture(50, 30, alpha);
            let image = Image::new(&data, 50, 30, 200).unwrap();
            let file = encode_webp(&image, &WebpOptions { color_profile: Some(&profile), ..options }).unwrap();
            let chunks = chunks(&file);
            assert_eq!(chunks[0], ("VP8X".to_owned(), [flags, 0, 0, 0, 49, 0, 0, 29, 0, 0].as_slice()));
            assert_eq!(chunks[1], ("ICCP".to_owned(), profile.as_slice()));
            assert_eq!(chunks[2..].iter().map(|chunk| &chunk.0).collect::<Vec<_>>(), image_chunks);
            let (width, height, _) = decode(&file);
            assert_eq!((width, height), (50, 30));
        }
    }

    #[test]
    fn rejects_what_webp_cannot_hold() {
        let data = vec![255; 16384 * 4];
        let wide = Image::new(&data, 16384, 1, 16384 * 4).unwrap();
        let high = Image::new(&data, 1, 16384, 4).unwrap();
        assert_eq!(encode_webp(&wide, &LOSSY), Err(EncodeError::InvalidArgument));
        assert_eq!(encode_webp(&high, &LOSSY), Err(EncodeError::InvalidArgument));
        let image = Image::new(&data, 8, 8, 32).unwrap();
        for quality in [-1.0, 101.0, f32::NAN] {
            let options = WebpOptions { quality, ..LOSSY };
            assert_eq!(encode_webp(&image, &options), Err(EncodeError::InvalidArgument));
        }
    }
}
