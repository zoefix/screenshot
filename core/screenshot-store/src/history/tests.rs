use std::sync::atomic::{AtomicU32, Ordering};
use std::time::UNIX_EPOCH;
use std::{env, process, thread};

use super::cleaning::Limits;
use super::*;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nsmall";
const JPEG: &[u8] = b"\xFF\xD8\xFF\xE0small";

/// A history that vanishes with the test.
struct Temporary {
    history: History,
    /// The date of capture 0. The others follow a day after each other.
    first: SystemTime,
}

impl Temporary {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("screenshot-history-{}-{number}", process::id()));
        Self { history: History::new(root), first: UNIX_EPOCH + Duration::from_millis(1_798_554_036_250) }
    }

    fn entry(&self, number: u32) -> HistoryEntry {
        HistoryEntry {
            id: id(number),
            date: self.first + DAY * number,
            kind: "window".into(),
            app_name: Some("Safari".into()),
            apps: Some(vec!["com.apple.Safari".into(), "com.apple.Notes".into()]),
            width: 1280,
            height: 720,
            scale: 2.0,
            is_shaped: true,
            style: "transparent".into(),
            has_marks: false,
            text: None,
            is_temporary: false,
        }
    }

    /// Adds captures with these numbers, 1000 bytes of image each.
    fn with(numbers: impl IntoIterator<Item = u32>) -> Self {
        let temporary = Self::new();
        for number in numbers {
            temporary.history.add(&temporary.entry(number), &[1; 1000], None, None).unwrap();
        }
        temporary
    }

    fn path(&self, name: &str) -> PathBuf {
        self.history.root.join(name)
    }

    /// The names of everything that is there, whatever it is.
    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.history.root).unwrap();
        let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    fn numbers(&self) -> Vec<u32> {
        numbers(&self.history.entries())
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.history.root);
    }
}

fn id(number: u32) -> String {
    format!("0A1B2C3D-0000-4000-8000-{number:012X}")
}

fn numbers(entries: &[HistoryEntry]) -> Vec<u32> {
    entries.iter().map(|entry| u32::from_str_radix(&entry.id[24..], 16).unwrap()).collect()
}

#[test]
fn keeps_everything_about_a_capture() {
    let temporary = Temporary::new();
    let (history, entry) = (&temporary.history, temporary.entry(7));
    history.add(&entry, b"pixels", Some("{\"marks\":[]}"), Some(PNG)).unwrap();
    let kept = HistoryEntry { has_marks: true, ..entry };
    assert_eq!(history.entry(&kept.id), Some(kept.clone()));
    assert_eq!(history.entries(), std::slice::from_ref(&kept));
    assert_eq!(fs::read(history.image(&kept.id).unwrap()).unwrap(), b"pixels");
    assert_eq!(history.marks(&kept.id).unwrap(), "{\"marks\":[]}");
    let preview = history.preview(&kept.id).unwrap();
    assert!(preview.ends_with("preview.png"));
    assert_eq!(fs::read(preview).unwrap(), PNG);
    assert_eq!(temporary.names(), [kept.id]);
}

/// Apps on other platforms read the same files.
#[test]
fn descriptions_have_a_fixed_form() {
    let temporary = Temporary::new();
    let entry = HistoryEntry { text: Some("Hi".into()), ..temporary.entry(1) };
    temporary.history.add(&entry, b"", None, None).unwrap();
    let text = fs::read_to_string(temporary.path(&entry.id).join("entry.json")).unwrap();
    let expected = format!(
        "{{\"id\":\"{}\",\"date\":\"2026-12-30T14:20:36.250Z\",\"kind\":\"window\",\"appName\":\"Safari\",\
         \"apps\":[\"com.apple.Safari\",\"com.apple.Notes\"],\"width\":1280,\"height\":720,\"scale\":2.0,\"isShaped\":true,\"style\":\"transparent\",\"hasMarks\":false,\
         \"text\":\"Hi\",\"isTemporary\":false}}",
        entry.id
    );
    assert_eq!(text, expected);

    let least = "{\"id\":\"anything\",\"date\":\"2026-12-30T14:20:36Z\",\"kind\":\"later\",\"width\":1,\"height\":2,\
                 \"scale\":1,\"style\":\"new\",\"unknown\":[1,2]}";
    fs::write(temporary.path(&entry.id).join("entry.json"), least).unwrap();
    let entry = temporary.history.entry(&entry.id).unwrap();
    assert_eq!((entry.id.as_str(), entry.kind.as_str(), entry.app_name), (id(1).as_str(), "later", None));
    assert_eq!(entry.apps, None, "nobody knows");
}

