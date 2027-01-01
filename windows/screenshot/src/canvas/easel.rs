//! The compositor and everything needed to make pictures for it.

use std::cell::RefCell;
use std::fmt;

use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Graphics::SizeInt32;
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionColorBrush, CompositionDrawingSurface, CompositionGraphicsDevice, CompositionStretch,
    CompositionSurfaceBrush, Compositor, ContainerVisual, ScalarKeyFrameAnimation, SpriteVisual,
};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory, ID2D1Device,
    ID2D1DeviceContext, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D11::{D3D11_BOX, D3D11_TEXTURE2D_DESC, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGIDevice3, IDXGISurface};
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorDesktopInterop, ICompositorInterop,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{Interface, Result};
use windows_numerics::Vector2;
use windows_time::TimeSpan;

use super::{Letters, Pen};
use crate::freeze::Gpu;
use crate::geometry::{Area, Size};

pub struct Easel {
    pub gpu: Gpu,
    pub compositor: Compositor,
    /// Makes all surfaces. The system keeps a little memory for every one that something was drawn on, until the device it came
    /// from is gone. So there is a new one from time to time.
    graphics: RefCell<CompositionGraphicsDevice>,
    device: ID2D1Device,
    context: ID2D1DeviceContext,
    pub letters: Letters,
    /// The compositor needs it on its thread.
    _queue: DispatcherQueueController,
}

/// The visuals in a window.
pub struct Target {
    pub root: ContainerVisual,
    _target: DesktopWindowTarget,
}

impl fmt::Debug for Easel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Easel").finish_non_exhaustive()
    }
}

impl fmt::Debug for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Target").finish_non_exhaustive()
    }
}

