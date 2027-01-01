//! An encoder, directly and without the help of a sink writer.

use std::mem::ManuallyDrop;

use windows::Win32::Media::MediaFoundation::{
    ICodecAPI, IMFActivate, IMFDXGIDeviceManager, IMFMediaEventGenerator, IMFSample, IMFShutdown, IMFTransform,
    MF_E_TRANSFORM_NEED_MORE_INPUT, MF_E_TRANSFORM_STREAM_CHANGE, MF_MT_MPEG_SEQUENCE_HEADER, MF_TRANSFORM_ASYNC,
    MF_TRANSFORM_ASYNC_UNLOCK, MFT_MESSAGE_COMMAND_DRAIN, MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
    MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_MESSAGE_SET_D3D_MANAGER,
    MFT_MESSAGE_TYPE, MFT_OUTPUT_DATA_BUFFER, MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES, MFT_OUTPUT_STREAM_INFO,
    MFT_OUTPUT_STREAM_PROVIDES_SAMPLES,
};
use windows::core::Interface;

use super::Format;
use super::media::{blob, empty_sample, read};
use super::settings::{apply, ask_for_key};
use crate::failure::{At, Failure, Outcome};
use crate::shared::Shared;

/// What an encoder has made of a picture.
#[derive(Debug, Clone, Copy)]
pub struct Encoded<'a> {
    pub data: &'a [u8],
    /// The one that the picture came with, or almost: some encoders count in units of their own.
    pub time: i64,
}

/// Only one thread uses it at a time, except for the events.
#[derive(Debug)]
pub struct Encoder {
    /// Makes only one encoder until that one is shut down.
    source: Shared<IMFActivate>,
    transform: Shared<IMFTransform>,
    settings: Option<Shared<ICodecAPI>>,
    /// Without them it does its work whenever it is called.
    events: Option<Shared<IMFMediaEventGenerator>>,
    output: MFT_OUTPUT_STREAM_INFO,
}

impl Encoder {
    /// With a device manager the pictures come from the graphics card, otherwise from memory.
    pub fn open(source: &IMFActivate, format: &Format, manager: Option<&IMFDXGIDeviceManager>) -> Outcome<Self> {
        let result = Self::set_up(source, format, manager);
        if result.is_err() {
            // SAFETY: Nobody has seen the encoder. The next one is to be a new one.
            let _ = unsafe { source.ShutdownObject() };
        }
        result
    }