#[test]
fn lists_the_newest_first() {
    let temporary = Temporary::with([2, 5, 1, 4, 3]);
    assert_eq!(temporary.numbers(), [5, 4, 3, 2, 1]);
}

#[test]
fn many_captures_keep_their_order() {
    let temporary = Temporary::with(0..700);
    assert_eq!(temporary.numbers(), (0..700).rev().collect::<Vec<_>>());
}

#[test]
fn the_last_ones_come_without_temporary_ones() {
    let temporary = Temporary::with(1..=3);
    let passing = HistoryEntry { is_temporary: true, ..temporary.entry(4) };
    temporary.history.add(&passing, b"", None, None).unwrap();
    assert_eq!(numbers(&temporary.history.recent(2)), [3, 2]);
    assert_eq!(numbers(&temporary.history.recent(9)), [3, 2, 1]);
    assert_eq!(temporary.numbers(), [4, 3, 2, 1]);
}

#[test]
fn ignores_what_is_broken_or_from_somewhere_else() {
    let temporary = Temporary::with([1]);
    let captured = fs::read(temporary.path(&id(1)).join("entry.json")).unwrap();
    for name in ["Safari", "0A1B2C3D-0000-4000-8000-00000000000g", &id(0xABCDEF).to_lowercase(), ".hidden"] {
        fs::create_dir(temporary.path(name)).unwrap();
        fs::write(temporary.path(name).join("entry.json"), &captured).unwrap();
    }
    fs::write(temporary.path(&id(2)), b"a file").unwrap();
    let sound = String::from_utf8(captured).unwrap();
    let broken = [
        String::new(),
        "{}".into(),
        sound.replace("2026-12-30T", "yesterday"),
        sound.replace("1280", "0"),
        sound.replace("720", "2000000"),
        sound.replace("2.0", "0"),
        sound.replace("\"Safari\"", "1"),
        sound + "}",
    ];
    for (number, text) in (10..).zip(broken) {
        fs::create_dir(temporary.path(&id(number))).unwrap();
        fs::write(temporary.path(&id(number)).join("entry.json"), &text).unwrap();
        assert_eq!(temporary.history.entry(&id(number)), None, "{text}");
    }
    fs::create_dir(temporary.path(&id(8))).unwrap();
    assert_eq!(temporary.numbers(), [1]);
    assert_eq!(numbers(&temporary.history.recent(10)), [1]);
}

#[test]
fn identifiers_never_lead_anywhere_else() {
    let temporary = Temporary::with([1]);
    let (history, long) = (&temporary.history, id(1) + "/..");
    for bad in ["", ".", "..", "/", "../../etc", &long, &id(1)[1..], "0A1B2C3D-0000-4000-8000-0000000000\u{e9}"] {
        assert_eq!(history.entry(bad), None, "{bad}");
        assert_eq!(history.image(bad), None, "{bad}");
        assert_eq!(history.preview(bad), None, "{bad}");
        assert_eq!(history.marks(bad), None, "{bad}");
        assert_eq!(history.set_text(bad, "text"), Err(HistoryError::Invalid), "{bad}");
        let entry = HistoryEntry { id: bad.to_owned(), ..temporary.entry(1) };
        assert_eq!(history.add(&entry, b"", None, None), Err(HistoryError::Invalid), "{bad}");
        assert_eq!(history.update(&entry, None, None), Err(HistoryError::Invalid), "{bad}");
        assert_eq!(history.remove(&[id(1), bad.to_owned()]), Err(HistoryError::Invalid), "{bad}");
    }
    assert_eq!(temporary.names(), [id(1)]);
    // Lowercase means the same.
    assert_eq!(history.entry(&id(1).to_lowercase()).unwrap().id, id(1));
}

