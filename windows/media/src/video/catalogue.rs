//! Which encoders are installed.

use screenshot_recording::Codec;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, MFMediaType_Video, MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_ADAPTER_LUID, MFT_ENUM_FLAG_ASYNCMFT,
    MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SORTANDFILTER, MFT_ENUM_FLAG_SYNCMFT, MFT_REGISTER_TYPE_INFO, MFTEnum2,
};
use windows::Win32::System::Com::CoTaskMemFree;

use super::format::subtype;
use super::media::attributes;
use crate::failure::{At, Outcome};
use crate::graphics::Adapter;

/// The encoders of a graphics card, or without one those that run on the processor. None of them has started yet, and
/// the best one comes first.
pub fn encoders(codec: Codec, adapter: Option<&Adapter>) -> Outcome<Vec<IMFActivate>> {
    let step = "look for encoders";
    let wanted = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: subtype(codec) };
    let limits = attributes()?;
    let mut flags = MFT_ENUM_FLAG_SORTANDFILTER;
    match adapter {
        Some(adapter) => {
            flags |= MFT_ENUM_FLAG_HARDWARE;
            let mut luid = [0; 8];
            luid[..4].copy_from_slice(&adapter.luid.LowPart.to_ne_bytes());
            luid[4..].copy_from_slice(&adapter.luid.HighPart.to_ne_bytes());
            // SAFETY: The bytes are only read during the call.
            unsafe { limits.SetBlob(&MFT_ENUM_ADAPTER_LUID, &luid) }.at(step)?;
        }
        None => flags |= MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_ASYNCMFT,
    }
    let (mut list, mut count) = (std::ptr::null_mut(), 0);
    // SAFETY: The list has as many entries as the call says. All of them are taken before it is freed.
    unsafe {
        let wanted = Some(&raw const wanted);
        let limits = adapter.map(|_| &limits);
        MFTEnum2(MFT_CATEGORY_VIDEO_ENCODER, flags, None, wanted, limits, &mut list, &mut count).at(step)?;
        if list.is_null() {
            return Ok(Vec::new());
        }
        let entries = std::slice::from_raw_parts_mut(list, count as usize);
        let found = entries.iter_mut().filter_map(Option::take).collect();
        CoTaskMemFree(Some(list.cast_const().cast()));
        Ok(found)
    }
}
