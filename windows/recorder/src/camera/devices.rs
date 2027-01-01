//! The cameras of this computer.

use std::{ptr, slice};

use screenshot_recording::NamedDevice;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFAttributes, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
    MFCreateAttributes, MFEnumDeviceSources,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::{Error, GUID, PWSTR, Result};

/// All that are connected.
pub fn cameras() -> Vec<NamedDevice> {
    connected().unwrap_or_default().into_iter().map(|(device, _)| device).collect()
}

/// What starts the one with this identifier, or the one that the system names first if that is empty.
pub fn camera(id: &str) -> Result<Option<IMFActivate>> {
    let mut all = connected()?.into_iter();
    Ok(all.find(|(device, _)| id.is_empty() || device.id == id).map(|(_, activate)| activate))
}

fn connected() -> Result<Vec<(NamedDevice, IMFActivate)>> {
    let wanted = attributes()?;
    let (mut list, mut count) = (ptr::null_mut(), 0);
    // SAFETY: The list has as many entries as the call says. All of them are taken before it is freed.
    let found: Vec<IMFActivate> = unsafe {
        wanted.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        MFEnumDeviceSources(&wanted, &mut list, &mut count)?;
        if list.is_null() {
            return Ok(Vec::new());
        }
        let found = slice::from_raw_parts_mut(list, count as usize).iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(list.cast_const().cast()));
        found
    };
    let describe = |activate: IMFActivate| {
        let id = text(&activate, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK)?;
        let name = text(&activate, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME).unwrap_or_default();
        Some((NamedDevice { id, name }, activate))
    };
    Ok(found.into_iter().filter_map(describe).collect())
}

/// Room for a few settings.
pub fn attributes() -> Result<IMFAttributes> {
    let mut attributes = None;
    // SAFETY: The result is owned.
    unsafe { MFCreateAttributes(&mut attributes, 2)? };
    attributes.ok_or_else(Error::empty)
}

/// None if there is no such text.
fn text(attributes: &IMFAttributes, key: &GUID) -> Option<String> {
    let (mut text, mut length) = (PWSTR::null(), 0);
    // SAFETY: The text has as many characters as it says, and nobody else frees it.
    unsafe {
        attributes.GetAllocatedString(key, &mut text, &mut length).ok()?;
        let copy = String::from_utf16_lossy(slice::from_raw_parts(text.0, length as usize));
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        Some(copy)
    }
}
