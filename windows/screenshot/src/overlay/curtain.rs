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
use windows_numerics::Vector3;

use screenshot_marks::{Controller, Typing};

use super::badge::Badge;
use super::bar::{Bar, Button, Tools};
use super::glass::Glass;
use super::hints::{Hints, Sheet};
use super::loupe::Loupe;
use super::marks::Marks;
use super::palette::{Palette, Pick};
use super::placement;
use super::ruler::{Ruler, TOLERANCE};
use super::shade::Shade;
use crate::access::Voice;
use crate::canvas::{Easel, Font, Mist, STEP, Target, Weight, vector, white};
use crate::contrast::Contrast;
use crate::freeze::Gpu;
use crate::geometry::{Area, Point, Size};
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
    /// Something happens as soon as an area is selected, so there is nothing to choose from.
    pub has_bar: bool,
    /// The ruler takes the place of the magnifier.
    pub is_measuring: bool,
}

/// What is drawn on the selection.
#[derive(Debug, Default)]
pub struct Drawn<'a> {
    pub controller: Option<&'a mut Controller>,
    /// The text that has the keyboard.
    pub typing: Option<&'a Typing>,
    /// A click takes a color from the screen.
    pub is_picking: bool,
}

pub struct Curtain {
    pub window: HWND,
    pub monitor: Monitor,
    picture: SpriteVisual,
    shade: Shade,
    pub(super) badge: Badge,
    pub(super) bar: Bar,
    pub(super) palette: Palette,
    /// A few words next to the bar, or at the bottom of the screen.
    message: Glass,
    /// What it says and where it is, as long as it can be seen.
    pub(super) said: Option<(String, Area)>,
    loupe: Loupe,
    ruler: Ruler,
    hints: Hints,
    /// What is read next to the pointer: a color, or how far it goes on.
    pub readout: Option<String>,
    /// Only there when somebody has drawn something.
    marks: Option<Marks>,
    /// The other areas of the same capture, which stay bright.
    others: Vec<SpriteVisual>,
    frozen: Option<Frozen>,
    accent: [u8; 3],
    is_calm: bool,
    // Goes before the window.
    pub(super) voice: Voice,
    // Goes after everything on it, and before the window.
    target: Target,
}

