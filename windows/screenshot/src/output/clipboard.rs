//! The clipboard of the system.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};
use windows::core::{Error, Result, w};

/// Memory that the clipboard can take over.
#[derive(Debug)]
struct Block(HGLOBAL);

impl Block {
    fn new(bytes: &[u8]) -> Result<Self> {
        Self::filled(bytes.len(), |block| {
            block.copy_from_slice(bytes);
            Ok(())
        })
    }

    /// Everything that is in a file, which is never anywhere else in memory.
    fn of_file(file: &Path) -> Result<Self> {
        let mut file = File::open(file)?;
        let too_large = |_| Error::from(std::io::Error::from(ErrorKind::FileTooLarge));
        let length = usize::try_from(file.metadata()?.len()).map_err(too_large)?;
        Self::filled(length, |block| file.read_exact(block).map_err(Error::from))
    }

    fn filled(length: usize, fill: impl FnOnce(&mut [u8]) -> Result<()>) -> Result<Self> {
        // SAFETY: The block has so many bytes, all of them zero, and is locked while they are written.
        unsafe {
            let block = Self(GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, length)?);
            let target = GlobalLock(block.0).cast::<u8>();
            if target.is_null() {
                return Err(Error::from_thread());
            }
            let result = fill(std::slice::from_raw_parts_mut(target, length));
            // The result only says whether somebody else still has it locked.
            let _ = GlobalUnlock(block.0);
            result.map(|()| block)
        }
    }

    fn give(self, format: u32) -> Result<()> {
        // SAFETY: From here on the memory belongs to the system.
        unsafe { SetClipboardData(format, Some(HANDLE(self.0.0)))? };
        std::mem::forget(self);
        Ok(())
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: Nobody has taken the memory.
        unsafe {
            let _ = GlobalFree(Some(self.0));
        }
    }
}

/// A finished image that only has to be put on the clipboard.
#[derive(Debug)]
pub struct Parcel {
    png: Block,
    /// Very long images have none.
    bitmap: Option<Block>,
}

// SAFETY: The memory belongs to nobody else, and any thread may free it.
unsafe impl Send for Parcel {}

impl Parcel {
    /// `bitmap` is a device independent one, for programs that do not know PNG. That of a very long image is empty.
    pub fn new(png: &[u8], bitmap: &[u8]) -> Result<Self> {
        let bitmap = (!bitmap.is_empty()).then(|| Block::new(bitmap)).transpose()?;
        Ok(Self { png: Block::new(png)?, bitmap })
    }

    /// The same with what is in files.
    pub fn of_files(png: &Path, bitmap: Option<&Path>) -> Result<Self> {
        Ok(Self { png: Block::of_file(png)?, bitmap: bitmap.map(Block::of_file).transpose()? })
    }

    /// Replaces what is on the clipboard. `window` has to belong to this thread. Another program may just be reading the
    /// clipboard, and then the parcel comes back.
    pub fn deliver(self, window: HWND) -> std::result::Result<Result<()>, Self> {
        // SAFETY: The clipboard is closed again whatever happens.
        unsafe {
            if OpenClipboard(Some(window)).is_err() {
                return Err(self);
            }
            let result = EmptyClipboard().and_then(|()| {
                // Programs take the first format that they know, and this one can be transparent.
                self.png.give(RegisterClipboardFormatW(w!("PNG")))?;
                self.bitmap.map_or(Ok(()), |bitmap| bitmap.give(CF_DIB.0.into()))
            });
            let closed = CloseClipboard();
            Ok(result.and(closed))
        }
    }
}

/// Replaces what is on the clipboard by a few words. Whether that has worked: another program may just be using it.
pub fn copy_text(window: HWND, text: &str) -> bool {
    let bytes: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    let Ok(block) = Block::new(&bytes) else { return false };
    // SAFETY: The clipboard is closed again whatever happens.
    unsafe {
        if OpenClipboard(Some(window)).is_err() {
            return false;
        }
        let result = EmptyClipboard().and_then(|()| block.give(CF_UNICODETEXT.0.into()));
        CloseClipboard().and(result).is_ok()
    }
}
