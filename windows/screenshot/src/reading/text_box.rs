//! The text on the card. It is a control of the system, because people type with the input methods that they know, and
//! expect everything from it that they can do in other programs.

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DeleteObject, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::UI::Controls::RichEdit::{
    CFM_COLOR, CHARFORMAT2W, CHARFORMATW, CHARRANGE, EM_EXGETSEL, EM_EXLIMITTEXT, EM_EXSETSEL, EM_GETLANGOPTIONS,
    EM_GETSELTEXT, EM_REQUESTRESIZE, EM_SETBKGNDCOLOR, EM_SETCHARFORMAT, EM_SETEVENTMASK, EM_SETLANGOPTIONS,
    EM_SETTARGETDEVICE, EM_SETTEXTMODE, EN_MSGFILTER, EN_REQUESTRESIZE, ENM_KEYEVENTS, ENM_REQUESTRESIZE, IMF_UIFONTS,
    MSFTEDIT_CLASS, MSGFILTER, REQRESIZE, SCF_ALL, SCF_DEFAULT, TM_MULTICODEPAGE, TM_MULTILEVELUNDO, TM_PLAINTEXT,
};
use windows::Win32::UI::Controls::{EM_EMPTYUNDOBUFFER, NMHDR, SetWindowTheme};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_TAB};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, GWLP_USERDATA,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, WINDOW_STYLE, WM_CHAR, WM_KEYDOWN, WM_SETFONT, WS_CHILD,
    WS_HSCROLL, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

use super::frame::GROUND;
use super::layout::{Form, PLAIN};
use crate::geometry::Area;
use crate::overlay::placement::pixels;

/// Almost white.
const INK: COLORREF = COLORREF(0xF0_F0_F0);
/// In UTF-16 units. Nobody types more than this into a card.
const LONGEST: isize = 4 << 20;
/// No text is measured any further, in pixels.
const TALL: i32 = 20_000;

#[derive(Debug)]
pub struct TextBox {
    pub window: HWND,
    parent: HWND,
    font: HFONT,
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
    pub fn new(parent: HWND, scale: f32) -> Result<Self> {
        let style = ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_NOHIDESEL | ES_WANTRETURN;
        let style = WS_CHILD | WS_VISIBLE | WS_VSCROLL | WS_HSCROLL | WINDOW_STYLE(style as u32);
        // SAFETY: The library stays for as long as the program, because parts of the system go on using it. The window
        // belongs to this thread.
        let window = unsafe {
            LoadLibraryExW(w!("Msftedit.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let instance = Some(GetModuleHandleW(None)?.into());
            let none = Default::default();
            CreateWindowExW(none, MSFTEDIT_CLASS, w!(""), style, 0, 0, 0, 0, Some(parent), None, instance, None)?
        };
        let text_box = Self { window, parent, font: HFONT::default(), scale };
        // Nobody can paste anything but text, and nothing in a text is taken for a format. This has to come before any
        // text.
        text_box.tell(EM_SETTEXTMODE, (TM_PLAINTEXT.0 | TM_MULTILEVELUNDO.0 | TM_MULTICODEPAGE.0) as usize, 0);
        text_box.tell(EM_EXLIMITTEXT, 0, LONGEST);
        text_box.tell(EM_SETBKGNDCOLOR, 0, GROUND.0 as isize);
        text_box.tell(EM_SETEVENTMASK, 0, (ENM_REQUESTRESIZE | ENM_KEYEVENTS) as isize);
        // Chinese and Japanese characters come in the fonts of the interface, and not in those of old documents.
        let options = text_box.tell(EM_GETLANGOPTIONS, 0, 0);
        text_box.tell(EM_SETLANGOPTIONS, 0, options | IMF_UIFONTS as isize);
        // SAFETY: Only names the look of the scroll bars. Without it they are light.
        let _ = unsafe { SetWindowTheme(window, w!("DarkMode_Explorer"), PCWSTR::null()) };
        Ok(text_box)
    }

    fn tell(&self, message: u32, first: usize, second: isize) -> isize {
        // SAFETY: Every pointer that is sent leads to something that lives longer than the call.
        unsafe { SendMessageW(self.window, message, Some(WPARAM(first)), Some(LPARAM(second))).0 }
    }

    /// Paragraphs are as wide as the card. What is shown as it was on the screen keeps its lines, however long they
    /// are.
    pub fn show(&mut self, text: &str, form: Form) -> Result<()> {
        let (family, points, width) = match form {
            Form::Paragraphs => (w!("Segoe UI"), 13.0, 0),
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
                crTextColor: INK,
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
        // SAFETY: The parent keeps nothing but this number there, which `answer` writes during the call.
        let height = unsafe {
            SetWindowLongPtrW(self.parent, GWLP_USERDATA, 0);
            self.tell(EM_REQUESTRESIZE, 0, 0);
            GetWindowLongPtrW(self.parent, GWLP_USERDATA)
        };
        i32::try_from(height).ok().filter(|&height| height > 0)
    }

    pub fn focus(&self) {
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { SetFocus(Some(self.window)) };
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
/// the text, because that leads to the buttons. With Control it is still a tab.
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
                let (message, key) = (event.msg, event.wParam.0);
                let is_tab = matches!(message, WM_KEYDOWN | WM_CHAR) && key == usize::from(VK_TAB.0);
                LRESULT((is_tab && GetKeyState(VK_CONTROL.0.into()) >= 0).into())
            }
            _ => LRESULT(0),
        }
    }
}
