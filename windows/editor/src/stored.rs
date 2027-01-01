//! Captures of the history: how they are opened, and how changes get back.

use std::fs::File;
use std::io::BufReader;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use screenshot_codec::{PngOptions, encode_png};
use screenshot_image::Image;
use screenshot_model::MarkDocument;
use screenshot_output::{Order, Shot, Style};
use screenshot_store::{History, HistoryEntry};

use crate::finish::finished;

/// How large the image in the history is at most, in pixels.
const PREVIEW: (u32, u32) = (640, 640);
/// More than any image that this app has written.
const MOST_PIXELS: u64 = 400_000_000;

/// The picture of a capture as it was. Nothing when it is gone or broken.
pub fn open(history: &History, entry: &HistoryEntry) -> Option<Shot> {
    let file = BufReader::new(File::open(history.image(&entry.id)?).ok()?);
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width, reader.info().height);
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return None;
    }
    let mut bytes = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut bytes).ok()?;
    bytes.truncate(info.buffer_size());
    let pixels = match info.color_type {
        png::ColorType::Rgba => bytes.chunks_exact(4).flat_map(premultiplied).collect(),
        png::ColorType::GrayscaleAlpha => {
            bytes.chunks_exact(2).flat_map(|pixel| premultiplied(&[pixel[0], pixel[0], pixel[0], pixel[1]])).collect()
        }
        _ => return None,
    };
    Some(Shot { pixels, width, height, scale: entry.scale, is_shaped: entry.is_shaped })
}

/// BGRA, as it is drawn.
fn premultiplied(pixel: &[u8]) -> [u8; 4] {
    let alpha = u32::from(pixel[3]);
    let part = |value: u8| ((u32::from(value) * alpha + 127) / 255) as u8;
    [part(pixel[2]), part(pixel[1]), part(pixel[0]), pixel[3]]
}

/// Everything that is needed to write down what somebody has done.
pub(crate) struct Change {
    pub entry: HistoryEntry,
    pub original: Arc<Shot>,
    pub marks: Option<String>,
    pub document: String,
    pub style: Style,
}

#[derive(Debug, Default)]
struct Waiting {
    /// Changes that are not written yet.
    count: Mutex<usize>,
    is_done: Condvar,
    has_failed: AtomicBool,
}

/// Writes changes, one after the other, so that nothing older comes last. Nobody has to wait for it but those who want to
/// do something with what was written.
#[derive(Debug, Clone)]
pub struct Saver {
    sender: Sender<Change>,
    waiting: Arc<Waiting>,
}

impl Saver {
    pub(crate) fn new(history: History) -> Self {
        let (sender, changes) = mpsc::channel::<Change>();
        let waiting = Arc::new(Waiting::default());
        let known = Arc::clone(&waiting);
        thread::spawn(move || {
            for change in changes {
                let result = write(&history, &change);
                known.has_failed.store(result.is_none(), Ordering::Relaxed);
                let mut count = known.count.lock().unwrap_or_else(PoisonError::into_inner);
                *count -= 1;
                known.is_done.notify_all();
            }
        });
        Self { sender, waiting }
    }

    pub(crate) fn save(&self, change: Change) {
        *self.waiting.count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        if self.sender.send(change).is_err() {
            *self.waiting.count.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
            self.waiting.has_failed.store(true, Ordering::Relaxed);
        }
    }

    /// Waits until everything is written. Returns false when the last change was not.
    pub fn finish(&self) -> bool {
        let count = self.waiting.count.lock().unwrap_or_else(PoisonError::into_inner);
        let wait = self.waiting.is_done.wait_while(count, |count| *count > 0);
        drop(wait.unwrap_or_else(PoisonError::into_inner));
        !self.has_failed()
    }

    pub fn has_failed(&self) -> bool {
        self.waiting.has_failed.load(Ordering::Relaxed)
    }
}

fn write(history: &History, change: &Change) -> Option<()> {
    let preview = preview(change).unwrap_or_default();
    let preview = (!preview.is_empty()).then_some(preview.as_slice());
    history.update(&change.entry, change.marks.as_deref(), preview).ok()
}

/// The finished image in small.
fn preview(change: &Change) -> Option<Vec<u8>> {
    let mut document = MarkDocument::from_json(&change.document).ok()?;
    let shot = finished(&change.original, &mut document).ok()?;
    let order = Order { style: change.style.clone(), for_clipboard: false, file: None, thumbnail: Some(PREVIEW) };
    let small = screenshot_output::finish(shot, &order).ok()?.thumbnail?;
    let (width, height) = (small.width as usize, small.height as usize);
    let image = Image::new(&small.pixels, width, height, width * 4).ok()?;
    encode_png(&image, None, &PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 3 }).ok()
}
