//! Reads lines, several at once, with a model that takes one at a time, whatever language it is in.

mod decoder;
mod ink;
mod korean;
mod places;
mod signs;

use std::cmp::Reverse;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::{self, available_parallelism};

use screenshot_reading::{Area, Line};
use screenshot_translation::GoOn;

use self::decoder::Decoder;
use self::ink::Ink;
pub use self::korean::Korean;
use self::places::{Placed, Strip};
use crate::net::Net;
use crate::pixels::Pixels;
use crate::trouble::Trouble;

/// The model wants every line this high.
const HEIGHT: usize = 48;
/// Shorter lines are filled up to this, as when it was trained. Longer ones are squeezed into what it can take.
const SHORTEST: usize = 320;
const LONGEST: usize = 3200;
/// What is less certain than this is no text.
const LEAST: f32 = 0.5;
/// Each thread reads a line alone, which is faster than sharing the work on one of them. Each takes about 20 MB.
const MOST_READERS: usize = 16;
/// Of the list of letters, in bytes.
const LONGEST_LIST: u64 = 1 << 20;

pub struct Reader {
    net: Net,
    decoder: Decoder,
}

impl Reader {
    /// A model, and the letters that it knows, one on each line.
    pub fn open(folder: &Path, model: &str, letters: &str) -> Result<Self, Trouble> {
        let list = folder.join(letters);
        let size = fs::metadata(&list).map_err(Trouble::during("the list of letters"))?.len();
        if size > LONGEST_LIST {
            return Err(Trouble::Failed("the list of letters is too long".into()));
        }
        let letters = fs::read_to_string(&list).map_err(Trouble::during("the list of letters"))?;
        Ok(Self { net: Net::open(&folder.join(model))?, decoder: Decoder::new(&letters) })
    }

    /// What is written in each of these areas. None where there is no text.
    pub fn read(&self, picture: &Pixels<'_>, areas: &[Area], go_on: GoOn<'_>) -> Result<Vec<Option<Line>>, Trouble> {
        let mut lines: Vec<(usize, usize)> = areas.iter().map(length).enumerate().collect();
        lines.sort_by_key(|&(_, length)| Reverse(length));
        let (next, found) = (AtomicUsize::new(0), Mutex::new(vec![None; areas.len()]));
        // Each takes the next line that nobody has read yet, the longest ones first.
        let work = |net: Net| -> Result<(), Trouble> {
            while let Some(&(index, own)) = lines.get(next.fetch_add(1, Ordering::Relaxed)) {
                go_on()?;
                let line = self.line(&net, picture, areas[index], own)?;
                found.lock().unwrap_or_else(PoisonError::into_inner)[index] = line;
            }
            Ok(())
        };
        let readers = available_parallelism().map_or(1, usize::from).min(MOST_READERS).min(lines.len());
        thread::scope(|scope| {
            let workers: Vec<_> = (0..readers)
                .map(|_| {
                    let net = self.net.alone();
                    scope.spawn(|| work(net))
                })
                .collect();
            let given_up = |_| Err(Trouble::Failed("a reader has given up".into()));
            workers.into_iter().try_for_each(|worker| worker.join().unwrap_or_else(given_up))
        })?;
        Ok(found.into_inner().unwrap_or_else(PoisonError::into_inner))
    }

    /// `own` is how long the line is once it has the right height.
    fn line(&self, net: &Net, picture: &Pixels<'_>, area: Area, own: usize) -> Result<Option<Line>, Trouble> {
        let length = own.next_multiple_of(32).max(SHORTEST);
        let strip = picture.part(area, own, HEIGHT);
        let mut input = vec![0.0; 3 * HEIGHT * length];
        write(&strip, &mut input, length);
        let (shape, values) = net.run([1, 3, HEIGHT, length], input)?;
        let steps = match shape[..] {
            [1, steps, count] if steps > 0 && count == self.decoder.count() => steps,
            _ => return Err(Trouble::Failed(format!("the model that reads answers with {shape:?}"))),
        };
        let (seen, confidence) = self.decoder.letters(&values);
        if confidence < LEAST {
            return Ok(None);
        }
        let (ink, step) = (Ink::of(&strip), length as f32 / steps as f32);
        let strip = Strip { seen: &seen, step, width: own as f32, height: HEIGHT as f32, ink: &ink };
        let size = strip.size();
        let seen = signs::corrected(seen.clone(), &ink, step, size);
        let letters = Strip { seen: &seen, ..strip }.letters();
        Ok(line(&letters, area, area.width / own as f32, confidence))
    }
}

