//! Makes something of captures that are kept. The marks become part of the image, so what is covered never leaves this
//! computer.

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use screenshot_codec::{PngOptions, encode_png};
use screenshot_image::Image;
use screenshot_model::MarkDocument;
use screenshot_output::{self as output, Failure, FileOrder, Order, Shot, Source, Style, Surroundings, Thumbnail};
use screenshot_settings::{CaptureAction, ImageFormat, OutputStyle, Settings, key};
use screenshot_store::HistoryEntry;

use super::joining::Plan;
use super::keeper::{Keeper, Stored};
use super::names::file_name;
use super::turning::{beginning, size_of};
use super::{Capture, Details, Kind, clock};
use crate::output::Parcel;

/// Nobody can see anything on an image that is smaller than this.
const LEAST_FACTOR: f64 = 0.05;
/// More at once would take long, or fill the clipboard. Only files for the folder of the user may be more.
const MOST_TOGETHER: usize = 20;
/// Of the preview of a capture, in pixels.
const PREVIEW: u32 = 640;
/// Of an image that somebody has read for the history: more would need several hundred megabytes in another program.
const MOST_READ_PIXELS: u64 = 100_000_000;

/// Everything that a thread needs to work with captures.
#[derive(Debug)]
pub struct Workshop {
    pub keeper: Keeper,
    pub settings: Settings,
    pub surroundings: Surroundings,
    /// For files that go after a day.
    pub folder: PathBuf,
}

/// What came of it.
#[derive(Debug)]
pub enum Made {
    /// A single image, for every program that takes images.
    Parcel(Parcel),
    /// Several, which only fit on the clipboard as files.
    List(Vec<PathBuf>),
    /// In the order of the captures.
    Files(Vec<PathBuf>),
    /// Without the look around them, each with its identifier and with everything that is known about it.
    Images(Vec<(String, Shot, Details)>),
    /// A new capture.
    Capture(String),
}

fn failed(detail: impl ToString) -> Failure {
    Failure { text: "history.failed.image.note", detail: detail.to_string() }
}

/// Turned, cropped and with its marks painted into it, but without the look around it. The editor shows the same.
fn edited(stored: Stored) -> Result<Shot, Failure> {
    let Stored { shot, mut marks, .. } = stored;
    screenshot_editor::finished(&shot, &mut marks).map_err(failed)
}

/// With so many times as many pixels in both directions, if that is fewer. It is as large as before then, but not as sharp.
fn reduced(shot: Shot, factor: f64) -> Result<Shot, Failure> {
    if !(LEAST_FACTOR..1.0).contains(&factor) {
        return Ok(shot);
    }
    let side = |pixels: u32| ((f64::from(pixels) * factor).round() as u32).max(1);
    let (from, to) = ((shot.width, shot.height), (side(shot.width), side(shot.height)));
    let row = shot.width as usize * 4;
    let read = |y: usize, line: &mut [[u8; 4]]| {
        line.as_flattened_mut().copy_from_slice(&shot.pixels[y * row..][..row]);
    };
    let pixels = output::shrunk(from, to, read).ok_or_else(|| failed("there is not enough memory"))?;
    Ok(Shot { pixels, width: to.0, height: to.1, scale: shot.scale * factor, is_shaped: shot.is_shaped })
}

/// The finished image in small, as a PNG. Of a long image that is only the beginning.
pub fn preview(shot: &Shot, kind: Kind, style: Style) -> Option<Vec<u8>> {
    let shot = if kind == Kind::Long { beginning(shot) } else { shot.clone() };
    let order = Order { style, for_clipboard: false, file: None, thumbnail: Some((PREVIEW, PREVIEW)) };
    let Thumbnail { pixels, width, height } = output::finish(shot, &order).ok()?.thumbnail?;
    let image = Image::new(&pixels, width as usize, height as usize, width as usize * 4).ok()?;
    encode_png(&image, None, &PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 2 }).ok()
}

