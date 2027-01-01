//! Asks a window the way a screen reader does.
#![cfg(windows)]

use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use screenshot_access::{Deed, Item, Place, Role, Scene, Speaker, WANTED, hear, is_wanted};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationTogglePattern,
    ToggleState_On, TreeScope_Children, UIA_ButtonControlTypeId, UIA_InvokePatternId, UIA_TogglePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, MSG, PostMessageW, RegisterClassW,
    SW_SHOWNOACTIVATE, ShowWindow, WM_APP, WM_CLOSE, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WindowFromPoint,
};
use windows::core::w;

const DONE: u32 = WM_APP + 1;
const MOMENT: Duration = Duration::from_secs(10);
const COPY: Place = Place { left: 110, top: 110, right: 140, bottom: 130 };

unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    // SAFETY: Passes on what the system has given.
    hear(window, message, first, second).unwrap_or_else(|| unsafe { DefWindowProcW(window, message, first, second) })
}

fn scene() -> Scene {
    let copy = Item::new(7, Role::Button, "Copy", COPY).with_key("Ctrl+C").with_help("Goes to the clipboard");
    let sound = Item::new(8, Role::Switch, "Sound", Place { left: 150, top: 110, right: 180, bottom: 130 }).on(true);
    let all = Item::new(9, Role::Group, "Everything", Place { left: 100, top: 100, right: 300, bottom: 150 });
    Scene::new(vec![all, copy, sound], Some(9))
}

/// A window of its own thread, and what somebody has done with it.
fn open() -> (isize, Receiver<(u32, Deed)>) {
    let (place, is_open) = mpsc::channel();
    let (tell, deeds) = mpsc::channel();
    thread::spawn(move || {
        // SAFETY: The class and the window belong to this thread, which takes their messages until the window is closed.
        unsafe {
            let class =
                WNDCLASSW { lpfnWndProc: Some(procedure), lpszClassName: w!("AccessTest"), ..Default::default() };
            RegisterClassW(&class);
            let (name, style, more) = (w!("AccessTest"), WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_TOPMOST);
            let window = CreateWindowExW(more, name, name, style, 100, 100, 200, 50, None, None, None, None).unwrap();
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            let speaker = Speaker::new(window, DONE, "Tools");
            // Nobody has asked so far, so this is not worth anything yet.
            speaker.show(|| panic!("nobody wants a scene"));
            place.send(window.0.expose_provenance().cast_signed()).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                match message.message {
                    DONE => {
                        let (id, deed) = (message.wParam.0 as u32, Deed::read(message.lParam).unwrap());
                        if deed == Deed::Look {
                            speaker.show(scene);
                            speaker.say("Ready", "state", false);
                        }
                        tell.send((id, deed)).unwrap();
                    }
                    WM_CLOSE => break,
                    _ => {
                        DispatchMessageW(&message);
                    }
                }
            }
            drop(speaker);
            let _ = DestroyWindow(window);
        }
    });
    (is_open.recv().unwrap(), deeds)
}

/// What is pressed next. The system puts the keyboard there first.
fn pressed(deeds: &Receiver<(u32, Deed)>) -> u32 {
    loop {
        let (id, deed) = deeds.recv_timeout(MOMENT).unwrap();
        if deed == Deed::Press {
            return id;
        }
    }
}

#[test]
fn a_screen_reader_finds_everything() {
    assert!(!is_wanted());
    let (number, deeds) = open();
    let window = HWND(std::ptr::with_exposed_provenance_mut(number.cast_unsigned()));
    // SAFETY: Only asks, as any other program may.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let root = automation.ElementFromHandle(window).unwrap();
        assert_eq!(deeds.recv_timeout(MOMENT).unwrap(), (WANTED, Deed::Look));
        assert_eq!(root.CurrentName().unwrap(), "Tools");

        let all = root.FindAll(TreeScope_Children, &automation.CreateTrueCondition().unwrap()).unwrap();
        let parts: Vec<IUIAutomationElement> =
            (0..all.Length().unwrap()).map(|index| all.GetElement(index).unwrap()).collect();
        let names: Vec<_> = parts.iter().map(|part| part.CurrentName().unwrap()).collect();
        assert_eq!(names, ["Everything", "Copy", "Sound"]);
        let (all, copy, sound) = (&parts[0], &parts[1], &parts[2]);
        assert!(
            all.CurrentHasKeyboardFocus().unwrap().as_bool() && all.CurrentIsKeyboardFocusable().unwrap().as_bool()
        );
        assert!(!copy.CurrentHasKeyboardFocus().unwrap().as_bool());
        assert_eq!(copy.CurrentControlType().unwrap(), UIA_ButtonControlTypeId);
        assert_eq!(copy.CurrentAcceleratorKey().unwrap(), "Ctrl+C");
        assert_eq!(copy.CurrentHelpText().unwrap(), "Goes to the clipboard");
        let place = copy.CurrentBoundingRectangle().unwrap();
        assert_eq!((place.left, place.top, place.right, place.bottom), (COPY.left, COPY.top, COPY.right, COPY.bottom));
        // A test machine may show something of the system in front of everything else.
        let point = POINT { x: 120, y: 120 };
        if WindowFromPoint(point) == window {
            let pointed = automation.ElementFromPoint(point).unwrap();
            assert!(automation.CompareElements(&pointed, copy).unwrap().as_bool());
        }

        let press: IUIAutomationInvokePattern = copy.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
        press.Invoke().unwrap();
        assert_eq!(pressed(&deeds), 7);
        let switch: IUIAutomationTogglePattern = sound.GetCurrentPatternAs(UIA_TogglePatternId).unwrap();
        assert_eq!(switch.CurrentToggleState().unwrap(), ToggleState_On);
        switch.Toggle().unwrap();
        assert_eq!(pressed(&deeds), 8);

        PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
    }
}
