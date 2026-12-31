//! Handing the file of a thumbnail to other programs.

use std::path::Path;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_NONE, IDropSource};
use windows::Win32::UI::Shell::{
    BHID_DataObject, ILCreateFromPathW, ILFree, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop,
    SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, Result, w};

/// Lets the user drop the file somewhere. Returns once that is decided, and whether somebody has taken it.
pub fn drag(window: HWND, file: &Path) -> Result<bool> {
    // SAFETY: The window belongs to this thread, which has initialized OLE.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file), None)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        let effect = SHDoDragDrop(Some(window), &data, None::<&IDropSource>, DROPEFFECT_COPY)?;
        Ok(effect != DROPEFFECT_NONE)
    }
}

/// With the program that the user has for it.
pub fn open(path: &Path) {
    // SAFETY: Only names a file or folder of this app, and no arguments.
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// In its folder.
pub fn reveal(file: &Path) {
    // SAFETY: The list that names the file is freed afterwards.
    unsafe {
        let list = ILCreateFromPathW(&HSTRING::from(file));
        if !list.is_null() {
            let _ = SHOpenFolderAndSelectItems(list, None, 0);
            ILFree(Some(list));
        }
    }
}
