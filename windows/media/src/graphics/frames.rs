//! The few pictures that go back and forth between whoever fills them and the encoder. Each one of 5120 × 2880 takes 22
//! MB.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct3D11::{D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_NV12;
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFAsyncCallback, IMFAsyncCallback_Impl, IMFAsyncResult, IMFMediaBuffer, IMFSample,
    MFCreateDXGISurfaceBuffer, MFCreateMediaBufferWrapper, MFCreateMemoryBuffer, MFCreateTrackedSample,
};
use windows::core::{Interface, Ref, implement};

use super::{Graphics, Route};
use crate::failure::{At, Outcome};
use crate::planes::Planes;
use crate::shared::Shared;

/// Together they take about so many bytes, but there are never fewer than what encoders need, and never more than what
/// helps.
const ROOM: usize = 136_000_000;
const FEWEST: usize = 4;
const MOST: usize = 8;

/// NV12, where the encoder looks for it.
#[derive(Debug)]
pub enum Picture {
    Texture(ID3D11Texture2D),
    Memory(Shared<IMFMediaBuffer>),
}

#[derive(Debug)]
pub struct Frames {
    pictures: Vec<Picture>,
    shelf: Arc<Shelf>,
}

#[derive(Debug)]
struct Shelf {
    /// The numbers of the pictures that nobody uses.
    free: Mutex<Vec<usize>>,
    returned: Condvar,
}

impl Frames {
    pub fn new(graphics: &Graphics, route: Route, size: (u32, u32)) -> Outcome<Self> {
        let length = Planes::length(size);
        let count = match route {
            Route::Card => (ROOM / length.max(1)).clamp(FEWEST, MOST),
            Route::Memory => FEWEST,
        };
        let make = |_| match route {
            Route::Card => {
                let uses = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
                graphics.texture(size, DXGI_FORMAT_NV12, uses).map(Picture::Texture)
            }
            Route::Memory => memory(length as u32).map(Picture::Memory).at("create a picture for the encoder"),
        };
        let pictures = (0..count).map(make).collect::<Outcome<Vec<_>>>()?;
        let shelf = Shelf { free: Mutex::new((0..count).collect()), returned: Condvar::new() };
        Ok(Self { pictures, shelf: Arc::new(shelf) })
    }

    /// The number of a picture that nobody uses. None if none comes back in time.
    pub fn take(&self, patience: Duration) -> Option<usize> {
        let waited = self.shelf.returned.wait_timeout_while(self.shelf.free(), patience, |free| free.is_empty());
        let (mut free, _) = waited.unwrap_or_else(PoisonError::into_inner);
        free.pop()
    }

    pub fn picture(&self, number: usize) -> &Picture {
        &self.pictures[number]
    }

    /// The picture for the encoder. It counts as free again as soon as everybody has let go of the result.
    pub fn sample(&self, number: usize, time: i64, duration: i64) -> Outcome<IMFSample> {
        let step = "wrap a picture";
        // SAFETY: All objects are new. The buffer refers to a texture that exists as long as it is needed.
        unsafe {
            let tracked = MFCreateTrackedSample().at(step)?;
            let sample: IMFSample = tracked.cast().at(step)?;
            // A new one each time: the sample only comes back when nobody has its buffer any more either.
            let buffer = match &self.pictures[number] {
                Picture::Memory(memory) => {
                    let length = memory.GetCurrentLength().at(step)?;
                    let buffer = MFCreateMediaBufferWrapper(&**memory, 0, length).at(step)?;
                    buffer.SetCurrentLength(length).at(step)?;
                    buffer
                }
                Picture::Texture(texture) => {
                    let buffer = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, texture, 0, false).at(step)?;
                    let length = buffer.cast::<IMF2DBuffer>().and_then(|plane| plane.GetContiguousLength()).at(step)?;
                    buffer.SetCurrentLength(length).at(step)?;
                    buffer
                }
            };
            sample.AddBuffer(&buffer).at(step)?;
            sample.SetSampleTime(time).at(step)?;
            sample.SetSampleDuration(duration).at(step)?;
            let end: IMFAsyncCallback = End { shelf: self.shelf.clone(), number }.into();
            tracked.SetAllocator(&end, None).at(step)?;
            Ok(sample)
        }
    }
}

fn memory(size: u32) -> windows::core::Result<Shared<IMFMediaBuffer>> {
    // SAFETY: Nobody else has this object yet, and all of its memory counts.
    unsafe {
        let buffer = MFCreateMemoryBuffer(size)?;
        buffer.SetCurrentLength(size)?;
        Ok(Shared::new(buffer))
    }
}

impl Shelf {
    fn free(&self) -> MutexGuard<'_, Vec<usize>> {
        self.free.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Hears that nobody uses a sample any more.
#[implement(IMFAsyncCallback)]
struct End {
    shelf: Arc<Shelf>,
    number: usize,
}

impl IMFAsyncCallback_Impl for End_Impl {
    fn GetParameters(&self, _flags: *mut u32, _queue: *mut u32) -> windows::core::Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Invoke(&self, _result: Ref<IMFAsyncResult>) -> windows::core::Result<()> {
        self.shelf.free().push(self.number);
        self.shelf.returned.notify_one();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::System;

    #[test]
    fn a_picture_in_memory_comes_back() -> Outcome<()> {
        let _system = System::start()?;
        let frames = Frames::new(&Graphics::new(None)?, Route::Memory, (64, 32))?;
        let taken: Vec<usize> = (0..FEWEST).map_while(|_| frames.take(Duration::ZERO)).collect();
        assert!(taken.len() == FEWEST && frames.take(Duration::ZERO).is_none());
        for _ in 0..3 {
            drop(frames.sample(taken[0], 0, 1)?);
            assert_eq!(frames.take(Duration::from_secs(5)), Some(taken[0]));
        }
        Ok(())
    }
}
