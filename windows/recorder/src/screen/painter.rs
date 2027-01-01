//! Draws pictures of a display with the graphics card.

use screenshot_media::{At, Failure, Graphics, Outcome};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_SHADER_RESOURCE, D3D11_BUFFER_DESC, D3D11_USAGE_DEFAULT, D3D11_VIEWPORT,
    ID3D11Buffer, ID3D11PixelShader, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{PCSTR, s};

use super::canvas::Canvas;
use super::pointer::{Kind, Shape};

const SOURCE: &str = include_str!("painter.hlsl");
/// More textures do not come from one source at the same time.
const MOST_VIEWS: usize = 8;

/// How the picture of a display becomes one that stands upright, and how bright white is in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Where a place of the result lies in the source: for x and for y two factors and what to add.
    pub turn: [[f32; 3]; 2],
    /// Nothing if the colors are those of a usual display.
    pub white: Option<f32>,
}

impl Pose {
    pub fn upright(white: Option<f32>) -> Self {
        Self { turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], white }
    }
}

/// The pointer on the graphics card.
#[derive(Debug)]
pub struct Mark {
    kind: Kind,
    size: (u32, u32),
    view: ID3D11ShaderResourceView,
}

/// As in the program of the graphics card.
#[repr(C)]
struct Numbers {
    across: [f32; 4],
    down: [f32; 4],
    corner: [f32; 2],
    white: f32,
    is_mask: f32,
}

#[derive(Debug)]
pub struct Painter {
    graphics: Graphics,
    cover: ID3D11VertexShader,
    draw: ID3D11PixelShader,
    mark: ID3D11PixelShader,
    numbers: ID3D11Buffer,
    views: Vec<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
}

impl Painter {
    pub fn new(graphics: &Graphics) -> Outcome<Self> {
        let step = "create a shader";
        let description = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<Numbers>() as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        let (mut cover, mut draw, mut mark, mut numbers) = (None, None, None, None);
        // SAFETY: The code comes from the compiler, and the results are owned.
        unsafe {
            let device = &graphics.device;
            device.CreateVertexShader(&compile(s!("cover"), s!("vs_5_0"))?, None, Some(&mut cover)).at(step)?;
            device.CreatePixelShader(&compile(s!("draw"), s!("ps_5_0"))?, None, Some(&mut draw)).at(step)?;
            device.CreatePixelShader(&compile(s!("mark"), s!("ps_5_0"))?, None, Some(&mut mark)).at(step)?;
            device.CreateBuffer(&description, None, Some(&mut numbers)).at(step)?;
        }
        Ok(Self {
            graphics: graphics.clone(),
            cover: cover.at(step)?,
            draw: draw.at(step)?,
            mark: mark.at(step)?,
            numbers: numbers.at(step)?,
            views: Vec::new(),
        })
    }

    /// The whole picture of a display, and on top of it the pointer, whose corner is at a place of the result. Textures
    /// that are `lent` come only once.
    pub fn paint(
        &mut self,
        (source, lent): (&ID3D11Texture2D, bool),
        pose: Pose,
        pointer: Option<(&Mark, (i32, i32))>,
        canvas: &Canvas,
    ) -> Outcome<()> {
        let source = if lent { self.look_at(source)? } else { self.view(source)? };
        let _lock = self.graphics.lock();
        let whole = D3D11_VIEWPORT {
            Width: canvas.size.0 as f32,
            Height: canvas.size.1 as f32,
            MaxDepth: 1.0,
            ..Default::default()
        };
        self.cover(&self.draw, &source, None, pose, whole, canvas);
        if let Some((mark, (left, top))) = pointer {
            let part = D3D11_VIEWPORT {
                TopLeftX: left as f32,
                TopLeftY: top as f32,
                Width: mark.size.0 as f32,
                Height: mark.size.1 as f32,
                ..whole
            };
            self.cover(&self.mark, &source, Some(mark), pose, part, canvas);
        }
        Ok(())
    }

