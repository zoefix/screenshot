use std::collections::BTreeSet;

use super::*;

const BLACK: Pixel = [0, 0, 0, 255];
const WHITE: Pixel = [255; 4];

struct Made {
    pixels: Vec<Pixel>,
    size: (i32, i32),
}

fn made(width: i32, height: i32, color: impl Fn(i32, i32) -> Pixel) -> Made {
    let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    Made { pixels: places.map(|(x, y)| color(x, y)).collect(), size: (width, height) }
}

impl Made {
    fn image(&self) -> Image<'_> {
        let (width, height) = self.size;
        image(self.pixels.as_flattened(), width, Part::new(0, 0, width, height)).unwrap()
    }
}

/// What is different in two pictures of the same size, seen from a block.
fn patch(before: &Made, after: &Made, line: Part, neighbors: &[Neighbor], origin: (i32, i32)) -> Patch {
    Patch::new(&[line], neighbors, &Pair { original: before.image(), erased: after.image() }, origin, 1.0)
}

fn blank(width: i32, height: i32) -> Made {
    made(width, height, |_, _| WHITE)
}

#[test]
fn has_only_the_pixels_that_are_different() {
    let is_ink = |x: i32, y: i32| (20..24).contains(&x) && (15..17).contains(&y);
    let page = made(60, 40, |x, y| if is_ink(x, y) { BLACK } else { WHITE });
    let line = Part::new(18, 12, 20, 8);
    let found = patch(&page, &blank(60, 40), line, &[], (100, 200));
    let stretches: Vec<(Stretch, &[Pixel])> = found.stretches().collect();
    let stretch = |y: i32| (Stretch { x: 120, y, count: 4 }, &[WHITE; 4] as &[Pixel]);
    assert_eq!(stretches, [stretch(215), stretch(216)]);
    assert_eq!(found.area(), Part::new(120, 215, 4, 2));
    let nothing = patch(&page, &page, line, &[], (0, 0));
    assert!(nothing.is_empty() && nothing.area().is_empty());
}

/// Where the boxes of two lines overlap, each letter still belongs to one of them.
#[test]
fn neighbors_share_nothing() {
    let (page, blank) = (made(40, 40, |_, _| BLACK), blank(40, 40));
    let (upper, lower) = (Part::new(5, 5, 30, 14), Part::new(5, 16, 30, 14));
    let places = |line: Part, area: Part, is_earlier: bool| -> BTreeSet<(i32, i32)> {
        let patch = patch(&page, &blank, line, &[Neighbor { area, is_earlier }], (0, 0));
        let stretches = patch.stretches().map(|(stretch, _)| stretch);
        stretches.flat_map(|Stretch { x, y, count }| (x..x + count as i32).map(move |x| (x, y))).collect()
    };
    let (first, second) = (places(upper, lower, false), places(lower, upper, true));
    assert!(first.is_disjoint(&second) && first.len() + second.len() == 1600);
    // Half way through what they have in common one of them ends and the other one begins.
    assert!(first.contains(&(20, 17)) && second.contains(&(20, 18)));
}

/// The full stop of "1." and the first character behind it, which reading has found two pixels too late.
#[test]
fn a_mark_keeps_its_pixels() {
    let page = made(60, 40, |x, y| {
        let is_mark = (12..15).contains(&x) && (20..23).contains(&y);
        let is_letter = (18..38).contains(&x) && (10..24).contains(&y);
        if is_mark || is_letter { BLACK } else { WHITE }
    });
    let blank = blank(60, 40);
    let (line, mark) = (Part::new(20, 8, 20, 18), Part::new(4, 8, 16, 18));
    let (line, mark) = divided(line, mark, &Pair { original: page.image(), erased: blank.image() });
    assert_eq!((line, mark), (Part::new(17, 8, 23, 18), Part::new(4, 8, 13, 18)));
    let found = patch(&page, &blank, line, &[Neighbor { area: mark, is_earlier: true }], (0, 0));
    assert_eq!(found.area(), Part::new(18, 10, 20, 14));
}

#[test]
fn what_is_transparent_becomes_opaque() {
    let (page, pale) = (made(4, 4, |_, _| BLACK), made(4, 4, |_, _| [0x30, 0x20, 0x10, 0x80]));
    let found = patch(&page, &pale, Part::new(0, 0, 4, 4), &[], (0, 0));
    assert!(found.stretches().flat_map(|(_, colors)| colors).all(|color| *color == [0xAF, 0x9F, 0x8F, 0xFF]));
    assert!(!found.is_empty());
}

#[test]
fn a_few_pixels_say_nothing_about_a_ground() {
    let ground = made(90, 30, |x, _| if x == 0 { BLACK } else { [100 + (x / 3) as u8; 4] });
    let (dark, light) = grays(&ground.image(), &[Part::new(0, 0, 90, 30)]).unwrap();
    assert!((100..=103).contains(&dark) && (126..=129).contains(&light), "{dark}, {light}");
    assert_eq!(grays(&ground.image(), &[]), None);
}

#[test]
fn everything_that_may_change_is_around_a_line() {
    let whole = Part::new(0, 0, 200, 100);
    // Half as much more than the line is high, and four pixels.
    assert_eq!(surroundings(&[Frame::new(50.0, 40.0, 60.0, 20.0)], whole, 1.0), Part::new(16, 6, 128, 88));
    assert_eq!(reach(&Part::new(0, 0, 2, 60), 1.0), 16, "a column is as wide as its characters");
    assert!(surroundings(&[], whole, 1.0).is_empty());
}
