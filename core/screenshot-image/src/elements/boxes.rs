//! Boxes around a point, put together from the edges around it.

use super::Rect;
use super::edges::Edge;

/// Edges looked at on each side of the point. What lies behind so many others does not frame it.
const CROWD: usize = 256;

/// Percent of the outline that edges have to account for.
const BACKED: i32 = 75;

/// What it is worth in percent that all four sides end in the corners.
const CLOSED: i32 = 50;

/// The two ends of a side.
const START: usize = 0;
const END: usize = 1;

/// Lengths that depend on the scale, in pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tolerances {
    /// How far sides that belong together may miss each other. Boxes that differ by less are the same.
    slack: i32,
    /// The thickest outline.
    line: i32,
    /// How far a rounded corner keeps two edges apart at most.
    corner: i32,
    /// The smallest box, and the smallest one that is mostly round: a round letter would be one, too.
    side: i32,
    round_side: i32,
}

impl Tolerances {
    pub(super) fn new(scale: f64) -> Self {
        let pixels = |points: f64| (points * scale).round() as i32;
        Self {
            slack: pixels(2.0) + 2,
            line: pixels(2.0),
            corner: pixels(30.0),
            side: pixels(14.0),
            round_side: pixels(20.0),
        }
    }

    /// How an end of a horizontal side meets an end of a vertical one, if they do. A rounded corner keeps both of them
    /// away from the corner of the box, about equally far.
    fn joint(&self, horizontal: (&Side, usize), vertical: (&Side, usize)) -> Option<Joint> {
        let across = horizontal.0.distance(horizontal.1, vertical.0.outer);
        let down = vertical.0.distance(vertical.1, horizontal.0.outer);
        let (least, most) = (across.min(down), across.max(down));
        let closed = least >= -self.slack;
        if most <= self.slack {
            return Some(Joint { closed, curve: 0, missing: 0 });
        }
        if most > self.corner || most > 2 * least + self.slack {
            return None;
        }
        let curve = across + down;
        let followed = horizontal.0.round[horizontal.1] || vertical.0.round[vertical.1];
        Some(Joint { closed, curve, missing: if followed { 0 } else { curve } })
    }
}

/// The corner two sides make.
#[derive(Debug, Clone, Copy)]
struct Joint {
    /// Neither side goes on beyond it.
    closed: bool,
    /// The part of the box's outline that is not straight here, and as much of it as no edge is known to follow.
    curve: i32,
    missing: i32,
}

/// One side of a possible box: an edge, or a thin line with an edge on either side of it.
#[derive(Debug, Clone, Copy)]
struct Side {
    /// The edge nearer to the point.
    inner: i32,
    /// The other edge of a thin line, or the same one again.
    outer: i32,
    start: i32,
    end: i32,
    contrast: u8,
    /// Whether the outline goes on at the start and the end with a corner rounded around the point.
    round: [bool; 2],
}

impl Side {
    /// How far an end stays away from a position; negative when the side goes beyond.
    fn distance(&self, end: usize, position: i32) -> i32 {
        if end == START { self.start - position } else { position - self.end }
    }

    /// Whether two parallel sides start and end alike.
    fn matches(&self, other: &Self, slack: i32) -> bool {
        (self.start - other.start).abs() <= slack && (self.end - other.end).abs() <= slack
    }

    /// Takes in the next edge outwards, which runs along this one at the distance of a thin line.
    fn widen(&mut self, next: Self) {
        if next.contrast < self.contrast / 2 {
            // A shadow or a glow around the edge.
            return;
        }
        if self.contrast < next.contrast / 2 {
            // Shading inside the edge.
            *self = next;
            return;
        }
        self.outer = next.outer;
        self.start = self.start.min(next.start);
        self.end = self.end.max(next.end);
        self.contrast = self.contrast.max(next.contrast);
        self.round = [self.round[START] || next.round[START], self.round[END] || next.round[END]];
    }
}

/// The point as edges of one direction see it: across them and along them. The same for the bounds.
struct View {
    across: i32,
    along: i32,
    limits: (i32, i32),
    extent: (i32, i32),
}

