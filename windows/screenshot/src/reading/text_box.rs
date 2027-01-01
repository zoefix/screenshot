//! A text on a card. It is a control of the system, because people type with the input methods that they know, and expect
//! everything from it that they can do in other programs.

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DeleteObject, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::UI::Controls::RichEdit::{
    CFM_COLOR, CHARFORMAT2W, CHARFORMATW, CHARRANGE, EM_EXGETSEL, EM_EXLIMITTEXT, EM_EXSETSEL, EM_GETLANGOPTIONS,
    EM_GETSELTEXT, EM_REQUESTRESIZE, EM_SETBKGNDCOLOR, EM_SETCHARFORMAT, EM_SETEVENTMASK, EM_SETLANGOPTIONS,
    EM_SETSCROLLPOS, EM_SETTARGETDEVICE, EM_SETTEXTMODE, EM_SETUIANAME, EN_MSGFILTER, EN_REQUESTRESIZE, ENM_CHANGE,
    ENM_KEYEVENTS, ENM_REQUESTRESIZE, IMF_UIFONTS, MSFTEDIT_CLASS, MSGFILTER, REQRESIZE, SCF_ALL, SCF_DEFAULT,
    TM_MULTICODEPAGE, TM_MULTILEVELUNDO, TM_PLAINTEXT,
};
use windows::Win32::UI::Controls::{EM_EMPTYUNDOBUFFER, EM_SETREADONLY, NMHDR, SetWindowTheme};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VIRTUAL_KEY, VK_CONTROL, VK_RETURN, VK_SHIFT, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, GWLP_USERDATA,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, SW_HIDE, SW_SHOWNA, SWP_NOACTIVATE,
    SWP_NOZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_STYLE, WM_APP,
    WM_CHAR, WM_KEYDOWN, WM_SETFONT, WS_CHILD, WS_HSCROLL, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

use super::frame::{BLACK, GROUND, WHITE};
use super::layout::{Form, PLAIN};
use crate::contrast::Contrast;
use crate::geometry::{Area, Point};
use crate::overlay::placement::pixels;

/// What a text looks like, and what it is there for. Colors are blue, green and red.
#[derive(Debug, Clone, Copy)]
pub struct Look {
    /// What it lies on.
    pub ground: COLORREF,
    pub ink: COLORREF,
    /// Of paragraphs, in points.
    pub points: f32,
    pub role: Role,
}

/// What a text is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// It stands by itself, and everything can be done with it.
    Page,
    /// Nobody can change it.
    Quote,
    /// Somebody types into it, and the card wants to know about every change. Return does something else there: only
    /// together with Shift it is a new line.
    Draft,
    /// The same with a single line.
    Line,
}

impl Look {
    /// Almost white, on the card itself.
    pub const PLAIN: Self = Self { ground: GROUND, ink: COLORREF(0xF0_F0_F0), points: 13.0, role: Role::Page };

    /// What becomes of it for those who want to have everything told apart.
    fn in_contrast(self) -> Self {
        if Contrast::current() == Contrast::High { Self { ground: BLACK, ink: WHITE, ..self } } else { self }
    }
}

/// What the card gets when somebody has changed a draft.
pub const TYPED: u32 = WM_APP + 1;

/// In UTF-16 units. Nobody types more than this into a card.
const LONGEST: isize = 4 << 20;
/// No text is measured any further, in pixels.
const TALL: i32 = 20_000;

#[derive(Debug)]
pub struct TextBox {
    pub window: HWND,
    parent: HWND,
    font: HFONT,
    look: Look,
    scale: f32,
}

impl Drop for TextBox {
    /// The window has gone with its parent.
    fn drop(&mut self) {
        give_back(self.font);
    }
}

fn give_back(font: HFONT) {
    if !font.is_invalid() {
        // SAFETY: No window has this font any more.
        unsafe {
            let _ = DeleteObject(font.into());
        }
    }
}

