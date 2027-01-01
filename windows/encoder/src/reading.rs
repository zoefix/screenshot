//! Opens pictures that may come from anywhere. Whatever a file does to the decoders of the system, it does to this
//! process only.

use std::ptr::null;

use screenshot_output::encoder::{Fit, Picture};
use windows::Win32::Foundation::{E_OUTOFMEMORY, WINCODEC_ERR_IMAGESIZEOUTOFRANGE};
use windows::Win32::Graphics::Imaging::{
    GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppPBGRA, IWICBitmapFrameDecode, IWICBitmapSource,
    IWICColorContext, IWICImagingFactory, WICBitmapInterpolationModeFant, WICColorContextProfile,
    WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::{Error, Result, w};

use crate::system::{has_transparency, imaging};

/// The number that EXIF has for sRGB.
const SRGB: u32 = 1;

/// Pictures have one or two: a profile, and a number that stands for one.
const MOST_COLOR_CONTEXTS: usize = 4;

/// Profiles have a few kilobytes, the largest of them a few megabytes.
const LONGEST_PROFILE: u32 = 1 << 24;

/// The first picture in a file: upright, in sRGB, and on white where one could see through it.
pub fn read(file: &[u8], fit: Fit) -> Result<Picture> {
    let (mut picture, _) = decoded(file, fit)?;
    picture.lay_on_white();
    Ok(picture)
}

/// The same in its own size and as transparent as it is, and how many pixels make an inch, across and down.
pub fn open(file: &[u8]) -> Result<(Picture, (f64, f64))> {
    decoded(file, Fit::Within(u32::MAX))
}

fn decoded(file: &[u8], fit: Fit) -> Result<(Picture, (f64, f64))> {
    // SAFETY: The file stays where it is until everything that reads it is gone.
    unsafe {
        let factory = imaging()?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(file)?;
        let decoder = factory.CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = decoder.GetFrame(0)?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height)?;
        // This is known before anything is decoded.
        if !Picture::is_possible(width, height) {
            return Err(WINCODEC_ERR_IMAGESIZEOUTOFRANGE.into());
        }

        let (whole, orientation) = ((width, height), orientation(&frame));
        let turned = |(width, height)| if (5..=8).contains(&orientation) { (height, width) } else { (width, height) };
        let size = turned(fit.size(turned(whole)));
        let copy = |source: &IWICBitmapSource| pixels(&factory, source, whole, size);
        let translated =
            |source: &IWICBitmapSource| in_srgb(&factory, &frame, source).and_then(|source| copy(&source).ok());
        let has_holes = has_transparency(&factory, &frame.GetPixelFormat()?).unwrap_or(true);
        let direct = if has_holes { None } else { translated(&frame) };
        let mut picture = match direct {
            Some(picture) => picture,
            None => copy(&frame)?,
        };
        // Nobody says what happens to transparent pixels on the way to other colors. But most pictures that could have
        // some have none, such as those of a whole screen.
        if has_holes
            && picture.is_opaque()
            && let Ok(solid) = WICConvertBitmapSource(&GUID_WICPixelFormat24bppBGR, &frame)
            && let Some(translated) = translated(&solid)
        {
            picture = translated;
        }
        let (mut across, mut down) = (0.0, 0.0);
        let _ = frame.GetResolution(&mut across, &mut down);
        Ok((picture.upright(orientation), (across, down)))
    }
}

/// How the camera was held, in the numbers of EXIF.
fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
    // SAFETY: The place for the answer is valid during the call.
    let read = || unsafe {
        let mut value = PROPVARIANT::default();
        frame.GetMetadataQueryReader()?.GetMetadataByName(w!("System.Photo.Orientation"), &mut value)?;
        u16::try_from(&value)
    };
    read().unwrap_or(1)
}

/// The pixels of a picture in sRGB, if it says that it has other colors. When this does not work, they are a little
/// off, which is better than no picture.
fn in_srgb(
    factory: &IWICImagingFactory,
    frame: &IWICBitmapFrameDecode,
    source: &IWICBitmapSource,
) -> Option<IWICBitmapSource> {
    // SAFETY: The system is told how many places there are.
    unsafe {
        let mut contexts: Vec<Option<IWICColorContext>> =
            (0..MOST_COLOR_CONTEXTS).map(|_| factory.CreateColorContext().ok()).collect();
        frame.GetColorContexts(&mut contexts, &mut 0).ok()?;
        let own = contexts.into_iter().flatten().find(has_other_colors)?;
        let srgb = factory.CreateColorContext().ok()?;
        srgb.InitializeFromExifColorSpace(SRGB).ok()?;
        let transform = factory.CreateColorTransformer().ok()?;
        transform.Initialize(source, &own, &srgb, &GUID_WICPixelFormat24bppBGR).ok()?;
        Some(transform.into())
    }
}

/// Most pictures have a profile that says nothing but sRGB, and to translate that takes time.
fn has_other_colors(context: &IWICColorContext) -> bool {
    // SAFETY: The second call gets as much room as the first one has asked for.
    unsafe {
        if !context.GetType().is_ok_and(|kind| kind == WICColorContextProfile) {
            return false;
        }
        let mut length = 0;
        // Only tells the length, whether it calls that an error or not.
        let _ = context.GetProfileBytes(&mut [], &mut length);
        let mut profile = vec![0; length.min(LONGEST_PROFILE) as usize];
        context.GetProfileBytes(&mut profile, &mut length).is_ok() && !profile.windows(4).any(|part| part == b"sRGB")
    }
}

