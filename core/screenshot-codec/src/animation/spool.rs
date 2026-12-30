//! Keeps what can only be handed over once the whole file is known: a little of it in memory, everything else on the
//! disk.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Seek, Write as _};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, process};

use super::{Write, hand_over};
use crate::EncodeError;

/// Bytes that are read back at a time.
const PIECE: usize = 256 * 1024;

/// Names that are tried for a file before giving up.
const ATTEMPTS: usize = 100;

pub(super) struct Spool {
    /// The end of everything, up to `limit` bytes of it.
    memory: Vec<u8>,
    limit: usize,
    /// All that came before.
    disk: Option<Disk>,
    length: u64,
}

impl Spool {
    /// Nothing gets to the disk before there are more than `limit` bytes.
    pub(super) fn new(limit: usize) -> Self {
        Self { memory: Vec::new(), limit, disk: None, length: 0 }
    }

    /// Bytes in it.
    pub(super) fn length(&self) -> u64 {
        self.length
    }

    pub(super) fn append(&mut self, bytes: &[u8]) -> Result<(), EncodeError> {
        self.store(bytes).map_err(|_| EncodeError::Failed)
    }

    fn store(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.length += bytes.len() as u64;
        if self.memory.len() + bytes.len() <= self.limit {
            self.memory.extend_from_slice(bytes);
            return Ok(());
        }
        if self.disk.is_none() {
            self.disk = Some(Disk::create()?);
        }
        if let Some(disk) = &mut self.disk {
            disk.file.write_all(&self.memory)?;
            disk.file.write_all(bytes)?;
        }
        self.memory.clear();
        Ok(())
    }

    /// Hands over everything in the order in which it came. The spool is of no use afterwards.
    pub(super) fn hand_over(&mut self, write: &mut Write<'_>) -> Result<(), EncodeError> {
        if let Some(disk) = &mut self.disk {
            disk.file.rewind().map_err(|_| EncodeError::Failed)?;
            let mut piece = vec![0; PIECE];
            loop {
                match disk.file.read(&mut piece) {
                    Ok(0) => break,
                    Ok(count) => hand_over(&piece[..count], write)?,
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(_) => return Err(EncodeError::Failed),
                }
            }
        }
        if self.memory.is_empty() { Ok(()) } else { hand_over(&self.memory, write) }
    }
}

/// A file that nobody else can read, and that is gone with this process at the latest.
struct Disk {
    file: File,
    /// Only where a file that is open cannot be deleted. Comes after the file, which is closed first.
    _leftover: Option<Leftover>,
}

struct Leftover(PathBuf);

impl Drop for Leftover {
    fn drop(&mut self) {
        // Nobody could do anything about a failure.
        let _ = fs::remove_file(&self.0);
    }
}

impl Disk {
    fn create() -> io::Result<Self> {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let mut options = File::options();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        for _ in 0..ATTEMPTS {
            let number = COUNT.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!("screenshot-animation-{}-{number}", process::id()));
            let file = match options.open(&path) {
                // Another process with the same number has left it behind.
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                file => file?,
            };
            let leftover = if cfg!(unix) {
                fs::remove_file(&path)?;
                None
            } else {
                Some(Leftover(path))
            };
            return Ok(Self { file, _leftover: leftover });
        }
        Err(ErrorKind::AlreadyExists.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything that comes back out of the spool.
    fn drain(spool: &mut Spool) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut write = |piece: &[u8]| {
            assert!(!piece.is_empty());
            bytes.extend_from_slice(piece);
            true
        };
        spool.hand_over(&mut write).unwrap();
        bytes
    }

    #[test]
    fn gives_everything_back_in_order() {
        for (limit, is_on_disk) in [(1 << 20, false), (1000, true), (0, true)] {
            let mut spool = Spool::new(limit);
            let mut expected = Vec::new();
            for length in [0, 1, 700, 299, 1, 5000, 3, 400_000, 8] {
                let bytes: Vec<u8> = (0..length).map(|index| (index * 7 + length) as u8).collect();
                spool.append(&bytes).unwrap();
                expected.extend(bytes);
                assert!(spool.memory.len() <= limit);
            }
            assert_eq!(spool.disk.is_some(), is_on_disk);
            assert_eq!(spool.length(), expected.len() as u64);
            assert!(drain(&mut spool) == expected);
        }
        assert!(drain(&mut Spool::new(9)).is_empty());
    }

    #[test]
    fn stops_when_nobody_takes_the_bytes() {
        for limit in [10, 1000] {
            let mut spool = Spool::new(limit);
            spool.append(&[7; 100]).unwrap();
            assert_eq!(spool.hand_over(&mut |_: &[u8]| false), Err(EncodeError::Failed));
        }
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_finds_the_file() {
        use std::os::unix::fs::MetadataExt;

        let disk = Disk::create().unwrap();
        let metadata = disk.file.metadata().unwrap();
        assert_eq!(metadata.mode() & 0o777, 0o600);
        assert_eq!(metadata.nlink(), 0);
    }
}