/// How long a line is once it has the right height.
fn length(area: &Area) -> usize {
    ((HEIGHT as f32 * area.width / area.height).ceil() as usize).clamp(1, LONGEST)
}

/// As one plane each for blue, green and red, from -1 to 1. What is already there stays behind the end of the line.
fn write(line: &Pixels<'_>, to: &mut [f32], length: usize) {
    for (channel, plane) in to.chunks_exact_mut(HEIGHT * length).enumerate() {
        for (y, row) in plane.chunks_exact_mut(length).enumerate() {
            for (number, pixel) in row.iter_mut().zip(line.row(y).chunks_exact(4)) {
                *number = f32::from(pixel[channel]) / 127.5 - 1.0;
            }
        }
    }
}

/// Back in the pixels of the picture, each of which has `zoom` of those of the strip. Nothing when there are only
/// spaces.
fn line(letters: &[Placed], area: Area, zoom: f32, confidence: f32) -> Option<Line> {
    let is_written = |placed: &Placed| !placed.letter.is_whitespace();
    let (first, last) = (letters.iter().position(is_written)?, letters.iter().rposition(is_written)?);
    let letters = &letters[first..=last];
    // A quarter of a pixel is more than anybody can tell.
    let place = |x: f32| ((area.x + x * zoom) * 4.0).round() / 4.0;
    Some(Line {
        text: letters.iter().map(|placed| placed.letter).collect(),
        area,
        confidence,
        letters: letters.iter().map(|placed| (place(placed.from), place(placed.to))).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::testing::drawn;

    #[test]
    fn a_line_gets_as_long_as_its_height_asks_for() {
        let area = |width, height| Area { x: 0.0, y: 0.0, width, height };
        assert_eq!(length(&area(100.0, 24.0)), 200);
        assert_eq!(length(&area(100.5, 24.0)), 201);
        assert_eq!(length(&area(0.001, 40.0)), 1);
        assert_eq!(length(&area(9000.0, 20.0)), LONGEST);
    }

    #[test]
    fn colors_become_numbers_around_zero() {
        let rows = ["#."; HEIGHT];
        let mut numbers = vec![0.0; 3 * HEIGHT * 4];
        write(&drawn(&rows), &mut numbers, 4);
        let (dark, light) = (20.0 / 127.5 - 1.0, 240.0 / 127.5 - 1.0);
        assert_eq!(numbers[..8], [dark, light, 0.0, 0.0, dark, light, 0.0, 0.0]);
        assert_eq!(numbers[numbers.len() - 4..], [dark, light, 0.0, 0.0]);
    }

    #[test]
    fn spaces_at_the_ends_do_not_count() {
        let area = Area { x: 10.0, y: 5.0, width: 50.0, height: 12.0 };
        let placed = |(index, letter): (usize, char)| {
            let from = index as f32 * 20.0;
            Placed { letter, from, to: from + 20.0 }
        };
        let letters: Vec<Placed> = " a設 b  ".chars().enumerate().map(placed).collect();
        let line = line(&letters, area, 0.25, 0.9).unwrap();
        assert_eq!(line.text, "a設 b");
        assert_eq!(line.letters, [(15.0, 20.0), (20.0, 25.0), (25.0, 30.0), (30.0, 35.0)]);
        assert_eq!(line.area, area);
        assert!(super::line(&letters[..1], area, 0.25, 0.9).is_none());
    }
}
