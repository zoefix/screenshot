//! Whole animations, read back by decoders and compared with the pictures they were made of.

mod decoding;
mod recordings;

use std::collections::HashSet;

use screenshot_image::{Image, Pixel};

use self::decoding::{Shown, decode};
use self::recordings::{Recording, mix};
use super::AnimationFormat::{Apng, Gif, Webp};
use super::{Animation, AnimationFormat};
use crate::EncodeError;
use crate::alpha::straighten;

const FORMATS: [AnimationFormat; 3] = [Gif, Webp, Apng];

/// Pictures with the time each of them stays.
fn encode(
    format: AnimationFormat,
    (width, height): (usize, usize),
    quality: f64,
    pictures: impl IntoIterator<Item = (Vec<u8>, u32)>,
) -> Vec<u8> {
    let mut file = Vec::new();
    let write = |bytes: &[u8]| {
        file.extend_from_slice(bytes);
        true
    };
    let mut animation = Animation::new(format, width, height, quality, write).unwrap();
    for (picture, milliseconds) in pictures {
        let picture = Image::new(&picture, width, height, width * 4).unwrap();
        animation.add(&picture, milliseconds).unwrap();
    }
    animation.finish().unwrap();
    drop(animation);
    file
}

/// A picture with a color for every place: blue, green, red and alpha, premultiplied.
fn draw((width, height): (usize, usize), color: impl Fn(usize, usize) -> Pixel) -> Vec<u8> {
    (0..width * height).flat_map(|index| color(index % width, index / width)).collect()
}

fn pixels(picture: &[u8]) -> &[Pixel] {
    picture.as_chunks::<4>().0
}

/// What is on the screen at a certain time.
fn at(shown: &[Shown], milliseconds: u64) -> &[Pixel] {
    let mut end = 0;
    let screen = shown.iter().find(|shown| {
        end += shown.milliseconds;
        milliseconds < end
    });
    &screen.expect("the animation is not over yet").pixels
}

fn total(shown: &[Shown]) -> u64 {
    shown.iter().map(|shown| shown.milliseconds).sum()
}

/// The largest difference of a channel, and the average over all channels.
fn compare(screen: &[Pixel], picture: &[Pixel]) -> (u8, f64) {
    let levels = screen.as_flattened().iter().zip(picture.as_flattened()).map(|(one, other)| one.abs_diff(*other));
    let (most, sum) = levels.fold((0, 0.0), |(most, sum), level| (level.max(most), sum + f64::from(level)));
    (most, sum / screen.len() as f64 / 4.0)
}

/// A recording that has been made into an animation.
struct Film {
    pictures: Vec<Vec<u8>>,
    /// What is on the screen while each of the pictures is to be seen.
    screens: Vec<Vec<Pixel>>,
    bytes: usize,
}

impl Film {
    /// Checks what is true for every animation: it lasts as long as the recording, and nothing changes on the screen
    /// that does not change in the pictures.
    fn new(recording: &Recording, format: AnimationFormat, quality: f64) -> Self {
        let Recording { name, width, height, milliseconds, .. } = *recording;
        let pictures: Vec<Vec<u8>> = (0..recording.pictures).map(|index| recording.picture(index)).collect();
        let timed = pictures.iter().map(|picture| (picture.clone(), milliseconds));
        let file = encode(format, (width, height), quality, timed);
        println!("{name}: {} bytes as {format:?} with {quality}", file.len());

        let (shown, time) = (decode(format, &file), u64::from(milliseconds));
        assert!(total(&shown).abs_diff(time * pictures.len() as u64) <= 10, "{name}: {} ms", total(&shown));
        let screens: Vec<Vec<Pixel>> =
            (0..pictures.len() as u64).map(|index| at(&shown, index * time + time * 3 / 4).to_vec()).collect();

        // WebP draws whole blocks, because its compression spreads every change over them.
        let block = if format == Webp { 8 } else { 1 };
        for (index, pair) in pictures.windows(2).enumerate() {
            let [before, after] = [pixels(&pair[0]), pixels(&pair[1])];
            let mut changes = vec![false; width.div_ceil(block) * height.div_ceil(block)];
            let place = |position: usize| position / width / block * width.div_ceil(block) + position % width / block;
            for (position, (before, after)) in before.iter().zip(after).enumerate() {
                changes[place(position)] |= before != after;
            }
            for (position, screen) in screens[index].iter().enumerate().filter(|(index, _)| !changes[place(*index)]) {
                let now = screens[index + 1][position];
                assert_eq!(*screen, now, "{name} as {format:?}: picture {index} at {position}");
            }
        }
        Self { pictures, screens, bytes: file.len() }
    }

