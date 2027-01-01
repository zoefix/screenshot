//! Looks at the bar of a selection with high contrast. The program only pretends that the system wants it, because
//! nobody should find another look on their computer after a check.

use std::collections::HashMap;
use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;

use super::super::hand::{move_to, press};
use super::super::pins::look;
use super::super::tour::{Done, Tour};
use super::reader::Reader;
use crate::contrast::light;
use crate::geometry::{Area, Point};
use crate::monitors;
use crate::texts::{self, Text};

/// How much better something has to be seen than what it lies on, as WCAG counts it.
const LEAST: f32 = 7.0;
/// A few pixels of a color may be there by accident.
const MOST_STRAY: usize = 3;
const BLACK: [u8; 3] = [0; 3];
const WHITE: [u8; 3] = [255; 3];

fn ratio(one: [u8; 3], other: [u8; 3]) -> f32 {
    let bright = |[blue, green, red]: [u8; 3]| light([red, green, blue].map(|part| f32::from(part) / 255.0)) + 0.05;
    let (one, other) = (bright(one), bright(other));
    one.max(other) / one.min(other)
}

/// The color that most of the pixels have, and how well the one is seen that stands out most.
fn ground_and_contrast(pixels: &[[u8; 3]]) -> Option<([u8; 3], f32)> {
    let mut counts: HashMap<[u8; 3], usize> = HashMap::new();
    pixels.iter().for_each(|pixel| *counts.entry(*pixel).or_default() += 1);
    let ground = *counts.iter().max_by_key(|(_, count)| **count)?.0;
    let inks = counts.iter().filter(|(_, count)| **count > MOST_STRAY).map(|(ink, _)| ratio(*ink, ground));
    Some((ground, inks.fold(1.0, f32::max)))
}

/// Nothing of the picture shines through, and everybody can tell what is on it.
fn is_clear(name: Text, place: Area, ground: [u8; 3]) -> Done {
    let (found, contrast) = ground_and_contrast(&look(place)?).ok_or("there is nothing to see")?;
    if found != ground {
        return Err(format!("the ground of \"{}\" is {found:?} and not {ground:?}", name.get()));
    }
    if contrast < LEAST {
        return Err(format!("\"{}\" is seen only {contrast:.1} times as well as its ground", name.get()));
    }
    Ok(())
}

pub fn check(tour: &Tour<'_>) -> Done {
    let reader = Reader::new()?;
    tour.select((0.3, 0.3), (0.5, 0.5))?;
    let (curtain, _) = monitors::keyboard();
    let size = reader.find(curtain, texts::SIZE.get())?.place;
    // Nothing lights up where the pointer is now, and everything has come in.
    let Area { left, top, .. } = tour.monitor.place;
    move_to(Point::new(left + 9, top + 9));
    sleep(Duration::from_millis(500));
    tour.keep("high contrast")?;

    is_clear(texts::SIZE, size, BLACK)?;
    for name in [texts::SELECTION_READ, texts::SELECTION_PIN, texts::SAVE, texts::CANCEL] {
        is_clear(name, reader.find(curtain, name.get())?.place, BLACK)?;
    }
    is_clear(texts::COPY, reader.find(curtain, texts::COPY.get())?.place, WHITE)?;
    // Its ends are round, so the line around it begins at half its height.
    let middle = size.middle().y;
    let edge = Area { top: middle, right: size.left + tour.pixels(2.0), bottom: middle + 1, ..size };
    if look(edge)?.iter().all(|pixel| ratio(*pixel, BLACK) < LEAST) {
        return Err("there is no line around the glass".into());
    }
    press(VK_ESCAPE);
    tour.app.wait("hidden").map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_stray_pixels_are_no_ink() {
        let mut pixels = vec![BLACK; 50];
        pixels.extend([WHITE; MOST_STRAY]);
        assert_eq!(ground_and_contrast(&pixels), Some((BLACK, 1.0)));
        pixels.push(WHITE);
        let (ground, contrast) = ground_and_contrast(&pixels).unwrap();
        assert!(ground == BLACK && contrast > 20.0);
        assert_eq!(ground_and_contrast(&[]), None);
    }
}
