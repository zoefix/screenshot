//! Draws the image the way it will be finished, with everything that belongs to working on it, into a panel of the window.
//!
//! This program goes away with its last window, so unlike the one that stays open it may use the graphics card.

use std::fmt;

use screenshot_image::{Backdrop, Image, Renderer};
use screenshot_marks::Measure;
use screenshot_model::{MarkArea, MarkPoint};
use screenshot_output::{OutputLook, Shot};
use screenshot_painter::{Draft, Easel, Ground, Picture, Region, Sheet, Stage, View};
use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_PROPERTIES1, D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, ID2D1Bitmap1, ID2D1DeviceContext,
    ID2D1PathGeometry, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_MATRIX_3X2_F, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2, IDXGISwapChain2,
};
use windows::core::{Error, Interface, Result};
use windows_numerics::Vector2;

use crate::layout::{Layout, Spot};
use crate::session::Session;

/// No texture is larger on any graphics card that there is a driver for. Long images take several.
const LARGEST: usize = 8192;
/// The rounded corner of macOS, which images get on all platforms: distances from the corner along both edges, for a radius
/// of 1.
const CORNER: [(f32, f32); 10] = [
    (1.528_665, 0.0),
    (1.088_49, 0.0),
    (0.868_407, 0.0),
    (0.631_494, 0.074_911),
    (0.372_824, 0.169_06),
    (0.169_06, 0.372_824),
    (0.074_911, 0.631_494),
    (0.0, 0.868_407),
    (0.0, 1.088_49),
    (0.0, 1.528_665),
];

/// Everything that is to be seen.
#[derive(Debug)]
pub struct Scene<'a> {
    pub layout: Layout,
    /// What is going to be around the finished image, and the file behind it, already opened.
    pub look: &'a OutputLook,
    pub backdrop: Option<&'a Shot>,
    /// Goes up with every other look, so that nobody has to compare them.
    pub look_version: u32,
    /// The letters of a text that is being typed, if the canvas shows them. Otherwise something else does.
    pub draft: Option<Draft>,
    pub accent: [u8; 3],
    /// The layout may change again any moment, so nothing that takes long is made for it.
    pub is_settled: bool,
}

/// The picture, for marks that need to know what is below them.
struct Page<'a>(&'a Shot);

impl Ground for Page<'_> {
    fn part(&self, region: Region) -> Option<Picture> {
        let Shot { width, height, pixels, .. } = self.0;
        Some(Picture::new(*width as usize, *height as usize, pixels.clone())?.part(region))
    }
}

/// What lies around the image, drawn once for a certain size.
struct Surround {
    version: u32,
    size: (u32, u32),
    bitmap: ID2D1Bitmap1,
}

pub struct Canvas {
    easel: Easel,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    chain: Option<IDXGISwapChain2>,
    /// Of the panel, in pixels, and how many of them make one of its lengths.
    size: (u32, u32),
    scale: f32,
    stage: Option<(u32, Stage)>,
    tiles: Vec<(MarkArea, ID2D1Bitmap1)>,
    /// The image with its marks, before its corners are cut off.
    sheet: Option<Sheet>,
    surround: Option<Surround>,
}

impl fmt::Debug for Canvas {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Canvas").field("size", &self.size).finish_non_exhaustive()
    }
}

impl Measure for Canvas {
    fn measure(&self, text: &str, size: f64) -> (f64, f64) {
        self.easel.measure(text, size)
    }
}

fn device(kind: D3D_DRIVER_TYPE) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut device, mut context) = (None, None);
    let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    // SAFETY: Both places are valid during the call.
    unsafe {
        let (device, context) = (Some(&raw mut device), Some(&raw mut context));
        D3D11CreateDevice(None, kind, HMODULE::default(), flags, None, D3D11_SDK_VERSION, device, None, context)?;
    }
    device.zip(context).ok_or_else(|| Error::from(E_FAIL))
}

fn rect(spot: &Spot, scale: f32) -> D2D_RECT_F {
    let along = |length: f64| length as f32 * scale;
    D2D_RECT_F {
        left: along(spot.x),
        top: along(spot.y),
        right: along(spot.x + spot.width),
        bottom: along(spot.y + spot.height),
    }
}

