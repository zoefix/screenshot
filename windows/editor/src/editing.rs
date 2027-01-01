//! One window of the editor: takes what the window asks for, and says what there is to show.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use screenshot_marks::{Command, EXTRA, Effect, Measure, Styles, TOOLBAR, Typing};
use screenshot_model::{MarkArea, MarkCommand, MarkDocument};
use screenshot_output::{OutputLook, Shot, Style, Surroundings};
use screenshot_settings::{OutputStyle, Settings};
use screenshot_store::{History, HistoryEntry};
use windows::core::Result;

use crate::area::Keys;
use crate::canvas::{Canvas, Scene};
use crate::layout::{Around, Layout, Spot};
use crate::session::{Pointer, Session};
use crate::state::{CropState, Request, State, TypingState, alignment_of, name_of, options_of};
use crate::stored::{Change, Saver, open};

/// How near a handle the pointer has to be, in lengths of the window.
const REACH: f64 = 9.0;

pub struct Editing {
    pub canvas: Canvas,
    session: Session,
    original: Arc<Shot>,
    entry: HistoryEntry,
    saver: Saver,
    style: Option<Style>,
    look: OutputLook,
    look_version: u32,
    /// The picture behind the image, and the file that it comes from.
    backdrop: Option<(std::path::PathBuf, Option<Shot>)>,
    zoom: Option<f64>,
    offset: (f64, f64),
    is_settled: bool,
    accent: [u8; 3],
    typing: Option<(u64, String)>,
    pointer: Option<Pointer>,
    covered: Option<usize>,
    /// What is in the image, as it was kept last, and how often that has changed.
    marks: Option<String>,
    version: u64,
}

impl fmt::Debug for Editing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Editing").field("capture", &self.entry.id).finish_non_exhaustive()
    }
}

impl Editing {
    /// Opens a capture of the history in `folder`. Nothing when it is gone or broken. `styles` is how the tools were used
    /// last.
    pub fn open(folder: &Path, id: &str, styles: &str) -> Option<Self> {
        let history = History::new(folder);
        let entry = history.entry(id)?;
        let original = open(&history, &entry)?;
        let marks = history.marks(id);
        // They may cover something, and without them everybody would see it.
        if entry.has_marks && !marks.as_deref().is_some_and(can_be_read) {
            return None;
        }
        let session = Session::new(original.clone(), marks.as_deref(), Styles::from_text(styles));
        Some(Self {
            canvas: Canvas::new().ok()?,
            marks: session.marks(),
            session,
            original: Arc::new(original),
            entry,
            saver: Saver::new(history),
            style: None,
            look: OutputLook::default(),
            look_version: 0,
            backdrop: None,
            zoom: None,
            offset: (0.0, 0.0),
            is_settled: true,
            accent: [0x00, 0x78, 0xD4],
            typing: None,
            pointer: None,
            covered: None,
            version: 0,
        })
    }

    pub fn saver(&self) -> Saver {
        self.saver.clone()
    }

    pub fn entry(&self) -> &HistoryEntry {
        &self.entry
    }

    /// How the tools were used last, for the settings.
    pub fn styles(&self) -> String {
        self.session.controller.styles().to_text()
    }

    fn layout(&self) -> Layout {
        let area = self.session.shown_area();
        let around = if self.session.crop().is_some() {
            Around::default()
        } else {
            let scale = self.original.scale;
            let size = ((area.width * scale).round() as usize, (area.height * scale).round() as usize);
            let stops = self.look.stops();
            let padding = self.look.around(&stops, size, scale, self.session.is_shaped()).padding;
            let side = |pixels: f64| pixels / scale;
            Around {
                left: side(padding.left),
                top: side(padding.top),
                right: side(padding.right),
                bottom: side(padding.bottom),
            }
        };
        Layout::new(self.canvas.room(), area, around, self.zoom, self.offset)
    }

    /// Shows everything as it is now.
    pub fn draw(&mut self) -> Result<()> {
        let layout = self.layout();
        self.offset = layout.offset;
        let draft = self.typing.as_ref().map(|(id, _)| screenshot_painter::Draft { id: *id, text: String::new() });
        let backdrop = self.backdrop.as_ref().and_then(|(_, picture)| picture.as_ref());
        let scene = Scene {
            layout,
            look: &self.look,
            backdrop,
            look_version: self.look_version,
            draft,
            accent: self.accent,
            is_settled: self.is_settled,
        };
        self.canvas.draw(&mut self.session, &scene)
    }

