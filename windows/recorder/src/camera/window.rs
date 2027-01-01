//! The thread that the window of the camera belongs to. It stays until the end, because to close a camera takes longer
//! than a recording can wait.

use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use screenshot_media::{At, Outcome};
use screenshot_recording::{CameraLook, Device, FromRecorder};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, IDC_ARROW, LoadCursorW,
    MA_NOACTIVATE, MSG, PM_REMOVE, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassExW, WHEEL_DELTA,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CAPTURECHANGED, WM_CLOSE, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW,
};
use windows::core::{Error, PCWSTR, Result, w};

use super::devices::cameras;
use super::menu::{self, Choice};
use super::panel::Panel;
use super::texts::Texts;
use crate::messages::Teller;

const CLASS: PCWSTR = w!("ScreenshotCamera");
/// The camera has something new.
const NEWS: u32 = WM_APP;
/// Somebody wants the window to look different, or to go.
const ORDERS: u32 = WM_APP + 1;

#[derive(Debug)]
enum Order {
    Show(CameraLook),
    Hide,
    End,
}

/// Shows what a camera sees, as soon as somebody wants that.
#[derive(Debug)]
pub struct Camera {
    orders: Sender<Order>,
    /// The window that takes the orders. Nobody sees it.
    desk: usize,
    thread: Option<JoinHandle<()>>,
}

impl Camera {
    pub fn start(texts: Texts, teller: Arc<Teller>) -> Outcome<Self> {
        let (orders, inbox) = mpsc::channel();
        let (ready, answer) = mpsc::channel();
        let desk = Desk { orders: inbox, texts, teller };
        let thread = thread::Builder::new().name("camera".into()).spawn(move || run(desk, &ready));
        let thread = Some(thread.at("start a thread")?);
        let desk = answer.recv().at("open a window")?.at("open a window")?;
        Ok(Self { orders, desk, thread })
    }

    /// The window looks like this from now on, or is not there any more. Nobody has to wait for that.
    pub fn show(&self, look: Option<CameraLook>) {
        self.order(look.map_or(Order::Hide, Order::Show));
    }

    fn order(&self, order: Order) {
        // Nobody takes it if the thread has come to its end, and then there is no window either.
        let _ = self.orders.send(order);
        let desk = HWND(std::ptr::with_exposed_provenance_mut(self.desk));
        // SAFETY: Posting to a window that is gone fails and does nothing else.
        let _ = unsafe { PostMessageW(Some(desk), ORDERS, WPARAM(0), LPARAM(0)) };
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.order(Order::End);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the thread has besides the window.
struct Desk {
    orders: Receiver<Order>,
    texts: Texts,
    teller: Arc<Teller>,
}

thread_local! {
    static PANEL: RefCell<Option<Panel>> = const { RefCell::new(None) };
    static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) };
}

/// Windows call back while somebody is busy with one of them. What comes then is not meant for the panel.
fn with<T>(act: impl FnOnce(&mut Panel) -> T) -> Option<T> {
    PANEL.with(|panel| panel.try_borrow_mut().ok()?.as_mut().map(act))
}

fn at_desk<T>(act: impl FnOnce(&Desk) -> T) -> Option<T> {
    DESK.with(|desk| desk.try_borrow().ok()?.as_ref().map(act))
}

fn tell(message: FromRecorder) {
    at_desk(|desk| desk.teller.tell(message));
}

fn run(desk: Desk, ready: &Sender<Result<usize>>) {
    menu::follow_colors();
    DESK.set(Some(desk));
    let window = open_desk();
    let is_open = window.is_ok();
    let _ = ready.send(window.map(|window| window.0.expose_provenance()));
    if is_open {
        listen();
    }
    drop(PANEL.take());
    drop(DESK.take());
}

/// Messages to a window get through even while a menu is open, and those to a thread do not.
fn open_desk() -> Result<HWND> {
    static CLASS_NUMBER: OnceLock<u16> = OnceLock::new();
    // SAFETY: The structure has the size that it says and is only read during the call. The window goes with its
    // thread.
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let number = *CLASS_NUMBER.get_or_init(|| {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_DBLCLKS,
                lpfnWndProc: Some(respond),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: CLASS,
                ..Default::default()
            })
        });
        if number == 0 {
            return Err(Error::from_thread());
        }
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            PCWSTR::null(),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            None,
        )
    }
}

/// Until nobody needs the camera any more.
fn listen() {
    let mut message = MSG::default();
    loop {
        // SAFETY: The structure is written before it is used.
        unsafe {
            if !with(|panel| panel.is_moving()).unwrap_or(false) {
                // Less than 0 is an error, which cannot happen for this thread.
                if GetMessageW(&mut message, None, 0, 0).0 <= 0 {
                    return;
                }
                DispatchMessageW(&message);
                continue;
            }
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    return;
                }
                DispatchMessageW(&message);
            }
            with(Panel::step);
            // Until the next picture of the display.
            if DwmFlush().is_err() {
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

extern "system" fn respond(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONDOWN => _ = with(Panel::grab),
        WM_MOUSEMOVE => _ = with(Panel::drag),
        WM_LBUTTONUP | WM_CAPTURECHANGED => _ = with(Panel::let_go),
        WM_LBUTTONDBLCLK => _ = with(Panel::change_shape),
        WM_MOUSEWHEEL => {
            let steps = f64::from((first.0 >> 16) as u16 as i16) / f64::from(WHEEL_DELTA);
            with(|panel| panel.scroll(steps));
        }
        WM_TIMER => _ = with(|panel| panel.has_rested()),
        WM_RBUTTONUP => choose(window),
        WM_CLOSE => hide(),
        NEWS => _ = with(Panel::listen),
        ORDERS => obey(),
        // SAFETY: Passes on what the system has sent.
        _ => return unsafe { DefWindowProcW(window, message, first, second) },
    }
    LRESULT(0)
}

fn obey() {
    while let Some(order) = at_desk(|desk| desk.orders.try_recv().ok()).flatten() {
        match order {
            Order::Show(look) => show(look),
            Order::Hide => drop(PANEL.take()),
            // SAFETY: Only for this thread.
            Order::End => unsafe { PostQuitMessage(0) },
        }
    }
}

fn show(look: CameraLook) {
    if with(|panel| panel.follow(look.clone())).is_some() {
        return;
    }
    match at_desk(|desk| Panel::open(look, CLASS, NEWS, &desk.texts, desk.teller.clone())) {
        Some(Ok(panel)) => PANEL.set(Some(panel)),
        _ => tell(FromRecorder::Denied { device: Device::Camera, is_forbidden: false }),
    }
}

/// Nobody may hold on to the panel while the menu is open, because its pictures go on.
fn choose(window: HWND) {
    let Some(look) = with(|panel| panel.look().clone()) else { return };
    let Some(texts) = at_desk(|desk| desk.texts.clone()) else { return };
    match menu::ask(window, &look, &cameras(), &texts) {
        Some(Choice::Hide) => hide(),
        Some(choice) => _ = with(|panel| panel.choose(choice)),
        None => {}
    }
}

/// The user does not want to see the camera any more.
fn hide() {
    tell(FromRecorder::CameraChanged { look: None });
    drop(PANEL.take());
}
