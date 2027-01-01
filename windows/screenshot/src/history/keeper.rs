//! The captures on the disk. Nothing of them stays in memory.

use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use screenshot_codec::{PngOptions, encode_png};
use screenshot_image::Image;
use screenshot_model::MarkDocument;
use screenshot_output::{Failure, Foreign, Shot, open_picture};
use screenshot_settings::{Settings, key};
use screenshot_store::{History, HistoryEntry, HistoryError};
use windows::core::GUID;

use super::{Capture, Kind, clock, excluded, names};
use crate::app::{App, Mailbox};
use crate::texts;

/// Of a PNG, from 1, the fastest, to 9, the smallest.
const EFFORT: u8 = 2;
/// The resolution of a PNG is counted in 72 points per inch, and everything here in 96.
const POINTS: f64 = 96.0 / 72.0;
const DAY: u64 = 24 * 60 * 60;
/// What every PNG begins with.
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1A\n";

/// Any thread may have one. All copies of it know the same.
#[derive(Debug, Clone)]
pub struct Keeper {
    history: History,
    shared: Arc<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    /// Captures that nobody wants to keep. Each is there for as long as its thumbnail.
    passing: Mutex<HashSet<String>>,
    /// Captures that wait until somebody reads what is written in them, the oldest first.
    unread: Mutex<VecDeque<String>>,
    /// The one that is being read.
    reading: Mutex<Option<String>>,
    /// Wakes up the thread with the windows, which is the only one that can have something read.
    mail: OnceLock<Mailbox>,
    /// The captures that the menu has shown last, in its order.
    offered: Mutex<Vec<String>>,
    /// When the history was cleaned last, in days since 1970.
    cleaned: Mutex<Option<u64>>,
}

/// A capture from the history: its pixels, and apart from them what was done to them.
#[derive(Debug)]
pub struct Stored {
    pub entry: HistoryEntry,
    pub shot: Shot,
    /// In points of the shot, always with a frame.
    pub marks: MarkDocument,
}

fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() / DAY)
}

fn png(shot: &Shot) -> Option<Vec<u8>> {
    let (width, height) = (shot.width as usize, shot.height as usize);
    let image = Image::new(&shot.pixels, width, height, width * 4).ok()?;
    let options = PngOptions { color_profile: None, pixels_per_point: shot.scale * POINTS, effort: EFFORT };
    encode_png(&image, None, &options).ok()
}

/// What was done to a capture, which is nothing at first. None when something was, and nobody can read it: it may cover
/// what was not meant to be seen.
fn marks(history: &History, entry: &HistoryEntry) -> Option<MarkDocument> {
    let stored = history.marks(&entry.id).and_then(|text| MarkDocument::from_json(&text).ok());
    let (width, height) = (f64::from(entry.width) / entry.scale, f64::from(entry.height) / entry.scale);
    let first = || (!entry.has_marks).then(|| MarkDocument::for_picture(width, height));
    stored.filter(|marks| marks.frame().is_some()).or_else(first)
}

impl Keeper {
    pub fn new(folder: PathBuf) -> Self {
        Self { history: History::new(folder), shared: Arc::default() }
    }

    // MARK: Keeping

    /// Writes a capture, which takes a while. Returns its identifier, or nothing if it was not kept. Somebody who wants no
    /// history still gets one, which is temporary: the thumbnail can open it in the editor.
    pub fn keep(&self, capture: &Capture<'_>, settings: &Settings) -> Option<String> {
        self.keep_with(capture, Some(capture.programs.to_vec()), settings)
    }

    /// The same for a capture that is in a file already, as a PNG, such as a long one. Nobody has its pixels in memory, so
    /// the shot has none and only says how many there are.
    pub fn keep_png(&self, file: &Path, capture: &Capture<'_>, settings: &Settings) -> Option<String> {
        let image = fs::read(file).ok().filter(|image| image.starts_with(SIGNATURE))?;
        self.store(&image, capture, Some(capture.programs.to_vec()), settings)
    }

