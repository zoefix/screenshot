use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr;
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptHashData,
};
use windows::Win32::Storage::FileSystem::{
    FILE_SHARE_READ, GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::core::{HSTRING, w};

/// How long a virus scanner may look at the new file.
const PATIENCE: Duration = Duration::from_secs(10);

/// The installer while it arrives. Nobody else can even open it.
#[derive(Debug)]
pub struct Download {
    file: File,
    path: PathBuf,
}

/// The complete installer. Everybody can read it, as Windows has to when it starts it, but as long as this exists
/// nobody can change it, delete it, or put another one in its place. So what was checked is what runs.
#[derive(Debug)]
pub struct SetupFile {
    file: File,
    path: PathBuf,
}

impl Download {
    pub fn create(path: PathBuf) -> io::Result<Self> {
        let file = OpenOptions::new().write(true).create_new(true).share_mode(0).open(&path)?;
        Ok(Self { file, path })
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)
    }

    /// Windows does not start a file that is open for writing, so it has to be opened anew. Whatever happens in between
    /// shows in the checksum, which is taken afterwards.
    pub fn finish(self) -> io::Result<SetupFile> {
        let Self { file, path } = self;
        drop(file);
        let deadline = Instant::now() + PATIENCE;
        loop {
            match OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(&path) {
                Ok(file) => return Ok(SetupFile { file, path }),
                Err(_) if Instant::now() < deadline => sleep(Duration::from_millis(100)),
                Err(error) => return Err(error),
            }
        }
    }
}

impl SetupFile {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// SHA-256, in lowercase.
    pub fn checksum(&mut self) -> io::Result<String> {
        let mut sum = Sha256::new()?;
        let mut buffer = vec![0; 1 << 20];
        loop {
            let count = self.file.read(&mut buffer)?;
            if count == 0 {
                return Ok(sum.finish()?.iter().map(|byte| format!("{byte:02x}")).collect());
            }
            sum.update(&buffer[..count])?;
        }
    }

    /// The version that the file says it is. The tag of a release only claims one: somebody could put a new tag on an
    /// old installer, which has a valid signature as well.
    pub fn version(&self) -> Option<String> {
        version_of(&self.path)
    }
}

fn version_of(file: &Path) -> Option<String> {
    let path = HSTRING::from(file);
    // SAFETY: The sizes are those of the buffer, and what the last function finds is a part of it.
    let info = unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        let mut data = vec![0_u32; size as usize / 4 + 1];
        GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
        let (mut info, mut length) = (ptr::null_mut(), 0);
        VerQueryValueW(data.as_ptr().cast(), w!(r"\"), &mut info, &mut length).ok().ok()?;
        if (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        ptr::read_unaligned(info.cast::<VS_FIXEDFILEINFO>())
    };
    let (high, low) = (info.dwFileVersionMS, info.dwFileVersionLS);
    Some(format!("{}.{}.{}", high >> 16, high & 0xFFFF, low >> 16))
}

struct Sha256(BCRYPT_HASH_HANDLE);

impl Sha256 {
    fn new() -> io::Result<Self> {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        // SAFETY: Without a buffer for it, the system allocates what it needs.
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, None, None, 0).ok()? };
        Ok(Self(hash))
    }

    fn update(&mut self, bytes: &[u8]) -> io::Result<()> {
        // SAFETY: The hash is not finished yet.
        unsafe { BCryptHashData(self.0, bytes, 0).ok()? };
        Ok(())
    }

    fn finish(self) -> io::Result<[u8; 32]> {
        let mut sum = [0; 32];
        // SAFETY: Nobody can use the hash afterwards.
        unsafe { BCryptFinishHash(self.0, &mut sum, 0).ok()? };
        Ok(sum)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        // SAFETY: Nobody else has this handle.
        unsafe {
            let _ = BCryptDestroyHash(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn nobody_can_change_what_was_checked() {
        let path = std::env::temp_dir().join(format!("screenshot-setup-{}.exe", std::process::id()));
        let _ = fs::remove_file(&path);
        let mut download = Download::create(path.clone()).unwrap();
        download.write(b"ab").unwrap();
        assert!(File::open(&path).is_err(), "it is not complete yet");
        assert!(Download::create(path.clone()).is_err(), "somebody else has made this file");
        download.write(b"c").unwrap();

        let mut setup = download.finish().unwrap();
        assert_eq!(setup.checksum().unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        assert!(OpenOptions::new().write(true).open(&path).is_err());
        assert!(fs::rename(&path, path.with_extension("old")).is_err());
        assert!(fs::remove_file(&path).is_err());
        assert_eq!(setup.version(), None);

        drop(setup);
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn reads_the_version_of_a_program() {
        let library = Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\kernel32.dll");
        assert!(version_of(&library).unwrap().starts_with("10.0."));
    }
}
