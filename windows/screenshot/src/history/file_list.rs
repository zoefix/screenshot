//! Several files on the clipboard, as the File Explorer puts them there.

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_HDROP;

/// Of the structure DROPFILES: where the names begin, a position and whether it counts, and that the names are UTF-16.
const HEADER: [u32; 5] = [20, 0, 0, 0, 1];

/// Each name ends with a zero, and another one ends the list.
fn list(files: &[PathBuf]) -> Vec<u8> {
    let names = files.iter().flat_map(|file| file.as_os_str().encode_wide().chain([0]));
    let names = names.chain([0]).flat_map(u16::to_le_bytes);
    HEADER.into_iter().flat_map(u32::to_le_bytes).chain(names).collect()
}

/// Replaces what is on the clipboard. Whether that has worked: another program may just be using it.
pub fn copy_files(window: HWND, files: &[PathBuf]) -> bool {
    let bytes = list(files);
    // SAFETY: The block has room for all bytes and is locked while they are written. Once the clipboard has taken it, it
    // belongs to the system. The clipboard is closed again whatever happens.
    unsafe {
        let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else { return false };
        let is_taken = fill(block, &bytes) && OpenClipboard(Some(window)).is_ok() && {
            let result = EmptyClipboard().and_then(|()| SetClipboardData(CF_HDROP.0.into(), Some(HANDLE(block.0))));
            let _ = CloseClipboard();
            result.is_ok()
        };
        if !is_taken {
            let _ = GlobalFree(Some(block));
        }
        is_taken
    }
}

/// # Safety
///
/// The block needs room for all bytes.
unsafe fn fill(block: HGLOBAL, bytes: &[u8]) -> bool {
    // SAFETY: The caller makes sure that there is enough room.
    unsafe {
        let target = GlobalLock(block).cast::<u8>();
        if target.is_null() {
            return false;
        }
        target.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
        // The result only says whether somebody else still has it locked.
        let _ = GlobalUnlock(block);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_has_the_form_that_windows_knows() {
        let bytes = list(&[PathBuf::from(r"C:\a"), PathBuf::from("圖")]);
        assert_eq!(bytes[..20], [20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        let units: Vec<u16> = bytes[20..].as_chunks::<2>().0.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
        assert_eq!(String::from_utf16(&units).unwrap(), "C:\\a\0圖\0\0");
    }
}
