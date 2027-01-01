//! Brings every picture into the form of the result, on the graphics card: cut out, in its size, and with whatever lies
//! around it.

use std::slice;

use screenshot_media::{At, Graphics};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, D2D1CreateFactory,
    ID2D1Bitmap1, ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};
use windows::core::Interface;

use super::shelf::texture;
use crate::shape::Area;
use crate::surround::Surround;
use crate::trouble::Trouble;

const STEP: &str = "draw a picture of the movie";

/// Bytes of a pixel.
const WIDTH: usize = 4;

pub struct Stage {
    graphics: Graphics,
    context: ID2D1DeviceContext,
    /// What everything is drawn on, and the same for those who take it.
    canvas: ID2D1Bitmap1,
    target: ID3D11Texture2D,
    size: (u32, u32),
    place: Area,
    /// With a hole where the picture goes.
    surround: Option<ID2D1Bitmap1>,
}

impl Stage {
    /// Nothing around the pictures, which fill everything.
    pub fn plain(graphics: &Graphics, size: (u32, u32)) -> Result<Self, Trouble> {
        Self::new(graphics, size, Area::whole(size), None)
    }

    pub fn around(graphics: &Graphics, surround: &Surround) -> Result<Self, Trouble> {
        Self::new(graphics, surround.size, surround.place, Some(&surround.pixels))
    }

    fn new(graphics: &Graphics, size: (u32, u32), place: Area, surround: Option<&[u8]>) -> Result<Self, Trouble> {
        let target = texture(graphics, size)?;
        let _locked = graphics.lock();
        // SAFETY: The factory and everything that it makes stay on this thread. The pixels have the size that they say.
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).at(STEP)?;
            let device = factory.CreateDevice(&graphics.device.cast::<IDXGIDevice>().at(STEP)?).at(STEP)?;
            let context = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE).at(STEP)?;
            let options = D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW;
            let canvas = bitmap(&context, &target, options, D2D1_ALPHA_MODE_PREMULTIPLIED)?;
            let surround = match surround {
                Some(pixels) if pixels.len() == size.0 as usize * size.1 as usize * WIDTH => {
                    let room = D2D_SIZE_U { width: size.0, height: size.1 };
                    let properties = properties(D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_PREMULTIPLIED);
                    let (data, row) = (Some(pixels.as_ptr().cast()), size.0 * WIDTH as u32);
                    Some(context.CreateBitmap(room, data, row, &properties).at(STEP)?)
                }
                Some(_) => return Err(Trouble::new("what is around the picture has another size")),
                None => None,
            };
            Ok(Self { graphics: graphics.clone(), context, canvas, target, size, place, surround })
        }
    }

    /// The result stays the same object, and is different after the next picture.
    pub fn draw(&self, picture: &ID3D11Texture2D) -> Result<&ID3D11Texture2D, Trouble> {
        let Area { left, top, width, height } = self.place;
        let rect = |left: u32, top: u32, width: u32, height: u32| D2D_RECT_F {
            left: left as f32,
            top: top as f32,
            right: (left + width) as f32,
            bottom: (top + height) as f32,
        };
        // Decoders draw with the same device from threads of their own.
        let _locked = self.graphics.lock();
        let mut description = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: Everything belongs to the same device, and the context lets go of the target whatever happens.
        unsafe {
            picture.GetDesc(&mut description);
            // Whatever a decoder says about it, nobody can see through a movie.
            let picture = bitmap(&self.context, picture, D2D1_BITMAP_OPTIONS_NONE, D2D1_ALPHA_MODE_IGNORE)?;
            let is_same = (description.Width, description.Height) == (width, height);
            let quality = if is_same {
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR
            } else {
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC
            };
            self.context.SetTarget(&self.canvas);
            self.context.BeginDraw();
            self.context.Clear(None);
            self.context.DrawBitmap(&picture, Some(&rect(left, top, width, height)), 1.0, quality, None, None);
            if let Some(surround) = &self.surround {
                let all = rect(0, 0, self.size.0, self.size.1);
                let quality = D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR;
                self.context.DrawBitmap(surround, Some(&all), 1.0, quality, None, None);
            }
            let ended = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            ended.at(STEP)?;
        }
        Ok(&self.target)
    }
}

fn properties(options: D2D1_BITMAP_OPTIONS, alpha: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        ..Default::default()
    }
}

/// The same pixels for Direct2D.
fn bitmap(
    context: &ID2D1DeviceContext,
    texture: &ID3D11Texture2D,
    options: D2D1_BITMAP_OPTIONS,
    alpha: D2D1_ALPHA_MODE,
) -> Result<ID2D1Bitmap1, Trouble> {
    let surface = texture.cast::<IDXGISurface>().at(STEP)?;
    // SAFETY: The surface belongs to the device of the context.
    Ok(unsafe { context.CreateBitmapFromDxgiSurface(&surface, Some(&properties(options, alpha))) }.at(STEP)?)
}

/// Brings pictures from the graphics card into memory.
pub struct Copier {
    graphics: Graphics,
    copy: ID3D11Texture2D,
    size: (u32, u32),
}

impl Copier {
    pub fn new(graphics: &Graphics, size: (u32, u32)) -> Result<Self, Trouble> {
        let description = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut copy = None;
        // SAFETY: The description is only read during the call.
        unsafe { graphics.device.CreateTexture2D(&description, None, Some(&mut copy)) }.at(STEP)?;
        let copy = copy.ok_or_else(|| Trouble::new("there is no texture"))?;
        Ok(Self { graphics: graphics.clone(), copy, size })
    }

    /// All pixels of a texture of the right size: BGRA without gaps. Waits until everything is drawn.
    pub fn read(&self, source: &ID3D11Texture2D, pixels: &mut Vec<u8>) -> Result<(), Trouble> {
        let (row, context) = (self.size.0 as usize * WIDTH, &self.graphics.context);
        pixels.clear();
        let _locked = self.graphics.lock();
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: The memory is read only while it is mapped, and has as many rows as the texture is high. Each of them
        // is at least as long as the texture is wide.
        unsafe {
            context.CopyResource(&self.copy, source);
            context.Map(&self.copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).at(STEP)?;
            for line in 0..self.size.1 as usize {
                let start = mapped.pData.cast::<u8>().add(line * mapped.RowPitch as usize);
                pixels.extend_from_slice(slice::from_raw_parts(start, row));
            }
            context.Unmap(&self.copy, 0);
        }
        Ok(())
    }
}
