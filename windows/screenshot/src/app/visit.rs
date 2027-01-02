//! From the command to frozen monitors, and back to how everything was.

use std::thread;
use std::time::{Duration, Instant};

use screenshot_image::{ElementMap, Image};
use screenshot_output::Shot;
use screenshot_settings::{OutputStyle, key};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_NOREPEAT, RegisterHotKey, ReleaseCapture, UnregisterHotKey, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, KillTimer, PostMessageW, SetForegroundWindow, SetTimer,
};
use windows::core::Result;

use super::arrivals::Arrival;
use super::delivery::{Captured, Delivery, Wish};
use super::drawing::Drawing;
use super::{
    App, COUNT_TIMER, FROST, KEYBOARD_TIMER, LATE, LATE_TIMER, LOOK, MOST_LOSSES, PICTURE, REST, REST_TIMER, RESTS,
    Sendable,
};
use crate::candidates::Candidate;
use crate::commands::Command;
use crate::desktop_icons::HiddenIcons;
use crate::freeze::{Session, photograph};
use crate::geometry::Area;
use crate::history::Kind;
use crate::keyboard::{close_panel, first_usual, is_panel};
use crate::monitors::{self, Monitor, Window};
use crate::notice::Notice;
use crate::overlay::{Curtain, Seen, Sheet, is_allowed, pixels};
use crate::report::now;
use crate::resident::{accent, is_calm, is_listening, wanted_contrast};
use crate::selection::Selection;
use crate::stride::Stride;
use crate::texts::{self, Text};

/// A panel of Windows takes its time to close.
const BETWEEN_REQUESTS: Duration = Duration::from_millis(300);
const MOST_REQUESTS: u32 = 4;
/// The first few times there are hints about the keys.
const HINTS: u32 = 3;
/// The number of the hot key that stops the countdown. The others are smaller.
const ESCAPE: i32 = 100;

pub struct Slot {
    pub curtain: Curtain,
    pub session: Option<Session>,
    /// The capture service will not give one.
    pub is_refused: bool,
    pub selection: Selection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Whatever the user selects.
    Area,
    /// Whatever the user selects, to be read at once.
    Text,
    /// The same, to be translated.
    Translation,
    /// The same, to be recorded.
    Record,
    /// The window that is clicked, at once.
    Window,
    /// Without asking: a whole monitor, or a part of it.
    Monitor,
    Again(Area),
}

impl Purpose {
    /// What becomes of whatever is selected, without another question.
    pub fn wish(self) -> Option<Wish> {
        match self {
            Self::Window => Some(Wish::Copy),
            Self::Text => Some(Wish::Read),
            Self::Translation => Some(Wish::Translate),
            Self::Record => Some(Wish::Record),
            Self::Area | Self::Monitor | Self::Again(_) => None,
        }
    }

    /// What the user is told if this is not just a screenshot.
    pub fn hint(self) -> Option<Text> {
        match self {
            Self::Text => Some(texts::READ_HINT),
            Self::Translation => Some(texts::TRANSLATE_HINT),
            Self::Record => Some(texts::RECORD_HINT),
            _ => None,
        }
    }
}

/// The seconds until something begins, and where they are shown.
pub struct Countdown {
    seconds: u32,
    pub notice: Notice,
    then: Command,
}

/// What the keys have changed, and what is read aloud as soon as they rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    /// What lies under the pointer, or how large the area is by now.
    Pointer,
    Size,
    Place,
    Mark,
}

