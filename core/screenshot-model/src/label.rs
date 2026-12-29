//! What people read: texts, counters and stamps.

use kurbo::{Point, Rect, Size, Vec2};

use crate::area::scaled;
use crate::geometry::{LIMIT, bounded, placed, snap, snapped, square};
use crate::path::{ellipse, rounded};
use crate::picture::MarkCommand;
use crate::selection::MarkDirection;
use crate::style::{BLACK, MarkAlignment, MarkStyle, MarkTool, WHITE, fitting_size};

/// The longest text, in bytes.
pub(crate) const MAX_TEXT: usize = 100_000;

/// The height of a line as a multiple of the size of its text, as long as the platform has not measured it.
const LINE_HEIGHT: f64 = 1.2;

/// The background of a text: the radius of its corners, and the room around the text. In multiples of its size.
const CORNER: f64 = 0.35;
const PADDING: Vec2 = Vec2::new(0.5, 0.3);

/// The width of the ring around a counter, as a share of its diameter.
const RING: f64 = 0.09;

/// The room for a stamp, which is a little wider than high, as a multiple of its size.
const STAMP_WIDTH: f64 = 1.4;

/// A text and the room it takes, which only the platform can tell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Label {
    pub text: String,
    /// On the upper edge, at the side the text is aligned to. It stays where it is when the text gets longer.
    anchor: Point,
    size: Size,
    /// The size of what the text is about to become, while it is being typed.
    typed: Option<Size>,
    /// Whether the size is that of the platform and not an estimate.
    is_measured: bool,
}

impl Label {
    /// An empty text whose first line has its middle at a point.
    pub(crate) fn new(at: Point, size: f64) -> Self {
        let height = line_height(size);
        let anchor = placed(at - Vec2::new(0.0, height / 2.0));
        Self { text: String::new(), anchor, size: Size::new(0.0, height), typed: None, is_measured: false }
    }

    /// A text that was saved with this area. The fonts may be others now.
    pub(crate) fn restored(text: String, area: Rect, alignment: MarkAlignment) -> Self {
        let size = measured(area.width(), area.height());
        let anchor = snapped(Point::new(area.x0 + share(alignment) * size.width, area.y0));
        Self { text, anchor, size, typed: None, is_measured: false }
    }

    /// The box around the text.
    pub(crate) fn area(&self, alignment: MarkAlignment) -> Rect {
        let size = self.shown_size();
        let origin = Point::new(self.anchor.x - share(alignment) * size.width, self.anchor.y);
        Rect::from_origin_size(origin, size)
    }

    /// The box around everything there is to see, a background included.
    pub(crate) fn frame(&self, style: &MarkStyle) -> Rect {
        let padding = if style.has_background { PADDING * style.size } else { Vec2::ZERO };
        self.area(style.alignment).inflate(padding.x, padding.y)
    }

    pub(crate) fn commands(&self, style: &MarkStyle) -> Vec<MarkCommand> {
        let text = |color, shadow| MarkCommand::Text {
            area: self.area(style.alignment).into(),
            text: self.text.clone(),
            size: style.size,
            color,
            alignment: style.alignment,
            shadow,
        };
        if !style.has_background {
            return vec![text(style.color, true)];
        }
        let background = rounded(self.frame(style), CORNER * style.size);
        vec![MarkCommand::fill(background, style.color, true), text(readable_on(style.color), false)]
    }

    /// Another text in the same place, and the room it takes.
    pub(crate) fn with_text(&self, text: &str, width: f64, height: f64) -> Self {
        let size = measured(width, height);
        Self { text: text.to_owned(), anchor: self.anchor, size, typed: None, is_measured: true }
    }

    /// Takes over what the platform has measured. After a change this corrects an estimate. Everything that follows is
    /// about a text which is still being typed, and does not belong to this one.
    pub(crate) fn measure(&mut self, width: f64, height: f64) {
        let size = measured(width, height);
        if self.is_measured {
            self.typed = (size != self.size).then_some(size);
        } else {
            (self.size, self.typed, self.is_measured) = (size, None, true);
        }
    }

