//! What paper of several colors looks like behind the letters: stripes, a selection, the edge of a button.
//!
//! A pixel without paper gets the color that the paper on both sides of it has, along its row or its column. Between
//! the letters the paper shows through, so whatever has the color it would get anyway counts as paper from the
//! beginning, and so do the smooth edges between two colors.

use super::region::Region;
use crate::pixel::{self, Pixel};

/// The most pixels between two colors that make a smooth edge.
const SMOOTH: usize = 4;

/// The largest difference between two colors that agree, so that everything between them lies between them in color.
const ALIKE: u8 = 4;

/// Returns the colors of the whole region, or none if there is no telling what is in the middle of the box.
pub(super) fn close(region: &Region, mut is_paper: Vec<bool>) -> Option<Vec<Pixel>> {
    let (width, frame, pixels) = (region.width, region.frame, region.pixels.as_slice());
    let is_bare_row = |y: usize| !is_paper[y * width..][..width].contains(&true);
    let is_bare_column = |x: usize| !is_paper[x..].iter().step_by(width).any(|is_paper| *is_paper);
    if (frame.top..frame.bottom).any(is_bare_row) && (frame.left..frame.right).any(is_bare_column) {
        return None;
    }

    let mut found: Vec<usize> = Vec::new();
    each_gap(&is_paper, width, |gap| {
        if let Some((before, after)) = gap.ends(pixels)
            && before == after
        {
            found.extend(gap.places().filter(|&index| pixels[index] == before));
        }
    });
    found.drain(..).for_each(|index| is_paper[index] = true);
    each_gap(&is_paper, width, |gap| {
        if gap.is_smooth_edge(pixels) {
            found.extend(gap.places());
        }
    });
    found.drain(..).for_each(|index| is_paper[index] = true);

    let (mut colors, mut costs) = (pixels.to_vec(), vec![f32::INFINITY; pixels.len()]);
    let [across, down] = changes(pixels, &is_paper, width);
    each_gap(&is_paper, width, |gap| {
        if let Some((before, after)) = gap.ends(pixels)
            && pixel::difference(before, after) <= ALIKE
        {
            let steps = (gap.length() + 1) as f32;
            let cost = steps * if gap.step == 1 { across } else { down };
            for (place, index) in (1..).zip(gap.places()) {
                if cost < costs[index] {
                    (colors[index], costs[index]) = (between(before, after, place as f32 / steps), cost);
                }
            }
        }
    });
    // Where the sides do not agree, the closest paper counts.
    costs.iter_mut().filter(|cost| cost.is_finite()).for_each(|cost| *cost = 0.0);
    each_gap(&is_paper, width, |gap| {
        for index in gap.places() {
            for paper in [gap.before, gap.after].into_iter().flatten() {
                let distance = (index.abs_diff(paper) / gap.step) as f32;
                if distance < costs[index] {
                    (colors[index], costs[index]) = (pixels[paper], distance);
                }
            }
        }
    });
    Some(colors)
}

/// How often the paper changes its color from one pixel to the next along the rows and along the columns, plus one.
/// The colors of stripes go on in one direction only.
fn changes(pixels: &[Pixel], is_paper: &[bool], width: usize) -> [f32; 2] {
    let (mut across, mut down) = (1_usize, 1_usize);
    for index in (0..pixels.len()).filter(|&index| is_paper[index]) {
        let is_change = |other: usize| usize::from(is_paper[other] && pixels[other] != pixels[index]);
        across += if index.is_multiple_of(width) { 0 } else { is_change(index - 1) };
        down += index.checked_sub(width).map_or(0, is_change);
    }
    [across as f32, down as f32]
}

/// Pixels without paper beside or above each other.
struct Gap {
    start: usize,
    end: usize,
    /// From one pixel to the next.
    step: usize,
    /// The paper at both ends, unless the region ends there.
    before: Option<usize>,
    after: Option<usize>,
}

/// Visits the gaps in all rows, then those in all columns.
fn each_gap(is_paper: &[bool], width: usize, mut visit: impl FnMut(&Gap)) {
    let height = is_paper.len() / width;
    for (lines, across, length, step) in [(height, width, width, 1), (width, 1, height, width)] {
        for first in (0..lines).map(|line| line * across) {
            let last = first + length * step;
            let mut start = first;
            for index in (first..last).step_by(step).filter(|&index| is_paper[index]) {
                let before = (start > first).then(|| start - step);
                if start < index {
                    visit(&Gap { start, end: index, step, before, after: Some(index) });
                }
                start = index + step;
            }
            if start < last {
                let before = (start > first).then(|| start - step);
                visit(&Gap { start, end: last, step, before, after: None });
            }
        }
    }
}

impl Gap {
    fn places(&self) -> impl Iterator<Item = usize> {
        (self.start..self.end).step_by(self.step)
    }

    fn length(&self) -> usize {
        (self.end - self.start) / self.step
    }

    /// The colors at both ends.
    fn ends(&self, pixels: &[Pixel]) -> Option<(Pixel, Pixel)> {
        Some((pixels[self.before?], pixels[self.after?]))
    }

