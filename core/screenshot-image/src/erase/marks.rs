//! Tells letters from everything else that stands out from the paper.
//!
//! Long thin lines come first, because letters often stand on them. The rest falls into marks, which are pixels that
//! touch each other. Most of the letters are marks that lie in the box of the line and are no higher than it. What is
//! left over are borders, icons, the letters of neighboring lines, and parts of letters that the box has missed.

use std::ops::Range;

use super::lines::{self, Line};
use super::region::{Area, Region};
use super::runs::{Parts, Run};
use crate::pixel::Pixel;

/// What a pixel is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Paper,
    Letter,
    Other,
    /// A line that separates.
    Line,
}

/// What a mark is, seen from the line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Role {
    Letter,
    /// Most of it lies elsewhere.
    #[default]
    Outside,
    /// Much higher than the line.
    Tall,
    /// Drawn around the letters, or a part of that.
    Outline,
    /// Before or behind them.
    Icon,
}

/// Pixels that touch each other.
#[derive(Debug, Clone, Default)]
pub(super) struct Mark {
    pub area: Area,
    pub role: Role,
    /// The contrast of all its pixels together, of those in the box, and of those in the box of any line.
    mass: u64,
    own: u64,
    taken: u64,
    peak: u8,
    count: usize,
    /// The differences between its pixels and the paper: their sum, and the sum of their lengths.
    shift: [f64; 3],
    length: f64,
}

/// How to look at the marks.
pub(super) struct Tolerance {
    /// The largest difference between the pixels of one line.
    pub line: u8,
    /// Whether a mark that reaches far beyond the box may be a letter that touches one of the next line.
    pub neighbors_touch: bool,
}

/// Everything that stands out in a region.
pub(super) struct Marks {
    pub list: Vec<Mark>,
    /// For each pixel.
    pub kinds: Vec<Kind>,
    /// The lines that stay.
    lines: Vec<Line>,
    parts: Parts,
    /// The mark that each run is part of.
    owners: Vec<u32>,
}

impl Mark {
    fn add(&mut self, region: &Region, paper: &[Pixel], contrast: &[u8], run: &Run) {
        self.area = self.area.joined(&run.area());
        self.count += run.length();
        for (x, index) in (run.start..run.end).zip(run.pixels(region.width)) {
            let mass = u64::from(contrast[index]);
            self.mass += mass;
            self.own += if region.frame.contains(x, run.row) { mass } else { 0 };
            self.taken += if region.taken[index] { mass } else { 0 };
            self.peak = self.peak.max(contrast[index]);
            let mut square = 0.0;
            for ((shift, color), paper) in self.shift.iter_mut().zip(region.pixels[index]).zip(paper[index]) {
                let difference = f64::from(color) - f64::from(paper);
                *shift += difference;
                square += difference * difference;
            }
            self.length += square.sqrt();
        }
    }

    /// Adds the ink of another one.
    fn join(&mut self, other: &Self) {
        self.mass += other.mass;
        self.peak = self.peak.max(other.peak);
        self.length += other.length;
        for (sum, shift) in self.shift.iter_mut().zip(other.shift) {
            *sum += shift;
        }
    }

    /// How far its colors agree in how they differ from the paper: close to 1 for ink of one color.
    fn evenness(&self) -> f64 {
        length(&self.shift) / self.length.max(1.0)
    }

    /// Whether it differs from the paper in the same direction as another one.
    fn is_parallel(&self, other: &Self) -> bool {
        let product: f64 = self.shift.iter().zip(&other.shift).map(|(a, b)| a * b).sum();
        product >= 0.9 * length(&self.shift) * length(&other.shift)
    }

    /// Whether it has about the same color as another one, and is not much weaker.
    fn resembles(&self, other: &Self) -> bool {
        self.is_parallel(other) && u32::from(self.peak) * 3 >= u32::from(other.peak)
    }
}

fn length(vector: &[f64; 3]) -> f64 {
    vector.iter().map(|value| value * value).sum::<f64>().sqrt()
}