    /// Does what the window asks for, and says how everything is then.
    pub fn answer(&mut self, request: Request) -> State {
        (self.pointer, self.covered) = (None, None);
        let effect = self.perform(request);
        if let Some(id) = effect.types {
            let text = self.session.controller.document.text(id).unwrap_or_default();
            self.typing = Some((id, text.clone()));
            self.session.controller.typed(&text, &self.canvas);
        }
        if !self.session.controller.is_pressed() && self.typing.is_none() {
            self.save();
        }
        self.state()
    }

    fn perform(&mut self, request: Request) -> Effect {
        let scale = self.original.scale;
        let done = |effect: Option<Effect>| effect.unwrap_or_default();
        match request {
            Request::State => {
                if self.saver.has_failed() {
                    self.session.give_back_changes();
                }
                Effect::default()
            }
            Request::Look { settings, style, backdrops, wallpaper } => {
                self.follow(&settings, style, &backdrops, wallpaper);
                Effect::default()
            }
            Request::Accent { color } => {
                let [_, red, green, blue] = color.to_be_bytes();
                self.accent = [red, green, blue];
                Effect::default()
            }
            Request::View { zoom, x, y } => {
                (self.zoom, self.offset, self.is_settled) = (zoom, (x, y), true);
                Effect::default()
            }
            Request::Zoom { zoom, x, y, is_settled } => {
                let point = self.layout().point(x, y);
                (self.zoom, self.is_settled) = (Some(zoom), is_settled);
                self.offset = self.layout().offset_for(point, x, y);
                Effect::default()
            }
            Request::Press { x, y, clicks } => {
                let (at, reach) = (self.layout().point(x, y), REACH / self.layout().zoom);
                self.session.press(at, clicks, reach)
            }
            Request::Drag { x, y, keeps_shape, is_centered } => {
                let at = self.layout().point(x, y);
                self.session.drag(at, Keys { keeps_shape, is_centered })
            }
            Request::Release => self.session.release(&self.canvas),
            Request::Point { x, y } => {
                let layout = self.layout();
                self.pointer = Some(self.session.pointer(layout.point(x, y), REACH / layout.zoom));
                Effect::default()
            }
            Request::Cover { places } => {
                let before = self.session.controller.document.marks().len();
                let effect = self.session.cover(&places);
                // Not everything that somebody finds has room in a document.
                let after = self.session.controller.document.marks().len();
                self.covered = Some(after.saturating_sub(before));
                effect
            }
            Request::Tool { tool } => {
                let all = TOOLBAR.into_iter().chain(EXTRA);
                let tool = all.into_iter().find(|&known| name_of(known) == tool);
                self.session.controller.choose(tool);
                Effect::default()
            }
            Request::Choose { option, choice } => {
                let all = self.session.controller.options();
                let wanted = all.iter().find(|known| known.id == option);
                let Some(wanted) = wanted.and_then(|known| known.choices.iter().find(|one| one.id == choice)) else {
                    return Effect::default();
                };
                let (wanted, canvas) = (wanted.clone(), &self.canvas);
                self.session.change(|controller| controller.restyle(|style| wanted.apply(style), canvas))
            }
            Request::Color { color } => self.color(color),
            Request::Pick { x, y } => {
                let at = self.layout().point(x, y);
                let picture = self.session.picture();
                let (left, top) = ((at.x * scale).floor(), (at.y * scale).floor());
                let is_inside =
                    left >= 0.0 && top >= 0.0 && left < f64::from(picture.width) && top < f64::from(picture.height);
                if !is_inside {
                    return Effect::default();
                }
                let start = (top as usize * picture.width as usize + left as usize) * 4;
                let [blue, green, red, _] = picture.pixels[start..start + 4] else { return Effect::default() };
                self.color(u32::from_be_bytes([0, red, green, blue]))
            }
            Request::Undo => done(self.session.perform(Command::Undo, &self.canvas)),
            Request::Redo => done(self.session.perform(Command::Redo, &self.canvas)),
            Request::Delete => done(self.session.perform(Command::Delete, &self.canvas)),
            Request::Duplicate => done(self.session.perform(Command::Duplicate, &self.canvas)),
            Request::Deselect => done(self.session.perform(Command::Deselect, &self.canvas)),
            Request::Walk { is_forward } => done(self.session.perform(Command::Walk { is_forward }, &self.canvas)),
            Request::Place => done(self.session.perform(Command::Place, &self.canvas)),
            Request::Move { dx, dy } if self.session.crop().is_some() => {
                self.session.adjust_crop(dx, dy, false);
                Effect::default()
            }
            Request::Resize { dx, dy } if self.session.crop().is_some() => {
                self.session.adjust_crop(dx, dy, true);
                Effect::default()
            }
            Request::Move { dx, dy } => {
                done(self.session.perform(Command::Move { dx: dx / scale, dy: dy / scale }, &self.canvas))
            }
            Request::Resize { dx, dy } => {
                done(self.session.perform(Command::Resize { dx: dx / scale, dy: dy / scale }, &self.canvas))
            }
            Request::Type { text } => {
                // The same letters as everywhere else, whatever the field in the window lets through.
                let text = Typing::new(&text).text().to_owned();
                self.session.controller.typed(&text, &self.canvas);
                if let Some((_, letters)) = &mut self.typing {
                    *letters = text;
                }
                Effect::default()
            }
            Request::EndTyping { text } => {
                let text = Typing::new(&text).text().to_owned();
                self.typing = None;
                let canvas = &self.canvas;
                self.session.change(|controller| controller.finish_typing(&text, canvas))
            }
            Request::Rotate => {
                self.session.rotate();
                Effect::default()
            }
            Request::Flip => {
                self.session.flip();
                Effect::default()
            }
            Request::BeginCrop => {
                (self.zoom, self.offset) = (None, (0.0, 0.0));
                self.session.begin_cropping();
                Effect::default()
            }
            Request::Ratio { ratio } => {
                self.session.choose_ratio(ratio);
                Effect::default()
            }
            Request::ResetCrop => {
                self.session.reset_crop();
                Effect::default()
            }
            Request::EndCrop { applies } => {
                self.session.end_cropping(applies);
                Effect::default()
            }
        }
    }

