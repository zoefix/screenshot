//! The window over one monitor, with the frozen picture and everything on it.

use std::fmt;

use screenshot_image::ColorNotation;
use windows::UI::Composition::{CompositionDrawingSurface, SpriteVisual};
use windows::Win32::Foundation::{HWND, LPARAM, TRUE, WPARAM};
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::Ime::{HIMC, ImmAssociateContext};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GUI_INMENUMODE, GUI_POPUPMENUMODE, GUITHREADINFO, GetGUIThreadInfo, PostMessageW,
    SW_HIDE, SW_SHOWNA, SetForegroundWindow, ShowWindow, WM_CANCELMODE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, Result};

use super::badge::Badge;
use super::bar::{Bar, Button};
use super::hints::{Hints, Sheet};
use super::loupe::Loupe;
use super::shade::Shade;
use crate::canvas::{Easel, Mist, STEP, Target, vector};
use crate::freeze::Gpu;
use crate::geometry::{Area, Point};
use crate::monitors::Monitor;
use crate::selection::{Place, Selection};
use crate::texts;

/// How far from a handle it can still be grabbed, in points.
const REACH: f32 = 12.0;

/// What is written next to the selection.
#[derive(Debug, Clone, Copy)]
pub struct Words<'a> {
    /// The look that the image will have.
    pub style: &'static str,
    /// The size that somebody is typing.
    pub typed: Option<&'a str>,
    pub notation: ColorNotation,
}

pub struct Curtain {
    pub window: HWND,
    pub monitor: Monitor,
    picture: SpriteVisual,
    shade: Shade,
    badge: Badge,
    bar: Bar,
    loupe: Loupe,
    hints: Hints,
    frozen: Option<Frozen>,
    is_calm: bool,
    // Goes after everything on it, and before the window.
    _target: Target,
}

#[derive(Debug)]
struct Frozen {
    texture: ID3D11Texture2D,
    /// The compositor's copy.
    _surface: CompositionDrawingSurface,
}

impl fmt::Debug for Curtain {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Curtain").field("monitor", &self.monitor).finish_non_exhaustive()
    }
}

