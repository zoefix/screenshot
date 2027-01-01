//! Recording an area or a screen: the bar with everything that can be in the movie, the frame around the area, and what
//! can be seen in the movie besides the screen itself.
//!
//! The movie is made by `screenshot-recorder.exe`. Of all this nothing is in memory as long as nothing is recorded.

mod bar;
mod changes;
#[cfg(windows)]
mod clicks;
#[cfg(windows)]
mod companions;
#[cfg(windows)]
mod crew;
mod drawing;
mod figures;
#[cfg(windows)]
mod film;
#[cfg(windows)]
mod frame;
mod keys;
#[cfg(windows)]
mod menus;
mod plan;
mod replay;
mod state;
mod workshop;

#[cfg(windows)]
pub use self::{
    bar::Button,
    changes::Change,
    crew::Crew,
    figures::time as length,
    film::{Film, Start, Wish},
    keys::serve,
    menus::{Choice, ask, camera_texts, hide_menu, lines},
    plan::{Target, conversion, remember_camera, replay_job, sounds},
    replay::{Patience, chosen, is_passing},
    state::{Deed, Event, Phase},
    workshop::{Workshop, bring, forgetting, left_behind, remembering},
};

/// Puts a window in front of everything, also of what has come later.
#[cfg(windows)]
fn raise(window: windows::Win32::Foundation::HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos};

    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: Changes only the order, and a window that is gone is an error and nothing else.
    let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
}
