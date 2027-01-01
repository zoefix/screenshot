//! Handing the file of a thumbnail to other programs.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::{IStorageItem, StorageFile};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_NONE, IDropSource};
use windows::Win32::UI::Shell::{
    BHID_DataObject, FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING,
    IDataTransferManagerInterop, ILCreateFromPathW, ILFree, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop,
    SHFILEOPSTRUCTW, SHFileOperationW, SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNORMAL, SetForegroundWindow};
use windows::core::{HSTRING, Interface, PCWSTR, Ref, Result, factory, w};
use windows_collections::IIterable;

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

/// What the share panel needs of a file. The system takes a moment for it, so this belongs on another thread.
pub fn shareable(file: &Path) -> Result<StorageFile> {
    windows::core::init_mta()?;
    StorageFile::GetFileFromPathAsync(&HSTRING::from(file))?.join()
}

/// A file for the panel, which asks for it when it is ready.
struct Offer(IStorageItem);
// SAFETY: Files of the Windows Runtime are agile.
unsafe impl Send for Offer {}
// SAFETY: As above.
unsafe impl Sync for Offer {}

impl Offer {
    fn hand_over(&self, request: Ref<'_, DataRequestedEventArgs>) -> Result<()> {
        let data = request.ok()?.Request()?.Data()?;
        data.Properties()?.SetTitle(&self.0.Name()?)?;
        data.SetStorageItemsReadOnly(&IIterable::from_marshaled(vec![Some(self.0.clone())])?)
    }
}

/// Opens the panel of the system that sends a file to other programs and people.
pub fn share(window: HWND, file: &StorageFile) -> Result<()> {
    let makers = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    let offer = Offer(file.cast()?);
    // SAFETY: The window belongs to this thread.
    unsafe {
        let manager: DataTransferManager = makers.GetForWindow(window)?;
        manager.DataRequested(&TypedEventHandler::new(move |_, request| offer.hand_over(request)))?;
        // The panel comes only for the window in front.
        let _ = SetForegroundWindow(window);
        makers.ShowShareUIForWindow(window)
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

/// Puts a file into the recycle bin, from where the user can take it back. Where there is none, the system asks first.
/// This may take a moment, so it belongs on another thread.
pub fn recycle(file: &Path) {
    // The names end with an empty one.
    let names: Vec<u16> = file.as_os_str().encode_wide().chain([0, 0]).collect();
    let flags = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT | FOF_NOERRORUI;
    let mut order = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(names.as_ptr()),
        fFlags: flags.0 as u16,
        ..Default::default()
    };
    // SAFETY: The structure is complete, and the names live until the call returns.
    unsafe { SHFileOperationW(&mut order) };
}
