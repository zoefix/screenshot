//! A device that draws on the processor, and the way of a picture through it.

use std::fmt;

use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct2D::Common::{D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_MAP_OPTIONS_READ, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::{Error, Interface, Result};

use crate::picture::Picture;

/// Draws on the processor, so an image looks the same whatever graphics card there is.
pub struct Easel {
    pub(crate) factory: ID2D1Factory1,
    pub(crate) writing: IDWriteFactory,
    device: ID2D1Device,
}

impl fmt::Debug for Easel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Easel").finish_non_exhaustive()
    }
}

fn size(picture: &Picture) -> D2D_SIZE_U {
    D2D_SIZE_U { width: picture.width as u32, height: picture.height as u32 }
}

/// A bitmap whose points are pixels.
pub(crate) fn bitmap(
    context: &ID2D1DeviceContext,
    size: D2D_SIZE_U,
    pixels: Option<&Picture>,
    options: D2D1_BITMAP_OPTIONS,
) -> Result<ID2D1Bitmap1> {
    let properties = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        ..Default::default()
    };
    let data = pixels.map(|picture| picture.pixels.as_ptr().cast());
    let row = pixels.map_or(0, |picture| picture.width as u32 * 4);
    // SAFETY: The picture has as many pixels as the size says.
    unsafe { context.CreateBitmap(size, data, row, &properties) }
}

pub(crate) fn image(context: &ID2D1DeviceContext, picture: &Picture) -> Result<ID2D1Bitmap1> {
    bitmap(context, size(picture), Some(picture), D2D1_BITMAP_OPTIONS_NONE)
}

impl Easel {
    pub fn new() -> Result<Self> {
        let mut device: Option<ID3D11Device> = None;
        // SAFETY: All pointers are valid during the calls.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device = device.ok_or_else(|| Error::from(E_FAIL))?.cast::<IDXGIDevice>()?;
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let device = factory.CreateDevice(&device)?;
            Ok(Self { factory, writing: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, device })
        }
    }

    /// Lets `draw` draw over a picture.
    pub(crate) fn paint(
        &self,
        picture: &mut Picture,
        draw: impl FnOnce(&ID2D1DeviceContext) -> Result<()>,
    ) -> Result<()> {
        // SAFETY: The bitmap is read only while it is mapped, and no further than it reaches.
        unsafe {
            let context = self.device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let target = bitmap(&context, size(picture), Some(picture), D2D1_BITMAP_OPTIONS_TARGET)?;
            context.SetTarget(&target);
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            context.BeginDraw();
            let result = draw(&context);
            context.EndDraw(None, None)?;
            result?;
            let options = D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
            let copy = bitmap(&context, size(picture), None, options)?;
            copy.CopyFromBitmap(None, &target, None)?;
            let mapped = copy.Map(D2D1_MAP_OPTIONS_READ)?;
            let row = picture.width * 4;
            for (index, line) in picture.pixels.chunks_exact_mut(row).enumerate() {
                line.copy_from_slice(std::slice::from_raw_parts(mapped.bits.add(index * mapped.pitch as usize), row));
            }
            copy.Unmap()
        }
    }
}
