//! Takes the pictures of a camera, on a thread of its own, and makes them ready for the window.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use screenshot_media::clock::{MILLISECOND, SECOND};
use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL};
use windows::Win32::Media::MediaFoundation::{
    IMFMediaSource, IMFMediaType, IMFSample, IMFSourceReader, MF_LOW_LATENCY, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE,
    MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_YUV_MATRIX,
    MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MFCreateMediaType, MFCreateSourceReaderFromMediaSource, MFMediaType_Video,
    MFNominalRange_0_255, MFVideoFormat_NV12, MFVideoTransferMatrix_BT709,
};
use windows::core::{Error, Result};

use super::devices::{attributes, camera};
use super::picture::{Colors, Frame, Mode, ranked, square, stride};

const PICTURES: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const EVERYTHING: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
/// Between two pictures: a little less than a thirtieth of a second, because they never come at even distances.
const PAUSE: i64 = 28 * MILLISECOND;
/// Before it is tried again after an error.
const RECOVERY: Duration = Duration::from_secs(3);
/// More kinds of pictures no camera has.
const MOST_MODES: u32 = 1000;
/// While the window is busy with so many pictures, those that come are too late.
const MOST_WAITING: usize = 3;
/// How long a window has to keep its size before it is worth another kind of pictures, because those take a while to
/// begin.
const CALM: i64 = SECOND;
/// After so many pictures in a row that make no sense there is no hope for better ones.
const MOST_SENSELESS: u32 = 30;
/// How long a camera may take to end.
const FAREWELL: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub enum News {
    /// What the window shows: blue, green, red and 255 for each pixel of a square with this side.
    Picture(Vec<u8>, u32),
    /// There is no picture any more.
    Gone,
    /// The user does not let programs use it, or it does not work. Comes only once.
    Denied { is_forbidden: bool },
}

#[derive(Debug)]
struct State {
    /// What the window needs, in pixels.
    side: AtomicU32,
    is_mirrored: AtomicBool,
    is_over: AtomicBool,
}

/// The camera is on for as long as this is there.
#[derive(Debug)]
pub struct Feed {
    state: Arc<State>,
    news: Receiver<News>,
    thread: JoinHandle<()>,
}

impl Feed {
    /// An empty identifier stands for the camera that the system names first. `tell` is called whenever there are news.
    pub fn start(camera: String, side: u32, is_mirrored: bool, tell: impl Fn() + Send + 'static) -> Self {
        let state =
            Arc::new(State { side: side.into(), is_mirrored: is_mirrored.into(), is_over: AtomicBool::new(false) });
        let (outbox, news) = mpsc::sync_channel(MOST_WAITING);
        let watcher = Watcher { camera, state: state.clone(), outbox, tell };
        let thread = thread::spawn(move || watcher.run());
        Self { state, news, thread }
    }

    /// What the window needs from now on.
    pub fn change(&self, side: u32, is_mirrored: bool) {
        self.state.side.store(side, Ordering::Relaxed);
        self.state.is_mirrored.store(is_mirrored, Ordering::Relaxed);
    }

    pub fn next(&self) -> Option<News> {
        self.news.try_recv().ok()
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        // The light of the camera goes out with its next picture. One that does not deliver any holds up nobody.
        self.state.is_over.store(true, Ordering::Relaxed);
        let start = Instant::now();
        while !self.thread.is_finished() && start.elapsed() < FAREWELL {
            while self.next().is_some() {}
            thread::sleep(Duration::from_millis(5));
        }
    }
}

struct Watcher<F> {
    camera: String,
    state: Arc<State>,
    outbox: SyncSender<News>,
    tell: F,
}

/// Lets go of the camera, whatever happens.
struct Source(IMFMediaSource);

impl Drop for Source {
    fn drop(&mut self) {
        // SAFETY: Nobody uses it any more.
        let _ = unsafe { self.0.Shutdown() };
    }
}

impl<F: Fn()> Watcher<F> {
    fn run(self) {
        let mut was_denied = false;
        while !self.is_over() {
            // Comes back without an error when the window needs another kind of pictures.
            let Err(error) = self.watch() else { continue };
            self.say(News::Gone);
            if !was_denied {
                was_denied = true;
                self.say(News::Denied { is_forbidden: error.code() == E_ACCESSDENIED });
            }
            let start = Instant::now();
            while start.elapsed() < RECOVERY && !self.is_over() {
                thread::sleep(Duration::from_millis(50));
            }
        }
    }

    fn is_over(&self) -> bool {
        self.state.is_over.load(Ordering::Relaxed)
    }

    fn say(&self, news: News) {
        // Fails when the window is gone.
        let _ = self.outbox.send(news);
        (self.tell)();
    }