impl Marks {
    /// Looks at everything that has a contrast to the paper.
    pub fn read(region: &Region, paper: &[Pixel], contrast: &[u8], tolerance: &Tolerance) -> Self {
        let mut lines = lines::find(region, contrast, false, tolerance.line);
        lines.extend(lines::find(region, contrast, true, tolerance.line));
        let mut kinds = vec![Kind::Paper; contrast.len()];
        for line in &lines {
            line.draw(region, tolerance.line, Kind::Line, &mut kinds);
        }

        let find = |cuts: &[usize]| {
            let is_part = |index: usize| contrast[index] > 0 && kinds[index] == Kind::Paper;
            let parts = Parts::new(region.width, region.height, is_part, |_| true).joined(true, cuts, |_, _| true);
            collect(region, paper, contrast, parts)
        };
        let (mut parts, mut owners, mut list) = find(&[]);
        let cuts = if tolerance.neighbors_touch { find_cuts(region, contrast, &list) } else { Vec::new() };
        if !cuts.is_empty() {
            (parts, owners, list) = find(&cuts);
        }
        for mark in &mut list {
            mark.role = if is_side(region, mark, &lines) { Role::Outline } else { first_role(region, mark) };
        }
        find_outlines(region, &mut list);
        find_icons(&mut list, region.size);
        attach(region, &mut list, &cuts);

        let mut marks = Self { list, kinds, lines, parts, owners };
        marks.color(region.width);
        let letters = Area::around(letters(&marks.list).map(|(_, area)| area)).or_else(|| {
            // A dash or a single stem may look like a line that separates.
            let close = region.frame.grown(3, region.width, region.height);
            let is_close =
                |line: &Line| line.area().within(&close).is_some_and(|part| part.size() == line.area().size());
            marks.lines.iter().any(is_close).then_some(region.frame)
        });
        if let Some(letters) = letters {
            marks.take_lines(region, &letters, tolerance.line);
        }
        marks
    }

    /// Sets the kind of the pixels of every mark.
    fn color(&mut self, width: usize) {
        for (run, owner) in self.parts.runs.iter().zip(&self.owners) {
            let is_letter = self.list[*owner as usize].role == Role::Letter;
            self.kinds[run.pixels(width)].fill(if is_letter { Kind::Letter } else { Kind::Other });
        }
    }

    /// Moves the lines that are part of the text to the letters.
    fn take_lines(&mut self, region: &Region, letters: &Area, alike: u8) {
        let lines = std::mem::take(&mut self.lines);
        let (text, others): (Vec<Line>, Vec<Line>) =
            lines.into_iter().partition(|line| line.belongs_to(letters, region, &self.kinds));
        self.lines = others;
        // What is left of letters on the other side of such a line.
        let is_rest = |mark: &Mark| {
            let is_small = mark.area.height() * 4 <= region.size && mark.area.width() <= region.size;
            is_small && text.iter().any(|line| line.touches(&mark.area).contains(&true))
        };
        for mark in self.list.iter_mut().filter(|mark| mark.role == Role::Outside) {
            if is_rest(mark) {
                mark.role = Role::Letter;
            }
        }
        self.color(region.width);
        for line in &text {
            line.draw(region, alike, Kind::Letter, &mut self.kinds);
        }
    }

    pub fn has_letters(&self) -> bool {
        self.kinds.contains(&Kind::Letter)
    }

    /// Whether there is hardly anything but paper in the box.
    pub fn are_few(&self, region: &Region) -> bool {
        let frame = region.frame;
        let rows = (frame.top..frame.bottom).map(|y| &self.kinds[y * region.width..][frame.left..frame.right]);
        let count = rows.flatten().filter(|kind| **kind != Kind::Paper).count();
        count * 50 < frame.size()
    }

    /// The part of what is in the box that belongs to marks with certain roles, from 0 to 1.
    pub fn share(&self, has_role: impl Fn(Role) -> bool) -> f64 {
        let all: u64 = self.list.iter().map(|mark| mark.own).sum();
        let some: u64 = self.list.iter().filter(|mark| has_role(mark.role)).map(|mark| mark.own).sum();
        some as f64 / all.max(1) as f64
    }

    /// The pixels of the letters.
    pub fn letters(&self) -> Vec<bool> {
        self.kinds.iter().map(|kind| *kind == Kind::Letter).collect()
    }

