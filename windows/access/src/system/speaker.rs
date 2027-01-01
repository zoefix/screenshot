//! One for each window that the app draws itself.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IRawElementProviderSimple, NotificationKind_ActionCompleted, NotificationProcessing_ImportantMostRecent,
    NotificationProcessing_MostRecent, StructureChangeType_ChildrenInvalidated, UIA_AutomationFocusChangedEventId,
    UIA_NamePropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_SystemAlertEventId, UIA_ToggleToggleStatePropertyId,
    UIA_ValueValuePropertyId, UiaRootObjectId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, GetWindowThreadProcessId, WM_GETOBJECT,
};
use windows::core::{BSTR, w};

use super::library::Library;
use super::provider::{Root, SAID, Window, simple};
use crate::{Change, Role, Scene, changes};

/// What somebody does with an aid. Comes as the second parameter of the message, and the first one is the number of the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(isize)]
pub enum Deed {
    /// As if it was clicked.
    Press = 1,
    /// The keyboard should go there.
    Focus = 2,
    /// Somebody has asked for the first time, so there should be a scene now. The first parameter is `WANTED`.
    Look = 3,
}

/// The number of no item.
pub const WANTED: u32 = u32::MAX;

/// Whether anybody has ever asked. From then on all windows say what is in them.
static IS_WANTED: AtomicBool = AtomicBool::new(false);
/// The procedure of a window knows nothing but its handle.
static ALL: LazyLock<Mutex<HashMap<isize, Arc<Window>>>> = LazyLock::new(Mutex::default);

/// Whether somebody uses a screen reader or another aid. Making a scene is of no use before that.
pub fn is_wanted() -> bool {
    IS_WANTED.load(Ordering::Relaxed)
}

/// Somebody is going to ask for sure, such as a screen reader that runs already. What happens before that would be lost
/// otherwise.
pub fn prepare() {
    if Library::load().is_some() {
        begin();
    }
}

/// All windows are empty so far, and have to say what is in them.
fn begin() {
    if !IS_WANTED.swap(true, Ordering::Relaxed) {
        let all: Vec<_> = ALL.lock().unwrap_or_else(PoisonError::into_inner).values().cloned().collect();
        all.iter().for_each(|window| drop(window.ask(WANTED, Deed::Look)));
    }
}

/// What a window of this program has to say. It belongs to the thread of the window.
pub struct Speaker {
    window: Arc<Window>,
}

impl fmt::Debug for Speaker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Speaker").finish_non_exhaustive()
    }
}

fn number(window: HWND) -> isize {
    window.0.addr().cast_signed()
}

impl Deed {
    /// From the second parameter of the message.
    pub fn read(second: LPARAM) -> Option<Self> {
        [Self::Press, Self::Focus, Self::Look].into_iter().find(|deed| *deed as isize == second.0)
    }
}

impl Speaker {
    /// `name` is what the window is called. `message` is posted to it for everything that somebody does with an aid.
    pub fn new(window: HWND, message: u32, name: &str) -> Self {
        let inner = Window::new(window, message, Scene { name: name.to_owned(), ..Scene::default() });
        ALL.lock().unwrap_or_else(PoisonError::into_inner).insert(number(window), Arc::clone(&inner));
        Self { window: inner }
    }

