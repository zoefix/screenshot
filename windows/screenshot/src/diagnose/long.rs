//! Lets a page of its own scroll by itself to its end, and compares the long image with the page, pixel by pixel. All
//! of it is real: the wheel goes through the system, the pictures come from the screen, and the encoder puts them
//! together.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, PAINTSTRUCT, RDW_INVALIDATE,
    RDW_UPDATENOW, RedrawWindow, SetDIBitsToDevice,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW, MSG,
    PostThreadMessageW, RegisterClassW, SW_SHOWNOACTIVATE, ShowWindow, WHEEL_DELTA, WM_ERASEBKGND, WM_MOUSEWHEEL,
    WM_PAINT, WM_QUIT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result as Outcome, w};

use super::hand::{click, drag, move_to, press, press_hot_key};
use super::picture::Picture;
use super::stage::{self, ROOM};
use super::watched::Watched;
use crate::app::CLASS;
use crate::geometry::{Area, Point, Size};
use crate::monitors::Monitor;

const PAGE: PCWSTR = w!("ScreenshotLongPage");
/// The page is so many times as high as its window.
const PARTS: i32 = 5;
/// Between the edges of the window and the area that is selected.
const MARGIN: i32 = 20;
/// What a notch of the wheel does in most browsers, in points.
const NOTCH: f32 = 100.0;

/// The first row that can be seen, in parts of 120. There is only one page at a time.
static OFFSET: AtomicI32 = AtomicI32::new(0);
/// A notch in pixels.
static STEP: AtomicI32 = AtomicI32::new(100);

/// Blue, green and red of a row of the page. No two of them are alike.
fn color(row: i32) -> [u8; 3] {
    let [blue, green, red, _] = row.cast_unsigned().wrapping_mul(0x9E37_79B1).to_be_bytes();
    [blue, green, red]
}

/// A window with a page that scrolls, on a thread of its own.
struct Page {
    thread: u32,
    worker: Option<JoinHandle<()>>,
}