/// What is going on between the command and the end of the selection.
pub struct Visit {
    pub id: u32,
    pub purpose: Purpose,
    pub pressed: i64,
    /// The monitor that is worked on.
    pub active: usize,
    /// The windows on the desktop, the one in front first.
    pub windows: Vec<Window>,
    /// The window that gets the keyboard back.
    pub before: HWND,
    pub is_dragging: bool,
    /// The area is drawn without a mouse button.
    pub is_drawn_by_keys: bool,
    /// What the arrow keys have done with the pointer last.
    pub stride: Option<Stride>,
    /// Whether one of the curtains had the keyboard when somebody looked last.
    pub has_keyboard: bool,
    /// How often another program has taken it.
    pub losses: u32,
    /// How often a panel of Windows was asked to let go of it, and when somebody has asked last.
    pub requests: (u32, Option<Instant>),
    /// What can be told apart on each monitor.
    pub elements: Vec<Option<ElementMap>>,
    /// What lies under the pointer, smallest first, and which of it a click would take.
    pub found: Vec<Candidate>,
    pub level: usize,
    /// The window that was selected as a whole.
    pub taken: Option<HWND>,
    /// The look that the user has picked for this image.
    pub style: Option<OutputStyle>,
    /// The size that somebody is typing.
    pub typed: Option<String>,
    pub sheet: Option<Sheet>,
    /// What was drawn on the selection.
    pub drawing: Option<Drawing>,
    /// A click takes a color from the screen.
    pub is_picking: bool,
    /// The ruler follows the pointer.
    pub is_measuring: bool,
    /// Areas that are captured as well, and the monitors that they are on.
    pub others: Vec<(usize, Area)>,
    /// Shows the icons on the desktop again when everything is frozen.
    pub icons: Option<HiddenIcons>,
    /// The windows on each monitor that an aid can choose from. Nobody looks for them before there is one.
    pub seen: Vec<Vec<Seen>>,
    pub knows_windows: bool,
    /// What is going to be read aloud, and whether it interrupts everything else.
    pub words: Option<(String, bool)>,
    pub rest: Option<Rest>,
}

impl App {
    /// One curtain for each monitor, with a session that waits.
    pub(super) fn set_up(&mut self) -> Result<()> {
        self.slots.clear();
        self.setup += 1;
        self.is_calm = is_calm();
        self.pretended.unwrap_or_else(wanted_contrast).follow();
        if is_listening() {
            // What is said before the first question would be lost otherwise.
            screenshot_access::prepare();
        }
        let accent = accent();
        for monitor in monitors::all() {
            let selection = Selection::new(monitor.bounds(), (3.0 * monitor.scale) as i32);
            let curtain = Curtain::new(&self.easel, monitor, super::CLASS, accent, self.is_calm)?;
            self.slots.push(Slot { curtain, session: None, is_refused: !self.uses_sessions, selection });
        }
        self.is_outdated = false;
        self.prepare();
        Ok(())
    }

