//! Where images go: their names, their folders, and files that are there as a whole or not at all.

use std::fs::{self, File};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use screenshot_settings::{Settings, key};
use screenshot_store::{FileNameContext, render_file_name};

use crate::{Failure, FileOrder, Source, Surroundings, limits, native};

/// So many files with the same name but for a number are enough.
const MOST_NUMBERS: u32 = 9999;

/// What the names of files begin with that are not complete yet.
const TEMPORARY: &str = "Screenshot-";

/// Year, month and day, and hour, minute and second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub date: [u16; 3],
    pub time: [u16; 3],
}

/// Where the next image goes: a name that no other file has, in a folder that is there afterwards.
pub fn destination(
    settings: &Settings,
    surroundings: &Surroundings,
    source: &Source,
    size: (u32, u32),
) -> Result<FileOrder, Failure> {
    let (format, quality) = (settings.get(&key::FORMAT), settings.get(&key::QUALITY));
    let folder = folder(settings, surroundings, source)?;
    let name = file_name(settings, surroundings, source, size);
    let path = fs::create_dir_all(&folder)
        .and_then(|()| free(&folder.join(format!("{name}.{}", format.extension()))))
        .map_err(unsaved)?;
    Ok(FileOrder { path, format, quality })
}

/// The name of the next file, without an extension. Another file may have it already.
pub fn file_name(settings: &Settings, surroundings: &Surroundings, source: &Source, size: (u32, u32)) -> String {
    let own = settings.get(&key::FILE_NAME);
    name(if own.is_empty() { &surroundings.file_name } else { &own }, source, size, native::now())
}

fn name(template: &str, source: &Source, (width, height): (u32, u32), now: Moment) -> String {
    let ([year, month, day], [hour, minute, second]) = (now.date, now.time);
    let context = FileNameContext {
        date: format!("{year:04}-{month:02}-{day:02}"),
        time: format!("{hour:02}.{minute:02}.{second:02}"),
        app: source.app.clone(),
        window: source.window.clone(),
        width,
        height,
        number: 1,
    };
    render_file_name(template, &context)
}

fn folder(settings: &Settings, surroundings: &Surroundings, source: &Source) -> Result<PathBuf, Failure> {
    let own = settings.get(&key::SAVE_FOLDER);
    let mut folder = if own.is_empty() { surroundings.save_folder.clone() } else { PathBuf::from(own) };
    if !folder.is_absolute() {
        // It would depend on how the program was started.
        return Err(unsaved(io::Error::new(ErrorKind::InvalidInput, "the folder has no complete path")));
    }
    let app = source.app.as_deref().filter(|app| !app.trim().is_empty());
    if let Some(app) = app.filter(|_| settings.get(&key::FOLDER_PER_APP)) {
        let context = FileNameContext { app: Some(app.to_owned()), ..FileNameContext::default() };
        folder.push(render_file_name("{app}", &context));
    }
    Ok(folder)
}

/// The same path, or the first one with a number that no file has.
fn free(path: &Path) -> io::Result<PathBuf> {
    for number in 1..=MOST_NUMBERS {
        let path = numbered(path, number);
        match fs::symlink_metadata(&path) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn numbered(path: &Path, number: u32) -> PathBuf {
    if number == 1 {
        return path.to_owned();
    }
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!(" {number}"));
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    path.with_file_name(name)
}

/// What to tell the user when a file could not be written.
pub fn unsaved(error: io::Error) -> Failure {
    let text = match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "error.save.space",
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => "error.save.permission",
        _ => "error.save.other",
    };
    Failure { text, detail: error.to_string() }
}

/// Writes a file under another name first, so that nobody ever finds half of it. If a file has taken the path
/// meanwhile, this one gets a number. Returns where it is.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let new = path.with_file_name(format!("{TEMPORARY}{:016x}.tmp", random()));
    let result = create(&new, bytes).and_then(|()| settle(&new, path));
    if result.is_err() {
        let _ = fs::remove_file(&new);
    }
    result
}

