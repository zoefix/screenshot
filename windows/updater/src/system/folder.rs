use std::fs;
use std::io::{self, ErrorKind};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr;
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{CreateDirectoryW, GetDiskFreeSpaceExW};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR, w};

/// The entry of the setup in the list of installed apps. It has the `AppId` of `Setup.iss` in its name.
const ENTRY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\io.github.zoefix.screenshot_is1");

/// A new folder for one update, which only this user can enter. It goes together with everything in it.
#[derive(Debug)]
pub struct Workspace {
    folder: PathBuf,
}

impl Workspace {
    pub fn create() -> io::Result<Self> {
        let home = home()?;
        fs::create_dir_all(&home)?;
        let folder = home.join(format!("{:?}", GUID::new()?));
        create_private(&folder)?;
        Ok(Self { folder })
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    /// In bytes, as far as this user may use them.
    pub fn free_space(&self) -> io::Result<u64> {
        let mut free = 0;
        // SAFETY: The text and the number are there during the call.
        unsafe { GetDiskFreeSpaceExW(&HSTRING::from(self.folder.as_path()), Some(&mut free), None, None)? };
        Ok(free)
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        // A program that has just ended keeps its file for a moment. What still stays then goes with the next update.
        for _ in 0..20 {
            if fs::remove_dir_all(&self.folder).is_ok() {
                return;
            }
            sleep(Duration::from_millis(100));
        }
    }
}

/// Deletes what earlier updates have left. Returns false if some of it is still in use.
pub fn clear_workspaces() -> bool {
    let Ok(home) = home() else { return true };
    match fs::remove_dir_all(home) {
        Err(error) => error.kind() == ErrorKind::NotFound,
        Ok(()) => true,
    }
}

fn home() -> io::Result<PathBuf> {
    // SAFETY: The system allocates the text, and it is freed once it was copied.
    let local = unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KNOWN_FOLDER_FLAG(0), None)?;
        let copy = path.to_string();
        CoTaskMemFree(Some(path.0.cast_const().cast()));
        copy.map_err(|_| ErrorKind::InvalidFilename)?
    };
    Ok(Path::new(&local).join("Screenshot").join("Update"))
}

/// Whatever the folders above allow, nobody but this user and the system may enter.
fn create_private(folder: &Path) -> windows::core::Result<()> {
    let rules = HSTRING::from(format!("D:P(A;OICI;FA;;;{})(A;OICI;FA;;;SY)", user()?));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: The system allocates the descriptor, and it is freed once the folder is there.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&rules, SDDL_REVISION_1, &mut descriptor, None)?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let result = CreateDirectoryW(&HSTRING::from(folder), Some(&attributes));
        LocalFree(Some(HLOCAL(descriptor.0)));
        result
    }
}

/// The user this process belongs to, as Windows writes it in such rules: S-1-5-21-…
fn user() -> windows::core::Result<String> {
    // SAFETY: The buffer has room for the longest identity there is, 68 bytes, after the structure that points to it.
    // Both live until the text was made, which is freed once it was copied.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let token = OwnedHandle::from_raw_handle(token.0);
        let (mut buffer, mut length) = ([0_u64; 16], 0);
        let size = size_of_val(&buffer) as u32;
        let place = buffer.as_mut_ptr();
        GetTokenInformation(HANDLE(token.as_raw_handle()), TokenUser, Some(place.cast()), size, &mut length)?;
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(ptr::read(place.cast::<TOKEN_USER>()).User.Sid, &mut text)?;
        let copy = text.to_string();
        LocalFree(Some(HLOCAL(text.0.cast())));
        Ok(copy?)
    }
}

/// Whether the setup would put a new version into this folder. It would not if somebody has copied the app, or built
/// it.
pub fn is_installed(folder: &Path) -> bool {
    let mut text = [0_u16; 2048];
    let mut size = size_of_val(&text) as u32;
    // SAFETY: The size is that of the place, and counts bytes.
    let result = unsafe {
        let place = Some(text.as_mut_ptr().cast());
        RegGetValueW(HKEY_CURRENT_USER, ENTRY, w!("InstallLocation"), RRF_RT_REG_SZ, None, place, Some(&mut size))
    };
    if result != ERROR_SUCCESS {
        return false;
    }
    let installed = String::from_utf16_lossy(text.split(|&unit| unit == 0).next().unwrap_or_default());
    // Both in the form that the system gives them, whatever they are called here.
    let is_same = |one: PathBuf| folder.canonicalize().is_ok_and(|other| one == other);
    Path::new(&installed).canonicalize().is_ok_and(is_same)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_folder_and_leaves_nothing() {
        let workspace = Workspace::create().unwrap();
        let folder = workspace.folder.clone();
        fs::write(workspace.file("file"), "content").unwrap();
        assert_eq!(fs::read_to_string(folder.join("file")).unwrap(), "content");
        assert!(workspace.free_space().unwrap() > 0);
        assert!(create_private(&folder).is_err(), "somebody else has made this folder");
        drop(workspace);
        assert!(!folder.exists());
    }

    #[test]
    fn knows_that_a_test_is_not_installed() {
        assert!(user().unwrap().starts_with("S-1-"));
        assert!(!is_installed(std::env::current_exe().unwrap().parent().unwrap()));
    }
}
