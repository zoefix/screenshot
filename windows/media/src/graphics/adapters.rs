//! The graphics cards.

use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory1,
    IDXGIFactory6,
};
use windows::core::Interface;

use crate::failure::{At, Outcome};

/// What Windows draws with the processor comes from this vendor, whatever it says about itself.
const MICROSOFT: u32 = 0x1414;
/// More of them are not in any computer.
const MOST: u32 = 32;

#[derive(Debug, Clone)]
pub struct Adapter {
    pub luid: LUID,
    pub object: IDXGIAdapter1,
}

impl PartialEq for Adapter {
    fn eq(&self, other: &Self) -> bool {
        (self.luid.HighPart, self.luid.LowPart) == (other.luid.HighPart, other.luid.LowPart)
    }
}

/// Whether there is any graphics card.
pub fn has_card() -> bool {
    Adapter::all().is_ok_and(|all| !all.is_empty())
}

/// What draws this display although there is no chip behind it. Only a device of its own can copy the display.
pub fn without_chip(display: &str) -> Option<IDXGIAdapter1> {
    // SAFETY: Returns an object that belongs to the caller.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    // SAFETY: Fails when there are no more.
    let mut all = (0..MOST).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok());
    all.find(|object| shows(object, display))
}

fn shows(object: &IDXGIAdapter1, display: &str) -> bool {
    // SAFETY: Fails when there are no more.
    let outputs = (0..MOST).map_while(|index| unsafe { object.EnumOutputs(index) }.ok());
    // SAFETY: Only asks.
    let mut names = outputs.filter_map(|output| unsafe { output.GetDesc() }.ok()).map(|about| about.DeviceName);
    names.any(|name| name.iter().take_while(|unit| **unit != 0).copied().eq(display.encode_utf16()))
}

impl Adapter {
    /// All that have a chip, the best one first.
    pub fn all() -> Outcome<Vec<Self>> {
        let step = "look for graphics cards";
        // SAFETY: Returns an object that belongs to the caller.
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.at(step)?;
        let ranked = factory.cast::<IDXGIFactory6>();
        let object = |index| {
            // SAFETY: Fails when there are no more.
            unsafe {
                match &ranked {
                    Ok(factory) => factory.EnumAdapterByGpuPreference(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE),
                    Err(_) => factory.EnumAdapters1(index),
                }
            }
            .ok()
        };
        Ok((0..MOST).map_while(object).filter_map(Self::new).collect())
    }

    /// None if there is no chip behind it.
    fn new(object: IDXGIAdapter1) -> Option<Self> {
        // SAFETY: Only asks.
        let about = unsafe { object.GetDesc1() }.ok()?;
        let is_software = about.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || about.VendorId == MICROSOFT;
        (!is_software).then_some(Self { luid: about.AdapterLuid, object })
    }

    /// The one that this display belongs to, or else the best one. None if there are only such without a chip.
    pub fn choose(display: Option<&str>) -> Option<Self> {
        let mut all = Self::all().ok()?;
        let place = display.and_then(|display| all.iter().position(|adapter| adapter.shows(display))).unwrap_or(0);
        (place < all.len()).then(|| all.swap_remove(place))
    }

    fn shows(&self, display: &str) -> bool {
        shows(&self.object, display)
    }
}