    /// Forgets what was typed.
    pub(crate) fn settle(&mut self) {
        self.typed = None;
    }

    /// The same text with its middle at another point.
    pub(crate) fn centered(&self, at: Point, alignment: MarkAlignment) -> Self {
        let size = self.shown_size();
        let way = Vec2::new((share(alignment) - 0.5) * size.width, -0.5 * size.height);
        Self { anchor: snapped(at + way), ..self.clone() }
    }

    /// Follows a change of the style. Neither the upper edge nor the one the text is aligned to moves.
    pub(crate) fn restyled(&self, old: &MarkStyle, new: &MarkStyle) -> Self {
        let way = Vec2::new((share(new.alignment) - share(old.alignment)) * self.shown_size().width, 0.0);
        let label = Self { anchor: snapped(self.anchor + way), ..self.clone() };
        label.grown(new.size / old.size)
    }

    /// Pulls a corner of the frame to a point. Returns the size of the text from then on.
    pub(crate) fn pull(&mut self, corner: MarkDirection, to: Point, from_center: bool, style: &MarkStyle) -> f64 {
        let limit = |factor: f64| fitting_size(MarkTool::Text, style.size * factor) / style.size;
        let (factor, center) = scaled(self.frame(style), corner, to, from_center, limit);
        *self = self.grown(factor).centered(center, style.alignment);
        snap(style.size * factor)
    }

    /// Estimates the room for a larger or smaller size of the text.
    fn grown(&self, factor: f64) -> Self {
        if factor == 1.0 {
            return self.clone();
        }
        let grown = |size: Size| measured(size.width * factor, size.height * factor);
        Self { size: grown(self.size), typed: self.typed.map(grown), is_measured: false, ..self.clone() }
    }

    fn shown_size(&self) -> Size {
        self.typed.unwrap_or(self.size)
    }
}

/// A number in a circle with a white ring around it.
pub(crate) fn counter(center: Point, style: &MarkStyle) -> Vec<MarkCommand> {
    let size = style.size * if style.number < 100 { 0.56 } else { 0.42 };
    let number = single_line(center, style.size, style.number.to_string(), size, readable_on(style.color));
    let ring = ellipse(square(center, 2.0 * counter_radius(style)));
    let circle = ellipse(square(center, style.size));
    vec![MarkCommand::fill(ring, WHITE, true), MarkCommand::fill(circle, style.color, false), number]
}

/// How far a counter reaches from its center, the ring included.
pub(crate) fn counter_radius(style: &MarkStyle) -> f64 {
    (0.5 + RING) * style.size
}

pub(crate) fn stamp(center: Point, style: &MarkStyle) -> Vec<MarkCommand> {
    vec![single_line(center, STAMP_WIDTH * style.size, style.stamp.clone(), style.size, BLACK)]
}

/// A line of text with its middle at a point. Its area has whole points as sides, which keeps it sharp on a layer of
/// its own. So that it still sits exactly in the middle, its size is that of a line of this height.
fn single_line(center: Point, width: f64, text: String, size: f64, color: u32) -> MarkCommand {
    let height = line_height(size);
    MarkCommand::Text {
        area: Rect::from_center_size(center, (width.round(), height)).into(),
        text,
        size: snap(height / LINE_HEIGHT),
        color,
        alignment: MarkAlignment::Center,
        shadow: false,
    }
}

fn line_height(size: f64) -> f64 {
    (LINE_HEIGHT * size).round()
}

/// Where the anchor of a text is, as a share of its width.
fn share(alignment: MarkAlignment) -> f64 {
    match alignment {
        MarkAlignment::Leading => 0.0,
        MarkAlignment::Center => 0.5,
        MarkAlignment::Trailing => 1.0,
    }
}

/// A size from outside. Its halves are hundredths, too, or the middle of a text could not be turned back and forth.
fn measured(width: f64, height: f64) -> Size {
    let side = |length: f64| 2.0 * bounded(length / 2.0, 0.0, LIMIT, 0.0);
    Size::new(side(width), side(height))
}