    fn color(&mut self, color: u32) -> Effect {
        let canvas = &self.canvas;
        self.session.change(|controller| controller.restyle(|style| style.color = color & 0xFF_FFFF, canvas))
    }

    fn follow(
        &mut self,
        values: &serde_json::Map<String, serde_json::Value>,
        style: OutputStyle,
        backdrops: &Path,
        wallpaper: Option<std::path::PathBuf>,
    ) {
        let mut settings = Settings::default();
        for (name, value) in values {
            // One that this program does not know changes nothing.
            let _ = settings.change(name, Some(value));
        }
        let surroundings = Surroundings { backdrops: backdrops.to_owned(), wallpaper, ..Surroundings::default() };
        let new = Style::new(&settings, &surroundings, Some(style));
        if self.style.as_ref() == Some(&new) {
            return;
        }
        let is_first = self.style.is_none();
        self.look = new.look().clone();
        self.look_version += 1;
        let file = new.picture().cloned();
        if file.as_ref() != self.backdrop.as_ref().map(|(file, _)| file) {
            // Only the encoder opens pictures, and it makes them small enough for the screen.
            self.backdrop = file.map(|file| {
                let foreign = screenshot_output::Foreign::File(file.clone());
                (file, screenshot_output::open_picture(foreign).ok())
            });
        }
        self.style = Some(new);
        let name = settings_name(style);
        if self.entry.style != name {
            self.entry.style = name.to_owned();
        }
        if !is_first {
            self.session.give_back_changes();
        }
    }

    fn save(&mut self) {
        let Some(style) = self.style.clone() else { return };
        if !self.session.take_changes() {
            return;
        }
        let marks = self.session.marks();
        if self.marks != marks {
            self.marks.clone_from(&marks);
            self.version += 1;
        }
        self.entry.has_marks = marks.is_some();
        self.saver.save(Change {
            entry: self.entry.clone(),
            original: Arc::clone(&self.original),
            marks,
            document: self.session.controller.document.to_json(),
            style,
        });
    }

