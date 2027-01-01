//! What the letters of the stand-in look like. They are made of bars, and have about the proportions of Segoe UI and
//! Microsoft YaHei UI, so that what is measured here is not far from what is measured on Windows.

use screenshot_reading::is_dense;

use crate::frame::Frame;

/// Of "!" to "~", in thousandths of the size: how wide the letter is, where it begins and ends, and from where to where
/// it goes, upwards from the line that it stands on.
const ASCII: [(i16, i16, i16, i16, i16); 94] = [
    (284, 88, 196, -9, 700),
    (392, 80, 312, 482, 700),
    (591, 16, 569, 60, 700),
    (539, 79, 477, -102, 789),
    (818, 39, 781, -11, 711),
    (800, 58, 780, -11, 712),
    (230, 80, 150, 482, 700),
    (302, 68, 292, -159, 700),
    (302, 11, 235, -159, 700),
    (417, 37, 381, 356, 700),
    (684, 113, 572, 62, 521),
    (217, 19, 154, -129, 111),
    (400, 70, 337, 247, 310),
    (217, 55, 164, -11, 99),
    (390, -14, 397, -116, 700),
    (539, 42, 498, -12, 712),
    (539, 111, 354, 0, 716),
    (539, 53, 485, 0, 712),
    (539, 60, 465, -12, 712),
    (539, 7, 505, 0, 700),
    (539, 80, 473, -12, 700),
    (539, 54, 499, -12, 712),
    (539, 48, 493, 0, 700),
    (539, 44, 498, -11, 712),
    (539, 46, 490, -12, 712),
    (217, 55, 164, -11, 511),
    (217, 19, 165, -129, 511),
    (684, 133, 553, 62, 537),
    (684, 113, 572, 155, 428),
    (684, 133, 553, 62, 537),
    (448, 64, 399, -9, 712),
    (955, 84, 873, -92, 710),
    (645, 11, 634, 0, 700),
    (573, 92, 523, 0, 700),
    (619, 46, 568, -12, 712),
    (701, 92, 655, 0, 700),
    (506, 92, 463, 0, 700),
    (488, 92, 447, 0, 700),
    (686, 46, 615, -12, 712),
    (710, 92, 618, 0, 700),
    (266, 92, 174, 0, 700),
    (357, 10, 271, -12, 700),
    (580, 92, 579, 0, 700),
    (471, 92, 455, 0, 700),
    (898, 92, 806, 0, 700),
    (748, 92, 656, 0, 700),
    (754, 46, 708, -12, 712),
    (560, 92, 520, 0, 700),
    (754, 46, 768, -94, 712),
    (598, 92, 594, 0, 700),
    (531, 59, 483, -12, 712),
    (524, 20, 506, 0, 700),
    (687, 83, 604, -12, 700),
    (621, 9, 612, 0, 700),
    (934, 13, 922, 0, 700),
    (590, 13, 575, 0, 700),
    (553, 9, 547, 0, 700),
    (570, 16, 549, 0, 700),
    (302, 98, 277, -159, 700),
    (379, -13, 390, -117, 700),
    (302, 26, 205, -159, 700),
    (684, 112, 573, 305, 712),
    (415, 0, 415, -145, -87),
    (268, 40, 230, 595, 755),
    (509, 44, 439, -12, 512),
    (588, 81, 541, -12, 740),
    (462, 47, 423, -12, 512),
    (589, 47, 508, -12, 740),
    (523, 47, 483, -12, 512),
    (313, 26, 328, 0, 751),
    (589, 47, 508, -235, 512),
    (566, 81, 496, 0, 740),
    (242, 70, 175, 0, 731),
    (242, -97, 175, -235, 731),
    (497, 81, 496, 0, 740),
    (242, 81, 161, 0, 740),
    (861, 81, 791, 0, 512),
    (566, 81, 496, 0, 512),
    (586, 47, 539, -12, 512),
    (588, 81, 541, -230, 512),
    (589, 47, 508, -230, 512),
    (348, 81, 342, 0, 509),
    (424, 51, 382, -12, 512),
    (339, 21, 313, -11, 648),
    (566, 70, 485, -12, 500),
    (479, 7, 474, 0, 500),
    (723, 12, 711, 0, 500),
    (459, 13, 446, 0, 500),
    (484, 7, 479, -235, 500),
    (452, 16, 430, 0, 500),
    (302, 45, 271, -159, 700),
    (239, 84, 156, -235, 765),
    (302, 32, 258, -159, 700),
    (684, 102, 583, 215, 366),
];
const SPACE: f64 = 0.274;

