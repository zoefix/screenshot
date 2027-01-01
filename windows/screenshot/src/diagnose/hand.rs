//! The mouse and the keyboard of somebody who uses the program.

use std::thread::sleep;
use std::time::Duration;

use screenshot_settings::{HotKey, Modifiers, Settings, key};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_DELETE, VK_DOWN, VK_F15, VK_F16, VK_INSERT, VK_PRIOR, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetCursorPos};

use crate::geometry::Point;

/// The keys of the program that is checked. No other one has them, above all not the copy that the user has installed: it
/// would take a picture then, or record.
const CAPTURE: VIRTUAL_KEY = VK_F15;
const RECORD: VIRTUAL_KEY = VK_F16;

/// Gives the program these keys.
pub fn listen(settings: &mut Settings) {
    let hot_key = |key: VIRTUAL_KEY| Some(HotKey::new(Modifiers::CONTROL.with(Modifiers::SHIFT), key.0));
    settings.set(&key::CAPTURE_KEY, hot_key(CAPTURE));
    settings.set(&key::RECORD_KEY, hot_key(RECORD));
}

fn send(inputs: &[INPUT]) {
    // SAFETY: The structures are complete.
    unsafe { SendInput(inputs, size_of::<INPUT>() as i32) };
}

fn stroke(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    // Without this they are those of the number pad, which belong to a screen reader.
    let is_apart = (VK_PRIOR.0..=VK_DOWN.0).contains(&key.0) || [VK_INSERT, VK_DELETE].contains(&key);
    let flags = if is_apart { flags | KEYEVENTF_EXTENDEDKEY } else { flags };
    let input = KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } }
}

/// All keys go down in this order and up in the other one.
pub fn chord(keys: &[VIRTUAL_KEY]) {
    let down = keys.iter().map(|&key| stroke(key, KEYBD_EVENT_FLAGS(0)));
    let up = keys.iter().rev().map(|&key| stroke(key, KEYEVENTF_KEYUP));
    send(&down.chain(up).collect::<Vec<_>>());
}

/// The key goes up again whatever happens meanwhile.
pub fn hold(key: VIRTUAL_KEY, meanwhile: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    send(&[stroke(key, KEYBD_EVENT_FLAGS(0))]);
    sleep(Duration::from_millis(20));
    let result = meanwhile();
    send(&[stroke(key, KEYEVENTF_KEYUP)]);
    result
}

pub fn press(key: VIRTUAL_KEY) {
    chord(&[key]);
}

/// Writes letters and digits. An input method would offer other characters for them, in a window that is in the way, so
/// where there may be one they go past it.
pub fn write(text: &str) {
    if has_input_method() {
        let stroke = |unit: u16, flags: KEYBD_EVENT_FLAGS| {
            let input = KEYBDINPUT { wScan: unit, dwFlags: KEYEVENTF_UNICODE | flags, ..Default::default() };
            INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } }
        };
        let both =
            text.encode_utf16().flat_map(|unit| [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP].map(|up| stroke(unit, up)));
        return send(&both.collect::<Vec<_>>());
    }
    for letter in text.bytes() {
        let key = VIRTUAL_KEY(letter.to_ascii_uppercase().into());
        if letter.is_ascii_uppercase() { chord(&[VK_SHIFT, key]) } else { press(key) }
    }
}

/// Whether Chinese, Japanese or Korean is written in the window in front.
fn has_input_method() -> bool {
    // SAFETY: Only asks. The lower ten bits of the number are the language.
    let layout = unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) };
    [0x04, 0x11, 0x12].contains(&(layout.0.addr() & 0x3FF))
}

pub fn press_hot_key() {
    chord(&[VK_CONTROL, VK_SHIFT, CAPTURE]);
}

pub fn press_record_key() {
    chord(&[VK_CONTROL, VK_SHIFT, RECORD]);
}

pub fn move_to(place: Point) {
    // SAFETY: Moves the pointer and nothing else.
    unsafe {
        let _ = SetCursorPos(place.x, place.y);
    }
}

fn button(flags: MOUSE_EVENT_FLAGS) {
    let input = MOUSEINPUT { dwFlags: flags, ..Default::default() };
    send(&[INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: input } }]);
}

/// Where the pointer is.
pub fn click() {
    button(MOUSEEVENTF_LEFTDOWN);
    sleep(Duration::from_millis(30));
    button(MOUSEEVENTF_LEFTUP);
}

pub fn right_click() {
    button(MOUSEEVENTF_RIGHTDOWN);
    sleep(Duration::from_millis(30));
    button(MOUSEEVENTF_RIGHTUP);
}

/// Calls `meanwhile` before the button goes up.
pub fn drag(from: Point, to: Point, meanwhile: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    const STEPS: i32 = 12;
    move_to(from);
    sleep(Duration::from_millis(20));
    button(MOUSEEVENTF_LEFTDOWN);
    for step in 1..=STEPS {
        move_to(Point::new(from.x + (to.x - from.x) * step / STEPS, from.y + (to.y - from.y) * step / STEPS));
        sleep(Duration::from_millis(12));
    }
    let result = meanwhile();
    button(MOUSEEVENTF_LEFTUP);
    result
}
