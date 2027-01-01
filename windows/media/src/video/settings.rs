//! What an encoder is asked for beyond the format. It is free to refuse any of it.

use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonMeanBitRate, CODECAPI_AVEncCommonQualityVsSpeed,
    CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVDefaultBPictureCount, CODECAPI_AVEncMPVGOPSize,
    CODECAPI_AVEncVideoForceKeyFrame, CODECAPI_AVEncVideoTemporalLayerCount, CODECAPI_AVLowLatencyMode, ICodecAPI,
    eAVEncCommonRateControlMode_PeakConstrainedVBR,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::GUID;

use super::Format;

/// From so many pixels in a second on, the encoder has to be as quick as it can, or pictures go missing as soon as something
/// else needs it, such as a remote connection. As it usually works, an RTX 5060 takes 60 to 73 pictures of 5120 × 2880 in a
/// second, and like that 118. Nobody sees the difference in movies of this size.
const MANY: u64 = 3840 * 2160 * 50;
const QUICKEST: u32 = 0;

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
    let (width, height) = format.size;
    if u64::from(width) * u64::from(height) * u64::from(format.rate) > MANY {
        set(encoder, &CODECAPI_AVEncCommonQualityVsSpeed, &VARIANT::from(QUICKEST));
    }
}

/// The next picture stands for itself.
pub fn ask_for_key(encoder: &ICodecAPI) {
    set(encoder, &CODECAPI_AVEncVideoForceKeyFrame, &VARIANT::from(1_u32));
}

fn set(encoder: &ICodecAPI, key: &GUID, value: &VARIANT) {
    // SAFETY: Both are only read during the call.
    let _ = unsafe { encoder.SetValue(key, value) };
}
