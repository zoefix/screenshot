use std::collections::BTreeMap;

use super::*;

/// A folder of its own for each test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("screenshot-place-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, file: &str, content: &str) {
        let path = locate(&self.0, file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Puts a version there, along with its list. Its number is in every file.
    fn unpack(&self, folder: &str, number: &str, files: &[&str]) {
        for file in files {
            self.write(&format!("{folder}{file}"), number);
        }
        self.write(&format!("{folder}{}", Contents::NAME), &format!("{}\n{}\n", Contents::NAME, files.join("\n")));
    }

    /// What the setup does.
    fn unpack_new(&self) {
        self.unpack(&format!("{NEW}\\"), "2", &SECOND);
    }

    fn installed(name: &str) -> Self {
        let folder = Self::new(name);
        folder.unpack("", "1", &FIRST);
        folder.write("unins000.dat", "Inno Setup");
        folder.write("Holiday.png", "saved here by somebody");
        folder.write("Studio\\Assets\\Holiday.png", "saved here by somebody");
        folder
    }

    fn place(&self) -> Place {
        Place::new(&self.0, Duration::ZERO)
    }

    fn content(&self) -> BTreeMap<String, String> {
        let read = |file: String| (file.clone(), fs::read_to_string(locate(&self.0, &file)).unwrap());
        files(&self.0).unwrap().into_iter().map(read).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const FIRST: [&str; 6] = [
    "Licenses.txt",
    "Screenshot.exe",
    "Studio\\Assets\\Logo.png",
    "Studio\\Screenshot Studio.exe",
    "Studio\\retired.dll",
    "retired.exe",
];
const SECOND: [&str; 6] = [
    "Licenses.txt",
    "Screenshot.exe",
    "Studio\\Assets\\Logo.png",
    "Studio\\Screenshot Studio.exe",
    "Studio\\new.dll",
    "new.exe",
];

#[test]
fn installs_the_first_version() {
    let folder = Folder::new("first");
    folder.unpack_new();
    folder.place().prepare().unwrap();
    assert!(folder.content().is_empty(), "what an earlier setup has left is gone");

    folder.unpack_new();
    folder.place().replace().unwrap();
    folder.place().discard().unwrap();
    let content = folder.content();
    assert!(SECOND.iter().all(|file| content[*file] == "2"));
    assert_eq!(content.len(), SECOND.len() + 1, "and the list: {content:?}");
}

#[test]
fn replaces_everything_and_nothing_else() {
    let folder = Folder::installed("update");
    folder.unpack_new();
    folder.place().replace().unwrap();
    assert!(!folder.0.join(NEW).exists());
    assert_eq!(fs::read_to_string(folder.0.join(OLD).join("Screenshot.exe")).unwrap(), "1");

    folder.place().discard().unwrap();
    let mut content = folder.content();
    for file in SECOND {
        assert_eq!(content.remove(file).as_deref(), Some("2"), "{file}");
    }
    assert!(content.remove(Contents::NAME).unwrap().contains("new.exe"));
    assert_eq!(content.remove("unins000.dat").as_deref(), Some("Inno Setup"));
    for picture in ["Holiday.png", "Studio\\Assets\\Holiday.png"] {
        assert_eq!(content.remove(picture).as_deref(), Some("saved here by somebody"), "{picture}");
    }
    assert!(content.is_empty(), "nobody needs {content:?}");
}

#[test]
fn brings_everything_back() {
    let folder = Folder::installed("restore");
    let before = folder.content();
    folder.unpack_new();
    folder.place().replace().unwrap();
    folder.place().restore().unwrap();
    assert_eq!(folder.content(), before);
}

/// The plug is pulled after every single step. The next setup brings back the old version as it was.
#[test]
fn survives_an_interruption_at_any_point() {
    let parts = ["Contents.txt", "Licenses.txt", "Studio", "new.exe", "retired.exe", "Screenshot.exe"];
    for done in 0..=parts.len() {
        for is_halfway in [false, true] {
            let folder = Folder::installed(&format!("interruption-{done}-{is_halfway}"));
            let before = folder.content();
            folder.unpack_new();
            fs::create_dir(folder.0.join(OLD)).unwrap();
            for part in &parts[..done] {
                folder.place().exchange(part).unwrap();
            }
            if let Some(part) = parts.get(done).filter(|_| is_halfway) {
                let [here, old, new] = folder.place().places(part);
                if here.is_file() && new.is_file() {
                    fs::hard_link(here, old).unwrap();
                } else if here.exists() {
                    fs::rename(here, old).unwrap();
                }
            }
            folder.place().prepare().unwrap();
            assert_eq!(folder.content(), before, "after {done} parts, halfway: {is_halfway}");
        }
    }
}

/// The same on the way back.
#[test]
fn survives_an_interruption_of_the_way_back() {
    let parts = ["Licenses.txt", "Screenshot.exe", "Studio", "new.exe", "retired.exe", Contents::NAME];
    for done in 0..=parts.len() {
        for is_halfway in [false, true] {
            let folder = Folder::installed(&format!("back-{done}-{is_halfway}"));
            let before = folder.content();
            folder.unpack_new();
            folder.place().replace().unwrap();
            fs::create_dir(folder.0.join(NEW)).unwrap();
            for part in &parts[..done] {
                folder.place().bring_back(part).unwrap();
            }
            if let Some(part) = parts.get(done).filter(|_| is_halfway) {
                let [here, _, new] = folder.place().places(part);
                if here.exists() {
                    fs::rename(here, new).unwrap();
                }
            }
            folder.place().prepare().unwrap();
            assert_eq!(folder.content(), before, "after {done} parts, halfway: {is_halfway}");
        }
    }
}

#[test]
fn takes_the_same_name_in_other_letters_for_the_same_file() {
    let folder = Folder::new("letters");
    folder.unpack("", "1", &["Screenshot.exe", "readme.txt"]);
    folder.unpack(&format!("{NEW}\\"), "2", &["README.txt", "Screenshot.exe"]);
    folder.place().replace().unwrap();
    // Only Windows and macOS see it that way.
    let expected = if cfg!(target_os = "linux") { "1" } else { "2" };
    assert_eq!(fs::read_to_string(folder.0.join("readme.txt")).unwrap(), expected);
}

#[test]
fn leaves_nothing_of_a_first_version_that_failed() {
    let folder = Folder::new("nothing");
    folder.unpack_new();
    folder.place().replace().unwrap();
    folder.place().restore().unwrap();
    assert!(!folder.0.exists());
}

#[test]
fn takes_only_a_complete_version() {
    let folder = Folder::installed("incomplete");
    let before = folder.content();
    folder.unpack_new();
    fs::remove_file(locate(&folder.0.join(NEW), "Studio\\new.dll")).unwrap();
    assert!(folder.place().replace().is_err());
    folder.place().prepare().unwrap();
    assert_eq!(folder.content(), before);
    assert!(folder.place().replace().is_err(), "there is no new version at all");
    assert_eq!(folder.content(), before);
}

#[test]
fn keeps_the_old_version_as_long_as_it_may_be_needed() {
    let folder = Folder::installed("needed");
    folder.unpack_new();
    folder.write(&format!("{OLD}\\Screenshot.exe"), "1");
    folder.place().discard().unwrap();
    assert!(folder.0.join(OLD).join("Screenshot.exe").exists());
}

#[test]
fn finds_another_name_for_what_is_in_the_way() {
    let folder = Folder::installed("name");
    folder.write(&format!("{OLD}\\Studio\\Assets\\Holiday.png"), "another one");
    folder.place().discard().unwrap();
    let content = folder.content();
    assert_eq!(content["Studio\\Assets\\Holiday.png"], "saved here by somebody");
    assert_eq!(content["Studio\\Assets\\2 Holiday.png"], "another one");
    assert!(!folder.0.join(OLD).exists());
}

/// What a program that still runs, or a virus scanner, does to an update.
#[test]
#[cfg(windows)]
fn undoes_what_cannot_be_finished() {
    use std::os::windows::fs::OpenOptionsExt;

    for file in ["Studio\\Screenshot Studio.exe", PROGRAM] {
        let folder = Folder::installed("locked");
        let before = folder.content();
        folder.unpack_new();
        let locked = fs::OpenOptions::new().read(true).share_mode(0).open(locate(&folder.0, file)).unwrap();
        assert!(folder.place().replace().is_err(), "{file}");
        drop(locked);
        folder.place().prepare().unwrap();
        assert_eq!(folder.content(), before, "{file}");
    }
}

/// What goes in the end is not mistaken for something that belongs to somebody.
#[test]
#[cfg(windows)]
fn goes_on_with_what_could_not_be_deleted() {
    use std::os::windows::fs::OpenOptionsExt;

    let folder = Folder::installed("later");
    folder.unpack_new();
    folder.place().replace().unwrap();
    let kept = folder.0.join(OLD).join("retired.exe");
    let locked = fs::OpenOptions::new().read(true).share_mode(0).open(kept).unwrap();
    assert!(folder.place().discard().is_err());
    drop(locked);
    folder.place().discard().unwrap();
    assert!(!folder.0.join("retired.exe").exists() && !folder.0.join(OLD).exists());
}