impl Canvas {
    pub fn new() -> Result<Self> {
        let (device, context) = device(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| device(D3D_DRIVER_TYPE_WARP))?;
        let easel = Easel::on(&device)?;
        Ok(Self {
            easel,
            device,
            context,
            chain: None,
            size: (0, 0),
            scale: 1.0,
            stage: None,
            tiles: Vec::new(),
            sheet: None,
            surround: None,
        })
    }

    /// The surface for the panel, which has to be told about it once. `size` is in pixels.
    pub fn attach(&mut self, size: (u32, u32), scale: f32) -> Result<IDXGISwapChain2> {
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Width: size.0.max(1),
            Height: size.1.max(1),
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        // SAFETY: The description is complete.
        let chain: IDXGISwapChain2 = unsafe {
            let factory: IDXGIFactory2 = self.device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            factory.CreateSwapChainForComposition(&self.device, &description, None)?.cast()?
        };
        self.chain = Some(chain.clone());
        self.size = (description.Width, description.Height);
        self.rescale(scale)?;
        Ok(chain)
    }

    /// The panel counts in lengths of its own, which take more than one pixel on most screens.
    fn rescale(&mut self, scale: f32) -> Result<()> {
        self.scale = scale;
        let Some(chain) = &self.chain else { return Ok(()) };
        let matrix = DXGI_MATRIX_3X2_F { _11: 1.0 / scale, _22: 1.0 / scale, ..Default::default() };
        // SAFETY: The matrix is valid during the call.
        unsafe { chain.SetMatrixTransform(&matrix) }
    }