impl Page {
    fn new(place: Area, scale: f32) -> Result<Self, String> {
        OFFSET.store(0, Ordering::Relaxed);
        STEP.store((NOTCH * scale).round() as i32, Ordering::Relaxed);
        let (ready, is_ready) = mpsc::channel();
        let worker = thread::spawn(move || {
            let window = open(place);
            // SAFETY: Only asks for a number.
            let _ = ready.send(window.as_ref().map(|_| unsafe { GetCurrentThreadId() }).map_err(ToString::to_string));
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
        let thread = is_ready.recv().map_err(|error| error.to_string())??;
        Ok(Self { thread, worker: Some(worker) })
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
    // SAFETY: The system calls this with a window of this class, on its own thread.
    unsafe {
        match message {
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEWHEEL => {
                let mut area = RECT::default();
                let _ = GetClientRect(window, &mut area);
                let delta = i32::from((first.0 >> 16) as i16);
                let last = area.bottom * (PARTS - 1) * WHEEL_DELTA as i32;
                let offset = OFFSET.load(Ordering::Relaxed) - delta * STEP.load(Ordering::Relaxed);
                OFFSET.store(offset.clamp(0, last), Ordering::Relaxed);
                // Right after the screen was put together, or it would often show a half of it.
                let _ = DwmFlush();
                let _ = RedrawWindow(Some(window), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
                LRESULT(0)
            }
            WM_PAINT => {
                paint(window);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, first, second),
        }
    }
}

/// All of it in one go, so that nobody ever sees a half of it.
///
/// # Safety
///
/// The window has to be one of this thread that has asked for it.
unsafe fn paint(window: HWND) {
    let (mut picture, mut area) = (PAINTSTRUCT::default(), RECT::default());
    // SAFETY: There are as many pixels as the header says.
    unsafe {
        let context = BeginPaint(window, &mut picture);
        let _ = GetClientRect(window, &mut area);
        let first = OFFSET.load(Ordering::Relaxed) / WHEEL_DELTA as i32;
        let row = |row: i32| {
            let [blue, green, red] = color(first + row);
            [blue, green, red, 255].repeat(area.right as usize)
        };
        let pixels: Vec<u8> = (0..area.bottom).flat_map(row).collect();
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: area.right,
                biHeight: -area.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let (width, height) = (area.right as u32, area.bottom as u32);
        let bits = pixels.as_ptr().cast();
        SetDIBitsToDevice(context, 0, 0, width, height, 0, 0, 0, height, bits, &about, DIB_RGB_COLORS);
        let _ = EndPaint(window, &picture);
    }
}

/// `index` is the number of the monitor.
pub fn check(index: usize, monitor: &Monitor, app: &Watched, pictures: Option<&Path>) -> Result<(), String> {
    let keep = |name: &str| match pictures {
        Some(folder) => stage::photograph(monitor.place, &folder.join(format!("{} {name}.png", index + 1))),
        None => Ok(()),
    };
    // In the upper left part of the stage, so that there is room for the panel next to it.
    let around = stage::page(monitor.place);
    let half = Size { width: around.width() / 2, height: around.height() / 2 };
    let place = Area::new(around.origin().moved(40, 40), half);
    let page = Page::new(place, monitor.scale)?;
    let selected = place.grown(-MARGIN);
    sleep(Duration::from_millis(300));
    let before = app.memory()?;
    app.forget();

    move_to(selected.origin());
    sleep(Duration::from_millis(60));
    press_hot_key();
    app.wait(&format!("shown {index} "))?;
    stage::wait_for_keyboard(CLASS)?;
    drag(selected.origin(), Point::new(selected.right, selected.bottom), || Ok(()))?;
    sleep(Duration::from_millis(60));
    press(VIRTUAL_KEY(b'L'.into()));
    let [left, top, right, bottom] = app.wait("rolling ")?[..] else { return Err("no button".into()) };
    // The first picture comes as soon as the selection is gone.
    app.wait("rolled ")?;
    keep("long image begins")?;
    move_to(Point::new((left + right) as i32 / 2, (top + bottom) as i32 / 2));
    sleep(Duration::from_millis(100));
    click();
    sleep(Duration::from_secs(1));
    keep("long image grows")?;

    let (rows, mut length) = (place.height() * PARTS - 2 * MARGIN, 0);
    while length < rows - 2 {
        let stopped = |problem: String| format!("the page has stopped after {length} rows of {rows}: {problem}");
        length = app.wait("rolled ").map_err(stopped)?.first().map_or(0, |&length| length as i32);
    }
    // It notices by itself that nothing more comes.
    sleep(Duration::from_secs(3));
    println!("monitor {}: memory before {before}, and with a long image {}", index + 1, app.memory()?);
    keep("long image at its end")?;
    press(VK_RETURN);
    app.wait("copied")?;
    let image = PathBuf::from(app.wait_for_words("kept ")?);
    keep("long image finished")?;
    if let Some(folder) = pictures {
        let _ = std::fs::copy(&image, folder.join(format!("{} long image.png", index + 1)));
    }
    let image = Picture::read(&image).map_err(|error| format!("the image cannot be read: {error}"))?;
    drop(page);

    compare(&image, selected.size(), rows, monitor.scale)?;
    println!("monitor {}: a long image has all {rows} rows of its page", index + 1);
    Ok(())
}

/// Around the image there is room for its shadow, and its corners are round. Everything else has to be the page. A
/// selection may be off by a pixel, and nobody knows how many rows are missing at the top then.
fn compare(image: &Picture, area: Size, rows: i32, scale: f32) -> Result<(), String> {
    let [top, side, bottom] = ROOM.map(|points| (points * scale).round() as i32);
    let size = Size { width: image.size.width - 2 * side, height: image.size.height - top - bottom };
    if (size.width - area.width).abs() > 2 || (size.height - rows).abs() > 2 {
        return Err(format!("the long image is {size:?} instead of {} x {rows}", area.width));
    }
    let corner = (26.0 * scale).round() as i32;
    let is_row = |y: i32, row: i32| {
        let [blue, green, red] = color(row);
        let skipped = if y < corner || y >= size.height - corner { corner } else { 0 };
        (skipped..size.width - skipped).all(|x| image.at(side + x, top + y) == [red, green, blue, 255])
    };
    let first = (MARGIN - 2..=MARGIN + 2).find(|&first| is_row(corner, first + corner));
    let first = first.ok_or("the image does not begin where the page does")?;
    match (0..size.height).find(|&y| !is_row(y, first + y)) {
        Some(y) => {
            let [blue, green, red] = color(first + y);
            let wrong = (0..size.width).filter(|&x| image.at(side + x, top + y) != [red, green, blue, 255]);
            let (count, x) = (wrong.clone().count(), wrong.clone().next().unwrap_or(0));
            let pixel = image.at(side + x, top + y);
            Err(format!("row {y} of {} has {count} wrong pixels, the first one at {x}: {pixel:?}", size.height))
        }
        None => Ok(()),
    }
}
