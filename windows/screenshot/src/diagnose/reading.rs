//! Has a page read of which every word is known, like somebody who wants the text and not the picture.

use std::env;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, CloseHandle, HGLOBAL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET, DT_LEFT,
    DT_SINGLELINE, DeleteObject, DrawTextW, EndPaint, FillRect, HBRUSH, HDC, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT, UpdateWindow,
};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::ProcessStatus::K32EnumProcesses;
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_C, VK_CONTROL, VK_ESCAPE, VK_O};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetClientRect, GetMessageW,
    GetWindowLongPtrW, MSG, PostThreadMessageW, RegisterClassW, SW_SHOWNOACTIVATE, SetWindowLongPtrW, ShowWindow,
    WM_ERASEBKGND, WM_PAINT, WM_QUIT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{BOOL, PCWSTR, PWSTR, w};

use super::hand::{chord, click, drag, move_to, press, press_hot_key};
use super::stage;
use super::watched::Watched;
use crate::geometry::{Area, Point, Size};
use crate::monitors::Monitor;
use crate::reading::CARD;
use crate::report::{milliseconds, now};

type Done<T = ()> = Result<T, String>;

const CLASS: PCWSTR = w!("ScreenshotWords");
const READER: &str = "screenshot-reader.exe";
/// The program that reads ends ten seconds after the last picture, and everybody else may need some time as well.
const LONGEST_END: Duration = Duration::from_secs(30);

/// Of the page, in points, and where it lies on the monitor. Beside it there is room for the card.
const WIDTH: f32 = 560.0;
const HEIGHT: f32 = 230.0;
const MARGIN: f32 = 24.0;

/// A line of the page.
struct Words {
    text: &'static str,
    /// Servers do not have all of them, and then the line is not there.
    family: PCWSTR,
    points: f32,
    top: f32,
}

