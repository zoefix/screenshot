//! One capture session, which waits until it is started and then gives a single picture.

use std::fmt;

use windows::Foundation::Metadata::ApiInformation;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct3D11::{D3D11_TEXTURE2D_DESC, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Interface, Result, factory, h};

use super::Gpu;

/// The pictures of a waiting session take up memory, so they are tiny until it starts.
const WAITING: SizeInt32 = SizeInt32 { Width: 8, Height: 8 };

/// Whether sessions can do without the yellow frame around what they capture. On Windows 10 nobody can switch it off.
pub fn is_discreet() -> bool {
    let session = h!("Windows.Graphics.Capture.GraphicsCaptureSession");
    ApiInformation::IsPropertyPresent(session, h!("IsBorderRequired")).unwrap_or(false)
}

pub struct Session {
    device: IDirect3DDevice,
    size: SizeInt32,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
}

impl fmt::Debug for Session {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Session").field("size", &self.size).finish_non_exhaustive()
    }
}

// SAFETY: Frame pools made with `CreateFreeThreaded`, their sessions and the device behind them work on any thread.
unsafe impl Send for Session {}

impl Session {
    /// Takes about 50 milliseconds. Whenever a picture is there, `window` gets `message` with `index`.
    pub fn new(
        gpu: &Gpu,
        monitor: HMONITOR,
        shows_cursor: bool,
        window: HWND,
        message: u32,
        index: usize,
    ) -> Result<Self> {
        // SAFETY: Every Direct3D 11 device is a DXGI device as well, and the monitor is one that the system has listed.
        let (device, item) = unsafe {
            let device: IDirect3DDevice =
                CreateDirect3D11DeviceFromDXGIDevice(&gpu.device.cast::<IDXGIDevice>()?)?.cast()?;
            let makers = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            (device, makers.CreateForMonitor::<GraphicsCaptureItem>(monitor)?)
        };
        let format = DirectXPixelFormat::B8G8R8A8UIntNormalized;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, format, 1, WAITING)?;
        let window = window.0.expose_provenance();
        pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            let window = HWND(std::ptr::with_exposed_provenance_mut(window));
            // SAFETY: Posting to a window that is gone fails and does nothing else.
            unsafe { PostMessageW(Some(window), message, WPARAM(index), LPARAM(0)) }
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        session.SetIsCursorCaptureEnabled(shows_cursor)?;
        // Has no effect if the user has not given leave for that in the settings of the system.
        session.SetIsBorderRequired(false)?;
        Ok(Self { device, size: item.Size()?, pool, session })
    }

    /// Only once in the life of a session.
    pub fn start(&self) -> Result<()> {
        self.pool.Recreate(&self.device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, self.size)?;
        self.session.StartCapture()
    }

    /// The picture, once there is one of the right size. The session ends with it: otherwise the system would soon put the
    /// next picture into the same memory, and by then this program is on the screen itself.
    pub fn picture(&self) -> Option<ID3D11Texture2D> {
        let frame = self.pool.TryGetNextFrame().ok()?;
        let surface = frame.Surface().ok()?;
        // SAFETY: The surface of a frame is a texture of the device that the pool was made with.
        let picture: ID3D11Texture2D =
            unsafe { surface.cast::<IDirect3DDxgiInterfaceAccess>().ok()?.GetInterface().ok()? };
        let mut description = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: Only fills in the description.
        unsafe { picture.GetDesc(&mut description) };
        let is_whole = description.Width as i32 == self.size.Width && description.Height as i32 == self.size.Height;
        if is_whole {
            // The memory belongs to the frame until it is closed, so that comes last.
            let _ = self.session.Close();
            let _ = self.pool.Close();
        }
        let _ = frame.Close();
        is_whole.then_some(picture)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
