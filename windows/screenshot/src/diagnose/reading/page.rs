//! A page that lies above everything else, with a few lines and a code of which every letter is known.

use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::Duration;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DT_LEFT,
    DT_SINGLELINE, DeleteObject, DrawTextW, EndPaint, FillRect, HBRUSH, HDC, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GWLP_USERDATA, GetClientRect,
    GetMessageW, GetWindowLongPtrW, HWND_TOPMOST, MSG, PostThreadMessageW, RegisterClassW, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_ERASEBKGND, WM_PAINT,
    WM_QUIT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, w};

use super::Done;
use crate::geometry::{Area, Size};
use crate::monitors::Monitor;

const CLASS: PCWSTR = w!("ScreenshotWords");

/// Of the page, in points, and where it lies on the monitor. Beside it there is room for the card.
pub const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 230.0;
const MARGIN: f32 = 24.0;
/// Where all lines begin, and where the middle of the first one is.
pub const LEFT: f32 = 24.0;
pub const FIRST_LINE: f32 = 38.0;

/// A line of the page.
pub struct Words {
    pub text: &'static str,
    /// Servers do not have all of them, and then the line is not there.
    family: PCWSTR,
    points: f32,
    top: f32,
}

pub const WORDS: [Words; 4] = [
    Words { text: "Reading works on this computer", family: w!("Segoe UI"), points: 26.0, top: 20.0 },
    Words { text: "Nothing leaves it and nobody needs an account", family: w!("Segoe UI"), points: 16.0, top: 66.0 },
    Words { text: "圖片裡的文字可以複製", family: w!("Microsoft JhengHei UI"), points: 26.0, top: 108.0 },
    Words { text: "画像の文字をコピーできます", family: w!("Yu Gothic UI"), points: 26.0, top: 160.0 },
];

/// A QR code that says `https://a.example`, and how large each of its dots is.
const CODE: [&str; 21] = [
    "#######..#....#######",
    "#.....#..#....#.....#",
    "#.###.#.###.#.#.###.#",
    "#.###.#..###..#.###.#",
    "#.###.#..###..#.###.#",
    "#.....#.......#.....#",
    "#######.#.#.#.#######",
    "........##...........",
    "###.#####.##.##...#..",
    "##.##....####.###...#",
    ".####.##...###..#.###",
    "..#..#....#.....#..#.",
    "#...######..#..#.#...",
    "........##.###.##..##",
    "#######.#..####.#.###",
    "#.....#.#.##.#.##....",
    "#.###.#.#.#......#..#",
    "#.###.#..#..#.#.##...",
    "#.###.#.#..##...#.#.#",
    "#.....#.###.....#..#.",
    "#######.#..##...##.##",
];
const DOT: f32 = 4.0;

/// The lines that this computer has a font for.
pub fn words() -> impl Iterator<Item = Words> {
    WORDS.into_iter().filter(|words| has_font(words.family))
}

fn has_font(family: PCWSTR) -> bool {
    let (mut fonts, mut index, mut exists) = (None, 0, BOOL(0));
    // SAFETY: All places are valid during the calls.
    unsafe {
        let Ok(writing) = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) else { return false };
        let _ = writing.GetSystemFontCollection(&mut fonts, false);
        let Some(fonts) = fonts else { return false };
        fonts.FindFamilyName(family, &mut index, &mut exists).is_ok() && exists.as_bool()
    }
}

/// A window with the words, which lies above everything else. It goes with this.
pub struct Page {
    /// On the desktop.
    pub place: Area,
    thread: u32,
    worker: Option<JoinHandle<()>>,
}

impl Page {
    pub fn open(monitor: &Monitor) -> Done<Self> {
        let scale = monitor.scale;
        let pixels = |points: f32| (points * scale).round() as i32;
        let origin = monitor.place.origin().moved(pixels(MARGIN), pixels(MARGIN));
        let place = Area::new(origin, Size { width: pixels(WIDTH), height: pixels(HEIGHT) });
        let (ready, is_ready) = mpsc::channel();
        let worker = thread::spawn(move || {
            // SAFETY: The window belongs to this thread, which takes its messages until it is told to end.
            unsafe {
                let Ok(window) = window(place, scale) else { return };
                let _ = ready.send(GetCurrentThreadId());
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    DispatchMessageW(&message);
                }
                let _ = DestroyWindow(window);
            }
        });
        let thread = is_ready.recv().map_err(|_| "there is no page to read")?;
        // Until it is on the screen for sure.
        sleep(Duration::from_millis(300));
        Ok(Self { place, thread, worker: Some(worker) })
    }
}

impl Page {
    /// Lies above everything else again. When a window closes, the system brings another one to the front.
    pub fn raise(&self) {
        // SAFETY: Only moves the page up, which is there as long as this.
        unsafe {
            if let Ok(window) = FindWindowW(CLASS, None) {
                let how = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
                let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, how);
            }
        }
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

/// The scale is kept with the window.
unsafe fn window(place: Area, scale: f32) -> windows::core::Result<HWND> {
    // SAFETY: The window belongs to this thread.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: CLASS,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!("Words"),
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
        SetWindowLongPtrW(window, GWLP_USERDATA, (scale * 100.0) as isize);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = UpdateWindow(window);
        Ok(window)
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    // SAFETY: The system calls this with a window of this class, on its own thread.
    unsafe {
        match message {
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut picture = PAINTSTRUCT::default();
                let context = BeginPaint(window, &mut picture);
                let mut area = RECT::default();
                let _ = GetClientRect(window, &mut area);
                paint(context, area, GetWindowLongPtrW(window, GWLP_USERDATA) as f32 / 100.0);
                let _ = EndPaint(window, &picture);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, first, second),
        }
    }
}

unsafe fn paint(context: HDC, area: RECT, scale: f32) {
    let pixels = |points: f32| (points * scale).round() as i32;
    // SAFETY: Paints into the window that asked for it, and every object made here is given back here.
    unsafe {
        let brushes = [COLORREF(0x00FF_FFFF), COLORREF(0x0020_1C1C)].map(|color| CreateSolidBrush(color));
        let [paper, ink]: [HBRUSH; 2] = brushes;
        FillRect(context, &area, paper);
        SetBkMode(context, TRANSPARENT);
        SetTextColor(context, COLORREF(0x0020_1C1C));
        for Words { text, family, points, top } in words() {
            let font = CreateFontW(
                -pixels(points),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                family,
            );
            let old = SelectObject(context, font.into());
            let mut units: Vec<u16> = text.encode_utf16().collect();
            let mut place = RECT { left: pixels(LEFT), top: pixels(top), ..area };
            DrawTextW(context, &mut units, &mut place, DT_LEFT | DT_SINGLELINE);
            SelectObject(context, old);
            let _ = DeleteObject(font.into());
        }
        let dot = pixels(DOT);
        let (left, top) = (area.right - pixels(24.0) - 21 * dot, area.bottom - pixels(36.0) - 21 * dot);
        for (y, row) in (0..).zip(CODE) {
            for (x, _) in (0..).zip(row.bytes()).filter(|(_, letter)| *letter == b'#') {
                let (left, top) = (left + x * dot, top + y * dot);
                FillRect(context, &RECT { left, top, right: left + dot, bottom: top + dot }, ink);
            }
        }
        for brush in brushes {
            let _ = DeleteObject(brush.into());
        }
    }
}
