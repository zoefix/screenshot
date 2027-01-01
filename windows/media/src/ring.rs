//! The last seconds of a display on the disk. Every piece has a file of its own, which is deleted as soon as it is too
//! old.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use crate::disk::Shelf;
use crate::film::{Blocks, Film, Kind, Medium, Part, Piece, Sample, Track, moments_at};
use crate::plan::Written;

/// What the files have at the end of their names.
const ENDING: &str = "piece";
/// Units of a movie in a second.
const SECOND: u64 = 90_000;

/// A piece on the disk. Its file goes with it.
#[derive(Debug)]
pub struct Kept {
    entry: Option<Arc<[u8]>>,
    parts: Vec<KeptPart>,
    file: Mutex<File>,
    path: PathBuf,
}

/// All of a part but its data.
#[derive(Debug)]
struct KeptPart {
    start: u64,
    samples: Vec<Sample>,
}

impl Kept {
    fn write(piece: Piece, path: PathBuf) -> io::Result<Self> {
        let mut file = create(&path)?;
        for bytes in piece.parts.iter().flat_map(|part| part.data.parts()) {
            file.write_all(bytes)?;
        }
        let part = |part: Part| KeptPart { start: part.start, samples: part.samples };
        let parts = piece.parts.into_iter().map(part).collect();
        Ok(Self { entry: piece.entry, parts, file: Mutex::new(file), path })
    }

    fn read(&self) -> io::Result<Piece> {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        file.seek(SeekFrom::Start(0))?;
        let parts = self.parts.iter().map(|KeptPart { start, samples }| {
            let mut data = Blocks::default();
            data.read(&mut *file, samples.iter().map(|sample| sample.size as usize).sum())?;
            Ok(Part { start: *start, samples: samples.clone(), data })
        });
        let parts = parts.collect::<io::Result<_>>()?;
        Ok(Piece { entry: self.entry.clone(), parts })
    }

    /// When it begins, in units of a movie. Every piece begins with a picture.
    pub fn begin(&self) -> u64 {
        self.parts.first().map_or(0, |part| part.start)
    }

    pub fn end(&self) -> u64 {
        let length = |part: &KeptPart| part.samples.iter().map(|sample| u64::from(sample.duration)).sum::<u64>();
        self.parts.first().map_or(0, |part| part.start + length(part))
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        // Windows also does so by itself as soon as the file is closed.
        let _ = fs::remove_file(&self.path);
    }
}

/// The system deletes the file when it is closed, also if this process comes to a sudden end. As long as there is
/// enough memory it does not even bother the disk with it.
#[cfg(windows)]
fn create(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;

    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_TEMPORARY, FILE_FLAG_DELETE_ON_CLOSE};

    File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .attributes(FILE_ATTRIBUTE_TEMPORARY.0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(path)
}

#[cfg(not(windows))]
fn create(path: &Path) -> io::Result<File> {
    File::options().read(true).write(true).create_new(true).open(path)
}

#[derive(Debug)]
pub struct Ring {
    folder: PathBuf,
    /// In units of a movie.
    length: u64,
    kept: VecDeque<Arc<Kept>>,
    /// Of all pieces there ever were.
    count: u64,
    bytes: u64,
}

impl Ring {
    /// Also deletes what another process has left behind in this folder.
    pub fn new(folder: &Path, seconds: u32) -> io::Result<Self> {
        for file in fs::read_dir(folder)?.flatten() {
            let path = file.path();
            if path.extension().is_some_and(|ending| ending == ENDING) {
                fs::remove_file(path)?;
            }
        }
        let length = u64::from(seconds) * SECOND;
        Ok(Self { folder: folder.to_owned(), length, kept: VecDeque::new(), count: 0, bytes: 0 })
    }

    /// All that there is at the moment. The files stay for as long as somebody has this.
    pub fn kept(&self) -> Vec<Arc<Kept>> {
        self.kept.iter().cloned().collect()
    }
}

impl Shelf for Ring {
    fn put(&mut self, piece: Piece) -> io::Result<()> {
        self.count += 1;
        let (path, size) = (self.folder.join(format!("{}.{ENDING}", self.count)), piece.size());
        let kept = Kept::write(piece, path)?;
        let oldest = kept.end().saturating_sub(self.length);
        while self.kept.pop_front_if(|first| first.end() <= oldest).is_some() {}
        self.kept.push_back(Arc::new(kept));
        self.bytes += size;
        Ok(())
    }

