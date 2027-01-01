//! One stream of a movie, as the system reads and decodes it.

use std::path::Path;

use screenshot_media::At;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaType, IMFSample, IMFSourceReader, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE,
    MF_MT_SUBTYPE, MF_PD_DURATION, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READER_MEDIASOURCE, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Audio, MFMediaType_Video,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::{GUID, HSTRING};

use crate::trouble::Trouble;

/// The stream with the pictures.
pub const PICTURES: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// No movie has more of them.
const MOST_STREAMS: u32 = 64;

/// A picture, or a piece of a sound.
#[derive(Debug)]
pub struct Piece {
    pub sample: IMFSample,
    pub time: i64,
    /// From here on everything has another form.
    pub is_different: bool,
}

#[derive(Debug)]
pub struct Stream {
    reader: IMFSourceReader,
    number: u32,
}

/// The path is that of a file, which was checked before. So this never goes to the network.
fn open(source: &Path, attributes: Option<&IMFAttributes>) -> Result<IMFSourceReader, Trouble> {
    // SAFETY: The path is valid during the call.
    Ok(unsafe { MFCreateSourceReaderFromURL(&HSTRING::from(source), attributes) }.at("open the movie")?)
}

/// The beginning of a description of what somebody wants to have.
pub fn kind(major: &GUID, subtype: &GUID) -> Result<IMFMediaType, Trouble> {
    let step = "describe what is wanted of the movie";
    // SAFETY: Nobody else has this object yet.
    unsafe {
        let kind = MFCreateMediaType().at(step)?;
        kind.SetGUID(&MF_MT_MAJOR_TYPE, major).at(step)?;
        kind.SetGUID(&MF_MT_SUBTYPE, subtype).at(step)?;
        Ok(kind)
    }
}

/// Two numbers that the system keeps in one.
pub fn pair(kind: &IMFAttributes, key: &GUID) -> Option<(u32, u32)> {
    // SAFETY: Only reads a number.
    let both = unsafe { kind.GetUINT64(key) }.ok()?;
    Some(((both >> 32) as u32, both as u32))
}

impl Stream {
    pub fn open(source: &Path, number: u32, attributes: Option<&IMFAttributes>) -> Result<Self, Trouble> {
        let step = "find the pictures or the sound of the movie";
        let reader = open(source, attributes)?;
        // SAFETY: All other streams are left out, so that they do not pile up.
        unsafe {
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).at(step)?;
            reader.SetStreamSelection(number, true).at(step)?;
        }
        Ok(Self { reader, number })
    }

    /// Everything comes in this form from now on. The system looks for whatever it takes to do that.
    pub fn convert(&self, kind: &IMFMediaType) -> Result<(), Trouble> {
        // SAFETY: The reader fills in what the description leaves open.
        Ok(unsafe { self.reader.SetCurrentMediaType(self.number, None, kind) }.at("decode the movie")?)
    }

    /// The form in which everything comes now.
    pub fn form(&self) -> Result<IMFMediaType, Trouble> {
        // SAFETY: Only reads.
        Ok(unsafe { self.reader.GetCurrentMediaType(self.number) }.at("ask about the form of the movie")?)
    }

    /// Goes on with what is there at this time, or with the last picture before it that stands for itself.
    pub fn seek(&self, time: i64) -> Result<(), Trouble> {
        let place = PROPVARIANT::from(time);
        // SAFETY: Without an identifier the time counts in units of 100 ns.
        Ok(unsafe { self.reader.SetCurrentPosition(&GUID::zeroed(), &place) }.at("find a place in the movie")?)
    }

    /// Nothing at the end.
    pub fn next(&self) -> Result<Option<Piece>, Trouble> {
        let step = "read the movie";
        let mut is_different = false;
        loop {
            let (mut flags, mut time, mut sample) = (0_u32, 0_i64, None);
            // SAFETY: Everything is written before it is used.
            unsafe {
                self.reader.ReadSample(self.number, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample))
            }
            .at(step)?;
            let has = |flag: i32| flags & flag as u32 != 0;
            if has(MF_SOURCE_READERF_ERROR.0) {
                return Err(Trouble::new("the movie cannot be read any further"));
            }
            is_different |= has(MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0);
            if let Some(sample) = sample {
                return Ok(Some(Piece { sample, time, is_different }));
            }
            if has(MF_SOURCE_READERF_ENDOFSTREAM.0) {
                return Ok(None);
            }
        }
    }
}

/// What the system says about a movie that it knows better than this crate does.
#[derive(Debug)]
pub struct Survey {
    pub length: i64,
    pub size: (u32, u32),
    /// Pictures in each second.
    pub rate: Option<f64>,
    pub sounds: usize,
}

pub fn survey(source: &Path) -> Result<Survey, Trouble> {
    let step = "ask about the movie";
    let reader = open(source, None)?;
    // SAFETY: Only reads.
    let (length, pictures) = unsafe {
        let whole = MF_SOURCE_READER_MEDIASOURCE.0 as u32;
        let length = reader.GetPresentationAttribute(whole, &MF_PD_DURATION).at(step)?;
        (u64::try_from(&length).at(step)?, reader.GetNativeMediaType(PICTURES, 0).at(step)?)
    };
    let rate = pair(&pictures, &MF_MT_FRAME_RATE).filter(|(_, units)| *units > 0);
    Ok(Survey {
        length: i64::try_from(length).unwrap_or(0),
        size: pair(&pictures, &MF_MT_FRAME_SIZE).ok_or_else(|| Trouble::new("nobody knows the size of the movie"))?,
        rate: rate.map(|(count, units)| f64::from(count) / f64::from(units)),
        sounds: numbers(&reader).len(),
    })
}

/// The numbers of all streams that can be heard, in the order of the file.
pub fn sounds(source: &Path) -> Result<Vec<u32>, Trouble> {
    Ok(numbers(&open(source, None)?))
}

/// Windows 11 lists the streams of a file from its end, and calls them by their numbers in that list. Movies begin with
/// their pictures, so if those come last, everything is the other way around.
fn numbers(reader: &IMFSourceReader) -> Vec<u32> {
    // SAFETY: Fails when there is no such stream.
    let major = |number: u32| unsafe { reader.GetNativeMediaType(number, 0).ok()?.GetGUID(&MF_MT_MAJOR_TYPE).ok() };
    let mut all: Vec<_> = (0..MOST_STREAMS).map_while(|number| major(number).map(|kind| (number, kind))).collect();
    if all.last().is_some_and(|(_, kind)| *kind == MFMediaType_Video) {
        all.reverse();
    }
    all.into_iter().filter(|(_, kind)| *kind == MFMediaType_Audio).map(|(number, _)| number).collect()
}