    /// The pixels of the letters without the faint ones around the strokes.
    pub fn strokes(&self, contrast: &[u8], width: usize) -> Vec<bool> {
        let mut strokes = self.letters();
        for (run, owner) in self.parts.runs.iter().zip(&self.owners) {
            let mark = &self.list[*owner as usize];
            if mark.role == Role::Letter {
                for index in run.pixels(width) {
                    strokes[index] = u32::from(contrast[index]) * 10 >= u32::from(mark.peak) * 3;
                }
            }
        }
        strokes
    }

    /// Adds what is no mark of its own but the trace of something soft, such as the outer part of a shadow.
    pub fn add_traces(&self, region: &Region, soft: &mut [bool]) {
        let letters = self.list.iter().filter(|mark| mark.role == Role::Letter);
        let faint = letters.map(|mark| mark.peak).max().map_or(4, |peak| (peak / 10).max(4));
        for (run, owner) in self.parts.runs.iter().zip(&self.owners) {
            let mark = &self.list[*owner as usize];
            let is_small = mark.area.height() <= region.size && mark.area.width() <= 4 * region.size;
            if mark.role != Role::Letter && mark.peak <= faint && is_small {
                soft[run.pixels(region.width)].fill(true);
            }
        }
    }

    /// Takes everything in the box for letters that is part of something larger. In a picture they may run into
    /// something that has their color.
    pub fn claim(&mut self, region: &Region) {
        let own: u64 = self.list.iter().map(|mark| mark.own).sum();
        for (run, owner) in self.parts.runs.iter().zip(&self.owners) {
            let mark = &self.list[*owner as usize];
            let is_larger = matches!(mark.role, Role::Outside | Role::Tall);
            let frame = region.frame;
            if is_larger && mark.own * 20 >= own && (frame.top..frame.bottom).contains(&run.row) {
                let (start, end) = (run.start.max(frame.left), run.end.min(frame.right));
                let origin = run.row * region.width;
                self.kinds[origin + start.min(end)..origin + end].fill(Kind::Letter);
            }
        }
    }

    /// Lets the lines that stay go on where the letters were.
    pub fn continue_lines(&self, region: &Region, hole: &[bool], filling: &mut [Pixel]) {
        for line in &self.lines {
            line.close(region, hole, filling);
        }
    }
}

/// Measures the marks that parts are made of.
fn collect(region: &Region, paper: &[Pixel], contrast: &[u8], parts: Parts) -> (Parts, Vec<u32>, Vec<Mark>) {
    let mut owners: Vec<u32> = Vec::with_capacity(parts.runs.len());
    let mut list: Vec<Mark> = Vec::new();
    for (index, run) in parts.runs.iter().enumerate() {
        let first = parts.first(index);
        if first == index {
            owners.push(list.len() as u32);
            list.push(Mark { area: run.area(), ..Mark::default() });
        } else {
            owners.push(owners[first]);
        }
        list[owners[index] as usize].add(region, paper, contrast, run);
    }
    (parts, owners, list)
}

/// Rows whose upper sides part letters from those of a neighboring line that touch them.
fn find_cuts(region: &Region, contrast: &[u8], list: &[Mark]) -> Vec<usize> {
    let (frame, size, most) = (region.frame, region.size, region.size + 6);
    let beyond = (size / 4).max(4);
    let (mut goes_up, mut goes_down) = (false, false);
    for mark in list {
        let height = mark.area.height();
        // It is partly in the box and partly in none.
        let is_shared = mark.own * 7 >= mark.mass && mark.taken * 5 <= mark.mass * 4 && height <= 3 * most;
        let is_high = height * 6 >= 7 * most || (mark.own * 2 < mark.mass && height * 7 >= size * 8);
        if is_shared && is_high {
            goes_up |= mark.area.top + beyond < frame.top;
            goes_down |= mark.area.bottom > frame.bottom + beyond;
        }
    }
    let ink = |y: usize| -> u64 {
        let row = &contrast[y * region.width..][frame.left..frame.right];
        row.iter().map(|contrast| u64::from(*contrast)).sum()
    };
    let calmest = |rows: Range<usize>, side: usize| rows.min_by_key(|&y| (ink(y), y.abs_diff(side)));
    let reach = size / 4 + 1;
    let mut cuts = Vec::new();
    if goes_up {
        let rows = frame.top.saturating_sub(reach)..(frame.top + reach / 2 + 1).min(region.height);
        cuts.extend(calmest(rows, frame.top));
    }
    if goes_down {
        let rows = frame.bottom.saturating_sub(reach / 2)..(frame.bottom + reach + 1).min(region.height);
        cuts.extend(calmest(rows, frame.bottom).map(|y| y + 1));
    }
    cuts
}