impl View {
    /// The sides that edges before or after the point could make, nearest first. The last one is where the bounds cut
    /// off whatever goes beyond them.
    fn sides(&self, edges: &[Edge], before: bool, tolerances: &Tolerances) -> Vec<Side> {
        // An edge at the position of a pixel is the one before it.
        let (low, high) = if before { (self.limits.0, self.across) } else { (self.across + 1, self.limits.1) };
        let from = edges.partition_point(|edge| i32::from(edge.position) < low);
        let to = edges.partition_point(|edge| i32::from(edge.position) <= high);
        let mut sides: Vec<Side> = Vec::new();
        let add = |edge: &Edge| {
            let side = Side {
                inner: i32::from(edge.position),
                outer: i32::from(edge.position),
                start: i32::from(edge.start),
                end: i32::from(edge.end),
                contrast: edge.contrast,
                round: edge.round(before),
            };
            // In a rounded corner the point is next to the edge and still inside the box.
            let most = tolerances.corner;
            let reach = |end: usize| if side.round[end] { most } else { most.min((side.end - side.start) / 2) };
            let beside = self.along < side.start - reach(START) || self.along >= side.end + reach(END);
            if beside || sides.len() == CROWD {
                return;
            }
            let line = sides.iter().rposition(|other| {
                (other.inner - side.inner).abs() <= tolerances.line && other.matches(&side, tolerances.slack)
            });
            match line {
                Some(index) => sides[index].widen(side),
                None => sides.push(side),
            }
        };
        let edges = &edges[from..to];
        if before {
            edges.iter().rev().for_each(add)
        } else {
            edges.iter().for_each(add)
        }
        let limit = if before { self.limits.0 } else { self.limits.1 };
        let (start, end) = self.extent;
        sides.push(Side { inner: limit, outer: limit, start, end, contrast: u8::MAX, round: [false; 2] });
        sides
    }
}

/// A box, and how much there is to say for it.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    rect: Rect,
    closed: bool,
    score: i32,
}

/// The sides around a point.
struct Search<'a> {
    left: Vec<Side>,
    top: Vec<Side>,
    right: Vec<Side>,
    bottom: Vec<Side>,
    tolerances: &'a Tolerances,
}

