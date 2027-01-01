//! The encoder of the system for the sounds of a movie. It does its work on the thread of whoever calls it.

use std::mem::ManuallyDrop;

use windows::Win32::Media::MediaFoundation::{
    AACMFTEncoder, IMFMediaType, IMFTransform, MF_E_TRANSFORM_NEED_MORE_INPUT, MF_MT_AAC_PAYLOAD_TYPE,
    MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE, MF_MT_AUDIO_BLOCK_ALIGNMENT,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_MT_USER_DATA,
    MFAudioFormat_AAC, MFAudioFormat_PCM, MFCreateMediaType, MFMediaType_Audio, MFT_MESSAGE_COMMAND_DRAIN,
    MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_NOTIFY_START_OF_STREAM,
    MFT_MESSAGE_TYPE, MFT_OUTPUT_DATA_BUFFER,
};
use windows::core::{GUID, create_instance};

use super::{nearest_bit_rate, whole_numbers};
use crate::clock::SECOND;
use crate::failure::{At, Failure, Outcome};
use crate::plan::{Moment, RATE};
use crate::shared::Shared;
use crate::video::{blob, empty_sample, read, write};

/// What comes before the parameters of the stream in the description of the encoder.
const PREFACE: usize = 12;
/// Two sides with 16 bits, in bytes.
const MOMENT: usize = 4;

/// Gets the encoded stretches, one after the other.
pub type Deliver<'a> = dyn FnMut(&[u8]) + 'a;

#[derive(Debug)]
pub struct Aac {
    encoder: Shared<IMFTransform>,
    /// What a decoder has to know.
    pub parameters: Vec<u8>,
    /// In bits per second.
    pub bit_rate: u32,
    /// How much room a stretch needs, in bytes.
    room: u32,
    /// How many moments have gone in.
    count: u64,
}

impl Aac {
    /// There are only a few bit rates, and the nearest one counts.
    pub fn open(bit_rate: u32) -> Outcome<Self> {
        let step = "create the encoder for the sound";
        let bit_rate = nearest_bit_rate(bit_rate);
        let encoder: IMFTransform = create_instance(&AACMFTEncoder).at(step)?;
        // SAFETY: The formats come first, then the messages that start the encoder.
        unsafe {
            encoder.SetInputType(0, &describe(MFAudioFormat_PCM, RATE * 4, MOMENT as u32).at(step)?, 0).at(step)?;
            encoder.SetOutputType(0, &describe(MFAudioFormat_AAC, bit_rate / 8, 1).at(step)?, 0).at(step)?;
            let about = encoder.GetOutputCurrentType(0).at(step)?;
            let parameters = blob(&about, &MF_MT_USER_DATA).and_then(|data| Some(data.get(PREFACE..)?.to_vec()));
            let parameters = parameters.filter(|data| (2..=64).contains(&data.len())).at(step)?;
            let room = encoder.GetOutputStreamInfo(0).at(step)?.cbSize;
            let aac = Self { encoder: Shared::new(encoder), parameters, bit_rate, room, count: 0 };
            aac.tell(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING)?;
            aac.tell(MFT_MESSAGE_NOTIFY_START_OF_STREAM)?;
            Ok(aac)
        }
    }

    /// Goes right behind what came before.
    pub fn add(&mut self, sound: &[Moment], deliver: &mut Deliver<'_>) -> Outcome<()> {
        let step = "encode a sound";
        let time = |count: u64| (u128::from(count) * SECOND as u128 / u128::from(RATE)) as i64;
        let (begin, end) = (time(self.count), time(self.count + sound.len() as u64));
        let length = sound.len() * MOMENT;
        let sample = empty_sample(length as u32)?;
        // SAFETY: The sample has the format that was agreed upon, and nobody else has it yet.
        unsafe {
            let buffer = sample.GetBufferByIndex(0).at(step)?;
            write(&buffer, length, |bytes| {
                whole_numbers(sound, bytes);
                Ok(())
            })?;
            sample.SetSampleTime(begin).at(step)?;
            sample.SetSampleDuration(end - begin).at(step)?;
            self.encoder.ProcessInput(0, &sample, 0).at(step)?;
        }
        self.count += sound.len() as u64;
        self.hand_on(deliver)
    }

    /// The rest. There has to be some sound, or the encoder keeps it to itself: see `LEAST`.
    pub fn finish(&mut self, deliver: &mut Deliver<'_>) -> Outcome<()> {
        self.tell(MFT_MESSAGE_NOTIFY_END_OF_STREAM)?;
        self.tell(MFT_MESSAGE_COMMAND_DRAIN)?;
        self.hand_on(deliver)
    }

    fn tell(&self, message: MFT_MESSAGE_TYPE) -> Outcome<()> {
        // SAFETY: None of these messages comes with anything else.
        unsafe { self.encoder.ProcessMessage(message, 0) }.at("start or end the encoder for the sound")
    }

    /// Everything that is ready.
    fn hand_on(&self, deliver: &mut Deliver<'_>) -> Outcome<()> {
        loop {
            let stretch = empty_sample(self.room)?;
            let mut outputs =
                [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(Some(stretch.clone())), ..Default::default() }];
            let mut status = 0;
            // SAFETY: Whatever is in the structure afterwards belongs to this function.
            let result = unsafe { self.encoder.ProcessOutput(0, &mut outputs, &mut status) };
            let [output] = outputs;
            drop((ManuallyDrop::into_inner(output.pSample), ManuallyDrop::into_inner(output.pEvents)));
            match result {
                Ok(()) => {}
                Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(()),
                Err(error) => return Err(Failure::new("take an encoded sound", error)),
            }
            read(&stretch, |data| {
                deliver(data);
                Ok(())
            })?;
        }
    }
}

fn describe(subtype: GUID, bytes_per_second: u32, alignment: u32) -> windows::core::Result<IMFMediaType> {
    // SAFETY: Nobody else has this object yet.
    unsafe {
        let kind = MFCreateMediaType()?;
        kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        kind.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
        kind.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        kind.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
        kind.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        kind.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes_per_second)?;
        kind.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, alignment)?;
        if subtype == MFAudioFormat_AAC {
            // Stretches without anything around them.
            kind.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
        }
        Ok(kind)
    }
}
