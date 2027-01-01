//! What an input method says while somebody types Chinese, Japanese or Korean. The letters that it is still asking about are
//! drawn here, in the text itself, and it only shows its list of candidates.
//!
//! The system sends these messages to the window directly, so they are kept until the window gets to them in its queue.

use std::cell::RefCell;
use std::collections::VecDeque;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::UI::Input::Ime::{
    CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR, HIMC,
    IACE_DEFAULT, IME_COMPOSITION_STRING, ISC_SHOWUICOMPOSITIONWINDOW, ImmAssociateContext, ImmAssociateContextEx,
    ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext, ImmSetCandidateWindow, ImmSetCompositionWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, WM_IME_CHAR, WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION,
};

use crate::geometry::Area;

/// Longer than anything that somebody types at once.
const LONGEST: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// These letters are decided.
    Letters(String),
    /// These are not yet. `caret` counts bytes.
    Draft { letters: String, caret: usize },
}

thread_local! {
    static SAID: RefCell<VecDeque<Said>> = const { RefCell::new(VecDeque::new()) };
}

/// What was said first and has not been taken yet.
pub fn said() -> Option<Said> {
    SAID.with_borrow_mut(VecDeque::pop_front)
}

/// Takes a message of the system. Returns its answer when nobody else may see it, and whether there is something to take.
pub fn hear(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> Option<(LRESULT, bool)> {
    match message {
        // Otherwise the system would show the letters in a small window of its own.
        WM_IME_SETCONTEXT => {
            let flags = LPARAM(second.0 & !(ISC_SHOWUICOMPOSITIONWINDOW as isize));
            // SAFETY: Passes on what the system has given, without one of its wishes.
            Some((unsafe { DefWindowProcW(window, message, first, flags) }, false))
        }
        WM_IME_STARTCOMPOSITION => Some((LRESULT(0), false)),
        WM_IME_COMPOSITION => {
            let flags = second.0 as u32;
            SAID.with_borrow_mut(|said| {
                if flags & GCS_RESULTSTR.0 != 0
                    && let Some(letters) = read(window, GCS_RESULTSTR)
                {
                    said.push_back(Said::Letters(letters));
                }
                let letters = if flags & GCS_COMPSTR.0 != 0 { read(window, GCS_COMPSTR) } else { None };
                let letters = letters.unwrap_or_default();
                let caret = caret(window, &letters);
                said.push_back(Said::Draft { letters, caret });
            });
            Some((LRESULT(0), true))
        }
        WM_IME_ENDCOMPOSITION => {
            SAID.with_borrow_mut(|said| said.push_back(Said::Draft { letters: String::new(), caret: 0 }));
            Some((LRESULT(0), true))
        }
        // The letters have been taken already.
        WM_IME_CHAR => Some((LRESULT(0), false)),
        _ => None,
    }
}

fn with_context<T>(window: HWND, ask: impl FnOnce(HIMC) -> T) -> Option<T> {
    // SAFETY: The context is given back before this returns.
    unsafe {
        let context = ImmGetContext(window);
        if context.is_invalid() {
            return None;
        }
        let answer = ask(context);
        let _ = ImmReleaseContext(window, context);
        Some(answer)
    }
}

fn read(window: HWND, what: IME_COMPOSITION_STRING) -> Option<String> {
    with_context(window, |context| {
        // SAFETY: The second call gets a buffer of the length that the first one has asked for.
        unsafe {
            let length = usize::try_from(ImmGetCompositionStringW(context, what, None, 0)).ok()?;
            let mut units = vec![0_u16; (length / 2).min(LONGEST)];
            let place = Some(units.as_mut_ptr().cast());
            let length = ImmGetCompositionStringW(context, what, place, units.len() as u32 * 2);
            units.truncate(usize::try_from(length).ok()? / 2);
            Some(String::from_utf16_lossy(&units))
        }
    })?
}

/// Where the caret is in letters that are not decided yet, in bytes.
fn caret(window: HWND, letters: &str) -> usize {
    // SAFETY: Only asks for a number.
    let units = with_context(window, |context| unsafe { ImmGetCompositionStringW(context, GCS_CURSORPOS, None, 0) });
    let units = units.and_then(|units| usize::try_from(units).ok()).unwrap_or(usize::MAX);
    let mut seen = 0;
    let after = letters.char_indices().find(|(_, letter)| {
        let is_after = seen >= units;
        seen += letter.len_utf16();
        is_after
    });
    after.map_or(letters.len(), |(at, _)| at)
}

/// Letters are commands while nobody types, and an input method would keep them.
pub fn is_allowed(window: HWND, is_allowed: bool) {
    // SAFETY: The window belongs to this thread.
    unsafe {
        if is_allowed {
            let _ = ImmAssociateContextEx(window, HIMC::default(), IACE_DEFAULT);
        } else {
            ImmAssociateContext(window, HIMC::default());
            SAID.with_borrow_mut(VecDeque::clear);
        }
    }
}

/// The list of candidates goes next to the caret, and does not cover it.
pub fn place_candidates(window: HWND, caret: Area) {
    let point = POINT { x: caret.left, y: caret.top };
    let area = RECT { left: caret.left, top: caret.top, right: caret.right, bottom: caret.bottom };
    let composition = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: point, rcArea: area };
    let candidates = CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_EXCLUDE, ptCurrentPos: point, rcArea: area };
    with_context(window, |context| {
        // SAFETY: Both structures are complete.
        unsafe {
            let _ = ImmSetCompositionWindow(context, &composition);
            let _ = ImmSetCandidateWindow(context, &candidates);
        }
    });
}
