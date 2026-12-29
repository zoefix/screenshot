use super::*;
use crate::pixel::Pixel;

const WHITE: [u8; 3] = [255; 3];
const BLUE: [u8; 3] = [0, 122, 255];
const GREY: [u8; 3] = [200; 3];

/// A drawn screen. Positions and lengths are points, `scale` pixels each.
pub(super) struct Screen {
    pixels: Vec<Pixel>,
    width: usize,
    height: usize,
    pub(super) scale: usize,
}

impl Screen {
    pub(super) fn new(width: usize, height: usize, scale: usize, color: [u8; 3]) -> Self {
        let (width, height) = (width * scale, height * scale);
        let [red, green, blue] = color;
        Self { pixels: vec![[blue, green, red, 255]; width * height], width, height, scale }
    }

    pub(super) fn image(&self) -> Image<'_> {
        Image::new(self.pixels.as_flattened(), self.width, self.height, self.width * 4).unwrap()
    }

    /// Fills a rectangle `[x, y, width, height]` with smoothly rounded corners.
    pub(super) fn fill(&mut self, rect: [usize; 4], radius: usize, color: [u8; 3]) {
        let [left, top, width, height] = rect.map(|length| length * self.scale);
        let radius = (radius * self.scale) as f64;
        let [red, green, blue] = color;
        for y in 0..height {
            for x in 0..width {
                // How far a sample is beyond the center of the nearest corner, in one direction.
                let beyond = |pixel: usize, sample: usize, length: usize| {
                    let position = pixel as f64 + (sample as f64 + 0.5) / 4.0;
                    (radius - position.min(length as f64 - position)).max(0.0)
                };
                let inside =
                    |sample: &usize| beyond(x, sample % 4, width).hypot(beyond(y, sample / 4, height)) <= radius;
                let covered = (0..16).filter(inside).count() as u32;
                let pixel = &mut self.pixels[(top + y) * self.width + left + x];
                for (channel, color) in pixel.iter_mut().zip([blue, green, red]) {
                    *channel = ((u32::from(*channel) * (16 - covered) + u32::from(color) * covered + 8) / 16) as u8;
                }
            }
        }
    }

    /// Fills a rectangle with random colors, like the texture of a photo.
    pub(super) fn scatter(&mut self, rect: [usize; 4]) {
        let [left, top, width, height] = rect.map(|length| length * self.scale);
        let mut state = 0x2545_F491_u32;
        for y in top..top + height {
            for x in left..left + width {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                let [blue, green, red, _] = state.to_le_bytes();
                self.pixels[y * self.width + x] = [blue, green, red, 255];
            }
        }
    }

    /// The boxes around a point, in points.
    fn boxes(&self, x: usize, y: usize) -> Vec<[usize; 4]> {
        self.boxes_within(x, y, [0, 0, self.width / self.scale, self.height / self.scale])
    }

    fn boxes_within(&self, x: usize, y: usize, bounds: [usize; 4]) -> Vec<[usize; 4]> {
        let map = ElementMap::new(&self.image(), self.scale as f64).unwrap();
        let pixels = |points: usize| (points * self.scale) as i32;
        let [left, top, width, height] = bounds.map(pixels);
        let boxes = map.at(pixels(x), pixels(y), Rect { x: left, y: top, width, height });
        for pair in boxes.windows(2) {
            assert!(pair[1].contains(&pair[0]) && pair[1] != pair[0], "{pair:?} are not nested");
        }
        let points = |pixels: i32| {
            let pixels = pixels as usize;
            assert!(pixels.is_multiple_of(self.scale), "{boxes:?} are not on whole points");
            pixels / self.scale
        };
        boxes.iter().map(|rect| [rect.x, rect.y, rect.width, rect.height].map(points)).collect()
    }
}

/// Draws the same scene for an ordinary and for a Retina screen.
fn at_both_scales(check: impl Fn(usize)) {
    check(1);
    check(2);
}

#[test]
fn finds_a_filled_button() {
    at_both_scales(|scale| {
        let mut screen = Screen::new(300, 200, scale, WHITE);
        screen.fill([100, 80, 100, 32], 8, BLUE);
        assert_eq!(screen.boxes(150, 96), [[100, 80, 100, 32]]);
        assert_eq!(screen.boxes(102, 82), [[100, 80, 100, 32]], "in the corner");
    });
}

#[test]
fn an_outline_belongs_to_its_field() {
    at_both_scales(|scale| {
        let mut screen = Screen::new(300, 120, scale, WHITE);
        screen.fill([60, 50, 200, 28], 6, GREY);
        screen.fill([61, 51, 198, 26], 5, WHITE);
        assert_eq!(screen.boxes(160, 64), [[60, 50, 200, 28]]);
    });
}

#[test]
fn finds_a_card_that_is_hardly_darker() {
    at_both_scales(|scale| {
        let mut screen = Screen::new(300, 200, scale, WHITE);
        screen.fill([40, 30, 220, 140], 12, [247; 3]);
        assert_eq!(screen.boxes(150, 100), [[40, 30, 220, 140]]);
    });
}

