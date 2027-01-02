//! The program: it waits for a hot key, freezes the monitors, lets the user select, and hands on what was selected.
//!
//! Everything with a window happens on one thread, in reaction to messages. What takes longer than a frame is done
//! elsewhere and comes back through the mailbox.

mod arrivals;
mod delivery;
mod directing;
mod drawing;
mod filming;
mod guests;
mod icon;
mod keeping;
mod models;
mod movies;
mod outside;
mod pinning;
mod reading;
mod recorded;
mod replaying;
mod rounds;
mod scrolling;
mod selecting;
mod telling;
mod translating;
mod visit;
mod walking;

use std::fmt;
use std::sync::LazyLock;
use std::sync::mpsc::Receiver;

use screenshot_access::is_wanted;
use screenshot_settings::{Settings, StudioWindow, ToStudio, UpdateState, key};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::UI::WindowsAndMessaging::{
    CS_DBLCLKS, ChangeWindowMessageFilterEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetMessageW, HTCLIENT, KillTimer, MSG, MSGF_MENU, MSGFLT_ALLOW, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SetTimer, TranslateMessage, WM_APP, WM_CLOSE, WM_DISPLAYCHANGE, WM_ENDSESSION,
    WM_ENTERIDLE, WM_HOTKEY, WM_KILLFOCUS, WM_MOUSEMOVE, WM_SETCURSOR, WM_SETFOCUS, WM_SETTINGCHANGE, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_THEMECHANGED, WM_TIMER, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
    WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};
use windows::core::{Error, PCWSTR, Result, w};

use self::arrivals::Arrival;
pub use self::arrivals::Mailbox;
use self::filming::Filming;
pub use self::guests::parameter_for;
use self::guests::wait_of_guest;
use self::models::Trial;
use self::outside::Wanted;
use self::replaying::Replay;
use self::visit::{Countdown, Slot, Visit};
use crate::access::Voice;
use crate::address::Door;
use crate::canvas::Easel;
use crate::commands::Command;
use crate::contrast::Contrast;
use crate::freeze::{Gpu, is_discreet};
use crate::history::Keeper;
use crate::home::Home;
use crate::keyboard::is_own;
use crate::notice::Notice;
use crate::output::Parcel;
use crate::overlay;
use crate::pin::Board;
use crate::reading::Desk;
use crate::recording::{Event, hide_menu};
use crate::report::{Report, now};
use crate::resident::{HotKeys, Tray, autostart, give_back_print_screen, hot_keys, instance, is_calm, use_dark_menus};
use crate::scrolling::Roll;
use crate::studio::Studio;
use crate::texts;
use crate::thumbnail::{self, Stack};
use crate::translation;

pub const CLASS: PCWSTR = w!("io.github.zoefix.screenshot");

/// A monitor has a new picture; its number is in the first parameter.
const PICTURE: u32 = WM_APP + 1;
/// Something has arrived from another thread.
const ARRIVED: u32 = WM_APP + 2;
/// What the taskbar says about the icon. It calls the procedure, as the system does with most of what it tells, and that
/// puts it into the queue as the other one.
const TRAY: u32 = WM_APP + 3;
const TOUCHED: u32 = WM_APP + 8;
/// The taskbar has started anew and has forgotten all icons.
const TASKBAR: u32 = WM_APP + 9;
/// The monitors or the settings of the system have changed.
const CHANGED: u32 = WM_APP + 4;
/// The first pictures are on the screen, so now there is time for the glass.
const FROST: u32 = WM_APP + 5;

/// An input method has said something about the text that is being typed.
const COMPOSED: u32 = WM_APP + 6;
/// The screen was locked if the first parameter says so, and otherwise somebody is there again.
const LOCKED: u32 = WM_APP + 7;
/// The window has got the keyboard if the first parameter says so, and otherwise it has lost it.
pub const KEYBOARD: u32 = WM_APP + 10;

