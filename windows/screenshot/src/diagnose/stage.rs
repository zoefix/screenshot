//! Something to capture: a window with a page on every monitor, and a backdrop that hides everything else. So nothing of
//! the person who sits there gets into any picture.

use std::fs;
use std::path::Path;
use std::sync::{Mutex, mpsc};
use std::thread::{self, JoinHandle, sleep};
use std::time::Duration;

use screenshot_codec::{PngOptions, encode_png};
use screenshot_image::Image;
use windows::Win32::Foundation::{COLORREF, HGLOBAL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmFlush, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DT_LEFT,
    DT_SINGLELINE, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect, GetStockObject, HDC, NULL_PEN,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_DIB;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Shell::{DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    FindWindowExW, FindWindowW, GA_ROOT, GWLP_USERDATA, GetAncestor, GetClientRect, GetForegroundWindow,
    GetMenuItemCount, GetMenuItemRect, GetMenuStringW, GetMessageW, GetShellWindow, GetWindowLongPtrW,
    GetWindowThreadProcessId, HMENU, MF_BYPOSITION, MF_STRING, MN_GETHMENU, MSG, PostMessageW, PostThreadMessageW,
    RegisterClassW, SMTO_ABORTIFHUNG, SW_SHOWNOACTIVATE, SendMessageTimeoutW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, ShowWindow, TPM_RETURNCMD, TrackPopupMenu, WM_APP, WM_CANCELMODE, WM_DROPFILES, WM_ERASEBKGND,
    WM_PAINT, WM_QUIT, WNDCLASSW, WS_EX_ACCEPTFILES, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, HWND_TOPMOST, IsWindowVisible, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WM_CLOSE,
};
use windows::core::{Error, PCWSTR, Result, w};

use super::hand::{click, move_to};
use crate::geometry::{Area, Point, Size};
use crate::keyboard;
use crate::monitors::{self, Monitor};
use crate::report::now;

const CLASS: PCWSTR = w!("ScreenshotStage");
const OPEN_MENU: u32 = WM_APP + 1;
/// The last file that was dropped on it.
static DROPPED: Mutex<Option<String>> = Mutex::new(None);

/// Red, green and blue of the middle of the page.
const PAPER: [u8; 3] = [250, 251, 253];
pub const CARD: [u8; 3] = [236, 240, 250];

#[derive(Debug)]
pub struct Stage {
    thread: u32,
    worker: Option<JoinHandle<()>>,
}

impl Stage {
    pub fn new(monitors: &[Monitor]) -> Result<Self> {
        let places: Vec<(Area, f32)> = monitors.iter().map(|monitor| (monitor.place, monitor.scale)).collect();
        let (ready, is_ready) = mpsc::channel();
        let worker = thread::spawn(move || {
            let windows: Vec<HWND> = places
                .iter()
                .flat_map(|&(place, scale)| [open(place, scale, false), open(page(place), scale, true)])
                .filter_map(Result::ok)
                .collect();
            // SAFETY: The windows belong to this thread, which takes their messages until it is told to end.
            unsafe {
                // On monitors with HDR the system sometimes loses a part of what was painted, so it is painted once more.
                for _ in 0..2 {
                    for &window in &windows {
                        let _ = RedrawWindow(Some(window), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
                    }
                    // Two frames later everything is on the screen for sure.
                    let _ = DwmFlush();
                    let _ = DwmFlush();
                }
                let _ = ready.send(GetCurrentThreadId());
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    DispatchMessageW(&message);
                }
                for window in windows {
                    let _ = DestroyWindow(window);
                }
            }
        });
        let thread = is_ready.recv().map_err(|_| Error::from_thread())?;
        Ok(Self { thread, worker: Some(worker) })
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        // A thread with an open menu does not hear anything else.
        close_menu();
        // SAFETY: Only asks the thread to end.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Takes the keyboard away from the window that has it, as other programs do now and then.
pub fn take_keyboard() -> std::result::Result<(), String> {
    // SAFETY: The two threads share their input only during the call. Without that the system would not allow it.
    unsafe {
        let stage = FindWindowW(CLASS, None).map_err(|error| format!("no stage: {error}"))?;
        let (own, other) = (GetCurrentThreadId(), GetWindowThreadProcessId(GetForegroundWindow(), None));
        let _ = AttachThreadInput(own, other, true);
        let is_taken = SetForegroundWindow(stage).as_bool();
        let _ = AttachThreadInput(own, other, false);
        if is_taken { Ok(()) } else { Err("the system keeps the keyboard where it is".into()) }
    }
}

/// Gives the keyboard to the desktop, which belongs to another program.
pub fn leave_keyboard() -> std::result::Result<(), String> {
    // SAFETY: Only asks which one it is.
    let desktop = unsafe { GetShellWindow() };
    if keyboard::take(desktop) { Ok(()) } else { Err("the desktop does not take the keyboard".into()) }
}

/// Waits until the keys go to a window of this class, or to something in it.
pub fn wait_for_keyboard(class: PCWSTR) -> std::result::Result<(), String> {
    // SAFETY: The name of a class is a constant.
    let wanted = unsafe { class.to_string() }.map_err(|error| error.to_string())?;
    for _ in 0..200 {
        if class_in_front() == wanted && class_with_keyboard() == wanted {
            return Ok(());
        }
        sleep(Duration::from_millis(5));
    }
    Err("the program does not take the keyboard back".into())
}

/// Clicks where the mouse is, so that a window of this class gets the keyboard. Once in a hundred times nothing comes of a
/// click, and then people do it again.
pub fn click_for_keyboard(class: PCWSTR) -> std::result::Result<(), String> {
    for _ in 0..2 {
        click();
        if wait_for_keyboard(class).is_ok() {
            return Ok(());
        }
        println!("a click was in vain, and a {} has the keyboard", class_in_front());
    }
    click();
    wait_for_keyboard(class)
}

/// Once in a while a window of the system comes in front of another one. Whoever wants to go on there clicks on its title,
/// which is so many pixels below its upper edge.
pub fn click_on_title(window: HWND, below: i32) -> std::result::Result<(), String> {
    println!("a {} was in front of a window that is needed", class_in_front());
    let mut place = RECT::default();
    // SAFETY: Both fail without harm if the window has gone.
    unsafe {
        let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, how);
        GetWindowRect(window, &mut place).map_err(|error| error.to_string())?;
    }
    move_to(Point::new((place.left + place.right) / 2, place.top + below));
    sleep(Duration::from_millis(100));
    click();
    sleep(Duration::from_millis(300));
    Ok(())
}

/// Opens a menu, as programs have them, and leaves it open. It closes by itself when somebody clicks elsewhere.
pub fn open_menu(at: Point) -> std::result::Result<(), String> {
    // SAFETY: Only posts a message to the page, which has to open its menu itself.
    unsafe {
        let mut page = None;
        while let Ok(window) = FindWindowExW(None, page, CLASS, None) {
            page = Some(window);
            // Pages have a negative scale.
            if GetWindowLongPtrW(window, GWLP_USERDATA) < 0 {
                let place = LPARAM((at.y << 16 | at.x & 0xFFFF) as isize);
                return PostMessageW(Some(window), OPEN_MENU, WPARAM(0), place).map_err(|error| error.to_string());
            }
        }
    }
    Err("there is no page".into())
}

/// Clicks on an entry of the menu that is open. Keys go to whatever program is in front, and on some machines another one
/// comes to the front while a menu is open. Whoever has a mouse does not even notice that.
pub fn choose(entry: &str) -> std::result::Result<(), String> {
    const FIRST: u32 = 0;
    // SAFETY: Only looks at the menu, which stays open until something is chosen. Its name fits into the place for it.
    let place = unsafe {
        let window = FindWindowW(w!("#32768"), None).map_err(|_| "there is no menu".to_owned())?;
        let menu = SendMessageW(window, MN_GETHMENU, None, None);
        let menu = HMENU(std::ptr::with_exposed_provenance_mut(menu.0 as usize));
        let count = u32::try_from(GetMenuItemCount(Some(menu))).map_err(|_| "the menu cannot be read")?;
        let name = |index: u32| {
            let mut name = [0; 128];
            let length = GetMenuStringW(menu, index, Some(&mut name), MF_BYPOSITION);
            String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
        };
        let index = (FIRST..count)
            .find(|&index| name(index).split('\t').next() == Some(entry))
            .ok_or_else(|| format!("the menu has no \"{entry}\""))?;
        let mut place = RECT::default();
        GetMenuItemRect(None, menu, index, &mut place).map_err(|error| error.to_string())?;
        Point::new((place.left + place.right) / 2, (place.top + place.bottom) / 2)
    };
    move_to(place);
    sleep(Duration::from_millis(120));
    click();
    Ok(())
}

/// Waits for a file that is dropped on the page.
pub fn wait_for_file() -> std::result::Result<String, String> {
    for _ in 0..300 {
        if let Some(file) = DROPPED.lock().ok().and_then(|mut dropped| dropped.take()) {
            return Ok(file);
        }
        sleep(Duration::from_millis(10));
    }
    Err("nothing was dropped".into())
}

/// Closes the window that has the keyboard, if it is of this class, and makes sure that it is gone.
pub fn close_window_in_front(class: &str) -> std::result::Result<(), String> {
    if class_in_front() != class {
        return Err(format!("the window in front is a {}", class_in_front()));
    }
    // SAFETY: Only asks it to close.
    unsafe {
        let window = GetForegroundWindow();
        PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|error| error.to_string())?;
        // Those of the system take their time on slow machines.
        for _ in 0..1000 {
            if !IsWindowVisible(window).as_bool() || class_in_front() != class {
                return Ok(());
            }
            sleep(Duration::from_millis(10));
        }
    }
    Err("the window does not close".into())
}

pub fn close_menu() {
    // SAFETY: Only sends a message without data, and does not wait for long.
    unsafe {
        let mut last = None;
        while let Ok(window) = FindWindowExW(None, last, CLASS, None) {
            last = Some(window);
            SendMessageTimeoutW(window, WM_CANCELMODE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None);
        }
    }
    sleep(Duration::from_millis(50));
}

pub fn class_in_front() -> String {
    // SAFETY: Only asks.
    monitors::class(unsafe { GetForegroundWindow() })
}

/// Of the window that gets the keys. In the program in front there may be none.
pub fn class_with_keyboard() -> String {
    // SAFETY: Only asks.
    monitors::class(unsafe { GetAncestor(monitors::keyboard().1, GA_ROOT) })
}

/// Where the window lies on a monitor.
pub fn page(monitor: Area) -> Area {
    let part = |x: f32, y: f32| {
        Point::new(
            monitor.left + (monitor.width() as f32 * x) as i32,
            monitor.top + (monitor.height() as f32 * y) as i32,
        )
    };
    Area::between(part(0.2, 0.12), part(0.8, 0.86))
}

/// The scale is kept with the window; that of a page is negative.
fn open(place: Area, scale: f32, is_page: bool) -> Result<HWND> {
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
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_ACCEPTFILES,
            CLASS,
            w!("Stage"),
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
        SetWindowLongPtrW(window, GWLP_USERDATA, (if is_page { -scale } else { scale } * 100.0) as isize);
        if is_page {
            let (round, size) = (DWMWCP_ROUND, size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32);
            // Before Windows 11 it has square corners like all others.
            let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), size);
        }
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        Ok(window)
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    // SAFETY: The system calls this with a window of this class, on its own thread.
    unsafe {
        match message {
            WM_ERASEBKGND => LRESULT(1),
            WM_DROPFILES => {
                let drop = HDROP(std::ptr::with_exposed_provenance_mut(first.0));
                let mut name = [0; 1024];
                let length = DragQueryFileW(drop, 0, Some(&mut name)) as usize;
                DragFinish(drop);
                if let Ok(mut dropped) = DROPPED.lock() {
                    *dropped = Some(String::from_utf16_lossy(&name[..length]));
                }
                LRESULT(0)
            }
            OPEN_MENU => {
                if let Ok(menu) = CreatePopupMenu() {
                    for (number, text) in [w!("Open"), w!("Rename"), w!("Delete")].into_iter().enumerate() {
                        let _ = AppendMenuW(menu, MF_STRING, number + 1, text);
                    }
                    let (x, y) = (i32::from(second.0 as i16), i32::from((second.0 >> 16) as i16));
                    let _ = SetForegroundWindow(window);
                    let _ = TrackPopupMenu(menu, TPM_RETURNCMD, x, y, None, window, None);
                    let _ = DestroyMenu(menu);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut picture = PAINTSTRUCT::default();
                let context = BeginPaint(window, &mut picture);
                let mut area = RECT::default();
                let _ = GetClientRect(window, &mut area);
                match GetWindowLongPtrW(window, GWLP_USERDATA) as f32 / 100.0 {
                    scale if scale < 0.0 => paint_page(context, area, -scale),
                    _ => paint_backdrop(context, area),
                }
                let _ = EndPaint(window, &picture);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, first, second),
        }
    }
}