    fn is_exact(&self) -> bool {
        self.screens.iter().zip(&self.pictures).all(|(screen, picture)| *screen == pixels(picture))
    }

    /// The largest and the average difference of any picture.
    fn difference(&self) -> (u8, f64) {
        let differences =
            self.screens.iter().zip(&self.pictures).map(|(screen, picture)| compare(screen, pixels(picture)));
        differences.fold((0_u8, 0.0_f64), |all, one| (all.0.max(one.0), all.1.max(one.1)))
    }

    /// Whether every pixel is exact that has the same color all around, as in the areas of an interface.
    fn has_exact_areas(&self, width: usize) -> bool {
        const AROUND: usize = 4;
        self.screens.iter().zip(&self.pictures).all(|(screen, picture)| {
            let picture = pixels(picture);
            let height = picture.len() / width;
            let is_flat = |x: usize, y: usize| {
                let color = picture[y * width + x];
                (y - AROUND..=y + AROUND).all(|y| {
                    picture[y * width + x - AROUND..=y * width + x + AROUND].iter().all(|other| *other == color)
                })
            };
            (AROUND..height - AROUND)
                .flat_map(|y| (AROUND..width - AROUND).map(move |x| (x, y)))
                .all(|(x, y)| !is_flat(x, y) || screen[y * width + x] == picture[y * width + x])
        })
    }
}

/// What is left of a picture when it comes out of a movie: areas are a little off, and around text there is noise. Both
/// are different in every picture.
fn from_movie(recording: &Recording, index: usize) -> Vec<u8> {
    let (width, height) = (recording.width, recording.height);
    let picture = recording.picture(index);
    let picture = pixels(&picture);
    draw((width, height), |x, y| {
        let pixel = picture[y * width + x];
        let right = picture[y * width + (x + 1).min(width - 1)];
        let below = picture[(y + 1).min(height - 1) * width + x];
        let offset = if pixel[1].abs_diff(right[1]).max(pixel[1].abs_diff(below[1])) > 40 {
            mix((index * 4096 + y) * 4096 + x) % 9
        } else {
            mix((index * 4096 + y / 8) * 4096 + x / 8) % 3 + 3
        };
        let [blue, green, red] = [0, 1, 2].map(|channel| (usize::from(pixel[channel]) + offset).clamp(4, 259) - 4);
        [blue as u8, green as u8, red as u8, 255]
    })
}

/// Makes films of a recording in all formats and checks their sizes: at most this many bytes as GIF, WebP and APNG with
/// the usual quality.
fn check_sizes(recording: &Recording, limits: [usize; 3]) {
    for (format, limit) in FORMATS.into_iter().zip(limits) {
        let bytes = Film::new(recording, format, 0.8).bytes;
        assert!(bytes <= limit, "{}: {bytes} instead of {limit} bytes as {format:?}", recording.name);
    }
}

const PICTURES: usize = 14;

fn recordings() -> [Recording; 5] {
    Recording::all(240, 160, PICTURES)
}