    pub fn resize(&mut self, size: (u32, u32), scale: f32) -> Result<()> {
        let size = (size.0.max(1), size.1.max(1));
        let Some(chain) = &self.chain else { return Ok(()) };
        if size != self.size {
            // SAFETY: Nothing holds on to the buffers between two pictures.
            unsafe {
                self.context.ClearState();
                chain.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0))?;
            }
            self.size = size;
            self.sheet = None;
        }
        if scale != self.scale { self.rescale(scale) } else { Ok(()) }
    }

    /// How large the panel is, in its own lengths.
    pub fn room(&self) -> (f64, f64) {
        (f64::from(self.size.0) / f64::from(self.scale), f64::from(self.size.1) / f64::from(self.scale))
    }

    pub fn draw(&mut self, session: &mut Session, scene: &Scene<'_>) -> Result<()> {
        let Some(chain) = self.chain.clone() else { return Ok(()) };
        self.load(session)?;
        self.draw_image(session, scene)?;
        if scene.is_settled {
            self.prepare_surround(session, scene)?;
        }
        // SAFETY: The buffer is given back before it is shown.
        let buffer: ID3D11Texture2D = unsafe { chain.GetBuffer(0)? };
        let target = self.easel.sheet_of(buffer)?;
        self.easel.draw_on(&target, |context| {
            // SAFETY: Everything belongs to this context.
            unsafe { context.Clear(None) };
            self.put_together(context, session, scene)
        })?;
        drop(target);
        // SAFETY: Only shows what has been drawn.
        unsafe { chain.Present(1, DXGI_PRESENT(0)).ok() }
    }

    /// Takes over another picture: the first one, or one that was turned.
    fn load(&mut self, session: &Session) -> Result<()> {
        if self.stage.as_ref().is_some_and(|(version, _)| *version == session.version()) {
            return Ok(());
        }
        let shot = session.picture();
        let (width, height) = (shot.width as usize, shot.height as usize);
        self.tiles.clear();
        for top in (0..height).step_by(LARGEST) {
            for left in (0..width).step_by(LARGEST) {
                let size = (LARGEST.min(width - left), LARGEST.min(height - top));
                let start = (top * width + left) * 4;
                let along = |pixels: usize| pixels as f64 / shot.scale;
                let area = MarkArea { x: along(left), y: along(top), width: along(size.0), height: along(size.1) };
                self.tiles.push((area, self.bitmap(&shot.pixels[start..], width, size)?));
            }
        }
        let view = View { origin: (0.0, 0.0), scale: shot.scale };
        self.stage = Some((session.version(), Stage::new((width, height), view)));
        Ok(())
    }

    /// `row` is how many pixels there are from one row to the next.
    fn bitmap(&self, pixels: &[u8], row: usize, (width, height): (usize, usize)) -> Result<ID2D1Bitmap1> {
        let format = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: format,
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            ..Default::default()
        };
        if pixels.len() < (row * (height - 1) + width) * 4 {
            return Err(Error::new(E_FAIL, "the picture has too few pixels"));
        }
        let size = D2D_SIZE_U { width: width as u32, height: height as u32 };
        let data = Some(pixels.as_ptr().cast());
        // SAFETY: There are as many bytes as the size and the length of a row ask for.
        unsafe { self.easel.context().CreateBitmap(size, data, row as u32 * 4, &properties) }
    }

    /// The image and its marks, with corners that are not cut off yet.
    fn draw_image(&mut self, session: &mut Session, scene: &Scene<'_>) -> Result<()> {
        if self.sheet.as_ref().is_none_or(|sheet| sheet.size != self.size) {
            self.sheet = None;
            self.sheet = Some(self.easel.sheet(&self.device, self.size)?);
        }
        let (Some(sheet), Some((_, stage))) = (&self.sheet, &mut self.stage) else { return Ok(()) };
        let scale = f64::from(self.scale);
        let origin = scene.layout.point(0.0, 0.0);
        let view = View { origin: (origin.x, origin.y), scale: scene.layout.zoom * scale };
        // What is painted here is always all of it, so nobody asks which parts have changed.
        let picture = session.picture().clone();
        stage.update(&mut session.controller.document, scene.draft.clone(), &Page(&picture));
        let (width, height) = (f64::from(self.size.0) / view.scale, f64::from(self.size.1) / view.scale);
        let seen = MarkArea { x: origin.x, y: origin.y, width, height };
        let (tiles, easel) = (&self.tiles, &self.easel);
        let is_enlarged = view.scale > picture.scale * 1.01;
        easel.draw_on(sheet, |context| {
            // SAFETY: Everything belongs to this context.
            unsafe { context.Clear(None) };
            for (area, bitmap) in tiles {
                let target = rect(&scene.layout.spot(area), self.scale);
                // Whoever looks that closely wants to see single pixels.
                let quality = match view.scale / picture.scale {
                    share if share >= 3.0 => D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                    _ if is_enlarged => D2D1_INTERPOLATION_MODE_LINEAR,
                    _ => D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                };
                // SAFETY: As above.
                unsafe { context.DrawBitmap(bitmap, Some(&target), 1.0, quality, None, None) };
            }
            stage.paint(easel, context, &mut session.controller.document, view, &seen)
        })
    }

    /// The finished image without the captured part, for the size that it has now.
    fn prepare_surround(&mut self, session: &Session, scene: &Scene<'_>) -> Result<()> {
        let scale = f64::from(self.scale);
        let side = |length: f64| ((length * scale).round() as u32).max(1);
        let content = (side(scene.layout.content.width), side(scene.layout.content.height));
        let is_known = |known: &Surround| known.version == scene.look_version && known.size == content;
        if session.crop().is_some() || self.surround.as_ref().is_some_and(is_known) {
            return Ok(());
        }
        // Larger than the window nobody sees all of it, and it would take a lot of memory.
        if content.0 as usize > LARGEST / 2 || content.1 as usize > LARGEST / 2 {
            return Ok(());
        }
        self.surround = None;
        let (width, height) = (content.0 as usize, content.1 as usize);
        let empty = vec![0; width * height * 4];
        let wrong = || Error::new(E_FAIL, "the look cannot be drawn");
        let image = Image::new(&empty, width, height, width * 4).map_err(|_| wrong())?;
        let stops = scene.look.stops();
        let pixels_per_point = scene.layout.zoom * scale;
        let mut look = scene.look.around(&stops, (width, height), pixels_per_point, session.is_shaped());
        let behind = scene.backdrop.and_then(|shot| {
            Image::new(&shot.pixels, shot.width as usize, shot.height as usize, shot.width as usize * 4).ok()
        });
        if let Some(picture) = behind {
            look.backdrop = Backdrop::Image(picture);
        }
        let renderer = Renderer::new(image, &look).map_err(|_| wrong())?;
        let size = renderer.canvas();
        let mut pixels = vec![0; size.width * size.height * 4];
        renderer.render(&mut pixels, size.width * 4).map_err(|_| wrong())?;
        let bitmap = self.bitmap(&pixels, size.width, (size.width, size.height))?;
        self.surround = Some(Surround { version: scene.look_version, size: content, bitmap });
        Ok(())
    }

    fn put_together(&self, context: &ID2D1DeviceContext, session: &Session, scene: &Scene<'_>) -> Result<()> {
        let (layout, scale) = (&scene.layout, self.scale);
        let content = rect(&layout.content, scale);
        if let Some(surround) = self.surround.as_ref().filter(|_| session.crop().is_none()) {
            let target = rect(&layout.canvas, scale);
            // SAFETY: Everything belongs to this context.
            unsafe {
                let quality = D2D1_INTERPOLATION_MODE_LINEAR;
                context.DrawBitmap(&surround.bitmap, Some(&target), 1.0, quality, None, None);
            }
        }
        if let Some(sheet) = &self.sheet {
            let radius = if session.crop().is_some() || session.is_shaped() {
                0.0
            } else {
                let side = layout.content.width.min(layout.content.height) as f32 * scale;
                (scene.look.corner_radius * layout.zoom) as f32 * scale.min(side * 0.5)
            };
            let shape = self.rounded(context, content, radius)?;
            self.easel.fill_with(context, sheet, &shape)?;
        }
        if let Some(crop) = session.crop() {
            return self.draw_crop(context, content, rect(&layout.spot(&crop.area()), scale));
        }
        self.draw_handles(context, session, scene)
    }

    fn brush(context: &ID2D1DeviceContext, [red, green, blue]: [u8; 3], a: f32) -> Result<ID2D1SolidColorBrush> {
        let [r, g, b] = [red, green, blue].map(|part| f32::from(part) / 255.0);
        // SAFETY: The color is valid during the call.
        unsafe { context.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }
    }

    fn rounded(&self, context: &ID2D1DeviceContext, area: D2D_RECT_F, radius: f32) -> Result<ID2D1PathGeometry> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        // As much of a corner as there is room for on each side.
        let radius = radius.min(width.min(height) / 2.0 / CORNER[0].0).max(0.0);
        let corners = [
            (area.left, area.bottom, 1.0, -1.0, true),
            (area.left, area.top, 1.0, 1.0, false),
            (area.right, area.top, -1.0, 1.0, true),
            (area.right, area.bottom, -1.0, -1.0, false),
        ];
        // SAFETY: The sink is closed before the path is used.
        unsafe {
            let path = context.GetFactory()?.CreatePathGeometry()?;
            let sink = path.Open()?;
            let mut is_open = false;
            for (x, y, dx, dy, is_across_first) in corners {
                let at = |(one, other): (f32, f32)| {
                    let (across, down) = if is_across_first { (one, other) } else { (other, one) };
                    Vector2 { x: x + across * radius * dx, y: y + down * radius * dy }
                };
                if is_open {
                    sink.AddLine(at(CORNER[0]));
                } else {
                    sink.BeginFigure(at(CORNER[0]), D2D1_FIGURE_BEGIN_FILLED);
                    is_open = true;
                }
                for curve in CORNER[1..].chunks_exact(3) {
                    let [point1, point2, point3] = [at(curve[0]), at(curve[1]), at(curve[2])];
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1, point2, point3 });
                }
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            Ok(path)
        }
    }

    /// Of the mark that is selected. Marks without handles get an outline.
    fn draw_handles(&self, context: &ID2D1DeviceContext, session: &Session, scene: &Scene<'_>) -> Result<()> {
        let controller = &session.controller;
        let Some(selection) = controller.document.selection().filter(|_| controller.typing().is_none()) else {
            return Ok(());
        };
        let scale = self.scale;
        let accent = Self::brush(context, scene.accent, 1.0)?;
        if selection.handles.is_empty() {
            let D2D_RECT_F { left, top, right, bottom } = rect(&scene.layout.spot(&selection.area), scale);
            let room = 4.0 * scale;
            let around = D2D_RECT_F { left: left - room, top: top - room, right: right + room, bottom: bottom + room };
            // SAFETY: Everything belongs to this context.
            unsafe { context.DrawRectangle(&around, &accent, 1.5 * scale, None) };
            return Ok(());
        }
        let (white, shadow) = (Self::brush(context, [255; 3], 1.0)?, Self::brush(context, [0; 3], 0.16)?);
        for handle in &selection.handles {
            let MarkPoint { x, y } = handle.position;
            let spot = scene.layout.spot(&MarkArea { x, y, width: 0.0, height: 0.0 });
            let point = Vector2 { x: spot.x as f32 * scale, y: spot.y as f32 * scale };
            let round = |radius: f32, down: f32| D2D1_ELLIPSE {
                point: Vector2 { y: point.y + down * scale, ..point },
                radiusX: radius * scale,
                radiusY: radius * scale,
            };
            // SAFETY: As above.
            unsafe {
                context.FillEllipse(&round(5.6, 0.5), &shadow);
                context.FillEllipse(&round(4.5, 0.0), &accent);
                context.FillEllipse(&round(3.0, 0.0), &white);
            }
        }
        Ok(())
    }

    /// Darkens what is about to be cut off.
    fn draw_crop(&self, context: &ID2D1DeviceContext, whole: D2D_RECT_F, area: D2D_RECT_F) -> Result<()> {
        let scale = self.scale;
        let (dark, white) = (Self::brush(context, [0; 3], 0.5)?, Self::brush(context, [255; 3], 1.0)?);
        let (faint, line) = (Self::brush(context, [255; 3], 0.45)?, Self::brush(context, [255; 3], 0.9)?);
        let sides = [
            D2D_RECT_F { bottom: area.top, ..whole },
            D2D_RECT_F { top: area.bottom, ..whole },
            D2D_RECT_F { top: area.top, bottom: area.bottom, right: area.left, ..whole },
            D2D_RECT_F { top: area.top, bottom: area.bottom, left: area.right, ..whole },
        ];
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        // SAFETY: Everything belongs to this context.
        unsafe {
            sides.iter().for_each(|side| context.FillRectangle(side, &dark));
            for part in [1.0, 2.0] {
                let (x, y) = (area.left + width * part / 3.0, area.top + height * part / 3.0);
                let thin = 0.75 * scale;
                let (top, bottom) = (Vector2 { x, y: area.top }, Vector2 { x, y: area.bottom });
                context.DrawLine(top, bottom, &faint, thin, None);
                let (left, right) = (Vector2 { x: area.left, y }, Vector2 { x: area.right, y });
                context.DrawLine(left, right, &faint, thin, None);
            }
            context.DrawRectangle(&area, &line, scale, None);
            let brackets = self.brackets(context, area)?;
            context.DrawGeometry(&brackets, &dark, 6.0 * scale, None);
            context.DrawGeometry(&brackets, &white, 4.0 * scale, None);
        }
        Ok(())
    }

    /// Angles in the corners and short bars in the middle of the sides, which is where people drag.
    fn brackets(&self, context: &ID2D1DeviceContext, area: D2D_RECT_F) -> Result<ID2D1PathGeometry> {
        let out = 1.5 * self.scale;
        let (left, top, right, bottom) = (area.left - out, area.top - out, area.right + out, area.bottom + out);
        let length = (20.0 * self.scale).min((right - left) / 3.0).min((bottom - top) / 3.0);
        let (x, y) = ((left + right) / 2.0, (top + bottom) / 2.0);
        let half = length / 2.0;
        let corner = |x: f32, y: f32, dx: f32, dy: f32| vec![(x + length * dx, y), (x, y), (x, y + length * dy)];
        let lines = [
            corner(left, top, 1.0, 1.0),
            corner(right, top, -1.0, 1.0),
            corner(right, bottom, -1.0, -1.0),
            corner(left, bottom, 1.0, -1.0),
            vec![(x - half, top), (x + half, top)],
            vec![(x - half, bottom), (x + half, bottom)],
            vec![(left, y - half), (left, y + half)],
            vec![(right, y - half), (right, y + half)],
        ];
        // SAFETY: Every figure is ended before the next one begins, and the sink is closed at the end.
        unsafe {
            let path = context.GetFactory()?.CreatePathGeometry()?;
            let sink = path.Open()?;
            for line in lines {
                let mut points = line.into_iter().map(|(x, y)| Vector2 { x, y });
                let Some(first) = points.next() else { continue };
                sink.BeginFigure(first, D2D1_FIGURE_BEGIN_HOLLOW);
                points.for_each(|point| sink.AddLine(point));
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(path)
        }
    }

    /// What is on the screen, for a check.
    pub fn read(&self) -> Result<Shot> {
        let chain = self.chain.as_ref().ok_or_else(|| Error::from(E_FAIL))?;
        // SAFETY: The buffer after the one that was shown last still has the picture before it.
        let buffer: ID3D11Texture2D = unsafe { chain.GetBuffer(0)? };
        let pixels = self.easel.read(&self.device, &self.context, &buffer)?;
        let (width, height) = self.size;
        Ok(Shot { pixels, width, height, scale: self.scale.into(), is_shaped: false })
    }
}
