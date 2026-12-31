//! The program: it waits for the hot key, freezes the monitors, lets the user select, and copies.
//!
//! Everything happens on one thread, in reaction to messages. Only preparing the next capture and encoding the image are
//! done elsewhere, because both take tens of milliseconds.

use std::fmt;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, ReleaseCapture, SetCapture, VIRTUAL_KEY,
    VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_MENU, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetForegroundWindow, GetMessageW,
    HTCLIENT, IDC_ARROW, IDC_CROSS, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, KillTimer,
    LoadCursorW, MSG, PostMessageW, RegisterClassW, RegisterWindowMessageW, SetCursor, SetForegroundWindow, SetTimer,
    TranslateMessage, WM_APP, WM_CLOSE, WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_ENDSESSION, WM_HOTKEY, WM_KEYDOWN,
    WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_SETCURSOR,
    WM_SETTINGCHANGE, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{Error, PCWSTR, Result, w};

use crate::canvas::Easel;
use crate::freeze::{Gpu, Session, is_discreet, photograph};
use crate::geometry::{Area, Point};
use crate::monitors::{self, Monitor};
use crate::output::{Finished, Parcel};
use crate::overlay::{Button, Curtain};
use crate::report::{Report, now};
use crate::resident::{Choice, Tray, accent, is_calm, is_second};
use crate::selection::{Handle, Keys, Place, Selection};

pub const CLASS: PCWSTR = w!("io.github.zoefix.screenshot");
const HOT_KEY: i32 = 1;

/// A monitor has a new picture; its number is in the first parameter.
const PICTURE: u32 = WM_APP + 1;
/// Something has arrived from another thread.
const ARRIVED: u32 = WM_APP + 2;
const TRAY: u32 = WM_APP + 3;
/// The monitors or the settings of the system have changed.
const CHANGED: u32 = WM_APP + 4;
/// The first pictures are on the screen, so now there is time for the glass.
const FROST: u32 = WM_APP + 5;

/// Changes come in bunches, so wait until it has been quiet for a while.
const SETTLE_TIMER: usize = 1;
const SETTLE: u32 = 400;
/// A while after a visit, when the desktop window manager has let go of its pictures.
const REST_TIMER: usize = 2;
const REST: u32 = 1200;
/// Longer than any picture takes, unless the capture service of the system hangs.
const LATE_TIMER: usize = 3;
const LATE: u32 = 350;
/// Another program has the clipboard. Some of the system's own look at everything that is copied, which takes a while.
const AGAIN_TIMER: usize = 4;
const AGAIN: u32 = 30;
const MOST_TRIES: u32 = 100;
/// How often to look during a selection whether another program has taken the keyboard. The system tells as well, but too
/// early to do anything about it.
const KEYBOARD_TIMER: usize = 5;
const LOOK: u32 = 30;
/// A program that takes it more often than this during one selection may keep it.
const MOST_LOSSES: u32 = 5;
/// The click of the tray icon in the lower half of the second parameter.
const TRAY_CLICK: u32 = 0x0202;

enum Arrival {
    /// `setup` tells for which slots it was made, and `index` for which one of them.
    Session {
        setup: u32,
        index: usize,
        session: Result<Session>,
    },
    Parcel(Result<Parcel>),
}

struct Slot {
    curtain: Curtain,
    session: Option<Session>,
    /// The capture service will not give one.
    is_refused: bool,
    selection: Selection,
}

/// What is going on between the hot key and the end of the selection.
struct Visit {
    pressed: i64,
    /// The monitor that is worked on.
    active: usize,
    /// The windows on the desktop, the one in front first.
    windows: Vec<Area>,
    /// The window that gets the keyboard back.
    before: HWND,
    is_dragging: bool,
    /// Whether one of the curtains had the keyboard when somebody looked last.
    has_keyboard: bool,
    /// How often another program has taken it.
    losses: u32,
}

pub struct App {
    window: HWND,
    tray: Tray,
    easel: Easel,
    /// Otherwise the pictures come from GDI.
    uses_sessions: bool,
    slots: Vec<Slot>,
    /// How often the slots have been made.
    setup: u32,
    /// They have to be made anew, as soon as nobody is selecting.
    is_outdated: bool,
    visit: Option<Visit>,
    /// An image on its way to the clipboard, and how often that was tried.
    parcel: Option<(Parcel, u32)>,
    mail: (Sender<Arrival>, Receiver<Arrival>),
    report: Report,
    taskbar_restarted: u32,
}