#[test]
fn finds_boxes_inside_each_other() {
    let (button, card, panel) = ([100, 180, 100, 30], [60, 60, 280, 180], [20, 20, 360, 260]);
    at_both_scales(|scale| {
        let mut screen = Screen::new(400, 300, scale, WHITE);
        screen.fill(panel, 0, [240; 3]);
        screen.fill(card, 10, WHITE);
        screen.fill(button, 6, BLUE);
        assert_eq!(screen.boxes(150, 195), [button, card, panel]);
        assert_eq!(screen.boxes(300, 100), [card, panel]);
        assert_eq!(screen.boxes(30, 30), [panel]);
        assert!(screen.boxes(5, 5).is_empty());

        assert_eq!(screen.boxes_within(150, 195, [50, 50, 300, 200]), [button, card]);
        assert_eq!(screen.boxes_within(150, 195, card), [button], "the bounds themselves are no news");
        assert!(screen.boxes_within(150, 195, [0, 0, 100, 100]).is_empty(), "outside of the bounds");
    });
}

#[test]
fn finds_capsules_and_circles() {
    at_both_scales(|scale| {
        let mut screen = Screen::new(200, 120, scale, WHITE);
        screen.fill([30, 20, 80, 22], 11, BLUE);
        screen.fill([130, 60, 28, 28], 14, BLUE);
        assert_eq!(screen.boxes(70, 31), [[30, 20, 80, 22]]);
        assert_eq!(screen.boxes(144, 74), [[130, 60, 28, 28]]);
    });
}

#[test]
fn finds_an_image() {
    at_both_scales(|scale| {
        let mut screen = Screen::new(320, 220, scale, WHITE);
        screen.scatter([80, 60, 160, 100]);
        assert_eq!(screen.boxes(160, 110), [[80, 60, 160, 100]]);
    });
}

#[test]
fn a_table_is_made_of_cells() {
    at_both_scales(|scale| {
        let mut screen = Screen::new(400, 220, scale, WHITE);
        for y in [40, 80, 120, 160] {
            screen.fill([50, y, 301, 1], 0, GREY);
        }
        for x in [50, 150, 250, 350] {
            screen.fill([x, 40, 1, 121], 0, GREY);
        }
        assert_eq!(screen.boxes(200, 100), [[150, 80, 101, 41], [50, 40, 301, 121]]);
    });
}

#[test]
fn the_bounds_complete_what_they_cut_off() {
    at_both_scales(|scale| {
        let mut window = Screen::new(400, 250, scale, WHITE);
        window.fill([0, 0, 120, 250], 0, [240; 3]);
        assert_eq!(window.boxes(60, 100), [[0, 0, 120, 250]], "the sidebar");
        assert_eq!(window.boxes(300, 100), [[120, 0, 280, 250]], "the content");

        let mut list = Screen::new(300, 240, scale, WHITE);
        for y in [60, 100, 140] {
            list.fill([0, y, 300, 1], 0, GREY);
        }
        assert_eq!(list.boxes(150, 120), [[0, 101, 300, 39]], "a row between two lines");
    });
}

#[test]
fn proposes_nothing_where_there_is_no_box() {
    at_both_scales(|scale| {
        let mut noise = Screen::new(160, 120, scale, WHITE);
        noise.scatter([0, 0, 160, 120]);
        assert!(noise.boxes(80, 60).is_empty());

        let mut gradient = Screen::new(200, 200, scale, WHITE);
        for y in 0..200 {
            gradient.fill([0, y, 200, 1], 0, [30 + (y / 2) as u8, 255 - y as u8, 90]);
        }
        assert!(gradient.boxes(100, 100).is_empty());

        let mut tiny = Screen::new(200, 200, scale, WHITE);
        tiny.fill([100, 80, 10, 10], 0, BLUE);
        assert!(tiny.boxes(105, 85).is_empty());
    });
}

#[test]
fn text_is_not_made_of_boxes() {
    at_both_scales(|scale| {
        let mut screen = Screen::new(220, 140, scale, WHITE);
        for (row, column) in (0..5).flat_map(|row| (0..12).map(move |column| (row, column))) {
            let (x, y) = (20 + column * 14, 20 + row * 20);
            screen.fill([x, y, 12, 12], 0, [0; 3]);
            screen.fill([x + 1, y + 1, 10, 10], 0, WHITE);
        }
        assert!(screen.boxes(96, 66).is_empty(), "in a letter");
        assert!(screen.boxes(103, 73).is_empty(), "between letters");
    });
}

#[test]
fn rejects_what_is_no_screen() {
    let screen = Screen::new(10, 10, 1, WHITE);
    for scale in [0.0, -1.0, 100.0, f64::NAN, f64::INFINITY] {
        assert!(ElementMap::new(&screen.image(), scale).is_err());
    }
    let map = ElementMap::new(&screen.image(), 1.0).unwrap();
    let everything = Rect { x: i32::MIN, y: i32::MIN, width: i32::MAX, height: i32::MAX };
    assert!(map.at(5, 5, everything).is_empty());
    assert!(map.at(i32::MAX, i32::MIN, Rect { x: 0, y: 0, width: -5, height: i32::MAX }).is_empty());
}