#[test]
fn typing() {
    let [recording, ..] = recordings();
    for format in FORMATS {
        assert!(Film::new(&recording, format, 1.0).is_exact(), "{format:?}");
    }
    assert!(Film::new(&recording, Gif, 0.5).difference().0 <= 10, "text stays as it is");
    check_sizes(&recording, [4_000, 3_200, 4_800]);
}

#[test]
fn a_moving_window() {
    let [_, recording, ..] = recordings();
    assert!(Film::new(&recording, Apng, 1.0).is_exact());
    let film = Film::new(&recording, Gif, 1.0);
    assert!(film.has_exact_areas(recording.width));
    assert!(film.difference().1 < 1.0, "{:?}", film.difference());
    // Seen from afar, the gradient behind the window has no steps.
    let (screen, picture) = (&film.screens[0], pixels(&film.pictures[0]));
    for (left, top) in [(0, 0), (0, 120), (100, 144), (200, 8), (216, 80), (232, 152)] {
        for channel in 0..3 {
            let average = |pixels: &[Pixel]| {
                let sum: usize = (0..64)
                    .map(|index| usize::from(pixels[(top + index / 8) * recording.width + left + index % 8][channel]))
                    .sum();
                sum as f64 / 64.0
            };
            let (reached, goal) = (average(screen), average(picture));
            assert!((reached - goal).abs() < 2.0, "{goal} became {reached} at {left}, {top}");
        }
    }
    let half = Film::new(&recording, Gif, 0.5);
    assert!(half.has_exact_areas(recording.width));
    assert!(half.bytes * 3 < film.bytes * 2, "{} instead of {} bytes", half.bytes, film.bytes);
    check_sizes(&recording, [32_000, 15_500, 16_000]);
}

#[test]
fn scrolling() {
    let [_, _, recording, ..] = recordings();
    for format in FORMATS {
        assert!(Film::new(&recording, format, 1.0).is_exact(), "{format:?}");
    }
    assert!(Film::new(&recording, Gif, 0.5).difference().0 <= 10, "text stays as it is");
    check_sizes(&recording, [24_500, 22_000, 26_000]);
}

#[test]
fn a_video_in_a_corner() {
    let [_, _, _, recording, _] = recordings();
    assert!(Film::new(&recording, Apng, 1.0).is_exact());
    let best = Film::new(&recording, Gif, 1.0);
    assert!(best.has_exact_areas(recording.width));
    assert!(best.difference().1 < 1.0, "{:?}", best.difference());
    let half = Film::new(&recording, Gif, 0.5);
    assert!(half.has_exact_areas(recording.width));
    assert!(half.bytes * 5 < best.bytes * 3, "{} instead of {} bytes", half.bytes, best.bytes);

    let best = Film::new(&recording, Webp, 1.0);
    assert!(best.difference().1 < 2.0, "{:?}", best.difference());
    assert!(Film::new(&recording, Webp, 0.5).bytes * 5 < best.bytes * 3);
    check_sizes(&recording, [56_000, 19_000, 135_000]);
}

#[test]
fn a_fade() {
    let [.., recording] = recordings();
    assert!(Film::new(&recording, Apng, 1.0).is_exact());
    let film = Film::new(&recording, Gif, 1.0);
    assert!(film.is_exact(), "there are always less than 255 colors: {:?}", film.difference());
    check_sizes(&recording, [36_000, 17_000, 35_000]);
}

#[test]
fn what_a_movie_adds_disappears_below_the_best_quality() {
    let [recording, ..] = recordings();
    let size = (recording.width, recording.height);
    for format in [Gif, Webp] {
        let file = |quality: f64| {
            let pictures = (0..PICTURES).map(|index| (from_movie(&recording, index), recording.milliseconds));
            encode(format, size, quality, pictures)
        };
        let (best, usual) = (file(1.0), file(0.8));
        println!("typing out of a movie: {} bytes as {format:?} with 1, {} with 0.8", best.len(), usual.len());
        assert!(usual.len() * 6 < best.len(), "{} instead of {} bytes as {format:?}", usual.len(), best.len());

        let shown = decode(format, &usual);
        let (screen, picture) = (&shown.last().unwrap().pixels, recording.picture(PICTURES - 1));
        assert!(compare(screen, pixels(&picture)).0 <= 14, "text stays as it is");
        // Below the text is nothing but paper.
        let paper = (130..156).flat_map(|y| &screen[y * size.0 + 190..][..46]).collect::<HashSet<_>>();
        assert_eq!(paper.len(), 1, "{format:?}");
    }
}

