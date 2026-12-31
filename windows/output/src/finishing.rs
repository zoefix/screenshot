//! Makes everything that somebody wants of a shot, here or in the process of the encoder.

use screenshot_codec::{PngOptions, WebpOptions, encode_png, encode_webp};
use screenshot_image::{Backdrop, ColorStop, Image, Look, Renderer};
use screenshot_settings::ImageFormat;

use crate::bitmap::{self, DOTS_PER_INCH};
use crate::encoder::{Answer, Encoder, Fit, Job, NoSystem, Problem, System, Wants};
use crate::look::OutputLook;
use crate::picture::Picture;
use crate::shrink::{fitting, shrink};
use crate::{Failure, Finished, Order, Shot, Thumbnail, files, limits, pdf, profile, watermark};

/// Of a PNG, from 1, the fastest, to 9, the smallest. People wait for this.
const EFFORT: u8 = 2;

/// What the resolution of a PNG is counted in.
const POINTS_PER_INCH: f64 = 72.0;

const WHITE: [ColorStop; 1] = [ColorStop { position: 0.0, red: 255, green: 255, blue: 255, alpha: 255 }];

/// Like `Finished`, but with the bytes of the file. Those of a PNG are the same as for the clipboard.
#[derive(Debug, Default)]
pub struct Made {
    pub size: (u32, u32),
    pub png: Vec<u8>,
    pub bitmap: Vec<u8>,
    pub thumbnail: Option<Thumbnail>,
    pub file: Vec<u8>,
}

pub fn finish(encoder: &dyn Encoder, shot: Shot, order: &Order) -> Result<Finished, Failure> {
    let Order { style, for_clipboard, file, thumbnail } = order;
    let wants = Wants {
        for_clipboard: *for_clipboard,
        file: file.as_ref().map(|file| (file.format, file.quality.clamp(0.0, 1.0))),
        thumbnail: *thumbnail,
    };
    let shot = prepared(shot, style.is_reduced)?;
    // If it is gone, there is a color that takes its place.
    let picture = style.picture.as_deref().and_then(|path| files::read(path).ok()).unwrap_or_default();
    let look = &style.look;
    let made = if !picture.is_empty() || look.watermark.is_some() || wants.other_file().is_some() {
        ask(encoder, &shot, look, &wants, &picture)?
    } else {
        make(&shot, look, &wants, None, &NoSystem)?
    };
    drop(shot);
    let bytes = if wants.other_file().is_some() { &made.file } else { &made.png };
    let path = file.as_ref().map(|file| files::write(&file.path, bytes)).transpose().map_err(files::unsaved)?;
    Ok(Finished {
        size: made.size,
        png: if wants.for_clipboard { made.png } else { Vec::new() },
        bitmap: made.bitmap,
        thumbnail: made.thumbnail,
        file: path,
    })
}

pub fn formats(encoder: &dyn Encoder) -> Result<Vec<ImageFormat>, Failure> {
    let failed = |detail: String| Failure::from(Problem::Format(detail));
    match encoder.ask(&Job::Formats, &[]) {
        Ok((Answer::Formats { formats }, _)) => Ok(formats),
        Ok((Answer::Failed { problem }, _)) => Err(problem.into()),
        Ok(_) => Err(failed("the encoder has answered another question".into())),
        Err(error) => Err(failed(error.to_string())),
    }
}

/// Checks a shot, and leaves one pixel per point if that is what the user wants.
fn prepared(shot: Shot, is_reduced: bool) -> Result<Shot, Problem> {
    let is_right = limits::length(shot.width, shot.height) == Some(shot.pixels.len());
    if !is_right || !limits::SCALES.contains(&shot.scale) {
        return Err(Problem::Image(format!("no shot has {} x {} pixels at {}", shot.width, shot.height, shot.scale)));
    }
    if !is_reduced || shot.scale <= 1.0 {
        return Ok(shot);
    }
    let side = |pixels: u32| ((f64::from(pixels) / shot.scale).round() as u32).max(1);
    let (width, height) = (side(shot.width), side(shot.height));
    let image = image(&shot)?;
    let from = (image.width(), image.height());
    let pixels = shrink(from, (width as usize, height as usize), |y, line| line.copy_from_slice(image.row(y)));
    Ok(Shot { pixels: pixels.ok_or_else(no_memory)?, width, height, scale: 1.0, is_shaped: shot.is_shaped })
}

fn image(shot: &Shot) -> Result<Image<'_>, Problem> {
    let width = shot.width as usize;
    Ok(Image::new(&shot.pixels, width, shot.height as usize, width * 4)?)
}

fn no_memory() -> Problem {
    Problem::Image("not enough memory".into())
}