fn color([red, green, blue]: [u8; 3]) -> COLORREF {
    COLORREF(u32::from(blue) << 16 | u32::from(green) << 8 | u32::from(red))
}

/// Something on the page that can be told apart from the rest: its place on a page of this size.
pub fn card(page: Area) -> Area {
    let part = |x: f32, y: f32| {
        Point::new(page.left + (page.width() as f32 * x) as i32, page.top + (page.height() as f32 * y) as i32)
    };
    Area::between(part(0.5, 0.66), part(0.92, 0.94))
}

/// The colors of dawn.
unsafe fn paint_backdrop(context: HDC, area: RECT) {
    const BANDS: i32 = 256;
    for band in 0..BANDS {
        let share = band as f32 / BANDS as f32;
        let mix = |from: f32, to: f32| (from + (to - from) * share) as u8;
        let (left, right) = (area.right * band / BANDS, area.right * (band + 1) / BANDS);
        let strip = RECT { left, right, ..area };
        // SAFETY: Paints into the window that asked for it.
        unsafe { fill(context, strip, [mix(36.0, 214.0), mix(52.0, 120.0), mix(104.0, 132.0)]) };
    }
}

unsafe fn fill(context: HDC, area: RECT, paint: [u8; 3]) {
    // SAFETY: The brush is given back after it was used.
    unsafe {
        let brush = CreateSolidBrush(color(paint));
        FillRect(context, &area, brush);
        let _ = DeleteObject(brush.into());
    }
}