#[test]
fn slow_changes_arrive_even_when_small_differences_are_tolerated() {
    let size = (64, 48);
    let picture = |index: usize| {
        let level = 100 + index as u8;
        // The dot makes sure that there is always something to draw.
        draw(size, |x, y| if (x / 4, y / 4) == (index % 16, 3) { [0, 0, 255, 255] } else { [level, level, level, 255] })
    };
    for format in [Gif, Webp] {
        let file = encode(format, size, 0.5, (0..60).map(|index| (picture(index), 50)));
        let shown = decode(format, &file);
        let (most, _) = compare(&shown.last().unwrap().pixels, pixels(&picture(59)));
        assert!(most <= 6, "{format:?}: off by {most}");
    }
}

#[test]
fn every_picture_is_seen_at_its_time() {
    let size = (20, 10);
    let color = |index: usize| [index as u8 * 20, 200, 90, 255];
    let times = [33, 34, 33, 250, 17, 17, 100, 16, 700, 40];
    for format in FORMATS {
        let pictures = times.iter().enumerate().map(|(index, time)| (draw(size, |_, _| color(index)), *time));
        let shown = decode(format, &encode(format, size, 1.0, pictures));
        assert_eq!(total(&shown), 1240);
        let mut start = 0;
        for (index, time) in times.into_iter().map(u64::from).enumerate() {
            if time >= 33 {
                assert_eq!(at(&shown, start + time / 2)[0], color(index), "{format:?}: picture {index}");
            }
            start += time;
        }
    }
}

#[test]
fn pictures_that_are_the_same_are_one_frame() {
    let size = (90, 50);
    for format in FORMATS {
        let pictures = (0..12).map(|index| (draw(size, |x, _| [x as u8, index / 4 * 100, 50, 255]), 40));
        let shown = decode(format, &encode(format, size, 1.0, pictures));
        assert_eq!(shown.iter().map(|shown| shown.milliseconds).collect::<Vec<_>>(), [160; 3], "{format:?}");
    }
}

#[test]
fn a_picture_can_stay_for_a_long_time() {
    let size = (30, 20);
    for format in FORMATS {
        // Twenty minutes, and then something else.
        let pictures = [(draw(size, |_, _| [9, 9, 9, 255]), 1_200_000), (draw(size, |_, _| [250, 9, 9, 255]), 100)];
        let shown = decode(format, &encode(format, size, 0.8, pictures));
        assert_eq!(total(&shown), 1_200_100, "{format:?}");
        assert_eq!(at(&shown, 1_199_000)[599], [9, 9, 9, 255]);
        assert_eq!(at(&shown, 1_200_050)[599], [250, 9, 9, 255]);
    }
}

#[test]
fn changes_far_apart_are_frames_of_their_own_in_a_gif() {
    let size = (400, 300);
    let picture = |index: usize| {
        draw(size, |x, y| match (x, y) {
            (0..4, 0..4) | (396..400, 296..300) => [index as u8 * 50, 0, 0, 255],
            _ => [255; 4],
        })
    };
    let file = encode(Gif, size, 1.0, (0..5).map(|index| (picture(index), 100)));
    let shown = decode(Gif, &file);
    let times: Vec<u64> = shown.iter().map(|shown| shown.milliseconds).collect();
    assert_eq!(times, [100, 20, 80, 20, 80, 20, 80, 20, 80]);
    for index in 0..5 {
        assert!(at(&shown, index * 100 + 50) == pixels(&picture(index as usize)));
    }
    assert!(file.len() < 1500, "{} bytes", file.len());

    // Without time for two frames it is one.
    let file = encode(Gif, size, 1.0, (0..5).map(|index| (picture(index), 30)));
    assert_eq!(decode(Gif, &file).len(), 5);
}

