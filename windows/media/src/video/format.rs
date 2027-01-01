//! How the pictures of a movie are written, in the words of Media Foundation.

use screenshot_recording::Codec;
use windows::Win32::Media::MediaFoundation::{
    IMFMediaType, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MAJOR_TYPE,
    MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE, MF_MT_TRANSFER_FUNCTION, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_VIDEO_PRIMARIES,
    MF_MT_VIDEO_PROFILE, MF_MT_YUV_MATRIX, MFCreateMediaType, MFMediaType_Video, MFNominalRange_16_235,
    MFVideoFormat_H264, MFVideoFormat_HEVC, MFVideoFormat_NV12, MFVideoInterlace_Progressive, MFVideoPrimaries_BT709,
    MFVideoTransFunc_709, MFVideoTransferMatrix_BT709, eAVEncH264VProfile_High, eAVEncH265VProfile_Main_420_8,
};
use windows::core::GUID;

use crate::failure::{At, Outcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    pub codec: Codec,
    pub size: (u32, u32),
    /// Pictures in a second.
    pub rate: u32,
    /// In bits per second.
    pub bit_rate: u32,
    /// Between two pictures that stand for themselves, in seconds. The encoder is told about each of them, and this
    /// only counts for one that does not listen.
    pub between_keys: u32,
}

pub fn subtype(codec: Codec) -> GUID {
    match codec {
        Codec::H264 => MFVideoFormat_H264,
        Codec::Hevc => MFVideoFormat_HEVC,
    }
}

impl Format {
    /// What the encoder is to deliver.
    pub fn encoded(&self) -> Outcome<IMFMediaType> {
        // The simplest ones with 8 bits, which every player knows.
        let profile = match self.codec {
            Codec::H264 => eAVEncH264VProfile_High.0 as u32,
            Codec::Hevc => eAVEncH265VProfile_Main_420_8.0 as u32,
        };
        let kind = self.describe(subtype(self.codec)).at("describe the movie")?;
        // SAFETY: Nobody else has this object yet.
        unsafe {
            kind.SetUINT32(&MF_MT_AVG_BITRATE, self.bit_rate).at("describe the movie")?;
            kind.SetUINT32(&MF_MT_VIDEO_PROFILE, profile).at("describe the movie")?;
        }
        Ok(kind)
    }

    /// What the encoder gets.
    pub fn plain(&self) -> Outcome<IMFMediaType> {
        self.describe(MFVideoFormat_NV12).at("describe the pictures")
    }

    fn describe(&self, subtype: GUID) -> windows::core::Result<IMFMediaType> {
        // SAFETY: As above.
        unsafe {
            let kind = MFCreateMediaType()?;
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            kind.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
            kind.SetUINT64(&MF_MT_FRAME_SIZE, pair(self.size.0, self.size.1))?;
            kind.SetUINT64(&MF_MT_FRAME_RATE, pair(self.rate, 1))?;
            kind.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
            kind.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            kind.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
            kind.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
            kind.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
            kind.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
            Ok(kind)
        }
    }
}

/// Two numbers in one, as Media Foundation keeps sizes and ratios.
fn pair(first: u32, second: u32) -> u64 {
    u64::from(first) << 32 | u64::from(second)
}
