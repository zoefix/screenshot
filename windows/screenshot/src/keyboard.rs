//! Which keys are down, for windows that do something else while one of them is held, and who has the keyboard.

use std::cell::Cell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetFocus, GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS,
    KEYBDINPUT, KEYEVENTF_KEYUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_APPS, VK_ESCAPE, VK_F10, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetForegroundWindow, GetMessageExtraInfo, GetWindowLongPtrW, GetWindowThreadProcessId, MSG,
    SetForegroundWindow, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WS_EX_TOPMOST,
};

use crate::monitors;

thread_local! {
    /// The window of another program that had the keyboard before one of this program got it. All of these belong to
    /// the same thread.
    static LENDER: Cell<HWND> = Cell::default();
}

/// A key that no keyboard has.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
/// Comes along with the keys that this program presses for others.
const OWN: usize = 0x5C4E_E457;
/// What belongs to Windows itself: the start menu, the search and the announcements, the quick settings, the icons behind
/// the arrow, and the overview of all windows. In Windows 11, and in those before it.
const PANELS: [&str; 6] = [
    "Windows.UI.Core.CoreWindow",
    "ControlCenterWindow",
    "TopLevelWindowForOverflowXamlIsland",
    "XamlExplorerHostIslandWindow",
    "NotifyIconOverflowWindow",
    "MultitaskingViewFrame",
];

/// Whether a key was down when the message came that is being handled.
pub fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

/// Whether a key is down right now, whatever program has the keyboard.
pub fn is_held_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

/// Alt alone opens the menu of the program in front as soon as it is let go. Another key in between says that it was
/// meant for something else.
pub fn hush_alt() {
    press(NO_KEY);
}

/// For whoever has the keyboard, and never for this program.
fn press(key: VIRTUAL_KEY) {
    let stroke = |flags: KEYBD_EVENT_FLAGS| {
        let input = KEYBDINPUT { wVk: key, dwFlags: flags, dwExtraInfo: OWN, ..Default::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } }
    };
    let strokes = [stroke(KEYBD_EVENT_FLAGS(0)), stroke(KEYEVENTF_KEYUP)];
    // SAFETY: The structures are complete.
    unsafe { SendInput(&strokes, size_of::<INPUT>() as i32) };
}

/// Whether the message that has just come is about a key that this program has pressed itself.
pub fn is_own(message: &MSG) -> bool {
    // SAFETY: Only asks about the last message of this thread.
    matches!(message.message, WM_KEYDOWN | WM_KEYUP) && unsafe { GetMessageExtraInfo().0 } as usize == OWN
}

/// Whether somebody wants the menu that a click with the right button opens: with the key that many keyboards have for
/// it, or with Shift+F10.
pub fn asks_for_menu(message: &MSG) -> bool {
    let key = VIRTUAL_KEY(message.wParam.0 as u16);
    match message.message {
        WM_KEYUP => key == VK_APPS,
        // F10 alone opens the menu of a program, so the system keeps it apart from other keys.
        WM_SYSKEYDOWN => key == VK_F10 && is_down(VK_SHIFT),
        _ => false,
    }
}

// MARK: Who has the keyboard

/// Whether a window of this class is one of those with which Windows covers the windows of all programs.
pub fn is_panel(class: &str) -> bool {
    PANELS.iter().any(|name| class.starts_with(name))
}

/// Closes the panel of Windows that is in front, if there is one. As long as it is open, the system gives the keyboard to nobody
/// else.
pub fn close_panel() -> bool {
    // SAFETY: Only asks.
    let is_open = is_panel(&monitors::class(unsafe { GetForegroundWindow() }));
    if is_open {
        press(VK_ESCAPE);
    }
    is_open
}

/// Whether the keys come to a window of this thread, and not to something in it or anywhere else.
pub fn is_at(window: HWND) -> bool {
    // SAFETY: Only asks.
    unsafe { GetFocus() == window }
}

/// Whether the window belongs to another program.
fn is_strange(window: HWND) -> bool {
    let mut process = 0;
    // SAFETY: Only fills in the number.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    !window.is_invalid() && process != std::process::id()
}

/// A window of this thread is about to get the keyboard. Whatever windows of this program have it one after the other,
/// in the end it goes back to where it came from.
pub fn remember() {
    // SAFETY: Only asks.
    let front = unsafe { GetForegroundWindow() };
    if is_strange(front) {
        LENDER.set(front);
    }
}

/// Gives the keyboard to a window of this thread, until `give_back`. Returns whether the system has allowed it.
pub fn borrow(window: HWND) -> bool {
    remember();
    is_in_front(window) || take(window)
}

/// Puts a window in front, with the keyboard, and returns whether the system has allowed it. It only does that for the program that
/// the last input was for, and after a countdown that is another one. What this program sends itself counts as well,
/// even if it is a mouse that does not move.
pub fn take(window: HWND) -> bool {
    let nothing = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT::default() } };
    // SAFETY: The structure is complete, and nothing happens if the window is gone.
    unsafe {
        SetForegroundWindow(window).as_bool() || {
            SendInput(&[nothing], size_of::<INPUT>() as i32);
            SetForegroundWindow(window).as_bool()
        }
    }
}

/// While the menu of the icon is open, nobody can tell any more who had the keyboard before. It was the first usual window, and
/// that one is going to get it back.
pub fn remember_desktop() {
    LENDER.set(first_usual());
}

/// The first window that does not stay above all others.
pub fn first_usual() -> HWND {
    let is_usual = |window: &monitors::Window| {
        // SAFETY: Only asks.
        let style = unsafe { GetWindowLongPtrW(window.handle, GWL_EXSTYLE) } as u32;
        style & WS_EX_TOPMOST.0 == 0
    };
    monitors::windows().into_iter().find(is_usual).map_or_else(HWND::default, |window| window.handle)
}

/// Whether the keys come to a window of this thread, or to something in it.
pub fn is_in_front(window: HWND) -> bool {
    // SAFETY: Only asks.
    unsafe { GetForegroundWindow() == window }
}

/// Gives the keyboard back to where it came from. Nothing happens if `window` does not have it any more, because the
/// user has gone elsewhere.
pub fn give_back(window: HWND) {
    let lender = if is_in_front(window) { LENDER.take() } else { HWND::default() };
    if !lender.is_invalid() {
        // SAFETY: The other window may be gone by now, and then nothing happens.
        let _ = unsafe { SetForegroundWindow(lender) };
    }
}