    fn set_up(source: &IMFActivate, format: &Format, manager: Option<&IMFDXGIDeviceManager>) -> Outcome<Self> {
        // SAFETY: Everything happens in the order that Media Foundation asks for: first the device and the settings,
        // then the format of the output, and then that of the input.
        unsafe {
            let transform: IMFTransform = source.ActivateObject().at("create the encoder")?;
            let events = unlock(&transform)?;
            if let Some(manager) = manager {
                let manager = manager.as_raw() as usize;
                transform.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager).at("give the encoder the device")?;
            }
            let settings = transform.cast::<ICodecAPI>().ok();
            if let Some(settings) = &settings {
                apply(settings, format);
            }
            transform.SetOutputType(0, &format.encoded()?, 0).at("set the output of the encoder")?;
            transform.SetInputType(0, &format.plain()?, 0).at("set the input of the encoder")?;
            let output = transform.GetOutputStreamInfo(0).at("ask the encoder about its output")?;
            Ok(Self {
                source: Shared::new(source.clone()),
                transform: Shared::new(transform),
                settings: settings.map(Shared::new),
                events,
                output,
            })
        }
    }

    /// What a decoder has to know, if the encoder says so before the first picture.
    pub fn header(&self) -> Option<Vec<u8>> {
        // SAFETY: Only reads.
        let output = unsafe { self.transform.GetOutputCurrentType(0) }.ok()?;
        blob(&output, &MF_MT_MPEG_SEQUENCE_HEADER)
    }

    pub fn events(&self) -> Option<Shared<IMFMediaEventGenerator>> {
        self.events.clone()
    }

    pub fn start(&self) -> Outcome<()> {
        self.tell(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING)?;
        self.tell(MFT_MESSAGE_NOTIFY_START_OF_STREAM)
    }

    /// Nothing more is coming. It may still have some pictures to hand out.
    pub fn end(&self) -> Outcome<()> {
        self.tell(MFT_MESSAGE_NOTIFY_END_OF_STREAM)?;
        self.tell(MFT_MESSAGE_COMMAND_DRAIN)
    }

    fn tell(&self, message: MFT_MESSAGE_TYPE) -> Outcome<()> {
        // SAFETY: None of these messages comes with anything else.
        unsafe { self.transform.ProcessMessage(message, 0) }.at("start or end the encoder")
    }

    /// `is_key` asks for a picture that stands for itself.
    pub fn add(&self, picture: &IMFSample, is_key: bool) -> Outcome<()> {
        if let Some(settings) = self.settings.as_ref().filter(|_| is_key) {
            ask_for_key(settings);
        }
        // SAFETY: The sample has the format that was agreed upon.
        unsafe { self.transform.ProcessInput(0, picture, 0) }.at("hand a picture to the encoder")
    }

    /// Hands on what is ready. Returns whether there was anything.
    pub fn take(&self, deliver: &mut dyn FnMut(Encoded<'_>) -> Outcome<()>) -> Outcome<bool> {
        let step = "take an encoded picture";
        let brings_samples = (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32;
        let room = match self.output.dwFlags & brings_samples {
            0 => Some(empty_sample(self.output.cbSize)?),
            _ => None,
        };
        let mut outputs = [MFT_OUTPUT_DATA_BUFFER { pSample: ManuallyDrop::new(room), ..Default::default() }];
        let mut status = 0;
        // SAFETY: Whatever is in the structure afterwards belongs to this function.
        let result = unsafe { self.transform.ProcessOutput(0, &mut outputs, &mut status) };
        let [output] = outputs;
        let sample = ManuallyDrop::into_inner(output.pSample);
        drop(ManuallyDrop::into_inner(output.pEvents));
        match result {
            Ok(()) => {}
            Err(error) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => return Ok(false),
            Err(error) if error.code() == MF_E_TRANSFORM_STREAM_CHANGE => return self.renew().map(|()| true),
            Err(error) => return Err(Failure::new(step, error)),
        }
        let Some(sample) = sample else { return Ok(true) };
        // SAFETY: Only reads a number.
        let time = unsafe { sample.GetSampleTime() }.at(step)?;
        read(&sample, |data| deliver(Encoded { data, time }))?;
        Ok(true)
    }

    /// It wants to describe its output anew.
    fn renew(&self) -> Outcome<()> {
        // SAFETY: The type comes from the encoder itself.
        unsafe {
            let output = self.transform.GetOutputAvailableType(0, 0).at("ask the encoder about its output")?;
            self.transform.SetOutputType(0, &output, 0).at("set the output of the encoder")
        }
    }

    /// Nothing works afterwards, and whoever waits for events hears that it is over.
    pub fn shut_down(&self) {
        // SAFETY: Everything that is called later fails without harm.
        unsafe {
            if let Ok(encoder) = self.transform.cast::<IMFShutdown>() {
                let _ = encoder.Shutdown();
            }
            let _ = self.source.ShutdownObject();
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        self.shut_down();
    }
}

/// An encoder on a graphics card works in the background. It refuses to do anything for those who do not know that.
fn unlock(transform: &IMFTransform) -> Outcome<Option<Shared<IMFMediaEventGenerator>>> {
    // SAFETY: Only reads and writes numbers.
    unsafe {
        let Ok(attributes) = transform.GetAttributes() else { return Ok(None) };
        if attributes.GetUINT32(&MF_TRANSFORM_ASYNC).unwrap_or(0) == 0 {
            return Ok(None);
        }
        attributes.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1).at("unlock the encoder")?;
        let events = transform.cast::<IMFMediaEventGenerator>().at("listen to the encoder")?;
        Ok(Some(Shared::new(events)))
    }
}
