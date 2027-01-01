//! Finishes a long image. Its pixels are in a file, and together they would fill the memory of whoever wants them. So
//! everything that is made of them goes into files as well.

use std::fs;
use std::io;
use std::path::Path;

use screenshot_codec::encode_png;
use screenshot_image::{Image, Renderer};

use super::{Subject, no_memory, png_options, small};
use crate::encoder::{NoSystem, Problem};
use crate::look::OutputLook;
use crate::shrink::{fitting, shrink};
use crate::{Thumbnail, bitmap, limits};

/// What the files are called, in a folder that belongs to one long image alone. No image that gets a name of the user
/// is called like this, because those have an extension.
pub const IMAGE: &str = "finished";
pub const ORIGINAL: &str = "original";
pub const BITMAP: &str = "bitmap";

/// Less than this part of its card, and a picture is only a line.
const THIN: f64 = 0.45;

/// How many pixels the small pictures may have, across and down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rooms {
    /// For the card that stands for the image.
    pub card: (u32, u32),
    /// For what the history shows.
    pub preview: (u32, u32),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Files {
    /// Of the finished image.
    pub size: (u32, u32),
    /// The one for the clipboard is there as well.
    pub has_bitmap: bool,
    pub card: Thumbnail,
    /// The beginning of the finished image in small, as a PNG.
    pub preview: Vec<u8>,
}

/// Writes the pixels as they are and the finished image, which has one pixel per point if `is_reduced` says so.
/// Whatever goes wrong with the look, there is an image in the end.
pub fn finish(subject: &Subject<'_>, is_reduced: bool, rooms: Rooms, folder: &Path) -> Result<Files, Problem> {
    let content = subject.content;
    let original = encode_png(&content, None, &png_options(subject.scale))?;
    fs::write(folder.join(ORIGINAL), original).map_err(unwritten)?;
    let card = opening(&content, rooms.card)?;

    let with_look = |subject: &Subject<'_>, is_reduced: bool| -> Result<Files, Problem> {
        let preview = beginning(subject, rooms.preview)?;
        let (size, has_bitmap) = if is_reduced { reduced(subject, folder)? } else { dress(subject, folder)? };
        Ok(Files { size, has_bitmap, card: card.clone(), preview })
    };
    with_look(subject, is_reduced).or_else(|_| {
        let bare = OutputLook::default();
        with_look(&Subject { look: &bare, picture: None, system: &NoSystem, ..*subject }, false)
    })
}

fn unwritten(error: io::Error) -> Problem {
    Problem::Image(format!("no file: {error}"))
}

/// The finished image and the bitmap for the clipboard.
fn dress(subject: &Subject<'_>, folder: &Path) -> Result<((u32, u32), bool), Problem> {
    let (content, scale) = (subject.content, subject.scale);
    subject.dressed(limits::is_image, |clear, white| {
        let canvas = clear.canvas(content.width(), content.height())?;
        let size = (canvas.width as u32, canvas.height as u32);
        let png = encode_png(&content, Some(clear), &png_options(scale))?;
        fs::write(folder.join(IMAGE), &png).map_err(unwritten)?;
        drop(png);
        // Programs that know PNG do not need it, so it is no loss if there is none.
        let is_wanted = limits::has_bitmap(size.0, size.1);
        let bitmap = if is_wanted { bitmap::draw(&Renderer::new(content, white)?, scale) } else { None };
        let has_bitmap = bitmap.is_some_and(|bitmap| fs::write(folder.join(BITMAP), bitmap).is_ok());
        Ok((size, has_bitmap))
    })
}

/// The same with one pixel per point.
fn reduced(subject: &Subject<'_>, folder: &Path) -> Result<((u32, u32), bool), Problem> {
    let (content, scale) = (subject.content, subject.scale);
    if scale <= 1.0 {
        return dress(subject, folder);
    }
    let side = |pixels: usize| ((pixels as f64 / scale).round() as usize).max(1);
    let (width, height) = (side(content.width()), side(content.height()));
    let row = |y: usize, line: &mut [[u8; 4]]| line.copy_from_slice(content.row(y));
    let pixels = shrink((content.width(), content.height()), (width, height), row).ok_or_else(no_memory)?;
    dress(&Subject { content: Image::new(&pixels, width, height, width * 4)?, scale: 1.0, ..*subject }, folder)
}

/// The first part of the finished image in small, half as long again as it is wide. All of it would be nothing but a
/// thin line among others.
fn beginning(subject: &Subject<'_>, room: (u32, u32)) -> Result<Vec<u8>, Problem> {
    let image = subject.content;
    let longest = (image.width().min(image.height()) * 3 / 2).max(1);
    let (width, height) = (image.width().min(longest), image.height().min(longest));
    let content = Image::new(image.data(), width, height, image.stride())?;
    let first = Subject { content, ..*subject };
    let picture = first.dressed(limits::is_image, |clear, _| {
        small(&Renderer::new(content, clear)?, room).ok_or_else(no_memory)
    })?;
    let (width, height) = (picture.width as usize, picture.height as usize);
    Ok(encode_png(&Image::new(&picture.pixels, width, height, width * 4)?, None, &png_options(1.0))?)
}