    fn watch(&self) -> Result<()> {
        let camera = camera(&self.camera)?.ok_or_else(|| Error::from(E_FAIL))?;
        // SAFETY: The source is shut down at the end, and everything else belongs to this function.
        let (_source, reader) = unsafe {
            let source = Source(camera.ActivateObject()?);
            let wishes = attributes()?;
            wishes.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            wishes.SetUINT32(&MF_LOW_LATENCY, 1)?;
            let reader = MFCreateSourceReaderFromMediaSource(&source.0, &wishes)?;
            reader.SetStreamSelection(EVERYTHING, false)?;
            reader.SetStreamSelection(PICTURES, true)?;
            (source, reader)
        };
        let modes = modes(&reader);
        let mut side = self.state.side.load(Ordering::Relaxed);
        let order = ranked(&modes, side);
        // Some are made in a way that the system cannot read.
        let works = order.iter().any(|index| set_mode(&reader, *index as u32).is_ok());
        if !works {
            return Err(E_FAIL.into());
        }
        let mut look = Look::of(&reader)?;
        let (mut last, mut changed, mut senseless) = (i64::MIN, i64::MIN, 0);
        while !self.is_over() {
            let (sample, time, has_changed) = read(&reader)?;
            if has_changed {
                look = Look::of(&reader)?;
            }
            let is_soon = (0..PAUSE).contains(&time.saturating_sub(last));
            let Some(sample) = sample.filter(|_| !is_soon) else { continue };
            last = time;
            let wanted = self.state.side.load(Ordering::Relaxed);
            if wanted != side {
                (side, changed) = (wanted, time);
            }
            let is_mirrored = self.state.is_mirrored.load(Ordering::Relaxed);
            let Some(pixels) = look.at(&sample, |frame| square(frame, side, is_mirrored))? else {
                senseless += 1;
                if senseless > MOST_SENSELESS {
                    return Err(E_FAIL.into());
                }
                continue;
            };
            senseless = 0;
            if self.outbox.try_send(News::Picture(pixels, side)).is_ok() {
                (self.tell)();
            }
            if changed != i64::MIN && time.saturating_sub(changed) > CALM {
                changed = i64::MIN;
                if ranked(&modes, side).first() != order.first() {
                    break;
                }
            }
        }
        Ok(())
    }
}

/// Everything that the camera can deliver.
fn modes(reader: &IMFSourceReader) -> Vec<Mode> {
    let mode = |index| {
        // SAFETY: Fails when there are no more.
        unsafe {
            let kind = reader.GetNativeMediaType(PICTURES, index).ok()?;
            let (width, height) = parts(kind.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0));
            let (count, seconds) = parts(kind.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
            Some(Mode { size: (width, height), rate: f64::from(count) / f64::from(seconds.max(1)) })
        }
    };
    (0..MOST_MODES).map_while(mode).collect()
}

/// Media Foundation keeps two numbers in one.
fn parts(pair: u64) -> (u32, u32) {
    ((pair >> 32) as u32, pair as u32)
}

/// The system decodes and converts whatever the camera has.
fn set_mode(reader: &IMFSourceReader, index: u32) -> Result<()> {
    // SAFETY: Nobody else has the new type yet.
    unsafe {
        // The camera has to know first, or the system might take large pictures and make them smaller.
        let native = reader.GetNativeMediaType(PICTURES, index)?;
        reader.SetCurrentMediaType(PICTURES, None, &native)?;
        let wanted: IMFMediaType = MFCreateMediaType()?;
        wanted.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        wanted.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        for key in [&MF_MT_FRAME_SIZE, &MF_MT_FRAME_RATE] {
            if let Ok(value) = native.GetUINT64(key) {
                wanted.SetUINT64(key, value)?;
            }
        }
        reader.SetCurrentMediaType(PICTURES, None, &wanted)
    }
}

/// The next picture if there is one, when it was taken, and whether the camera has another format from now on.
fn read(reader: &IMFSourceReader) -> Result<(Option<IMFSample>, i64, bool)> {
    let (mut flags, mut time, mut sample) = (0, 0, None);
    // SAFETY: Everything is written before it is used.
    unsafe { reader.ReadSample(PICTURES, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample))? };
    let has = |flag: i32| flags & flag as u32 != 0;
    if has(MF_SOURCE_READERF_ERROR.0) || has(MF_SOURCE_READERF_ENDOFSTREAM.0) {
        return Err(E_FAIL.into());
    }
    Ok((sample, time, has(MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0)))
}

/// How the pictures lie in memory.
#[derive(Debug, Clone, Copy)]
struct Look {
    size: (u32, u32),
    stride: usize,
    colors: Colors,
}

impl Look {
    fn of(reader: &IMFSourceReader) -> Result<Self> {
        // SAFETY: Only reads numbers.
        unsafe {
            let kind = reader.GetCurrentMediaType(PICTURES)?;
            let size = parts(kind.GetUINT64(&MF_MT_FRAME_SIZE)?);
            // Written as a number without a sign, although it may be less than 0. Pictures in this format never are
            // upside down.
            let stride = kind.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(size.0, |stride| (stride as i32).unsigned_abs());
            let matrix = kind.GetUINT32(&MF_MT_YUV_MATRIX).ok();
            let is_new = matrix.map_or(size.1 >= 720, |matrix| matrix == MFVideoTransferMatrix_BT709.0 as u32);
            let range = kind.GetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE).unwrap_or(0);
            let colors = Colors { is_new, is_full: range == MFNominalRange_0_255.0 as u32 };
            Ok(Self { size, stride: stride.max(size.0) as usize, colors })
        }
    }

    fn at<T>(&self, sample: &IMFSample, look: impl FnOnce(&Frame<'_>) -> T) -> Result<T> {
        let (mut bytes, mut length) = (std::ptr::null_mut(), 0);
        // SAFETY: Between both calls the memory does not change, and it has as many bytes as it says.
        unsafe {
            let buffer = sample.ConvertToContiguousBuffer()?;
            buffer.Lock(&mut bytes, None, Some(&mut length))?;
            let bytes = if length > 0 { std::slice::from_raw_parts(bytes, length as usize) } else { &[] };
            let stride = stride(self.stride, self.size, bytes.len());
            let result = look(&Frame { bytes, size: self.size, stride, colors: self.colors });
            buffer.Unlock()?;
            Ok(result)
        }
    }
}
