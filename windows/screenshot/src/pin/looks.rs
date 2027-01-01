//! What a pinned image looks like: its round corners, and the shadow around it. Both are made of pixels, by the same
//! code that finishes images, so they look the same. Any thread can do this.

use screenshot_image::{Backdrop, Image, InvalidArgument, Look, Padding as Room, Renderer, Shadow as Cast};
use screenshot_output::{Edge, Padding};

use crate::geometry::Size;

/// How far a corner reaches along an edge for a radius of 1, and how far a shadow does for a standard deviation of 1.
/// Beyond both nothing changes along the edge any more.
const CORNER: f64 = 1.53;
const BLUR: f64 = 3.5;

/// A shadow without the image that casts it, as BGRA. There is nothing where the image is, so an image that lets
/// something shine through does not get darker. Its middle can be stretched: along the edges it is the same everywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Halo {
    pub pixels: Vec<u8>,
    pub size: Size,
    /// How far it reaches beyond the image: on the left, at the top, on the right and at the bottom.
    pub room: [i32; 4],
    /// So much at each of its ends keeps its size, in the same order.
    pub ends: [i32; 4],
}

/// Everything about a pinned image that takes a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Looks {
    /// BGRA, premultiplied.
    pub pixels: Vec<u8>,
    pub size: Size,
    /// None for an image that brings a shadow of its own.
    pub halo: Option<Halo>,
}

/// What the image is going to look like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wanted {
    /// Of the pixels that there are.
    pub pixels: (u32, u32),
    /// On the screen. It may be larger than the image has pixels.
    pub shown: Size,
    pub edge: Edge,
    /// The image has corners of its own already.
    pub is_shaped: bool,
    /// Pixels per point, of the monitor.
    pub scale: f64,
    pub zoom: f64,
}

impl Wanted {
    /// No more pixels than can be seen, and no more than there are.
    pub fn size(&self) -> (u32, u32) {
        let side = |shown: i32, there: u32| (shown.max(1) as u32).min(there);
        (side(self.shown.width, self.pixels.0), side(self.shown.height, self.pixels.1))
    }

    /// `pixels` are as many as `size` says.
    pub fn make(&self, pixels: Vec<u8>) -> Result<Looks, InvalidArgument> {
        let (width, height) = self.size();
        let size = Size { width: width as i32, height: height as i32 };
        let radius = self.edge.corner_radius * self.scale * self.zoom;
        let halo = if has_margin(&pixels, size) { None } else { Some(self.halo(radius)?) };
        let inner = if self.is_shaped { 0.0 } else { radius * f64::from(width) / f64::from(self.shown.width.max(1)) };
        let pixels = if inner < 0.5 { pixels } else { rounded(&pixels, size, inner)? };
        Ok(Looks { pixels, size, halo })
    }

    /// The shadow for corners with a radius of so many pixels, as small as it can be. It gets its size when it is shown.
    pub fn halo(&self, radius: f64) -> Result<Halo, InvalidArgument> {
        let (shadow, scale) = (self.edge.shadow, self.scale);
        let reach = (CORNER * radius).ceil() as i32 + (BLUR * shadow.sigma * scale).ceil() as i32;
        // One pixel between the ends can be stretched.
        let (wide, high) = (self.shown.width.clamp(1, 2 * reach + 1), self.shown.height.clamp(1, 2 * reach + 1));
        let (width, height) = (wide as usize, high as usize);
        let Padding { top, left, bottom, right } = Padding::around(shadow);
        let look = Look {
            scale,
            corner_radius: radius / scale,
            content_is_shaped: true,
            shadow: Cast { sigma: shadow.sigma, offset_y: shadow.offset_y, opacity: shadow.opacity },
            padding: Room { top, left, bottom, right },
            backdrop: Backdrop::None,
            stamp: None,
        };
        let nothing = vec![0; width * height * 4];
        let cast = Renderer::new(Image::new(&nothing, width, height, width * 4)?, &look)?;
        let canvas = cast.canvas();
        let mut pixels = vec![0; canvas.width * canvas.height * 4];
        cast.render(&mut pixels, canvas.width * 4)?;

        let solid = vec![u8::MAX; width * height * 4];
        let bare = Look { scale, corner_radius: radius / scale, ..Look::default() };
        let shape = Renderer::new(Image::new(&solid, width, height, width * 4)?, &bare)?;
        let mut line = vec![[0; 4]; width];
        for y in 0..height {
            shape.render_row(y, &mut line);
            let start = ((canvas.top + y) * canvas.width + canvas.left) * 4;
            let shadow = pixels[start..start + width * 4].as_chunks_mut::<4>().0;
            // The edge of the image lets a little through, and there it is as dark as next to it.
            for (pixel, _) in shadow.iter_mut().zip(&line).filter(|(_, covered)| covered[3] == u8::MAX) {
                *pixel = [0; 4];
            }
        }
        let size = Size { width: canvas.width as i32, height: canvas.height as i32 };
        let (left, top) = (canvas.left as i32, canvas.top as i32);
        let room = [left, top, size.width - left - wide, size.height - top - high];
        let (across, down) = ((wide - 1) / 2, (high - 1) / 2);
        let ends = [room[0] + across, room[1] + down, room[2] + wide - 1 - across, room[3] + high - 1 - down];
        Ok(Halo { pixels, size, room, ends })
    }
}