#[test]
fn what_is_see_through_stays_see_through() {
    let size = (60, 40);
    for format in FORMATS {
        // A hole that moves, with an edge that a GIF does not know.
        let picture = |index: usize| {
            draw(size, |x, y| {
                let is_inside = |margin: usize| {
                    (10 + index * 6 - margin..30 + index * 6 + margin).contains(&x)
                        && (8 - margin..30 + margin).contains(&y)
                };
                match (is_inside(0), is_inside(2)) {
                    (true, _) => [0; 4],
                    (_, true) if format != Gif => [40, 20, 10, 100],
                    _ => [200, (x / 20) as u8 * 80, 30, 255],
                }
            })
        };
        let shown = decode(format, &encode(format, size, 1.0, (0..4).map(|index| (picture(index), 100))));
        for index in 0..4 {
            let picture = picture(index);
            let expected: Vec<Pixel> = pixels(&picture).iter().map(|pixel| straighten(*pixel)).collect();
            assert!(at(&shown, index as u64 * 100 + 75) == expected, "{format:?}: picture {index}");
        }
    }
}

#[test]
fn what_goes_away_leaves_nothing_behind() {
    let size = (50, 40);
    let box_at =
        |left: usize| {
            draw(size, |x, y| {
                if (left..left + 12).contains(&x) && (10..25).contains(&y) { [200, 90, 30, 255] } else { [0; 4] }
            })
        };
    let nothing = draw(size, |_, _| [0; 4]);
    for format in FORMATS {
        let pictures = [box_at(5), nothing.clone(), nothing.clone(), box_at(30)];
        let shown = decode(format, &encode(format, size, 0.8, pictures.iter().map(|picture| (picture.clone(), 100))));
        assert_eq!(total(&shown), 400, "{format:?}");
        for (index, picture) in (0..).zip(&pictures) {
            assert!(at(&shown, index * 100 + 60) == pixels(picture), "{format:?}: picture {index}");
        }

        // A GIF needs two frames for this, but there is only time for one.
        let quick = decode(format, &encode(format, size, 0.8, (0..10).map(|index| (box_at(index * 3), 20))));
        assert_eq!(total(&quick), 200, "{format:?}");
        assert!(quick.last().unwrap().pixels == pixels(&box_at(27)) || format == Gif);
    }
}

#[test]
fn the_smallest_pictures_work_as_well() {
    for size in [(1, 1), (1, 7), (9, 1), (2, 2), (3, 5)] {
        let picture = |index: usize| draw(size, |x, y| [(x * 25 + index * 40) as u8, y as u8 * 30, 90, 255]);
        for format in FORMATS {
            let shown = decode(format, &encode(format, size, 1.0, (0..4).map(|index| (picture(index), 50))));
            for index in 0..4 {
                assert_eq!(at(&shown, index as u64 * 50 + 25), pixels(&picture(index)), "{format:?} with {size:?}");
            }
        }
    }
}

#[test]
fn a_single_picture_is_an_animation_too() {
    for format in FORMATS {
        let picture = draw((40, 30), |x, y| [x as u8, y as u8, 0, 255]);
        let shown = decode(format, &encode(format, (40, 30), 1.0, [(picture.clone(), 0)]));
        assert_eq!(shown.len(), 1);
        assert!(compare(&shown[0].pixels, pixels(&picture)).0 < 16, "{format:?}");
    }
}