/// Changes come in bunches, so wait until it has been quiet for a while.
const SETTLE_TIMER: usize = 1;
const SETTLE: u32 = 400;
/// A while after a visit, when the desktop window manager has let go of its pictures. Nobody knows when it does, and with
/// several monitors it can take seconds, so this happens more than once.
const REST_TIMER: usize = 2;
const REST: u32 = 1200;
const RESTS: u32 = 3;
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
/// Notices go away by themselves.
const NOTICE_TIMER: usize = 6;
const COUNT_TIMER: usize = 7;
/// Whether it is time to look for a new version.
const UPDATE_TIMER: usize = 8;
/// Windows lets go of Print Screen within 200 milliseconds after its setting has changed.
const PRINT_SCREEN_TIMER: usize = 9;
const LETTING_GO: u32 = 1000;
/// Keeping the last seconds of the screen is tried again after a failure.
const REPLAY_TIMER: usize = 10;
const HOUR: u32 = 60 * 60 * 1000;
/// The taskbar has not taken the icon.
const ICON_TIMER: usize = 11;
const UNTIL_TASKBAR: u32 = 3000;
/// The keys and the pointer have rested for a while, so there is time to hear what has become of everything.
const WORDS_TIMER: usize = 12;
const WORDS: u32 = 450;

/// How the system says that there is a new taskbar.
static TASKBAR_CREATED: LazyLock<u32> = LazyLock::new(|| {
    // SAFETY: Only registers a name.
    unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) }
});

/// How to start.
#[derive(Debug)]
pub struct Start {
    pub report: Report,
    pub home: Home,
    /// Does without the capture service, as on Windows 10.
    pub is_plain: bool,
    /// Belongs to a check: nothing of the user's changes.
    pub is_check: bool,
    /// How well everything has to be told apart, whatever the system says.
    pub pretended: Option<Contrast>,
    /// Only says that something was copied.
    pub leaves_clipboard: bool,
    pub first: Option<Command>,
    /// It comes from an address, which any web page can open, and is wanted after so many seconds.
    pub guest: Option<u32>,
    /// Somebody has opened it, and not Windows or the setup.
    pub is_by_hand: bool,
    pub setup: Option<Setup>,
}

/// What the installer did just before it opened the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    Updated,
    Failed,
}

impl Setup {
    pub fn from_arguments(arguments: &[&str]) -> Option<Self> {
        arguments.iter().find_map(|argument| match *argument {
            "--updated" => Some(Self::Updated),
            "--update-failed" => Some(Self::Failed),
            _ => None,
        })
    }
}

pub struct App {
    window: HWND,
    /// Says what no other window is there for.
    voice: Voice,
    door: Door,
    tray: Tray,
    easel: Easel,
    home: Home,
    settings: Settings,
    keys: HotKeys,
    /// The settings whose hot keys another program has.
    taken: Vec<&'static str>,
    /// Otherwise the pictures come from GDI.
    uses_sessions: bool,
    is_check: bool,
    leaves_clipboard: bool,
    is_calm: bool,
    pretended: Option<Contrast>,
    slots: Vec<Slot>,
    /// How often the slots have been made.
    setup: u32,
    /// They have to be made anew, as soon as nobody is selecting.
    is_outdated: bool,
    visit: Option<Visit>,
    /// How many there have been.
    visits: u32,
    /// How often the pictures of the last one still have to be given back.
    rests: u32,
    countdown: Option<Countdown>,
    notice: Option<Notice>,
    thumbnails: Stack,
    /// The captures that are kept.
    keeper: Keeper,
    /// The images that stay in front of everything.
    pins: Board,
    /// Has pictures read, and shows what was written in them.
    desk: Desk,
    /// Shows the same in another language, where the picture was.
    translation: translation::Desk,
    /// Somebody in the settings waits to hear whether a service can be reached.
    trial: Option<Trial>,
    /// A long image that is being made.
    roll: Option<Roll>,
    /// A recording, from the choice of what is in it until its movie is finished.
    filming: Option<Filming>,
    replay: Replay,
    /// An image on its way to the clipboard, and how often that was tried.
    parcel: Option<(Parcel, u32)>,
    studio: Option<Studio>,
    /// How many of them there have been.
    studios: u32,
    /// What it was asked to show last.
    asked: Option<Wanted>,
    update: UpdateState,
    is_updating: bool,
    mail: (Mailbox, Receiver<Arrival>),
    report: Report,
    command: u32,
}

