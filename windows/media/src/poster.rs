//! The small picture that stands for a movie.

use windows::Win32::Graphics::Direct3D11::{D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::failure::{At, Outcome};
use crate::fitting::Area;
use crate::graphics::{Colors, Graphics, Processor, about, copy_part};
use crate::planes::{Pixels, scaled, small};

/// A picture in small, on its way from the graphics card. Whoever does not need it at once does not have to wait for
/// it.
#[derive(Debug)]
pub struct Poster {
    graphics: Graphics,
    /// What the processor can read, and how large it is. It may still have to become smaller.
    copy: ID3D11Texture2D,
    ready: (u32, u32),
    size: (u32, u32),
}

impl Poster {
    /// Of a part of a picture of the screen. No side gets longer than `longest`, in pixels.
    pub fn new(graphics: &Graphics, picture: &ID3D11Texture2D, part: Area, longest: u32) -> Outcome<Self> {
        let description = about(picture);
        let part = part.within((description.Width, description.Height)).at("make a small picture")?;
        let size = small(part.size(), longest);
        if !graphics.is_software()
            && let Ok(copy) = shrunk(graphics, picture, part, size)
        {
            return Ok(Self { graphics: graphics.clone(), copy, ready: size, size });
        }
        // The processor does it later.
        let copy = graphics.readable_texture(part.size(), description.Format)?;
        copy_part(&graphics.context, picture, part, &copy);
        Ok(Self { graphics: graphics.clone(), copy, ready: part.size(), size })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// BGRA without gaps.
    pub fn pixels(&self) -> Outcome<Vec<u8>> {
        self.graphics.read(&self.copy, self.ready.1, |bytes, stride| {
            scaled(&Pixels { bytes, stride, size: self.ready }, self.size)
        })
    }
}

fn shrunk(graphics: &Graphics, picture: &ID3D11Texture2D, part: Area, size: (u32, u32)) -> Outcome<ID3D11Texture2D> {
    let format = DXGI_FORMAT_B8G8R8A8_UNORM;
    let canvas = graphics.texture(size, format, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE)?;
    let copy = graphics.readable_texture(size, format)?;
    let mut processor = Processor::new(graphics, part.size(), size, 30, (Colors::Screen, Colors::Screen))?;
    processor.convert((picture, part), (&canvas, Area::whole(size)))?;
    // SAFETY: Both textures have the same size and format.
    unsafe { graphics.context.CopyResource(&copy, &canvas) };
    Ok(copy)
}
