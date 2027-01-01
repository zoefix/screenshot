//! Hears every click, and every key if somebody wants to see them, whatever program has the keyboard. That happens on a
//! thread of its own, because some mice have something to say eight thousand times in each second. Nothing of it is
//! kept.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTDEVICE_FLAGS, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, PostMessageW, RI_KEY_BREAK,
    RI_KEY_E0, RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_DOWN, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_INPUT, WM_NULL,
};
use windows::core::{PCWSTR, Result, w};

use crate::geometry::Point;
use crate::monitors;

/// The numbers that devices of a kind have.
const DESKTOP: u16 = 1;
const MOUSE: u16 = 2;
const KEYBOARD: u16 = 6;
/// What comes with a key and is none, and a letter that some program has typed.
const NO_KEYS: [u16; 2] = [0xFF, 0xE7];

/// A key as the keyboard reports it. As with everything that could tell what somebody types, there is no `Debug`.
#[derive(Clone, Copy)]
pub struct Key {
    /// The number that Windows has for it, the same for the left and the right one of two.
    pub number: u16,
    pub scan: u16,
    /// One that the first keyboards did not have, such as the arrows next to the block with the numbers.
    pub is_extended: bool,
    pub is_down: bool,
}

pub enum Heard {
    /// A button of the mouse has gone down there on the desktop.
    Click(Point),
    Key(Key),
}

/// Ends when it is dropped, and nobody has to wait for that.
#[derive(Debug)]
pub struct Listener(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    is_over: AtomicBool,
    /// The window that the system talks to, as soon as there is one.
    window: AtomicUsize,
}

impl Listener {
    /// `tell` gets everything on another thread.
    pub fn start(wants_keys: bool, tell: impl Fn(Heard) + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let same = Arc::clone(&shared);
        // Without it nothing of this is shown, and everything else goes on.
        thread::spawn(move || {
            let _ = listen(wants_keys, &same, &tell);
        });
        Self(shared)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.0.is_over.store(true, Ordering::SeqCst);
        let window = HWND(std::ptr::with_exposed_provenance_mut(self.0.window.load(Ordering::SeqCst)));
        if !window.is_invalid() {
            // SAFETY: Only wakes up the thread. Posting to a window that is gone fails and does nothing else.
            let _ = unsafe { PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0)) };
        }
    }
}

fn register(wants_keys: bool, flags: RAWINPUTDEVICE_FLAGS, window: HWND) -> Result<()> {
    let device =
        |usage: u16| RAWINPUTDEVICE { usUsagePage: DESKTOP, usUsage: usage, dwFlags: flags, hwndTarget: window };
    let devices = [device(MOUSE), device(KEYBOARD)];
    let count = if wants_keys { 2 } else { 1 };
    // SAFETY: The structures have the size that is given, and the window belongs to this thread.
    unsafe { RegisterRawInputDevices(&devices[..count], size_of::<RAWINPUTDEVICE>() as u32) }
}

fn listen(wants_keys: bool, shared: &Shared, tell: &impl Fn(Heard)) -> Result<()> {
    /// The system knows only one listener in each process, so the next one waits until the last one is done.
    static TURN: Mutex<()> = Mutex::new(());

    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: The window belongs to this thread and is destroyed at the end, and the messages are those of this thread.
    unsafe {
        let (kind, name) = (w!("STATIC"), PCWSTR::null());
        let (style, more) = (WINDOW_STYLE(0), WINDOW_EX_STYLE(0));
        let window = CreateWindowExW(more, kind, name, style, 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        shared.window.store(window.0.expose_provenance(), Ordering::SeqCst);
        let result = register(wants_keys, RIDEV_INPUTSINK, window);
        let mut message = MSG::default();
        while result.is_ok() && !shared.is_over.load(Ordering::SeqCst) && GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if message.message == WM_INPUT
                && let Some(heard) = read(message.lParam)
            {
                tell(heard);
            }
            // The system clears away what belongs to the message.
            DispatchMessageW(&message);
        }
        let _ = register(wants_keys, RIDEV_REMOVE, HWND::default());
        let _ = DestroyWindow(window);
        result
    }
}

/// Nothing when it is of no interest.
fn read(handle: LPARAM) -> Option<Heard> {
    const CLICKS: u32 = RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_MIDDLE_BUTTON_DOWN | RI_MOUSE_RIGHT_BUTTON_DOWN;
    let mut input = RAWINPUT::default();
    let (mut size, header) = (size_of::<RAWINPUT>() as u32, size_of::<RAWINPUTHEADER>() as u32);
    let handle = HRAWINPUT(std::ptr::with_exposed_provenance_mut(handle.0 as usize));
    // SAFETY: There is as much room as the size says.
    let length = unsafe { GetRawInputData(handle, RID_INPUT, Some((&raw mut input).cast()), &mut size, header) };
    if length == u32::MAX || length < header {
        return None;
    }
    if input.header.dwType == RIM_TYPEMOUSE.0 {
        // SAFETY: The header says that this is about a mouse.
        let buttons = unsafe { input.data.mouse.Anonymous.Anonymous.usButtonFlags };
        return (u32::from(buttons) & CLICKS != 0).then(|| Heard::Click(monitors::pointer()));
    }
    if input.header.dwType != RIM_TYPEKEYBOARD.0 {
        return None;
    }
    // SAFETY: The header says that this is about a keyboard.
    let keyboard = unsafe { input.data.keyboard };
    let flags = u32::from(keyboard.Flags);
    (!NO_KEYS.contains(&keyboard.VKey)).then(|| {
        Heard::Key(Key {
            number: keyboard.VKey,
            scan: keyboard.MakeCode,
            is_extended: flags & RI_KEY_E0 != 0,
            is_down: flags & RI_KEY_BREAK == 0,
        })
    })
}