#[test]
fn a_capture_is_kept_completely_or_not_at_all() {
    let temporary = Temporary::with([1]);
    let (history, entry) = (&temporary.history, temporary.entry(1));
    assert!(history.add(&entry, b"other", None, None).is_err(), "it never takes the place of another one");
    assert_eq!(fs::read(history.image(&entry.id).unwrap()).unwrap(), [1; 1000]);
    assert_eq!(history.add(&temporary.entry(2), b"", None, Some(b"GIF89a")), Err(HistoryError::Invalid));
    let empty = HistoryEntry { width: 0, ..temporary.entry(3) };
    assert_eq!(history.add(&empty, b"", None, None), Err(HistoryError::Invalid));
    assert_eq!(temporary.names(), [id(1)]);
}

#[test]
fn changes_what_was_done_to_a_capture() {
    let temporary = Temporary::new();
    let (history, entry) = (&temporary.history, temporary.entry(1));
    history.add(&entry, b"pixels", None, Some(PNG)).unwrap();

    let entry = HistoryEntry { style: "plain".into(), ..entry };
    history.update(&entry, Some("marks"), None).unwrap();
    assert_eq!(history.entry(&entry.id), Some(HistoryEntry { has_marks: true, ..entry.clone() }));
    assert_eq!(history.marks(&entry.id).unwrap(), "marks");
    assert!(history.preview(&entry.id).unwrap().ends_with("preview.png"), "without a new one the old one stays");

    history.update(&entry, None, Some(JPEG)).unwrap();
    assert_eq!(history.entry(&entry.id), Some(entry.clone()));
    assert_eq!(history.marks(&entry.id), None);
    assert!(history.preview(&entry.id).unwrap().ends_with("preview.jpg"));
    assert!(!temporary.path(&entry.id).join("preview.png").exists());
    assert_eq!(fs::read(history.image(&entry.id).unwrap()).unwrap(), b"pixels");
    assert_eq!(fs::read_dir(temporary.path(&entry.id)).unwrap().count(), 3, "nothing temporary is left");

    assert_eq!(history.update(&temporary.entry(2), None, None), Err(HistoryError::Missing));
    assert_eq!(temporary.names(), [id(1)], "a deleted capture does not come back");
}

#[test]
fn a_recognized_text_is_not_lost() {
    let temporary = Temporary::with([1]);
    let (history, before) = (&temporary.history, temporary.entry(1));
    history.set_text(&before.id, "Hello").unwrap();
    // The editor had read the entry earlier.
    history.update(&before, Some("marks"), None).unwrap();
    let entry = history.entry(&before.id).unwrap();
    assert_eq!((entry.text.as_deref(), entry.has_marks), (Some("Hello"), true));
    history.set_text(&before.id, &"\u{5716}".repeat(50_000)).unwrap();
    assert_eq!(history.entry(&before.id).unwrap().text.unwrap().len(), 64 * 1024 / 3 * 3);
    assert_eq!(history.marks(&before.id).unwrap(), "marks");
    assert_eq!(history.set_text(&id(2), "Hello"), Err(HistoryError::Missing));
}

#[test]
fn deletes_some_or_all() {
    let temporary = Temporary::with(1..=5);
    let history = &temporary.history;
    history.remove(&[id(2), id(9), id(4)]).unwrap();
    assert_eq!(temporary.numbers(), [5, 3, 1]);
    assert_eq!(history.size(), 3 * history_size(&temporary, 1));
    fs::write(temporary.path(&id(3)).join("entry.json"), "broken").unwrap();
    fs::create_dir(temporary.path("Not mine")).unwrap();
    history.remove_all().unwrap();
    assert_eq!(temporary.names(), ["Not mine"]);
    assert_eq!(history.size(), 0);
}