    /// Covers a part of the canvas with what a shader draws. Somebody has locked the device.
    fn cover(
        &self,
        shader: &ID3D11PixelShader,
        source: &ID3D11ShaderResourceView,
        mark: Option<&Mark>,
        pose: Pose,
        part: D3D11_VIEWPORT,
        canvas: &Canvas,
    ) {
        let [across, down] = pose.turn.map(|[x, y, more]| [x, y, more, 0.0]);
        let is_mask = mark.is_some_and(|mark| mark.kind == Kind::Mask);
        let numbers = Numbers {
            across,
            down,
            corner: [part.TopLeftX, part.TopLeftY],
            white: pose.white.unwrap_or(0.0),
            is_mask: if is_mask { 1.0 } else { 0.0 },
        };
        let context = &self.graphics.context;
        // SAFETY: Everything belongs to the same device, and the buffer has room for exactly these numbers. Nothing
        // stays bound that somebody else wants to write to.
        unsafe {
            context.UpdateSubresource(&self.numbers, 0, None, (&raw const numbers).cast(), 0, 0);
            context.IASetInputLayout(None);
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&self.cover, None);
            context.PSSetShader(shader, None);
            context.PSSetConstantBuffers(0, Some(&[Some(self.numbers.clone())]));
            context.PSSetShaderResources(0, Some(&[Some(source.clone()), mark.map(|mark| mark.view.clone())]));
            context.RSSetViewports(Some(&[part]));
            context.OMSetRenderTargets(Some(&[Some(canvas.target.clone())]), None);
            context.Draw(3, 0);
            context.PSSetShaderResources(0, Some(&[None, None]));
            context.OMSetRenderTargets(None, None);
        }
    }

    /// Puts a shape on the graphics card.
    pub fn mark(&self, shape: &Shape) -> Outcome<Mark> {
        let texture = self.graphics.texture(shape.size, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_SHADER_RESOURCE)?;
        // SAFETY: There are as many pixels as the texture is large.
        unsafe {
            let pixels = shape.pixels.as_ptr().cast();
            self.graphics.context.UpdateSubresource(&texture, 0, None, pixels, shape.size.0 * 4, 0);
        }
        Ok(Mark { kind: shape.kind, size: shape.size, view: self.look_at(&texture)? })
    }

    /// The same textures come again and again.
    fn view(&mut self, texture: &ID3D11Texture2D) -> Outcome<ID3D11ShaderResourceView> {
        if let Some((_, view)) = self.views.iter().find(|(known, _)| known == texture) {
            return Ok(view.clone());
        }
        let view = self.look_at(texture)?;
        if self.views.len() >= MOST_VIEWS {
            self.views.remove(0);
        }
        self.views.push((texture.clone(), view.clone()));
        Ok(view)
    }

    fn look_at(&self, texture: &ID3D11Texture2D) -> Outcome<ID3D11ShaderResourceView> {
        let mut view = None;
        // SAFETY: The texture belongs to the same device, and the result is owned.
        unsafe { self.graphics.device.CreateShaderResourceView(texture, None, Some(&mut view)) }
            .at("read a picture")?;
        view.at("read a picture")
    }
}

fn compile(entry: PCSTR, target: PCSTR) -> Outcome<Vec<u8>> {
    let step = "compile a shader";
    let (mut code, mut messages) = (None, None);
    // SAFETY: The source and both names are only read during the call, and the results are owned.
    let result = unsafe {
        D3DCompile(
            SOURCE.as_ptr().cast(),
            SOURCE.len(),
            PCSTR::null(),
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut messages),
        )
    };
    if let Err(error) = result {
        let messages = messages.map(|messages| String::from_utf8_lossy(&bytes(&messages)).into_owned());
        return Err(Failure::new(step, messages.unwrap_or_else(|| error.to_string())));
    }
    code.map(|code| bytes(&code)).at(step)
}

fn bytes(blob: &ID3DBlob) -> Vec<u8> {
    // SAFETY: The blob has as many bytes as it says, for as long as it exists.
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()) }.to_vec()
}

#[cfg(test)]
mod tests {
    use screenshot_media::System;

    use super::*;

    #[test]
    fn the_shaders_can_be_used() -> Outcome<()> {
        let _system = System::start()?;
        Painter::new(&Graphics::new(None)?).map(|_| ())
    }
}