    /// The same when somebody else knows the programs, or nobody does.
    pub(super) fn keep_with(
        &self,
        capture: &Capture<'_>,
        programs: Option<Vec<String>>,
        settings: &Settings,
    ) -> Option<String> {
        self.store(&png(capture.shot)?, capture, programs, settings)
    }

    fn store(
        &self,
        image: &[u8],
        capture: &Capture<'_>,
        programs: Option<Vec<String>>,
        settings: &Settings,
    ) -> Option<String> {
        let Capture { kind, shot, marks, style, source, preview, .. } = capture;
        let id = format!("{:?}", GUID::new().ok()?);
        let marks = marks.filter(|marks| !marks.is_empty()).map(|marks| {
            let (width, height) = (f64::from(shot.width) / shot.scale, f64::from(shot.height) / shot.scale);
            if marks.frame().is_some() { marks.to_json() } else { marks.placed(0.0, 0.0, width, height).to_json() }
        });
        let entry = HistoryEntry {
            id: id.clone(),
            date: SystemTime::now(),
            kind: kind.text().to_owned(),
            app_name: source.app.clone(),
            apps: programs,
            width: shot.width,
            height: shot.height,
            scale: shot.scale,
            is_shaped: shot.is_shaped,
            style: style.text().to_owned(),
            has_marks: marks.is_some(),
            text: None,
            is_temporary: is_unwanted(*kind, source.program.as_deref(), settings),
        };
        if entry.is_temporary {
            open(&self.shared.passing).insert(id.clone());
        }
        if self.add(&entry, image, marks.as_deref(), preview).is_err() {
            open(&self.shared.passing).remove(&id);
            return None;
        }
        if !entry.is_temporary && settings.get(&key::HISTORY_READS_TEXT) {
            open(&self.shared.unread).push_back(id.clone());
            self.wake();
        }
        Some(id)
    }

    /// A capture without a preview is better than none.
    fn add(&self, entry: &HistoryEntry, image: &[u8], marks: Option<&str>, preview: &[u8]) -> Result<(), HistoryError> {
        let preview = Some(preview).filter(|preview| !preview.is_empty());
        match self.history.add(entry, image, marks, preview) {
            Err(HistoryError::Invalid) if preview.is_some() => self.history.add(entry, image, marks, None),
            result => result,
        }
    }

    /// The thumbnail of a temporary capture is gone. All others stay.
    pub fn forget(&self, id: &str) {
        if open(&self.shared.passing).remove(id) {
            let (history, id) = (self.history.clone(), id.to_owned());
            // Somebody may have one of its files open, and then this waits.
            thread::spawn(move || history.remove(&[id]));
        }
    }

    /// Somebody works with the capture, whatever becomes of its thumbnail. From now on only cleaning removes it.
    pub fn hold(&self, id: &str) {
        open(&self.shared.passing).remove(id);
    }

    // MARK: Using

    /// Reads a capture, which takes a moment.
    pub fn load(&self, id: &str) -> Result<Stored, Failure> {
        let gone = || Failure { text: "history.gone", detail: "there is no such capture".into() };
        let entry = self.history.entry(id).ok_or_else(gone)?;
        let file = self.history.image(id).ok_or_else(gone)?;
        let damaged = |failure: Failure| Failure { text: "history.failed.image.note", detail: failure.detail };
        let picture = open_picture(Foreign::File(file)).map_err(damaged)?;
        let unreadable =
            || Failure { text: "history.failed.image.note", detail: "nobody can read what was done to it".into() };
        let marks = marks(&self.history, &entry).ok_or_else(unreadable)?;
        // A file with pixels does not know everything about them.
        let shot = Shot { scale: entry.scale, is_shaped: entry.is_shaped, ..picture };
        Ok(Stored { entry, shot, marks })
    }

    /// What is known about a capture without its pixels.
    pub fn outline(&self, id: &str) -> Option<(HistoryEntry, MarkDocument)> {
        let entry = self.history.entry(id)?;
        let marks = marks(&self.history, &entry)?;
        Some((entry, marks))
    }