    /// Something in the system has changed. That happens all the time, often without anybody having done anything, so it
    /// takes no selection away unless the frozen pictures no longer lie where the monitors are.
    pub(super) fn settle(&mut self) -> Result<()> {
        self.is_outdated = true;
        self.tray.refresh()?;
        let is_in_place = self.is_in_place();
        if !is_in_place {
            self.thumbnails.clear();
        }
        if self.visit.is_none() {
            self.set_up()
        } else if is_in_place {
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
        let (setup, shows_cursor) = (self.setup, self.settings.get(&key::SHOW_CURSOR));
        for (index, slot) in self.slots.iter_mut().enumerate().filter(|_| self.uses_sessions) {
            slot.is_refused = false;
            let gpu = self.easel.gpu.clone();
            let monitor = Sendable(slot.curtain.monitor.handle);
            let mail = self.mail.0.clone();
            thread::spawn(move || {
                let (monitor, window) = (monitor.get(), mail.window());
                let session = windows::core::init_mta()
                    .and_then(|()| Session::new(&gpu, monitor, shows_cursor, window, PICTURE, index));
                mail.post(Arrival::Session { setup, index, session });
            });
        }
        self.say_when_prepared();
    }

    fn say_when_prepared(&self) {
        if self.slots.iter().all(|slot| slot.session.is_some() || slot.is_refused) {
            self.report.say("prepared", &[now()]);
        }
    }

    pub(super) fn take_session(&mut self, index: usize, session: Result<Session>) {
        let is_free = self.visit.is_none();
        if let Some(slot) = self.slots.get_mut(index).filter(|slot| is_free && slot.session.is_none()) {
            slot.is_refused = session.is_err();
            slot.session = session.ok();
        }
        self.say_when_prepared();
    }

    // MARK: Later

    /// Shows the seconds, and then does what somebody wants. Escape stops it.
    pub(super) fn count_down(&mut self, seconds: u32, then: Command) -> Result<()> {
        self.stop_counting();
        if self.visit.is_some() {
            self.end()?;
        }
        let pointer = monitors::pointer();
        let slot = self.slots.iter().find(|slot| slot.curtain.monitor.place.contains(pointer)).or(self.slots.first());
        let Some(slot) = slot else { return Ok(()) };
        let (monitor, is_secret) = (&slot.curtain.monitor, self.settings.get(&key::EXCLUDE_OWN_WINDOWS));
        let within = monitor.work.moved(monitor.place.left, monitor.place.top);
        let notice = Notice::seconds(&self.easel, monitor.scale, within, seconds, is_secret)?;
        notice.announce_seconds(seconds);
        self.countdown = Some(Countdown { seconds, notice, then });
        self.report.say("counting", &[i64::from(seconds)]);
        // SAFETY: A timer and a hot key of this window.
        unsafe {
            SetTimer(Some(self.window), COUNT_TIMER, 1000, None);
            let _ = RegisterHotKey(Some(self.window), ESCAPE, MOD_NOREPEAT, VK_ESCAPE.0.into());
        }
        Ok(())
    }

    pub(super) fn count(&mut self) -> Result<()> {
        match &mut self.countdown {
            Some(Countdown { seconds, notice, .. }) if *seconds > 1 => {
                *seconds -= 1;
                self.report.say("counting", &[i64::from(*seconds)]);
                notice.count(&self.easel, *seconds)
            }
            Some(Countdown { then, .. }) => {
                let then = *then;
                self.stop_counting();
                self.begin(then, now())
            }
            None => Ok(()),
        }
    }

    pub(super) fn stop_counting(&mut self) {
        if self.countdown.take().is_some() {
            // SAFETY: Only what `count_down` has set.
            unsafe {
                let _ = KillTimer(Some(self.window), COUNT_TIMER);
                let _ = UnregisterHotKey(Some(self.window), ESCAPE);
            }
        }
    }

    // MARK: From the command to the picture

    pub(super) fn begin(&mut self, command: Command, pressed: i64) -> Result<()> {
        self.stop_counting();
        if self.visit.is_some() {
            return self.end();
        }
        self.stop_scrolling();
        if self.is_outdated {
            // It did not work the last time.
            self.set_up()?;
        }
        let pointer = monitors::pointer();
        let at_pointer = |slot: &Slot| slot.curtain.monitor.place.contains(pointer);
        let (purpose, active) = match command {
            Command::Repeat => match self.last_area() {
                Some((active, area)) => (Purpose::Again(area), Some(active)),
                None => (Purpose::Area, None),
            },
            Command::Screen => (Purpose::Monitor, None),
            Command::Window => (Purpose::Window, None),
            Command::Text => (Purpose::Text, None),
            Command::Translate => (Purpose::Translation, None),
            Command::Record => (Purpose::Record, None),
            _ => (Purpose::Area, None),
        };
        let active = active.or_else(|| self.slots.iter().position(at_pointer)).unwrap_or(0);
        if self.slots.is_empty() {
            // There is no monitor, as with a laptop that is shut.
            return Ok(());
        }
        // The last notice has nothing to do in the picture, and neither have the icons if the user says so.
        self.notice = None;
        let icons = if self.settings.get(&key::HIDE_DESKTOP_ICONS) { HiddenIcons::new() } else { None };
        // The monitor with the pointer comes first. Without a question the others are of no interest.
        let mut order: Vec<usize> = (0..self.slots.len()).collect();
        order.sort_by_key(|&index| index != active);
        if matches!(purpose, Purpose::Monitor | Purpose::Again(_)) {
            order.truncate(1);
        }
        let shows_cursor = self.settings.get(&key::SHOW_CURSOR);
        for &index in &order {
            let slot = &mut self.slots[index];
            if slot.session.is_none() && !slot.is_refused {
                let (gpu, monitor) = (&self.easel.gpu, slot.curtain.monitor.handle);
                slot.session = Session::new(gpu, monitor, shows_cursor, self.window, PICTURE, index).ok();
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
        self.visits += 1;
        let elements = self.slots.iter().map(|_| None).collect();
        self.visit = Some(Visit {
            id: self.visits,
            purpose,
            pressed,
            active,
            windows: Vec::new(),
            before,
            is_dragging: false,
            is_drawn_by_keys: false,
            stride: None,
            has_keyboard: false,
            losses: 0,
            requests: (0, None),
            elements,
            found: Vec::new(),
            level: 0,
            taken: None,
            style: None,
            typed: None,
            sheet: None,
            drawing: None,
            is_picking: false,
            is_measuring: false,
            others: Vec::new(),
            icons,
            seen: Vec::new(),
            knows_windows: false,
            words: None,
            rest: None,
        });
        // Nothing else will bring pictures of the monitors without a session.
        order.retain(|&index| self.slots[index].session.is_none());
        order.into_iter().for_each(|index| self.make_do(index));
        // Takes a while when many are open, and by now somebody else is at work already.
        if let Some(visit) = &mut self.visit {
            visit.windows = monitors::windows();
        }
        Ok(())
    }

    /// The area of the last capture, on the monitor that it lies on now.
    fn last_area(&self) -> Option<(usize, Area)> {
        let [left, top, width, height] = self.settings.get(&key::LAST_AREA)?;
        let area = Area { left, top, right: left.checked_add(width)?, bottom: top.checked_add(height)? };
        let is_inside = |slot: &Slot| slot.curtain.monitor.place.shared_with(area) == Some(area);
        let index = self.slots.iter().position(is_inside)?;
        let place = self.slots[index].curtain.monitor.place;
        Some((index, area.moved(-place.left, -place.top)))
    }

    /// The system has a picture of a monitor.
    pub(super) fn reveal(&mut self, index: usize) -> Result<()> {
        let picture = self.slots.get(index).and_then(|slot| slot.session.as_ref()).and_then(Session::picture);
        picture.map_or(Ok(()), |picture| self.show(index, picture))
    }

    /// Takes the picture of a monitor without the capture service, unless it is there already. All monitors are read at the
    /// same time, and meanwhile the user can begin on the first one.
    pub(super) fn make_do(&mut self, index: usize) {
        let curtain = &self.slots[index].curtain;
        let Some(visit) = &self.visit else { return };
        let is_wanted = match visit.purpose {
            Purpose::Area | Purpose::Text | Purpose::Translation | Purpose::Record | Purpose::Window => true,
            Purpose::Monitor | Purpose::Again(_) => visit.active == index,
        };
        if !is_wanted || curtain.is_shown() {
            return;
        }
        let (visit, place) = (visit.id, curtain.monitor.place);
        let shows_cursor = self.settings.get(&key::SHOW_CURSOR);
        let (gpu, mail) = (self.easel.gpu.clone(), self.mail.0.clone());
        thread::spawn(move || {
            mail.post(Arrival::Picture { visit, index, picture: photograph(&gpu, place, shows_cursor) });
        });
    }

    pub(super) fn take_picture(&mut self, id: u32, index: usize, picture: Result<ID3D11Texture2D>) -> Result<()> {
        if self.visit.as_ref().is_none_or(|visit| visit.id != id) || self.slots[index].curtain.is_shown() {
            return Ok(());
        }
        self.report.say("plain", &[index as i64]);
        self.show(index, picture?)
    }

    fn show(&mut self, index: usize, picture: ID3D11Texture2D) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let slot = &mut self.slots[index];
        if slot.curtain.is_shown() {
            return Ok(());
        }
        slot.session = None;
        let frozen = now();
        let whole = slot.curtain.monitor.bounds();
        let at_once = match visit.purpose {
            Purpose::Monitor => Some(whole),
            Purpose::Again(area) => Some(area),
            Purpose::Area | Purpose::Text | Purpose::Translation | Purpose::Record | Purpose::Window => None,
        };
        if let Some(area) = at_once {
            let pixels = pixels(&self.easel.gpu, &picture, area);
            self.report.say("frozen", &[index as i64, visit.pressed, frozen]);
            return self.hand_on(index, area, pixels, Wish::Copy);
        }
        slot.curtain.reveal(&self.easel, picture.clone())?;
        if index == visit.active && !visit.has_keyboard {
            visit.has_keyboard = slot.curtain.take_keyboard();
        }
        self.report.say("shown", &[index as i64, visit.pressed, frozen, now()]);
        if visit.purpose != Purpose::Window {
            self.look_for_elements(index, picture);
        }
        self.aim(monitors::pointer())?;
        if self.slots.iter().all(|slot| slot.curtain.is_shown()) {
            if let Some(visit) = &mut self.visit {
                visit.icons = None;
            }
            self.welcome()?;
            // SAFETY: Posting to the window of this thread.
            unsafe { PostMessageW(Some(self.window), FROST, WPARAM(0), LPARAM(0))? };
        }
        Ok(())
    }

    /// Tells those who are new which keys there are.
    fn welcome(&mut self) -> Result<()> {
        let wanted = self.visit.as_ref().and_then(|visit| Some((visit.active, visit.purpose, visit.purpose.hint()?)));
        if let Some((active, purpose, hint)) = wanted {
            self.prepare_for(purpose);
            return self.remark(active, hint.get(), "");
        }
        let shown = self.settings.get(&key::HINTS_SHOWN);
        if shown < HINTS {
            self.settings.set(&key::HINTS_SHOWN, shown + 1);
            self.show_sheet(Some(Sheet::Few))?;
        }
        Ok(())
    }

    /// Whoever is going to work on what is selected can get ready meanwhile.
    pub(super) fn prepare_for(&self, purpose: Purpose) {
        match purpose {
            Purpose::Text => self.desk.prepare(),
            Purpose::Translation => self.translation.prepare(&self.settings),
            _ => {}
        }
    }

    /// Finds the boxes in a frozen picture. Until that is done, only windows light up under the pointer.
    fn look_for_elements(&mut self, index: usize, picture: ID3D11Texture2D) {
        if !self.settings.get(&key::DETECT_ELEMENTS) {
            return;
        }
        let monitor = &self.slots[index].curtain.monitor;
        let (bounds, scale) = (monitor.bounds(), f64::from(monitor.scale));
        let Some(visit) = self.visit.as_ref().map(|visit| visit.id) else { return };
        let (gpu, picture, mail) = (self.easel.gpu.clone(), Sendable(picture), self.mail.0.clone());
        thread::spawn(move || {
            let (width, height) = (bounds.width() as usize, bounds.height() as usize);
            let find = |stride: usize, rows: &[u8]| {
                Image::new(rows, width, height, stride).and_then(|image| ElementMap::new(&image, scale)).ok()
            };
            if let Ok(Some(map)) = gpu.read(&picture.get(), bounds, find) {
                mail.post(Arrival::Elements { visit, index, map });
            }
        });
    }

    pub(super) fn take_elements(&mut self, id: u32, index: usize, map: ElementMap) -> Result<()> {
        let Some(visit) = self.visit.as_mut().filter(|visit| visit.id == id) else { return Ok(()) };
        visit.elements[index] = Some(map);
        self.report.say("elements", &[index as i64, now()]);
        self.aim(monitors::pointer())
    }

    /// The keys that are pressed during a selection are meant for it. They must not end up in a program that nobody can see.
    pub(super) fn watch_keyboard(&mut self) -> Result<()> {
        let (front, listener) = monitors::keyboard();
        let is_front = self.slots.iter().any(|slot| slot.curtain.window == front);
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let was_here = std::mem::replace(&mut visit.has_keyboard, is_front && listener == front);
        if visit.has_keyboard {
            return Ok(());
        }
        if is_front {
            // The system sends the keys nowhere, and keeps doing so until somebody asks for the keyboard once more.
            self.report.say("unheard", &[now()]);
        } else if was_here {
            visit.losses += 1;
            self.report.note("lost", &monitors::class(front));
            // Some programs share the input of this one for the moment in which they take the keyboard. Whoever takes it
            // back during that moment ends up in front, but without any keys. So that waits for the next look.
            return if visit.losses > MOST_LOSSES { self.end() } else { Ok(()) };
        }
        let curtain = &self.slots[visit.active].curtain;
        if !curtain.is_shown() {
            return Ok(());
        }
        if curtain.take_keyboard() {
            visit.has_keyboard = true;
            self.report.say("regained", &[now()]);
            return Ok(());
        }
        // The frozen picture shows it already. One with a search in it needs more than one Escape.
        let (requests, last) = visit.requests;
        let is_time = last.is_none_or(|last| last.elapsed() > BETWEEN_REQUESTS);
        if requests < MOST_REQUESTS && is_time && close_panel() {
            visit.requests = (requests + 1, Some(Instant::now()));
        }
        Ok(())
    }

    // MARK: The end

    /// Hands on an area of a frozen monitor, and ends the selection.
    pub(super) fn hand_on(&mut self, index: usize, area: Area, pixels: Option<Vec<u8>>, wish: Wish) -> Result<()> {
        self.report.say("confirmed", &[now()]);
        // Everything has to move again for these.
        match wish {
            Wish::Roll => {
                self.end()?;
                return self.begin_scrolling(index, area);
            }
            Wish::Record => {
                self.end()?;
                return self.begin_filming(index, area);
            }
            _ => {}
        }
        if let (Some(pixels), Some(visit)) = (pixels, &self.visit) {
            let monitor = &self.slots[index].curtain.monitor;
            let (place, scale) = (monitor.place, monitor.scale);
            let origin = area.moved(place.left, place.top);
            let (window, style, others) = (visit.taken, visit.style, visit.others.clone());
            let kind = match window {
                Some(_) => Kind::Window,
                None if area == monitor.bounds() => Kind::Display,
                None => Kind::Selection,
            };
            // Several areas are several images, in the order in which they were drawn.
            if matches!(wish, Wish::Copy | Wish::Save) {
                for (monitor, other) in others {
                    if let Some(shot) = self.shot(monitor, other) {
                        let place = self.slots[monitor].curtain.monitor.place;
                        let origin = other.moved(place.left, place.top);
                        let marks = self.drawn_marks(other).filter(|_| monitor == index);
                        let delivery = Delivery::new(wish, monitor, origin);
                        self.deliver(delivery, Captured { shot, marks, window: None, kind: Kind::Selection, style });
                    }
                }
            }
            let (width, height) = (area.width() as u32, area.height() as u32);
            let shot = Shot { pixels, width, height, scale: scale.into(), is_shaped: false };
            let marks = self.drawn_marks(area);
            let delivery = Delivery::new(wish, index, origin);
            self.deliver(delivery, Captured { shot, marks, window, kind, style });
            self.settings.set(&key::LAST_AREA, Some([origin.left, origin.top, origin.width(), origin.height()]));
            self.save_settings();
            self.tell_studio_of_capture();
        }
        // Comes last, so that nothing that goes wrong here can take the image away.
        self.end()
    }

    /// Everything as it was before. The next capture is prepared right away.
    pub(super) fn end(&mut self) -> Result<()> {
        let Some(visit) = self.visit.take() else { return Ok(()) };
        // SAFETY: The window may be gone by now, and then nothing happens.
        unsafe {
            let _ = KillTimer(Some(self.window), KEYBOARD_TIMER);
            let _ = KillTimer(Some(self.window), LATE_TIMER);
            let _ = ReleaseCapture();
            // A panel of Windows has closed by now, and the keys would go nowhere.
            let is_gone = is_panel(&monitors::class(visit.before));
            let _ = SetForegroundWindow(if is_gone { first_usual() } else { visit.before });
            SetTimer(Some(self.window), REST_TIMER, REST, None);
        }
        self.rests = RESTS;
        for slot in &mut self.slots {
            is_allowed(slot.curtain.window, false);
            slot.curtain.hide()?;
            slot.curtain.fall_silent();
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

    /// Moves the pointer without a mouse.
    pub(super) fn move_pointer(&mut self, dx: i32, dy: i32) {
        let Some(visit) = &mut self.visit else { return };
        let (pointer, now) = (monitors::pointer(), Instant::now());
        let from = visit.stride.and_then(|stride| stride.lost(pointer, now)).unwrap_or(pointer);
        let to = from.moved(dx, dy);
        if self.slots.iter().any(|slot| slot.curtain.monitor.place.contains(to)) {
            monitors::set_pointer(to);
            visit.stride = Some(Stride::new(from, to, now));
        }
    }

    /// The pointer has moved. If Windows has lost the last step of the keys on the way, it is made again.
    pub(super) fn keep_pace(&self) {
        let stride = self.visit.as_ref().and_then(|visit| visit.stride);
        if let Some(to) = stride.and_then(|stride| stride.lost(monitors::pointer(), Instant::now())) {
            monitors::set_pointer(to);
        }
    }
}