impl Workshop {
    /// Takes a while. Nothing is left over when it fails, except for files that were saved already.
    /// `factor` is how many times as many pixels the images get in both directions. What stays on the screen is always as
    /// sharp as it was.
    pub fn make(&self, captures: &[String], action: CaptureAction, factor: f64) -> Result<Made, Failure> {
        if captures.is_empty() || (captures.len() > MOST_TOGETHER && action != CaptureAction::Save) {
            return Err(failed("nobody can ask for that many"));
        }
        let each = |make: &dyn Fn(&str) -> Result<PathBuf, Failure>| -> Result<Vec<PathBuf>, Failure> {
            captures.iter().map(|id| make(id)).collect()
        };
        match action {
            CaptureAction::Copy => match captures {
                [id] => self.parcel(id, factor).map(Made::Parcel),
                _ => each(&|id| self.export(id, factor)).map(Made::List),
            },
            CaptureAction::Save => each(&|id| self.save(id, factor)).map(Made::Files),
            CaptureAction::Export => each(&|id| self.export(id, factor)).map(Made::Files),
            // There is one translation at a time.
            CaptureAction::Translate if captures.len() > 1 => Err(failed("nobody can ask for that many")),
            CaptureAction::Pin | CaptureAction::Text | CaptureAction::Translate => {
                let image = |id: &String| -> Result<(String, Shot, Details), Failure> {
                    let stored = self.keeper.load(id)?;
                    let details = Details::of(&stored.entry);
                    Ok((id.clone(), edited(stored)?, details))
                };
                captures.iter().map(image).collect::<Result<_, _>>().map(Made::Images)
            }
            CaptureAction::CombineAcross => self.combine(captures, false).map(Made::Capture),
            CaptureAction::CombineDown => self.combine(captures, true).map(Made::Capture),
        }
    }

    /// Without the look around it: for the screen, and for whoever reads it.
    pub fn image(&self, id: &str) -> Result<Shot, Failure> {
        edited(self.keeper.load(id)?)
    }

    /// What was found for the search already. It is about the image as it was, also about what is covered by now, so it only
    /// counts as long as nobody has changed anything.
    pub fn known_text(&self, id: &str) -> Option<String> {
        let (entry, _) = self.keeper.outline(id)?;
        entry.text.filter(|_| !entry.has_marks)
    }

    /// As it was captured, to look for its text later. Nothing when it is too large, or not there any more.
    pub fn original(&self, id: &str) -> Option<Shot> {
        let (entry, _) = self.keeper.outline(id)?;
        let is_small = u64::from(entry.width) * u64::from(entry.height) <= MOST_READ_PIXELS;
        is_small.then(|| self.keeper.load(id).ok()).flatten().map(|stored| stored.shot)
    }

    /// A picture from elsewhere becomes a capture. Returns its identifier.
    pub fn import(&self, picture: &Shot) -> Option<String> {
        self.keep(picture, Kind::Imported, None, Some(Vec::new()))
    }

    fn keep(&self, shot: &Shot, kind: Kind, app: Option<String>, programs: Option<Vec<String>>) -> Option<String> {
        let style = self.settings.get(&key::STYLE);
        let preview = preview(shot, kind, self.style(style)).unwrap_or_default();
        let source = Source { app, ..Source::default() };
        let programs = programs.as_deref();
        let capture = Capture { kind, shot, marks: None, style, source: &source, programs, preview: &preview };
        self.keeper.keep(&capture, &self.settings)
    }

    fn style(&self, style: OutputStyle) -> Style {
        Style::new(&self.settings, &self.surroundings, Some(style))
    }

    /// The style that the capture has. One of a later version looks like all others.
    fn style_of(&self, entry: &HistoryEntry) -> Style {
        let known = OutputStyle::ALL.iter().copied().find(|style| style.text() == entry.style);
        self.style(known.unwrap_or_else(|| self.settings.get(&key::STYLE)))
    }

    fn parcel(&self, id: &str, factor: f64) -> Result<Parcel, Failure> {
        let stored = self.keeper.load(id)?;
        let style = self.style_of(&stored.entry);
        let order = Order { style, for_clipboard: true, file: None, thumbnail: None };
        let finished = output::finish(reduced(edited(stored)?, factor)?, &order)?;
        Parcel::new(&finished.png, &finished.bitmap).map_err(failed)
    }

