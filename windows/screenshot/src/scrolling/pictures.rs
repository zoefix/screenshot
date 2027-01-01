//! Pictures of an area for as long as it changes. They come from a capture session that goes on all the time, or from
//! GDI where the system refuses one.

use std::hash::{DefaultHasher, Hasher};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use screenshot_output::Style;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{Interface, Ref, Result, factory};
use windows_time::TimeSpan;

use crate::freeze::{Gpu, look_at};
use crate::geometry::Area;

/// One frame waits while the system writes the next one.
const BUFFERS: i32 = 2;
/// How often the page may change, in milliseconds, if the system can slow itself down, and how often to look without
/// it.
const INTERVAL: i64 = 40;
const PAUSE: Duration = Duration::from_millis(50);

/// What the user wants of the one who puts the pictures together.
#[derive(Debug)]
pub enum Order {
    /// The image with this look.
    Finish(Box<Style>),
    /// Nothing any more.
    Stop,
}

/// Something to do.
#[derive(Debug)]
pub enum Event {
    Order(Order),
    Frame(Direct3D11CaptureFrame),
    /// Nothing has come for a while.
    Nothing,
}

/// Here the system leaves its frames, and the thread with the windows its orders. Only the newest frame counts: an
/// older one that was not needed in time would only hold up the next.
#[derive(Debug, Default)]
pub struct Inbox {
    content: Mutex<Content>,
    bell: Condvar,
}

#[derive(Debug, Default)]
struct Content {
    frame: Option<Direct3D11CaptureFrame>,
    order: Option<Order>,
}

impl Inbox {
    fn lock(&self) -> MutexGuard<'_, Content> {
        self.content.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn order(&self, order: Order) {
        self.lock().order = Some(order);
        self.bell.notify_one();
    }

    /// Nobody waits for the image any more.
    pub fn is_over(&self) -> bool {
        matches!(self.lock().order, Some(Order::Stop))
    }

    fn receive(&self, pool: Ref<'_, Direct3D11CaptureFramePool>) -> Result<()> {
        let frame = pool.ok()?.TryGetNextFrame()?;
        let old = self.lock().frame.replace(frame);
        self.bell.notify_one();
        // From here on its memory is free for the next one.
        old.map_or(Ok(()), |old| old.Close())
    }

    /// What there is, or what comes within a moment.
    pub fn wait(&self) -> Event {
        let mut content = self.lock();
        if content.order.is_none() && content.frame.is_none() {
            let (woken, _) = self.bell.wait_timeout(content, PAUSE).unwrap_or_else(PoisonError::into_inner);
            content = woken;
        }
        match (content.order.take(), content.frame.take()) {
            (Some(order), frame) => {
                content.frame = frame;
                Event::Order(order)
            }
            (None, Some(frame)) => Event::Frame(frame),
            (None, None) => Event::Nothing,
        }
    }
}

/// A capture session that goes on until this is dropped.
#[derive(Debug)]
struct Stream {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
}

impl Stream {
    fn new(gpu: &Gpu, monitor: HMONITOR, inbox: &Arc<Inbox>) -> Result<Self> {
        // SAFETY: Every Direct3D 11 device is a DXGI device as well, and a monitor that is gone by now is an error.
        let (device, item) = unsafe {
            let device: IDirect3DDevice =
                CreateDirect3D11DeviceFromDXGIDevice(&gpu.device.cast::<IDXGIDevice>()?)?.cast()?;
            let makers = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            (device, makers.CreateForMonitor::<GraphicsCaptureItem>(monitor)?)
        };
        let format = DirectXPixelFormat::B8G8R8A8UIntNormalized;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, format, BUFFERS, item.Size()?)?;
        let inbox = Arc::clone(inbox);
        pool.FrameArrived(&TypedEventHandler::new(move |pool, _| inbox.receive(pool)))?;
        let session = pool.CreateCaptureSession(&item)?;
        let stream = Self { pool, session };
        stream.session.SetIsCursorCaptureEnabled(false)?;
        stream.session.SetIsBorderRequired(false)?;
        // Only the newest systems can do this. The others say that there is an update for every change.
        let _ = stream.session.SetMinUpdateInterval(TimeSpan::from_millis(INTERVAL));
        stream.session.StartCapture()?;
        Ok(stream)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// Belongs to one thread, which has to be in the multithreaded apartment.
#[derive(Debug)]
pub struct Pictures {
    gpu: Gpu,
    /// In the pixels of the monitor, and on the desktop.
    area: Area,
    place: Area,
    stream: Option<Stream>,
    /// Stands for the last picture, so that nobody has to keep that as well.
    last: Option<u64>,
}

impl Pictures {
    /// `monitor` is None when there are no sessions on this computer.
    pub fn new(gpu: Gpu, monitor: Option<HMONITOR>, area: Area, place: Area, inbox: &Arc<Inbox>) -> Self {
        let stream = monitor.and_then(|monitor| Stream::new(&gpu, monitor, inbox).ok());
        Self { gpu, area, place, stream, last: None }
    }

    /// Writes what can be seen in the area into `pixels`: BGRA without gaps. Returns whether that is something new.
    /// `frame` is what the system has sent.
    pub fn look(&mut self, frame: Option<&Direct3D11CaptureFrame>, pixels: &mut Vec<u8>) -> Result<bool> {
        match frame {
            Some(frame) => self.cut(frame, pixels)?,
            // The system tells when there is something new.
            None if self.stream.is_some() => return Ok(false),
            None => look_at(self.place, |seen| {
                pixels.clear();
                pixels.extend_from_slice(seen);
            })?,
        }
        // A screen has no holes, whatever the system says.
        pixels.iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = u8::MAX);
        let mut hasher = DefaultHasher::new();
        hasher.write(pixels);
        let now = hasher.finish();
        Ok(self.last.replace(now) != Some(now))
    }

    /// Only the area leaves the device. The rest of the monitor is nobody's business.
    fn cut(&self, frame: &Direct3D11CaptureFrame, pixels: &mut Vec<u8>) -> Result<()> {
        let surface = frame.Surface()?;
        // SAFETY: The surface of a frame is a texture of the device that the pool was made with.
        let picture: ID3D11Texture2D = unsafe { surface.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let row = self.area.width() as usize * 4;
        let result = self.gpu.read(&picture, self.area, |stride, rows| {
            pixels.clear();
            rows.chunks(stride).for_each(|line| pixels.extend_from_slice(&line[..row.min(line.len())]));
        });
        frame.Close()?;
        result
    }
}