    /// Whether the color changes pixel by pixel from that at one end to that at the other.
    fn is_smooth_edge(&self, pixels: &[Pixel]) -> bool {
        let Some((first, last)) = self.ends(pixels) else { return false };
        let mut reached = 0.0_f32;
        self.length() <= SMOOTH
            && self.places().all(|index| {
                let share = share_between(pixels[index], first, last);
                let goes_on = share.is_some_and(|share| share >= reached - 0.1);
                reached = share.unwrap_or(reached);
                goes_on
            })
    }
}

/// The color at a share of the way from one to another.
fn between(first: Pixel, last: Pixel, share: f32) -> Pixel {
    std::array::from_fn(|channel| {
        let (first, last) = (f32::from(first[channel]), f32::from(last[channel]));
        (first + (last - first) * share + 0.5) as u8
    })
}

/// How far a color is on the way from one to another, from 0 to 1. None if it is not on the way.
fn share_between(color: Pixel, first: Pixel, last: Pixel) -> Option<f32> {
    let way = |channel: usize| f32::from(last[channel]) - f32::from(first[channel]);
    let longest = (0..4).max_by(|a, b| way(*a).abs().total_cmp(&way(*b).abs()))?;
    if way(longest) == 0.0 {
        return None;
    }
    let share = (f32::from(color[longest]) - f32::from(first[longest])) / way(longest);
    let fits = |channel: usize| {
        let expected = f32::from(first[channel]) + share * way(channel);
        (expected - f32::from(color[channel])).abs() <= 6.0
    };
    ((-0.05..=1.05).contains(&share) && (0..4).all(fits)).then_some(share.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::super::region::Area;
    use super::*;

    const RED: Pixel = [40, 40, 200, 255];
    const WHITE: Pixel = [255; 4];
    const EDGE: Pixel = [148, 148, 228, 255];
    const INK: Pixel = [0, 0, 0, 255];

    /// Closes the gaps in a picture in which `r` is red, `w` is white, `e` is between them, and everything else is ink.
    /// Capital letters are known to be paper.
    fn closed(picture: &[&str]) -> Option<String> {
        let marks: Vec<char> = picture.concat().chars().collect();
        let (width, height) = (picture[0].len(), picture.len());
        let color = |mark: &char| match mark.to_ascii_lowercase() {
            'r' => RED,
            'w' => WHITE,
            'e' => EDGE,
            _ => INK,
        };
        let whole = Area { top: 0, left: 0, bottom: height, right: width };
        let region = Region {
            pixels: marks.iter().map(color).collect(),
            width,
            height,
            area: whole,
            frame: whole,
            size: height,
            scale: 1.0,
            taken: vec![true; marks.len()],
            ends: [true; 4],
        };
        let colors = close(&region, marks.iter().map(char::is_ascii_uppercase).collect())?;
        let name = |color: Pixel| match color {
            RED => 'r',
            WHITE => 'w',
            EDGE => 'e',
            _ => 'x',
        };
        Some(colors.into_iter().map(name).collect())
    }

    #[test]
    fn stripes_go_on_behind_letters() {
        // White shows through between the letters. Above and below there is red on both sides of it.
        let picture = ["RRRRRRRRRR", "WWWxwxwxWW", "RRRxrxrxRR", "RRRRxrxRRR"];
        assert_eq!(closed(&picture).unwrap(), ["rrrrrrrrrr", "wwwwwwwwww", "rrrrrrrrrr", "rrrrrrrrrr"].concat());
    }

    #[test]
    fn a_smooth_edge_goes_on_behind_letters() {
        let picture = ["WWWWWWWW", "WWWxxWWW", "eeexxeee", "RRRxxRRR", "RRRRRRRR"];
        assert_eq!(closed(&picture).unwrap(), ["wwwwwwww", "wwwwwwww", "eeeeeeee", "rrrrrrrr", "rrrrrrrr"].concat());
    }

    #[test]
    fn the_closest_paper_counts_where_the_sides_differ() {
        assert_eq!(closed(&["WxxxxR"]).unwrap(), "wwwrrr");
        assert_eq!(closed(&["xxWxxx"]).unwrap(), "wwwwww");
    }

    #[test]
    fn gives_up_without_paper_around() {
        assert_eq!(closed(&["WWxx", "WWxx", "xxxx"]), None);
        assert!(closed(&["WWWW", "WWxx", "xxxx"]).is_some());
    }

    #[test]
    fn similar_colors_run_into_each_other() {
        let (first, last) = ([100, 100, 100, 255], [104, 100, 98, 255]);
        assert_eq!([0.0, 0.25, 0.5, 1.0].map(|share| between(first, last, share)[0]), [100, 101, 102, 104]);
        assert_eq!(between(first, last, 0.5), [102, 100, 99, 255]);
        assert_eq!(between(WHITE, WHITE, 0.3), WHITE);
    }

    #[test]
    fn a_color_on_the_way_has_a_share() {
        let share = |color: Pixel| share_between(color, RED, WHITE);
        assert!(share(EDGE).is_some_and(|share| (share - 0.5).abs() < 0.01));
        assert_eq!((share(RED), share(WHITE)), (Some(0.0), Some(1.0)));
        assert_eq!((share(INK), share([148, 228, 148, 255]), share_between(RED, WHITE, WHITE)), (None, None, None));
    }
}