unsafe fn paint_page(context: HDC, area: RECT, scale: f32) {
    let pixels = |points: f32| (points * scale) as i32;
    let part = |x: f32, y: f32| ((area.right as f32 * x) as i32, (area.bottom as f32 * y) as i32);
    // SAFETY: Paints into the window that asked for it, and every object made here is given back here.
    unsafe {
        fill(context, area, PAPER);
        fill(context, RECT { bottom: pixels(36.0), ..area }, [232, 235, 241]);
        let place = card(Area { left: 0, top: 0, right: area.right, bottom: area.bottom });
        let rect = |place: Area| RECT { left: place.left, top: place.top, right: place.right, bottom: place.bottom };
        fill(context, rect(place), [196, 202, 216]);
        fill(context, rect(place.grown(-pixels(1.0).max(1))), CARD);
        SetBkMode(context, TRANSPARENT);
        let write = |text: &str, (left, top): (i32, i32), points: f32, weight: i32, ink: [u8; 3]| {
            let font = CreateFontW(
                -pixels(points),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let old = SelectObject(context, font.into());
            SetTextColor(context, color(ink));
            let mut words: Vec<u16> = text.encode_utf16().collect();
            let mut place = RECT { left, top, ..area };
            DrawTextW(context, &mut words, &mut place, DT_LEFT | DT_SINGLELINE);
            SelectObject(context, old);
            let _ = DeleteObject(font.into());
        };
        write("Getting started with Aurora", part(0.08, 0.16), 26.0, 700, [28, 30, 38]);
        let second = "Set up your workspace in three steps. No account required.";
        write(second, part(0.08, 0.26), 14.0, 400, [96, 100, 112]);
        for (index, line) in
            ["Install the command line tools", "Connect a project", "Share a preview"].iter().enumerate()
        {
            let (left, top) = part(0.08, 0.4 + index as f32 * 0.14);
            let side = pixels(26.0);
            let brush = CreateSolidBrush(color([222, 229, 250]));
            let old = [SelectObject(context, brush.into()), SelectObject(context, GetStockObject(NULL_PEN))];
            let _ = Ellipse(context, left, top, left + side, top + side);
            old.into_iter().for_each(|object| {
                SelectObject(context, object);
            });
            let _ = DeleteObject(brush.into());
            write(line, (left + side + pixels(14.0), top + pixels(2.0)), 15.0, 600, [28, 30, 38]);
        }
    }
}

/// What can be seen in a part of the desktop, as BGRA without gaps.
pub fn look_at(area: Area) -> Option<Vec<u8>> {
    let copy = |pixels: &[u8]| {
        let mut pixels = pixels.to_vec();
        pixels.iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = 255);
        pixels
    };
    crate::freeze::look_at(area, copy).ok()
}