/// Black or white, whichever reads better on a color. Where they change is the lightness on which both have the same
/// contrast by the formula of APCA. Other than the older one of WCAG it agrees with the eye on strong colors.
fn readable_on(color: u32) -> u32 {
    let [_, red, green, blue] = color.to_be_bytes().map(|channel| (f64::from(channel) / 255.0).powf(2.4));
    if 0.2126 * red + 0.7152 * green + 0.0722 * blue > 0.342 { BLACK } else { WHITE }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::MarkArea;
    use crate::style::mark_style;

    const LEADING: MarkAlignment = MarkAlignment::Leading;

    fn text_style(size: f64, alignment: MarkAlignment, has_background: bool) -> MarkStyle {
        MarkStyle { size, alignment, has_background, ..mark_style(MarkTool::Text) }
    }

    fn hello() -> Label {
        Label::new(Point::new(100.0, 50.0), 20.0).with_text("Hello", 60.0, 24.0)
    }

    #[test]
    fn the_first_line_has_its_middle_at_the_point() {
        let empty = Label::new(Point::new(100.0, 50.0), 20.0);
        assert_eq!(empty.area(LEADING), Rect::new(100.0, 38.0, 100.0, 62.0));
        for (alignment, left) in [(LEADING, 100.0), (MarkAlignment::Center, 70.0), (MarkAlignment::Trailing, 40.0)] {
            assert_eq!(hello().area(alignment), Rect::new(left, 38.0, left + 60.0, 62.0));
            let two_lines = hello().with_text("Hello\nthere", 60.0, 48.0);
            assert_eq!(two_lines.area(alignment), Rect::new(left, 38.0, left + 60.0, 86.0));
        }
    }

    #[test]
    fn a_text_stands_on_the_image_or_on_a_background() {
        let plain = MarkCommand::Text {
            area: MarkArea { x: 100.0, y: 38.0, width: 60.0, height: 24.0 },
            text: "Hello".to_owned(),
            size: 20.0,
            color: 0xFF453A,
            alignment: LEADING,
            shadow: true,
        };
        assert_eq!(hello().commands(&text_style(20.0, LEADING, false)), [plain]);

        let commands = hello().commands(&text_style(20.0, LEADING, true));
        let [MarkCommand::Fill { path, color: 0xFF453A, shadow: true, .. }, MarkCommand::Text { color, shadow, .. }] =
            &commands[..]
        else {
            panic!("{commands:?}")
        };
        assert_eq!(path.bounds(), Rect::new(90.0, 32.0, 170.0, 68.0));
        assert_eq!((*color, *shadow), (WHITE, false));
    }

    #[test]
    fn what_is_measured_first_is_a_correction_and_then_belongs_to_the_next_text() {
        let mut label = hello().restyled(&text_style(20.0, LEADING, false), &text_style(40.0, LEADING, false));
        assert_eq!(label.area(LEADING), Rect::new(100.0, 38.0, 220.0, 86.0));
        label.measure(125.0, 47.0);
        assert_eq!(label.area(LEADING), Rect::new(100.0, 38.0, 225.0, 85.0));

        label.measure(300.0, 47.0);
        assert_eq!(label.area(LEADING), Rect::new(100.0, 38.0, 400.0, 85.0));
        label.settle();
        assert_eq!(label.area(LEADING), Rect::new(100.0, 38.0, 225.0, 85.0));

        label.measure(f64::NAN, f64::INFINITY);
        assert_eq!(label.area(LEADING), Rect::new(100.0, 38.0, 100.0, 38.0 + 2.0 * LIMIT));
    }

    #[test]
    fn stays_in_place_when_its_style_changes() {
        let (leading, trailing) = (text_style(20.0, LEADING, false), text_style(20.0, MarkAlignment::Trailing, false));
        let label = hello().restyled(&leading, &trailing);
        assert_eq!(label.area(MarkAlignment::Trailing), hello().area(LEADING));
        let larger = label.restyled(&trailing, &text_style(30.0, MarkAlignment::Trailing, false));
        assert_eq!(larger.area(MarkAlignment::Trailing), Rect::new(70.0, 38.0, 160.0, 74.0));
        assert_eq!(hello().restyled(&leading, &leading), hello());
    }

    #[test]
    fn a_pulled_corner_scales_text_and_background_alike() {
        let style = text_style(20.0, MarkAlignment::Center, true);
        let mut label = hello();
        // The frame reaches from (60, 32) to (140, 68).
        let size = label.pull(MarkDirection::BottomRight, Point::new(220.0, 104.0), false, &style);
        assert_eq!(size, 40.0);
        let style = MarkStyle { size, ..style };
        assert_eq!(label.frame(&style), Rect::new(60.0, 32.0, 220.0, 104.0));
        assert_eq!(label.area(MarkAlignment::Center), Rect::new(80.0, 44.0, 200.0, 92.0));

        // Over the opposite corner it comes out on the other side, but never too small to read.
        let size = label.pull(MarkDirection::BottomRight, Point::new(59.0, 32.0), false, &style);
        assert_eq!(size, 6.0);
        let Rect { x1, y1, .. } = label.frame(&MarkStyle { size, ..style });
        assert!((x1 - 60.0).abs() < 1e-9 && (y1 - 32.0).abs() < 1e-9, "{x1}, {y1}");
    }

    #[test]
    fn a_label_comes_back_from_its_area() {
        for alignment in [LEADING, MarkAlignment::Center, MarkAlignment::Trailing] {
            let label = hello().with_text("Hi", 33.33, 21.01).centered(Point::new(100.07, -3.21), alignment);
            let restored = Label::restored("Hi".to_owned(), label.area(alignment), alignment);
            assert_eq!(restored.with_text("Hi", 33.33, 21.01), label);
            let middle = snapped(label.area(alignment).center());
            assert_eq!(label.centered(Point::ZERO, alignment).centered(middle, alignment), label);
        }
    }

    #[test]
    fn a_counter_has_a_ring_and_room_for_three_digits() {
        let style = MarkStyle { number: 7, ..mark_style(MarkTool::Counter) };
        let commands = counter(Point::new(50.0, 50.0), &style);
        let [
            MarkCommand::Fill { path: ring, color: WHITE, shadow: true, .. },
            MarkCommand::Fill { path: circle, color: 0xFF453A, shadow: false, .. },
            MarkCommand::Text { area, text, size, color: WHITE, alignment: MarkAlignment::Center, .. },
        ] = &commands[..]
        else {
            panic!("{commands:?}")
        };
        assert!((ring.bounds().width() - 33.04).abs() < 1e-9);
        assert_eq!(circle.bounds(), Rect::new(36.0, 36.0, 64.0, 64.0));
        assert_eq!((text.as_str(), *area), ("7", MarkArea { x: 36.0, y: 40.5, width: 28.0, height: 19.0 }));
        // Semibold digits are about two thirds of their size wide.
        assert!((15.0..17.0).contains(size));
        let three = counter(Point::ZERO, &MarkStyle { number: 999, ..style });
        assert!(matches!(three[2], MarkCommand::Text { size, .. } if 3.0 * 0.66 * size < 28.0));
    }

    #[test]
    fn a_stamp_is_a_line_with_an_emoji() {
        let commands = stamp(Point::new(100.0, 100.0), &mark_style(MarkTool::Stamp));
        let [MarkCommand::Text { area, text, size, shadow: false, .. }] = &commands[..] else { panic!("{commands:?}") };
        assert_eq!((text.as_str(), *size), ("👍", 40.0));
        assert_eq!(*area, MarkArea { x: 72.0, y: 76.0, width: 56.0, height: 48.0 });
    }

    #[test]
    fn chooses_the_color_that_reads_better() {
        for color in [0x000000, 0xFF453A, 0x0A84FF, 0xBF5AF2, 0x1C1C1E] {
            assert_eq!(readable_on(color), WHITE, "{color:06X}");
        }
        for color in [0xFFFFFF, 0xFFD60A, 0x30D158, 0xFF9F0A, 0xFFE066] {
            assert_eq!(readable_on(color), BLACK, "{color:06X}");
        }
    }
}
