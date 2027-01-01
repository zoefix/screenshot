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
use screenshot_output::{Foreign, Order, Shot, Style, open_picture};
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
    // A Mac writes down the colors of its screen, and only the encoder can turn them into others. Without it they are a
    // little off, which is better than no image.
    if reader.info().icc_profile.is_some()
        && let Ok(shot) = open_picture(Foreign::File(history.image(&entry.id)?))
    {
        return Some(Shot { scale: entry.scale, is_shaped: entry.is_shaped, ..shot });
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
            while let Ok(mut change) = changes.recv() {
                let mut done = 1;
                // Each of them says everything, so only the newest of those that wait already has to be written.
                while let Ok(newer) = changes.try_recv() {
                    change = newer;
                    done += 1;
                }
                let result = write(&history, &change);
                known.has_failed.store(result.is_none(), Ordering::Relaxed);
                let mut count = known.count.lock().unwrap_or_else(PoisonError::into_inner);
                *count -= done;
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// One capture was written by the app for the Mac, and one by the app for Windows. The Mac tries the same.
    #[test]
    fn opens_what_both_apps_have_written() {
        let history = History::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/fixtures/history"));
        let entries = history.entries();
        for (kind, app, size, count) in [("window", "Notes", (200, 100), 1), ("selection", "Screenshot", (308, 151), 2)]
        {
            let entry = entries.iter().find(|entry| entry.kind == kind).expect(kind);
            assert_eq!((entry.app_name.as_deref(), entry.width, entry.height), (Some(app), size.0, size.1));
            assert!(entry.has_marks && history.preview(&entry.id).is_some());
            let shot = open(&history, entry).expect(kind);
            assert_eq!((shot.width, shot.height, shot.scale), (size.0, size.1, 2.0));
            let text = history.marks(&entry.id).expect(kind);
            let mut marks = MarkDocument::from_json(&text).expect(kind);
            assert_eq!(marks.marks().len(), count);
            let done = finished(&shot, &mut marks).expect(kind);
            assert_eq!((done.width, done.height), size);
            if app == "Notes" {
                // Somebody has drawn a green box on a red picture.
                let at = |x: usize, y: usize| &done.pixels[(y * 200 + x) * 4..][..3];
                assert!(at(60, 40) == [0, 255, 0] && at(5, 5)[2] > 240 && at(5, 5)[1] < 60);
            }
        }
    }
}
