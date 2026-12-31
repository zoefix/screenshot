//! Writes files with the encoders of the system. None of them learns anything about the user or the computer.

use std::ptr::null;

use screenshot_output::encoder::{Picture, srgb_profile};
use screenshot_settings::ImageFormat;
use windows::Win32::Foundation::{E_UNEXPECTED, HGLOBAL, WINCODEC_ERR_COMPONENTNOTFOUND};
use windows::Win32::Graphics::Imaging::{
    GUID_ContainerFormatHeif, GUID_ContainerFormatJpeg, GUID_ContainerFormatTiff, GUID_WICPixelFormat24bppBGR,
    GUID_WICPixelFormat32bppBGRA, GUID_WICPixelFormat32bppPBGRA, WICBitmapEncoderNoCache, WICConvertBitmapSource,
    WICJpegYCrCbSubsampling444, WICTiffCompressionLZWHDifferencing,
};
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, PROPBAG2};
use windows::Win32::System::Com::{IStream, STREAM_SEEK_END, STREAM_SEEK_SET};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{Error, GUID, PCWSTR, PWSTR, Result, w};

use crate::system::{has_transparency, imaging};

/// Pixels of an inch where a point has one pixel.
const DOTS_PER_INCH: f64 = 96.0;

/// `WICHeifCompressionHEVC` and `WICHeifCompressionAV1`, which the crate does not know yet.
const HEVC: u8 = 2;
const AV1: u8 = 3;

/// What an encoder should do, each with its name.
fn wishes(format: ImageFormat, quality: f64) -> Vec<(PCWSTR, VARIANT)> {
    let quality = (w!("ImageQuality"), VARIANT::from(quality as f32));
    let method = w!("HeifCompressionMethod");
    match format {
        // Otherwise there is less color than light, and red letters get blurred.
        ImageFormat::Jpeg => {
            vec![quality, (w!("JpegYCrCbSubsampling"), VARIANT::from(WICJpegYCrCbSubsampling444.0 as u8))]
        }
        ImageFormat::Tiff => {
            vec![(w!("TiffCompressionMethod"), VARIANT::from(WICTiffCompressionLZWHDifferencing.0 as u8))]
        }
        ImageFormat::Heic => vec![quality, (method, VARIANT::from(HEVC))],
        ImageFormat::Avif => vec![quality, (method, VARIANT::from(AV1))],
        _ => Vec::new(),
    }
}

/// A file with a picture, or an error if the system has no encoder for it. JPEG, TIFF and, where there is one, HEIC and
/// AVIF.
pub fn write(picture: &Picture, format: ImageFormat, quality: f64, scale: f64) -> Result<Vec<u8>> {
    let container = match format {
        ImageFormat::Jpeg => GUID_ContainerFormatJpeg,
        ImageFormat::Tiff => GUID_ContainerFormatTiff,
        ImageFormat::Heic | ImageFormat::Avif => GUID_ContainerFormatHeif,
        _ => return Err(WINCODEC_ERR_COMPONENTNOTFOUND.into()),
    };
    let file = encode(picture, &container, wishes(format, quality), scale * DOTS_PER_INCH)?;
    // An encoder that does not know AV1 leaves out the wish and writes HEIC.
    if format == ImageFormat::Avif && !has_brand(&file, b"avif") {
        return Err(WINCODEC_ERR_COMPONENTNOTFOUND.into());
    }
    Ok(file)
}