    /// Says what is in the window now, and tells whoever listens what has changed. `scene` is only called when somebody does.
    pub fn show(&self, scene: impl FnOnce() -> Scene) {
        if !is_wanted() {
            return;
        }
        let mut after = scene().tidied();
        let before = {
            let mut current = self.window.scene();
            if after.name.is_empty() {
                after.name.clone_from(&current.name);
            }
            std::mem::replace(&mut *current, after.clone())
        };
        let (Some(library), changes) = (Library::loaded(), changes(&before, &after)) else { return };
        for change in changes {
            match change {
                Change::Order => library.structure(&self.root(), StructureChangeType_ChildrenInvalidated),
                Change::Focus(id) => library.event(&self.part(id), UIA_AutomationFocusChangedEventId),
                Change::Name(id) => {
                    let name = |scene: &Scene| text(scene.item(id).map_or("", |item| &item.name));
                    library.property(&self.part(id), UIA_NamePropertyId, &name(&before), &name(&after));
                }
                Change::Value(id) => {
                    let value = |scene: &Scene| text(scene.item(id).map_or("", |item| &item.value));
                    library.property(&self.part(id), UIA_ValueValuePropertyId, &value(&before), &value(&after));
                }
                Change::Switch(id) => {
                    let Some(item) = after.item(id) else { continue };
                    let (part, is_on) = (self.part(id), item.is_on);
                    if item.role == Role::Switch {
                        let state = |is_on: bool| VARIANT::from(i32::from(is_on));
                        library.property(&part, UIA_ToggleToggleStatePropertyId, &state(!is_on), &state(is_on));
                    } else {
                        let property = UIA_SelectionItemIsSelectedPropertyId;
                        library.property(&part, property, &VARIANT::from(!is_on), &VARIANT::from(is_on));
                    }
                }
            }
        }
    }

    /// Has something read aloud that people can only see. What is `urgent` interrupts everything else. Something new with the same
    /// `topic` takes the place of what was not read yet, so that only the last one of many is.
    pub fn say(&self, text: &str, topic: &str, is_urgent: bool) {
        let Some(library) = Library::loaded().filter(|_| is_wanted() && !text.is_empty()) else { return };
        // NVDA passes on nothing that is said in the background, but it does read alerts of windows above all others.
        if is_nvda_there() && !is_in_front() {
            text.clone_into(&mut self.window.said());
            return library.event(&self.part(SAID), UIA_SystemAlertEventId);
        }
        let processing =
            if is_urgent { NotificationProcessing_ImportantMostRecent } else { NotificationProcessing_MostRecent };
        let (text, topic) = (BSTR::from(text), BSTR::from(topic));
        library.notification(&self.root(), NotificationKind_ActionCompleted, processing, &text, &topic);
    }

    fn root(&self) -> IRawElementProviderSimple {
        Root(Arc::clone(&self.window)).into()
    }

    fn part(&self, id: u32) -> IRawElementProviderSimple {
        simple(&self.window, id)
    }
}

/// The way that its makers recommend. The class of the window had another name in old versions.
fn is_nvda_there() -> bool {
    let classes = [w!("wxWindowNR"), w!("wxWindowClassNR")];
    // SAFETY: Only looks for a window.
    classes.into_iter().any(|class| unsafe { FindWindowW(class, w!("NVDA")) }.is_ok())
}

/// Whether the keyboard is in some window of this program.
fn is_in_front() -> bool {
    let mut process = 0;
    // SAFETY: Only asks, and the number is filled in.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    process == std::process::id()
}

fn text(text: &str) -> VARIANT {
    BSTR::from(text).into()
}

impl Drop for Speaker {
    /// Before the window goes.
    fn drop(&mut self) {
        let window = self.window.handle();
        ALL.lock().unwrap_or_else(PoisonError::into_inner).remove(&number(window));
        if let Some(library) = Library::loaded() {
            library.leave(&self.root(), window);
        }
    }
}

/// For the procedure of every window: the answer, if the message is a question of the system about what is in it. Nothing like this is
/// ever in the queue.
pub fn hear(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> Option<LRESULT> {
    // The number comes in the lower half, whatever the upper one says.
    if message != WM_GETOBJECT || second.0 as i32 != UiaRootObjectId {
        return None;
    }
    let inner = ALL.lock().unwrap_or_else(PoisonError::into_inner).get(&number(window)).cloned()?;
    let library = Library::load()?;
    begin();
    Some(library.answer(window, first, second, &Root(inner).into()))
}
