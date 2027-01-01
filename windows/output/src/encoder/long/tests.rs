//! What the encoder does with the pictures. How the app talks to the program is tested where that is made.

use std::fs;

use screenshot_settings::read_message;

use super::*;
use crate::encoder::NoSystem;
use crate::encoder::message::{receive_part, send};
use crate::finishing::long::{IMAGE, ORIGINAL};
use crate::testing::{Folder, decoded};

const FRAMES: Frames = Frames { width: 90, height: 160, is_sideways: false, scale: 1.0 };
const ROW: usize = 90 * 4;

/// Lines of two pixels in colors that never come twice.
fn page(rows: u32) -> Vec<u8> {
    let color = |y: u32| (y / 2).wrapping_mul(0x9E37_79B1).to_be_bytes();
    (0..rows).map(color).flat_map(|[red, green, blue, _]| [blue, green, red, 255].repeat(90)).collect()
}

/// What can be seen of it.
fn view(page: &[u8], position: usize) -> &[u8] {
    &page[position * ROW..][..160 * ROW]
}

fn add() -> Turn {
    Turn::Add { preview: (60, 70) }
}

fn finish() -> Turn {
    Turn::Finish { look: Box::default(), is_reduced: false, picture: 0, card: (260, 180), preview: (60, 70) }
}

/// Says all of this, each with the bytes behind it. Returns the answers in the same way.
fn tell(folder: &Folder, turns: &[(Turn, &[u8])]) -> Vec<(Reply, Vec<u8>)> {
    let (mut input, mut output) = (Vec::new(), Vec::new());
    for (turn, part) in turns {
        send(&mut input, turn, &[part]).unwrap();
    }
    serve(FRAMES, &folder.path, &mut input.as_slice(), &mut output, &NoSystem).unwrap();
    let mut output = output.as_slice();
    let mut replies = Vec::new();
    while let Some(reply) = read_message::<Reply>(&mut output).unwrap() {
        let length = match reply {
            Reply::Added { preview: Some((width, height)), .. }
            | Reply::Settled { preview: Some((width, height)), .. } => u64::from(width * height * 4),
            Reply::Finished { card: (width, height), preview, .. } => u64::from(width * height * 4) + preview,
            _ => 0,
        };
        let part = receive_part(&mut output, length).unwrap();
        replies.push((reply, part));
    }
    replies
}

#[test]
fn pictures_become_one_image() {
    let (folder, page) = (Folder::new(), page(400));
    let at = |position| (add(), view(&page, position));
    let replies = tell(&folder, &[at(0), at(50), at(120), at(50), (finish(), &[])]);

    let added = |growth, length, position, preview| {
        let progress = Progress { growth, length, position };
        Reply::Added { progress, preview }
    };
    let expected = [
        Reply::Ready,
        added(Growth::Appended, 160, 0, Some((39, 70))),
        added(Growth::Appended, 210, 50, Some((30, 70))),
        added(Growth::Appended, 280, 120, Some((23, 70))),
        added(Growth::Unchanged, 280, 50, None),
    ];
    assert_eq!(replies.len(), 6);
    assert!(replies.iter().zip(&expected).all(|((reply, _), expected)| reply == expected), "{replies:?}");
    let Reply::Finished { size, original, has_bitmap, card, .. } = replies[5].0 else { panic!("{:?}", replies[5].0) };
    assert_eq!((size, original, has_bitmap, card), ((90, 280), (90, 280), true, (90, 180)));
    assert_eq!(replies[5].1[..ROW], page[..ROW], "the card shows the beginning");

    let (size, pixels) = decoded(&fs::read(folder.path.join(ORIGINAL)).unwrap());
    let expected = page[..280 * ROW].as_chunks::<4>().0.iter().map(|&[blue, green, red, _]| [red, green, blue, 255]);
    assert!(size == (90, 280) && pixels.into_iter().eq(expected));
    assert!(folder.path.join(IMAGE).is_file() && !folder.path.join(ROLL).exists());
}

/// What the system shows of a page that has moved on may still be the old one further down.
#[test]
fn a_page_that_comes_to_rest_is_right_to_its_end() {
    let (folder, page) = (Folder::new(), page(400));
    let settle = || (Turn::Settle { preview: (60, 70) }, &[][..]);
    let half = [&view(&page, 50)[..100 * ROW], &view(&page, 0)[100 * ROW..]].concat();
    let (at, half) = (|position| (add(), view(&page, position)), (add(), half.as_slice()));
    let replies = tell(&folder, &[settle(), at(0), settle(), half, settle(), at(50), settle(), (finish(), &[])]);

    let progress = |growth, length, position| Progress { growth, length, position };
    let nothing = Reply::Settled { progress: None, preview: None };
    let settled = |growth| Reply::Settled { progress: Some(progress(growth, 210, 50)), preview: Some((30, 70)) };
    let expected = [
        nothing.clone(),
        Reply::Added { progress: progress(Growth::Appended, 160, 0), preview: Some((39, 70)) },
        nothing,
        // It does not count before the page has come to rest like that.
        Reply::Added { progress: progress(Growth::Unchanged, 160, 0), preview: None },
        settled(Growth::Appended),
        Reply::Added { progress: progress(Growth::Unchanged, 210, 50), preview: None },
        settled(Growth::Unchanged),
    ];
    let replies: Vec<Reply> = replies.into_iter().map(|(reply, _)| reply).collect();
    assert_eq!(replies[1..8], expected);
    let (size, pixels) = decoded(&fs::read(folder.path.join(ORIGINAL)).unwrap());
    let expected = page[..210 * ROW].as_chunks::<4>().0.iter().map(|&[blue, green, red, _]| [red, green, blue, 255]);
    assert!(size == (90, 210) && pixels.into_iter().eq(expected));
}

#[test]
fn nothing_is_left_when_nobody_wants_it() {
    let (folder, page) = (Folder::new(), page(200));
    let replies = tell(&folder, &[(add(), view(&page, 0)), (add(), view(&page, 30))]);
    assert_eq!(replies.len(), 3);
    assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 0);
}

#[test]
fn there_is_no_image_without_a_picture() {
    let replies = tell(&Folder::new(), &[(finish(), &[])]);
    assert!(matches!(replies[1].0, Reply::Failed { .. }), "{:?}", replies[1].0);
    let (flat, endless) = (Frames { width: 0, ..FRAMES }, Frames { height: 40_000, ..FRAMES });
    for frames in [flat, endless, Frames { scale: 0.0, ..FRAMES }] {
        let (folder, mut output) = (Folder::new(), Vec::new());
        serve(frames, &folder.path, &mut b"".as_slice(), &mut output, &NoSystem).unwrap();
        let reply: Option<Reply> = read_message(&mut output.as_slice()).unwrap();
        assert!(matches!(reply, Some(Reply::Failed { .. })), "{frames:?}");
        assert_eq!(fs::read_dir(&folder.path).unwrap().count(), 0);
    }
}
