//! What Windows can do for an image.

use screenshot_confinement::confine;
use screenshot_output::encoder::{Extent, Fit, Line, Picture, Problem, System};
use screenshot_settings::ImageFormat;
use windows::Win32::Graphics::Imaging::{CLSID_WICImagingFactory, IWICImagingFactory, IWICPixelFormatInfo2};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::core::{Error, GUID, Interface, Result};

use crate::{letters, reading, writing};

#[derive(Debug)]
pub struct Windows;

/// Comes before everything else. From here on libraries are loaded from the folder of the system only, and if that
/// cannot be made sure, nothing is done at all.
pub fn prepared() -> Option<Windows> {
    // SAFETY: Only sets where to look.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()?;
    windows::core::init_mta().ok()?;
    Some(Windows)
}

/// Makes everything that has to do with images.
pub fn imaging() -> Result<IWICImagingFactory> {
    // SAFETY: Every thread can use COM once the program is prepared.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

/// Whether pixels in this format can let something shine through.
pub fn has_transparency(factory: &IWICImagingFactory, format: &GUID) -> Result<bool> {
    // SAFETY: The format is valid during the call.
    let about: IWICPixelFormatInfo2 = unsafe { factory.CreateComponentInfo(format) }?.cast()?;
    // SAFETY: Only asks.
    unsafe { about.SupportsTransparency() }.map(|answer| answer.as_bool())
}

fn no_image(error: Error) -> Problem {
    Problem::Image(error.to_string())
}

impl System for Windows {
    fn confine(&self) -> std::result::Result<(), Problem> {
        confine().map_err(|error| Problem::Image(error.to_string()))
    }

    fn read(&self, file: &[u8], fit: Fit) -> std::result::Result<Picture, Problem> {
        reading::read(file, fit).map_err(no_image)
    }

    fn open(&self, file: &[u8]) -> std::result::Result<(Picture, (f64, f64)), Problem> {
        reading::open(file).map_err(no_image)
    }

    fn write(
        &self,
        picture: &Picture,
        format: ImageFormat,
        quality: f64,
        scale: f64,
    ) -> std::result::Result<Vec<u8>, Problem> {
        writing::write(picture, format, quality, scale).map_err(|error| Problem::Format(error.to_string()))
    }

    fn measure(&self, line: &Line<'_>) -> std::result::Result<Option<Extent>, Problem> {
        letters::measure(line).map_err(no_image)
    }

    fn draw(
        &self,
        line: &Line<'_>,
        scale: f64,
        size: (u32, u32),
        start: (f64, f64),
        is_white: bool,
    ) -> std::result::Result<Picture, Problem> {
        letters::draw(line, scale, size, start, is_white).map_err(no_image)
    }
}