/// Whether a mark is one side of a border: it stands between two lines, or between one and the end of the region.
fn is_side(region: &Region, mark: &Mark, lines: &[Line]) -> bool {
    let area = &mark.area;
    let touches =
        lines.iter().map(|line| line.touches(area)).fold([false; 2], |all, one| [all[0] | one[0], all[1] | one[1]]);
    let is_held = (touches[0] || area.top == 0) && (touches[1] || area.bottom == region.height);
    area.height() * 2 >= region.size && is_held && touches.contains(&true)
}

/// What a mark seems to be when nothing else is looked at.
fn first_role(region: &Region, mark: &Mark) -> Role {
    let (width, height, most) = (mark.area.width(), mark.area.height(), region.size + 6);
    let is_small = height <= most && (width <= most || mark.area.shared_columns(&region.frame) * 2 >= width);
    let is_inside = mark.own * 2 >= mark.mass
        || (mark.own * 7 >= mark.mass && mark.taken * 2 >= mark.mass)
        || (is_small && mark.own * 10 >= mark.mass * 3);
    if !is_inside {
        Role::Outside
    } else if height * 2 > 3 * most && mark.taken * 5 < mark.mass * 4 {
        Role::Tall
    } else {
        Role::Letter
    }
}

/// The marks that are letters, with their places in the list.
fn letters(list: &[Mark]) -> impl Iterator<Item = (usize, Area)> {
    let letters = list.iter().enumerate().filter(|(_, mark)| mark.role == Role::Letter);
    letters.map(|(index, mark)| (index, mark.area))
}

/// Finds the border of a button or a label: something thin around most of the letters.
fn find_outlines(region: &Region, list: &mut [Mark]) {
    let candidates: Vec<(usize, Area)> = letters(list).collect();
    let mass: u64 = candidates.iter().map(|(index, _)| list[*index].mass).sum();
    for (index, area) in &candidates {
        if area.width() * 2 < region.frame.width() || list[*index].count * 3 >= area.size() {
            continue;
        }
        let mut inside: Vec<(usize, Area)> =
            candidates.iter().filter(|(_, other)| area.surrounds(other)).copied().collect();
        let Some(content) = Area::around(inside.iter().map(|(_, area)| *area)) else { continue };
        let content_mass: u64 = inside.iter().map(|(index, _)| list[*index].mass).sum();
        if content_mass * 2 < mass - list[*index].mass || area.height() * 5 <= content.height() * 6 {
            continue;
        }
        // Parts of one sign do not count, because a sign may well have a frame.
        inside.sort_unstable_by_key(|(_, area)| area.left);
        let (mut columns, mut end) = (1, inside[0].1.right);
        for (_, area) in &inside {
            columns += usize::from(area.left > end);
            end = end.max(area.right);
        }
        if columns > 1 {
            list[*index].role = Role::Outline;
        }
    }
}

