//! The library that carries everything between this program and whoever asks. It is loaded when somebody does, because most people
//! never need it and it takes memory.

use std::ffi::c_void;
use std::mem::{transmute, transmute_copy};
use std::ptr::null_mut;
use std::sync::OnceLock;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IRawElementProviderSimple, NotificationKind, NotificationProcessing, StructureChangeType, UIA_EVENT_ID,
    UIA_PROPERTY_ID,
};
use windows::core::{BSTR, HRESULT, Interface, PCSTR, Result, s, w};

type Raw = *mut c_void;
/// A function before anybody knows what it takes.
type Found = unsafe extern "system" fn() -> isize;
type Answer = unsafe extern "system" fn(HWND, WPARAM, LPARAM, Raw) -> LRESULT;
type Host = unsafe extern "system" fn(HWND, *mut Raw) -> HRESULT;
type Event = unsafe extern "system" fn(Raw, UIA_EVENT_ID) -> HRESULT;
type Property = unsafe extern "system" fn(Raw, UIA_PROPERTY_ID, VARIANT, VARIANT) -> HRESULT;
type Structure = unsafe extern "system" fn(Raw, StructureChangeType, *mut i32, i32) -> HRESULT;
type Notification = unsafe extern "system" fn(Raw, NotificationKind, NotificationProcessing, Raw, Raw) -> HRESULT;
type Leave = unsafe extern "system" fn(Raw) -> HRESULT;

/// Every function takes a provider that is alive during the call, and none of them keeps it without counting itself in.
pub struct Library {
    answer: Answer,
    host: Host,
    event: Event,
    property: Property,
    structure: Structure,
    notification: Notification,
    leave: Leave,
}

impl Library {
    /// None when it was never loaded, or on a system without it.
    pub fn loaded() -> Option<&'static Self> {
        LIBRARY.get().and_then(Option::as_ref)
    }

    pub fn load() -> Option<&'static Self> {
        LIBRARY.get_or_init(Self::open).as_ref()
    }

    fn open() -> Option<Self> {
        // SAFETY: Each function has the signature that the documentation gives for its name, and the library stays for good.
        unsafe {
            let library = LoadLibraryExW(w!("uiautomationcore.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let find = |name: PCSTR| GetProcAddress(library, name);
            Some(Self {
                answer: transmute::<Found, Answer>(find(s!("UiaReturnRawElementProvider"))?),
                host: transmute::<Found, Host>(find(s!("UiaHostProviderFromHwnd"))?),
                event: transmute::<Found, Event>(find(s!("UiaRaiseAutomationEvent"))?),
                property: transmute::<Found, Property>(find(s!("UiaRaiseAutomationPropertyChangedEvent"))?),
                structure: transmute::<Found, Structure>(find(s!("UiaRaiseStructureChangedEvent"))?),
                notification: transmute::<Found, Notification>(find(s!("UiaRaiseNotificationEvent"))?),
                leave: transmute::<Found, Leave>(find(s!("UiaDisconnectProvider"))?),
            })
        }
    }

    pub fn answer(&self, window: HWND, first: WPARAM, second: LPARAM, root: &IRawElementProviderSimple) -> LRESULT {
        // SAFETY: See above.
        unsafe { (self.answer)(window, first, second, root.as_raw()) }
    }

    /// What the system itself knows about a window.
    pub fn host(&self, window: HWND) -> Result<IRawElementProviderSimple> {
        let mut host = null_mut();
        // SAFETY: The system fills in an interface that belongs to the caller, or returns an error.
        unsafe {
            (self.host)(window, &mut host).ok()?;
            Ok(IRawElementProviderSimple::from_raw(host))
        }
    }

    pub fn event(&self, about: &IRawElementProviderSimple, event: UIA_EVENT_ID) {
        // SAFETY: See above.
        let _ = unsafe { (self.event)(about.as_raw(), event) };
    }

    pub fn property(
        &self,
        about: &IRawElementProviderSimple,
        property: UIA_PROPERTY_ID,
        before: &VARIANT,
        now: &VARIANT,
    ) {
        // SAFETY: The values are only lent: the system copies what it needs, and both are freed by whoever has made them.
        let _ = unsafe { (self.property)(about.as_raw(), property, transmute_copy(before), transmute_copy(now)) };
    }

    pub fn structure(&self, about: &IRawElementProviderSimple, change: StructureChangeType) {
        // SAFETY: Without a number the change is about all that is in it.
        let _ = unsafe { (self.structure)(about.as_raw(), change, null_mut(), 0) };
    }

    pub fn notification(
        &self,
        from: &IRawElementProviderSimple,
        kind: NotificationKind,
        processing: NotificationProcessing,
        text: &BSTR,
        topic: &BSTR,
    ) {
        // SAFETY: The texts are only lent as well.
        let _ = unsafe {
            (self.notification)(from.as_raw(), kind, processing, transmute_copy(text), transmute_copy(topic))
        };
    }

    /// Nobody can ask it any more.
    pub fn leave(&self, root: &IRawElementProviderSimple, window: HWND) {
        // SAFETY: Without a provider the first call only says that there is none any more.
        unsafe {
            (self.answer)(window, WPARAM(0), LPARAM(0), null_mut());
            let _ = (self.leave)(root.as_raw());
        }
    }
}

static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
