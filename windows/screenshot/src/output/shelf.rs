//! Pixels that nobody looks at right now. They are in files, so that they take up no memory.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use screenshot_output::{Shot, shrunk};

/// Width, height, pixels per point, and whether there are transparent corners. The pixels follow.
const HEADER: usize = 17;
const SHOT: &str = "shot";

/// A folder that nobody else has, in the one for images that are needed for a while. Whatever is left there vanishes
/// after a day.
pub fn new_folder(place: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(place)?;
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    for number in since.. {
        let folder = place.join(format!("{number:x}"));
        match fs::create_dir(&folder) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            result => return result.map(|()| folder),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

pub fn write_shot(file: &Path, shot: &Shot) -> io::Result<()> {
    write(file, (shot.width, shot.height), shot.scale, shot.is_shaped, &shot.pixels)
}

fn write(file: &Path, size: (u32, u32), scale: f64, is_shaped: bool, pixels: &[u8]) -> io::Result<()> {
    let mut header = Vec::with_capacity(HEADER);
    header.extend(size.0.to_le_bytes());
    header.extend(size.1.to_le_bytes());
    header.extend(scale.to_le_bytes());
    header.push(is_shaped.into());
    let mut file = File::create(file)?;
    file.write_all(&header)?;
    file.write_all(pixels)
}

pub fn read_shot(file: &Path) -> io::Result<Shot> {
    let mut file = File::open(file)?;
    let mut header = [0; HEADER];
    file.read_exact(&mut header)?;
    let mut shot = about(&header).ok_or(ErrorKind::InvalidData)?;
    let length = file.metadata()?.len().saturating_sub(HEADER as u64);
    if length != u64::from(shot.width) * u64::from(shot.height) * 4 {
        return Err(ErrorKind::InvalidData.into());
    }
    shot.pixels = vec![0; length as usize];
    file.read_exact(&mut shot.pixels)?;
    Ok(shot)
}

/// Everything but the pixels.
fn about(header: &[u8; HEADER]) -> Option<Shot> {
    let width = u32::from_le_bytes(*header.first_chunk()?);
    let height = u32::from_le_bytes(*header[4..].first_chunk()?);
    let scale = f64::from_le_bytes(*header[8..].first_chunk()?);
    Some(Shot { pixels: Vec::new(), width, height, scale, is_shaped: header[16] != 0 })
}

/// A shot in a file, which vanishes together with this.
#[derive(Debug)]
struct Stowed {
    /// There until it is dropped.
    file: Option<File>,
    folder: PathBuf,
}

impl Stowed {
    /// The pixels from one of them on. Any thread may ask at any time.
    fn read(&self, mut bytes: &mut [u8], first: usize) -> io::Result<()> {
        let file = self.file.as_ref().ok_or(ErrorKind::NotFound)?;
        let mut at = (HEADER + first * 4) as u64;
        while !bytes.is_empty() {
            let count = file.seek_read(bytes, at)?;
            if count == 0 {
                return Err(ErrorKind::UnexpectedEof.into());
            }
            bytes = &mut bytes[count..];
            at += count as u64;
        }
        Ok(())
    }
}

impl Drop for Stowed {
    fn drop(&mut self) {
        // The system deletes nothing that is open.
        self.file = None;
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// A picture that somebody may want to have in any size for a long time. It is in memory only until it is in a file,
/// and if the disk is full, it stays there.
#[derive(Debug, Clone)]
pub struct Original {
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
    pub is_shaped: bool,
    pixels: Pixels,
}

#[derive(Debug, Clone)]
enum Pixels {
    Here(Arc<Vec<u8>>),
    Stowed(Arc<Stowed>),
}

impl Original {
    pub fn new(shot: Shot) -> Self {
        let Shot { pixels, width, height, scale, is_shaped } = shot;
        Self { width, height, scale, is_shaped, pixels: Pixels::Here(Arc::new(pixels)) }
    }

    /// The same in a file of its own.
    pub fn stowed(&self, place: &Path) -> io::Result<Self> {
        let Pixels::Here(pixels) = &self.pixels else { return Ok(self.clone()) };
        let mut stowed = Stowed { file: None, folder: new_folder(place)? };
        let path = stowed.folder.join(SHOT);
        write(&path, (self.width, self.height), self.scale, self.is_shaped, pixels)?;
        stowed.file = Some(File::open(&path)?);
        Ok(Self { pixels: Pixels::Stowed(Arc::new(stowed)), ..*self })
    }

    pub fn shot(&self) -> io::Result<Shot> {
        let pixels = self.sized((self.width, self.height))?;
        Ok(Shot { pixels, width: self.width, height: self.height, scale: self.scale, is_shaped: self.is_shaped })
    }

    /// The picture with so many pixels, which are never more than it has. Of a file, no more than some rows are ever in
    /// memory.
    pub fn sized(&self, size: (u32, u32)) -> io::Result<Vec<u8>> {
        let width = self.width as usize;
        let read = |first: usize, bytes: &mut [u8]| match &self.pixels {
            Pixels::Here(pixels) => {
                bytes.copy_from_slice(&pixels[first * 4..][..bytes.len()]);
                Ok(())
            }
            Pixels::Stowed(stowed) => stowed.read(bytes, first),
        };
        if size == (self.width, self.height) {
            let mut pixels = vec![0; width * self.height as usize * 4];
            return read(0, &mut pixels).map(|()| pixels);
        }
        let has_failed = AtomicBool::new(false);
        let row = |y: usize, line: &mut [[u8; 4]]| {
            if read(y * width, line.as_flattened_mut()).is_err() {
                has_failed.store(true, Ordering::Relaxed);
            }
        };
        let pixels = shrunk((self.width, self.height), size, row).ok_or(ErrorKind::OutOfMemory)?;
        if has_failed.into_inner() { Err(ErrorKind::UnexpectedEof.into()) } else { Ok(pixels) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eight by six pixels, each of which knows its place.
    fn shot() -> Shot {
        let pixels = (0..6_u8).flat_map(|y| (0..8_u8).flat_map(move |x| [x * 10, y * 10, 0, 255])).collect();
        Shot { pixels, width: 8, height: 6, scale: 1.5, is_shaped: true }
    }

    #[test]
    fn a_picture_is_the_same_wherever_it_is() {
        let place = std::env::temp_dir().join(format!("screenshot-shelf-{}", std::process::id()));
        let here = Original::new(shot());
        let stowed = here.stowed(&place).unwrap();
        for original in [&here, &stowed] {
            assert_eq!(original.shot().unwrap(), shot());
            let small = original.sized((4, 3)).unwrap();
            assert_eq!((small.len(), &small[..4]), (48, &[5, 5, 0, 255][..]));
            assert!(original.sized((9, 6)).is_err(), "nobody wants more pixels than there are");
        }
        assert_eq!(fs::read_dir(&place).unwrap().count(), 1);
        drop(stowed);
        assert_eq!(fs::read_dir(&place).unwrap().count(), 0);

        let file = new_folder(&place).unwrap().join(SHOT);
        write_shot(&file, &shot()).unwrap();
        assert_eq!(read_shot(&file).unwrap(), shot());
        File::options().write(true).open(&file).unwrap().set_len(100).unwrap();
        assert!(read_shot(&file).is_err());
        fs::remove_dir_all(&place).unwrap();
    }
}
