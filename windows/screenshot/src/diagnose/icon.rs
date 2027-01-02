//! The icon in the notification area, used with a real mouse. Nothing else shows whether the taskbar and the program
//! understand each other.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::UI::Accessibility::{CUIAutomation8, IUIAutomation};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::Shell::{
    NIM_DELETE, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsWindowVisible, RegisterWindowMessageW, SendNotifyMessageW,
};
use windows::core::{BSTR, w};

use super::hand::{click, move_to, press, right_click};
use super::watched::Watched;
use super::{stage, studio};
use crate::geometry::{Area, Point};
use crate::texts;

/// The only one that the program has.
const NUMBER: u32 = 1;
/// Until the taskbar has reacted, which it does with animations.
const MOMENT: Duration = Duration::from_millis(700);

type Done<T = ()> = Result<T, String>;

pub fn check(app: &Watched, pictures: Option<&Path>) -> Done {
    // SAFETY: This thread asks other programs about what they show, and nothing else.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    app.wait("prepared")?;
    use_announcement(app, pictures)?;
    ask_for_menu(app)?;
    press(VK_ESCAPE);
    wait_for_menu(false).map_err(|_| "Escape does not close the menu of the icon")?;
    come_back(app)?;
    let Some(program) = studio::program() else {
        println!("the icon is right, but there are no settings to open next to this program");
        return app.quit();
    };
    let picture = pictures.map(|folder| folder.join("settings from the icon.png"));
    let open = |name: &str, ask: fn() -> Done| {
        studio::open(&program, &format!("the window of the settings {name}"), app, picture.clone(), ask, |_| Ok(()))
    };
    reach(app)?;
    open("after a click on the icon", || {
        click();
        Ok(())
    })?;
    reach(app)?;
    open("after a double click on it", || {
        click();
        sleep(Duration::from_millis(60));
        click();
        Ok(())
    })?;
    // The second half of a double click must not open it once more.
    sleep(MOMENT);
    if studio::is_open(&program) {
        return Err("the settings have come back after a double click on the icon".into());
    }
    ask_for_menu(app)?;
    open("from the menu of the icon", || stage::choose(texts::SETTINGS.get()))?;
    println!("the icon is right");
    app.quit()
}

/// The taskbar has to take what the program has to tell. Windows may still keep it to itself, such as in the first hour of a new
/// user, or while nobody wants to be disturbed.
fn use_announcement(app: &Watched, pictures: Option<&Path>) -> Done {
    app.wait("announced 1").map_err(|problem| format!("the taskbar refuses an announcement: {problem}"))?;
    if !patiently(|| studio::announcement().is_some()) {
        println!("the taskbar has taken an announcement, and Windows does not show it here");
        return Ok(());
    }
    let use_it = || {
        for _ in 0..5 {
            let Some(place) = studio::announcement() else { break };
            move_to(middle(place));
            sleep(MOMENT);
            // It slides in first, and takes no clicks before.
            if studio::announcement() == Some(place) {
                if let Some(folder) = pictures {
                    stage::photograph(place, &folder.join("announcement.png"))?;
                }
                click();
                sleep(MOMENT);
            }
        }
        Ok(())
    };
    if let Some(program) = studio::program() {
        let name = "the window of the updates after a click on an announcement";
        studio::open(&program, name, app, None, use_it, |_| Ok(()))?;
    } else {
        use_it().and_then(|()| app.wait("no-studio"))?;
    }
    // It would lie above the icons behind the arrow.
    if patiently(|| studio::announcement().is_none()) { Ok(()) } else { Err("an announcement stays".into()) }
}

/// Looks for some seconds whether something is as it should be.
fn patiently(mut is_right: impl FnMut() -> bool) -> bool {
    (0..40).any(|_| {
        let is_right = is_right();
        if !is_right {
            sleep(Duration::from_millis(200));
        }
        is_right
    })
}

/// The pointer is on the icon afterwards. Most people have it behind the arrow in the taskbar, which has to be opened first
/// and closes by itself when something else is used.
fn reach(app: &Watched) -> Done {
    for _ in 0..5 {
        let (place, is_hidden) = find(app)?;
        move_to(middle(place));
        sleep(MOMENT);
        // It moves while the others behind the arrow appear or vanish.
        if find(app)? != (place, is_hidden) {
            continue;
        }
        if !is_hidden {
            return Ok(());
        }
        click();
        sleep(MOMENT);
    }
    Err(format!("the taskbar does not show the icon, with a {} in front", stage::class_in_front()))
}

fn middle(place: Area) -> Point {
    place.origin().moved(place.width() / 2, place.height() / 2)
}

/// Where the icon is, or the arrow in front of it, and which of the two that is.
fn find(app: &Watched) -> Done<(Area, bool)> {
    let who = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: app.window()?,
        uID: NUMBER,
        ..Default::default()
    };
    // SAFETY: Only asks.
    unsafe {
        let place = Shell_NotifyIconGetRect(&who);
        let place = place.map_err(|error| format!("the taskbar does not know the icon: {error}"))?;
        let place = Area { left: place.left, top: place.top, right: place.right, bottom: place.bottom };
        // The taskbar does not say which of them it is, but its parts have names.
        let names = || -> windows::core::Result<(BSTR, BSTR)> {
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            let Point { x, y } = middle(place);
            let part = automation.ElementFromPoint(POINT { x, y })?;
            Ok((part.CurrentAutomationId()?, part.CurrentClassName()?))
        };
        // In Windows 11, and in those before it.
        let is_arrow = names().is_ok_and(|(number, class)| number == "SystemTrayIcon" || class == "Button");
        Ok((place, is_arrow))
    }
}

fn ask_for_menu(app: &Watched) -> Done {
    reach(app)?;
    right_click();
    wait_for_menu(true).map_err(|front| format!("the icon has no menu, and a {front} is in front"))
}

fn wait_for_menu(is_there: bool) -> Done {
    for _ in 0..200 {
        // SAFETY: Only asks.
        let found = unsafe { FindWindowW(w!("#32768"), None).is_ok_and(|menu| IsWindowVisible(menu).as_bool()) };
        if found == is_there {
            // It fades in, and takes no clicks before.
            sleep(Duration::from_millis(300));
            return Ok(());
        }
        sleep(Duration::from_millis(10));
    }
    Err(stage::class_in_front())
}

/// The taskbar starts anew now and then, and tells every program, which has to add its icon again.
fn come_back(app: &Watched) -> Done {
    let window = app.window()?;
    let data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: NUMBER,
        ..Default::default()
    };
    // SAFETY: Takes away an icon of the program that is checked, and says to it what the taskbar says to all.
    unsafe {
        if !Shell_NotifyIconW(NIM_DELETE, &data).as_bool() || find(app).is_ok() {
            return Err("the icon cannot be taken away".into());
        }
        let message = RegisterWindowMessageW(w!("TaskbarCreated"));
        SendNotifyMessageW(window, message, WPARAM(0), LPARAM(0)).map_err(|error| error.to_string())?;
    }
    for _ in 0..100 {
        if find(app).is_ok() {
            println!("the icon comes back when the taskbar has started anew");
            return Ok(());
        }
        sleep(Duration::from_millis(50));
    }
    Err("the icon stays away when the taskbar has started anew".into())
}
