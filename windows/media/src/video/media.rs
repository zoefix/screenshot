//! What Media Foundation passes around: attributes, buffers and samples.

use std::{ptr, slice};

use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaBuffer, IMFSample, MFCreateAttributes, MFCreateMemoryBuffer, MFCreateSample,
};
use windows::core::GUID;

use crate::failure::{At, Failure, Outcome};

pub fn attributes() -> Outcome<IMFAttributes> {
    let mut attributes = None;
    // SAFETY: The result is owned.
    unsafe { MFCreateAttributes(&mut attributes, 4) }.at("create attributes")?;
    attributes.at("create attributes")
}

/// None if there are no such bytes.
pub fn blob(attributes: &IMFAttributes, key: &GUID) -> Option<Vec<u8>> {
    // SAFETY: The bytes have the length that was asked for before.
    unsafe {
        let mut bytes = vec![0; attributes.GetBlobSize(key).ok()? as usize];
        attributes.GetBlob(key, &mut bytes, None).ok()?;
        Some(bytes)
    }
}

/// Fills a buffer with exactly `length` bytes.
pub fn write(buffer: &IMFMediaBuffer, length: usize, fill: impl FnOnce(&mut [u8]) -> Outcome<()>) -> Outcome<()> {
    let step = "write into a buffer";
    let (mut bytes, mut room) = (ptr::null_mut(), 0);
    // SAFETY: Between both calls the memory belongs to nobody else, and no more of it is used than there is.
    unsafe {
        buffer.Lock(&mut bytes, Some(&mut room), None).at(step)?;
        let result = if length <= room as usize {
            fill(slice::from_raw_parts_mut(bytes, length))
        } else {
            Err(Failure::new(step, "it is too small"))
        };
        buffer.Unlock().at(step)?;
        result?;
        buffer.SetCurrentLength(length as u32).at(step)
    }
}

/// Room for something that others write.
pub fn empty_sample(room: u32) -> Outcome<IMFSample> {
    let step = "create a sample";
    // SAFETY: Both objects are new.
    unsafe {
        let sample = MFCreateSample().at(step)?;
        let buffer = MFCreateMemoryBuffer(room).at(step)?;
        sample.AddBuffer(&buffer).at(step)?;
        Ok(sample)
    }
}

/// Everything that is in a sample.
pub fn read<T>(sample: &IMFSample, look: impl FnOnce(&[u8]) -> Outcome<T>) -> Outcome<T> {
    let step = "read a sample";
    let (mut bytes, mut length) = (ptr::null_mut(), 0);
    // SAFETY: Between both calls the memory does not change.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer().at(step)?;
        buffer.Lock(&mut bytes, None, Some(&mut length)).at(step)?;
        let result = look(if length > 0 { slice::from_raw_parts(bytes, length as usize) } else { &[] });
        buffer.Unlock().at(step)?;
        result
    }
}