    fn state(&self) -> State {
        let (controller, layout) = (&self.session.controller, self.layout());
        let scale = self.original.scale;
        let crop = self.session.crop().map(|crop| {
            let area = crop.area();
            let side = |length: f64| (length * scale).round() as u32;
            CropState { ratio: crop.ratio, width: side(area.width), height: side(area.height) }
        });
        let (width, height) = self.session.pixels();
        State {
            tool: controller.tool().map(name_of),
            styled_tool: controller.styled_tool().map(name_of),
            color: controller.style().map(|style| style.color),
            options: options_of(controller),
            has_selection: controller.document.selection().is_some(),
            selection: controller.document.selection().map(|selection| selection.id),
            can_undo: controller.document.can_undo(),
            can_redo: controller.document.can_redo(),
            crop,
            width,
            height,
            zoom: layout.zoom,
            is_fitted: self.zoom.is_none(),
            extent: layout.extent,
            offset: layout.offset,
            content: layout.content,
            typing: self.typing_state(&layout),
            pointer: self.pointer.map(pointer_name),
            version: self.version,
            covered: self.covered,
            is_unsaved: self.saver.has_failed(),
        }
    }

    fn typing_state(&self, layout: &Layout) -> Option<TypingState> {
        let (id, text) = self.typing.as_ref()?;
        let document = &self.session.controller.document;
        let marks = document.marks();
        let written = marks.iter().filter(|mark| mark.id == *id).flat_map(|mark| &mark.commands).find_map(|command| {
            let MarkCommand::Text { area, size, color, alignment, .. } = command else { return None };
            Some((*area, *size, *color, *alignment))
        });
        // Without letters there is nothing to paint yet.
        let (area, size, color, alignment): (MarkArea, _, _, _) = written.or_else(|| {
            let selection = document.selection()?;
            Some((selection.area, selection.style.size, selection.style.color, selection.style.alignment))
        })?;
        let place: Spot = layout.spot(&area);
        let (size, alignment) = (size * layout.zoom, alignment_of(alignment));
        Some(TypingState { id: *id, text: text.clone(), place, size, color, alignment })
    }

    /// The room that a text takes, in points, for whoever shows it while it is typed.
    pub fn measure(&self, text: &str, size: f64) -> (f64, f64) {
        self.canvas.measure(text, size)
    }
}

impl Drop for Editing {
    /// What was done last is not lost, whoever closes the window.
    fn drop(&mut self) {
        if let Some((_, text)) = self.typing.take() {
            let canvas = &self.canvas;
            self.session.change(|controller| controller.finish_typing(&text, canvas));
        }
        self.session.controller.cancel_press();
        self.save();
        self.saver.finish();
    }
}

fn can_be_read(marks: &str) -> bool {
    MarkDocument::from_json(marks).is_ok_and(|marks| marks.frame().is_some())
}

fn settings_name(style: OutputStyle) -> &'static str {
    match style {
        OutputStyle::Transparent => "transparent",
        OutputStyle::Backdrop => "backdrop",
        OutputStyle::Plain => "plain",
    }
}

fn pointer_name(pointer: Pointer) -> &'static str {
    use screenshot_marks::Cursor;
    use screenshot_model::MarkDirection as Side;
    match pointer {
        Pointer::Plain => "plain",
        Pointer::Grab | Pointer::Grabbing => "move",
        Pointer::Resize(0, _) => "resize-down",
        Pointer::Resize(_, 0) => "resize-across",
        Pointer::Resize(across, down) if across == down => "resize-falling",
        Pointer::Resize(..) => "resize-rising",
        Pointer::Marks(cursor) => match cursor {
            Cursor::Cross => "cross",
            Cursor::Text => "text",
            Cursor::Grab | Cursor::Grabbing | Cursor::Resize(Side::Any) => "move",
            Cursor::Resize(Side::Top | Side::Bottom) => "resize-down",
            Cursor::Resize(Side::Left | Side::Right) => "resize-across",
            Cursor::Resize(Side::TopLeft | Side::BottomRight) => "resize-falling",
            Cursor::Resize(Side::TopRight | Side::BottomLeft) => "resize-rising",
        },
    }
}