impl Search<'_> {
    /// Drops the sides that meet no others at their ends. In the middle of a text these are nearly all.
    fn prune(&mut self) {
        let Self { left, top, right, bottom, tolerances } = self;
        let across = |side: &Side, lefts: &[Side], rights: &[Side], end: usize| {
            lefts.iter().any(|left| tolerances.joint((side, START), (left, end)).is_some())
                && rights.iter().any(|right| tolerances.joint((side, END), (right, end)).is_some())
        };
        top.retain(|side| across(side, left, right, START));
        bottom.retain(|side| across(side, left, right, END));
        let down = |side: &Side, tops: &[Side], bottoms: &[Side], end: usize| {
            tops.iter().any(|top| tolerances.joint((top, end), (side, START)).is_some())
                && bottoms.iter().any(|bottom| tolerances.joint((bottom, end), (side, END)).is_some())
        };
        left.retain(|side| down(side, top, bottom, START));
        right.retain(|side| down(side, top, bottom, END));
    }

    /// Boxes whose sides all end in the corners, whatever else is in them.
    fn outlines(&self, found: &mut Vec<Candidate>) {
        let closed = |horizontal: (&Side, usize), vertical: (&Side, usize)| {
            self.tolerances.joint(horizontal, vertical).is_some_and(|joint| joint.closed)
        };
        for top in &self.top {
            for left in self.left.iter().filter(|left| closed((top, START), (*left, START))) {
                for right in self.right.iter().filter(|right| closed((top, END), (*right, START))) {
                    let boxes = self.bottom.iter().filter_map(|bottom| self.assemble(left, top, right, bottom));
                    found.extend(boxes.filter(|candidate| candidate.closed));
                }
            }
        }
    }

    /// Boxes between the nearest sides, like the cells of a table or the parts of a split window. Their sides may go on
    /// to the neighbors, but no other side like the upper or the lower one may lie between the two.
    fn cells(&self, found: &mut Vec<Candidate>) {
        let slack = self.tolerances.slack;
        let repeats = |sides: &[Side], side: &Side| sides.iter().any(|other| other.matches(side, slack));
        for (above, top) in self.top.iter().enumerate() {
            let above = &self.top[..above];
            if repeats(above, top) {
                continue;
            }
            for (below, bottom) in self.bottom.iter().enumerate() {
                let below = &self.bottom[..below];
                if repeats(below, top) {
                    break;
                }
                if repeats(below, bottom) || repeats(above, bottom) {
                    continue;
                }
                let fits = |side: &Side, end: usize| {
                    self.tolerances.joint((top, end), (side, START)).is_some()
                        && self.tolerances.joint((bottom, end), (side, END)).is_some()
                };
                let left = self.left.iter().find(|left| fits(left, START));
                let right = self.right.iter().find(|right| fits(right, END));
                if let (Some(left), Some(right)) = (left, right) {
                    found.extend(self.assemble(left, top, right, bottom));
                }
            }
        }
    }

    /// The box between four sides, if they meet in all corners and make up enough of its outline.
    fn assemble(&self, left: &Side, top: &Side, right: &Side, bottom: &Side) -> Option<Candidate> {
        let joints = [
            self.tolerances.joint((top, START), (left, START))?,
            self.tolerances.joint((top, END), (right, START))?,
            self.tolerances.joint((bottom, START), (left, END))?,
            self.tolerances.joint((bottom, END), (right, END))?,
        ];
        // A thin line on every side is the outline of the element and belongs to it, one on some sides separates it
        // from the next.
        let outlined = [left, top, right, bottom].iter().all(|side| side.inner != side.outer);
        let at = |side: &Side| if outlined { side.outer } else { side.inner };
        let (x, y) = (at(left), at(top));
        let rect = Rect { x, y, width: at(right) - x, height: at(bottom) - y };

        let perimeter = 2 * (rect.width + rect.height);
        let curve: i32 = joints.iter().map(|joint| joint.curve).sum();
        let smallest = if 2 * curve > perimeter { self.tolerances.round_side } else { self.tolerances.side };
        if rect.width < smallest || rect.height < smallest {
            return None;
        }
        let closed = joints.iter().all(|joint| joint.closed);
        let missing: i32 = joints.iter().map(|joint| joint.missing).sum();
        let backed = 100 - 100 * missing / perimeter;
        let score = if closed { backed + CLOSED } else { backed };
        (backed >= BACKED).then_some(Candidate { rect, closed, score })
    }
}

/// The boxes around a point, smallest first, each inside the next.
pub(super) fn around(
    (x, y): (i32, i32),
    bounds: &Rect,
    (horizontal, vertical): (&[Edge], &[Edge]),
    tolerances: &Tolerances,
) -> Vec<Rect> {
    let (columns, rows) = ((bounds.x, bounds.right()), (bounds.y, bounds.bottom()));
    let vertically = View { across: y, along: x, limits: rows, extent: columns };
    let sideways = View { across: x, along: y, limits: columns, extent: rows };
    let mut search = Search {
        left: sideways.sides(vertical, true, tolerances),
        top: vertically.sides(horizontal, true, tolerances),
        right: sideways.sides(vertical, false, tolerances),
        bottom: vertically.sides(horizontal, false, tolerances),
        tolerances,
    };
    search.prune();
    let mut found = Vec::new();
    search.outlines(&mut found);
    search.cells(&mut found);
    found.retain(|candidate| !candidate.rect.resembles(bounds, tolerances.slack));
    nest(found, tolerances.slack)
}

/// Picks boxes that lie inside each other. Of boxes that are nearly the same the tightest stays, and of boxes that
/// overlap the one with more to say for it.
fn nest(mut candidates: Vec<Candidate>, slack: i32) -> Vec<Rect> {
    candidates.sort_by_key(|candidate| {
        let Rect { x, y, width, .. } = candidate.rect;
        (candidate.rect.area(), -candidate.score, x, y, width)
    });
    let mut chain: Vec<Candidate> = Vec::new();
    for candidate in candidates {
        while chain.last().is_some_and(|last| !candidate.rect.contains(&last.rect) && candidate.score > last.score) {
            chain.pop();
        }
        let encloses =
            |last: &Candidate| candidate.rect.contains(&last.rect) && !candidate.rect.resembles(&last.rect, slack);
        if chain.last().is_none_or(encloses) {
            chain.push(candidate);
        }
    }
    chain.into_iter().map(|candidate| candidate.rect).collect()
}
