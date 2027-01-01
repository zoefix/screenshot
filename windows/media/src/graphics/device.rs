//! A graphics device that Media Foundation can share.

use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_FLAG, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
    D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIAdapter;
use windows::Win32::Media::MediaFoundation::{IMFDXGIDeviceManager, MFCreateDXGIDeviceManager};
use windows::core::Interface;

use super::adapters::{Adapter, without_chip};
use crate::failure::{At, Outcome};

/// The graphics card, or what Windows has instead. Every thread may use it, but see `lock`.
#[derive(Debug, Clone)]
pub struct Graphics {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    /// Through this Media Foundation shares the device.
    pub manager: IMFDXGIDeviceManager,
    /// Nothing if Windows draws with the processor.
    adapter: Option<Adapter>,
    lock: ID3D11Multithread,
}

// SAFETY: Devices of Direct3D 11 and their managers work on every thread, and the context is protected since the
// beginning.
unsafe impl Send for Graphics {}
// SAFETY: As above.
unsafe impl Sync for Graphics {}

impl Graphics {
    /// On the card that has this display, or else on the best one. Without a card that can deal with video everything
    /// happens in software. Media Foundation has to be there.
    pub fn new(display: Option<&str>) -> Outcome<Self> {
        let software = || {
            let own = display.and_then(without_chip).and_then(|object| Self::on(None, Some(&object)).ok());
            own.map_or_else(|| Self::on(None, None), Ok)
        };
        match Adapter::choose(display) {
            Some(adapter) => {
                let object = adapter.object.clone();
                Self::on(Some(adapter), Some(&object)).or_else(|_| software())
            }
            None => software(),
        }
    }

    /// `object` is where the device comes from, or nothing for what Windows draws with the processor anywhere.
    fn on(adapter: Option<Adapter>, object: Option<&IDXGIAdapter>) -> Outcome<Self> {
        let step = "create a graphics device";
        let kind = if object.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_WARP };
        // The processor has no video engine.
        let video = if adapter.is_some() { D3D11_CREATE_DEVICE_VIDEO_SUPPORT } else { Default::default() };
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT | video;
        let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let (mut device, mut context) = (None, None);
        // SAFETY: Both results are owned, and everything else is only read during the call.
        unsafe {
            D3D11CreateDevice(
                object,
                kind,
                HMODULE::default(),
                flags,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
        }
        .at(step)?;
        let device: ID3D11Device = device.at(step)?;
        let context: ID3D11DeviceContext = context.at(step)?;
        // Encoders use the device on threads of their own.
        let lock: ID3D11Multithread = context.cast().or_else(|_| device.cast()).at("protect the graphics device")?;
        // SAFETY: Returns only what was set before.
        let _ = unsafe { lock.SetMultithreadProtected(true) };
        let manager = manager(&device)?;
        Ok(Self { device, context, manager, adapter, lock })
    }

    /// Without a graphics card.
    pub fn is_software(&self) -> bool {
        self.adapter.is_none()
    }

    pub(crate) fn adapter(&self) -> Option<&Adapter> {
        self.adapter.as_ref()
    }

    /// Nobody else uses the context until the result is dropped. Whoever shares it with other threads needs this for
    /// calls that belong together, such as those for drawing something.
    pub fn lock(&self) -> Locked<'_> {
        // SAFETY: Left again when the result is dropped.
        unsafe { self.lock.Enter() };
        Locked(&self.lock)
    }

    pub fn texture(&self, size: (u32, u32), format: DXGI_FORMAT, uses: D3D11_BIND_FLAG) -> Outcome<ID3D11Texture2D> {
        self.create(&D3D11_TEXTURE2D_DESC { BindFlags: uses.0 as u32, ..description(size, format) })
    }

    /// One that the processor can read once something was copied into it.
    pub(crate) fn readable_texture(&self, size: (u32, u32), format: DXGI_FORMAT) -> Outcome<ID3D11Texture2D> {
        self.create(&D3D11_TEXTURE2D_DESC {
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..description(size, format)
        })
    }

    fn create(&self, description: &D3D11_TEXTURE2D_DESC) -> Outcome<ID3D11Texture2D> {
        let mut texture = None;
        // SAFETY: The description is only read during the call.
        unsafe { self.device.CreateTexture2D(description, None, Some(&mut texture)) }.at("create a texture")?;
        texture.at("create a texture")
    }

    /// Lets `look` see the rows of a texture that the processor can read, and how far they are apart. Waits until the
    /// graphics card is done with it.
    pub(crate) fn read<T>(
        &self,
        texture: &ID3D11Texture2D,
        rows: u32,
        look: impl FnOnce(&[u8], usize) -> T,
    ) -> Outcome<T> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: While the texture is mapped, it has at least as many rows as somebody says who knows it, and each of
        // them is as long as the pitch.
        unsafe {
            self.context.Map(texture, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).at("read a picture")?;
            let pitch = mapped.RowPitch as usize;
            let result = look(std::slice::from_raw_parts(mapped.pData.cast::<u8>(), pitch * rows as usize), pitch);
            self.context.Unmap(texture, 0);
            Ok(result)
        }
    }
}

/// What a texture is like.
pub fn about(texture: &ID3D11Texture2D) -> D3D11_TEXTURE2D_DESC {
    let mut description = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: Only fills in the description.
    unsafe { texture.GetDesc(&mut description) };
    description
}

/// A single picture that only the graphics card uses.
fn description((width, height): (u32, u32), format: DXGI_FORMAT) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        ..Default::default()
    }
}

fn manager(device: &ID3D11Device) -> Outcome<IMFDXGIDeviceManager> {
    let step = "share the graphics device";
    let (mut token, mut manager) = (0, None);
    // SAFETY: Both results are written before they are used.
    unsafe {
        MFCreateDXGIDeviceManager(&mut token, &mut manager).at(step)?;
        let manager = manager.at(step)?;
        manager.ResetDevice(device, token).at(step)?;
        Ok(manager)
    }
}

/// Nobody else uses the context as long as this is there.
#[derive(Debug)]
pub struct Locked<'a>(&'a ID3D11Multithread);

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // SAFETY: Belongs to the call that made this object.
        unsafe { self.0.Leave() };
    }
}