    /// The last captures that are meant to stay, the newest first, as the menu names them.
    pub fn recent(&self, count: usize) -> Vec<String> {
        let entries = self.history.recent(count);
        *open(&self.shared.offered) = entries.iter().map(|entry| entry.id.clone()).collect();
        let title = |entry: &HistoryEntry| {
            let app = entry.app_name.as_deref().map(str::trim).filter(|app| !app.is_empty());
            names::title(app.unwrap_or_else(|| kind_name(&entry.kind)), &clock::short(entry.date))
        };
        entries.iter().map(title).collect()
    }

    /// The one that somebody has chosen from the menu. Newer ones may have come while it was open. Without a menu it is one
    /// of the last ones there are now.
    pub fn chosen(&self, index: usize) -> Option<String> {
        let offered = std::mem::take(&mut *open(&self.shared.offered));
        if !offered.is_empty() {
            return offered.into_iter().nth(index);
        }
        self.history.recent(index.checked_add(1)?).into_iter().nth(index).map(|entry| entry.id)
    }

    // MARK: Cleaning

    /// Deletes what is older or larger than the user wants.
    pub fn clean(&self, settings: &Settings) {
        *open(&self.shared.cleaned) = Some(today());
        let (days, gigabytes) = (settings.get(&key::HISTORY_DAYS), settings.get(&key::HISTORY_GIGABYTES));
        let history = self.history.clone();
        thread::spawn(move || history.clean(days, gigabytes));
    }

    /// The same, unless that was done today already.
    pub fn clean_once_a_day(&self, settings: &Settings) {
        if *open(&self.shared.cleaned) != Some(today()) {
            self.clean(settings);
        }
    }

    // MARK: Text

    /// From now on new captures can be read.
    pub fn connect(&self, mail: &Mailbox) {
        let _ = self.shared.mail.set(mail.clone());
    }

    fn wake(&self) {
        if let Some(mail) = self.shared.mail.get() {
            mail.run(App::read_next_capture);
        }
    }

    /// Takes the next capture that waits for its text. Nothing while another one is being read.
    pub fn next_unread(&self) -> Option<String> {
        let mut reading = open(&self.shared.reading);
        if reading.is_some() {
            return None;
        }
        *reading = open(&self.shared.unread).pop_front();
        reading.clone()
    }

    /// What is written in the capture that was being read. Nothing when nobody knows.
    pub fn finish_reading(&self, text: Option<&str>) {
        let id = open(&self.shared.reading).take();
        if let (Some(id), Some(text)) = (id, text.filter(|text| !text.trim().is_empty())) {
            // It may have been deleted meanwhile, and then there is nothing to do.
            let _ = self.history.set_text(&id, text);
        }
        self.wake();
    }

    /// The capture that was taken to be read has to wait a little longer.
    pub fn postpone_reading(&self) {
        if let Some(id) = open(&self.shared.reading).take() {
            open(&self.shared.unread).push_front(id);
        }
    }
}

/// What the menu calls a capture that belongs to no program.
fn kind_name(kind: &str) -> &'static str {
    let text = match kind {
        "window" => texts::HISTORY_KIND_WINDOW,
        "display" => texts::HISTORY_KIND_DISPLAY,
        "long" => texts::HISTORY_KIND_LONG,
        "imported" => texts::HISTORY_KIND_IMPORTED,
        _ => texts::HISTORY_KIND_SELECTION,
    };
    text.get()
}

/// The user wants no history, or nothing of this program in it. Images from elsewhere belong to no program.
fn is_unwanted(kind: Kind, program: Option<&str>, settings: &Settings) -> bool {
    let is_left_out = || excluded::contains(&settings.get(&key::HISTORY_EXCLUDED_APPS), program);
    !settings.get(&key::KEEPS_HISTORY) || (kind != Kind::Imported && is_left_out())
}

#[cfg(test)]
mod tests {
    use screenshot_model::{MarkArea, MarkStyle, MarkTool, mark_style};
    use screenshot_output::Source;
    use screenshot_settings::OutputStyle;

    use super::*;

