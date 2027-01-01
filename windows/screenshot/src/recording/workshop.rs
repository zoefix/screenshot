//! The hidden folder in which a movie is made. It is next to where the movie is going to be, so that the finished file
//! only needs another name, whatever its size.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use screenshot_recording::UNFINISHED;

const PREFIX: &str = "Screenshot-";
const SUFFIX: &str = ".recording";
/// So many files with the same name but for a number are enough.
const MOST_NUMBERS: u32 = 9999;
/// As many folders as the setting remembers.
const MOST_FOLDERS: usize = 4;
/// What Windows says about a file that somebody else has open.
const IN_USE: i32 = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workshop {
    pub folder: PathBuf,
}

/// Whether a folder is one of these. Nothing else is ever deleted, whatever the file with the settings says.
fn is_ours(folder: &Path) -> bool {
    let name = folder.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    let number = name.strip_prefix(PREFIX).and_then(|rest| rest.strip_suffix(SUFFIX)).unwrap_or_default();
    folder.is_absolute() && !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_hexdigit())
}

impl Workshop {
    /// Makes a new one, and the folder that it is in if need be.
    pub fn near(place: &Path) -> io::Result<Self> {
        fs::create_dir_all(place)?;
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
        for number in since.. {
            let folder = place.join(format!("{PREFIX}{number:x}{SUFFIX}"));
            match fs::create_dir(&folder) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                result => {
                    result?;
                    native::hide(&folder);
                    return Ok(Self { folder });
                }
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// The movie as the other program writes it.
    pub fn movie(&self) -> PathBuf {
        self.folder.join(UNFINISHED)
    }

    /// How many bytes of it there are.
    pub fn size(&self) -> u64 {
        fs::metadata(self.movie()).map_or(0, |about| about.len())
    }

    /// Whether there is anything to see in it. The file is there before the movie begins, and as long as nothing moves it
    /// hardly grows, so its size does not tell.
    pub fn has_pictures(&self) -> bool {
        has_pictures(&self.movie()).unwrap_or(false)
    }

    /// What is made of it.
    pub fn converted(&self, extension: &str) -> PathBuf {
        self.folder.join("finished").with_added_extension(extension)
    }

    /// Waits until nobody writes the movie any more, but not forever. Returns whether that is so.
    pub fn wait(&self) -> bool {
        for _ in 0..300 {
            if !native::is_in_use(&self.movie()) {
                return true;
            }
            sleep(Duration::from_millis(100));
        }
        false
    }

    /// Deletes it with everything in it. Whoever has written the movie may need a moment to let go of it. Returns
    /// whether it is gone.
    pub fn close(&self) -> bool {
        for _ in 0..50 {
            match fs::remove_dir_all(&self.folder) {
                Err(error) if error.kind() != ErrorKind::NotFound => sleep(Duration::from_millis(100)),
                _ => return true,
            }
        }
        false
    }
}

/// A movie is a row of boxes, each with its length and its kind in front. Only what comes with pictures is of these
/// kinds: one while it is being made, and the other when it is finished.
fn has_pictures(movie: &Path) -> io::Result<bool> {
    let mut file = File::open(movie)?;
    loop {
        let mut head = [0; 8];
        match file.read_exact(&mut head) {
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(false),
            result => result?,
        }
        let [a, b, c, d, kind @ ..] = head;
        if matches!(&kind, b"moof" | b"mdat") {
            return Ok(true);
        }
        let length = u32::from_be_bytes([a, b, c, d]);
        // Nothing before the pictures is so large that its length stands elsewhere.
        let Some(rest) = i64::from(length).checked_sub(head.len() as i64).filter(|rest| *rest >= 0) else {
            return Ok(false);
        };
        file.seek(SeekFrom::Current(rest))?;
    }
}

/// Gives a finished file its place and its name. If another one has the name, this one gets a number. Returns where it
/// is.
pub fn bring(file: &Path, place: &Path, name: &str, extension: &str) -> io::Result<PathBuf> {
    for number in 1..=MOST_NUMBERS {
        let name = if number == 1 { name.to_owned() } else { format!("{name} {number}") };
        let path = place.join(name).with_added_extension(extension);
        match patiently(|| native::rename_to_new(file, &path)) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            result => return result.map(|()| path),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// Windows refuses to touch what somebody else has open, and virus scanners look at every new file for a moment.
fn patiently(work: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..50 {
        match work() {
            Err(error) if error.kind() == ErrorKind::PermissionDenied || error.raw_os_error() == Some(IN_USE) => {
                sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
    work()
}

// The setting has one folder on each line: a movie may still be on its way while the next one is recorded.

/// The setting with one more folder.
pub fn remembering(list: &str, folder: &Path) -> String {
    let folder = folder.to_string_lossy();
    let others: Vec<&str> = list.lines().filter(|line| *line != folder).collect();
    let recent = &others[others.len().saturating_sub(MOST_FOLDERS - 1)..];
    recent.iter().copied().chain([&*folder]).collect::<Vec<_>>().join("\n")
}

/// The same without one of them.
pub fn forgetting(list: &str, folder: &Path) -> String {
    let folder = folder.to_string_lossy();
    list.lines().filter(|line| *line != folder).collect::<Vec<_>>().join("\n")
}

/// All folders in the setting that somebody has left behind.
pub fn left_behind(list: &str) -> Vec<Workshop> {
    let folders = list.lines().map(PathBuf::from);
    folders.filter(|folder| is_ours(folder) && folder.is_dir()).map(|folder| Workshop { folder }).collect()
}

#[cfg(windows)]
mod native {
    use std::fs::OpenOptions;
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::Path;

    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_HIDDEN, MOVEFILE_COPY_ALLOWED, MoveFileExW, SetFileAttributesW,
    };
    use windows::core::HSTRING;

    use super::IN_USE;

    pub fn is_in_use(file: &Path) -> bool {
        let opened = OpenOptions::new().write(true).share_mode(0).open(file);
        opened.is_err_and(|error| error.raw_os_error() == Some(IN_USE))
    }

    /// Nobody has to see it. If that does not work, it is only in the way.
    pub fn hide(folder: &Path) {
        // SAFETY: The name lives until the call returns.
        let _ = unsafe { SetFileAttributesW(&HSTRING::from(folder), FILE_ATTRIBUTE_HIDDEN) };
    }

    /// Never takes the place of another file. If the user has chosen a folder on another disk meanwhile, it is copied.
    pub fn rename_to_new(from: &Path, to: &Path) -> io::Result<()> {
        // In this form a path may be longer than 260 characters. Some drives cannot say it, and then the usual one has
        // to do.
        let long = |path: &Path| {
            let folder = path.parent().and_then(|folder| std::fs::canonicalize(folder).ok());
            match (folder, path.file_name()) {
                (Some(folder), Some(name)) => HSTRING::from(folder.join(name).as_path()),
                _ => HSTRING::from(path),
            }
        };
        // SAFETY: Both names live until the call returns.
        unsafe { MoveFileExW(&long(from), &long(to), MOVEFILE_COPY_ALLOWED) }.map_err(io::Error::from)
    }
}

/// The app runs on Windows only, but its tests run everywhere.
#[cfg(not(windows))]
mod native {
    use std::io;
    use std::path::Path;

    pub fn is_in_use(_: &Path) -> bool {
        false
    }

    pub fn hide(_: &Path) {}

    pub fn rename_to_new(from: &Path, to: &Path) -> io::Result<()> {
        std::fs::hard_link(from, to)?;
        std::fs::remove_file(from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder for one test, which is gone afterwards.
    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("screenshot-workshop-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_finished_movie_never_takes_the_place_of_another() {
        let place = Place::new("bring");
        let target = place.0.join("Movies");
        let workshop = Workshop::near(&target).unwrap();
        assert!(workshop.folder.is_dir() && is_ours(&workshop.folder));
        for (number, name) in ["Recording 1.2.mp4", "Recording 1.2 2.mp4", "Recording 1.2 3.mp4"].iter().enumerate() {
            fs::write(workshop.movie(), [number as u8]).unwrap();
            let path = bring(&workshop.movie(), &target, "Recording 1.2", "mp4").unwrap();
            assert_eq!((path.as_path(), fs::read(&path).unwrap()), (target.join(name).as_path(), vec![number as u8]));
        }
        assert!(bring(&workshop.movie(), &target, "Nothing", "mp4").is_err(), "there is no movie any more");
        assert!(workshop.close() && !workshop.folder.exists());
        assert!(workshop.close(), "it is gone already");
    }

    #[test]
    fn each_movie_has_a_folder_of_its_own() {
        let place = Place::new("near");
        let (one, other) = (Workshop::near(&place.0).unwrap(), Workshop::near(&place.0).unwrap());
        assert_ne!(one, other);
        assert_eq!(one.converted("gif"), one.folder.join("finished.gif"));
        fs::write(one.movie(), [1, 2, 3]).unwrap();
        assert_eq!((one.size(), other.size()), (3, 0));
    }

    #[cfg(windows)]
    #[test]
    fn knows_whether_somebody_still_writes_a_movie() {
        let place = Place::new("use");
        let workshop = Workshop::near(&place.0).unwrap();
        let writer = fs::File::create(workshop.movie()).unwrap();
        assert!(native::is_in_use(&workshop.movie()));
        drop(writer);
        assert!(workshop.wait());
    }

    #[test]
    fn remembers_what_is_still_being_made() {
        let place = Place::new("list");
        let (one, other) = (Workshop::near(&place.0).unwrap(), Workshop::near(&place.0).unwrap());
        let list = remembering(&remembering("", &one.folder), &other.folder);
        assert_eq!(left_behind(&list), [one.clone(), other.clone()]);
        assert_eq!(remembering(&list, &other.folder), list);
        let rest = forgetting(&list, &one.folder);
        assert_eq!(left_behind(&rest), std::slice::from_ref(&other));
        assert_eq!(forgetting(&rest, &other.folder), "");
        other.close();
        assert_eq!(left_behind(&list), [one], "the other one is gone");
        let many = (0..9).fold(String::new(), |list, number| remembering(&list, Path::new(&format!("/{number}"))));
        assert_eq!(many.lines().collect::<Vec<_>>(), ["/5", "/6", "/7", "/8"]);
    }

    #[test]
    fn nothing_else_is_ever_taken_for_one_of_them() {
        let place = Place::new("ours");
        let foreign = place.0.to_string_lossy();
        assert!(left_behind(&foreign).is_empty());
        for name in ["Screenshot-.recording", "Screenshot-xyz.recording", "Screenshot-12ab", "Movies"] {
            assert!(!is_ours(&place.0.join(name)), "{name}");
        }
        assert!(is_ours(&place.0.join("Screenshot-12ab.recording")));
        assert!(!is_ours(Path::new("Screenshot-12ab.recording")), "nobody knows where that would be");
    }

    #[test]
    fn a_still_picture_is_something_to_see_as_well() {
        let place = Place::new("pictures");
        let workshop = Workshop::near(&place.0).unwrap();
        let box_of = |kind: &[u8; 4], rest: usize| {
            let mut bytes = (rest as u32 + 8).to_be_bytes().to_vec();
            bytes.extend(kind);
            bytes.resize(rest + 8, 0);
            bytes
        };
        assert!(!workshop.has_pictures(), "there is no file yet");
        let beginning = [box_of(b"ftyp", 24), box_of(b"free", 8), box_of(b"moov", 900)].concat();
        fs::write(workshop.movie(), &beginning).unwrap();
        assert!(!workshop.has_pictures(), "nothing was recorded yet");
        fs::write(workshop.movie(), [beginning.clone(), box_of(b"moof", 120), box_of(b"mdat", 400)].concat()).unwrap();
        assert!(workshop.has_pictures());
        fs::write(workshop.movie(), [box_of(b"ftyp", 24), box_of(b"mdat", 8)].concat()).unwrap();
        assert!(workshop.has_pictures(), "it was finished already");
        fs::write(workshop.movie(), [&beginning[..], &[0, 0, 0, 0, 1, 2, 3, 4]].concat()).unwrap();
        assert!(!workshop.has_pictures(), "that is no movie");
    }
}