const WORDS: [Words; 4] = [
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

/// `index` is the number of the monitor. Without `copies` the clipboard stays as it is.
pub fn check(index: usize, monitor: &Monitor, app: &Watched, pictures: Option<&Path>, copies: bool) -> Done {
    let program = env::current_exe().map_err(|error| error.to_string())?.with_file_name(READER);
    if !program.exists() || !program.with_file_name("Models").exists() {
        println!("there is nothing that could read next to this program");
        return Ok(());
    }
    let pixels = |points: f32| (points * monitor.scale).round() as i32;
    let origin = monitor.place.origin().moved(pixels(MARGIN), pixels(MARGIN));
    let place = Area::new(origin, Size { width: pixels(WIDTH), height: pixels(HEIGHT) });
    let page = Page::open(place, monitor.scale)?;
    let keep = |name: &str| -> Done {
        let Some(folder) = pictures else { return Ok(()) };
        sleep(Duration::from_millis(400));
        stage::photograph(monitor.place, &folder.join(format!("{} {name}.png", index + 1)))
    };

    let inside = place.grown(-pixels(6.0));
    let (from, to) = (inside.origin(), Point::new(inside.right, inside.bottom));
    move_to(from);
    sleep(Duration::from_millis(60));
    app.forget();
    press_hot_key();
    app.wait(&format!("shown {index} "))?;
    stage::wait_for_keyboard(crate::app::CLASS)?;
    drag(from, to, || Ok(()))?;
    sleep(Duration::from_millis(40));
    let pressed = now();
    press(VK_O);
    app.wait("reading ")?;
    app.wait("hidden")?;
    // The first time may take longer on a slow computer than the ten seconds that everything else gets.
    let found = app.wait("read ").or_else(|_| app.wait("read "))?;
    let [read, lines, codes] = found[..] else { return Err("the program said something else".into()) };
    println!("read {lines} lines and {codes} codes after {:.0} ms", milliseconds(pressed, read));
    if codes != 1 {
        return Err(format!("there are {codes} codes instead of one"));
    }
    if !is_running(&program) {
        return Err("the program that reads does not wait for another picture".into());
    }
    app.wait("text ")?;
    if copies {
        compare()?;
    }
    let corners = app.wait("text-card ")?;
    let [left, top, right, bottom] = corners[..] else { return Err("no place for the card".into()) };
    let card = Area { left: left as i32, top: top as i32, right: right as i32, bottom: bottom as i32 };
    // SAFETY: The name of a class is a constant.
    let class = unsafe { CARD.to_string() }.map_err(|error| error.to_string())?;
    if stage::class_in_front() == class {
        return Err("the card has taken the keyboard".into());
    }
    move_to(Point::new(card.left + pixels(120.0), card.top + pixels(60.0)));
    keep("text")?;

    // Whoever clicks into the text wants to work with it.
    click();
    stage::wait_for_keyboard(CARD)?;
    chord(&[VK_CONTROL, VK_A]);
    sleep(Duration::from_millis(60));
    keep("selected text")?;
    if copies {
        chord(&[VK_CONTROL, VK_C]);
        sleep(Duration::from_millis(200));
        compare().map_err(|problem| format!("copied from the card: {problem}"))?;
    }
    press(VK_ESCAPE);
    app.wait("text-closed")?;
    drop(page);

    let start = Instant::now();
    while is_running(&program) {
        if start.elapsed() > LONGEST_END {
            return Err("the program that reads does not end".into());
        }
        sleep(Duration::from_millis(100));
    }
    println!("monitor {}: the text is right, and the program that reads has ended by itself", index + 1);
    Ok(())
}

/// Whether everything that is written on the page is on the clipboard.
fn compare() -> Done {
    let text = copied_text().ok_or("there is no text on the clipboard")?;
    let dense = |text: &str| text.split_whitespace().collect::<String>();
    for Words { text: wanted, .. } in words() {
        // The space between two words counts, and the one between two characters means nothing.
        let is_there = if wanted.is_ascii() { text.contains(wanted) } else { dense(&text).contains(&dense(wanted)) };
        if !is_there {
            // What is there instead may be something that the user has copied before.
            return Err(format!("\"{wanted}\" is not on the clipboard"));
        }
    }
    Ok(())
}

/// The lines that this computer has a font for.
fn words() -> impl Iterator<Item = Words> {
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

fn copied_text() -> Option<String> {
    // SAFETY: The memory is read while it is locked and the clipboard is open, and only as far as it reaches.
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT.0.into()).ok().and_then(|handle| {
            let memory = HGLOBAL(handle.0);
            let start = GlobalLock(memory).cast::<u16>();
            let units = (!start.is_null()).then(|| std::slice::from_raw_parts(start, GlobalSize(memory) / 2).to_vec());
            let _ = GlobalUnlock(memory);
            units
        });
        let _ = CloseClipboard();
        let units = text?;
        let length = units.iter().position(|&unit| unit == 0).unwrap_or(units.len());
        Some(String::from_utf16_lossy(&units[..length]))
    }
}

/// Whether this very program is running. Another one with the same name may belong to an app that somebody has
/// installed, and more than one way may lead to this one.
fn is_running(program: &Path) -> bool {
    let wanted = program.canonicalize().ok();
    let mut processes = vec![0_u32; 16_384];
    let mut size = 0;
    // SAFETY: The system gets the sizes of both places along with them, and every handle is closed again.
    unsafe {
        let room = size_of_val(&processes[..]) as u32;
        if !K32EnumProcesses(processes.as_mut_ptr(), room, &mut size).as_bool() {
            return false;
        }
        processes.truncate(size as usize / size_of::<u32>());
        processes.into_iter().any(|process| {
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) else { return false };
            let (mut name, mut length) = ([0_u16; 1024], 1024);
            let result = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length);
            let _ = CloseHandle(handle);
            let path = PathBuf::from(String::from_utf16_lossy(&name[..(length as usize).min(name.len())]));
            let has_name = path.file_name().is_some_and(|name| name.eq_ignore_ascii_case(READER));
            result.is_ok() && has_name && path.canonicalize().ok() == wanted
        })
    }
}

/// A window with the words, which lies above everything else. It goes with this.
struct Page {
    thread: u32,
    worker: Option<JoinHandle<()>>,
}

impl Page {
    fn open(place: Area, scale: f32) -> Done<Self> {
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
            let mut place = RECT { left: pixels(24.0), top: pixels(top), ..area };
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