    /// Of everything there ever was.
    fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// Makes a movie of pieces that follow each other, without encoding anything again. `tracks` are those of the whole
/// replay.
pub fn assemble(kept: &[Arc<Kept>], tracks: &[Track], medium: impl Medium) -> io::Result<Written> {
    let first = kept.first().ok_or_else(|| io::Error::other("nothing has been kept"))?;
    let starts: Vec<u64> = first.parts.iter().map(|part| part.start).collect();
    let tracks = tracks.iter().zip(&starts).map(|(track, start)| {
        // A sound begins with the stretch in which the first picture appears, and a little of it is too early.
        let early = (moments_at(first.begin()) + u64::from(track.lead)).saturating_sub(*start);
        Track { lead: if track.kind == Kind::Sound { early as u32 } else { 0 }, ..track.clone() }
    });
    let mut film = Film::new(medium, tracks.collect());
    for kept in kept {
        let mut piece = kept.read()?;
        for (part, start) in piece.parts.iter_mut().zip(&starts) {
            part.start = part.start.saturating_sub(*start);
        }
        film.add(&piece)?;
    }
    film.finish(None)
}

#[cfg(test)]
mod tests {
    use screenshot_recording::Codec;

    use super::*;
    use crate::clock;
    use crate::film::{Gatherer, Parameters, Rhythm, Stream, repair};

    /// Vanishes with the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("screenshot-ring-{}-{name}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn files(&self) -> Vec<String> {
            let names = fs::read_dir(&self.0).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<String> = names.collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Ten pictures and a little more sound in each of so many seconds.
    fn pieces(seconds: i64) -> Vec<Piece> {
        let stream = Stream { parameters: Parameters::new(Codec::H264), header: None, size: (64, 64) };
        let mut gatherer = Gatherer::new(Rhythm::Keys, Some(stream), 1, 0);
        let key = [0, 0, 1, 0x67, 100, 0, 51, 0, 0, 1, 0x68, 0xee, 1, 1, 0, 0, 1, 0x65, 9, 9];
        let (mut pieces, mut heard) = (Vec::new(), 0);
        for index in 0..seconds * 10 {
            let picture = if index % 10 == 0 { &key[..] } else { &[0, 0, 1, 0x41, 9] };
            pieces.extend(gatherer.add_picture(picture, index * clock::SECOND / 10).unwrap());
            while heard * 1024 < index * 4800 {
                assert!(gatherer.add_sound(0, &[heard as u8 | 1; 3]).is_none());
                heard += 1;
            }
        }
        pieces.extend(gatherer.finish(seconds * clock::SECOND));
        pieces
    }

    #[test]
    fn what_is_too_old_goes_at_once() {
        let folder = Folder::new("old");
        fs::write(folder.0.join("7.piece"), "from before").unwrap();
        fs::write(folder.0.join("other"), "not ours").unwrap();
        let mut ring = Ring::new(&folder.0, 3).unwrap();
        assert_eq!(folder.files(), ["other"]);
        for piece in pieces(8) {
            ring.put(piece).unwrap();
        }
        assert_eq!(folder.files(), ["6.piece", "7.piece", "8.piece", "other"]);
        // Somebody still needs the first one of these.
        let kept = ring.kept().swap_remove(0);
        assert_eq!((kept.begin(), kept.end()), (5 * SECOND, 6 * SECOND));
        drop(ring);
        assert_eq!(folder.files(), ["6.piece", "other"]);
        drop(kept);
        assert_eq!(folder.files(), ["other"]);
    }

    #[test]
    fn a_movie_can_be_made_of_it() {
        let folder = Folder::new("movie");
        let mut ring = Ring::new(&folder.0, 3).unwrap();
        pieces(8).into_iter().for_each(|piece| ring.put(piece).unwrap());
        let tracks = [Track::pictures((64, 64)), Track::sound(&[0x11, 0x90], 160_000, 0)];
        let path = folder.0.join("movie.mp4");
        let medium = File::options().read(true).write(true).create(true).truncate(true).open(&path).unwrap();
        let written = assemble(&ring.kept(), &tracks, medium).unwrap();
        assert_eq!((written.pictures, written.seconds), (30, 3.0));
        assert_eq!(repair(&path).unwrap(), written);
        // Sounds come after the pictures. When the one at five seconds came, which are 240,000 moments, they had got to
        // 235,520, so as much of what was heard before is in the first piece, and nobody plays it.
        let bytes = fs::read(&path).unwrap();
        let edit = bytes.windows(4).rposition(|name| name == b"elst").unwrap();
        assert_eq!(bytes[edit + 16..edit + 20], 4480_u32.to_be_bytes());
        assert!(assemble(&[], &tracks, File::open(&path).unwrap()).is_err());
    }
}
