//! Gets sound from the system: what others play, what goes to a device, or what a microphone hears.

use std::mem::ManuallyDrop;
use std::ptr;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use screenshot_media::clock::{MILLISECOND, SECOND, now};
use screenshot_media::{Moment, RATE};
use windows::Win32::Foundation::{CloseHandle, E_FAIL, HANDLE};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync,
    EDataFlow, IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
    IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX, eCapture,
    eRender,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{BLOB, CLSCTX_ALL};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Error, HRESULT, IUnknown, Interface, PCWSTR, Ref, Result, implement};

use super::devices::{device, id};
use super::listener::Ear;

/// How much the system keeps for somebody who is late.
const BUFFER: i64 = 500 * MILLISECOND;
/// How long the system may take to answer.
const PATIENCE: Duration = Duration::from_secs(5);
/// What is played says when it was mixed, and not when it is heard. Compared with the pictures it is too early by this
/// much on every computer that was measured.
const EARLY: i64 = 40 * MILLISECOND;
/// WAVE_FORMAT_IEEE_FLOAT.
const FLOATS: u16 = 3;

#[derive(Debug)]
pub struct Client {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    ready: Event,
    silence: Vec<Moment>,
    /// What has to be added to the times of the sound.
    shift: i64,
    /// The device that the system uses at the moment, if it was chosen because of that.
    usual: Option<(EDataFlow, String)>,
}

impl Client {
    /// Ready to begin. The system converts whatever the device has.
    pub fn open(ear: &Ear) -> Result<Self> {
        match ear {
            Ear::Computer { silent_process } => {
                let others = process_client(*silent_process);
                others.and_then(|client| Self::new(client, AUDCLNT_STREAMFLAGS_LOOPBACK, EARLY, None)).or_else(|_| {
                    // This one hears everything, but the device may change.
                    let device = device(eRender, "")?;
                    let usual = Some((eRender, id(&device)?));
                    // SAFETY: Returns an object that belongs to the caller.
                    let client = unsafe { device.Activate(CLSCTX_ALL, None) }?;
                    Self::new(client, AUDCLNT_STREAMFLAGS_LOOPBACK, EARLY, usual)
                })
            }
            Ear::Microphone { id: wanted } => {
                let device = device(eCapture, wanted)?;
                let usual = if wanted.is_empty() { Some((eCapture, id(&device)?)) } else { None };
                // SAFETY: As above.
                let client = unsafe { device.Activate(CLSCTX_ALL, None) }?;
                Self::new(client, 0, 0, usual)
            }
        }
    }

    fn new(client: IAudioClient, more: u32, shift: i64, usual: Option<(EDataFlow, String)>) -> Result<Self> {
        let flags = more
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let ready = Event::new()?;
        // SAFETY: The format is only read during the call. The event exists for as long as the client.
        unsafe {
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &format(), None)?;
            client.SetEventHandle(ready.0)?;
            let capture: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Self { client, capture, ready, silence: Vec::new(), shift, usual })
        }
    }

    /// Whether the system uses another device by now.
    pub fn has_changed(&self) -> bool {
        let Some((flow, known)) = &self.usual else { return false };
        device(*flow, "").and_then(|device| id(&device)).is_ok_and(|current| current != *known)
    }

    /// Waits for sound for so many milliseconds, and hands on all that is there, with the time at which it begins.
    pub fn read(&mut self, patience: u32, receive: &mut dyn FnMut(&[Moment], i64)) -> Result<()> {
        // SAFETY: The event is open. The memory of a packet has as many moments as the system says, until it is
        // released.
        unsafe {
            WaitForSingleObject(self.ready.0, patience);
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut data, mut count, mut flags, mut time) = (ptr::null_mut(), 0, 0, 0);
                self.capture.GetBuffer(&mut data, &mut count, &mut flags, None, Some(&mut time))?;
                let has = |flag: i32| flags & flag as u32 != 0;
                let length = count as usize;
                let is_silent = has(AUDCLNT_BUFFERFLAGS_SILENT.0) || data.is_null();
                if is_silent && self.silence.len() < length {
                    self.silence.resize(length, [0.0; 2]);
                }
                let sound = if is_silent {
                    &self.silence[..length]
                } else {
                    std::slice::from_raw_parts(data.cast::<Moment>(), length)
                };
                // Without a time it has just been heard.
                let time = if time == 0 || has(AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0) {
                    now() - i64::from(count) * SECOND / i64::from(RATE)
                } else {
                    time as i64
                };
                if length > 0 {
                    receive(sound, time + self.shift);
                }
                self.capture.ReleaseBuffer(count)?;
            }
        }
        Ok(())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // SAFETY: The client was started. The light of a microphone goes out at once.
        let _ = unsafe { self.client.Stop() };
    }
}

/// Lets one waiting thread go on each time it is signaled.
#[derive(Debug)]
struct Event(HANDLE);

impl Event {
    fn new() -> Result<Self> {
        // SAFETY: Nothing is passed on but numbers.
        unsafe { CreateEventW(None, false, false, PCWSTR::null()) }.map(Self)
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: Nobody else closes it.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Floating point numbers, as the mixer of the system has them.
fn format() -> WAVEFORMATEX {
    let size = size_of::<Moment>() as u16;
    WAVEFORMATEX {
        wFormatTag: FLOATS,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * u32::from(size),
        nBlockAlign: size,
        wBitsPerSample: 32,
        cbSize: 0,
    }
}

/// For what everybody plays but a process and all that it has started, on whatever device.
fn process_client(process: u32) -> Result<IAudioClient> {
    let mut wishes = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let blob = BLOB { cbSize: size_of_val(&wishes) as u32, pBlobData: (&raw mut wishes).cast() };
    // It would free the memory it points to, which belongs to this function.
    let wishes = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 { blob },
            }),
        },
    });
    let (sender, answer) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Activated(sender).into();
    let device = VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK;
    // SAFETY: Everything that is passed on exists until the answer has come.
    unsafe {
        let operation = ActivateAudioInterfaceAsync(device, &IAudioClient::IID, Some(&*wishes), &handler)?;
        answer.recv_timeout(PATIENCE).map_err(|_| Error::from(E_FAIL))?;
        let (mut result, mut client): (_, Option<IUnknown>) = (HRESULT(0), None);
        operation.GetActivateResult(&mut result, &mut client)?;
        result.ok()?;
        client.ok_or_else(|| Error::from(E_FAIL))?.cast()
    }
}

/// Hears that the answer is there.
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Activated(Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
    fn ActivateCompleted(&self, _operation: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}