#[derive(Debug)]
struct Frozen {
    texture: ID3D11Texture2D,
    /// The compositor's copy.
    surface: CompositionDrawingSurface,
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
        let palette = Palette::new(easel, root, scale)?;
        let message = Glass::new(easel, root, scale)?;
        let loupe = Loupe::new(easel, root, scale)?;
        let ruler = Ruler::new(easel, root, scale)?;
        let hints = Hints::new(easel, root, scale)?;
        Ok(Self {
            window,
            monitor,
            picture,
            shade,
            badge,
            bar,
            palette,
            message,
            said: None,
            loupe,
            ruler,
            hints,
            readout: None,
            marks: None,
            others: Vec::new(),
            frozen: None,
            accent,
            is_calm,
            voice: Voice::new(window, texts::SELECT.get()),
            target,
        })
    }

    pub fn is_shown(&self) -> bool {
        self.frozen.is_some()
    }

    /// Shows the picture.
    pub fn reveal(&mut self, easel: &Easel, texture: ID3D11Texture2D) -> Result<()> {
        let surface = easel.hand_over(&texture)?;
        self.picture.SetBrush(&easel.brush(&surface)?)?;
        self.loupe.look_at(easel, &surface)?;
        self.frozen = Some(Frozen { texture, surface });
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
        let Some(frozen) = self.frozen.as_ref().filter(|_| Contrast::current() == Contrast::Usual) else {
            return Ok(());
        };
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
        self.message.lie_on(Some(&brush()?))?;
        self.palette.lie_on([brush()?, brush()?])?;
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
        drawn: Drawn<'_>,
    ) -> Result<()> {
        let is_chosen = selection.is_chosen();
        let Drawn { mut controller, typing, is_picking } = drawn;
        match selection.area().filter(|area| !area.is_empty()) {
            None => {
                self.shade.leave(selection.candidate())?;
                self.badge.hide()?;
                self.bar.hide()?;
                self.palette.hide()?;
            }
            Some(area) => {
                self.shade.frame(easel, area, is_chosen)?;
                let style = is_chosen.then_some(words.style);
                self.badge.show(easel, area, style, words.typed, self.monitor.bounds())?;
                if let (Some(marks), Some(controller)) = (&mut self.marks, &mut controller) {
                    marks.update(easel, controller, typing, area)?;
                }
                if is_chosen && words.has_bar {
                    let controller = controller.as_deref();
                    let tools = Tools {
                        chosen: controller.and_then(Controller::tool),
                        color: controller.and_then(Controller::style).map(|style| style.color),
                        can_undo: controller.is_some_and(|controller| controller.document.can_undo()),
                        is_picking,
                    };
                    let (visible, badge) = (self.monitor.work, self.badge.place);
                    self.bar.show(easel, area, badge, visible, tools, self.is_calm)?;
                    let bar = self.bar.place;
                    self.palette.show(easel, controller, bar, bar.top >= area.bottom, visible)?;
                } else {
                    self.bar.hide()?;
                    self.palette.hide()?;
                }
            }
        }
        self.readout = match pointer {
            Some(at) if words.is_measuring => {
                self.loupe.hide()?;
                self.measure(easel, at)?
            }
            Some(at) if (!is_chosen || is_picking) && !selection.is_moving() => match self.color(easel, at) {
                Some([red, green, blue]) => {
                    let name = words.notation.format(red, green, blue);
                    self.loupe.show(easel, at, [red, green, blue], &name, self.monitor.bounds())?;
                    Some(name)
                }
                None => self.loupe.hide().map(|()| None)?,
            },
            _ => self.loupe.hide().map(|()| None)?,
        };
        if words.is_measuring { Ok(()) } else { self.ruler.hide() }
    }

    /// How far the color of a pixel goes on in every direction, such as `120 × 48`.
    pub fn measure(&mut self, easel: &Easel, at: Point) -> Result<Option<String>> {
        let Some(frozen) = &self.frozen else { return Ok(None) };
        let (bounds, size) = (self.monitor.bounds(), self.monitor.size());
        let reach = easel.gpu.read(&frozen.texture, bounds, |stride, rows| {
            let image = screenshot_image::Image::new(rows, size.width as usize, size.height as usize, stride).ok()?;
            screenshot_image::reach_at(&image, at.x as usize, at.y as usize, TOLERANCE)
        })?;
        let Some(reach) = reach else { return Ok(None) };
        self.ruler.show(easel, at, &reach, bounds).map(Some)
    }

    // MARK: Marks

    /// From now on something can be drawn on the picture.
    pub fn prepare_marks(&mut self, easel: &Easel) -> Result<()> {
        let Some(frozen) = self.frozen.as_ref().filter(|_| self.marks.is_none()) else { return Ok(()) };
        let (size, scale) = (self.monitor.size(), self.monitor.scale);
        let (root, texture) = (&self.target.root, frozen.texture.clone());
        self.marks = Some(Marks::new(easel, root, &self.picture, texture, size, scale, self.accent)?);
        Ok(())
    }

    pub fn marks(&self) -> Option<&Marks> {
        self.marks.as_ref()
    }

    /// Areas that are captured as well stay as bright as the one that is being changed.
    pub fn show_others(&mut self, easel: &Easel, areas: &[Area]) -> Result<()> {
        let Some(frozen) = &self.frozen else { return Ok(()) };
        for old in self.others.drain(..) {
            self.target.root.Children()?.Remove(&old)?;
        }
        let bright = easel.color([255; 3], 0.9)?;
        let line = placement::pixels(1.0, self.monitor.scale).max(1);
        let sprite = |area: Area| -> Result<SpriteVisual> {
            let sprite = easel.compositor.CreateSpriteVisual()?;
            sprite.SetOffset(Vector3 { x: area.left as f32, y: area.top as f32, z: 0.0 })?;
            sprite.SetSize(vector(area.width() as f32, area.height() as f32))?;
            Ok(sprite)
        };
        for &area in areas {
            // Below the bar and everything else that can be clicked.
            let frame = sprite(area.grown(line))?;
            frame.SetBrush(&bright)?;
            self.shade.put_above(&self.target.root, &frame)?;
            let picture = sprite(area)?;
            let brush = easel.brush(&frozen.surface)?;
            brush.SetOffset(vector(-area.left as f32, -area.top as f32))?;
            picture.SetBrush(&brush)?;
            self.target.root.Children()?.InsertAbove(&picture, &frame)?;
            self.others.extend([frame, picture]);
        }
        Ok(())
    }

    /// Says something next to the bar, or at the bottom of the screen as long as there is none. Nothing takes it away.
    pub fn say(&mut self, easel: &Easel, words: Option<(&str, &str)>) -> Result<()> {
        const TEXT: Font = Font::Words(12.5, Weight::Strong);
        const HEIGHT: f32 = 30.0;
        self.said = None;
        let Some((words, key)) = words else { return self.message.show(false) };
        let scale = self.monitor.scale;
        let width = easel.letters.lay_out(words, TEXT)?.1;
        let key_width = if key.is_empty() { 0.0 } else { easel.letters.lay_out(key, TEXT)?.1 + 10.0 };
        let size = Size {
            width: placement::pixels(28.0 + width + key_width, scale),
            height: placement::pixels(HEIGHT, scale),
        };
        self.message.draw(easel, size, HEIGHT / 2.0, |pen| {
            pen.write(key, TEXT, 14.0, HEIGHT / 2.0, white(0.62))?;
            pen.write(words, TEXT, 14.0 + key_width, HEIGHT / 2.0, white(1.0)).map(|_| ())
        })?;
        let visible = self.monitor.work.grown(-placement::pixels(12.0, scale));
        let gap = placement::pixels(12.0, scale);
        let place = if self.bar.is_shown() {
            let bar = self.bar.place;
            let tools = if self.palette.place.is_empty() { bar } else { around(bar, self.palette.place) };
            let below = tools.bottom + gap;
            let y = if below + size.height <= visible.bottom { below } else { tools.top - gap - size.height };
            Point::new(bar.left + (bar.width() - size.width) / 2, y)
        } else {
            let middle = self.monitor.work.left + self.monitor.work.width() / 2;
            Point::new(middle - size.width / 2, visible.bottom - size.height - placement::pixels(36.0, scale))
        };
        let place = Point::new(place.x.min(visible.right - size.width).max(visible.left), place.y);
        self.said = Some((words.to_owned(), Area::new(place, size)));
        self.message.move_to(place)?;
        self.message.show(true)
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
        self.bar.contains(at) || self.palette.contains(at)
    }

    /// What a click on the options means.
    pub fn pick_at(&self, at: Point) -> Option<Pick> {
        self.palette.pick_at(at)
    }

    /// The same for the one with this number.
    pub fn pick(&self, choice: usize) -> Option<Pick> {
        self.palette.pick(choice)
    }

    pub fn hover(&mut self, easel: &Easel, at: Point) -> Result<()> {
        self.palette.hover(easel, at)?;
        self.bar.hover(easel, self.bar.button_at(at))
    }

    /// Takes everything away and gives the memory back.
    pub fn hide(&mut self) -> Result<()> {
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = ShowWindow(self.window, SW_HIDE);
        }
        self.marks = None;
        (self.said, self.readout) = (None, None);
        for other in self.others.drain(..) {
            self.target.root.Children()?.Remove(&other)?;
        }
        self.frozen = None;
        self.picture.SetBrush(None)?;
        self.loupe.clear()?;
        self.ruler.clear()?;
        self.badge.clear()?;
        self.bar.clear()?;
        self.palette.clear()?;
        self.message.clear()?;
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

fn around(one: Area, other: Area) -> Area {
    Area {
        left: one.left.min(other.left),
        top: one.top.min(other.top),
        right: one.right.max(other.right),
        bottom: one.bottom.max(other.bottom),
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
        self.voice.end();
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
