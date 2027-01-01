//! The sound devices.

use screenshot_recording::NamedDevice;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, EDataFlow, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole,
};
use windows::Win32::System::Com::{CoTaskMemFree, STGM_READ};
use windows::core::{HSTRING, Result, create_instance};

/// All that can be used at the moment.
pub fn microphones() -> Result<Vec<NamedDevice>> {
    let devices: IMMDeviceEnumerator = create_instance(&MMDeviceEnumerator)?;
    // SAFETY: Only asks. The system says how many there are.
    unsafe {
        let found = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        let all = (0..found.GetCount()?).filter_map(|index| {
            let device = found.Item(index).ok()?;
            Some(NamedDevice { id: id(&device).ok()?, name: name(&device).ok()? })
        });
        Ok(all.collect())
    }
}

/// The one with this identifier, or the one that the system uses if that is empty.
pub fn device(flow: EDataFlow, id: &str) -> Result<IMMDevice> {
    let devices: IMMDeviceEnumerator = create_instance(&MMDeviceEnumerator)?;
    // SAFETY: Returns an object that belongs to the caller.
    unsafe {
        if id.is_empty() {
            devices.GetDefaultAudioEndpoint(flow, eConsole)
        } else {
            devices.GetDevice(&HSTRING::from(id))
        }
    }
}

pub fn id(device: &IMMDevice) -> Result<String> {
    // SAFETY: The system allocates the text, and it is freed once it was copied.
    unsafe {
        let text = device.GetId()?;
        let copy = text.to_hstring().to_string_lossy();
        CoTaskMemFree(Some(text.0.cast_const().cast()));
        Ok(copy)
    }
}

fn name(device: &IMMDevice) -> Result<String> {
    // SAFETY: Only asks.
    unsafe { Ok(device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string()) }
}
