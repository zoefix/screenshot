//! A window and the things in it, the way that the system wants to have them described. It may ask at any time and on any thread, so
//! the answers come from a copy of the scene.
#![allow(non_upper_case_globals, reason = "the system has names like this")]

use std::fmt;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use windows::Win32::Foundation::{E_INVALIDARG, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IInvokeProvider_Impl, IRawElementProviderFragment, IRawElementProviderFragment_Impl,
    IRawElementProviderFragmentRoot, IRawElementProviderFragmentRoot_Impl, IRawElementProviderSimple,
    IRawElementProviderSimple_Impl, ISelectionItemProvider, ISelectionItemProvider_Impl, IToggleProvider,
    IToggleProvider_Impl, IValueProvider, IValueProvider_Impl, NavigateDirection, NavigateDirection_FirstChild,
    NavigateDirection_LastChild, NavigateDirection_NextSibling, NavigateDirection_Parent,
    NavigateDirection_PreviousSibling, ProviderOptions, ProviderOptions_ServerSideProvider, ToggleState,
    ToggleState_Off, ToggleState_On, UIA_AcceleratorKeyPropertyId, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId,
    UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId, UIA_ControlTypePropertyId, UIA_EditControlTypeId,
    UIA_GroupControlTypeId, UIA_HasKeyboardFocusPropertyId, UIA_HelpTextPropertyId, UIA_ImageControlTypeId,
    UIA_InvokePatternId, UIA_IsContentElementPropertyId, UIA_IsControlElementPropertyId, UIA_IsEnabledPropertyId,
    UIA_IsKeyboardFocusablePropertyId, UIA_NamePropertyId, UIA_PATTERN_ID, UIA_PROPERTY_ID, UIA_PaneControlTypeId,
    UIA_RadioButtonControlTypeId, UIA_SelectionItemPatternId, UIA_TextControlTypeId, UIA_TogglePatternId,
    UIA_ValuePatternId, UiaAppendRuntimeId, UiaRect,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{BOOL, BSTR, Error, IUnknown, PCWSTR, Result, implement};
use windows_core::IUnknownImpl;

use super::library::Library;
use super::speaker::Deed;
use crate::{Item, Place, Role, Scene};

/// The number of what was said last, which is in no scene.
pub const SAID: u32 = u32::MAX - 1;

/// What all parts of one window share.
pub struct Window {
    handle: isize,
    /// Gets what somebody does with an aid.
    message: u32,
    scene: Mutex<Scene>,
    said: Mutex<String>,
}

impl fmt::Debug for Window {
    /// Without what is in it, which does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Window").finish_non_exhaustive()
    }
}

impl Window {
    pub fn new(window: HWND, message: u32, scene: Scene) -> Arc<Self> {
        let handle = window.0.expose_provenance().cast_signed();
        Arc::new(Self { handle, message, scene: Mutex::new(scene), said: Mutex::default() })
    }

    pub fn handle(&self) -> HWND {
        HWND(std::ptr::with_exposed_provenance_mut(self.handle.cast_unsigned()))
    }

    /// Never held while the system is called, because that may ask something in return.
    pub fn scene(&self) -> MutexGuard<'_, Scene> {
        self.scene.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn said(&self) -> MutexGuard<'_, String> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn item(&self, id: u32) -> Result<Item> {
        if id == SAID {
            return Ok(Item::new(SAID, Role::Text, self.said().as_str(), Place::default()));
        }
        // It has gone, and whoever asks has to look again.
        const NOT_AVAILABLE: windows::core::HRESULT = windows::core::HRESULT(0x8004_0201_u32.cast_signed());
        self.scene().item(id).cloned().ok_or_else(|| Error::from_hresult(NOT_AVAILABLE))
    }

    /// Happens on the thread of the window, a moment later.
    pub fn ask(&self, id: u32, deed: Deed) -> Result<()> {
        // SAFETY: Only posts two numbers.
        unsafe { PostMessageW(Some(self.handle()), self.message, WPARAM(id as usize), LPARAM(deed as isize)) }
    }
}

#[derive(Debug)]
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
pub struct Root(pub Arc<Window>);

#[derive(Debug)]
#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    IValueProvider,
    ISelectionItemProvider
)]
pub struct Part {
    pub window: Arc<Window>,
    pub id: u32,
}

/// Nobody is there, which is no error.
fn nobody<T>() -> Result<T> {
    Err(Error::empty())
}

fn part(window: &Arc<Window>, id: u32) -> IRawElementProviderFragment {
    Part { window: Arc::clone(window), id }.into()
}

pub fn simple(window: &Arc<Window>, id: u32) -> IRawElementProviderSimple {
    Part { window: Arc::clone(window), id }.into()
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        nobody()
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match property {
            UIA_NamePropertyId => BSTR::from(self.0.scene().name.as_str()).into(),
            UIA_ControlTypePropertyId => UIA_PaneControlTypeId.0.into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        Library::loaded().map_or_else(nobody, |library| library.host(self.0.handle()))
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let id = {
            let scene = self.0.scene();
            match direction {
                NavigateDirection_FirstChild => scene.items.first().map(|item| item.id),
                NavigateDirection_LastChild => scene.items.last().map(|item| item.id),
                // What is around a window is the business of the system.
                _ => None,
            }
        };
        id.map_or_else(nobody, |id| Ok(part(&self.0, id)))
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(null_mut())
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(UiaRect::default())
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root(Arc::clone(&self.0)).into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let id = self.0.scene().at(x as i32, y as i32).map(|item| item.id);
        id.map_or_else(nobody, |id| Ok(part(&self.0, id)))
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let id = self.0.scene().focus;
        id.map_or_else(nobody, |id| Ok(part(&self.0, id)))
    }
}