#[test]
fn the_same_pictures_give_the_same_file() {
    let [_, recording, ..] = Recording::all(240, 160, 3);
    for format in FORMATS {
        let once = encode(format, (240, 160), 0.7, (0..3).map(|index| (recording.picture(index), 40)));
        let mut again = Vec::new();
        let write = |bytes: &[u8]| {
            again.extend_from_slice(bytes);
            true
        };
        // Through a stride this time.
        let mut animation = Animation::new(format, 240, 160, 0.7, write).unwrap();
        for index in 0..3 {
            let padded: Vec<u8> =
                recording.picture(index).chunks_exact(960).flat_map(|row| [row, &[index as u8; 20]].concat()).collect();
            animation.add(&Image::new(&padded, 240, 160, 980).unwrap(), 40).unwrap();
        }
        animation.finish().unwrap();
        drop(animation);
        assert!(once == again, "{format:?}");
    }
}

#[test]
fn a_writer_that_fails_ends_the_animation() {
    let size = (50, 40);
    for format in FORMATS {
        for allowed in [0, 1] {
            let mut calls = 0;
            let write = |bytes: &[u8]| {
                assert!(!bytes.is_empty());
                calls += 1;
                calls <= allowed
            };
            let mut animation = Animation::new(format, size.0, size.1, 0.8, write).unwrap();
            let results: Vec<_> = (0..9)
                .map(|index| {
                    let picture = draw(size, |x, y| [(x * index) as u8, (y * index) as u8, 7, 255]);
                    animation.add(&Image::new(&picture, size.0, size.1, size.0 * 4).unwrap(), 50)
                })
                .collect();
            assert!(results.is_sorted_by_key(|result| result.is_err()), "it does not recover");
            assert_eq!(animation.finish(), Err(EncodeError::Failed));
            assert_eq!(animation.finish(), Err(EncodeError::Failed));
            drop(animation);
            assert_eq!(calls, allowed + 1, "{format:?}: nobody is asked again");
        }
    }
}

#[test]
fn nothing_follows_the_end() {
    let picture = draw((8, 8), |x, _| [x as u8, 0, 0, 255]);
    let picture = Image::new(&picture, 8, 8, 32).unwrap();
    for format in FORMATS {
        let mut animation = Animation::new(format, 8, 8, 1.0, |_: &[u8]| true).unwrap();
        animation.add(&picture, 20).unwrap();
        animation.finish().unwrap();
        assert_eq!(animation.add(&picture, 20), Err(EncodeError::InvalidArgument));
        assert_eq!(animation.finish(), Err(EncodeError::InvalidArgument));

        let mut empty = Animation::new(format, 8, 8, 1.0, |_: &[u8]| panic!("there is nothing to write")).unwrap();
        assert_eq!(empty.finish(), Err(EncodeError::InvalidArgument));
        assert_eq!(empty.add(&picture, 20), Err(EncodeError::Failed));
    }
}

#[test]
fn refuses_nonsense() {
    let create =
        |format, width, height, quality| Animation::new(format, width, height, quality, |_: &[u8]| true).map(|_| ());
    for format in FORMATS {
        let largest = format.longest_side();
        assert_eq!(create(format, largest, 1, 0.5), Ok(()));
        for (width, height) in [(0, 9), (9, 0), (largest + 1, 9), (9, largest + 1), (usize::MAX, usize::MAX)] {
            assert_eq!(create(format, width, height, 0.5), Err(EncodeError::InvalidArgument), "{width} × {height}");
        }
        for quality in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
            assert_eq!(create(format, 9, 9, quality), Err(EncodeError::InvalidArgument), "{quality}");
        }

        // A picture of another size does no harm.
        let mut animation = Animation::new(format, 9, 9, 0.5, |_: &[u8]| true).unwrap();
        let picture = [255; 9 * 9 * 4];
        assert_eq!(animation.add(&Image::new(&picture, 9, 8, 36).unwrap(), 50), Err(EncodeError::InvalidArgument));
        assert_eq!(animation.add(&Image::new(&picture, 9, 9, 36).unwrap(), 50), Ok(()));
        assert_eq!(animation.finish(), Ok(()));
    }
}
