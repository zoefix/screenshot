//! Opens windows, which are a program of their own, and looks at how long that takes and at what is left of it.

use std::collections::HashSet;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, PW_RENDERFULLCONTENT,
    PostMessageW, WM_CLOSE,
};
use windows::core::{BOOL, PWSTR, w};

use super::stage::keep;
use super::usage;
use super::watched::Watched;
use crate::commands::Command;
use crate::geometry::{Area, Size};
use crate::report::{milliseconds, now};

/// As long as people get to wait for a window, in milliseconds.
const LONGEST_WAIT: f64 = 1000.0;
/// Nobody sees a program that is about to end, and while everything else works hard that has taken 18 seconds.
const LONGEST_END: Duration = Duration::from_secs(60);
/// Nothing that is only a background and a title has so many.
const FEWEST_COLORS: usize = 40;

/// Where the program is, if there is one next to this one.
pub fn program() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.parent()?.join(r"Studio\Screenshot Studio.exe");
    program.is_file().then_some(program)
}

/// Twice, because Windows has to read it from the disk only once.
pub fn check(program: &Path, app: &Watched, pictures: Option<&Path>) -> Result<(), String> {
    for time in ["for the first time", "once more"] {
        let picture = pictures.map(|folder| folder.join("settings.png"));
        let name = format!("the window of the settings {time}");
        open(program, &name, app, picture, || app.ask(Command::Settings), |_| Ok(()))?;
    }
    ask_again(program, app)
}

/// Whoever wants to see the settings gets to see them, even when the program has just lost its last window and is about to end. On a
/// busy computer that takes a while.
fn ask_again(program: &Path, app: &Watched) -> Result<(), String> {
    for pause in [0, 1300, 1500, 1600, 2000] {
        sleep(Duration::from_millis(pause));
        app.ask(Command::Settings)?;
        let (window, _) = wait_for(|| window_of(program))
            .ok_or_else(|| format!("the settings do not open {pause} ms after they were closed"))?;
        sleep(Duration::from_secs(1));
        close(window)?;
        wait_for(|| (!is_shown(window)).then_some(())).ok_or("the settings do not close")?;
    }
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    let is_gone = || app.helpers(&name).is_ok_and(|programs| programs.is_empty());
    wait_up_to(LONGEST_END, || is_gone().then_some(())).ok_or("something is left of the settings")?;
    app.forget();
    println!("the settings open again at any time");
    Ok(())
}

/// Opens a window, closes it again as soon as there is something in it, and waits until nothing is left of the program.
/// `name` is what people call it, `picture` a file for what it looks like, `ask` does what makes it open, and `work` is what
/// to do in it.
pub fn open(
    program: &Path,
    name: &str,
    app: &Watched,
    picture: Option<PathBuf>,
    ask: impl FnOnce() -> Result<(), String>,
    work: impl FnOnce(HWND) -> Result<(), String>,
) -> Result<(), String> {
    app.forget();
    let start = now();
    ask()?;
    let (window, process) = wait_for(|| window_of(program)).ok_or_else(|| format!("{name} does not open"))?;
    let visible = milliseconds(start, now());
    let drawn = wait_for(|| photograph(window).filter(|(pixels, _)| is_drawn(pixels)));
    let time = milliseconds(start, now());
    let (pixels, size) = drawn.ok_or_else(|| format!("{name} stays empty"))?;
    if let Some(file) = picture {
        keep(&pixels, size, &file)?;
    }
    sleep(Duration::from_secs(1));
    let memory = usage::memory(process.id).ok_or_else(|| format!("{name} has closed by itself"))?;
    println!("{name}: there after {visible:.0} ms, drawn after {time:.0} ms, {memory}");
    if time > LONGEST_WAIT {
        println!("that is more than the {LONGEST_WAIT} ms that people get to wait at most");
    }
    work(window)?;

    close(window)?;
    app.wait("studio-closed").map_err(|problem| {
        let window = if is_shown(window) { "still open" } else { "closed" };
        let program = if process.has_ended() { "gone" } else { "still there" };
        format!("{problem}. {name} is {window}, and its program is {program}")
    })?;
    let has_ended = || process.has_ended().then_some(());
    wait_up_to(LONGEST_END, has_ended).ok_or_else(|| format!("something is left of {name}"))?;
    println!("nothing is left of it");
    Ok(())
}

/// Asks a window to close, as its user does.
fn close(window: HWND) -> Result<(), String> {
    // SAFETY: Only sends a message.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|error| error.to_string()) }
}

struct Process {
    id: u32,
    handle: OwnedHandle,
}

impl Process {
    fn has_ended(&self) -> bool {
        // SAFETY: The handle is open.
        unsafe { WaitForSingleObject(HANDLE(self.handle.as_raw_handle()), 0) == WAIT_OBJECT_0 }
    }
}

