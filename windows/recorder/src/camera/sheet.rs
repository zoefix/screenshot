//! A window of which this program draws every pixel. It lies above all others and never takes the keyboard.

use std::{ptr, slice};

use windows::Win32::Foundation::{COLORREF, HWND, POINT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SW_SHOWNA, ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, Result};

#[derive(Debug)]
pub struct Sheet {
    pub window: HWND,
    context: HDC,
    /// The pixels, and what was there before them.
    bitmap: Option<(HBITMAP, HGDIOBJ)>,
    bits: *mut u8,
    side: u32,
}

impl Sheet {
    /// A square without any size yet. `title` is for screen readers. If it `lets_through`, the mouse does not notice
    /// it.
    pub fn new(class: PCWSTR, title: &str, lets_through: bool) -> Result<Self> {
        let through = if lets_through { WS_EX_TRANSPARENT } else { Default::default() };
        // SAFETY: The window belongs to this thread and is destroyed by `drop`, and so is the context.
        unsafe {
            let window = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | through,
                class,
                &HSTRING::from(title),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            Ok(Self { window, context: CreateCompatibleDC(None), bitmap: None, bits: ptr::null_mut(), side: 0 })
        }
    }

    pub fn show(&self) {
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { ShowWindow(self.window, SW_SHOWNA) };
    }

    /// Draws all pixels anew, in a square with this side, whose corner is at this place of the desktop.
    pub fn draw(&mut self, side: u32, (left, top): (i32, i32), paint: impl FnOnce(&mut [u8])) -> Result<()> {
        if self.side != side || self.bitmap.is_none() {
            self.resize(side)?;
        }
        let (place, source) = (POINT { x: left, y: top }, POINT::default());
        let size = SIZE { cx: side as i32, cy: side as i32 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        // SAFETY: The bitmap has as many pixels as the side says, and the system is done with it after the flush. All
        // structures are only read during the call.
        unsafe {
            let _ = GdiFlush();
            paint(slice::from_raw_parts_mut(self.bits, side as usize * side as usize * 4));
            UpdateLayeredWindow(
                self.window,
                None,
                Some(&place),
                Some(&size),
                Some(self.context),
                Some(&source),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }

    fn resize(&mut self, side: u32) -> Result<()> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side as i32,
                // From top to bottom.
                biHeight: -(side as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        self.forget();
        let mut bits = ptr::null_mut();
        // SAFETY: The bitmap stays in the context until `forget` takes it out again.
        unsafe {
            let bitmap = CreateDIBSection(Some(self.context), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            self.bitmap = Some((bitmap, SelectObject(self.context, bitmap.into())));
        }
        (self.bits, self.side) = (bits.cast(), side);
        Ok(())
    }

    fn forget(&mut self) {
        if let Some((bitmap, before)) = self.bitmap.take() {
            // SAFETY: Both belong to this object, and nobody looks at the pixels any more.
            unsafe {
                SelectObject(self.context, before);
                let _ = DeleteObject(bitmap.into());
            }
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        self.forget();
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = DeleteDC(self.context);
            let _ = DestroyWindow(self.window);
        }
    }
}
