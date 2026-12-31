//! The clipboard of the system.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};
use windows::core::{Result, w};

/// Memory that the clipboard can take over.
#[derive(Debug)]
struct Block(HGLOBAL);

impl Block {
    fn new(bytes: &[u8]) -> Result<Self> {
        // SAFETY: The block has room for all bytes, and is locked while they are written.
        unsafe {
            let block = Self(GlobalAlloc(GMEM_MOVEABLE, bytes.len())?);
            let target = GlobalLock(block.0).cast::<u8>();
            if target.is_null() {
                return Err(windows::core::Error::from_thread());
            }
            target.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            // The result only says whether somebody else still has it locked.
            let _ = GlobalUnlock(block.0);
            Ok(block)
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
    bitmap: Block,
}

// SAFETY: The memory belongs to nobody else, and any thread may free it.
unsafe impl Send for Parcel {}

impl Parcel {
    /// `bitmap` is a device independent one, for programs that do not know PNG.
    pub fn new(png: &[u8], bitmap: &[u8]) -> Result<Self> {
        Ok(Self { png: Block::new(png)?, bitmap: Block::new(bitmap)? })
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
                self.bitmap.give(CF_DIB.0.into())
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
