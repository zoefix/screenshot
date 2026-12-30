use std::ops::Range;

use super::backdrop::BackdropPainter;
use super::shadow::{ShadowPainter, Shape};
use super::{Canvas, Look, MAX_RADIUS, Stamp, corner};
use crate::image::{Image, InvalidArgument};
use crate::parallel;
use crate::pixel::{self, Pixel};

/// Rows a thread takes at a time, and pixels that are worth a thread.
const BAND: usize = 64;
const SHARE: usize = 1 << 18;

/// Draws the finished look of an image. Every row can be drawn on its own, in any order and from any thread.
#[derive(Debug)]
pub struct Renderer<'a> {
    content: Image<'a>,
    canvas: Canvas,
    /// What the rounded top left corner leaves of the content, `corner` pixels square.
    mask: Vec<u8>,
    corner: usize,
    shadow: Option<ShadowPainter>,
    backdrop: BackdropPainter<'a>,
    stamp: Option<Stamp<'a>>,
}

impl<'a> Renderer<'a> {
    pub fn new(content: Image<'a>, look: &Look<'a>) -> Result<Self, InvalidArgument> {
        let (width, height) = (content.width(), content.height());
        let canvas = look.canvas(width, height)?;
        // Two corners never share a pixel.
        let half = width.min(height) / 2;
        let radius = (look.corner_radius * look.scale).min(half as f64 / corner::EXTENT);
        if radius > MAX_RADIUS {
            return Err(InvalidArgument);
        }
        let corner = ((radius * corner::EXTENT).ceil() as usize).min(half);
        let coverage = corner::coverage(radius, corner);
        let shadow = (look.shadow.opacity > 0.0).then(|| {
            let offset = (look.shadow.offset_y * look.scale).round() as isize;
            let (left, top) = (canvas.left as isize, canvas.top as isize + offset);
            let shape = Shape { left, top, width, height, corner, coverage: &coverage };
            let sigma = look.shadow.sigma * look.scale;
            ShadowPainter::new(shape, (canvas.width, canvas.height), sigma, look.shadow.opacity)
        });
        let corner = if look.content_is_shaped { 0 } else { corner };
        Ok(Self {
            content,
            canvas,
            mask: coverage.iter().take(corner * corner).map(|covered| (covered * 255.0).round() as u8).collect(),
            corner,
            shadow,
            backdrop: BackdropPainter::new(look.backdrop, canvas.width, canvas.height),
            stamp: look.stamp,
        })
    }

    pub fn canvas(&self) -> Canvas {
        self.canvas
    }

    /// Whether every pixel of the finished image is opaque.
    pub fn is_opaque(&self) -> bool {
        let bare = self.canvas.width == self.content.width() && self.canvas.height == self.content.height();
        self.backdrop.is_opaque() || (bare && self.corner == 0 && self.content.is_opaque())
    }

    /// Draws row `y` into `out`, which is as wide as the canvas.
    pub fn render_row(&self, y: usize, out: &mut [Pixel]) {
        match y.checked_sub(self.canvas.top).filter(|&line| line < self.content.height()) {
            Some(line) => self.paint_content(y, line, out),
            None => self.paint_background(y, 0..out.len(), out),
        }
        if let Some(stamp) = &self.stamp {
            stamp.paint(y, out);
        }
    }

    /// Draws row `y` with this line of the content in it.
    fn paint_content(&self, y: usize, line: usize, out: &mut [Pixel]) {
        let (left, content) = (self.canvas.left, self.content.row(line));
        let mask = self.mask_row(line);
        let middle = mask.len()..content.len() - mask.len();
        let solid = solid_part(content, middle.clone());

        self.paint_background(y, 0..left + solid.start, out);
        self.paint_background(y, left + solid.end..out.len(), out);
        let out = &mut out[left..left + content.len()];
        out[solid.clone()].copy_from_slice(&content[solid.clone()]);
        blend(&mut out[middle.start..solid.start], &content[middle.start..solid.start]);
        blend(&mut out[solid.end..middle.end], &content[solid.end..middle.end]);
        blend_masked(&mut out[..middle.start], &content[..middle.start], mask.iter());
        blend_masked(&mut out[middle.end..], &content[middle.end..], mask.iter().rev());
    }

