//! The Credential Manager of Windows, where people can see and delete their keys as well. They stay on this computer.

use std::slice;

use screenshot_settings::wipe_bytes;
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{HSTRING, PWSTR};

use super::Keys;

/// What their names begin with, in front of the address.
const SHELF: &str = "Screenshot/models/";

/// Those of the user who is signed in to Windows.
#[derive(Debug, Clone, Copy)]
pub struct KeyRing;

fn name(place: &str) -> HSTRING {
    HSTRING::from(format!("{SHELF}{place}"))
}

/// A key that was taken out. The copy that the system has made of it is overwritten in the end.
struct Taken(*mut CREDENTIALW);

impl Taken {
    fn new(place: &str) -> Option<Self> {
        let mut found = std::ptr::null_mut();
        // SAFETY: The system allocates what it has found, and `drop` gives that back.
        unsafe { CredReadW(&name(place), CRED_TYPE_GENERIC, None, &mut found) }.ok()?;
        (!found.is_null()).then_some(Self(found))
    }

    fn bytes(&self) -> &[u8] {
        // SAFETY: There are as many bytes as the system says, and they are there until `drop`.
        unsafe {
            let about = &*self.0;
            if about.CredentialBlob.is_null() {
                return &[];
            }
            slice::from_raw_parts(about.CredentialBlob, about.CredentialBlobSize as usize)
        }
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        // SAFETY: As above, and nobody else knows where they are.
        unsafe {
            let about = &*self.0;
            if !about.CredentialBlob.is_null() {
                wipe_bytes(slice::from_raw_parts_mut(about.CredentialBlob, about.CredentialBlobSize as usize));
            }
            CredFree(self.0.cast_const().cast());
        }
    }
}

impl Keys for KeyRing {
    fn key(&self, place: &str) -> Option<String> {
        let taken = Taken::new(place)?;
        std::str::from_utf8(taken.bytes()).ok().filter(|key| !key.is_empty()).map(str::to_owned)
    }

    fn has_key(&self, place: &str) -> bool {
        Taken::new(place).is_some_and(|taken| !taken.bytes().is_empty())
    }

    fn keep(&self, place: &str, service: &str, key: &str) -> bool {
        let (name, user, mut bytes) = (name(place), HSTRING::from(service), key.as_bytes().to_vec());
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_ptr().cast_mut()),
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: PWSTR(user.as_ptr().cast_mut()),
            ..Default::default()
        };
        // SAFETY: Everything that the structure points to lives longer than the call, which only reads it.
        let is_kept = unsafe { CredWriteW(&credential, 0) }.is_ok();
        wipe_bytes(&mut bytes);
        is_kept
    }

    fn forget(&self, place: &str) -> bool {
        // SAFETY: Only names the key.
        match unsafe { CredDeleteW(&name(place), CRED_TYPE_GENERIC, None) } {
            Ok(()) => true,
            Err(error) => error.code() == ERROR_NOT_FOUND.to_hresult(),
        }
    }
}
