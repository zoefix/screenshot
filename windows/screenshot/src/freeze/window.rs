//! A picture of a single window, with the transparent corners that the system gives it and without what lies over it.

use std::sync::mpsc;
use std::time::Duration;

use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{Error, Interface, Result, factory};

use super::Gpu;
use crate::geometry::{Area, Point, Size};

/// Longer than any picture takes.
const PATIENCE: Duration = Duration::from_millis(600);

/// BGRA, premultiplied, without gaps. Takes about 60 milliseconds, so it belongs on a thread of its own, which has to be in
/// the multithreaded apartment.
pub fn photograph_window(gpu: &Gpu, window: HWND) -> Result<(Vec<u8>, Size)> {
    // SAFETY: Every Direct3D 11 device is a DXGI device as well. A window that is gone by now is an error.
    let (device, item) = unsafe {
        let device: IDirect3DDevice =
            CreateDirect3D11DeviceFromDXGIDevice(&gpu.device.cast::<IDXGIDevice>()?)?.cast()?;
        let makers = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        (device, makers.CreateForWindow::<GraphicsCaptureItem>(window)?)
    };
    let size = item.Size()?;
    let pool =
        Direct3D11CaptureFramePool::CreateFreeThreaded(&device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?;
    let (sender, arrived) = mpsc::channel();
    pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
        // Nobody listens any more after the first one.
        let _ = sender.send(());
        Ok(())
    }))?;
    let session = pool.CreateCaptureSession(&item)?;
    session.SetIsCursorCaptureEnabled(false)?;
    session.SetIsBorderRequired(false)?;
    session.StartCapture()?;
    let result = arrived.recv_timeout(PATIENCE).map_err(|_| Error::from(E_FAIL)).and_then(|()| {
        let frame = pool.TryGetNextFrame()?;
        let content = frame.ContentSize()?;
        // SAFETY: The surface of a frame is a texture of the device that the pool was made with.
        let picture: ID3D11Texture2D =
            unsafe { frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let size = Size { width: content.Width.min(size.Width), height: content.Height.min(size.Height) };
        let area = Area::new(Point::default(), size);
        let row = size.width.max(0) as usize * 4;
        let pixels = gpu.read(&picture, area, |stride, rows| {
            let mut pixels = Vec::with_capacity(row * size.height as usize);
            rows.chunks(stride).for_each(|line| pixels.extend_from_slice(&line[..row]));
            pixels
        })?;
        frame.Close()?;
        Ok((pixels, size))
    });
    let _ = session.Close();
    let _ = pool.Close();
    result
}