    /// Draws some rows into `out`, `stride` bytes apart. The first of them goes to the beginning of `out`.
    pub fn render_rows(&self, rows: Range<usize>, out: &mut [u8], stride: usize) {
        let length = self.canvas.width * size_of::<Pixel>();
        for (y, row) in rows.zip(out.chunks_mut(stride)) {
            self.render_row(y, row[..length].as_chunks_mut().0);
        }
    }

    /// Draws everything on several threads.
    pub fn render(&self, out: &mut [u8], stride: usize) -> Result<(), InvalidArgument> {
        let Canvas { width, height, .. } = self.canvas;
        let length = Image::byte_length(width, height, stride)?;
        let out = out.get_mut(..length).ok_or(InvalidArgument)?;
        let bands = out.chunks_mut(stride.saturating_mul(BAND)).enumerate();
        parallel::for_each(parallel::workers(width * height, SHARE), bands, || {
            move |(band, out): (usize, &mut [u8])| {
                let first = band * BAND;
                self.render_rows(first..height.min(first + BAND), out, stride);
            }
        });
        Ok(())
    }

    /// The mask at both ends of a content row, seen from the nearer edge. Empty between the corners.
    fn mask_row(&self, line: usize) -> &[u8] {
        let distance = line.min(self.content.height() - 1 - line);
        if distance < self.corner { &self.mask[distance * self.corner..][..self.corner] } else { &[] }
    }

    fn paint_background(&self, y: usize, columns: Range<usize>, out: &mut [Pixel]) {
        let out = &mut out[columns.clone()];
        self.backdrop.paint(y, columns.clone(), out);
        if let Some(shadow) = &self.shadow {
            shadow.paint(y, columns, out);
        }
    }
}

/// The part of `range` that hides everything behind it: all but translucent ends, or nothing where there are holes.
fn solid_part(row: &[Pixel], range: Range<usize>) -> Range<usize> {
    let part = &row[range.clone()];
    let solid = |pixel: &Pixel| pixel[3] == u8::MAX;
    if let (Some(first), Some(last)) = (part.iter().position(solid), part.iter().rposition(solid))
        && pixel::is_opaque(&part[first..=last])
    {
        return range.start + first..range.start + last + 1;
    }
    range.start..range.start
}

fn blend(out: &mut [Pixel], content: &[Pixel]) {
    for (below, above) in out.iter_mut().zip(content) {
        *below = pixel::over(*above, *below);
    }
}