impl fmt::Debug for App {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("App").field("monitors", &self.slots.len()).finish_non_exhaustive()
    }
}

/// Goes to another thread and comes back.
#[derive(Debug)]
pub struct Sendable<T>(T);
// SAFETY: Used only for handles of windows and monitors, which are numbers that any thread may use, for textures of a device
// that locks itself, and for files of the Windows Runtime, which are agile.
unsafe impl<T> Send for Sendable<T> {}

impl<T> Sendable<T> {
    pub fn get(self) -> T {
        self.0
    }
}

pub fn run(start: Start) -> Result<()> {
    let (first, guest, is_by_hand) = (start.first, start.guest, start.is_by_hand);
    let mut app = App::new(start)?;
    app.report.say("ready", &[now()]);
    // Whoever opens the app wants to see more of it than an icon that Windows may even hide. The first time that is the
    // guide, which is open by now.
    let first = first.or((is_by_hand && app.studio.is_none()).then_some(Command::Settings));
    if let Some(command) = first
        && let Err(error) = app.welcome_command(command, guest)
    {
        app.give_up(&error);
    }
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
    fn new(start: Start) -> Result<Self> {
        let Start { report, home, is_plain, is_check, pretended, leaves_clipboard, setup, .. } = start;
        if is_plain {
            crate::recorder::do_without_service();
        }
        let settings = home.load();
        texts::use_language(settings.get(&key::LANGUAGE));
        use_dark_menus();
        // SAFETY: The class and the window belong to this thread.
        let window = unsafe {
            // For dragging files into other programs.
            OleInitialize(None)?;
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
            // Somebody may have started it as an administrator, and then it would not hear the taskbar, which is none.
            for message in [TRAY, *TASKBAR_CREATED] {
                let _ = ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, None);
            }
            SetTimer(Some(window), UPDATE_TIMER, HOUR, None);
            window
        };
        let mail = Mailbox::new(window);
        let mut app = Self {
            window,
            voice: Voice::new(window, "Screenshot"),
            door: Door::default(),
            tray: Tray::new(window, TRAY)?,
            easel: Easel::new(Gpu::new()?)?,
            settings,
            keys: HotKeys::new(window),
            taken: Vec::new(),
            uses_sessions: !is_plain && is_discreet(),
            is_check,
            leaves_clipboard,
            is_calm: is_calm(),
            pretended,
            slots: Vec::new(),
            setup: 0,
            is_outdated: true,
            visit: None,
            visits: 0,
            rests: 0,
            countdown: None,
            notice: None,
            thumbnails: Stack::default(),
            keeper: Keeper::new(home.history.clone()),
            pins: Board::default(),
            desk: Desk::new(mail.0.clone()),
            translation: translation::Desk::new(mail.0.clone()),
            trial: None,
            roll: None,
            filming: None,
            replay: Replay::default(),
            home,
            parcel: None,
            studio: None,
            studios: 0,
            asked: None,
            update: UpdateState::Unknown,
            is_updating: false,
            mail,
            report,
            command: instance::message(),
        };
        app.show_icon();
        app.follow_settings();
        app.register_keys();
        app.set_up()?;
        app.greet(setup);
        app.rescue_left_behind();
        app.begin_replay()?;
        Ok(app)
    }

    /// Something went wrong: nothing stays on the screen, and the next capture may work again.
    fn give_up(&mut self, error: &Error) {
        self.report.note("trouble", &error.to_string());
        if let Err(error) = self.end() {
            self.report.note("trouble", &error.to_string());
        }
    }

    /// Takes over what can be used at any time.
    fn follow_settings(&mut self) {
        texts::use_language(self.settings.get(&key::LANGUAGE));
        self.thumbnails.is_right = self.settings.get(&key::THUMBNAIL_SIDE) == screenshot_settings::ThumbnailSide::Right;
        self.thumbnails.seconds = self.settings.get(&key::THUMBNAIL_SECONDS);
    }

    fn register_keys(&mut self) {
        let before = self.settings.clone();
        self.taken = self.keys.register(&mut self.settings);
        if self.settings != before {
            self.save_settings();
        }
        for name in &self.taken {
            self.report.note("taken", name);
        }
        if self.keys.is_too_early {
            // SAFETY: A timer of this window.
            unsafe { SetTimer(Some(self.window), PRINT_SCREEN_TIMER, LETTING_GO, None) };
        }
    }

    fn save_settings(&self) {
        if let Err(error) = self.home.save(&self.settings) {
            self.report.note("unsaved", &error.kind().to_string());
        }
    }

    /// The user has changed something in the settings.
    fn change(&mut self, name: &str) -> Result<()> {
        self.save_settings();
        self.follow_settings();
        if name.starts_with("shortcut.") {
            self.register_keys();
        }
        if name.starts_with("history.") {
            self.keeper.clean(&self.settings);
        }
        if name == key::LAUNCH_AT_LOGIN.name && !self.is_check {
            autostart::set(self.settings.get(&key::LAUNCH_AT_LOGIN));
        }
        if name == key::LANGUAGE.name || name == key::SHOW_CURSOR.name {
            // The words are drawn already, and the sessions wait with or without a cursor.
            self.is_outdated = true;
            if self.visit.is_none() {
                self.set_up()?;
            }
        }
        let is_about_windows = name == key::EXCLUDE_OWN_WINDOWS.name;
        if name.starts_with("record.") || is_about_windows {
            self.follow_film()?;
        }
        if name.starts_with("record.") || name.starts_with("replay") {
            self.follow_replay()?;
        }
        Ok(())
    }

    /// The user and everybody else do not come in through the same door.
    fn welcome_command(&mut self, command: Command, guest: Option<u32>) -> Result<()> {
        match guest {
            Some(seconds) => self.let_in(command, seconds),
            None => self.perform(command),
        }
    }

    pub fn perform(&mut self, command: Command) -> Result<()> {
        match command {
            Command::Capture
            | Command::Window
            | Command::Screen
            | Command::Repeat
            | Command::Text
            | Command::Translate => self.begin(command, now()),
            Command::Delayed(seconds) => self.count_down(seconds, Command::Capture),
            Command::OpenFolder => {
                let folder = self.settings.get(&key::SAVE_FOLDER);
                let folder = if folder.is_empty() { self.home.surroundings().save_folder } else { folder.into() };
                let _ = std::fs::create_dir_all(&folder);
                thumbnail::open(&folder);
                Ok(())
            }
            Command::History => self.show_studio(StudioWindow::History),
            Command::Recent(index) => self.edit_recent(index as usize),
            Command::ClipboardEdit | Command::ClipboardPin | Command::ClipboardText | Command::ClipboardTranslate => {
                self.use_clipboard(command)
            }
            Command::FloatingWindow => self.go_to_floating_windows(),
            Command::HidePins | Command::ShowPins => self.show_pins(command == Command::ShowPins),
            Command::ClosePins => self.close_pins(),
            Command::Record if self.filming.is_some() => {
                self.step_film(Event::HotKey { countdown: self.settings.get(&key::COUNTDOWN) })
            }
            Command::Record => self.begin(command, now()),
            Command::StopRecording
            | Command::PauseRecording
            | Command::RestartRecording
            | Command::DiscardRecording
            | Command::Draw
            | Command::RecordControls => self.command_film(command),
            Command::Replay => self.toggle_replay(),
            Command::SaveReplay => self.save_replay(),
            Command::Settings => self.show_studio(StudioWindow::Settings),
            Command::Update => self.show_studio(StudioWindow::Update),
            // SAFETY: Posting to the window of this thread.
            Command::Quit => unsafe { PostMessageW(Some(self.window), WM_CLOSE, WPARAM(0), LPARAM(0)) },
        }
    }

    /// Returns false when the program ends.
    fn handle(&mut self, message: &MSG) -> Result<bool> {
        let goes_on = self.take(message)?;
        let is_look = message.hwnd == self.window && message.message == WM_TIMER && message.wParam.0 == KEYBOARD_TIMER;
        if is_wanted() && !is_look {
            if message.message == WM_MOUSEMOVE { self.wait_for_rest() } else { self.describe() }
        }
        Ok(goes_on)
    }

    fn take(&mut self, message: &MSG) -> Result<bool> {
        if is_own(message) {
            return Ok(true);
        }
        let (first, second) = (message.wParam.0, message.lParam.0);
        if message.hwnd != self.window {
            if self.walks_on(message)? {
                return Ok(true);
            }
            if let Some(index) = self.slots.iter().position(|slot| slot.curtain.window == message.hwnd) {
                self.input(index, message)?;
            } else if self.thumbnails.owns(message.hwnd) {
                let monitors = self.monitors();
                if let Some((window, action)) = self.thumbnails.input(&self.easel, message, &monitors)? {
                    self.act_on_thumbnail(window, action)?;
                }
                self.thumbnails.take_gone().iter().for_each(|capture| self.keeper.forget(capture));
            } else if self.pins.owns(message.hwnd) {
                self.pin_input(message)?;
            } else if self.desk.owns(message.hwnd) {
                self.desk_input(message)?;
            } else if self.translation.owns(message.hwnd) {
                self.translation_input(message)?;
            } else if self.roll.as_ref().is_some_and(|roll| roll.owns(message.hwnd)) {
                self.roll_input(message)?;
            } else if self.filming.as_ref().is_some_and(|filming| filming.film.owns(message.hwnd)) {
                self.film_input(message)?;
            } else if self.notice.as_ref().is_some_and(|notice| notice.owns(message.hwnd)) {
                self.notice_input(message)?;
            }
            return Ok(true);
        }
        match message.message {
            WM_HOTKEY => {
                if let Some(command) = hot_keys::command(first, &self.settings) {
                    self.perform(command)?;
                } else {
                    // Escape, while the seconds go by.
                    self.stop_counting();
                }
            }
            PICTURE => self.reveal(first)?,
            FROST => {
                for slot in &mut self.slots {
                    slot.curtain.frost(&self.easel)?;
                }
            }
            ARRIVED => self.receive()?,
            TOUCHED => self.use_icon(first, second)?,
            TASKBAR => self.show_icon(),
            // SAFETY: Timers of this window.
            CHANGED => unsafe {
                SetTimer(Some(self.window), SETTLE_TIMER, SETTLE, None);
            },
            WM_TIMER => self.ring(first)?,
            LOCKED => self.take_lock(first != 0)?,
            WM_CLOSE => return Ok(false),
            other if other == self.command => {
                if let Some(command) = Command::from_number(first) {
                    self.welcome_command(command, wait_of_guest(second))?;
                }
            }
            _ => {}
        }
        Ok(true)
    }

    fn ring(&mut self, timer: usize) -> Result<()> {
        if !matches!(timer, KEYBOARD_TIMER | COUNT_TIMER | UPDATE_TIMER) {
            // The others ring only once.
            // SAFETY: Timers of this window.
            let _ = unsafe { KillTimer(Some(self.window), timer) };
        }
        match timer {
            SETTLE_TIMER => {
                self.settle()?;
                // It may have been about a screen that has another size now.
                self.follow_replay()
            }
            LATE_TIMER => {
                (0..self.slots.len()).for_each(|index| self.make_do(index));
                Ok(())
            }
            AGAIN_TIMER => self.put_on_clipboard(),
            KEYBOARD_TIMER => self.watch_keyboard(),
            REST_TIMER if self.visit.is_none() => {
                self.rests = self.rests.saturating_sub(1);
                if self.rests > 0 {
                    // SAFETY: A timer of this window.
                    unsafe { SetTimer(Some(self.window), REST_TIMER, REST, None) };
                } else {
                    self.easel.renew()?;
                }
                self.easel.rest()
            }
            // Nobody takes away what the keys are for.
            NOTICE_TIMER if self.notice.as_ref().is_some_and(Notice::has_keyboard) => {
                // SAFETY: A timer of this window.
                unsafe { SetTimer(Some(self.window), NOTICE_TIMER, REST, None) };
                Ok(())
            }
            NOTICE_TIMER => {
                self.notice = None;
                Ok(())
            }
            WORDS_TIMER => {
                self.tell_rest();
                Ok(())
            }
            COUNT_TIMER => self.count(),
            PRINT_SCREEN_TIMER => {
                self.keys.renew_print_screen();
                Ok(())
            }
            REPLAY_TIMER => self.renew_replay(),
            ICON_TIMER => {
                self.show_icon();
                Ok(())
            }
            UPDATE_TIMER => {
                self.look_for_updates(false);
                self.look_after_history()
            }
            _ => Ok(()),
        }
    }

    fn receive(&mut self) -> Result<()> {
        while let Ok(arrival) = self.mail.1.try_recv() {
            match arrival {
                // The slots that it was for are gone.
                Arrival::Session { setup, .. } if setup != self.setup => {}
                Arrival::Session { index, session, .. } => self.take_session(index, session),
                Arrival::Picture { visit, index, picture } => self.take_picture(visit, index, picture)?,
                Arrival::Elements { visit, index, map } => self.take_elements(visit, index, map)?,
                Arrival::Image(delivery, image) => self.take_image(*delivery, image.map(|image| *image))?,
                Arrival::Saved(delivery, result) => self.take_file(&delivery, result)?,
                Arrival::Shareable(window, file) => {
                    let window = window.get();
                    if self.thumbnails.owns(window) {
                        thumbnail::share(window, &file?.get())?;
                        self.report.say("sharing", &[now()]);
                    }
                }
                Arrival::Studio(number, message) => self.hear_studio(number, message)?,
                Arrival::Formats(names) => {
                    if let Some(studio) = &self.studio {
                        studio.say(ToStudio::Formats { names });
                    }
                }
                Arrival::Update(state) => self.hear_updater(state),
                Arrival::Backdrop(result) => self.take_backdrop(result)?,
                Arrival::Task(task) => task(self)?,
            }
        }
        Ok(())
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.studio = None;
        self.roll = None;
        self.leave_film();
        self.replay = Replay::default();
        self.desk.close();
        self.translation.clear();
        self.trial = None;
        self.pins.clear();
        self.countdown = None;
        self.notice = None;
        self.thumbnails.clear();
        self.slots.clear();
        self.keys.release();
        give_back_print_screen(&mut self.settings);
        self.save_settings();
        self.voice.end();
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

/// Only for messages that the system sends directly. All others are handled where they are taken from the queue.
unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    if let Some(answer) = screenshot_access::hear(window, message, first, second) {
        return answer;
    }
    if let Some((answer, has_said)) = overlay::hear(window, message, first, second) {
        if has_said {
            // SAFETY: Posts to the window that has got the message.
            let _ = unsafe { PostMessageW(Some(window), COMPOSED, WPARAM(0), LPARAM(0)) };
        }
        return answer;
    }
    // SAFETY: Posts to the window that has got the message, or passes on what the system has given.
    unsafe {
        match message {
            // It also says wherever the mouse is on the icon.
            TRAY if second.0 as u32 & 0xFFFF != WM_MOUSEMOVE => {
                let _ = PostMessageW(Some(window), TOUCHED, first, second);
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_THEMECHANGED => {
                let _ = PostMessageW(Some(window), CHANGED, WPARAM(0), LPARAM(0));
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let is_here = WPARAM((message == WM_SETFOCUS).into());
                let _ = PostMessageW(Some(window), KEYBOARD, is_here, LPARAM(0));
            }
            WM_ENDSESSION if first.0 != 0 => {
                let _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            WM_WTSSESSION_CHANGE if matches!(first.0 as u32, WTS_SESSION_LOCK | WTS_SESSION_UNLOCK) => {
                let is_locked = WPARAM((first.0 as u32 == WTS_SESSION_LOCK).into());
                let _ = PostMessageW(Some(window), LOCKED, is_locked, LPARAM(0));
            }
            WM_ENTERIDLE if first.0 as u32 == MSGF_MENU => hide_menu(window, second),
            // The cursor is set whenever the pointer moves.
            WM_SETCURSOR if second.0 as u32 & 0xFFFF == HTCLIENT => return LRESULT(1),
            // Alt must not open a menu that is not there.
            WM_SYSKEYDOWN | WM_SYSKEYUP => return LRESULT(0),
            WM_CLOSE => return LRESULT(0),
            other if other == *TASKBAR_CREATED => {
                let _ = PostMessageW(Some(window), TASKBAR, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
        DefWindowProcW(window, message, first, second)
    }
}
