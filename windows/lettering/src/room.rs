//! How far the translation of a block may reach: translations are often longer than what they replace.

use crate::alignment::BlockAlignment;
use crate::frame::Frame;

/// Where a translation goes, and how far it may reach. In points.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlockPlace {
    /// Where the original is.
    pub area: Frame,
    /// Nothing is in the way in all of this.
    pub room: Frame,
    /// How far down the lines may go for as long as they are no wider than the original.
    pub depth: f64,
    /// The middle of the first line of the original, or of the first column when it runs down. That of all lines when
    /// they are to be half way between two edges.
    pub middle: f64,
    /// The original is half way between the upper and the lower edge of what it stands on, as on a button, and the
    /// lines of the translation will be as well. Any other text begins at the top.
    pub is_centered: bool,
    /// The original runs down, in columns from right to left.
    pub is_vertical: bool,
}

/// A block and what is around it, in points.
#[derive(Debug, Clone)]
pub(crate) struct Site {
    pub area: Frame,
    /// What the block stands on: a button, a card, a cell.
    pub container: Option<Frame>,
    /// Up to where there is nothing but background to the left, to the right and below, as far as that is known.
    pub clearing: Option<Frame>,
    pub alignment: BlockAlignment,
    /// The middle of its first line.
    pub middle: f64,
    /// It stays as it is, so it does not need any room but its own.
    pub is_kept: bool,
    pub is_vertical: bool,
}

/// What stays free between a block and the next one.
const GAP: f64 = 6.0;
/// What stays free up to the edge of a container: beside a text that begins at one side of it, beside one in the
/// middle, and above and below.
const MARGIN: f64 = 16.0;
const INNER_MARGIN: f64 = 8.0;
const LOW_MARGIN: f64 = 3.0;
/// No text needs more air than this below it.
const MOST_AIR: f64 = 10.0;

impl Site {
    /// A text on the page itself.
    pub fn new(area: Frame) -> Self {
        Self {
            area,
            container: None,
            clearing: None,
            alignment: BlockAlignment::Leading,
            middle: area.middle_y(),
            is_kept: false,
            is_vertical: false,
        }
    }

    /// What limits it, if nothing else does.
    fn limits(&self, bounds: Frame) -> Frame {
        self.container.and_then(|container| container.shared_with(bounds)).unwrap_or(bounds)
    }
}

/// Nothing reaches out of its container, over another block or beyond `bounds`. The place of the original belongs to
/// its translation in any case.
pub(crate) fn places(sites: &[Site], bounds: Frame) -> Vec<BlockPlace> {
    let spans: Vec<(f64, f64)> = (0..sites.len()).map(|index| span(index, sites, bounds)).collect();
    (0..sites.len()).map(|index| place(index, sites, &spans, bounds)).collect()
}

fn place(index: usize, sites: &[Site], spans: &[(f64, f64)], bounds: Frame) -> BlockPlace {
    let (site, (left, right)) = (&sites[index], spans[index]);
    let (area, container) = (site.area, site.limits(bounds));
    // The same air as above the text, but not too much of it.
    let bottom = container.bottom - (area.top - container.top).clamp(0.0, MOST_AIR);
    let (mut wide, mut narrow, mut is_alone) = (bottom, bottom, site.container.is_some());
    for (other, neighbor) in sites.iter().enumerate().filter(|(other, _)| *other != index) {
        let their = neighbor.area;
        let is_beside = their.top < area.bottom && their.bottom > area.top;
        let middle = Frame::new(their.middle_x(), their.middle_y(), 0.0, 0.0);
        if !is_beside && container.contains(middle) {
            is_alone = false;
        }
        if their.top < area.bottom - 1.0 {
            continue;
        }
        // The one below may become wider as well.
        let (limit, (from, to)) = (their.top - GAP / 2.0, spans[other]);
        if from < right && to > left {
            wide = wide.min(limit);
        }
        if from < area.right && to > area.left {
            narrow = narrow.min(limit);
        }
    }
    if let Some(clearing) = site.clearing {
        (wide, narrow) = (wide.min(clearing.bottom), narrow.min(clearing.bottom));
    }

    let (above, below) = (area.top - container.top, container.bottom - area.bottom);
    // Several lines in a speech bubble begin at its top, whether there will be more of them or fewer.
    let is_single = site.is_vertical || area.bottom - site.middle <= 2.0 * (site.middle - area.top).max(1.0);
    let is_centered = is_alone
        && (is_single || site.alignment == BlockAlignment::Center)
        && above.min(below) >= 0.0
        && (above - below).abs() <= f64::max(2.5, 0.06 * container.height());
    if is_centered {
        wide = container.bottom - LOW_MARGIN.min(below);
        narrow = wide;
    }
    let top = if is_centered { container.top + LOW_MARGIN.min(above) } else { area.top };
    BlockPlace {
        area,
        room: Frame { left, top, right, bottom: wide.max(area.bottom) },
        depth: narrow.max(area.bottom),
        middle: if is_centered && !is_single { area.middle_y() } else { site.middle },
        is_centered,
        is_vertical: site.is_vertical,
    }
}

