//! Text that somebody takes from the clipboard.

use windows::Win32::Foundation::{HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;

/// More than anybody writes on a picture, in units of two bytes.
const LONGEST: usize = 1 << 16;

/// Nothing when there is no text, or while another program uses the clipboard.
pub fn text_on_clipboard(window: HWND) -> Option<String> {
    // SAFETY: The clipboard is closed again whatever happens, and its memory is read only while it is locked, no further than
    // it reaches.
    unsafe {
        OpenClipboard(Some(window)).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT.0.into()).ok().and_then(|handle| {
            let block = HGLOBAL(handle.0);
            let units = GlobalLock(block).cast::<u16>();
            if units.is_null() {
                return None;
            }
            let length = (GlobalSize(block) / 2).min(LONGEST);
            let all = std::slice::from_raw_parts(units, length);
            let end = all.iter().position(|&unit| unit == 0).unwrap_or(length);
            let text = String::from_utf16_lossy(&all[..end]);
            let _ = GlobalUnlock(block);
            Some(text)
        });
        let _ = CloseClipboard();
        text
    }
}