pub fn vector(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

fn new_graphics(compositor: &Compositor, gpu: &Gpu) -> Result<CompositionGraphicsDevice> {
    // SAFETY: The device lives as long as anything that it has made.
    unsafe { compositor.cast::<ICompositorInterop>()?.CreateGraphicsDevice(&gpu.device) }
}

impl Easel {
    /// Only once on each thread, which has to take its messages from then on.
    pub fn new(gpu: Gpu) -> Result<Self> {
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        // SAFETY: Everything stays on this thread.
        unsafe {
            let queue = CreateDispatcherQueueController(options)?;
            let compositor = Compositor::new()?;
            let graphics = RefCell::new(new_graphics(&compositor, &gpu)?);
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let device = factory.CreateDevice(&gpu.device.cast::<IDXGIDevice>()?)?;
            let context = device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let letters = Letters::new()?;
            Ok(Self { gpu, compositor, graphics, device, context, letters, _queue: queue })
        }
    }

    /// What is made from now on has nothing to do with what there was before. That goes with the last surface of it.
    pub fn renew(&self) -> Result<()> {
        *self.graphics.borrow_mut() = new_graphics(&self.compositor, &self.gpu)?;
        Ok(())
    }

    /// Gives back everything that is only kept in case it is needed again.
    pub fn rest(&self) -> Result<()> {
        // SAFETY: Nothing is being drawn.
        unsafe {
            self.device.ClearResources(0);
            self.gpu.context.ClearState();
            self.gpu.context.Flush();
            self.gpu.device.cast::<IDXGIDevice3>()?.Trim();
        }
        Ok(())
    }

    pub fn target(&self, window: HWND) -> Result<Target> {
        // SAFETY: The window belongs to this thread and is destroyed after its target.
        let target =
            unsafe { self.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, true)? };
        let root = self.compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(vector(1.0, 1.0))?;
        target.SetRoot(&root)?;
        Ok(Target { root, _target: target })
    }

    pub fn container(&self) -> Result<ContainerVisual> {
        self.compositor.CreateContainerVisual()
    }

    /// An empty visual, on top of all others in its parent.
    pub fn sprite(&self, parent: &ContainerVisual) -> Result<SpriteVisual> {
        let sprite = self.compositor.CreateSpriteVisual()?;
        parent.Children()?.InsertAtTop(&sprite)?;
        Ok(sprite)
    }

    /// A way from one number to another, mostly of an opacity. `time` is in milliseconds.
    pub fn glide(&self, from: f32, to: f32, time: i64) -> Result<ScalarKeyFrameAnimation> {
        let way = self.compositor.CreateScalarKeyFrameAnimation()?;
        way.InsertKeyFrame(0.0, from)?;
        way.InsertKeyFrame(1.0, to)?;
        way.SetDuration(TimeSpan::from_millis(time))?;
        Ok(way)
    }

    /// `opacity` goes from 0 to 1.
    pub fn color(&self, [red, green, blue]: [u8; 3], opacity: f32) -> Result<CompositionColorBrush> {
        self.compositor.CreateColorBrushWithColor(Color {
            A: (opacity * 255.0).round() as u8,
            R: red,
            G: green,
            B: blue,
        })
    }

    fn surface(&self, size: Size, alpha: DirectXAlphaMode) -> Result<CompositionDrawingSurface> {
        let size = SizeInt32 { Width: size.width.max(1), Height: size.height.max(1) };
        self.graphics.borrow().CreateDrawingSurface2(size, DirectXPixelFormat::B8G8R8A8UIntNormalized, alpha)
    }

    /// As large as a monitor, and transparent. Only the parts that something was put into take memory.
    pub fn large_surface(&self, size: Size) -> Result<CompositionDrawingSurface> {
        let size = SizeInt32 { Width: size.width.max(1), Height: size.height.max(1) };
        let format = DirectXPixelFormat::B8G8R8A8UIntNormalized;
        self.graphics.borrow().CreateVirtualDrawingSurface(size, format, DirectXAlphaMode::Premultiplied)?.cast()
    }

    /// Copies the top left corner of a texture of this device to a place in a surface.
    pub fn put(&self, surface: &CompositionDrawingSurface, place: Area, texture: &ID3D11Texture2D) -> Result<()> {
        let inner: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let to = RECT { left: place.left, top: place.top, right: place.right, bottom: place.bottom };
        let (width, height) = (place.width() as u32, place.height() as u32);
        let part = D3D11_BOX { left: 0, top: 0, front: 0, right: width, bottom: height, back: 1 };
        let mut offset = POINT::default();
        // SAFETY: Both textures belong to the same device, and the part lies within both.
        unsafe {
            let target: ID3D11Texture2D = inner.BeginDraw(Some(&to), &mut offset)?;
            let (left, top) = (offset.x as u32, offset.y as u32);
            self.gpu.context.CopySubresourceRegion(&target, 0, left, top, 0, texture, 0, Some(&part));
            inner.EndDraw()
        }
    }

    /// A brush that shows a picture pixel for pixel.
    pub fn brush(&self, surface: &CompositionDrawingSurface) -> Result<CompositionSurfaceBrush> {
        let brush = self.compositor.CreateSurfaceBrushWithSurface(surface)?;
        brush.SetStretch(CompositionStretch::None)?;
        brush.SetHorizontalAlignmentRatio(0.0)?;
        brush.SetVerticalAlignmentRatio(0.0)?;
        Ok(brush)
    }

    /// A copy of a picture of a monitor, for the compositor.
    pub fn hand_over(&self, picture: &ID3D11Texture2D) -> Result<CompositionDrawingSurface> {
        let mut description = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: Only fills in the description.
        unsafe { picture.GetDesc(&mut description) };
        let size = Size { width: description.Width as i32, height: description.Height as i32 };
        let surface = self.surface(size, DirectXAlphaMode::Ignore)?;
        let inner: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        let all =
            D3D11_BOX { left: 0, top: 0, front: 0, right: description.Width, bottom: description.Height, back: 1 };
        // SAFETY: Both textures belong to the same device, and the part that is copied lies within both.
        unsafe {
            let target: ID3D11Texture2D = inner.BeginDraw(None, &mut offset)?;
            let (left, top) = (offset.x as u32, offset.y as u32);
            self.gpu.context.CopySubresourceRegion(&target, 0, left, top, 0, picture, 0, Some(&all));
            inner.EndDraw()?;
        }
        Ok(surface)
    }

    /// The same for pixels in memory: BGRA, without gaps between the rows. Nothing of it is transparent.
    pub fn upload(&self, pixels: &[u8], size: Size) -> Result<CompositionDrawingSurface> {
        self.fill(self.surface(size, DirectXAlphaMode::Ignore)?, pixels, size)
    }

    /// With transparent parts, premultiplied.
    pub fn upload_transparent(&self, pixels: &[u8], size: Size) -> Result<CompositionDrawingSurface> {
        self.fill(self.surface(size, DirectXAlphaMode::Premultiplied)?, pixels, size)
    }

    fn fill(&self, surface: CompositionDrawingSurface, pixels: &[u8], size: Size) -> Result<CompositionDrawingSurface> {
        let inner: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let row = size.width as usize * 4;
        assert!(pixels.len() >= row * size.height as usize, "as many pixels as the size says");
        let mut offset = POINT::default();
        // SAFETY: There are as many bytes as the size asks for, and the part lies within the texture.
        unsafe {
            let target: ID3D11Texture2D = inner.BeginDraw(None, &mut offset)?;
            let place = Area::new(crate::geometry::Point::new(offset.x, offset.y), size);
            let place = D3D11_BOX {
                left: place.left as u32,
                top: place.top as u32,
                front: 0,
                right: place.right as u32,
                bottom: place.bottom as u32,
                back: 1,
            };
            self.gpu.context.UpdateSubresource(&target, 0, Some(&place), pixels.as_ptr().cast(), row as u32, 0);
            inner.EndDraw()?;
        }
        Ok(surface)
    }

    /// A new picture with transparent parts. `scale` is that of the monitor; the pen draws in points.
    pub fn draw(
        &self,
        size: Size,
        scale: f32,
        paint: impl FnOnce(&Pen<'_>) -> Result<()>,
    ) -> Result<CompositionDrawingSurface> {
        let surface = self.surface(size, DirectXAlphaMode::Premultiplied)?;
        self.redraw(&surface, scale, paint)?;
        Ok(surface)
    }

    pub fn redraw(
        &self,
        surface: &CompositionDrawingSurface,
        scale: f32,
        paint: impl FnOnce(&Pen<'_>) -> Result<()>,
    ) -> Result<()> {
        let inner: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut offset = POINT::default();
        // SAFETY: The surface is given back whatever happens in between.
        unsafe {
            let target: IDXGISurface = inner.BeginDraw(None, &mut offset)?;
            let result = Pen::use_on(&self.context, &self.letters, &target, offset, scale, paint);
            inner.EndDraw()?;
            result
        }
    }
}