/// From where to where the lines of a block may go.
fn span(index: usize, sites: &[Site], bounds: Frame) -> (f64, f64) {
    let site = &sites[index];
    let (area, container) = (site.area, site.limits(bounds));
    let (before, after) = ((area.left - container.left).max(0.0), (container.right - area.right).max(0.0));
    // The same air on the other side as on the one where the text begins.
    let is_in_the_middle = site.alignment == BlockAlignment::Center && site.container.is_some();
    let air = if is_in_the_middle { INNER_MARGIN } else { before.min(after).min(MARGIN) };
    let (mut left, mut right) = (container.left + air.min(before), container.right - air.min(after));
    if let Some(clearing) = site.clearing {
        (left, right) = (left.max(clearing.left), right.min(clearing.right));
    }
    for (_, neighbor) in sites.iter().enumerate().filter(|(other, _)| *other != index) {
        let their = neighbor.area;
        if their.top >= area.bottom || their.bottom <= area.top {
            continue;
        }
        // Both may want to have what is between them.
        if their.left >= area.right - 1.0 {
            let between = their.left - area.right - GAP;
            let is_shared = !neighbor.is_kept
                && neighbor.alignment != BlockAlignment::Leading
                && site.alignment != BlockAlignment::Trailing;
            right = right.min(area.right + if is_shared { between / 2.0 } else { between });
        } else if their.right <= area.left + 1.0 {
            let between = area.left - their.right - GAP;
            let is_shared = !neighbor.is_kept
                && neighbor.alignment != BlockAlignment::Trailing
                && site.alignment != BlockAlignment::Leading;
            left = left.max(area.left - if is_shared { between / 2.0 } else { between });
        }
    }
    (left, right) = (left.min(area.left), right.max(area.right));
    match site.alignment {
        BlockAlignment::Leading => (area.left, right),
        BlockAlignment::Trailing => (left, area.right),
        BlockAlignment::Center => {
            // Stays in the middle, so the nearer side decides.
            let middle = area.middle_x();
            let half = (middle - left).min(right - middle).max(area.width() / 2.0);
            (middle - half, middle + half)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BlockAlignment::Center;
    use super::*;

    fn placed<const N: usize>(sites: [Site; N]) -> [BlockPlace; N] {
        let places = places(&sites, Frame::new(0.0, 0.0, 400.0, 300.0));
        places.try_into().expect("there is a place for each of them")
    }

    fn site(left: f64, top: f64, width: f64, height: f64) -> Site {
        Site::new(Frame::new(left, top, width, height))
    }

    /// Two lines fill a speech bubble as evenly as one fills a button, but the first one stays where it is.
    #[test]
    fn several_lines_begin_at_the_top() {
        let bubble = Some(Frame::new(0.0, 0.0, 200.0, 60.0));
        let text = Site { container: bubble, middle: 18.0, ..site(14.0, 10.0, 170.0, 40.0) };
        let [bubbled] = placed([text.clone()]);
        assert!(!bubbled.is_centered && bubbled.middle == 18.0 && bubbled.room.top == 10.0, "{bubbled:?}");
        let [label] = placed([Site { alignment: Center, ..text }]);
        assert!(label.is_centered && label.middle == 30.0, "{label:?}");
        let [button] = placed([Site { container: bubble, ..site(60.0, 22.0, 80.0, 16.0) }]);
        assert!(button.is_centered && button.middle == 30.0, "{button:?}");
    }

    #[test]
    fn reaches_to_the_next_block() {
        let [first, beside, below] =
            placed([site(20.0, 20.0, 80.0, 16.0), site(200.0, 22.0, 60.0, 16.0), site(20.0, 60.0, 100.0, 16.0)]);
        assert_eq!((first.room.left, first.room.right, first.room.bottom), (20.0, 194.0, 57.0));
        assert!(beside.room.right > 370.0 && below.room.bottom > 280.0, "{beside:?}, {below:?}");
    }

    #[test]
    fn stays_inside_of_a_button() {
        let button = Frame::new(100.0, 100.0, 90.0, 30.0);
        let text = Site { container: Some(button), alignment: Center, ..site(120.0, 108.0, 50.0, 14.0) };
        let [place] = placed([text.clone()]);
        assert!(button.contains(place.room) && place.is_centered, "{place:?}");
        assert!(place.room.middle_x() == 145.0 && place.room.width() > 50.0, "{place:?}");
        // With something else above it, a text begins at the top like everything on a page.
        let title = Site { container: Some(button), ..site(120.0, 101.0, 30.0, 5.0) };
        assert!(!placed([text, title])[0].is_centered);
    }

    #[test]
    fn neighbors_share_what_is_between_them() {
        let first = Site { alignment: Center, ..site(100.0, 10.0, 40.0, 16.0) };
        let second = Site { alignment: Center, ..site(180.0, 10.0, 40.0, 16.0) };
        let [left, right] = placed([first.clone(), second.clone()]);
        assert!(left.room.right < right.room.left && left.room.width() > 60.0, "{left:?}, {right:?}");
        let [beside, _] = placed([first, Site { is_kept: true, ..second }]);
        assert_eq!(beside.room.right, 174.0);
    }

    #[test]
    fn a_column_goes_further_down_than_the_whole_room() {
        let [left, _] = placed([site(20.0, 20.0, 100.0, 60.0), site(200.0, 100.0, 100.0, 60.0)]);
        assert!(left.room.right > 200.0 && left.room.bottom == 97.0 && left.depth > 280.0, "{left:?}");
    }

    #[test]
    fn icons_are_in_the_way() {
        let clearing = Some(Frame::new(0.0, 20.0, 150.0, 30.0));
        let [place] = placed([Site { clearing, ..site(20.0, 20.0, 80.0, 16.0) }]);
        assert_eq!((place.room.right, place.room.bottom), (150.0, 50.0));
    }

    /// Boxes that overlap, as reading sometimes finds them.
    #[test]
    fn never_loses_the_place_of_the_original() {
        let sites = [site(20.0, 20.0, 100.0, 20.0), site(90.0, 24.0, 100.0, 20.0)];
        for (place, site) in placed(sites.clone()).iter().zip(&sites) {
            assert!(place.room.contains(site.area), "{place:?}");
        }
    }
}