    fn name(&self, entry: &HistoryEntry, size: (u32, u32)) -> Option<String> {
        let own = self.settings.get(&key::FILE_NAME);
        let template = if own.is_empty() { &self.surroundings.file_name } else { &own };
        Some(file_name(template, clock::moment(entry.date)?, entry.app_name.as_deref(), size))
    }

    /// Writes the image into the folder of the user, in the format of the user, and with the date of the capture.
    fn save(&self, id: &str, factor: f64) -> Result<PathBuf, Failure> {
        let stored = self.keeper.load(id)?;
        let entry = stored.entry.clone();
        let shot = reduced(edited(stored)?, factor)?;
        let size = (shot.width, shot.height);
        let source = Source { app: entry.app_name.clone(), ..Source::default() };
        let mut file = output::destination(&self.settings, &self.surroundings, &source, size)?;
        if let Some(name) = self.name(&entry, size) {
            // Another file may have this name already, and then the new one gets a number.
            file.path = file.path.with_file_name(format!("{name}.{}", file.format.extension()));
        }
        self.write(shot, &entry, file)
    }

    /// A PNG for another program, in a folder of its own.
    fn export(&self, id: &str, factor: f64) -> Result<PathBuf, Failure> {
        let stored = self.keeper.load(id)?;
        let entry = stored.entry.clone();
        let shot = reduced(edited(stored)?, factor)?;
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
        // The names are those of the folders for thumbnails, which are tidied up after a day.
        let folder = self.folder.join(format!("{:x}", since.as_nanos()));
        fs::create_dir_all(&folder).map_err(|error| failed(error.kind()))?;
        let name = self.name(&entry, (shot.width, shot.height)).unwrap_or_else(|| "Screenshot".to_owned());
        let path = folder.join(name).with_added_extension("png");
        let result = self.write(shot, &entry, FileOrder { path, format: ImageFormat::Png, quality: 1.0 });
        if result.is_err() {
            let _ = fs::remove_dir_all(&folder);
        }
        result
    }

    fn write(&self, shot: Shot, entry: &HistoryEntry, file: FileOrder) -> Result<PathBuf, Failure> {
        let order = Order { style: self.style_of(entry), for_clipboard: false, file: Some(file), thumbnail: None };
        output::finish(shot, &order)?.file.ok_or_else(|| failed("nobody knows where the file is"))
    }

    /// Makes a new capture out of several, in the order in which they were taken. Those stay as they are.
    fn combine(&self, captures: &[String], is_down: bool) -> Result<String, Failure> {
        let gone = || Failure { text: "history.gone", detail: "one of them is not there any more".into() };
        let outlines: Option<Vec<_>> = captures.iter().map(|id| self.keeper.outline(id)).collect();
        let mut parts = outlines.ok_or_else(gone)?;
        parts.sort_by_key(|(entry, _)| entry.date);
        let size = |(entry, marks): &(HistoryEntry, MarkDocument)| {
            let whole = (entry.width, entry.height);
            (marks.frame().map_or(whole, |frame| size_of(&frame, whole, entry.scale)), entry.scale)
        };
        let sizes: Vec<_> = parts.iter().map(size).collect();
        let too_large = || Failure { text: "history.failed.large", detail: "too many pixels".into() };
        let plan = Plan::new(&sizes, is_down).ok_or_else(too_large)?;
        let mut canvas = plan.canvas();
        for (index, (entry, _)) in parts.iter().enumerate() {
            plan.draw(index, &self.image(&entry.id)?, &mut canvas);
        }

        let first = parts[0].0.app_name.clone();
        let app = first.filter(|first| parts.iter().all(|(entry, _)| entry.app_name.as_ref() == Some(first)));
        // If nobody knows the programs of one of them, nobody knows them for all of them together.
        let programs: Option<Vec<Vec<String>>> = parts.into_iter().map(|(entry, _)| entry.apps).collect();
        let programs = programs.map(|programs| {
            let mut programs = programs.concat();
            programs.sort_unstable();
            programs.dedup();
            programs
        });
        self.keep(&canvas, Kind::Selection, app, programs).ok_or_else(|| failed("the capture was not kept"))
    }
}