fn rounded(pixels: &[u8], size: Size, radius: f64) -> Result<Vec<u8>, InvalidArgument> {
    let (width, height) = (size.width as usize, size.height as usize);
    let image = Image::new(pixels, width, height, width * 4)?;
    let mut result = vec![0; width * height * 4];
    Renderer::new(image, &Look { corner_radius: radius, ..Look::default() })?.render(&mut result, width * 4)?;
    Ok(result)
}

/// Whether there is nothing at the edges, as in an image with a shadow of its own. Another one around that would look
/// like a frame.
pub fn has_margin(pixels: &[u8], size: Size) -> bool {
    let (width, height) = (size.width as usize, size.height as usize);
    let middles = [(width / 2, 0), (width / 2, height - 1), (0, height / 2), (width - 1, height / 2)];
    let is_clear = |&(x, y): &(usize, usize)| pixels.get((y * width + x) * 4 + 3).is_some_and(|&alpha| alpha < 128);
    width > 2 && height > 2 && middles.iter().all(is_clear)
}

#[cfg(test)]
mod tests {
    use screenshot_output::Shadow;

    use super::*;

    const EDGE: Edge = Edge { corner_radius: 16.0, shadow: Shadow { sigma: 10.0, offset_y: 9.0, opacity: 0.5 } };

    fn wanted(pixels: (u32, u32), shown: (i32, i32)) -> Wanted {
        let shown = Size { width: shown.0, height: shown.1 };
        Wanted { pixels, shown, edge: EDGE, is_shaped: false, scale: 1.0, zoom: 1.0 }
    }

    fn red((width, height): (u32, u32)) -> Vec<u8> {
        [0, 0, 255, 255].repeat(width as usize * height as usize)
    }

    /// The opacity of a pixel.
    fn at(halo: &Halo, x: i32, y: i32) -> u8 {
        halo.pixels[((y * halo.size.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn there_are_never_more_pixels_than_can_be_seen() {
        assert_eq!(wanted((400, 300), (400, 300)).size(), (400, 300));
        assert_eq!(wanted((400, 300), (200, 150)).size(), (200, 150));
        assert_eq!(wanted((400, 300), (1200, 900)).size(), (400, 300));
    }

    #[test]
    fn the_image_has_round_corners_and_nothing_else_changes() {
        let wanted = wanted((400, 300), (400, 300));
        let looks = wanted.make(red((400, 300))).unwrap();
        let pixels = looks.pixels.as_chunks::<4>().0;
        assert_eq!((pixels[0], pixels[200], pixels[150 * 400]), ([0; 4], [0, 0, 255, 255], [0, 0, 255, 255]));
        // A window keeps its own corners.
        let shaped = Wanted { is_shaped: true, ..wanted }.make(red((400, 300))).unwrap();
        assert!(shaped.pixels == red((400, 300)) && shaped.halo.is_some());
    }

    #[test]
    fn the_shadow_has_a_hole_where_the_image_is() {
        let halo = wanted((400, 300), (400, 300)).make(red((400, 300))).unwrap().halo.unwrap();
        // 28 points reach out on both sides, 19 above and 37 below.
        assert_eq!(halo.room, [28, 19, 28, 37]);
        // 25 for the corner and 35 for the blur on both sides, and one in between.
        assert_eq!(halo.size, Size { width: 121 + 56, height: 121 + 56 });
        assert_eq!(halo.ends, [88, 79, 88, 97]);
        let middle = halo.size.width / 2;
        assert_eq!(at(&halo, middle, 19 + 60), 0, "in the image");
        assert!(at(&halo, middle, 19 + 121) > 50, "right below it");
        assert!(at(&halo, 28, 19) > 0, "where its corner is round");
        assert!(at(&halo, middle, 0) < 8 && at(&halo, 0, 79) < 8, "where it ends");
    }

    #[test]
    fn the_shadow_of_a_small_image_fits_around_it() {
        let halo = wanted((50, 40), (50, 40)).make(red((50, 40))).unwrap().halo.unwrap();
        assert_eq!(halo.size, Size { width: 50 + 56, height: 40 + 56 });
        assert_eq!(halo.ends[0] + 1 + halo.ends[2], halo.size.width);
        assert_eq!(halo.ends[1] + 1 + halo.ends[3], halo.size.height);
    }

    #[test]
    fn an_image_with_a_shadow_gets_no_other() {
        let mut pixels = vec![0; 40 * 30 * 4];
        pixels[(15 * 40 + 20) * 4..][..4].fill(255);
        let looks = Wanted { is_shaped: true, ..wanted((40, 30), (40, 30)) }.make(pixels.clone()).unwrap();
        assert!(looks.halo.is_none() && looks.pixels == pixels);
    }
}
