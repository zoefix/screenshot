//! Text in letters and spaces that looks the way it does on the screen.

use super::EDGE;
use super::strip::Strip;
use crate::letters;

/// The furthest that something is moved to the right, in letters.
const FARTHEST: f64 = 400.0;

/// The most empty lines in a row.
const MOST_EMPTY: f64 = 2.0;

/// Also at the edge, in sizes of the line's own font: large letters are measured less exactly.
const OWN_EDGE: f64 = 0.3;

/// Puts lines where they are. They come from top to bottom.
pub(super) fn text(strips: Vec<Strip>) -> String {
    let left = strips.iter().map(|strip| strip.start).fold(f64::INFINITY, f64::min);
    let Some(width) = letter_width(&strips) else { return String::new() };
    let rows = rows(strips);
    let step = usual_step(&rows);
    let mut text = String::new();
    let mut last: Option<f64> = None;
    for row in rows {
        let center = center(&row);
        if let Some(last) = last {
            let empty = step.map_or(0.0, |step| ((center - last) / step).round() - 1.0).clamp(0.0, MOST_EMPTY);
            text.extend((0..=empty as usize).map(|_| '\n'));
        }
        last = Some(center);
        let (mut length, mut end) = (0, left);
        for strip in row {
            let distance = strip.start - left;
            let is_at_edge = length == 0 && distance < (EDGE * width).max(OWN_EDGE * strip.size);
            let place = if is_at_edge { 0 } else { (distance / width).round().min(FARTHEST) as usize };
            // Letters are not equally wide in most fonts, so the place may be taken already.
            let least = if length == 0 {
                0
            } else if strip.start - end > strip.size {
                2
            } else {
                1
            };
            let spaces = place.saturating_sub(length).max(least);
            text.extend((0..spaces).map(|_| ' '));
            text.push_str(&strip.text);
            length += spaces + columns(&strip.text);
            end = strip.end;
        }
    }
    text
}

/// How many letters of a program are as wide as this text. Chinese, Japanese and Korean ones count twice.
fn columns(text: &str) -> usize {
    let is_wide = |letter: char| letters::is_ideographic(letter) || letters::is_hangul(letter);
    text.chars().map(|letter| if is_wide(letter) { 2 } else { 1 }).sum()
}

/// The width of a letter in most lines. None without any.
fn letter_width(strips: &[Strip]) -> Option<f64> {
    let mut widths: Vec<(f64, usize)> = strips
        .iter()
        .map(|strip| (strip, columns(&strip.text)))
        .filter(|(_, count)| *count > 0)
        .map(|(strip, count)| (strip.length() / count as f64, count))
        .collect();
    widths.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = widths.iter().map(|width| width.1).sum::<usize>() / 2;
    let mut covered = 0;
    widths
        .iter()
        .find(|width| {
            covered += width.1;
            covered > half
        })
        .map(|width| width.0)
}

/// What is beside each other, each row from the start of the line to its end.
fn rows(strips: Vec<Strip>) -> Vec<Vec<Strip>> {
    let mut rows: Vec<Vec<Strip>> = Vec::new();
    for strip in strips {
        match rows.last_mut() {
            Some(row) if row.iter().any(|other| other.is_level(&strip)) => row.push(strip),
            _ => rows.push(vec![strip]),
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
    rows
}

fn center(row: &[Strip]) -> f64 {
    row.iter().map(Strip::center).sum::<f64>() / row.len() as f64
}

/// From one line to the next where nothing is between them: the smallest distance but for the errors of measuring it.
fn usual_step(rows: &[Vec<Strip>]) -> Option<f64> {
    let mut steps: Vec<f64> = rows.windows(2).map(|pair| center(&pair[1]) - center(&pair[0])).collect();
    steps.sort_by(f64::total_cmp);
    steps.get(steps.len() / 4).copied().filter(|&step| step > 0.0)
}