/// As many pixels of a picture as somebody needs.
fn pixels(
    factory: &IWICImagingFactory,
    source: &IWICBitmapSource,
    whole: (u32, u32),
    size: (u32, u32),
) -> Result<Picture> {
    let mut picture = Picture::empty(size.0, size.1).ok_or_else(|| Error::from(E_OUTOFMEMORY))?;
    // SAFETY: There is room for all rows.
    unsafe {
        let mut source = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, source)?;
        if size != whole {
            let scaler = factory.CreateBitmapScaler()?;
            // The average of everything that a pixel stands for.
            scaler.Initialize(&source, size.0, size.1, WICBitmapInterpolationModeFant)?;
            source = scaler.into();
        }
        source.CopyPixels(null(), size.0 * 4, picture.pixels_mut())?;
    }
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use screenshot_settings::ImageFormat;

    use super::*;
    use crate::writing::write;

    /// Anything that is large enough.
    const WHOLE: Fit = Fit::Within(5120);

    fn png(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(pixels).unwrap();
        file
    }

    /// 40 by 20 pixels, red on the left and blue on the right.
    fn two_colors() -> Picture {
        let color = |index: u32| if index % 40 < 20 { [0, 0, 255, 255] } else { [255, 0, 0, 255] };
        Picture::new(40, 20, (0..40 * 20).flat_map(color).collect()).unwrap()
    }

    fn at(picture: &Picture, x: u32, y: u32) -> [u8; 3] {
        let start = ((y * picture.width() + x) * 4) as usize;
        picture.pixels()[start..start + 3].try_into().unwrap()
    }

    fn is_near(color: [u8; 3], expected: [u8; 3]) -> bool {
        color.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 24)
    }

    /// The same file from a camera that was held in another way: EXIF with a single entry behind the first two bytes.
    fn held(jpeg: &[u8], orientation: u8) -> Vec<u8> {
        let mut exif = b"\xFF\xE1\0\x22Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
        exif.extend([orientation, 0, 0, 0, 0, 0, 0]);
        [&jpeg[..2], &exif, &jpeg[2..]].concat()
    }

    #[test]
    fn what_can_be_seen_through_lies_on_white() {
        windows::core::init_mta().unwrap();
        let file = png(3, 1, &[255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 255, 128]);
        let picture = read(&file, WHOLE).unwrap();
        assert_eq!((picture.width(), picture.height(), at(&picture, 0, 0)), (3, 1, [0, 0, 255]));
        assert_eq!(at(&picture, 1, 0), [255; 3]);
        assert!(is_near(at(&picture, 2, 0), [255, 127, 127]) && picture.is_opaque());
    }

    #[test]
    fn a_picture_gets_smaller_but_never_larger() {
        windows::core::init_mta().unwrap();
        let file = png(300, 200, &[90, 100, 110, 255].repeat(300 * 200));
        for (fit, size) in [(Fit::Cover(150, 10), (150, 100)), (Fit::Within(30), (30, 20)), (WHOLE, (300, 200))] {
            let picture = read(&file, fit).unwrap();
            assert_eq!((picture.width(), picture.height()), size);
            assert!(is_near(at(&picture, 7, 7), [110, 100, 90]) && picture.is_opaque());
        }
    }

    #[test]
    fn a_photo_is_upright() {
        windows::core::init_mta().unwrap();
        let jpeg = write(&two_colors(), ImageFormat::Jpeg, 1.0, 1.0).unwrap();
        let (red, blue) = ([0, 0, 255], [255, 0, 0]);
        let straight = read(&held(&jpeg, 1), WHOLE).unwrap();
        assert_eq!((straight.width(), straight.height()), (40, 20));
        assert!(is_near(at(&straight, 5, 10), red) && is_near(at(&straight, 35, 10), blue));
        // Turned to the right: what was on the left is above now.
        let turned = read(&held(&jpeg, 6), WHOLE).unwrap();
        assert_eq!((turned.width(), turned.height()), (20, 40));
        assert!(is_near(at(&turned, 10, 5), red) && is_near(at(&turned, 10, 35), blue));
        let other = read(&held(&jpeg, 8), Fit::Within(20)).unwrap();
        assert_eq!((other.width(), other.height()), (10, 20));
        assert!(is_near(at(&other, 5, 2), blue) && is_near(at(&other, 5, 17), red));
    }

    #[test]
    fn what_is_no_picture_is_refused() {
        windows::core::init_mta().unwrap();
        let mut huge = png(2, 2, &[0; 16]);
        // It says that it is 262144 pixels wide.
        huge[16..20].copy_from_slice(&262_144_u32.to_be_bytes());
        for file in [&b""[..], b"hello", b"\x89PNG\r\n\x1A\n", &huge] {
            assert!(read(file, WHOLE).is_err(), "{} bytes", file.len());
        }
    }
}
