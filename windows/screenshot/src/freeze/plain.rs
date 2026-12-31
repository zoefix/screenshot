//! The way that has always worked: for Windows 10, and for when the capture service of the system does not answer or
//! refuses. It is slower, and what is brighter than white becomes white.

use std::thread;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_TEXTURE2D_DESC, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GdiFlush, GetDC, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, HICON, ICONINFO,
};
use windows::core::{Error, Result};

use super::Gpu;
use crate::geometry::{Area, Point};

/// Lets `see` look at what can be seen on a part of the desktop: BGRA without gaps between the rows. The last byte of each
/// pixel means nothing.
pub fn look_at<T>(place: Area, see: impl FnOnce(&[u8]) -> T) -> Result<T> {
    look_with_cursor(place, None, see)
}

/// The cursor, and where its top left corner is on the desktop.
#[derive(Clone, Copy)]
struct Cursor(HICON, Point);
// SAFETY: The system shares its cursors with all threads.
unsafe impl Send for Cursor {}
// SAFETY: As above.
unsafe impl Sync for Cursor {}

impl Cursor {
    /// None while it is hidden.
    fn current() -> Option<Self> {
        let mut about = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        let mut icon = ICONINFO::default();
        // SAFETY: The structure has the size it says, and the bitmaps that the system makes are given back.
        unsafe {
            GetCursorInfo(&mut about).ok().filter(|()| about.flags == CURSOR_SHOWING)?;
            GetIconInfo(HICON(about.hCursor.0), &mut icon).ok()?;
            let _ = DeleteObject(icon.hbmMask.into());
            let _ = DeleteObject(icon.hbmColor.into());
        }
        let at = Point::new(about.ptScreenPos.x - icon.xHotspot as i32, about.ptScreenPos.y - icon.yHotspot as i32);
        Some(Self(HICON(about.hCursor.0), at))
    }
}

fn look_with_cursor<T>(place: Area, cursor: Option<Cursor>, see: impl FnOnce(&[u8]) -> T) -> Result<T> {
    let (width, height) = (place.width(), place.height());
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: The bitmap has the size that is copied into it, and lives until it was seen.
    unsafe {
        let screen = GetDC(None);
        let context = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let result = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0).and_then(|bitmap| {
            let old = SelectObject(context, bitmap.into());
            let copied = BitBlt(context, 0, 0, width, height, Some(screen), place.left, place.top, SRCCOPY);
            if let Some(Cursor(icon, at)) = cursor {
                let _ = DrawIconEx(context, at.x - place.left, at.y - place.top, icon, 0, 0, 0, None, DI_NORMAL);
            }
            let _ = GdiFlush();
            let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), width as usize * height as usize * 4);
            let result = copied.map(|()| see(pixels));
            SelectObject(context, old);
            let _ = DeleteObject(bitmap.into());
            result
        });
        let _ = DeleteDC(context);
        ReleaseDC(None, screen);
        result
    }
}

/// Reading the desktop is slow, but several threads can do it side by side.
const PARTS: i32 = 4;

/// A picture of a monitor. Belongs on a thread of its own.
pub fn photograph(gpu: &Gpu, place: Area, shows_cursor: bool) -> Result<ID3D11Texture2D> {
    let cursor = if shows_cursor { Cursor::current() } else { None };
    let description = D3D11_TEXTURE2D_DESC {
        Width: place.width() as u32,
        Height: place.height() as u32,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let mut texture = None;
    // SAFETY: The place for the result is valid during the call.
    unsafe { gpu.device.CreateTexture2D(&description, None, Some(&mut texture))? };
    let texture = texture.ok_or_else(|| Error::from(E_FAIL))?;
    let edge = |part: i32| place.height() * part / PARTS;
    let take = |part: i32| {
        // Somebody is waiting for this, whatever else the computer has to do.
        // SAFETY: Only for this thread, which ends afterwards.
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        let (top, bottom) = (edge(part), edge(part + 1));
        let strip = Area { top: place.top + top, bottom: place.top + bottom, ..place };
        let target = D3D11_BOX {
            top: top as u32,
            bottom: bottom as u32,
            right: description.Width,
            back: 1,
            ..Default::default()
        };
        look_with_cursor(strip, cursor, |pixels| {
            // SAFETY: There are as many pixels as the box is large, and it lies within the texture.
            unsafe {
                let row = description.Width * 4;
                gpu.context.UpdateSubresource(&texture, 0, Some(&target), pixels.as_ptr().cast(), row, 0);
            }
        })
    };
    thread::scope(|scope| {
        let others: Vec<_> = (1..PARTS).map(|part| scope.spawn(move || take(part))).collect();
        let first = take(0);
        others.into_iter().fold(first, |result, part| result.and(part.join().unwrap_or_else(|_| Err(E_FAIL.into()))))
    })?;
    Ok(texture)
}
