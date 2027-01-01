//! Has a page read of which every word is known, like somebody who wants the text and not the picture.

mod page;
mod pinned;

use std::env;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HGLOBAL};
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::ProcessStatus::K32EnumProcesses;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_A, VK_C, VK_CONTROL, VK_ESCAPE, VK_O};
use windows::core::PWSTR;

pub(super) use self::page::{Page, WIDTH};
use self::page::{Words, words};
use super::hand::{chord, drag, move_to, press, press_hot_key};
use super::stage;
use super::watched::Watched;
use crate::geometry::{Area, Point};
use crate::monitors::Monitor;
use crate::reading::CARD;
use crate::report::{milliseconds, now};

type Done<T = ()> = Result<T, String>;

pub(super) const READER: &str = "screenshot-reader.exe";
/// The program that reads ends ten seconds after the last picture, and everybody else may need some time as well.
const LONGEST_END: Duration = Duration::from_secs(30);

/// The program that reads, if it is there with everything that it needs.
pub(super) fn reader() -> Done<Option<PathBuf>> {
    let program = env::current_exe().map_err(|error| error.to_string())?.with_file_name(READER);
    Ok(Some(program).filter(|program| program.exists() && program.with_file_name("Models").exists()))
}

/// `index` is the number of the monitor. Without `copies` the clipboard stays as it is.
pub fn check(index: usize, monitor: &Monitor, app: &Watched, pictures: Option<&Path>, copies: bool) -> Done {
    let Some(program) = reader()? else {
        println!("there is nothing that could read next to this program");
        return Ok(());
    };
    let page = Page::open(monitor)?;
    let keep = |name: &str| -> Done {
        let Some(folder) = pictures else { return Ok(()) };
        sleep(Duration::from_millis(400));
        stage::photograph(monitor.place, &folder.join(format!("{} {name}.png", index + 1)))
    };
    show_card(index, monitor, &page, app, copies, &program, &keep)?;
    pinned::check(index, monitor, &page, app, copies, &keep)?;
    drop(page);

    let start = Instant::now();
    while is_running(&program) {
        if start.elapsed() > LONGEST_END {
            return Err("the program that reads does not end".into());
        }
        sleep(Duration::from_millis(100));
    }
    println!("monitor {}: the program that reads has ended by itself", index + 1);
    Ok(())
}

/// Selects the page, and wants to have its text instead of the picture.
fn show_card(
    index: usize,
    monitor: &Monitor,
    page: &Page,
    app: &Watched,
    copies: bool,
    program: &Path,
    keep: &dyn Fn(&str) -> Done,
) -> Done {
    let pixels = |points: f32| (points * monitor.scale).round() as i32;
    let inside = page.place.grown(-pixels(6.0));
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
    if !is_running(program) {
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
    stage::click_for_keyboard(CARD)?;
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
    println!("monitor {}: the text of a page is right", index + 1);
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

pub(super) fn copied_text() -> Option<String> {
    // Some programs look at everything that was copied, and nobody else gets to the clipboard meanwhile.
    let is_open = (0..20).any(|_| {
        // SAFETY: It is closed again below.
        let is_open = unsafe { OpenClipboard(None) }.is_ok();
        if !is_open {
            sleep(Duration::from_millis(50));
        }
        is_open
    });
    if !is_open {
        return None;
    }
    // SAFETY: The memory is read while it is locked and the clipboard is open, and only as far as it reaches.
    unsafe {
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