impl fmt::Debug for App {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("App").field("monitors", &self.slots.len()).finish_non_exhaustive()
    }
}

struct Sendable<T>(T);
// SAFETY: Used only for handles of windows and monitors, which are numbers that any thread may use.
unsafe impl<T> Send for Sendable<T> {}

impl<T> Sendable<T> {
    fn get(self) -> T {
        self.0
    }
}

/// `is_plain` stands for doing without the capture service, as on Windows 10.
pub fn run(report: Report, is_plain: bool) -> Result<()> {
    if is_second() {
        report.note("second", "");
        return Ok(());
    }
    let mut app = App::new(report, !is_plain && is_discreet())?;
    app.report.say("ready", &[now()]);
    let mut message = MSG::default();
    // SAFETY: Takes the messages of this thread only.
    unsafe {
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            match app.handle(&message) {
                Ok(true) => {}
                Ok(false) => break,
                // Nothing that goes wrong once ends a program that people rely on.
                Err(error) => app.give_up(&error),
            }
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

impl App {
    fn new(report: Report, uses_sessions: bool) -> Result<Self> {
        // SAFETY: The class and the window belong to this thread.
        let (window, taskbar_restarted) = unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
            // Hidden, but no message-only window, which would not hear when the monitors change.
            let window = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Screenshot"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )?;
            let modifiers = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
            if let Err(error) = RegisterHotKey(Some(window), HOT_KEY, modifiers, u32::from(b'1')) {
                // Another program has it. The menu still works.
                report.note("trouble", &error.to_string());
            }
            (window, RegisterWindowMessageW(w!("TaskbarCreated")))
        };
        let tray = Tray::new(window, TRAY)?;
        let easel = Easel::new(Gpu::new()?)?;
        let mail = mpsc::channel();
        let mut app = Self {
            window,
            tray,
            easel,
            uses_sessions,
            slots: Vec::new(),
            setup: 0,
            is_outdated: true,
            visit: None,
            parcel: None,
            mail,
            report,
            taskbar_restarted,
        };
        app.set_up()?;
        Ok(app)
    }

    /// Something went wrong: nothing stays on the screen, and the next capture may work again.
    fn give_up(&mut self, error: &Error) {
        self.report.note("trouble", &error.to_string());
        if let Err(error) = self.end() {
            self.report.note("trouble", &error.to_string());
        }
    }

    /// One curtain for each monitor, with a session that waits.
    fn set_up(&mut self) -> Result<()> {
        self.slots.clear();
        self.setup += 1;
        let (accent, is_calm) = (accent(), is_calm());
        for monitor in monitors::all() {
            let selection = Selection::new(monitor.bounds(), (3.0 * monitor.scale) as i32);
            let curtain = Curtain::new(&self.easel, monitor, CLASS, accent, is_calm)?;
            self.slots.push(Slot { curtain, session: None, is_refused: !self.uses_sessions, selection });
        }
        self.is_outdated = false;
        self.prepare();
        Ok(())
    }

    /// Something in the system has changed. That happens all the time, often without anybody having done anything, so it
    /// takes no selection away unless the frozen pictures no longer lie where the monitors are.
    fn settle(&mut self) -> Result<()> {
        self.is_outdated = true;
        self.tray.refresh()?;
        if self.visit.is_none() {
            self.set_up()
        } else if self.is_in_place() {
            self.report.say("postponed", &[now()]);
            Ok(())
        } else {
            self.end()
        }
    }

    /// Whether the monitors are still where the curtains are.
    fn is_in_place(&self) -> bool {
        let monitors = monitors::all();
        let is_same = |(slot, monitor): (&Slot, &Monitor)| {
            let known = &slot.curtain.monitor;
            known.place == monitor.place && known.scale == monitor.scale
        };
        monitors.len() == self.slots.len() && self.slots.iter().zip(&monitors).all(is_same)
    }

    /// Asks for the sessions of the next capture.
    fn prepare(&mut self) {
        let setup = self.setup;
        for (index, slot) in self.slots.iter_mut().enumerate().filter(|_| self.uses_sessions) {
            slot.is_refused = false;
            let gpu = self.easel.gpu.clone();
            let place = Sendable((self.window, slot.curtain.monitor.handle));
            let sender = self.mail.0.clone();
            thread::spawn(move || {
                let (window, monitor) = place.get();
                let session =
                    windows::core::init_mta().and_then(|()| Session::new(&gpu, monitor, window, PICTURE, index));
                post(&sender, window, Arrival::Session { setup, index, session });
            });
        }
        self.say_when_prepared();
    }

    fn say_when_prepared(&self) {
        if self.slots.iter().all(|slot| slot.session.is_some() || slot.is_refused) {
            self.report.say("prepared", &[now()]);
        }
    }

    /// Returns false when the program ends.
    fn handle(&mut self, message: &MSG) -> Result<bool> {
        let (first, second) = (message.wParam.0, message.lParam.0);
        if message.hwnd != self.window {
            if let Some(index) = self.slots.iter().position(|slot| slot.curtain.window == message.hwnd) {
                self.input(index, message)?;
            }
            return Ok(true);
        }
        match message.message {
            WM_HOTKEY => self.begin(now())?,
            PICTURE => self.reveal(first)?,
            FROST => {
                for slot in &mut self.slots {
                    slot.curtain.frost(&self.easel)?;
                }
            }
            ARRIVED => self.receive()?,
            TRAY if matches!(second as u32 & 0xFFFF, TRAY_CLICK | WM_CONTEXTMENU) && self.visit.is_none() => {
                match self.tray.ask() {
                    Some(Choice::Capture) => self.begin(now())?,
                    Some(Choice::Quit) => return Ok(false),
                    None => {}
                }
            }
            // SAFETY: Timers of this window.
            CHANGED => unsafe {
                SetTimer(Some(self.window), SETTLE_TIMER, SETTLE, None);
            },
            WM_TIMER if first == SETTLE_TIMER => {
                // SAFETY: As above.
                let _ = unsafe { KillTimer(Some(self.window), SETTLE_TIMER) };
                self.settle()?;
            }
            WM_TIMER if first == LATE_TIMER => {
                // SAFETY: As above.
                let _ = unsafe { KillTimer(Some(self.window), LATE_TIMER) };
                (0..self.slots.len()).try_for_each(|index| self.make_do(index))?;
            }
            WM_TIMER if first == AGAIN_TIMER => {
                // SAFETY: As above.
                let _ = unsafe { KillTimer(Some(self.window), AGAIN_TIMER) };
                self.deliver()?;
            }
            WM_TIMER if first == KEYBOARD_TIMER => self.watch_keyboard()?,
            WM_TIMER if first == REST_TIMER => {
                // SAFETY: As above.
                let _ = unsafe { KillTimer(Some(self.window), REST_TIMER) };
                if self.visit.is_none() {
                    self.easel.rest()?;
                }
            }
            WM_CLOSE => return Ok(false),
            other if other == self.taskbar_restarted => self.tray.add(),
            _ => {}
        }
        Ok(true)
    }

    // MARK: From the hot key to the picture

    fn begin(&mut self, pressed: i64) -> Result<()> {
        if self.visit.is_some() {
            return self.end();
        }
        if self.is_outdated {
            // It did not work the last time.
            self.set_up()?;
        }
        if self.slots.is_empty() {
            // There is no monitor, as with a laptop that is shut.
            return Ok(());
        }
        let pointer = monitors::pointer();
        let active = self.slots.iter().position(|slot| slot.curtain.monitor.place.contains(pointer)).unwrap_or(0);
        // The monitor with the pointer comes first.
        let mut order: Vec<usize> = (0..self.slots.len()).collect();
        order.sort_by_key(|&index| index != active);
        for &index in &order {
            let slot = &mut self.slots[index];
            if slot.session.is_none() && !slot.is_refused {
                let (gpu, monitor) = (&self.easel.gpu, slot.curtain.monitor.handle);
                slot.session = Session::new(gpu, monitor, self.window, PICTURE, index).ok();
            }
            slot.session = slot.session.take().filter(|session| session.start().is_ok());
        }
        // SAFETY: Timers of this window.
        unsafe {
            SetTimer(Some(self.window), LATE_TIMER, LATE, None);
            SetTimer(Some(self.window), KEYBOARD_TIMER, LOOK, None);
        }
        // SAFETY: Only asks.
        let before = unsafe { GetForegroundWindow() };
        let windows = monitors::windows();
        let (is_dragging, has_keyboard, losses) = (false, false, 0);
        self.visit = Some(Visit { pressed, active, windows, before, is_dragging, has_keyboard, losses });
        // Nothing else will bring pictures of the monitors without a session.
        order.retain(|&index| self.slots[index].session.is_none());
        order.into_iter().try_for_each(|index| self.make_do(index))
    }

    /// The system has a picture of a monitor.
    fn reveal(&mut self, index: usize) -> Result<()> {
        let picture = self.slots.get(index).and_then(|slot| slot.session.as_ref()).and_then(Session::picture);
        picture.map_or(Ok(()), |picture| self.show(index, picture))
    }

    /// Takes the picture of a monitor without the capture service, unless it is there already.
    fn make_do(&mut self, index: usize) -> Result<()> {
        let curtain = &self.slots[index].curtain;
        if self.visit.is_none() || curtain.is_shown() {
            return Ok(());
        }
        let picture = photograph(&self.easel.gpu, curtain.monitor.place)?;
        self.report.say("plain", &[index as i64]);
        self.show(index, picture)
    }

    fn show(&mut self, index: usize, picture: ID3D11Texture2D) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let slot = &mut self.slots[index];
        if slot.curtain.is_shown() {
            return Ok(());
        }
        slot.session = None;
        let frozen = now();
        slot.curtain.reveal(&self.easel, picture)?;
        if index == visit.active && !visit.has_keyboard {
            visit.has_keyboard = slot.curtain.take_keyboard();
        }
        self.report.say("shown", &[index as i64, visit.pressed, frozen, now()]);
        self.aim(monitors::pointer())?;
        if self.slots.iter().all(|slot| slot.curtain.is_shown()) {
            // SAFETY: Posting to the window of this thread.
            unsafe { PostMessageW(Some(self.window), FROST, WPARAM(0), LPARAM(0))? };
        }
        Ok(())
    }

    /// The keys that are pressed during a selection are meant for it. They must not end up in a program that nobody can see.
    fn watch_keyboard(&mut self) -> Result<()> {
        // SAFETY: Only asks.
        let front = unsafe { GetForegroundWindow() };
        let is_here = self.slots.iter().any(|slot| slot.curtain.window == front);
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let was_here = std::mem::replace(&mut visit.has_keyboard, is_here);
        if is_here {
            return Ok(());
        }
        if was_here {
            visit.losses += 1;
            self.report.note("lost", &monitors::class(front));
        }
        if visit.losses > MOST_LOSSES {
            return self.end();
        }
        let curtain = &self.slots[visit.active].curtain;
        if curtain.is_shown() && curtain.take_keyboard() {
            visit.has_keyboard = true;
            self.report.say("regained", &[now()]);
        }
        Ok(())
    }

    /// Everything as it was before the hot key. The next capture is prepared right away.
    fn end(&mut self) -> Result<()> {
        let Some(visit) = self.visit.take() else { return Ok(()) };
        // SAFETY: The window may be gone by now, and then nothing happens.
        unsafe {
            let _ = KillTimer(Some(self.window), KEYBOARD_TIMER);
            let _ = ReleaseCapture();
            let _ = SetForegroundWindow(visit.before);
            SetTimer(Some(self.window), REST_TIMER, REST, None);
        }
        for slot in &mut self.slots {
            slot.curtain.hide()?;
            slot.session = None;
            slot.selection = Selection::new(slot.curtain.monitor.bounds(), (3.0 * slot.curtain.monitor.scale) as i32);
        }
        self.report.say("hidden", &[now()]);
        if self.is_outdated {
            return self.set_up();
        }
        self.prepare();
        Ok(())
    }

    fn receive(&mut self) -> Result<()> {
        while let Ok(arrival) = self.mail.1.try_recv() {
            match arrival {
                // The slots that it was for are gone.
                Arrival::Session { setup, .. } if setup != self.setup => {}
                Arrival::Session { index, session, .. } => {
                    let is_free = self.visit.is_none();
                    if let Some(slot) = self.slots.get_mut(index).filter(|slot| is_free && slot.session.is_none()) {
                        slot.is_refused = session.is_err();
                        slot.session = session.ok();
                    }
                    self.say_when_prepared();
                }
                Arrival::Parcel(parcel) => {
                    // A newer image takes the place of one that is still waiting.
                    self.parcel = Some((parcel?, 0));
                    self.deliver()?;
                }
            }
        }
        Ok(())
    }

    /// Puts the image on the clipboard, or tries again in a moment.
    fn deliver(&mut self) -> Result<()> {
        let Some((parcel, tries)) = self.parcel.take() else { return Ok(()) };
        match parcel.deliver(self.window) {
            Ok(result) => {
                result?;
                self.report.say("copied", &[now(), i64::from(tries)]);
            }
            Err(_) if tries == MOST_TRIES => return Err(Error::new(E_FAIL, "nobody gives the clipboard free")),
            Err(parcel) => {
                self.parcel = Some((parcel, tries + 1));
                // SAFETY: A timer of this window.
                unsafe { SetTimer(Some(self.window), AGAIN_TIMER, AGAIN, None) };
            }
        }
        Ok(())
    }

    // MARK: Selecting

    fn input(&mut self, index: usize, message: &MSG) -> Result<()> {
        if self.visit.is_none() {
            return Ok(());
        }
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        match message.message {
            WM_MOUSEMOVE => self.point(index, at),
            WM_LBUTTONDOWN => self.press(index, at),
            WM_LBUTTONUP => self.release(index, at),
            WM_LBUTTONDBLCLK if self.slots[index].selection.is_chosen() => self.copy(),
            WM_LBUTTONDBLCLK => self.press(index, at),
            WM_RBUTTONUP => self.end(),
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(VIRTUAL_KEY(message.wParam.0 as u16)),
            // The keys that change how an area is drawn work at once, without waiting for the pointer.
            WM_KEYUP | WM_SYSKEYUP => self.repeat_drag(),
            _ => Ok(()),
        }
    }

    /// Nothing is pressed: shows what a click would take.
    fn aim(&mut self, pointer: Point) -> Result<()> {
        let Some(visit) = &self.visit else { return Ok(()) };
        for (index, slot) in self.slots.iter_mut().enumerate() {
            let place = slot.curtain.monitor.place;
            let is_here = place.contains(pointer) && index == visit.active;
            let below = visit.windows.iter().find(|window| window.contains(pointer)).filter(|_| is_here);
            slot.selection.aim(below.map(|window| window.moved(-place.left, -place.top)));
            let at = is_here.then(|| pointer.moved(-place.left, -place.top));
            slot.curtain.update(&self.easel, &slot.selection, at)?;
        }
        Ok(())
    }

    fn point(&mut self, index: usize, at: Point) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if visit.is_dragging {
            let slot = &mut self.slots[visit.active];
            slot.selection.drag(at, held_keys());
            return slot.curtain.update(&self.easel, &slot.selection, Some(at.within(slot.curtain.monitor.bounds())));
        }
        if !self.slots.iter().any(|slot| slot.selection.is_chosen()) {
            visit.active = index;
        }
        let slot = &mut self.slots[index];
        let place = if slot.curtain.is_on_bar(at) { None } else { Some(slot.curtain.place(&slot.selection, at)) };
        set_cursor(place);
        slot.curtain.hover(&self.easel, slot.curtain.button_at(at))?;
        if slot.selection.is_chosen() {
            return Ok(());
        }
        let place = slot.curtain.monitor.place;
        self.aim(at.moved(place.left, place.top))
    }

    fn press(&mut self, index: usize, at: Point) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if self.slots[index].curtain.is_on_bar(at) {
            return Ok(());
        }
        // There is one selection, wherever it is.
        for (other, slot) in self.slots.iter_mut().enumerate() {
            if other != index && slot.selection.is_chosen() {
                let monitor = &slot.curtain.monitor;
                slot.selection = Selection::new(monitor.bounds(), (3.0 * monitor.scale) as i32);
                slot.curtain.update(&self.easel, &slot.selection, None)?;
            }
        }
        visit.active = index;
        visit.is_dragging = true;
        let slot = &mut self.slots[index];
        let place = slot.curtain.place(&slot.selection, at);
        slot.selection.press(at, place);
        // SAFETY: The window belongs to this thread.
        unsafe { SetCapture(slot.curtain.window) };
        slot.curtain.update(&self.easel, &slot.selection, Some(at))
    }

    fn release(&mut self, index: usize, at: Point) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let slot = &mut self.slots[index];
        if !visit.is_dragging {
            return match slot.curtain.button_at(at) {
                Some(Button::Copy) => self.copy(),
                Some(Button::Cancel) => self.end(),
                None => Ok(()),
            };
        }
        visit.is_dragging = false;
        // SAFETY: Only gives up what `press` has taken.
        let _ = unsafe { ReleaseCapture() };
        // Who is quick has moved on since the last message about the pointer.
        slot.selection.drag(at, held_keys());
        slot.selection.release();
        set_cursor(Some(slot.curtain.place(&slot.selection, at)));
        slot.curtain.update(&self.easel, &slot.selection, Some(at))
    }

    fn repeat_drag(&mut self) -> Result<()> {
        let Some(visit) = self.visit.as_ref().filter(|visit| visit.is_dragging) else { return Ok(()) };
        let place = self.slots[visit.active].curtain.monitor.place;
        self.point(visit.active, monitors::pointer().moved(-place.left, -place.top))
    }

    fn key(&mut self, key: VIRTUAL_KEY) -> Result<()> {
        let Some(visit) = &self.visit else { return Ok(()) };
        let index = visit.active;
        let slot = &mut self.slots[index];
        let step = if is_down(VK_SHIFT) { 10 } else { 1 };
        let arrow = match key {
            VK_LEFT => Some((-step, 0)),
            VK_RIGHT => Some((step, 0)),
            VK_UP => Some((0, -step)),
            VK_DOWN => Some((0, step)),
            _ => None,
        };
        match key {
            VK_ESCAPE => self.end(),
            VK_RETURN if slot.selection.is_chosen() => self.copy(),
            VK_RETURN if !visit.is_dragging => {
                slot.selection.select(slot.curtain.monitor.bounds());
                slot.curtain.update(&self.easel, &slot.selection, None)
            }
            VK_SHIFT | VK_MENU | VK_SPACE => self.repeat_drag(),
            _ => {
                let Some((dx, dy)) = arrow.filter(|_| slot.selection.is_chosen()) else { return Ok(()) };
                if is_down(VK_CONTROL) {
                    slot.selection.stretch(dx, dy);
                } else {
                    slot.selection.nudge(dx, dy);
                }
                slot.curtain.update(&self.easel, &slot.selection, None)
            }
        }
    }

    // MARK: The result

    fn copy(&mut self) -> Result<()> {
        let chosen = self.slots.iter().find(|slot| slot.selection.is_chosen());
        let Some((slot, area)) = chosen.and_then(|slot| slot.selection.area().map(|area| (slot, area))) else {
            return Ok(());
        };
        let pixels = slot.curtain.pixels(&self.easel, area);
        let scale = slot.curtain.monitor.scale;
        self.report.say("confirmed", &[now()]);
        if let Some(pixels) = pixels {
            let (sender, window) = (self.mail.0.clone(), Sendable(self.window));
            thread::spawn(move || {
                let window = window.get();
                let parcel = Finished::new(&pixels, area.size(), scale)
                    .map_err(|error| Error::new(E_FAIL, format!("{error:?}")))
                    .and_then(|image| Parcel::new(&image));
                post(&sender, window, Arrival::Parcel(parcel));
            });
        }
        // Comes last, so that nothing that goes wrong here can take the image away.
        self.end()
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.slots.clear();
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

fn post(sender: &Sender<Arrival>, window: HWND, arrival: Arrival) {
    if sender.send(arrival).is_ok() {
        // SAFETY: Posting to a window that is gone fails and does nothing else.
        unsafe {
            let _ = PostMessageW(Some(window), ARRIVED, WPARAM(0), LPARAM(0));
        }
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

fn held_keys() -> Keys {
    Keys { is_square: is_down(VK_SHIFT), is_centered: is_down(VK_MENU), is_moving: is_down(VK_SPACE) }
}

/// None stands for a button.
fn set_cursor(place: Option<Place>) {
    let name = match place {
        None => IDC_ARROW,
        Some(Place::Outside) => IDC_CROSS,
        Some(Place::Inside) => IDC_SIZEALL,
        Some(Place::Handle(Handle { across: 0, .. })) => IDC_SIZENS,
        Some(Place::Handle(Handle { down: 0, .. })) => IDC_SIZEWE,
        Some(Place::Handle(Handle { across, down })) if across == down => IDC_SIZENWSE,
        Some(Place::Handle(_)) => IDC_SIZENESW,
    };
    // SAFETY: These cursors belong to the system.
    unsafe {
        SetCursor(LoadCursorW(None, name).ok());
    }
}

/// Only for messages that the system sends directly. All others are handled where they are taken from the queue.
unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    // SAFETY: Posts to the window that has got the message, or passes on what the system has given.
    unsafe {
        match message {
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                let _ = PostMessageW(Some(window), CHANGED, WPARAM(0), LPARAM(0));
            }
            WM_ENDSESSION if first.0 != 0 => {
                let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            // The cursor is set whenever the pointer moves.
            WM_SETCURSOR if second.0 as u32 & 0xFFFF == HTCLIENT => return LRESULT(1),
            // Alt must not open a menu that is not there.
            WM_SYSKEYDOWN | WM_SYSKEYUP => return LRESULT(0),
            WM_CLOSE => return LRESULT(0),
            _ => {}
        }
        DefWindowProcW(window, message, first, second)
    }
}
