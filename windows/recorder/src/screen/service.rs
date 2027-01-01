//! Windows.Graphics.Capture, the service of the system that delivers pictures of displays and windows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use screenshot_media::{At, Failure, Graphics, Outcome};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureAccess, GraphicsCaptureAccessKind,
    GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Security::Authorization::AppCapabilityAccess::AppCapabilityAccessStatus;
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{IInspectable, Interface, factory};

use crate::bell::Bell;

/// One that is being recorded, one that the system draws, and one that waits.
const BUFFERS: i32 = 3;
/// How long the system may think about it. It asks nobody, or only those programs that are packages.
const PATIENCE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy)]
pub enum Target {
    Display(HMONITOR),
    Window(HWND),
}

#[derive(Debug, Clone, Copy)]
pub struct Wishes {
    pub shows_pointer: bool,
    /// How far apart the pictures are at least. Without this the system delivers 60 in a second at most.
    pub distance: i64,
    /// With all of the brightness of the display, and not only as much as others have.
    pub is_bright: bool,
    /// Goes on even if the system insists on a yellow border around everything that is recorded.
    pub accepts_border: bool,
}

#[derive(Debug)]
pub struct Service {
    /// Says when it is closed, for as long as it is there.
    _item: GraphicsCaptureItem,
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    format: DirectXPixelFormat,
    size: SizeInt32,
    is_over: Arc<AtomicBool>,
}

/// One picture. The system can use its memory again when this goes.
#[derive(Debug)]
pub struct Frame {
    frame: Direct3D11CaptureFrame,
    pub texture: ID3D11Texture2D,
    /// As much of the texture as counts.
    pub size: (u32, u32),
    pub time: i64,
}

/// Whether the system lets this program look at the screen without a yellow border around it. Servers do not, and the
/// user can forbid it.
fn may_be_discreet() -> bool {
    let (sender, answer) = mpsc::channel();
    let question = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless);
    let is_asked = question.and_then(|question| {
        question.when(move |status| {
            let _ = sender.send(status);
        })
    });
    let status = is_asked.ok().and_then(|()| answer.recv_timeout(PATIENCE).ok()).and_then(Result::ok);
    status == Some(AppCapabilityAccessStatus::Allowed)
}

impl Service {
    /// Begins at once. Rings whenever there is a picture, and when there will not be any more.
    pub fn open(graphics: &Graphics, target: Target, wishes: Wishes, bell: &Arc<Bell>) -> windows::core::Result<Self> {
        let makers = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        // SAFETY: Every Direct3D 11 device is a DXGI device as well. The system checks whether there is such a display
        // or window.
        let (device, item) = unsafe {
            let card: IDXGIDevice = graphics.device.cast()?;
            let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&card)?.cast()?;
            let item: GraphicsCaptureItem = match target {
                Target::Display(monitor) => makers.CreateForMonitor(monitor)?,
                Target::Window(window) => makers.CreateForWindow(window)?,
            };
            (device, item)
        };
        let format = if wishes.is_bright {
            DirectXPixelFormat::R16G16B16A16Float
        } else {
            DirectXPixelFormat::B8G8R8A8UIntNormalized
        };
        let size = at_least_one(item.Size()?);
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, format, BUFFERS, size)?;
        let arrived = bell.clone();
        pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
            arrived.ring();
            Ok(())
        }))?;
        let is_over = Arc::new(AtomicBool::new(false));
        let (over, ended) = (is_over.clone(), bell.clone());
        item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
            over.store(true, Ordering::Relaxed);
            ended.ring();
            Ok(())
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        // Older systems do not know all of this, and record as well as they can.
        let _ = session.SetIsCursorCaptureEnabled(wishes.shows_pointer);
        // Some take the wish and draw the border all the same.
        let is_discreet = session.SetIsBorderRequired(false).is_ok() && may_be_discreet();
        if !is_discreet && !wishes.accepts_border {
            return Err(E_ACCESSDENIED.into());
        }
        let _ = session.SetMinUpdateInterval(TimeSpan::from_ticks(wishes.distance));
        // The menus of a window belong to it.
        let _ = session.SetIncludeSecondaryWindows(matches!(target, Target::Window(_)));
        let service = Self { _item: item, device, pool, session, format, size, is_over };
        service.session.StartCapture()?;
        Ok(service)
    }

    /// Whether the window was closed, or the display is gone or has changed.
    pub fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }

    /// Of the next pictures, in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.size.Width as u32, self.size.Height as u32)
    }

    /// The oldest picture that nobody has seen yet. None if there is none at the moment.
    pub fn next(&mut self) -> Outcome<Option<Frame>> {
        let step = "take a picture of the screen";
        let frame = match self.pool.TryGetNextFrame() {
            Ok(frame) => frame,
            // Nothing at all is not an error for the system.
            Err(error) if error.code().is_ok() => return Ok(None),
            Err(error) => return Err(Failure::new(step, error)),
        };
        let time = frame.SystemRelativeTime().at(step)?.ticks();
        let content = at_least_one(frame.ContentSize().at(step)?);
        let surface: IDirect3DDxgiInterfaceAccess = frame.Surface().at(step)?.cast().at(step)?;
        // SAFETY: The surface of a frame is a texture of the device that the pool was made with.
        let texture = unsafe { surface.GetInterface() }.at(step)?;
        if content != self.size {
            // What is larger than before is cut off in this picture, and in none of those that follow.
            self.pool.Recreate(&self.device, self.format, BUFFERS, content).at(step)?;
            self.size = content;
        }
        let size = (content.Width as u32, content.Height as u32);
        Ok(Some(Frame { frame, texture, size, time }))
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        let _ = self.frame.Close();
    }
}

/// A window that is minimized may have no size at all.
fn at_least_one(size: SizeInt32) -> SizeInt32 {
    SizeInt32 { Width: size.Width.max(1), Height: size.Height.max(1) }
}
