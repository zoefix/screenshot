use std::collections::BTreeSet;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};

const LARGEST: u64 = 1 << 20;

/// The files that a version consists of. `Build-Setup.ps1` writes them into a list, one path on each line, as seen from
/// the folder of the app. So an update and the uninstaller take away what was installed, and nothing that anybody has
/// saved there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contents {
    files: BTreeSet<String>,
}

impl Contents {
    pub const NAME: &str = "Contents.txt";

    pub fn read(folder: &Path) -> io::Result<Self> {
        let mut text = String::new();
        File::open(folder.join(Self::NAME))?.take(LARGEST).read_to_string(&mut text)?;
        Self::parse(&text).ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "a list that makes no sense"))
    }

    /// None if any line could lead out of the folder.
    fn parse(text: &str) -> Option<Self> {
        let files: BTreeSet<String> = text.lines().map(str::to_owned).collect();
        // Windows ignores dots and spaces at the end of a name.
        let is_name = |name: &str| {
            let is_odd = |letter: char| letter.is_control() || "/:*?\"<>|".contains(letter);
            !name.is_empty() && !name.ends_with(['.', ' ']) && !name.contains(is_odd)
        };
        files.iter().all(|file| file.split('\\').all(is_name)).then_some(Self { files })
    }

    /// What lies directly in the folder of the app: a few files, and the folders with everything else.
    pub fn parts(&self) -> BTreeSet<&str> {
        self.files.iter().filter_map(|file| file.split('\\').next()).collect()
    }

    pub fn is_complete(&self, folder: &Path) -> bool {
        !self.files.is_empty() && self.files.iter().all(|file| locate(folder, file).is_file())
    }

    /// Windows does not tell large letters from small ones.
    pub fn has(&self, file: &str) -> bool {
        self.files.contains(file) || self.files.iter().any(|known| known.eq_ignore_ascii_case(file))
    }
}

/// Where a file of a list is.
pub fn locate(folder: &Path, file: &str) -> PathBuf {
    file.split('\\').fold(folder.to_owned(), |path, name| path.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "Contents.txt\nScreenshot.exe\nStudio\\Assets\\Logo.png\nStudio\\Screenshot Studio.exe\n";

    #[test]
    fn knows_files_and_what_they_are_in() {
        for text in [LIST.to_owned(), LIST.replace('\n', "\r\n")] {
            let contents = Contents::parse(&text).unwrap();
            assert_eq!(contents.parts(), BTreeSet::from(["Contents.txt", "Screenshot.exe", "Studio"]));
            assert!(contents.has("Studio\\Assets\\Logo.png") && contents.has("studio\\assets\\logo.PNG"));
            assert!(!contents.has("Studio") && !contents.has("Studio\\Assets\\Holiday.png"));
        }
    }

    #[test]
    fn stays_in_the_folder() {
        for wrong in [
            "..\\somewhere.txt",
            "Studio\\..\\..\\somewhere.txt",
            "C:\\Windows\\notepad.exe",
            "\\Windows\\notepad.exe",
            "\\\\server\\share\\file",
            "Studio/../../somewhere.txt",
            "Studio\\",
            "Studio\\*",
            ".",
            "Studio\\.. \\somewhere.txt",
            "Screenshot.exe\n\nLicenses.txt",
            "a\u{0}b",
        ] {
            assert_eq!(Contents::parse(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn an_empty_list_is_no_version() {
        let nothing = Contents::parse("").unwrap();
        assert!(!nothing.is_complete(Path::new(".")));
        assert!(nothing.parts().is_empty());
    }
}