/// The work itself, wherever it is done. `picture` is a file for behind the image, and may be anything.
pub fn make(
    shot: &Shot,
    look: &OutputLook,
    wants: &Wants,
    picture: Option<&[u8]>,
    system: &dyn System,
) -> Result<Made, Problem> {
    let content = image(shot)?;
    let size = (content.width(), content.height());
    let stops = look.stops();
    let mut clear = look.around(&stops, size, shot.scale, shot.is_shaped);
    let canvas = clear.canvas(size.0, size.1)?;
    let (width, height) = (canvas.width as u32, canvas.height as u32);
    if limits::length(width, height).is_none() {
        return Err(Problem::Image(format!("{width} x {height} pixels are too many")));
    }

    // It may be no picture at all, and then there is the color as well.
    let picture = picture.and_then(|file| system.read(file, Fit::Cover(width, height)).ok());
    if let Some(picture) = &picture {
        clear.backdrop = Backdrop::Image(picture.image()?);
    }
    let line = match &look.watermark {
        Some(text) => watermark::draw(text, &clear, size, system)?,
        None => None,
    };
    if let Some(line) = &line {
        clear = clear.stamped(line.picture.image()?, line.left, line.top);
    }
    let white = match clear.backdrop {
        Backdrop::None => Look { backdrop: Backdrop::Colors { stops: &WHITE, angle: 0.0 }, ..clear },
        _ => clear,
    };

    let mut made = Made { size: (width, height), ..Made::default() };
    if wants.png() {
        let pixels_per_point = shot.scale * DOTS_PER_INCH / POINTS_PER_INCH;
        let options = PngOptions { color_profile: None, pixels_per_point, effort: EFFORT };
        made.png = encode_png(&content, Some(&clear), &options)?;
    }
    if wants.for_clipboard {
        made.bitmap = bitmap::draw(&Renderer::new(content, &white)?, shot.scale).ok_or_else(no_memory)?;
    }
    if let Some(limit) = wants.thumbnail {
        made.thumbnail = Some(small(&Renderer::new(content, &clear)?, limit).ok_or_else(no_memory)?);
    }
    if let Some((format, quality)) = wants.other_file() {
        let look = if format.has_transparency() { clear } else { white };
        let picture = drawn(&Renderer::new(content, &look)?)?;
        made.file = written(&picture, format, quality, shot.scale, system)?;
    }
    Ok(made)
}

fn small(renderer: &Renderer<'_>, limit: (u32, u32)) -> Option<Thumbnail> {
    let canvas = renderer.canvas();
    let (width, height) = fitting((canvas.width as u32, canvas.height as u32), limit);
    let row = |y: usize, line: &mut [[u8; 4]]| renderer.render_row(y, line);
    let pixels = shrink((canvas.width, canvas.height), (width as usize, height as usize), row)?;
    Some(Thumbnail { pixels, width, height })
}

fn drawn(renderer: &Renderer<'_>) -> Result<Picture, Problem> {
    let canvas = renderer.canvas();
    let mut picture = Picture::empty(canvas.width as u32, canvas.height as u32).ok_or_else(no_memory)?;
    renderer.render(picture.pixels_mut(), canvas.width * 4)?;
    Ok(picture)
}

fn written(
    picture: &Picture,
    format: ImageFormat,
    quality: f64,
    scale: f64,
    system: &dyn System,
) -> Result<Vec<u8>, Problem> {
    match format {
        ImageFormat::Webp => {
            let profile = profile::srgb();
            let options =
                WebpOptions { color_profile: Some(&profile), quality: (quality * 100.0) as f32, lossless: false };
            encode_webp(&picture.image()?, &options).map_err(|error| Problem::Format(error.to_string()))
        }
        ImageFormat::Pdf => pdf::write(picture, scale).map_err(|error| Problem::Format(error.to_string())),
        _ => system.write(picture, format, quality, scale),
    }
}

/// Lets the encoder do the same, and looks closely at what comes back: it has opened files that may come from anywhere.
fn ask(encoder: &dyn Encoder, shot: &Shot, look: &OutputLook, wants: &Wants, picture: &[u8]) -> Result<Made, Problem> {
    // It may help to choose PNG, which most images do not need the encoder for.
    let lost = |reason: String| {
        if wants.other_file().is_some() { Problem::Format(reason) } else { Problem::Image(reason) }
    };
    let job = Job::Finish {
        width: shot.width,
        height: shot.height,
        scale: shot.scale,
        is_shaped: shot.is_shaped,
        look: Box::new(look.clone()),
        wants: *wants,
        picture: picture.len() as u64,
    };
    let (answer, parts) = encoder.ask(&job, &[&shot.pixels, picture]).map_err(|error| lost(error.to_string()))?;
    let (width, height, thumbnail) = match answer {
        Answer::Finished { width, height, thumbnail, .. } => (width, height, thumbnail),
        Answer::Failed { problem } => return Err(problem),
        _ => return Err(lost("the encoder has answered another question".into())),
    };
    let made = <[Vec<u8>; 4]>::try_from(parts).ok().map(|[png, bitmap, pixels, file]| Made {
        size: (width, height),
        png,
        bitmap,
        thumbnail: thumbnail.map(|(width, height)| Thumbnail { pixels, width, height }),
        file,
    });
    made.filter(|made| is_right(made, wants, shot.scale)).ok_or_else(|| lost("the encoder has sent nonsense".into()))
}

/// Whether there is what was wanted and nothing else, and as much of it as the size says.
fn is_right(made: &Made, wants: &Wants, scale: f64) -> bool {
    let (width, height) = made.size;
    let Some(length) = limits::length(width, height) else { return false };
    let bitmap_fits = match made.bitmap.split_at_checked(bitmap::HEADER) {
        Some((header, rows)) if wants.for_clipboard => {
            header == bitmap::header(width, height, scale) && rows.len() == length
        }
        _ => !wants.for_clipboard && made.bitmap.is_empty(),
    };
    let thumbnail_fits = match (&made.thumbnail, wants.thumbnail) {
        (Some(small), Some(limit)) => (small.width, small.height) == fitting(made.size, limit),
        (None, None) => true,
        _ => false,
    };
    let (has_png, has_file) = (!made.png.is_empty(), !made.file.is_empty());
    bitmap_fits && thumbnail_fits && has_png == wants.png() && has_file == wants.other_file().is_some()
}

#[cfg(test)]
mod tests;