    /// A history that vanishes with the test.
    struct Temporary {
        keeper: Keeper,
        folder: PathBuf,
    }

    impl Temporary {
        fn new() -> Self {
            let folder = std::env::temp_dir().join(format!("screenshot-keeper-{:?}", GUID::new().unwrap()));
            Self { keeper: Keeper::new(folder.clone()), folder }
        }

        fn keep(&self, kind: Kind, marks: Option<&MarkDocument>, settings: &Settings) -> Option<String> {
            let pixels = [30, 60, 90, 255].repeat(40 * 20);
            let shot = Shot { pixels, width: 40, height: 20, scale: 2.0, is_shaped: true };
            let source =
                Source { app: Some("Bank".into()), window: Some("Secret".into()), program: Some("bank.exe".into()) };
            let capture = Capture {
                kind,
                shot: &shot,
                marks,
                style: OutputStyle::Plain,
                source: &source,
                programs: &["bank.exe".into(), "mail.exe".into()],
                preview: b"no picture",
            };
            self.keeper.keep(&capture, settings)
        }

        fn entry(&self, id: &str) -> Option<HistoryEntry> {
            self.keeper.history.entry(id)
        }
    }

    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn style() -> MarkStyle {
        mark_style(MarkTool::Redaction)
    }

    #[test]
    fn writes_down_what_the_history_needs() {
        let temporary = Temporary::new();
        let id = temporary.keep(Kind::Window, None, &Settings::default()).unwrap();
        let entry = temporary.entry(&id).unwrap();
        assert_eq!(
            (entry.kind.as_str(), entry.style.as_str(), entry.app_name.as_deref()),
            ("window", "plain", Some("Bank"))
        );
        assert_eq!((entry.width, entry.height, entry.scale, entry.is_shaped), (40, 20, 2.0, true));
        assert_eq!(entry.apps.as_deref(), Some(&["bank.exe".to_owned(), "mail.exe".to_owned()][..]));
        assert!(!entry.has_marks && !entry.is_temporary && entry.text.is_none());
        let text = fs::read_to_string(temporary.folder.join(&id).join("entry.json")).unwrap();
        assert!(!text.contains("Secret"), "the title of the window is nobody's business");
        assert!(fs::read(temporary.keeper.history.image(&id).unwrap()).unwrap().starts_with(b"\x89PNG"));
        // What was no picture is left out, and the capture stays.
        assert_eq!(temporary.keeper.history.preview(&id), None);
    }

    #[test]
    fn marks_stay_apart_and_always_have_a_frame() {
        let temporary = Temporary::new();
        let mut document = MarkDocument::new();
        let id = temporary.keep(Kind::Selection, Some(&document), &Settings::default()).unwrap();
        assert!(!temporary.entry(&id).unwrap().has_marks);
        document.cover(&[MarkArea { x: 1.0, y: 1.0, width: 5.0, height: 5.0 }], &style());
        let id = temporary.keep(Kind::Selection, Some(&document), &Settings::default()).unwrap();
        let (entry, marks) = temporary.keeper.outline(&id).unwrap();
        let frame = marks.frame().unwrap();
        assert!(entry.has_marks && marks.marks().len() == 1 && (frame.width, frame.height) == (20.0, 10.0));
        // They cover something, so without them nobody gets the picture.
        let file = temporary.folder.join(&id).join("marks.json");
        for damage in [Some("{"), None] {
            damage.map_or_else(|| fs::remove_file(&file), |text| fs::write(&file, text)).unwrap();
            assert!(temporary.keeper.outline(&id).is_none());
        }
    }

