//! A device that draws on the processor, and the way of a picture through it.

use std::fmt;

use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_MAP_OPTIONS_READ, D2D1_PRIMITIVE_BLEND_ADD,
    D2D1_PRIMITIVE_BLEND_SOURCE_OVER, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory1, ID2D1PathGeometry,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
    D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::core::{Error, Interface, Result};

use crate::picture::Picture;

/// Draws on the processor, so an image looks the same whatever graphics card there is.
pub struct Easel {
    pub(crate) factory: ID2D1Factory1,
    pub(crate) writing: IDWriteFactory,
    device: ID2D1Device,
    context: ID2D1DeviceContext,
}

impl fmt::Debug for Easel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Easel").finish_non_exhaustive()
    }
}

fn size(picture: &Picture) -> D2D_SIZE_U {
    D2D_SIZE_U { width: picture.width as u32, height: picture.height as u32 }
}

fn properties(options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        ..Default::default()
    }
}

/// A bitmap whose points are pixels.
pub(crate) fn bitmap(
    context: &ID2D1DeviceContext,
    size: D2D_SIZE_U,
    pixels: Option<&Picture>,
    options: D2D1_BITMAP_OPTIONS,
) -> Result<ID2D1Bitmap1> {
    let properties = properties(options);
    let data = pixels.map(|picture| picture.pixels.as_ptr().cast());
    let row = pixels.map_or(0, |picture| picture.width as u32 * 4);
    // SAFETY: The picture has as many pixels as the size says.
    unsafe { context.CreateBitmap(size, data, row, &properties) }
}

pub(crate) fn image(context: &ID2D1DeviceContext, picture: &Picture) -> Result<ID2D1Bitmap1> {
    bitmap(context, size(picture), Some(picture), D2D1_BITMAP_OPTIONS_NONE)
}

/// Pixels of the device that can be drawn on, and that others can copy.
#[derive(Debug)]
pub struct Sheet {
    pub texture: ID3D11Texture2D,
    bitmap: ID2D1Bitmap1,
    pub size: (u32, u32),
}

impl Easel {
    /// Draws with a device that is there already.
    pub fn on(device: &ID3D11Device) -> Result<Self> {
        // SAFETY: The factory and everything that it makes stay on this thread.
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let device = factory.CreateDevice(&device.cast::<IDXGIDevice>()?)?;
            let context = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            Ok(Self { factory, writing: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, device, context })
        }
    }

    /// `device` is the one of this easel.
    pub fn sheet(&self, device: &ID3D11Device, (width, height): (u32, u32)) -> Result<Sheet> {
        let description = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        // SAFETY: The description is complete, and both objects belong to the same device.
        unsafe {
            let mut texture = None;
            device.CreateTexture2D(&description, None, Some(&mut texture))?;
            let texture = texture.ok_or_else(|| Error::from(E_FAIL))?;
            let properties = properties(D2D1_BITMAP_OPTIONS_TARGET);
            let surface: IDXGISurface = texture.cast()?;
            let bitmap = self.context.CreateBitmapFromDxgiSurface(&surface, Some(&properties))?;
            Ok(Sheet { texture, bitmap, size: (width, height) })
        }
    }

    /// Lets `draw` draw over what is in the top left corner of a sheet. Nothing there is transparent afterwards: pictures of
    /// a screen do not always say so themselves. There is no clip, because a highlight has to copy what is below it, which
    /// the system refuses then.
    pub fn paint_on(
        &self,
        sheet: &Sheet,
        (width, height): (u32, u32),
        draw: impl FnOnce(&ID2D1DeviceContext) -> Result<()>,
    ) -> Result<()> {
        let part = D2D_RECT_F { left: 0.0, top: 0.0, right: width as f32, bottom: height as f32 };
        // SAFETY: The context lets go of the sheet whatever happens in between.
        unsafe {
            let context = &self.context;
            context.SetTarget(&sheet.bitmap);
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            context.BeginDraw();
            let black = context.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }, None);
            let result = black.and_then(|black| {
                // Adds to what is there, so only the opacity changes.
                context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_ADD);
                context.FillRectangle(&part, &black);
                context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
                draw(context)
            });
            let ended = context.EndDraw(None, None);
            context.SetTarget(None);
            result.and(ended)
        }
    }

    pub fn context(&self) -> &ID2D1DeviceContext {
        &self.context
    }

    /// Lets others draw on a texture that is there already, such as what a window shows next.
    pub fn sheet_of(&self, texture: ID3D11Texture2D) -> Result<Sheet> {
        let mut description = D3D11_TEXTURE2D_DESC::default();
        let properties = properties(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW);
        // SAFETY: Only fills in the description, and the texture belongs to the device of this easel.
        let bitmap = unsafe {
            texture.GetDesc(&mut description);
            let surface: IDXGISurface = texture.cast()?;
            self.context.CreateBitmapFromDxgiSurface(&surface, Some(&properties))?
        };
        Ok(Sheet { texture, bitmap, size: (description.Width, description.Height) })
    }

    /// Like `paint_on`, but everything on the sheet stays as transparent as it is.
    pub fn draw_on(&self, sheet: &Sheet, draw: impl FnOnce(&ID2D1DeviceContext) -> Result<()>) -> Result<()> {
        // SAFETY: The context lets go of the sheet whatever happens in between.
        unsafe {
            let context = &self.context;
            context.SetTarget(&sheet.bitmap);
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            context.BeginDraw();
            let result = draw(context);
            let ended = context.EndDraw(None, None);
            context.SetTarget(None);
            result.and(ended)
        }
    }

    /// Fills a shape with what is on a sheet, at the same place.
    pub fn fill_with(&self, context: &ID2D1DeviceContext, sheet: &Sheet, shape: &ID2D1PathGeometry) -> Result<()> {
        // SAFETY: Everything belongs to this context.
        unsafe {
            let brush = context.CreateBitmapBrush(&sheet.bitmap, None, None)?;
            context.FillGeometry(shape, &brush, None);
        }
        Ok(())
    }

    /// All pixels of a texture: BGRA, without gaps between the rows.
    pub fn read(
        &self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        texture: &ID3D11Texture2D,
    ) -> Result<Vec<u8>> {
        let mut description = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: The memory is read only while it is mapped, and no further than it reaches.
        unsafe {
            texture.GetDesc(&mut description);
            description.Usage = D3D11_USAGE_STAGING;
            description.BindFlags = 0;
            description.MiscFlags = 0;
            description.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut copy = None;
            device.CreateTexture2D(&description, None, Some(&mut copy))?;
            let copy = copy.ok_or_else(|| Error::from(E_FAIL))?;
            context.CopyResource(&copy, texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let row = description.Width as usize * 4;
            let mut pixels = Vec::with_capacity(row * description.Height as usize);
            for line in 0..description.Height as usize {
                let start = mapped.pData.cast::<u8>().add(line * mapped.RowPitch as usize);
                pixels.extend_from_slice(std::slice::from_raw_parts(start, row));
            }
            context.Unmap(&copy, 0);
            Ok(pixels)
        }
    }

    pub fn new() -> Result<Self> {
        let mut device: Option<ID3D11Device> = None;
        // SAFETY: The place for the device is valid during the call.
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
        }
        Self::on(&device.ok_or_else(|| Error::from(E_FAIL))?)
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