/// What a card shows of a long image: all of it, or its beginning if the rest would make it a line.
fn opening(image: &Image<'_>, room: (u32, u32)) -> Result<Thumbnail, Problem> {
    let (width, height) = part((image.width(), image.height()), room);
    let first = Image::new(image.data(), width, height, image.stride())?;
    let size = fitting((width as u32, height as u32), room);
    let row = |y: usize, line: &mut [[u8; 4]]| line.copy_from_slice(first.row(y));
    let pixels = shrink((width, height), (size.0 as usize, size.1 as usize), row).ok_or_else(no_memory)?;
    Ok(Thumbnail { pixels, width: size.0, height: size.1 })
}

/// As many of the pixels across and down, from the first one on.
fn part((width, height): (usize, usize), room: (u32, u32)) -> (usize, usize) {
    let (wide, high) = (room.0.max(1) as usize, room.1.max(1) as usize);
    let (across, down) = fitting((width as u32, height as u32), room);
    let is_thin = |side: u32, room: usize| f64::from(side) < THIN * room as f64;
    if height > width && is_thin(across, wide) {
        (width, (width * high).div_ceil(wide.min(width)).min(height))
    } else if width > height && is_thin(down, high) {
        ((height * wide).div_ceil(high.min(height)).min(width), height)
    } else {
        (width, height)
    }
}

#[cfg(test)]
mod tests {
    use screenshot_settings::BackdropChoice;

    use super::*;
    use crate::look::{Backdrop, Padding};
    use crate::testing::{Folder, decoded};

    const ROOMS: Rooms = Rooms { card: (260, 180), preview: (640, 640) };

    /// 120 pixels across. Each row has a color of its own.
    fn page(rows: usize) -> Vec<u8> {
        (0..rows).flat_map(|y| [(y % 251) as u8, (y / 251) as u8, 90, 255].repeat(120)).collect()
    }

    fn subject<'a>(pixels: &'a [u8], look: &'a OutputLook) -> Subject<'a> {
        let content = Image::new(pixels, 120, pixels.len() / 480, 480).unwrap();
        Subject { content, scale: 2.0, is_shaped: false, look, picture: None, system: &NoSystem }
    }

    #[test]
    fn a_card_shows_the_beginning_of_something_very_long() {
        assert_eq!(part((1200, 800), (260, 180)), (1200, 800), "nothing is long about this");
        assert_eq!(part((1200, 1500), (260, 180)), (1200, 1500), "144 of 260 pixels across are enough");
        assert_eq!(part((1300, 9000), (260, 180)), (1300, 900));
        assert_eq!(part((100, 9000), (260, 180)), (100, 180), "it never gets larger than it is");
        assert_eq!(part((9000, 900), (260, 180)), (1300, 900));
        assert_eq!(part((60_000, 2), (260, 180)), (260, 2));
    }

    #[test]
    fn leaves_the_pixels_and_the_finished_image_in_the_folder() {
        let (folder, pixels) = (Folder::new(), page(900));
        let backdrop = Some(Backdrop::chosen(BackdropChoice::Solid, "#102030"));
        let look = OutputLook { backdrop, padding: Padding::all(10.0), ..OutputLook::default() };
        let files = finish(&subject(&pixels, &look), false, ROOMS, &folder.path).unwrap();
        assert_eq!((files.size, files.has_bitmap), ((160, 940), true));
        assert_eq!((files.card.width, files.card.height), (120, 180), "only the beginning");
        assert_eq!(files.card.pixels[179 * 480..][..4], [179, 0, 90, 255]);

        let (size, original) = decoded(&fs::read(folder.path.join(ORIGINAL)).unwrap());
        assert_eq!((size, original[0], original[120 * 899]), ((120, 900), [90, 0, 0, 255], [90, 3, 146, 255]));
        let (size, image) = decoded(&fs::read(folder.path.join(IMAGE)).unwrap());
        assert_eq!((size, image[0]), ((160, 940), [0x10, 0x20, 0x30, 255]));
        assert_eq!(image[160 * (20 + 899) + 20], [90, 3, 146, 255]);
        let bitmap = fs::read(folder.path.join(BITMAP)).unwrap();
        assert_eq!(bitmap.len(), bitmap::HEADER + 160 * 940 * 4);
        let (size, preview) = decoded(&files.preview);
        assert_eq!((size, preview[0]), ((160, 220), [0x10, 0x20, 0x30, 255]), "180 rows with the look around them");
        assert_eq!(preview[160 * (20 + 179) + 20], [90, 0, 179, 255]);
    }

    #[test]
    fn one_pixel_per_point_if_the_user_wants_that() {
        let (folder, pixels) = (Folder::new(), page(900));
        let look = OutputLook { padding: Padding::all(10.0), ..OutputLook::default() };
        let files = finish(&subject(&pixels, &look), true, ROOMS, &folder.path).unwrap();
        assert_eq!(files.size, (60 + 20, 450 + 20));
        let (size, _) = decoded(&fs::read(folder.path.join(ORIGINAL)).unwrap());
        assert_eq!(size, (120, 900), "the history keeps all of them");
    }

    /// No canvas can be as large as this, but that is no reason to lose the image.
    #[test]
    fn an_impossible_look_is_left_out() {
        let (folder, pixels) = (Folder::new(), page(300));
        let look = OutputLook { padding: Padding::all(1e9), ..OutputLook::default() };
        let files = finish(&subject(&pixels, &look), false, ROOMS, &folder.path).unwrap();
        assert_eq!(files.size, (120, 300));
        assert!(finish(&subject(&pixels, &look), false, ROOMS, &folder.path.join("missing")).is_err());
    }
}
