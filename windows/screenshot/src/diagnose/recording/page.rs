//! A window with nothing but a color, so that everybody knows what a movie has to show.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::Duration;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, PAINTSTRUCT, RDW_INVALIDATE, RDW_UPDATENOW,
    RedrawWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW, MSG, PostMessageW,
    PostThreadMessageW, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, WM_APP, WM_ERASEBKGND, WM_PAINT, WM_QUIT,
    WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result as Outcome, w};

use super::super::stage;
use super::super::tour::{Done, Tour};
use crate::geometry::{Area, Size};

const PAGE: PCWSTR = w!("ScreenshotRecordedPage");
const REPAINT: u32 = WM_APP + 1;
/// Red, green and blue of what the page shows, one after the other. The second one is there only during a pause.
pub const COLORS: [[u8; 3]; 4] = [[206, 48, 44], [236, 204, 40], [44, 158, 78], [40, 84, 214]];
pub const BEFORE: usize = 0;
pub const PAUSED: usize = 1;
pub const AFTER: usize = 2;
pub const LAST: usize = 3;
/// Between the edges of the page and the area that is recorded.
const MARGIN: i32 = 20;

/// The color of the moment. There is only one page at a time.
static COLOR: AtomicU32 = AtomicU32::new(0);

/// It has a thread of its own.
pub struct Page {
    place: Area,
    window: usize,
    thread: u32,
    worker: Option<JoinHandle<()>>,
}

impl Page {
    /// In the upper left part of the stage, so that there is room for the bar below.
    pub fn on(tour: &Tour<'_>) -> Done<Self> {
        let around = stage::page(tour.monitor.place);
        let half = Size { width: around.width() / 2, height: around.height() / 2 };
        let page = Self::new(Area::new(around.origin().moved(40, 40), half))?;
        sleep(Duration::from_millis(300));
        Ok(page)
    }

    /// As much of it as is recorded.
    pub fn area(&self) -> Area {
        self.place.grown(-MARGIN)
    }

    fn new(place: Area) -> Done<Self> {
        COLOR.store(BEFORE as u32, Ordering::Relaxed);
        let (ready, is_ready) = mpsc::channel();
        let worker = thread::spawn(move || {
            let window = open(place);
            let number = window.as_ref().map(|window| window.0.expose_provenance()).map_err(ToString::to_string);
            // SAFETY: Only asks for a number.
            let _ = ready.send(number.map(|number| (number, unsafe { GetCurrentThreadId() })));
            let Ok(window) = window else { return };
            let mut message = MSG::default();
            // SAFETY: The window belongs to this thread, which takes its messages until it is told to end.
            unsafe {
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    DispatchMessageW(&message);
                }
                let _ = DestroyWindow(window);
            }
        });
        let (window, thread) = is_ready.recv().map_err(|error| error.to_string())??;
        Ok(Self { place, window, thread, worker: Some(worker) })
    }

    /// Shows one of the colors, and waits until it can be seen.
    pub fn show(&self, color: usize) -> Done {
        COLOR.store(color as u32, Ordering::Relaxed);
        let window = HWND(std::ptr::with_exposed_provenance_mut(self.window));
        // SAFETY: Only posts a message to the window of the page.
        unsafe { PostMessageW(Some(window), REPAINT, WPARAM(0), LPARAM(0)) }.map_err(|error| error.to_string())?;
        sleep(Duration::from_millis(150));
        Ok(())
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        // SAFETY: Only asks the thread to end.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn open(place: Area) -> Outcome<HWND> {
    // SAFETY: The window belongs to this thread.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: PAGE,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            PAGE,
            w!("Page"),
            WS_POPUP,
            place.left,
            place.top,
            place.width(),
            place.height(),
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        Ok(window)
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    // SAFETY: The system calls this with a window of this class, on its own thread. The brush is given back.
    unsafe {
        match message {
            WM_ERASEBKGND => LRESULT(1),
            REPAINT => {
                let _ = RedrawWindow(Some(window), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
                LRESULT(0)
            }
            WM_PAINT => {
                let (mut picture, mut area) = (PAINTSTRUCT::default(), RECT::default());
                let context = BeginPaint(window, &mut picture);
                let _ = GetClientRect(window, &mut area);
                let [red, green, blue] = COLORS[COLOR.load(Ordering::Relaxed) as usize % COLORS.len()];
                let brush = CreateSolidBrush(COLORREF(u32::from_be_bytes([0, blue, green, red])));
                FillRect(context, &area, brush);
                let _ = DeleteObject(brush.into());
                let _ = EndPaint(window, &picture);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, first, second),
        }
    }
}