fn wait_for<T>(look: impl FnMut() -> Option<T>) -> Option<T> {
    wait_up_to(Duration::from_secs(20), look)
}

fn wait_up_to<T>(patience: Duration, mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + patience;
    loop {
        if let Some(found) = look() {
            return Some(found);
        }
        if Instant::now() > deadline {
            return None;
        }
        sleep(Duration::from_millis(5));
    }
}

/// Where Windows shows an announcement, if it does.
pub fn announcement() -> Option<Area> {
    let mut last = None;
    // They are not among the windows that `EnumWindows` knows.
    // SAFETY: Only asks.
    while let Ok(window) = unsafe { FindWindowExW(None, last, w!("Windows.UI.Core.CoreWindow"), None) } {
        last = Some(window);
        let mut place = RECT::default();
        // SAFETY: The place belongs to this function.
        let has_place = unsafe { GetWindowRect(window, &mut place).is_ok() };
        let owner = process_of(window).and_then(|process| path_of(&process)).unwrap_or_default();
        if has_place && place.bottom > place.top && is_shown(window) && owner.ends_with(r"\ShellExperienceHost.exe") {
            let RECT { left, top, right, bottom } = place;
            return Some(Area { left, top, right, bottom });
        }
    }
    None
}

/// Whether people can see a window of this program.
pub fn is_open(program: &Path) -> bool {
    window_of(program).is_some()
}

/// The window of this program that people can see.
fn window_of(program: &Path) -> Option<(HWND, Process)> {
    unsafe extern "system" fn note(window: HWND, all: LPARAM) -> BOOL {
        // SAFETY: The list lives as long as the search, which is the only one to call this.
        unsafe { (*std::ptr::with_exposed_provenance_mut::<Vec<HWND>>(all.0 as usize)).push(window) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: The callback only runs during the call.
    unsafe {
        let _ = EnumWindows(Some(note), LPARAM((&raw mut all).expose_provenance() as isize));
    }
    all.into_iter().filter(|&window| is_shown(window)).find_map(|window| {
        let process = process_of(window)?;
        let path = path_of(&process)?;
        path.eq_ignore_ascii_case(&program.to_string_lossy()).then_some((window, process))
    })
}

fn is_shown(window: HWND) -> bool {
    let mut cloaked = 0_u32;
    // SAFETY: The place has the size that is given.
    unsafe {
        let place = (&raw mut cloaked).cast();
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, place, size_of::<u32>() as u32);
        IsWindowVisible(window).as_bool() && cloaked == 0
    }
}

fn process_of(window: HWND) -> Option<Process> {
    let mut id = 0;
    // SAFETY: The handle belongs to nobody else.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut id));
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, id).ok()?;
        Some(Process { id, handle: OwnedHandle::from_raw_handle(handle.0) })
    }
}

fn path_of(process: &Process) -> Option<String> {
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    // SAFETY: The length is that of the buffer.
    unsafe {
        let handle = HANDLE(process.handle.as_raw_handle());
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length).ok()?;
    }
    Some(String::from_utf16_lossy(&path[..length as usize]))
}

/// What the window itself has drawn, as BGRA. It lies behind the stage, where nobody else can see it.
fn photograph(window: HWND) -> Option<(Vec<u8>, Size)> {
    let mut place = RECT::default();
    // SAFETY: The bitmap belongs to this function, has room for the whole window, and is gone at the end.
    unsafe {
        GetWindowRect(window, &mut place).ok()?;
        let size = Size { width: place.right - place.left, height: place.bottom - place.top };
        if size.width <= 0 || size.height <= 0 {
            return None;
        }
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.width,
                biHeight: -size.height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let canvas = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(canvas), &about, DIB_RGB_COLORS, &mut bits, None, 0);
        let pixels = bitmap.ok().and_then(|bitmap| {
            let before = SelectObject(canvas, bitmap.into());
            let is_done = PrintWindow(window, canvas, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool();
            let length = size.width as usize * size.height as usize * 4;
            let mut pixels = is_done.then(|| std::slice::from_raw_parts(bits.cast::<u8>(), length).to_vec());
            // It does not say how transparent they are.
            pixels.iter_mut().flat_map(|pixels| pixels.chunks_exact_mut(4)).for_each(|pixel| pixel[3] = 255);
            SelectObject(canvas, before);
            let _ = DeleteObject(bitmap.into());
            pixels
        });
        let _ = DeleteDC(canvas);
        pixels.map(|pixels| (pixels, size))
    }
}

/// Whether there is more than an empty window.
fn is_drawn(pixels: &[u8]) -> bool {
    let colors: HashSet<[u8; 3]> =
        pixels.chunks_exact(4).step_by(3).map(|pixel| [pixel[0], pixel[1], pixel[2]]).collect();
    colors.len() >= FEWEST_COLORS
}