impl TextBox {
    /// The window goes with its parent, which has to go first.
    pub fn new(parent: HWND, scale: f32, look: Look) -> Result<Self> {
        let look = look.in_contrast();
        let paragraphs = ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN;
        let (bars, kind) = match look.role {
            Role::Page => (WS_VSCROLL | WS_HSCROLL, paragraphs | ES_AUTOHSCROLL),
            Role::Quote | Role::Draft => (WS_VSCROLL, paragraphs),
            Role::Line => (WINDOW_STYLE(0), ES_AUTOHSCROLL),
        };
        let style = WS_CHILD | WS_VISIBLE | bars | WINDOW_STYLE((kind | ES_NOHIDESEL) as u32);
        // SAFETY: The library stays for as long as the program, because parts of the system go on using it. The window
        // belongs to this thread.
        let window = unsafe {
            LoadLibraryExW(w!("Msftedit.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let instance = Some(GetModuleHandleW(None)?.into());
            let none = Default::default();
            CreateWindowExW(none, MSFTEDIT_CLASS, w!(""), style, 0, 0, 0, 0, Some(parent), None, instance, None)?
        };
        let text_box = Self { window, parent, font: HFONT::default(), look, scale };
        // Nobody can paste anything but text, and nothing in a text is taken for a format. This has to come before any
        // text.
        text_box.tell(EM_SETTEXTMODE, (TM_PLAINTEXT.0 | TM_MULTILEVELUNDO.0 | TM_MULTICODEPAGE.0) as usize, 0);
        text_box.tell(EM_EXLIMITTEXT, 0, LONGEST);
        text_box.tell(EM_SETBKGNDCOLOR, 0, look.ground.0 as isize);
        let is_watched = matches!(look.role, Role::Draft | Role::Line);
        let events = ENM_REQUESTRESIZE | ENM_KEYEVENTS | if is_watched { ENM_CHANGE } else { 0 };
        text_box.tell(EM_SETEVENTMASK, 0, events as isize);
        // Chinese and Japanese characters come in the fonts of the interface, and not in those of old documents.
        let options = text_box.tell(EM_GETLANGOPTIONS, 0, 0);
        text_box.tell(EM_SETLANGOPTIONS, 0, options | IMF_UIFONTS as isize);
        // SAFETY: Only names the look of the scroll bars. Without it they are light.
        let _ = unsafe { SetWindowTheme(window, w!("DarkMode_Explorer"), PCWSTR::null()) };
        if look.role == Role::Quote {
            text_box.tell(EM_SETREADONLY, 1, 0);
        }
        // SAFETY: Nobody else keeps anything with this window, and `answer` reads it.
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, (look.role != Role::Page).into()) };
        Ok(text_box)
    }

    /// What programs call it that read the screen to people. Otherwise it has no name.
    pub fn set_name(&self, name: &str) {
        let name = HSTRING::from(name);
        self.tell(EM_SETUIANAME, 0, name.as_ptr().expose_provenance() as isize);
    }

    fn tell(&self, message: u32, first: usize, second: isize) -> isize {
        // SAFETY: Every pointer that is sent leads to something that lives longer than the call.
        unsafe { SendMessageW(self.window, message, Some(WPARAM(first)), Some(LPARAM(second))).0 }
    }

    /// Paragraphs are as wide as the card. What is shown as it was on the screen keeps its lines, however long they
    /// are.
    pub fn show(&mut self, text: &str, form: Form) -> Result<()> {
        let (family, points, width) = match form {
            Form::Paragraphs => (w!("Segoe UI"), self.look.points, 0),
            Form::AsShown => (w!("Consolas"), PLAIN, 1),
        };
        self.tell(EM_SETTARGETDEVICE, 0, width);
        // SAFETY: The font lives until the control has another one.
        let font = unsafe {
            CreateFontW(
                -pixels(points, self.scale),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                family,
            )
        };
        self.tell(WM_SETFONT, font.0.expose_provenance(), 0);
        give_back(std::mem::replace(&mut self.font, font));
        // Nobody knows for sure that a text which looks like a document with formats is never taken for one.
        let is_document = ["{\\rtf", "{\\urtf", "{urtf"].iter().any(|start| text.starts_with(start));
        let text = if is_document { format!(" {text}") } else { text.to_owned() };
        // SAFETY: The window belongs to this thread.
        unsafe { SetWindowTextW(self.window, &HSTRING::from(text))? };
        let look = CHARFORMAT2W {
            Base: CHARFORMATW {
                cbSize: size_of::<CHARFORMAT2W>() as u32,
                dwMask: CFM_COLOR,
                crTextColor: self.look.ink,
                ..Default::default()
            },
            ..Default::default()
        };
        let look = (&raw const look).expose_provenance() as isize;
        self.tell(EM_SETCHARFORMAT, SCF_DEFAULT as usize, look);
        self.tell(EM_SETCHARFORMAT, SCF_ALL as usize, look);
        self.select(0, 0);
        self.tell(EM_EMPTYUNDOBUFFER, 0, 0);
        Ok(())
    }