/// The thickness of strokes for each of the three weights.
const LATIN_STROKES: [f64; 3] = [0.08, 0.118, 0.147];
const DENSE_STROKES: [f64; 3] = [0.07, 0.105, 0.125];

/// What a letter is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Solid,
    /// Two stems and a bar above them.
    Arch,
    /// Two stems and three bars.
    Grid,
    /// So many bars, one below the other.
    Bars(u8),
}

/// A letter at a size of 1, upwards from the line that it stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Sign {
    pub width: f64,
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
    shape: Shape,
}

/// None for what nobody sees.
pub(super) fn sign(letter: char) -> Option<Sign> {
    let made = |width: f64, (left, right): (f64, f64), (bottom, top): (f64, f64), shape: Shape| {
        Some(Sign { width, left, right, bottom, top, shape })
    };
    match letter {
        '!'..='~' => {
            let (width, left, right, bottom, top) = ASCII[letter as usize - '!' as usize];
            let [width, left, right, bottom, top] =
                [width, left, right, bottom, top].map(|length| f64::from(length) / 1000.0);
            let is_small = right - left < 0.15 || top - bottom < 0.25;
            made(width, (left, right), (bottom, top), if is_small { Shape::Solid } else { Shape::Arch })
        }
        '一' => made(1.0, (0.016, 0.986), (0.336, 0.422), Shape::Bars(1)),
        '二' => made(1.0, (0.029, 0.968), (-0.016, 0.706), Shape::Bars(2)),
        '三' => made(1.0, (0.029, 0.973), (-0.056, 0.733), Shape::Bars(3)),
        '，' | '、' | '。' => made(1.0, (0.06, 0.3), (-0.13, 0.13), Shape::Solid),
        '「' => made(1.0, (0.641, 0.922), (-0.128, 0.828), Shape::Arch),
        '」' => made(1.0, (0.079, 0.361), (-0.129, 0.828), Shape::Arch),
        '…' => made(0.733, (0.068, 0.665), (-0.009, 0.1), Shape::Solid),
        '\u{3040}'..='\u{30FF}' => made(0.8, (0.08, 0.72), (-0.08, 0.76), Shape::Grid),
        '\u{AC00}'..='\u{D7AF}' => made(0.9, (0.07, 0.83), (-0.11, 0.78), Shape::Grid),
        _ if is_dense(letter) => made(1.0, (0.073, 0.928), (-0.131, 0.781), Shape::Grid),
        _ if letter.is_whitespace() || letter.is_control() => None,
        _ => made(0.53, (0.05, 0.48), (-0.012, 0.72), Shape::Arch),
    }
}

/// How far a letter goes along its line, whether it can be seen or not.
pub(super) fn width(letter: char) -> f64 {
    let hidden = if letter.is_control() { 0.0 } else { SPACE };
    sign(letter).map_or(hidden, |sign| sign.width)
}

impl Sign {
    /// The bars that it is made of. They do not overlap. `weight` is one of the three that there are. Lengths grow
    /// down, as on a picture.
    pub fn bars(&self, weight: f64) -> Vec<Frame> {
        let strokes = if matches!(self.shape, Shape::Grid | Shape::Bars(_)) { DENSE_STROKES } else { LATIN_STROKES };
        let thick = strokes[usize::from(weight > 500.0) + usize::from(weight > 650.0)];
        let bar = |left: f64, right: f64, bottom: f64, top: f64| Frame { left, top: -top, right, bottom: -bottom };
        let Self { left, right, bottom, top, .. } = *self;
        let (inner, outer) = (left + thick, right - thick);
        let stems = [bar(left, inner, bottom, top), bar(outer, right, bottom, top)];
        let roof = bar(inner, outer, top - thick, top);
        match self.shape {
            Shape::Solid => vec![bar(left, right.max(left + thick), bottom, top)],
            Shape::Arch => [stems.as_slice(), &[roof]].concat(),
            Shape::Grid => {
                let middle = (bottom + top) / 2.0;
                let others = [
                    bar(inner, outer, middle - thick / 2.0, middle + thick / 2.0),
                    bar(inner, outer, bottom, bottom + thick),
                ];
                [stems.as_slice(), &[roof], &others].concat()
            }
            Shape::Bars(1) => vec![bar(left, right, bottom, top)],
            Shape::Bars(count) => {
                let step = (top - bottom - thick) / f64::from(count - 1);
                let floor = |index: u8| bottom + f64::from(index) * step;
                (0..count).map(|index| bar(left, right, floor(index), floor(index) + thick)).collect()
            }
        }
    }
}