/// Whether the name is that of a file which was never completed: the program came to a sudden end.
pub fn is_leftover(name: &str) -> bool {
    let number = name.strip_prefix(TEMPORARY).and_then(|rest| rest.strip_suffix(".tmp"));
    number.is_some_and(|number| number.len() == 16 && number.bytes().all(|digit| digit.is_ascii_hexdigit()))
}

fn create(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    // Some drives say only now that they are full.
    file.sync_all()
}

fn settle(new: &Path, path: &Path) -> io::Result<PathBuf> {
    for number in 1..=MOST_NUMBERS {
        let path = numbered(path, number);
        match patiently(|| native::rename_to_new(new, &path)) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            result => return result.map(|()| path),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Windows refuses to touch what somebody else has open, and virus scanners look at every new file for a moment.
fn patiently(work: impl Fn() -> io::Result<()>) -> io::Result<()> {
    #[cfg(windows)]
    for _ in 0..50 {
        const IN_USE: i32 = 32;
        match work() {
            Err(error) if error.kind() == ErrorKind::PermissionDenied || error.raw_os_error() == Some(IN_USE) => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            result => return result,
        }
    }
    work()
}

/// All of a file with a picture, unless it is larger than any picture.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    if file.metadata()?.len() > limits::LARGEST_FILE {
        return Err(ErrorKind::FileTooLarge.into());
    }
    let mut bytes = Vec::new();
    file.take(limits::LARGEST_FILE).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Bits from the random numbers of the system, which the standard library uses for its hash maps.
pub fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    const NOW: Moment = Moment { date: [2026, 2, 3], time: [4, 5, 6] };
    const SIZE: (u32, u32) = (2560, 1440);

    fn source(app: &str) -> Source {
        Source { app: Some(app.into()), window: Some("Inbox".into()), program: None }
    }

    fn surroundings(folder: &Folder) -> Surroundings {
        Surroundings {
            save_folder: folder.path.join("Screenshots"),
            file_name: "Shot {width}".into(),
            ..Surroundings::default()
        }
    }

    #[test]
    fn a_name_tells_the_time_like_on_a_mac() {
        assert_eq!(name("Screenshot {date} {time}", &source("Mail"), SIZE, NOW), "Screenshot 2026-02-03 04.05.06");
        assert_eq!(name("{app} {window} {width}x{height}", &source("Mail"), SIZE, NOW), "Mail Inbox 2560x1440");
        assert_eq!(name("{app} {date}", &Source::default(), SIZE, NOW), "2026-02-03");
    }

    #[test]
    fn the_template_of_the_user_comes_first() {
        let surroundings = Surroundings { file_name: "Screenshot {app}".into(), ..Surroundings::default() };
        let mut settings = Settings::default();
        assert_eq!(file_name(&settings, &surroundings, &source("Mail"), SIZE), "Screenshot Mail");
        settings.set(&key::FILE_NAME, "{height} a/b".to_owned());
        assert_eq!(file_name(&settings, &surroundings, &source("Mail"), SIZE), "1440 a-b");
        settings.set(&key::FILE_NAME, "{date}_{time}".to_owned());
        let name = file_name(&settings, &surroundings, &Source::default(), SIZE);
        let shape: String = name.chars().map(|digit| if digit.is_ascii_digit() { '0' } else { digit }).collect();
        assert_eq!(shape, "0000-00-00_00.00.00");
    }

    #[test]
    fn every_image_gets_a_name_of_its_own() {
        let folder = Folder::new();
        let (mut settings, surroundings) = (Settings::default(), surroundings(&folder));
        let next = |settings: &Settings| destination(settings, &surroundings, &source("Mail"), SIZE).unwrap();
        let first = next(&settings);
        assert_eq!(first.path, folder.path.join("Screenshots").join("Shot 2560.png"));
        assert_eq!((first.format, first.quality), (settings.get(&key::FORMAT), 0.9));
        fs::write(&first.path, "").unwrap();
        fs::write(first.path.with_file_name("Shot 2560 2.png"), "").unwrap();
        assert_eq!(next(&settings).path, first.path.with_file_name("Shot 2560 3.png"));
        // Another format is another name.
        settings.set(&key::FORMAT, screenshot_settings::ImageFormat::Jpeg);
        assert_eq!(next(&settings).path, first.path.with_file_name("Shot 2560.jpg"));
    }

    #[test]
    fn programs_can_have_folders_of_their_own() {
        let folder = Folder::new();
        let mut settings = Settings::default();
        settings.set(&key::FOLDER_PER_APP, true);
        let chosen = folder.path.join("a").join("b");
        settings.set(&key::SAVE_FOLDER, chosen.to_str().unwrap().to_owned());
        let place = |app: &str| {
            let order = destination(&settings, &surroundings(&folder), &source(app), SIZE).unwrap();
            order.path.parent().unwrap().to_owned()
        };
        assert_eq!(place("Mail"), chosen.join("Mail"));
        assert!(chosen.join("Mail").is_dir());
        assert_eq!(place(r"..\..\evil/"), chosen.join("-..-evil-"));
        assert_eq!(place(" "), chosen);
    }

    #[test]
    fn a_folder_needs_a_complete_path() {
        let mut settings = Settings::default();
        settings.set(&key::SAVE_FOLDER, "Pictures".to_owned());
        let failure = destination(&settings, &Surroundings::default(), &Source::default(), SIZE).unwrap_err();
        assert_eq!(failure.text, "error.save.other");
    }

    #[test]
    fn says_what_the_user_can_do_about_it() {
        for (kind, text) in [
            (ErrorKind::StorageFull, "error.save.space"),
            (ErrorKind::QuotaExceeded, "error.save.space"),
            (ErrorKind::PermissionDenied, "error.save.permission"),
            (ErrorKind::ReadOnlyFilesystem, "error.save.permission"),
            (ErrorKind::NotFound, "error.save.other"),
        ] {
            assert_eq!(unsaved(kind.into()).text, text);
        }
        // A file where the folder should be.
        let folder = Folder::new();
        let mut settings = Settings::default();
        fs::write(folder.path.join("file"), "").unwrap();
        settings.set(&key::SAVE_FOLDER, folder.path.join("file").join("a").to_str().unwrap().to_owned());
        let failure = destination(&settings, &Surroundings::default(), &Source::default(), SIZE).unwrap_err();
        assert!(failure.text.starts_with("error.save."));
        assert!(!failure.detail.contains("file/a") && !failure.detail.contains(r"file\a"), "{}", failure.detail);
    }

    #[test]
    fn a_file_never_takes_the_place_of_another() {
        let folder = Folder::new();
        let path = folder.path.join("Shot 14.20.36.png");
        assert_eq!(write(&path, b"first").unwrap(), path);
        assert_eq!(write(&path, b"second").unwrap(), folder.path.join("Shot 14.20.36 2.png"));
        assert_eq!(write(&path, b"third").unwrap(), folder.path.join("Shot 14.20.36 3.png"));
        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 3, "nothing else is left");
        assert!(write(&folder.path.join("missing").join("a.png"), b"").is_err());
        assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 3);
    }

    #[test]
    fn knows_the_files_that_were_never_completed() {
        assert!(is_leftover("Screenshot-0123456789abcdef.tmp"));
        for name in ["Screenshot-0123456789abcde.tmp", "Screenshot-0123456789abcdeg.tmp", "Screenshot 2.png", "a.tmp"] {
            assert!(!is_leftover(name), "{name}");
        }
        assert_ne!(random(), random());
    }

    #[test]
    fn reads_no_more_than_a_picture_can_have() {
        let folder = Folder::new();
        let path = folder.path.join("picture");
        fs::write(&path, b"abc").unwrap();
        assert_eq!(read(&path).unwrap(), b"abc");
        File::options().write(true).open(&path).unwrap().set_len(limits::LARGEST_FILE + 1).unwrap();
        assert_eq!(read(&path).unwrap_err().kind(), ErrorKind::FileTooLarge);
        assert!(read(&folder.path).is_err());
    }
}
