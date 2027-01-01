//! What a thumbnail stands for, kept in files, so that it can be copied, saved and dragged without staying in memory.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use screenshot_output::{self as output, Failure, Finished, Foreign, LongFinished, Order, Shot, Style, Surroundings};
use screenshot_settings::Settings;

use crate::history::Details;
use crate::output::{Parcel, new_folder, read_shot, write_shot};

/// Whoever got one by drag and drop may read it later.
const LONGEST: Duration = Duration::from_secs(24 * 60 * 60);
const SHOT: &str = "shot";

#[derive(Debug, Clone)]
pub struct Kept {
    /// Has nothing else in it.
    folder: PathBuf,
    /// The finished image.
    pub image: PathBuf,
    /// Where the user has saved it.
    pub saved: Option<PathBuf>,
    pub style: Style,
    pub details: Details,
    /// The one in the history, which the editor can open.
    pub capture: Option<String>,
    long: Option<Long>,
    /// It is in the folder of the user, and nothing of it is deleted here.
    pub is_movie: bool,
}

/// A long image, whose pixels nobody wants to have in memory.
#[derive(Debug, Clone)]
struct Long {
    /// The pixels as they were on the screen, as a PNG, and how many there are.
    original: PathBuf,
    size: (u32, u32),
    /// For the clipboard, if it is not too large for that.
    bitmap: Option<PathBuf>,
}

/// Virus scanners look at every new file for a moment, and meanwhile Windows does not let anybody rename it.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    const IN_USE: i32 = 32;
    for _ in 0..50 {
        match fs::rename(from, to) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied || error.raw_os_error() == Some(IN_USE) => {
                sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
    fs::copy(from, to).map(|_| ())
}

fn gone(error: io::Error) -> Failure {
    Failure { text: "error.capture", detail: error.kind().to_string() }
}

impl Kept {
    /// `name` is that of the finished image, without an extension. The image itself comes later.
    pub fn new(
        place: &Path,
        name: &str,
        shot: &Shot,
        style: Style,
        details: Details,
        capture: Option<String>,
    ) -> io::Result<Self> {
        let mut kept = Self::empty(place, style, details)?;
        kept.capture = capture;
        kept.image = kept.folder.join(name).with_added_extension("png");
        write_shot(&kept.folder.join(SHOT), shot)?;
        Ok(kept)
    }

    /// For a long image, which is going to grow in `folder`.
    pub fn empty(place: &Path, style: Style, details: Details) -> io::Result<Self> {
        let folder = new_folder(place)?;
        let (image, is_movie) = (folder.clone(), false);
        Ok(Self { folder, image, saved: None, style, details, capture: None, long: None, is_movie })
    }

    /// For a movie in this file, or for one that is still on its way.
    pub fn movie(file: Option<PathBuf>, style: Style, details: Details) -> Self {
        let (folder, image, is_movie) = (PathBuf::new(), file.clone().unwrap_or_default(), true);
        Self { folder, image, saved: file, style, details, capture: None, long: None, is_movie }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn finish(&self, png: &[u8]) -> io::Result<()> {
        fs::write(&self.image, png)
    }

    /// The same for a long image, whose files are in the folder already.
    pub fn complete(&mut self, name: &str, style: Style, finished: &LongFinished) -> io::Result<()> {
        let image = self.folder.join(name).with_added_extension("png");
        rename(&finished.image, &image)?;
        (self.image, self.style) = (image, style);
        let (original, size, bitmap) = (finished.original.clone(), finished.original_size, finished.bitmap.clone());
        self.long = Some(Long { original, size, bitmap });
        Ok(())
    }

    /// The pixels as they were selected.
    pub fn shot(&self) -> io::Result<Shot> {
        match &self.long {
            None => read_shot(&self.folder.join(SHOT)),
            Some(long) => output::open_picture(Foreign::File(long.original.clone())).map_err(io::Error::other),
        }
    }

    /// What the clipboard gets.
    pub fn parcel(&self) -> Result<Parcel, Failure> {
        let parcel = match &self.long {
            Some(long) => Parcel::of_files(&self.image, long.bitmap.as_deref()),
            None => {
                let style = self.style.clone();
                let order = Order { style, for_clipboard: true, file: None, thumbnail: None };
                let finished = output::finish(self.shot().map_err(gone)?, &order)?;
                Parcel::new(&finished.png, &finished.bitmap)
            }
        };
        parcel.map_err(|error| Failure { text: "error.capture", detail: error.to_string() })
    }

    /// Writes the file that the user wants.
    pub fn save(&self, settings: &Settings, surroundings: &Surroundings) -> Result<Finished, Failure> {
        let place = |size| output::destination(settings, surroundings, &self.details.source, size);
        if let Some(long) = &self.long {
            let file = output::convert(&self.image, &place(long.size)?)?;
            return Ok(Finished { size: long.size, file: Some(file), ..Finished::default() });
        }
        let shot = self.shot().map_err(gone)?;
        let file = Some(place((shot.width, shot.height))?);
        output::finish(shot, &Order { style: self.style.clone(), for_clipboard: false, file, thumbnail: None })
    }

    /// The file that others get.
    pub fn file(&self) -> &Path {
        self.saved.as_deref().unwrap_or(&self.image)
    }

    /// The thumbnail is gone, so nobody can ask for the pixels any more. The finished image stays for a day.
    pub fn let_go(&self) {
        match &self.long {
            _ if self.is_movie => {}
            None => {
                let _ = fs::remove_file(self.folder.join(SHOT));
            }
            Some(long) => {
                for file in [Some(&long.original), long.bitmap.as_ref()].into_iter().flatten() {
                    let _ = fs::remove_file(file);
                }
            }
        }
    }

    /// Nobody wants any of it.
    pub fn discard(&self) {
        if !self.is_movie {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }
}

/// Deletes what is older than a day. Everything in the folder was made by this app.
pub fn tidy(place: &Path) {
    let Ok(entries) = fs::read_dir(place) else { return };
    for entry in entries.flatten() {
        let age = entry.metadata().and_then(|about| about.modified()).ok().and_then(|time| time.elapsed().ok());
        let is_ours = entry.file_name().to_str().is_some_and(|name| name.bytes().all(|byte| byte.is_ascii_hexdigit()));
        if is_ours && age.is_some_and(|age| age > LONGEST) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