fn history_size(temporary: &Temporary, number: u32) -> u64 {
    files::size(&temporary.path(&id(number)))
}

#[test]
fn a_history_that_is_not_there_is_empty() {
    let temporary = Temporary::new();
    let history = &temporary.history;
    assert_eq!((history.entries().len(), history.recent(3).len(), history.size()), (0, 0, 0));
    assert_eq!(history.clean(1, 1), 0);
    history.remove_all().unwrap();
    history.remove(&[id(1)]).unwrap();
}

#[test]
fn old_captures_go() {
    let temporary = Temporary::with(0..10);
    let (history, now) = (&temporary.history, temporary.first + DAY * 9);
    let limits = Limits { age: Some(DAY * 7), size: None };
    assert_eq!(history.outdated_at(limits, now).len(), 2);
    assert_eq!(history.clean_at(limits, now), 2);
    assert_eq!(temporary.numbers(), [9, 8, 7, 6, 5, 4, 3, 2]);
    assert_eq!(history.clean_at(limits, now), 0);
    // The clock was wrong when these were taken, or it is now.
    assert_eq!(history.clean_at(limits, temporary.first - DAY * 400), 0);
    assert_eq!(history.clean_at(Limits::default(), now + DAY * 4000), 0);
}

#[test]
fn the_oldest_captures_make_room() {
    let temporary = Temporary::with(0..10);
    let (history, one) = (&temporary.history, history_size(&temporary, 1));
    let limits = |size: u64| Limits { age: None, size: Some(size) };
    let now = temporary.first + DAY * 20;
    assert_eq!(history.clean_at(limits(10 * one), now), 0);
    assert_eq!(history.clean_at(limits(4 * one + one / 2), now), 6);
    assert_eq!(temporary.numbers(), [9, 8, 7, 6]);
    // The newest one stays, whatever its size.
    assert_eq!(history.clean_at(limits(1), now), 3);
    assert_eq!(temporary.numbers(), [9]);
    // But not whatever its age.
    assert_eq!(history.clean_at(Limits { age: Some(DAY), size: Some(1) }, now), 1);
    assert_eq!(temporary.names(), [""; 0]);
}

#[test]
fn says_what_would_go() {
    let temporary = Temporary::new();
    let history = &temporary.history;
    let recently = HistoryEntry { date: SystemTime::now(), ..temporary.entry(1) };
    let long_ago = HistoryEntry { date: SystemTime::now() - DAY * 40, ..temporary.entry(2) };
    let passing = HistoryEntry { is_temporary: true, ..long_ago.clone() };
    for entry in [recently, long_ago, HistoryEntry { id: id(3), ..passing }] {
        history.add(&entry, b"", None, None).unwrap();
    }
    assert_eq!(history.outdated(30, 1), [id(2)]);
    assert_eq!(history.outdated(90, 1), [""; 0]);
    assert_eq!(history.outdated(0, 0), [""; 0]);
    assert_eq!(history.clean(30, 0), 1, "the temporary one was written just now");
    assert_eq!(temporary.names(), [id(1), id(3)]);
}

#[test]
fn temporary_captures_go_after_a_day() {
    let temporary = Temporary::with([1]);
    let (history, now) = (&temporary.history, SystemTime::now());
    let entry = HistoryEntry { date: now, is_temporary: true, ..temporary.entry(2) };
    history.add(&entry, b"", None, None).unwrap();
    let unlimited = Limits::default();
    assert_eq!(history.clean_at(unlimited, now + DAY / 2), 0);
    assert_eq!(history.clean_at(unlimited, now + DAY * 2), 1);
    assert_eq!(temporary.names(), [id(1)]);
}

