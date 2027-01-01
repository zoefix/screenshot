//! What an encoder is asked for beyond the format. It is free to refuse any of it.

use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonMeanBitRate, CODECAPI_AVEncCommonRateControlMode,
    CODECAPI_AVEncMPVDefaultBPictureCount, CODECAPI_AVEncMPVGOPSize, CODECAPI_AVEncVideoForceKeyFrame,
    CODECAPI_AVEncVideoTemporalLayerCount, CODECAPI_AVLowLatencyMode, ICodecAPI,
    eAVEncCommonRateControlMode_PeakConstrainedVBR,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::GUID;

use super::Format;

/// Has to happen before the encoder gets its format.
pub fn apply(encoder: &ICodecAPI, format: &Format) {
    let mean = format.bit_rate;
    let numbers = [
        (CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32),
        (CODECAPI_AVEncCommonMeanBitRate, mean),
        (CODECAPI_AVEncCommonMaxBitRate, mean / 2 * 3),
        (CODECAPI_AVEncMPVGOPSize, format.rate * format.between_keys),
        // Every picture comes out in the order in which it went in, and none of them waits for another.
        (CODECAPI_AVEncMPVDefaultBPictureCount, 0),
        // Those of Intel want to hear it even if it is the usual one.
        (CODECAPI_AVEncVideoTemporalLayerCount, 1),
    ];
    for (key, number) in numbers {
        set(encoder, &key, &VARIANT::from(number));
    }
    set(encoder, &CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
}

/// The next picture stands for itself.
pub fn ask_for_key(encoder: &ICodecAPI) {
    set(encoder, &CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1_u32));
}

fn set(encoder: &ICodecAPI, key: &GUID, value: &VARIANT) {
    // SAFETY: Both are only read during the call.
    let _ = unsafe { encoder.SetValue(key, value) };
}