fn encode(picture: &Picture, container: &GUID, wishes: Vec<(PCWSTR, VARIANT)>, dots_per_inch: f64) -> Result<Vec<u8>> {
    let (width, height, colors) = (picture.width(), picture.height(), srgb_profile());
    // The encoder for HEIF says no to some of this, depending on its version, and the image is fine without it.
    let accepted = |result: Result<()>| if *container == GUID_ContainerFormatHeif { Ok(()) } else { result };
    // SAFETY: Everything that a call points to lives until it returns, and there are as many pixels as the size says.
    unsafe {
        let factory = imaging()?;
        let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let encoder = factory.CreateEncoder(container, null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let (frame, options) = frame.zip(options).ok_or_else(|| Error::from(E_UNEXPECTED))?;
        for (name, value) in wishes {
            let option = PROPBAG2 { pstrName: PWSTR(name.0.cast_mut()), ..Default::default() };
            accepted(options.Write(1, &option, &value))?;
        }
        frame.Initialize(&options)?;
        frame.SetSize(width, height)?;
        accepted(frame.SetResolution(dots_per_inch, dots_per_inch))?;
        let is_opaque = picture.is_opaque();
        // The encoder answers with the format that it takes instead.
        let mut pixels = if is_opaque { GUID_WICPixelFormat24bppBGR } else { GUID_WICPixelFormat32bppBGRA };
        frame.SetPixelFormat(&mut pixels)?;
        let profile = factory.CreateColorContext()?;
        profile.InitializeFromMemory(&colors)?;
        accepted(frame.SetColorContexts(&[Some(profile)]))?;

        let solid = if is_opaque || has_transparency(&factory, &pixels)? {
            None
        } else {
            let mut solid = picture.clone();
            solid.lay_on_white();
            Some(solid)
        };
        let bytes = solid.as_ref().unwrap_or(picture).pixels();
        let source = factory.CreateBitmapFromMemory(width, height, &GUID_WICPixelFormat32bppPBGRA, width * 4, bytes)?;
        frame.WriteSource(&WICConvertBitmapSource(&pixels, &source)?, null())?;
        frame.Commit()?;
        encoder.Commit()?;
        contents(&stream)
    }
}

/// Everything that was written.
fn contents(stream: &IStream) -> Result<Vec<u8>> {
    let (mut length, mut read) = (0, 0);
    // SAFETY: There is as much room as the stream is long.
    unsafe {
        stream.Seek(0, STREAM_SEEK_END, Some(&mut length))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let length = u32::try_from(length)?;
        let mut bytes = vec![0_u8; length as usize];
        stream.Read(bytes.as_mut_ptr().cast(), length, Some(&mut read)).ok()?;
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}

/// HEIF and its relatives begin with a list of what they are.
fn has_brand(file: &[u8], brand: &[u8; 4]) -> bool {
    let length = file.first_chunk::<4>().map_or(0, |length| u32::from_be_bytes(*length) as usize);
    let head = file.get(4..length).and_then(|head| head.strip_prefix(b"ftyp"));
    head.is_some_and(|brands| brands.as_chunks::<4>().0.contains(brand))
}

#[cfg(test)]
mod tests {
    use screenshot_output::encoder::Fit;

    use super::*;
    use crate::reading::read;

    /// Green, and at the right half of it shines through.
    fn picture(width: u32, height: u32) -> Picture {
        let color = |index: u32| if index % width < width / 2 { [40, 200, 60, 255] } else { [20, 100, 30, 128] };
        Picture::new(width, height, (0..width * height).flat_map(color).collect()).unwrap()
    }

    fn solid(width: u32, height: u32) -> Picture {
        let mut picture = picture(width, height);
        picture.lay_on_white();
        picture
    }

    fn has(file: &[u8], part: &[u8]) -> bool {
        file.windows(part.len()).any(|bytes| bytes == part)
    }

    /// How far the picture in a file is from what it should be, for all channels on average. Both lie on white.
    fn difference(file: &[u8], expected: &Picture) -> f64 {
        let found = read(file, Fit::Within(5120)).unwrap();
        assert_eq!((found.width(), found.height()), (expected.width(), expected.height()));
        let all = found.pixels().iter().zip(expected.pixels()).map(|(a, b)| u64::from(a.abs_diff(*b)));
        all.sum::<u64>() as f64 / expected.pixels().len() as f64
    }

    #[test]
    fn a_jpeg_says_what_its_colors_and_its_size_mean() {
        windows::core::init_mta().unwrap();
        let file = write(&solid(64, 48), ImageFormat::Jpeg, 0.9, 1.5).unwrap();
        // 144 pixels are an inch.
        assert!(file.starts_with(b"\xFF\xD8\xFF\xE0\0\x10JFIF\0") && file[13..18] == [1, 0, 144, 0, 144]);
        assert!(has(&file, b"ICC_PROFILE\0") && has(&file, b"mntrRGB XYZ "));
        assert!(!has(&file, b"Exif") && !has(&file, b"http"), "nothing else");
        assert!(difference(&file, &solid(64, 48)) < 3.0);

        let noise = (0..64 * 48).flat_map(|index| [index * 7, index * 13, index, 255].map(|level: u32| level as u8));
        let noise = Picture::new(64, 48, noise.collect()).unwrap();
        let size = |quality| write(&noise, ImageFormat::Jpeg, quality, 1.0).unwrap().len();
        assert!(size(0.2) < size(0.9));
    }

    #[test]
    fn a_tiff_loses_nothing() {
        windows::core::init_mta().unwrap();
        let file = write(&picture(64, 48), ImageFormat::Tiff, 0.9, 2.0).unwrap();
        assert!(file.starts_with(b"II*\0") && has(&file, b"mntrRGB XYZ "));
        assert!(difference(&file, &solid(64, 48)) <= 1.0, "but for the last digit where something shines through");
        assert!(file.len() < 64 * 48 * 4, "it is compressed");
        let file = write(&solid(64, 48), ImageFormat::Tiff, 0.9, 2.0).unwrap();
        assert_eq!(difference(&file, &solid(64, 48)), 0.0);
    }

    /// Not every Windows has encoders for these. Where there are some, what they write has to be right.
    #[test]
    fn others_work_or_say_that_they_do_not() {
        windows::core::init_mta().unwrap();
        for format in [ImageFormat::Heic, ImageFormat::Avif] {
            for picture in [solid(256, 256), picture(256, 256), solid(301, 203)] {
                match write(&picture, format, 0.9, 2.0) {
                    Ok(file) => {
                        assert_eq!(&file[4..8], b"ftyp");
                        let mut expected = picture.clone();
                        expected.lay_on_white();
                        let difference = difference(&file, &expected);
                        println!("{} is off by {difference:.2} for {picture:?}", format.text());
                        assert!(difference < 8.0);
                    }
                    Err(error) => println!("{} does not work with {picture:?}: {error}", format.text()),
                }
            }
        }
        assert!(write(&solid(9, 9), ImageFormat::Png, 0.9, 1.0).is_err(), "nobody asks for this here");
    }

    #[test]
    fn a_file_is_only_what_it_says_it_is() {
        let file = b"\0\0\0\x1Cftypmif1\0\0\0\0mif1avifmiaf\0\0\0\x08mdat";
        assert!(has_brand(file, b"avif") && has_brand(file, b"mif1") && !has_brand(file, b"heic"));
        assert!(!has_brand(b"\0\0\0\x10ftypheic\0\0\0\0avif", b"avif"), "behind the list");
        for strange in [&b""[..], b"\0\0\0\x03ft", b"\xFF\xFF\xFF\xFFftypavif", b"\0\0\0\x10moovavif\0\0\0\0"] {
            assert!(!has_brand(strange, b"avif"), "{strange:?}");
        }
    }
}