#[cfg(test)]
mod tests {
    use screenshot_model::{MarkArea, MarkRedaction, MarkStyle, MarkTool, mark_style};
    use windows::core::GUID;

    use super::*;

    /// A capture without a decoder: nobody needs the disk to know what becomes of the pixels.
    fn stored(steps: impl FnOnce(&mut MarkDocument)) -> Stored {
        let pixels = (0..20_u8).flat_map(|y| (0..40_u8).flat_map(move |x| [x * 6, y * 12, 90, 255])).collect();
        let shot = Shot { pixels, width: 40, height: 20, scale: 2.0, is_shaped: true };
        let mut marks = MarkDocument::for_picture(20.0, 10.0);
        steps(&mut marks);
        let entry = HistoryEntry {
            id: format!("{:?}", GUID::new().unwrap()),
            date: SystemTime::now(),
            kind: "window".into(),
            app_name: None,
            apps: None,
            width: 40,
            height: 20,
            scale: 2.0,
            is_shaped: true,
            style: "plain".into(),
            has_marks: !marks.is_empty(),
            text: None,
            is_temporary: false,
        };
        Stored { entry, shot, marks }
    }

    #[test]
    fn what_nobody_has_touched_keeps_its_pixels_and_its_corners() {
        let before = stored(|_| {}).shot;
        assert_eq!(edited(stored(|_| {})).unwrap(), before);
    }

    #[test]
    fn a_smaller_image_is_as_large_as_before_but_not_as_sharp() {
        let shot = stored(|_| {}).shot;
        let half = reduced(shot.clone(), 0.5).unwrap();
        assert_eq!((half.width, half.height, half.scale, half.pixels.len()), (20, 10, 1.0, 20 * 10 * 4));
        for factor in [1.0, 2.0, 0.0, -1.0, f64::NAN] {
            assert_eq!(reduced(shot.clone(), factor).unwrap(), shot, "{factor}");
        }
    }

    #[test]
    fn what_was_covered_is_gone_wherever_it_ends_up() {
        let area = MarkArea { x: 10.0, y: 2.0, width: 6.0, height: 6.0 };
        let covered = |marks: &mut MarkDocument| {
            let style = MarkStyle { redaction: MarkRedaction::Solid, color: 0, ..mark_style(MarkTool::Redaction) };
            marks.cover(&[area], &style);
        };
        let plain = edited(stored(|_| {})).unwrap();
        let whole = edited(stored(covered)).unwrap();
        let at = |shot: &Shot, x: usize, y: usize| {
            let start = (y * shot.width as usize + x) * 4;
            shot.pixels[start..start + 4].to_vec()
        };
        assert_eq!(at(&whole, 26, 10), [0, 0, 0, 255]);
        assert_eq!(at(&whole, 2, 2), at(&plain, 2, 2));
        assert!(whole.is_shaped);

        let cropped = edited(stored(|marks| {
            covered(marks);
            marks.crop(MarkArea { x: 8.0, y: 0.0, width: 12.0, height: 10.0 });
        }))
        .unwrap();
        assert_eq!((cropped.width, cropped.height, cropped.is_shaped), (24, 20, false));
        // The same place, 16 pixels further to the left.
        assert_eq!(at(&cropped, 10, 10), at(&whole, 26, 10));
        assert_eq!(at(&cropped, 0, 0), at(&plain, 16, 0));
    }

    #[test]
    fn previews_are_small_pictures() {
        let shot =
            Shot { pixels: [9, 9, 9, 255].repeat(900 * 3000), width: 900, height: 3000, scale: 1.0, is_shaped: false };
        let style = || Style::new(&Settings::default(), &Surroundings::default(), Some(OutputStyle::Plain));
        let size = |png: Vec<u8>| {
            let side = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
            (side(16), side(20))
        };
        assert_eq!(size(preview(&shot, Kind::Selection, style()).unwrap()), (192, 640));
        assert_eq!(size(preview(&shot, Kind::Long, style()).unwrap()), (427, 640));
    }
}
