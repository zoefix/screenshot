//! What a thumbnail stands for, kept in files, so that it can be copied, saved and dragged without staying in memory.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use screenshot_output::{Shot, Source, Style};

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
    pub source: Source,
}

impl Kept {
    /// `name` is that of the finished image, without an extension. The image itself comes later.
    pub fn new(place: &Path, name: &str, shot: &Shot, style: Style, source: Source) -> io::Result<Self> {
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        let folder = place.join(format!("{:x}", since.as_nanos()));
        fs::create_dir_all(&folder)?;
        let image = folder.join(name).with_added_extension("png");
        let mut bytes = Vec::with_capacity(17 + shot.pixels.len());
        bytes.extend(shot.width.to_le_bytes());
        bytes.extend(shot.height.to_le_bytes());
        bytes.extend(shot.scale.to_le_bytes());
        bytes.push(shot.is_shaped.into());
        bytes.extend(&shot.pixels);
        fs::write(folder.join(SHOT), bytes)?;
        Ok(Self { folder, image, saved: None, style, source })
    }

    pub fn finish(&self, png: &[u8]) -> io::Result<()> {
        fs::write(&self.image, png)
    }

    /// The pixels as they were selected.
    pub fn shot(&self) -> io::Result<Shot> {
        let mut bytes = fs::read(self.folder.join(SHOT))?;
        let part = |from: usize, length: usize| bytes.get(from..from + length);
        let read = || -> Option<Shot> {
            let width = u32::from_le_bytes(part(0, 4)?.try_into().ok()?);
            let height = u32::from_le_bytes(part(4, 4)?.try_into().ok()?);
            let scale = f64::from_le_bytes(part(8, 8)?.try_into().ok()?);
            Some(Shot { pixels: Vec::new(), width, height, scale, is_shaped: part(16, 1)? != [0] })
        };
        let mut shot = read().ok_or(io::ErrorKind::InvalidData)?;
        shot.pixels = bytes.split_off(17);
        let wanted = u64::from(shot.width) * u64::from(shot.height) * 4;
        if shot.pixels.len() as u64 == wanted { Ok(shot) } else { Err(io::ErrorKind::InvalidData.into()) }
    }

    /// The file that others get.
    pub fn file(&self) -> &Path {
        self.saved.as_deref().unwrap_or(&self.image)
    }

    /// The thumbnail is gone, so nobody can ask for the pixels any more. The finished image stays for a day.
    pub fn let_go(&self) {
        let _ = fs::remove_file(self.folder.join(SHOT));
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