    /// On the card, in pixels.
    pub fn move_to(&self, place: Area) {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = SetWindowPos(self.window, None, place.left, place.top, place.width(), place.height(), flags);
        }
    }

    /// How high all of the text is at this width, in pixels. Nothing when the control does not tell.
    pub fn height(&self, width: i32) -> Option<i32> {
        self.move_to(Area { left: 0, top: 0, right: width, bottom: TALL });
        self.height_here()
    }

    /// The same at the width that it has.
    pub fn height_here(&self) -> Option<i32> {
        // SAFETY: The parent keeps nothing but this number there, which `answer` writes during the call.
        let height = unsafe {
            SetWindowLongPtrW(self.parent, GWLP_USERDATA, 0);
            self.tell(EM_REQUESTRESIZE, 0, 0);
            GetWindowLongPtrW(self.parent, GWLP_USERDATA)
        };
        i32::try_from(height).ok().filter(|&height| height > 0)
    }

    /// Where a menu opens that somebody has asked for with a key, on the desktop.
    pub fn corner(&self) -> Point {
        let mut place = RECT::default();
        // SAFETY: The window belongs to this thread, and the place is only filled in.
        let _ = unsafe { GetWindowRect(self.window, &mut place) };
        Point::new(place.left, place.top)
    }

    pub fn focus(&self) {
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { SetFocus(Some(self.window)) };
    }

    /// Whoever types goes on behind the last letter.
    pub fn go_to_end(&self) {
        self.select(i32::MAX, i32::MAX);
    }

    /// There is room for all of the text again, so its beginning must not stay above the edge.
    pub fn scroll_to_top(&self) {
        let corner = POINT::default();
        self.tell(EM_SETSCROLLPOS, 0, (&raw const corner).expose_provenance() as isize);
    }

    pub fn set_visible(&self, is_visible: bool) {
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { ShowWindow(self.window, if is_visible { SW_SHOWNA } else { SW_HIDE }) };
    }

    fn select(&self, from: i32, to: i32) {
        let range = CHARRANGE { cpMin: from, cpMax: to };
        self.tell(EM_EXSETSEL, 0, (&raw const range).expose_provenance() as isize);
    }

    pub fn select_all(&self) {
        self.select(0, -1);
    }

    fn selection(&self) -> (usize, usize) {
        let mut range = CHARRANGE::default();
        self.tell(EM_EXGETSEL, 0, (&raw mut range).expose_provenance() as isize);
        (range.cpMin.max(0) as usize, range.cpMax.max(0) as usize)
    }

    pub fn has_selection(&self) -> bool {
        let (start, end) = self.selection();
        end > start
    }

    pub fn text(&self) -> String {
        // SAFETY: The system gets the length along with the place for the text.
        let units = unsafe {
            let mut units = vec![0; GetWindowTextLengthW(self.window).max(0) as usize + 1];
            let length = GetWindowTextW(self.window, &mut units);
            units.truncate(length.max(0) as usize);
            units
        };
        String::from_utf16_lossy(&units)
    }

    /// What is selected, or everything.
    pub fn chosen(&self) -> String {
        let (whole, (start, end)) = (self.text(), self.selection());
        // The control counts a break as one unit, and the end of the text as well.
        let length = whole.encode_utf16().filter(|&unit| unit != u16::from(b'\n')).count();
        if end <= start || (start == 0 && end >= length) {
            return whole;
        }
        // With room for the zero behind it.
        let mut units = vec![0_u16; end - start + 2];
        let written = self.tell(EM_GETSELTEXT, 0, units.as_mut_ptr().expose_provenance() as isize);
        units.truncate(written.max(0) as usize);
        String::from_utf16_lossy(&units)
    }
}

/// What the parent does when the control tells it something: it remembers how high the text is, and keeps Tab away from
/// the text, because that leads to the buttons. With Control it is still a tab. Return stays away from texts that leave it
/// to the card.
///
/// # Safety
///
/// Has to be called with what the system has sent along with `WM_NOTIFY`.
pub unsafe fn answer(parent: HWND, second: LPARAM) -> LRESULT {
    let header = std::ptr::with_exposed_provenance::<NMHDR>(second.0 as usize);
    // SAFETY: The code says which of the structures it is, and none of them has to be aligned. Everything else only
    // asks, or keeps a number with a window of this thread.
    unsafe {
        match header.read_unaligned().code {
            EN_REQUESTRESIZE => {
                let wanted = header.cast::<REQRESIZE>().read_unaligned().rc;
                SetWindowLongPtrW(parent, GWLP_USERDATA, (wanted.bottom - wanted.top) as isize);
                LRESULT(0)
            }
            EN_MSGFILTER => {
                let event = header.cast::<MSGFILTER>().read_unaligned();
                let (from, message, key) = (event.nmhdr.hwndFrom, event.msg, event.wParam.0);
                let is_up = |key: VIRTUAL_KEY| GetKeyState(key.0.into()) >= 0;
                let is_tab = key == usize::from(VK_TAB.0) && is_up(VK_CONTROL);
                let leaves_return = GetWindowLongPtrW(from, GWLP_USERDATA) != 0;
                let is_return = key == usize::from(VK_RETURN.0) && leaves_return && is_up(VK_SHIFT);
                LRESULT((matches!(message, WM_KEYDOWN | WM_CHAR) && (is_tab || is_return)).into())
            }
            _ => LRESULT(0),
        }
    }
}
