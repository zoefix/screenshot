//! The part of the graphics card that is made for video: it cuts out a part of a picture and changes its size and
//! format.

use std::mem::ManuallyDrop;
use std::slice;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_TEX2D_VPIV, D3D11_TEX2D_VPOV, D3D11_VIDEO_COLOR, D3D11_VIDEO_COLOR_0, D3D11_VIDEO_COLOR_RGBA,
    D3D11_VIDEO_COLOR_YCbCrA, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, D3D11_VIDEO_PROCESSOR_CONTENT_DESC,
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0,
    D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0, D3D11_VIDEO_PROCESSOR_STREAM,
    D3D11_VIDEO_USAGE_OPTIMAL_SPEED, D3D11_VPIV_DIMENSION_TEXTURE2D, D3D11_VPOV_DIMENSION_TEXTURE2D, ID3D11Texture2D,
    ID3D11VideoContext1, ID3D11VideoDevice, ID3D11VideoProcessor, ID3D11VideoProcessorEnumerator,
    ID3D11VideoProcessorInputView, ID3D11VideoProcessorOutputView,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, DXGI_RATIONAL,
};
use windows::core::Interface;

use super::Graphics;
use crate::failure::{At, Outcome};
use crate::fitting::Area;

/// Textures that come again and again. More than there ever are at the same time.
const MOST_VIEWS: usize = 16;

/// What comes out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colors {
    /// Those of video, for encoders.
    Video,
    /// Those of the screen, as in the pictures that come in.
    Screen,
}

/// Turns pictures of one size into those of another one.
#[derive(Debug)]
pub struct Processor {
    graphics: Graphics,
    device: ID3D11VideoDevice,
    context: ID3D11VideoContext1,
    kinds: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    /// Drivers keep something for each view, so there is only one for each texture.
    inputs: Vec<(ID3D11Texture2D, ID3D11VideoProcessorInputView)>,
    outputs: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>,
}

impl Processor {
    pub fn new(
        graphics: &Graphics,
        source: (u32, u32),
        target: (u32, u32),
        rate: u32,
        colors: Colors,
    ) -> Outcome<Self> {
        let step = "set up the video processor";
        let device: ID3D11VideoDevice = graphics.device.cast().at(step)?;
        let context: ID3D11VideoContext1 = graphics.context.cast().at(step)?;
        let rate = DXGI_RATIONAL { Numerator: rate, Denominator: 1 };
        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: rate,
            InputWidth: source.0,
            InputHeight: source.1,
            OutputFrameRate: rate,
            OutputWidth: target.0,
            OutputHeight: target.1,
            Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
        };
        let (space, black) = match colors {
            Colors::Video => (
                DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709,
                D3D11_VIDEO_COLOR_0 {
                    YCbCr: D3D11_VIDEO_COLOR_YCbCrA { Y: 16.0 / 255.0, Cb: 128.0 / 255.0, Cr: 128.0 / 255.0, A: 1.0 },
                },
            ),
            Colors::Screen => (
                DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
                D3D11_VIDEO_COLOR_0 { RGBA: D3D11_VIDEO_COLOR_RGBA { R: 0.0, G: 0.0, B: 0.0, A: 1.0 } },
            ),
        };
        let black = D3D11_VIDEO_COLOR { Anonymous: black };
        // SAFETY: Everything belongs to the same device, and there is one stream, with the number 0.
        unsafe {
            let kinds = device.CreateVideoProcessorEnumerator(&content).at(step)?;
            let processor = device.CreateVideoProcessor(&kinds, 0).at(step)?;
            // The driver must not make the picture look better on its own.
            context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
            context.VideoProcessorSetStreamFrameFormat(&processor, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            context.VideoProcessorSetStreamColorSpace1(&processor, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
            context.VideoProcessorSetOutputColorSpace1(&processor, space);
            context.VideoProcessorSetOutputBackgroundColor(&processor, colors == Colors::Video, &black);
            let (inputs, outputs) = (Vec::new(), Vec::new());
            Ok(Self { graphics: graphics.clone(), device, context, kinds, processor, inputs, outputs })
        }
    }

    /// Puts a part of `source` into a part of `target`, and black around it. Both textures belong to the device that
    /// was given at the beginning, and `target` can be drawn to.
    pub fn convert(
        &mut self,
        (source, part): (&ID3D11Texture2D, Area),
        (target, place): (&ID3D11Texture2D, Area),
    ) -> Outcome<()> {
        let (input, output) = (self.input(source)?, self.output(target)?);
        let (part, place) = (rectangle(part), rectangle(place));
        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: ManuallyDrop::new(Some(input)),
            ..Default::default()
        };
        let _lock = self.graphics.lock();
        // SAFETY: The rectangles lie within their textures. The stream does not release its picture by itself.
        unsafe {
            self.context.VideoProcessorSetStreamSourceRect(&self.processor, 0, true, Some(&part));
            self.context.VideoProcessorSetStreamDestRect(&self.processor, 0, true, Some(&place));
            let result = self.context.VideoProcessorBlt(&self.processor, &output, 0, slice::from_ref(&stream));
            ManuallyDrop::drop(&mut stream.pInputSurface);
            // The encoder looks at the picture from a thread of its own, and the source may be needed again at once.
            self.graphics.context.Flush();
            result.at("convert a picture")
        }
    }

    fn input(&mut self, texture: &ID3D11Texture2D) -> Outcome<ID3D11VideoProcessorInputView> {
        let step = "read a picture for the video processor";
        if let Some((_, view)) = self.inputs.iter().find(|(known, _)| known == texture) {
            return Ok(view.clone());
        }
        let description = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV::default() },
        };
        let mut view = None;
        // SAFETY: The description is only read during the call, and the result is owned.
        unsafe { self.device.CreateVideoProcessorInputView(texture, &self.kinds, &description, Some(&mut view)) }
            .at(step)?;
        let view: ID3D11VideoProcessorInputView = view.at(step)?;
        keep(&mut self.inputs, texture, &view);
        Ok(view)
    }

    fn output(&mut self, texture: &ID3D11Texture2D) -> Outcome<ID3D11VideoProcessorOutputView> {
        let step = "write a picture with the video processor";
        if let Some((_, view)) = self.outputs.iter().find(|(known, _)| known == texture) {
            return Ok(view.clone());
        }
        let description = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV::default() },
        };
        let mut view = None;
        // SAFETY: As above.
        unsafe { self.device.CreateVideoProcessorOutputView(texture, &self.kinds, &description, Some(&mut view)) }
            .at(step)?;
        let view: ID3D11VideoProcessorOutputView = view.at(step)?;
        keep(&mut self.outputs, texture, &view);
        Ok(view)
    }
}

/// The oldest one goes when there are too many.
fn keep<V: Clone>(views: &mut Vec<(ID3D11Texture2D, V)>, texture: &ID3D11Texture2D, view: &V) {
    if views.len() >= MOST_VIEWS {
        views.remove(0);
    }
    views.push((texture.clone(), view.clone()));
}

fn rectangle(area: Area) -> RECT {
    RECT {
        left: area.left as i32,
        top: area.top as i32,
        right: (area.left + area.width) as i32,
        bottom: (area.top + area.height) as i32,
    }
}