    #[test]
    fn what_is_a_file_already_stays_as_it_is() {
        let temporary = Temporary::new();
        let file = temporary.folder.join("long");
        let image = [SIGNATURE, b"and everything else"].concat();
        fs::create_dir_all(&temporary.folder).unwrap();
        fs::write(&file, &image).unwrap();
        let shot = Shot { pixels: Vec::new(), width: 900, height: 30_000, scale: 1.5, is_shaped: false };
        let source = Source { app: Some("Browser".into()), window: None, program: None };
        let capture = Capture {
            kind: Kind::Long,
            shot: &shot,
            marks: None,
            style: OutputStyle::Plain,
            source: &source,
            programs: &[],
            preview: &[],
        };
        let id = temporary.keeper.keep_png(&file, &capture, &Settings::default()).unwrap();
        let entry = temporary.entry(&id).unwrap();
        assert_eq!((entry.kind.as_str(), entry.width, entry.height, entry.scale), ("long", 900, 30_000, 1.5));
        assert_eq!(fs::read(temporary.keeper.history.image(&id).unwrap()).unwrap(), image);
        fs::write(&file, "something else").unwrap();
        assert_eq!(temporary.keeper.keep_png(&file, &capture, &Settings::default()), None);
    }

    #[test]
    fn what_nobody_wants_to_keep_goes_with_its_thumbnail() {
        let temporary = Temporary::new();
        let mut settings = Settings::default();
        settings.set(&key::HISTORY_EXCLUDED_APPS, "Bank.exe".to_owned());
        let id = temporary.keep(Kind::Window, None, &settings).unwrap();
        assert!(temporary.entry(&id).unwrap().is_temporary);
        let imported = temporary.keep(Kind::Imported, None, &settings).unwrap();
        assert!(!temporary.entry(&imported).unwrap().is_temporary);
        settings = Settings::default();
        settings.set(&key::KEEPS_HISTORY, false);
        let held = temporary.keep(Kind::Imported, None, &settings).unwrap();
        assert!(temporary.entry(&held).unwrap().is_temporary);

        temporary.keeper.hold(&held);
        [&id, &imported, &held].into_iter().for_each(|id| temporary.keeper.forget(id));
        for _ in 0..200 {
            if temporary.entry(&id).is_none() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(temporary.entry(&id).is_none());
        assert!(temporary.entry(&imported).is_some() && temporary.entry(&held).is_some());
    }

    #[test]
    fn the_menu_means_what_it_has_shown() {
        let temporary = Temporary::new();
        let first = temporary.keep(Kind::Window, None, &Settings::default()).unwrap();
        thread::sleep(std::time::Duration::from_millis(30));
        let second = temporary.keep(Kind::Window, None, &Settings::default()).unwrap();
        let names = temporary.keeper.recent(10);
        assert!(names.len() == 2 && names[0].starts_with("Bank · "), "{names:?}");
        thread::sleep(std::time::Duration::from_millis(30));
        let third = temporary.keep(Kind::Window, None, &Settings::default()).unwrap();
        assert_eq!(temporary.keeper.chosen(1), Some(first));
        // Nobody has looked at a menu since then.
        assert_eq!(temporary.keeper.chosen(0), Some(third));
        assert_eq!(temporary.keeper.chosen(1), Some(second));
        assert_eq!(temporary.keeper.chosen(9), None);
    }

    #[test]
    fn captures_are_read_one_after_the_other() {
        let temporary = Temporary::new();
        let mut settings = Settings::default();
        temporary.keep(Kind::Window, None, &settings).unwrap();
        assert_eq!(temporary.keeper.next_unread(), None, "nobody wants to look for text");
        settings.set(&key::HISTORY_READS_TEXT, true);
        let first = temporary.keep(Kind::Window, None, &settings).unwrap();
        let second = temporary.keep(Kind::Window, None, &settings).unwrap();
        assert_eq!(temporary.keeper.next_unread().as_ref(), Some(&first));
        assert_eq!(temporary.keeper.next_unread(), None);
        temporary.keeper.postpone_reading();
        assert_eq!(temporary.keeper.next_unread().as_ref(), Some(&first));
        temporary.keeper.finish_reading(Some("Hello"));
        assert_eq!(temporary.entry(&first).unwrap().text.as_deref(), Some("Hello"));
        assert_eq!(temporary.keeper.next_unread().as_ref(), Some(&second));
        temporary.keeper.finish_reading(Some("  "));
        assert_eq!(temporary.entry(&second).unwrap().text, None);
        assert_eq!(temporary.keeper.next_unread(), None);
    }
}