fn blend_masked<'m>(out: &mut [Pixel], content: &[Pixel], mask: impl Iterator<Item = &'m u8>) {
    for ((below, above), strength) in out.iter_mut().zip(content).zip(mask) {
        *below = pixel::over(pixel::fade(*above, *strength), *below);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{Backdrop, ColorStop, Padding, Shadow};

    const GREY: Pixel = [90, 100, 110, 255];

    /// Pixels that all differ, so nothing can end up in the wrong place unnoticed.
    fn pattern(width: usize, height: usize, alpha: u8) -> Vec<u8> {
        let mut data = Vec::new();
        for y in 0..height {
            for x in 0..width {
                data.extend([(x % 97) as u8, (y % 89) as u8, ((x + y) % 61) as u8, alpha]);
            }
        }
        data
    }

    fn rendered(content: &[u8], width: usize, height: usize, look: &Look<'_>) -> (Canvas, Vec<Pixel>) {
        let renderer = Renderer::new(Image::new(content, width, height, width * 4).unwrap(), look).unwrap();
        let canvas = renderer.canvas();
        let mut out = vec![0; canvas.width * canvas.height * 4];
        renderer.render(&mut out, canvas.width * 4).unwrap();
        (canvas, out.as_chunks::<4>().0.to_vec())
    }

    #[test]
    fn a_plain_look_changes_nothing() {
        for alpha in [255, 200, 0] {
            let content = pattern(31, 17, alpha);
            let (canvas, out) = rendered(&content, 31, 17, &Look::default());
            assert_eq!((canvas.width, canvas.height), (31, 17));
            assert_eq!(out.as_flattened(), content);
        }
    }

    #[test]
    fn rounds_all_four_corners_alike() {
        let content = GREY.repeat(80 * 60);
        let look = Look { corner_radius: 10.0, scale: 2.0, ..Look::default() };
        let (_, out) = rendered(&content, 80, 60, &look);
        for y in 0..60 {
            for x in 0..80 {
                let pixel = out[y * 80 + x];
                assert_eq!(pixel, out[y * 80 + 79 - x]);
                assert_eq!(pixel, out[(59 - y) * 80 + x]);
            }
        }
        assert_eq!(out[0], [0; 4]);
        assert_eq!(out[40], GREY);
        assert_eq!(out[30 * 80], GREY);
        assert!(out.iter().any(|pixel| (1..255).contains(&pixel[3])), "the edge is smooth");
        assert!(out.iter().all(|pixel| pixel[..3].iter().all(|channel| *channel <= pixel[3])), "premultiplied");
    }

    #[test]
    fn corners_of_small_images_never_overlap() {
        for (width, height) in [(1, 1), (2, 9), (7, 5), (40, 3)] {
            let content = GREY.repeat(width * height);
            let look = Look { corner_radius: 1000.0, ..Look::default() };
            let (_, out) = rendered(&content, width, height, &look);
            assert_eq!(out[height / 2 * width + width / 2], GREY, "{width} × {height}");
        }
    }

    #[test]
    fn shaped_content_keeps_its_own_corners() {
        let mut content = GREY.repeat(50 * 50);
        content[..4].fill(0);
        content[4..8].copy_from_slice(&[45, 50, 55, 128]);
        let look = Look {
            corner_radius: 12.0,
            content_is_shaped: true,
            shadow: Shadow { sigma: 5.0, offset_y: 0.0, opacity: 1.0 },
            padding: Padding { top: 20.0, left: 20.0, bottom: 20.0, right: 20.0 },
            ..Look::default()
        };
        let (canvas, out) = rendered(&content, 50, 50, &look);
        let at = |x: usize, y: usize| out[(y + 20) * canvas.width + x + 20];
        assert_eq!(at(2, 0), GREY);
        assert_eq!(at(49, 49), GREY);
        // The shadow shows through the hole and the translucent pixel next to it.
        let [.., shadow] = at(0, 0);
        assert!((10..100).contains(&shadow));
        assert_eq!(at(0, 0), [0, 0, 0, shadow]);
        assert_eq!(at(1, 0)[..3], [45, 50, 55]);
        assert!(at(1, 0)[3] > 128);
    }

    #[test]
    fn stacks_backdrop_shadow_and_content() {
        let white = [ColorStop { position: 0.0, red: 255, green: 255, blue: 255, alpha: 255 }];
        let look = Look {
            shadow: Shadow { sigma: 0.0, offset_y: 3.0, opacity: 0.4 },
            padding: Padding { top: 5.0, left: 5.0, bottom: 5.0, right: 5.0 },
            backdrop: Backdrop::Colors { stops: &white, angle: 0.0 },
            ..Look::default()
        };
        let (canvas, out) = rendered(&GREY.repeat(100), 10, 10, &look);
        let column: Vec<u8> = (0..canvas.height).map(|y| out[y * canvas.width + 10][0]).collect();
        let expected: Vec<u8> = [vec![255; 5], vec![90; 10], vec![153; 3], vec![255; 2]].concat();
        assert_eq!(column, expected);
        assert!(out.iter().all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn a_stamp_lies_over_everything_else() {
        let paper = [ColorStop { position: 0.0, red: 250, green: 240, blue: 230, alpha: 255 }];
        let look = Look {
            corner_radius: 3.0,
            shadow: Shadow { sigma: 1.0, offset_y: 1.0, opacity: 0.5 },
            padding: Padding { top: 4.0, left: 4.0, bottom: 4.0, right: 4.0 },
            backdrop: Backdrop::Colors { stops: &paper, angle: 0.0 },
            ..Look::default()
        };
        let content = GREY.repeat(12 * 12);
        let (canvas, before) = rendered(&content, 12, 12, &look);
        // Half black, from the last two rows of the content into the padding below it.
        let data = [0, 0, 0, 128].repeat(5 * 4);
        let stamp = Image::new(&data, 5, 4, 20).unwrap();
        let (_, after) = rendered(&content, 12, 12, &look.stamped(stamp, 7, 14));
        for (index, (before, after)) in before.into_iter().zip(after).enumerate() {
            let (x, y) = (index % canvas.width, index / canvas.width);
            let is_covered = (7..12).contains(&x) && (14..18).contains(&y);
            assert_eq!(after, if is_covered { pixel::over([0, 0, 0, 128], before) } else { before }, "{x}, {y}");
        }
    }

    #[test]
    fn rows_can_be_drawn_in_pieces() {
        let content = pattern(300, 200, 255);
        let text = pattern(90, 12, 90);
        let stops = [
            ColorStop { position: 0.0, red: 20, green: 40, blue: 200, alpha: 255 },
            ColorStop { position: 1.0, red: 250, green: 140, blue: 100, alpha: 180 },
        ];
        let look = Look {
            scale: 2.0,
            corner_radius: 16.0,
            shadow: Shadow { sigma: 20.0, offset_y: 18.0, opacity: 0.715 },
            padding: Padding { top: 38.0, left: 56.0, bottom: 74.0, right: 56.0 },
            backdrop: Backdrop::Colors { stops: &stops, angle: 40.0 },
            ..Look::default()
        };
        let look = look.stamped(Image::new(&text, 90, 12, 360).unwrap(), 200, 290);
        let (canvas, whole) = rendered(&content, 300, 200, &look);
        let renderer = Renderer::new(Image::new(&content, 300, 200, 1200).unwrap(), &look).unwrap();
        let stride = canvas.width * 4 + 24;
        for rows in [0..1, 70..90, 270..300, canvas.height - 1..canvas.height] {
            let mut out = vec![7; rows.len() * stride];
            renderer.render_rows(rows.clone(), &mut out, stride);
            for (y, row) in rows.zip(out.chunks_exact(stride)) {
                assert_eq!(row[..canvas.width * 4], *whole[y * canvas.width..][..canvas.width].as_flattened());
                assert_eq!(row[canvas.width * 4..], [7; 24], "the padding stays as it was");
            }
        }
    }

    #[test]
    fn knows_whether_the_result_is_opaque() {
        let (solid, faint) = (pattern(20, 20, 255), pattern(20, 20, 254));
        let opaque = |content: &[u8], look: &Look<'_>| {
            Renderer::new(Image::new(content, 20, 20, 80).unwrap(), look).unwrap().is_opaque()
        };
        let stops = [ColorStop { position: 0.0, red: 1, green: 2, blue: 3, alpha: 255 }];
        let backdrop = Look { backdrop: Backdrop::Colors { stops: &stops, angle: 0.0 }, ..Look::default() };
        assert!(opaque(&solid, &Look::default()));
        assert!(!opaque(&faint, &Look::default()));
        assert!(!opaque(&solid, &Look { corner_radius: 4.0, ..Look::default() }));
        assert!(!opaque(&solid, &Look { padding: Padding { top: 1.0, ..Padding::default() }, ..Look::default() }));
        assert!(opaque(&faint, &Look { corner_radius: 4.0, ..backdrop }));
        let stamp = Image::new(&faint, 20, 20, 80).unwrap();
        assert!(opaque(&solid, &backdrop.stamped(stamp, 0, 0)));
        assert!(!opaque(&faint, &Look::default().stamped(stamp, 0, 0)));
    }

    #[test]
    fn refuses_a_buffer_that_is_too_small() {
        let content = pattern(8, 8, 255);
        let renderer = Renderer::new(Image::new(&content, 8, 8, 32).unwrap(), &Look::default()).unwrap();
        assert_eq!(renderer.render(&mut [0; 255], 32), Err(InvalidArgument));
        assert_eq!(renderer.render(&mut [0; 512], 31), Err(InvalidArgument));
    }
}
