//! Pictures that other programs have put on the clipboard.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use screenshot_output::Foreign;
use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_DIBV5, CF_HDROP};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::w;

/// Another program may have the clipboard for a moment.
const TRIES: u32 = 50;
const AGAIN: Duration = Duration::from_millis(20);
/// Larger than the bitmap of any screen, in bytes.
const LARGEST: usize = 1 << 28;
/// The system tells how many files there are when somebody asks for this one.
const COUNT: u32 = u32::MAX;

/// The picture on the clipboard, or a single file that somebody has copied. Belongs on a thread of its own, because it
/// waits for other programs.
pub fn copied_picture() -> Option<Foreign> {
    for _ in 0..TRIES {
        // SAFETY: The clipboard is closed again, and what is read there is copied before that.
        unsafe {
            if OpenClipboard(None).is_ok() {
                let picture = picture().or_else(|| file());
                let _ = CloseClipboard();
                return picture;
            }
        }
        sleep(AGAIN);
    }
    None
}

/// The best format comes first: a PNG says what is transparent, and the newer bitmap may do so.
///
/// # Safety
///
/// The clipboard has to be open.
unsafe fn picture() -> Option<Foreign> {
    // SAFETY: The caller sees to it.
    unsafe {
        let png = RegisterClipboardFormatW(w!("PNG"));
        let bitmap = |format: u16| bytes(format.into()).map(Foreign::Bitmap);
        bytes(png).map(Foreign::Bytes).or_else(|| bitmap(CF_DIBV5.0)).or_else(|| bitmap(CF_DIB.0))
    }
}

/// # Safety
///
/// The clipboard has to be open.
unsafe fn bytes(format: u32) -> Option<Vec<u8>> {
    // SAFETY: The memory belongs to the clipboard. It is read only while it is locked, and only as far as it reaches.
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let length = GlobalSize(memory);
        if length == 0 || length > LARGEST {
            return None;
        }
        let start = GlobalLock(memory).cast::<u8>();
        let bytes = (!start.is_null()).then(|| std::slice::from_raw_parts(start, length).to_vec());
        let _ = GlobalUnlock(memory);
        bytes
    }
}

/// # Safety
///
/// The clipboard has to be open.
unsafe fn file() -> Option<Foreign> {
    // SAFETY: The list belongs to the clipboard, and the system gets the length along with the place for the name.
    let path = unsafe {
        let list = HDROP(GetClipboardData(CF_HDROP.0.into()).ok()?.0);
        if DragQueryFileW(list, COUNT, None) != 1 {
            return None;
        }
        // Without the zero at the end, for which there has to be room.
        let mut name = vec![0; DragQueryFileW(list, 0, None) as usize + 1];
        let length = DragQueryFileW(list, 0, Some(&mut name)) as usize;
        PathBuf::from(OsString::from_wide(&name[..length.min(name.len())]))
    };
    path.is_file().then_some(Foreign::File(path))
}