impl Curtain {
    /// `class` is a registered window class, `is_calm` whether the user wants things to stay where they are.
    pub fn new(easel: &Easel, monitor: Monitor, class: PCWSTR, accent: [u8; 3], is_calm: bool) -> Result<Self> {
        let title = HSTRING::from(texts::SELECT.get());
        // SAFETY: The window belongs to this thread and is destroyed by `drop`.
        let window = unsafe {
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                class,
                &title,
                WS_POPUP,
                monitor.place.left,
                monitor.place.top,
                monitor.place.width(),
                monitor.place.height(),
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            let yes = TRUE;
            let size = size_of_val(&yes) as u32;
            let _ = DwmSetWindowAttribute(window, DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const yes).cast(), size);
            // Letters are commands here. An input method would keep them to write Chinese or Japanese.
            ImmAssociateContext(window, HIMC::default());
            window
        };
        let target = easel.target(window)?;
        let (root, bounds, scale) = (&target.root, monitor.bounds(), monitor.scale);
        let picture = easel.sprite(root)?;
        picture.SetRelativeSizeAdjustment(vector(1.0, 1.0))?;
        let shade = Shade::new(easel, root, bounds, scale)?;
        let badge = Badge::new(easel, root, scale)?;
        let bar = Bar::new(easel, root, scale, accent)?;
        let loupe = Loupe::new(easel, root, scale)?;
        let hints = Hints::new(easel, root, scale)?;
        let frozen = None;
        Ok(Self { window, monitor, picture, shade, badge, bar, loupe, hints, frozen, is_calm, _target: target })
    }

    pub fn is_shown(&self) -> bool {
        self.frozen.is_some()
    }

    /// Shows the picture.
    pub fn reveal(&mut self, easel: &Easel, texture: ID3D11Texture2D) -> Result<()> {
        let surface = easel.hand_over(&texture)?;
        self.picture.SetBrush(&easel.brush(&surface)?)?;
        self.loupe.look_at(easel, &surface)?;
        self.frozen = Some(Frozen { texture, _surface: surface });
        self.shade.fall(easel, self.is_calm)?;
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOWNA);
        }
        Ok(())
    }

    /// Returns whether the system has allowed it. That is so while this program is the one that got the last input, and no
    /// menu is open.
    pub fn take_keyboard(&self) -> bool {
        // SAFETY: The window belongs to this thread.
        let is_taken = unsafe { SetForegroundWindow(self.window).as_bool() };
        if !is_taken {
            close_menu();
        }
        is_taken
    }

    /// Makes the glass look like glass. That takes some milliseconds, for which the picture does not have to wait.
    pub fn frost(&mut self, easel: &Easel) -> Result<()> {
        let Some(frozen) = &self.frozen else { return Ok(()) };
        let size = self.monitor.size();
        let mist = easel.gpu.read(&frozen.texture, self.monitor.bounds(), |stride, rows| {
            Mist::new(rows, stride, size.width as usize, size.height as usize)
        })?;
        let surface = easel.upload(&mist.pixels, mist.size)?;
        // Each piece of glass shows another part of it.
        let brush = || -> Result<_> {
            let brush = easel.brush(&surface)?;
            brush.SetScale(vector(STEP as f32, STEP as f32))?;
            Ok(brush)
        };
        self.badge.lie_on(Some(&brush()?))?;
        self.hints.lie_on(Some(&brush()?))?;
        self.bar.lie_on([brush()?, brush()?, brush()?, brush()?])
    }

    /// Tells about the keys, or takes that away.
    pub fn explain(&mut self, easel: &Easel, sheet: Option<Sheet>) -> Result<()> {
        self.hints.show(easel, sheet, self.monitor.work)
    }

    /// Shows what is selected. `pointer` is where the pointer is, if it is on this monitor.
    pub fn update(
        &mut self,
        easel: &Easel,
        selection: &Selection,
        pointer: Option<Point>,
        words: Words<'_>,
    ) -> Result<()> {
        let is_chosen = selection.is_chosen();
        match selection.area().filter(|area| !area.is_empty()) {
            None => {
                self.shade.leave(selection.candidate())?;
                self.badge.hide()?;
                self.bar.hide()?;
            }
            Some(area) => {
                self.shade.frame(easel, area, is_chosen)?;
                let style = is_chosen.then_some(words.style);
                self.badge.show(easel, area, style, words.typed, self.monitor.bounds())?;
                if is_chosen {
                    self.bar.show(easel, area, self.badge.place, self.monitor.work, self.is_calm)?;
                } else {
                    self.bar.hide()?;
                }
            }
        }
        match pointer {
            Some(at) if !is_chosen && !selection.is_moving() => match self.color(easel, at) {
                Some([red, green, blue]) => {
                    let name = words.notation.format(red, green, blue);
                    self.loupe.show(easel, at, [red, green, blue], &name, self.monitor.bounds())
                }
                None => self.loupe.hide(),
            },
            _ => self.loupe.hide(),
        }
    }

    /// Red, green and blue of a pixel of the picture.
    pub fn color(&self, easel: &Easel, at: Point) -> Option<[u8; 3]> {
        let texture = &self.frozen.as_ref()?.texture;
        let pixel = Area { left: at.x, top: at.y, right: at.x + 1, bottom: at.y + 1 };
        easel.gpu.read(texture, pixel, |_, bytes| [bytes[2], bytes[1], bytes[0]]).ok()
    }

    /// The picture that is shown, as long as there is one.
    pub fn frozen(&self) -> Option<&ID3D11Texture2D> {
        self.frozen.as_ref().map(|frozen| &frozen.texture)
    }

    pub fn place(&self, selection: &Selection, at: Point) -> Place {
        let inset = selection.area().map_or(0, |area| self.shade.inset(area));
        selection.place(at, (REACH * self.monitor.scale).round() as i32, inset)
    }

    pub fn button_at(&self, at: Point) -> Option<Button> {
        self.bar.button_at(at)
    }

    pub fn is_on_bar(&self, at: Point) -> bool {
        self.bar.contains(at)
    }

    pub fn hover(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        self.bar.hover(easel, button)
    }

    /// Takes everything away and gives the memory back.
    pub fn hide(&mut self) -> Result<()> {
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = ShowWindow(self.window, SW_HIDE);
        }
        self.frozen = None;
        self.picture.SetBrush(None)?;
        self.loupe.clear()?;
        self.badge.clear()?;
        self.bar.clear()?;
        self.hints.clear()?;
        self.shade.clear()
    }
}

/// Asks the program in front to close its menu, if it has one open. The frozen picture shows it already, and until it is closed
/// the system gives the keyboard to nobody. Return would choose something in a menu that nobody can see.
fn close_menu() {
    let mut about = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: The structure has the size it says. The message has no data, and nobody waits for the answer.
    unsafe {
        let is_known = GetGUIThreadInfo(0, &mut about).is_ok();
        if is_known && (about.flags & (GUI_INMENUMODE | GUI_POPUPMENUMODE)).0 != 0 {
            let _ = PostMessageW(Some(about.hwndMenuOwner), WM_CANCELMODE, WPARAM(0), LPARAM(0));
        }
    }
}

/// The pixels of an area in a picture of a monitor, without gaps between the rows.
pub fn pixels(gpu: &Gpu, picture: &ID3D11Texture2D, area: Area) -> Option<Vec<u8>> {
    let row = area.width() as usize * 4;
    let copy = |stride: usize, rows: &[u8]| {
        let mut pixels = Vec::with_capacity(row * area.height() as usize);
        rows.chunks(stride).for_each(|line| pixels.extend_from_slice(&line[..row]));
        // A screen has no holes, whatever the system says.
        pixels.iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = 255);
        pixels
    };
    gpu.read(picture, area, copy).ok()
}

impl Drop for Curtain {
    fn drop(&mut self) {
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