fn kind(role: Role) -> UIA_CONTROLTYPE_ID {
    match role {
        Role::Button | Role::Menu => UIA_ButtonControlTypeId,
        Role::Switch => UIA_CheckBoxControlTypeId,
        Role::Choice => UIA_RadioButtonControlTypeId,
        Role::Text => UIA_TextControlTypeId,
        Role::Image => UIA_ImageControlTypeId,
        Role::Field => UIA_EditControlTypeId,
        Role::Group => UIA_GroupControlTypeId,
    }
}

impl IRawElementProviderSimple_Impl for Part_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        let item = self.window.item(self.id)?;
        let fits = match pattern {
            UIA_InvokePatternId => matches!(item.role, Role::Button | Role::Menu | Role::Image),
            UIA_TogglePatternId => item.role == Role::Switch,
            UIA_SelectionItemPatternId => item.role == Role::Choice,
            UIA_ValuePatternId => item.role == Role::Field || !item.value.is_empty(),
            _ => false,
        };
        if fits { self.to_object().cast() } else { nobody() }
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let item = self.window.item(self.id)?;
        let text = |text: &str| if text.is_empty() { VARIANT::default() } else { BSTR::from(text).into() };
        Ok(match property {
            UIA_NamePropertyId => text(&item.name),
            UIA_HelpTextPropertyId => text(&item.help),
            UIA_AcceleratorKeyPropertyId => text(&item.key),
            UIA_AutomationIdPropertyId => text(&self.id.to_string()),
            UIA_ControlTypePropertyId => kind(item.role).0.into(),
            UIA_IsEnabledPropertyId => item.is_enabled.into(),
            // Also where it usually is not, such as on a selection as a whole.
            UIA_IsKeyboardFocusablePropertyId => (item.can_have_keyboard() || self.has_keyboard()).into(),
            UIA_HasKeyboardFocusPropertyId => self.has_keyboard().into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        nobody()
    }
}

impl IRawElementProviderFragment_Impl for Part_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let step = match direction {
            NavigateDirection_Parent => return Ok(Root(Arc::clone(&self.window)).into()),
            NavigateDirection_NextSibling => 1,
            NavigateDirection_PreviousSibling => -1,
            _ => return nobody(),
        };
        let id = self.window.scene().next_to(self.id, step).map(|item| item.id);
        id.map_or_else(nobody, |id| Ok(part(&self.window, id)))
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let numbers = [UiaAppendRuntimeId.cast_signed(), self.id.cast_signed()];
        // SAFETY: The array has room for both numbers, and belongs to the caller from then on.
        unsafe {
            let array = SafeArrayCreateVector(VT_I4, 0, numbers.len() as u32);
            if array.is_null() {
                return Err(Error::from_thread());
            }
            for (index, number) in (0_i32..).zip(&numbers) {
                SafeArrayPutElement(array, &index, (&raw const *number).cast())?;
            }
            Ok(array)
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let place = self.window.item(self.id)?.place;
        Ok(UiaRect {
            left: place.left.into(),
            top: place.top.into(),
            width: (place.right - place.left).into(),
            height: (place.bottom - place.top).into(),
        })
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        self.window.ask(self.id, Deed::Focus)
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root(Arc::clone(&self.window)).into())
    }
}

impl Part_Impl {
    fn has_keyboard(&self) -> bool {
        self.window.scene().focus == Some(self.id)
    }

    fn press(&self) -> Result<()> {
        // UI Automation has an error of its own for what cannot be used at the moment.
        const NOT_ENABLED: windows::core::HRESULT = windows::core::HRESULT(0x8004_0200_u32.cast_signed());
        if !self.window.item(self.id)?.is_enabled {
            return Err(Error::from_hresult(NOT_ENABLED));
        }
        self.window.ask(self.id, Deed::Press)
    }
}

impl IInvokeProvider_Impl for Part_Impl {
    fn Invoke(&self) -> Result<()> {
        self.press()
    }
}

impl IToggleProvider_Impl for Part_Impl {
    fn Toggle(&self) -> Result<()> {
        self.press()
    }

    fn ToggleState(&self) -> Result<ToggleState> {
        Ok(if self.window.item(self.id)?.is_on { ToggleState_On } else { ToggleState_Off })
    }
}

impl IValueProvider_Impl for Part_Impl {
    fn SetValue(&self, _: &PCWSTR) -> Result<()> {
        // Fields take what is typed, and nothing else.
        Err(E_INVALIDARG.into())
    }

    fn Value(&self) -> Result<BSTR> {
        Ok(BSTR::from(self.window.item(self.id)?.value.as_str()))
    }

    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(true.into())
    }
}

impl ISelectionItemProvider_Impl for Part_Impl {
    fn Select(&self) -> Result<()> {
        self.press()
    }

    fn AddToSelection(&self) -> Result<()> {
        self.press()
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        Err(E_INVALIDARG.into())
    }

    fn IsSelected(&self) -> Result<BOOL> {
        Ok(self.window.item(self.id)?.is_on.into())
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        Ok(Root(Arc::clone(&self.window)).into())
    }
}
