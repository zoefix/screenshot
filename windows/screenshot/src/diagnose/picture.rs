//! Reads image files back, with what the system has for that.

use std::path::Path;

use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{HSTRING, Result};

use crate::geometry::Size;

#[derive(Debug)]
pub struct Picture {
    pub size: Size,
    pixels: Vec<u8>,
}

impl Picture {
    pub fn read(file: &Path) -> Result<Self> {
        windows::core::init_mta()?;
        // SAFETY: The place for the pixels has the size that is given.
        unsafe {
            let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let file = HSTRING::from(file);
            let decoder =
                factory.CreateDecoderFromFilename(&file, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
            let frame = decoder.GetFrame(0)?;
            let converter = factory.CreateFormatConverter()?;
            let format = &GUID_WICPixelFormat32bppBGRA;
            converter.Initialize(&frame, format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let (mut width, mut height) = (0, 0);
            converter.GetSize(&mut width, &mut height)?;
            let mut pixels = vec![0; width as usize * height as usize * 4];
            converter.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
            Ok(Self { size: Size { width: width as i32, height: height as i32 }, pixels })
        }
    }

    /// Red, green, blue and opacity.
    pub fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let start = (y * self.size.width + x) as usize * 4;
        let [blue, green, red, alpha] = self.pixels[start..start + 4] else { return [0; 4] };
        [red, green, blue, alpha]
    }
}