pub fn photograph(area: Area, file: &Path) -> std::result::Result<(), String> {
    keep(&look_at(area).ok_or("the desktop cannot be seen")?, area.size(), file)
}

/// Writes pixels as BGRA into a file.
pub fn keep(pixels: &[u8], size: Size, file: &Path) -> std::result::Result<(), String> {
    let (width, height) = (size.width as usize, size.height as usize);
    let image = Image::new(pixels, width, height, width * 4).map_err(|error| error.to_string())?;
    let options = PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 4 };
    let png = encode_png(&image, None, &options).map_err(|error| format!("{error:?}"))?;
    fs::write(file, png).map_err(|error| format!("{}: {error}", file.display()))
}

/// The brightness of a pixel once it has stayed the same for a while.
pub fn wait_until_calm(at: Point) -> std::result::Result<u32, String> {
    let (mut last, mut times) = (brightness(at), 0);
    for _ in 0..200 {
        sleep(Duration::from_millis(15));
        let current = brightness(at);
        times = if current == last { times + 1 } else { 0 };
        last = current;
        if times == 8 {
            return Ok(last);
        }
    }
    Err("the screen does not come to rest".into())
}

/// The sum of all channels of a pixel.
fn brightness(at: Point) -> u32 {
    let pixel = Area::new(at, Size { width: 1, height: 1 });
    look_at(pixel).map_or(0, |bytes| bytes[..3].iter().map(|&byte| u32::from(byte)).sum())
}