#[test]
fn unfinished_captures_go_after_a_day() {
    let temporary = Temporary::with([1]);
    let (history, now) = (&temporary.history, SystemTime::now());
    let unfinished = files::temporary(&temporary.path(&id(2)));
    fs::create_dir(&unfinished).unwrap();
    fs::write(unfinished.join("image.png"), b"half").unwrap();
    fs::create_dir(temporary.path("Not mine")).unwrap();
    history.clean_at(Limits::default(), now + DAY / 2);
    history.remove_all().unwrap();
    assert!(unfinished.exists(), "somebody may still be writing it");
    assert_eq!(history.clean_at(Limits::default(), now + DAY * 2), 0, "it was no capture yet");
    assert_eq!(temporary.names(), ["Not mine"]);
}

#[cfg(unix)]
#[test]
fn only_the_user_can_look_into_the_folders() {
    use std::os::unix::fs::PermissionsExt;
    let temporary = Temporary::with([1]);
    for folder in [temporary.history.root.clone(), temporary.path(&id(1))] {
        assert_eq!(fs::metadata(folder).unwrap().permissions().mode() & 0o777, 0o700);
    }
}

#[cfg(unix)]
#[test]
fn links_are_never_followed() {
    use std::os::unix::fs::symlink;
    let (temporary, other) = (Temporary::with([1]), Temporary::with([2, 3]));
    symlink(other.path(&id(2)), temporary.path(&id(2))).unwrap();
    symlink(&other.history.root, files::temporary(&temporary.path(&id(4)))).unwrap();
    let marks = other.path("marks");
    fs::write(&marks, "secret").unwrap();
    symlink(&marks, temporary.path(&id(1)).join("marks.json")).unwrap();

    let history = &temporary.history;
    assert_eq!(temporary.numbers(), [1]);
    assert_eq!(history.entry(&id(2)), None);
    assert_eq!(history.image(&id(2)), None);
    assert_eq!(history.marks(&id(1)), None);
    assert_eq!(history.set_text(&id(2), "text"), Err(HistoryError::Missing));
    history.update(&temporary.entry(1), Some("own"), None).unwrap();
    assert_eq!(fs::read_to_string(&marks).unwrap(), "secret");
    history.remove(&[id(1), id(2)]).unwrap();
    history.remove_all().unwrap();
    history.clean_at(Limits { age: Some(DAY), size: Some(0) }, SystemTime::now() + DAY * 9000);
    assert_eq!(other.numbers(), [3, 2]);
}

#[test]
fn several_can_work_at_the_same_time() {
    let temporary = Temporary::with(0..40);
    let history = &temporary.history;
    thread::scope(|scope| {
        for part in 1..=4 {
            let entries: Vec<_> = (0..25).map(|number| temporary.entry(part * 100 + number)).collect();
            scope.spawn(move || {
                for entry in &entries {
                    history.add(entry, &[2; 100], Some("marks"), Some(PNG)).unwrap();
                    history.update(entry, None, Some(JPEG)).unwrap();
                }
            });
        }
        // Two delete the same ones.
        for _ in 0..2 {
            scope.spawn(|| (0..40).for_each(|number| history.remove(&[id(number)]).unwrap()));
        }
        // Windows does not let go of a file while somebody reads it.
        #[cfg(unix)]
        scope.spawn(|| {
            for _ in 0..20 {
                assert!(history.entries().iter().all(|entry| (entry.width, entry.height) == (1280, 720)));
            }
        });
    });
    assert_eq!(temporary.numbers().len(), 100);
    assert_eq!(temporary.names().len(), 100, "nothing temporary is left");
}

#[test]
fn logs_say_nothing_about_the_content() {
    let entry = HistoryEntry { text: Some("secret".into()), ..Temporary::new().entry(1) };
    let text = format!("{entry:?}");
    assert!(text.contains(&entry.id) && !text.contains("secret") && !text.contains("Safari"));
}
