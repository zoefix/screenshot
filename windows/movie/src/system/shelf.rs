//! Textures that are used again and again. Each of them may have dozens of megabytes, so there are never more than it
//! takes.

use std::cell::RefCell;
use std::rc::Rc;

use screenshot_media::Graphics;
use windows::Win32::Graphics::Direct3D11::{D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

use crate::trouble::Trouble;

/// For pictures: everything can read it and draw on it.
pub fn texture(graphics: &Graphics, size: (u32, u32)) -> Result<ID3D11Texture2D, Trouble> {
    Ok(graphics.texture(size, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE)?)
}

type Free = Rc<RefCell<Vec<ID3D11Texture2D>>>;

/// All of its textures have the same size.
#[derive(Debug, Default)]
pub struct Shelf {
    free: Free,
}

/// A picture of a movie. Its texture goes back when nobody needs it any more.
#[derive(Debug)]
pub struct Picture {
    pub texture: ID3D11Texture2D,
    free: Free,
}

impl Shelf {
    pub fn take(&self, graphics: &Graphics, size: (u32, u32)) -> Result<Picture, Trouble> {
        let used = self.free.borrow_mut().pop();
        let texture = used.map_or_else(|| texture(graphics, size), Ok)?;
        Ok(Picture { texture, free: Rc::clone(&self.free) })
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        self.free.borrow_mut().push(self.texture.clone());
    }
}
