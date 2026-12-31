//! A Direct3D device that runs on the processor, and pictures that leave it.

use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
    ID3D11Multithread, ID3D11Texture2D,
};
use windows::core::{Error, Interface, Result};

use crate::geometry::Area;

#[derive(Debug, Clone)]
pub struct Gpu {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
}

impl Gpu {
    pub fn new() -> Result<Self> {
        let (mut device, mut context) = (None, None);
        // SAFETY: Both places are valid for the duration of the call.
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
        }
        let (device, context) = device.zip(context).ok_or_else(|| Error::from(E_FAIL))?;
        // Sessions are prepared on other threads and copy their pictures with this device.
        // SAFETY: Only switches on locks.
        let _ = unsafe { device.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true) };
        Ok(Self { device, context })
    }

    /// Lets `see` look at a part of a picture: the bytes of a row, and all rows.
    pub fn read<T>(&self, picture: &ID3D11Texture2D, area: Area, see: impl FnOnce(usize, &[u8]) -> T) -> Result<T> {
        let mut description = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: Only fills in the description.
        unsafe { picture.GetDesc(&mut description) };
        let all = Area { left: 0, top: 0, right: description.Width as i32, bottom: description.Height as i32 };
        let area = area.shared_with(all).ok_or_else(|| Error::from(E_FAIL))?;
        description.Width = area.width() as u32;
        description.Height = area.height() as u32;
        description.Usage = D3D11_USAGE_STAGING;
        description.BindFlags = 0;
        description.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        description.MiscFlags = 0;
        let part = D3D11_BOX {
            left: area.left as u32,
            top: area.top as u32,
            front: 0,
            right: area.right as u32,
            bottom: area.bottom as u32,
            back: 1,
        };
        // SAFETY: The part lies within the picture. The memory is read only while it is mapped, and as far as it reaches.
        unsafe {
            let mut copy = None;
            self.device.CreateTexture2D(&description, None, Some(&mut copy))?;
            let copy = copy.ok_or_else(|| Error::from(E_FAIL))?;
            self.context.CopySubresourceRegion(&copy, 0, 0, 0, 0, picture, 0, Some(&part));
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let stride = mapped.RowPitch as usize;
            let rows = std::slice::from_raw_parts(mapped.pData.cast::<u8>(), stride * area.height() as usize);
            let result = see(stride, rows);
            self.context.Unmap(&copy, 0);
            Ok(result)
        }
    }
}