/// Until a pixel is darker than it was, which is a frame after the frozen picture has appeared.
pub fn wait_for_dark(at: Point, before: u32) -> std::result::Result<i64, String> {
    for _ in 0..400 {
        if brightness(at) * 100 < before * 98 {
            return Ok(now());
        }
        sleep(Duration::from_millis(1));
    }
    Err(format!("the screen never got dark; its brightness was {before} and is {}", brightness(at)))
}

/// Copies one format from the clipboard.
fn paste(format: u32) -> Option<Vec<u8>> {
    // SAFETY: The memory is read while it is locked and the clipboard is open, and only as far as it reaches.
    unsafe {
        OpenClipboard(None).ok()?;
        let bytes = GetClipboardData(format).ok().and_then(|handle| {
            let memory = HGLOBAL(handle.0);
            let start = GlobalLock(memory).cast::<u8>();
            let bytes = (!start.is_null()).then(|| std::slice::from_raw_parts(start, GlobalSize(memory)).to_vec());
            let _ = GlobalUnlock(memory);
            bytes
        });
        let _ = CloseClipboard();
        bytes
    }
}

/// The room for the shadow, as the app comes: above, on both sides and below, in points.
pub const ROOM: [f32; 3] = [19.0, 28.0, 37.0];

/// The selection was `size`; around it there is room for the shadow.
pub fn check_clipboard(size: Size, scale: f32, folder: Option<&Path>) -> std::result::Result<(), String> {
    let pixels = |points: f32| (points * scale).round() as i32;
    let [top, side, bottom] = ROOM.map(pixels);
    let wanted = Size { width: size.width + 2 * side, height: size.height + top + bottom };
    // SAFETY: Only asks for a number.
    let png = paste(unsafe { RegisterClipboardFormatW(w!("PNG")) }).ok_or("there is no PNG on the clipboard")?;
    let number = |bytes: &[u8]| i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let found = Size { width: number(&png[16..]), height: number(&png[20..]) };
    let is_near = |a: Size, b: Size| (a.width - b.width).abs() <= 2 && (a.height - b.height).abs() <= 2;
    if !is_near(found, wanted) {
        return Err(format!("the image is {found:?} instead of {wanted:?}"));
    }
    if let Some(folder) = folder {
        fs::write(folder.join("copied.png"), &png).map_err(|error| error.to_string())?;
    }
    let bitmap = paste(CF_DIB.0.into()).ok_or("there is no bitmap on the clipboard")?;
    let number = |at: usize| i32::from_le_bytes([bitmap[at], bitmap[at + 1], bitmap[at + 2], bitmap[at + 3]]);
    let (width, height) = (number(4), number(8));
    let at = |x: i32, y: i32| {
        let start = 40 + (((height - 1 - y) * width + x) * 4) as usize;
        [bitmap[start + 2], bitmap[start + 1], bitmap[start]]
    };
    if at(0, 0) != [255; 3] {
        return Err(format!("the corner of the bitmap is {:?} instead of white", at(0, 0)));
    }
    // To the right of the words there is nothing but paper.
    let paper = at(width - side - pixels(30.0), height / 2);
    if paper.iter().zip(PAPER).any(|(&a, b)| a.abs_diff(b) > 2) {
        return Err(format!("the page is {paper:?} instead of {PAPER:?}"));
    }
    Ok(())
}
