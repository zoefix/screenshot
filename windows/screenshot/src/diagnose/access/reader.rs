//! A small screen reader: it finds what is in a window, hears what is said there, and presses what somebody has chosen.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation5, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationNotificationEventHandler, IUIAutomationNotificationEventHandler_Impl, NotificationKind,
    NotificationProcessing, TreeScope_Children, TreeScope_Subtree, UIA_InvokePatternId,
};
use windows::core::{BSTR, Ref, Result, implement};

use super::super::tour::Done;
use crate::geometry::Area;

/// How often to look again, in milliseconds. The program only begins to tell what is in its windows when somebody asks.
const LOOKS: u32 = 60;
const LOOK: Duration = Duration::from_millis(50);
/// Until something has been said for sure.
const PATIENCE: Duration = Duration::from_secs(5);

/// Passes on everything that is said.
#[implement(IUIAutomationNotificationEventHandler)]
struct Ear(Sender<String>);

impl IUIAutomationNotificationEventHandler_Impl for Ear_Impl {
    fn HandleNotificationEvent(
        &self,
        _: Ref<'_, IUIAutomationElement>,
        _: NotificationKind,
        _: NotificationProcessing,
        words: &BSTR,
        _: &BSTR,
    ) -> Result<()> {
        // Nobody may be listening any more.
        let _ = self.0.send(words.display().to_string());
        Ok(())
    }
}

#[derive(Debug)]
pub struct Reader {
    automation: IUIAutomation5,
    ear: Sender<String>,
    words: Receiver<String>,
}

/// Something in a window.
#[derive(Debug)]
pub struct Found {
    name: String,
    key: String,
    /// On the desktop.
    pub place: Area,
    element: IUIAutomationElement,
}

fn problem(error: windows::core::Error) -> String {
    format!("nobody can ask: {error}")
}

impl Found {
    fn new(element: IUIAutomationElement) -> Result<Self> {
        // SAFETY: Only asks.
        let (name, key, place) =
            unsafe { (element.CurrentName()?, element.CurrentAcceleratorKey()?, element.CurrentBoundingRectangle()?) };
        let RECT { left, top, right, bottom } = place;
        Ok(Self {
            name: name.display().to_string(),
            key: key.display().to_string(),
            place: Area { left, top, right, bottom },
            element,
        })
    }

    pub fn has_key(&self, key: &str) -> Done {
        if self.key == key {
            Ok(())
        } else {
            Err(format!("\"{}\" has the key \"{}\" and not {key}", self.name, self.key))
        }
    }

    pub fn press(&self) -> Done {
        // SAFETY: As if somebody had clicked on it.
        unsafe {
            let pattern: Result<IUIAutomationInvokePattern> = self.element.GetCurrentPatternAs(UIA_InvokePatternId);
            pattern.and_then(|pattern| pattern.Invoke()).map_err(problem)
        }
    }
}

impl Reader {
    pub fn new() -> Done<Self> {
        // SAFETY: Everything that comes of it stays on this thread, apart from what is heard.
        let automation = unsafe {
            // Something else may have done so before, maybe in another way, and both are fine here.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).map_err(problem)?
        };
        let (ear, words) = mpsc::channel();
        Ok(Self { automation, ear, words })
    }

    pub fn name_of(&self, window: HWND) -> Done<String> {
        // SAFETY: Only asks.
        let name = unsafe { self.automation.ElementFromHandle(window).and_then(|root| root.CurrentName()) };
        name.map(|name| name.display().to_string()).map_err(problem)
    }

    fn parts(&self, window: HWND) -> Result<Vec<Found>> {
        // SAFETY: Only asks.
        unsafe {
            let root = self.automation.ElementFromHandle(window)?;
            let all = root.FindAll(TreeScope_Children, &self.automation.CreateTrueCondition()?)?;
            // Some of them may go while somebody looks.
            (0..all.Length()?).map(|index| all.GetElement(index)).map(|part| part.and_then(Found::new)).collect()
        }
    }

    /// What has this name in a window, as soon as it is there.
    pub fn find(&self, window: HWND, name: &str) -> Done<Found> {
        let mut names = Vec::new();
        for _ in 0..LOOKS {
            let parts = self.parts(window).unwrap_or_default();
            names = parts.iter().map(|part| part.name.clone()).collect();
            if let Some(found) = parts.into_iter().find(|part| part.name == name) {
                return Ok(found);
            }
            sleep(LOOK);
        }
        Err(format!("there is no \"{name}\" among {names:?}"))
    }

    /// Waits until the keyboard is on something with this name.
    pub fn wait_for_keyboard(&self, name: &str) -> Done {
        let mut last = String::new();
        for _ in 0..LOOKS {
            // SAFETY: Only asks.
            let focused = unsafe { self.automation.GetFocusedElement().and_then(|element| element.CurrentName()) };
            last = focused.map(|name| name.display().to_string()).unwrap_or_default();
            if last == name {
                return Ok(());
            }
            sleep(LOOK);
        }
        Err(format!("the keyboard is on \"{last}\" and not on \"{name}\""))
    }

    /// From now on everything is heard that this window has read aloud.
    pub fn listen_to(&self, window: HWND) -> Done {
        let handler: IUIAutomationNotificationEventHandler = Ear(self.ear.clone()).into();
        // SAFETY: The system keeps the handler until this object goes.
        unsafe {
            let root = self.automation.ElementFromHandle(window).map_err(problem)?;
            self.automation.AddNotificationEventHandler(&root, TreeScope_Subtree, None, &handler).map_err(problem)
        }
    }

    /// Waits until something is said that is meant.
    pub fn hear(&self, is_meant: impl Fn(&str) -> bool) -> Done<String> {
        let mut others = Vec::new();
        loop {
            match self.words.recv_timeout(PATIENCE) {
                Ok(words) if is_meant(&words) => return Ok(words),
                Ok(words) => others.push(words),
                Err(_) => return Err(format!("nobody has said so, but {others:?}")),
            }
        }
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        // SAFETY: Nobody listens any more.
        let _ = unsafe { self.automation.RemoveAllEventHandlers() };
    }
}
