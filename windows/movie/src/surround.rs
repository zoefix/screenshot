//! Round corners, a shadow, a backdrop and a line of text around every picture of a movie. All of that stays the same
//! from picture to picture, so the code for images draws it once, and it has a hole where the pictures go.

use std::path::Path;

use screenshot_image::{Image, Look, Renderer};
use screenshot_output::{Order, OutputLook, Padding, Shot, Style, finish};

use crate::shape::Area;
use crate::trouble::Trouble;

/// Less than that is no picture, in pixels.
const SMALLEST: u32 = 2;

/// How large everything is, and where the pictures go.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub size: (u32, u32),
    pub place: Area,
    /// Pixels in each point of the result.
    scale: f64,
    look: OutputLook,
}

impl Layout {
    /// `content` is the size of what is left of a picture, and `size` that of the result with everything around it.
    pub fn new(content: (u32, u32), look: &OutputLook, scale: f64, size: (u32, u32)) -> Result<Self, Trouble> {
        // Found out at full size, because the ratio depends on it.
        let stops = look.stops();
        let around = look.around(&stops, (content.0 as usize, content.1 as usize), scale, false);
        let whole = around.canvas(content.0 as usize, content.1 as usize)?;
        let factor = f64::from(size.0) / whole.width as f64;
        let scale = scale * factor;
        let place = |padding: f64, length: u32, room: u32| {
            let start = (padding.max(0.0) * scale).round() as u32;
            let length = ((f64::from(length) * factor).round() as u32).max(SMALLEST);
            Some((start, length.min(room.checked_sub(start)?))).filter(|(_, length)| *length >= SMALLEST)
        };
        let across = place(around.padding.left, content.0, size.0);
        let down = place(around.padding.top, content.1, size.1);
        let Some(((left, width), (top, height))) = across.zip(down) else {
            return Err(Trouble::new("there is no room for the picture"));
        };
        // Whatever rounding has taken away or added goes to the right and to the bottom.
        let points = |pixels: u32| f64::from(pixels) / scale;
        let padding = Padding {
            top: points(top),
            left: points(left),
            bottom: points(size.1 - top - height),
            right: points(size.0 - left - width),
        };
        let look = OutputLook { padding, ratio: None, ..look.clone() };
        Ok(Self { size, place: Area { left, top, width, height }, scale, look })
    }

    /// `picture` is the file with what lies behind everything. Without a backdrop there is nothing around the pictures,
    /// or white where the result has to be opaque.
    pub fn draw(&self, picture: Option<&Path>, is_opaque: bool) -> Result<Surround, Trouble> {
        let Area { left, top, width, height } = self.place;
        let (wide, high) = (width as usize, height as usize);
        // Black adds nothing where a corner lets some of the background through.
        let pixels = [0, 0, 0, 255].repeat(wide * high);
        let black = Shot { pixels, width, height, scale: self.scale, is_shaped: false };
        let style = Style::with(self.look.clone(), picture.map(Path::to_owned));
        let order = Order { style, for_clipboard: false, file: None, thumbnail: Some(self.size) };
        let drawn = finish(black, &order).map_err(|failure| Trouble::new(failure.detail))?.thumbnail;
        let mut pixels = match drawn {
            Some(drawn) if (drawn.width, drawn.height) == self.size => drawn.pixels,
            _ => return Err(Trouble::new("what is around the picture has another size")),
        };

        let mut opacity = Vec::new();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let alpha = pixel[3];
            if is_opaque {
                *pixel = pixel.map(|channel| channel.saturating_add(u8::MAX - alpha));
            } else {
                opacity.push(alpha);
            }
            pixel[3] = u8::MAX;
        }

        let white = vec![u8::MAX; wide * high * 4];
        let content = (f64::from(width) / self.scale, f64::from(height) / self.scale);
        let corners = Look { scale: self.scale, corner_radius: self.look.radius_for(content), ..Look::default() };
        let renderer = Renderer::new(Image::new(&white, wide, high, wide * 4)?, &corners)?;
        let mut row = vec![[0; 4]; wide];
        let lines = pixels.chunks_exact_mut(self.size.0 as usize * 4).skip(top as usize).take(high);
        for (y, line) in lines.enumerate() {
            renderer.render_row(y, &mut row);
            for (pixel, covered) in line.as_chunks_mut::<4>().0[left as usize..].iter_mut().zip(&row) {
                pixel[3] = u8::MAX - covered[3];
            }
        }
        let is_transparent = opacity.iter().any(|alpha| *alpha < u8::MAX);
        Ok(Surround { size: self.size, place: self.place, pixels, opacity: is_transparent.then_some(opacity) })
    }
}

/// What lies over every picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surround {
    pub size: (u32, u32),
    pub place: Area,
    /// BGRA, premultiplied, without gaps. Transparent where the picture is to be seen.
    pub pixels: Vec<u8>,
    /// How opaque each pixel of the result is. Nothing when all of them are.
    pub opacity: Option<Vec<u8>>,
}

