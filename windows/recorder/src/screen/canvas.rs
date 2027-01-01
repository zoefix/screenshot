//! Pictures that this program draws by itself.

use std::sync::Arc;

use screenshot_media::{At, Graphics, Outcome};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, ID3D11RenderTargetView, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

/// One that is being drawn, one that waits, and one that somebody still needs.
const MOST: usize = 4;

#[derive(Debug)]
pub struct Canvas {
    pub texture: ID3D11Texture2D,
    pub target: ID3D11RenderTargetView,
    pub size: (u32, u32),
}

impl Canvas {
    fn new(graphics: &Graphics, size: (u32, u32)) -> Outcome<Self> {
        let step = "draw into a texture";
        let uses = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
        let texture = graphics.texture(size, DXGI_FORMAT_B8G8R8A8_UNORM, uses)?;
        let mut target = None;
        // SAFETY: The texture belongs to the same device, and the result is owned.
        unsafe { graphics.device.CreateRenderTargetView(&texture, None, Some(&mut target)) }.at(step)?;
        Ok(Self { target: target.at(step)?, texture, size })
    }
}

/// The few that are used in turn.
#[derive(Debug)]
pub struct Canvases {
    graphics: Graphics,
    all: Vec<Arc<Canvas>>,
}

impl Canvases {
    pub fn new(graphics: &Graphics) -> Self {
        Self { graphics: graphics.clone(), all: Vec::new() }
    }

    /// One of this size that nobody looks at any more. None if there is none at the moment.
    pub fn free(&mut self, size: (u32, u32)) -> Outcome<Option<Arc<Canvas>>> {
        self.all.retain(|canvas| canvas.size == size);
        if let Some(canvas) = self.all.iter().find(|canvas| Arc::strong_count(canvas) == 1) {
            return Ok(Some(canvas.clone()));
        }
        if self.all.len() >= MOST {
            return Ok(None);
        }
        let canvas = Arc::new(Canvas::new(&self.graphics, size)?);
        self.all.push(canvas.clone());
        Ok(Some(canvas))
    }
}
