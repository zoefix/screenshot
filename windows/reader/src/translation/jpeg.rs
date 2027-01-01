//! Writes pictures for models with the encoder of Windows. A photo takes a tenth of the room that it has as a PNG.

use std::ptr::null;

use windows::Win32::Foundation::{E_UNEXPECTED, HGLOBAL};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR, GUID_WICPixelFormat32bppBGR,
    IWICImagingFactory, WICBitmapEncoderNoCache, WICConvertBitmapSource,
};
use windows::Win32::System::Com::StructuredStorage::{CreateStreamOnHGlobal, PROPBAG2};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IStream, STREAM_SEEK_END, STREAM_SEEK_SET};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{Error, PWSTR, Result, w};

/// From 0 to 1. Small letters can still be read.
const QUALITY: f32 = 0.8;

/// A file without anything about where it comes from. The pixels are BGRA without gaps between the rows, and nobody
/// looks at the last of the four bytes.
pub fn jpeg(pixels: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let length = u64::from(width) * u64::from(height) * 4;
    if length == 0 || length != pixels.len() as u64 {
        return None;
    }
    encode(pixels, width, height).ok()
}

fn encode(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>> {
    // SAFETY: Everything that a call points to lives until it returns, and there are as many pixels as the size says.
    unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatJpeg, null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let (mut frame, mut options) = (None, None);
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let (frame, options) = frame.zip(options).ok_or_else(|| Error::from(E_UNEXPECTED))?;
        let quality = PROPBAG2 { pstrName: PWSTR(w!("ImageQuality").0.cast_mut()), ..Default::default() };
        options.Write(1, &quality, &VARIANT::from(QUALITY))?;
        frame.Initialize(&options)?;
        frame.SetSize(width, height)?;
        // The encoder answers with the format that it takes instead.
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut format)?;
        let source = factory.CreateBitmapFromMemory(width, height, &GUID_WICPixelFormat32bppBGR, width * 4, pixels)?;
        frame.WriteSource(&WICConvertBitmapSource(&format, &source)?, null())?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_becomes_small() {
        windows::core::init_mta().unwrap();
        let (width, height) = (320_u32, 200_u32);
        let color = |index: u32| {
            let (x, y) = (index % width, index / width);
            [x * 255 / width, y * 255 / height, (x + y) / 4, 255].map(|level| level as u8)
        };
        let pixels: Vec<u8> = (0..width * height).flat_map(color).collect();
        let file = jpeg(&pixels, width, height).unwrap();
        assert!(file.starts_with(b"\xFF\xD8\xFF") && file.ends_with(b"\xFF\xD9"));
        assert!(file.len() < pixels.len() / 10);
        assert!(!file.windows(4).any(|part| part == b"Exif"));
        assert_eq!(jpeg(&pixels[4..], width, height), None, "there are fewer pixels than the size says");
        assert_eq!(jpeg(&[], 0, 0), None);
    }
}