/// Lets one see through a result again that lies on black so far. Its pixels are premultiplied already.
pub fn let_through(pixels: &mut [u8], opacity: &[u8]) {
    for (pixel, alpha) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(opacity) {
        *pixel = pixel.map(|channel| channel.min(*alpha));
        pixel[3] = *alpha;
    }
}

#[cfg(test)]
mod tests {
    use screenshot_output::Shadow;

    use super::*;

    const CONTENT: (u32, u32) = (120, 80);

    fn look() -> OutputLook {
        OutputLook {
            corner_radius: 12.0,
            shadow: Some(Shadow { sigma: 4.0, offset_y: 3.0, opacity: 0.5 }),
            padding: Padding::all(16.0),
            ..OutputLook::default()
        }
    }

    /// Pixels that all differ, so nothing can end up in the wrong place unnoticed.
    fn picture((width, height): (u32, u32)) -> Vec<u8> {
        let pixel = |x: u32, y: u32| [(x * 2) as u8, (y * 3) as u8, (x + y) as u8, 255];
        (0..height).flat_map(|y| (0..width).flat_map(move |x| pixel(x, y))).collect()
    }

    /// The same that the graphics card does with a picture of the right size.
    fn put_together(surround: &Surround, picture: &[u8]) -> Vec<u8> {
        let Area { left, top, width, .. } = surround.place;
        let mut result = vec![[0_u8, 0, 0, 255]; surround.size.0 as usize * surround.size.1 as usize];
        for (y, line) in picture.as_chunks::<4>().0.chunks_exact(width as usize).enumerate() {
            let start = (top as usize + y) * surround.size.0 as usize + left as usize;
            result[start..][..line.len()].copy_from_slice(line);
        }
        for (below, above) in result.iter_mut().zip(surround.pixels.as_chunks::<4>().0) {
            let rest = u32::from(u8::MAX - above[3]);
            *below = std::array::from_fn(|channel| {
                above[channel].saturating_add(((u32::from(below[channel]) * rest + 127) / 255) as u8)
            });
        }
        let mut result = result.into_flattened();
        if let Some(opacity) = &surround.opacity {
            let_through(&mut result, opacity);
        }
        result
    }

    /// Movies have to look the same as images.
    #[test]
    fn every_picture_looks_like_a_finished_image() {
        let layout = Layout::new(CONTENT, &look(), 2.0, (184, 144)).unwrap();
        assert_eq!(layout.place, Area { left: 32, top: 32, width: 120, height: 80 });
        let surround = layout.draw(None, false).unwrap();
        let picture = picture(CONTENT);
        let found = put_together(&surround, &picture);

        let shot = Shot { pixels: picture, width: 120, height: 80, scale: 2.0, is_shaped: false };
        let style = Style::with(look(), None);
        let order = Order { style, for_clipboard: false, file: None, thumbnail: Some((184, 144)) };
        let expected = finish(shot, &order).unwrap().thumbnail.unwrap().pixels;
        assert_eq!(found.len(), expected.len());
        let difference = found.iter().zip(&expected).map(|(one, other)| one.abs_diff(*other)).max();
        assert!(difference <= Some(2), "{difference:?}");
    }

    #[test]
    fn where_nothing_can_be_seen_through_there_is_white() {
        let layout = Layout::new(CONTENT, &look(), 2.0, (184, 144)).unwrap();
        let surround = layout.draw(None, true).unwrap();
        assert_eq!(surround.opacity, None);
        assert_eq!(surround.pixels[..4], [255; 4]);
        // The middle of the picture is a hole.
        let middle = (72 * 184 + 92) * 4;
        assert_eq!(surround.pixels[middle..][..4], [0; 4]);
        let found = put_together(&surround, &picture(CONTENT));
        assert!(found.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn everything_gets_smaller_together() {
        let layout = Layout::new((1000, 500), &OutputLook { ratio: Some(1.0), ..look() }, 1.0, (516, 516)).unwrap();
        assert_eq!(layout.place, Area { left: 8, top: 133, width: 500, height: 250 });
        // Movies have even sizes, so there may be a pixel more or less below the picture.
        for size in [(184, 144), (184, 142), (92, 72), (46, 36)] {
            let layout = Layout::new(CONTENT, &look(), 2.0, size).unwrap();
            assert_eq!(layout.draw(None, true).unwrap().pixels.len(), size.0 as usize * size.1 as usize * 4);
        }
    }

    #[test]
    fn there_has_to_be_room_for_the_picture() {
        assert!(Layout::new(CONTENT, &look(), 2.0, (184, 20)).is_err());
        assert!(Layout::new(CONTENT, &look(), 2.0, (184, 33)).is_err());
        // Nobody has asked for an image with so few pixels in each point.
        let tiny = Layout::new((4000, 2000), &look(), 0.1, (100, 50)).unwrap();
        assert!(tiny.draw(None, true).is_err());
    }
}