/// Finds something at either end that is no letter: it keeps its distance, and is larger than the rest, colorful, or
/// has a color of its own and does not look like a letter. `size` is about how high the line is.
fn find_icons(list: &mut [Mark], size: usize) {
    for is_last in [false, true] {
        let stacks = stacked(letters(list));
        let ends = if is_last { stacks.split_last() } else { stacks.split_first() };
        let Some(((icon, members), others)) = ends else { return };
        let Some(text) = Area::around(others.iter().map(|(area, _)| *area)) else { return };
        let (width, height, line) = (icon.width(), icon.height(), text.height());
        // A single character with a full stop: without it there would be no text.
        if line * 2 < size {
            continue;
        }
        let gap = icon.columns_between(&text);
        if gap * 4 < line || width * 2 < height || width * 5 > height * 8 {
            continue;
        }
        let is_varied = others.iter().any(|(area, _)| area.height() * 6 < line * 5);
        let is_centered = (icon.top + icon.bottom).abs_diff(text.top + text.bottom) * 3 <= line * 2;
        let is_larger =
            height * 50 > line * 64 && is_centered && gap * 5 >= line * 3 && (is_varied || height * 2 > line * 3);
        let sum = |members: &mut dyn Iterator<Item = usize>| {
            members.fold(Mark::default(), |mut sum, index| {
                sum.join(&list[index]);
                sum
            })
        };
        let whole = sum(&mut members.iter().copied());
        let rest = sum(&mut others.iter().flat_map(|(_, members)| members).copied());
        let is_high = height * 4 > line * 3;
        let is_colorful = whole.evenness() < 0.85;
        // One or two letters may touch others, or be brackets.
        let mut heights: Vec<usize> = others.iter().map(|(area, _)| area.height()).collect();
        heights.sort_unstable();
        let highest = heights[heights.len().saturating_sub(3)];
        let is_full = whole.mass * 3 > 2 * u64::from(whole.peak) * icon.size() as u64;
        let is_foreign = !whole.is_parallel(&rest) && (height * 10 >= highest * 11 || is_full);
        if is_larger || (is_high && (is_colorful || is_foreign)) {
            for index in members {
                list[*index].role = Role::Icon;
            }
        }
    }
}

/// Adds the parts of letters and the letters that a box a little too small has missed.
fn attach(region: &Region, list: &mut [Mark], cuts: &[usize]) {
    let known: Vec<(usize, Area)> = letters(list).collect();
    let Some(line) = Area::around(known.iter().map(|(_, area)| *area)) else { return };
    let (width, height, size) = (region.width, region.height, region.size);
    let close = region.frame.grown((size / 8).max(3) + 1, width, height);
    let is_missed = |mark: &Mark| {
        let area = mark.area;
        let is_whole = area.left > 0
            && area.top > 0
            && area.right < width
            && area.bottom < height
            && !cuts.contains(&area.top)
            && !cuts.contains(&area.bottom);
        let is_small = area.height() <= size + 6
            && (area.width() <= size + 6 || area.shared_columns(&region.frame) * 2 >= area.width());
        let belongs_to = |(other, place): &(usize, Area)| {
            // The box has cut it, it is a dot or an accent, or the next letter of the line.
            let is_cut = mark.own * 5 >= mark.mass;
            let is_accent =
                area.shared_columns(place) > 0 && area.rows_between(place) * 5 <= size && area.height() * 5 <= size * 2;
            let is_next = area.shared_rows(&line) * 2 > area.height() && area.columns_between(place) * 8 <= size + 8;
            (is_cut || is_accent || is_next) && mark.resembles(&list[*other])
        };
        let is_candidate = mark.role == Role::Outside && area.overlaps(&close) && is_whole && is_small;
        is_candidate && mark.evenness() >= 0.85 && known.iter().any(belongs_to)
    };
    let missed: Vec<usize> = (0..list.len()).filter(|&index| is_missed(&list[index])).collect();
    for index in missed {
        list[index].role = Role::Letter;
    }
}

/// Puts areas together that lie one above the other, such as the two parts of an "i", from left to right.
pub(super) fn stacked(areas: impl Iterator<Item = (usize, Area)>) -> Vec<(Area, Vec<usize>)> {
    let mut areas: Vec<(usize, Area)> = areas.collect();
    areas.sort_unstable_by_key(|(index, area)| (area.left, area.top, *index));
    let mut stacks: Vec<(Area, Vec<usize>)> = Vec::new();
    for (index, area) in areas {
        if let Some((stack, members)) = stacks.last_mut()
            && stack.shared_columns(&area) * 2 > stack.width().min(area.width())
        {
            *stack = stack.joined(&area);
            members.push(index);
        } else {
            stacks.push((area, vec![index]));
        }
    }
    stacks
}
