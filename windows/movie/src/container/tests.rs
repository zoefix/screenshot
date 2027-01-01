use std::io::Cursor;

use super::testing::{movie, sound};
use super::track::Edit;
use super::*;
use crate::span::SECOND;
use crate::trouble::Trouble;

/// The bytes of a file in which each sample has a level of its own, and begins where the track says.
fn source(track: &Track) -> Cursor<Vec<u8>> {
    let length = track.samples.iter().map(|sample| sample.offset + u64::from(sample.size)).max().unwrap_or(0);
    let mut bytes = vec![0; length as usize];
    for (index, sample) in track.samples.iter().enumerate() {
        bytes[sample.offset as usize..][..sample.size as usize].fill(index as u8);
    }
    Cursor::new(bytes)
}

fn written(tracks: &[Track]) -> Vec<u8> {
    let mut sources: Vec<_> = tracks.iter().map(source).collect();
    let mut strands: Vec<Strand<'_>> =
        tracks.iter().zip(&mut sources).map(|(track, source)| Strand { track, source }).collect();
    let mut file = Vec::new();
    let length = write(&mut file, &mut strands, &mut |_| Ok(())).unwrap();
    assert_eq!(length, file.len() as u64);
    file
}

fn found(file: &[u8]) -> Option<Vec<Track>> {
    read(&mut Cursor::new(file)).unwrap()
}

/// The same track, wherever its samples are.
fn without_places(mut track: Track) -> Track {
    track.samples.iter_mut().for_each(|sample| sample.offset = 0);
    track
}

#[test]
fn what_was_written_can_be_read_again() {
    let mut pictures = movie(b"avc1", (640, 480), &[1_500; 250]);
    pictures.samples[40].duration = 90_000;
    let mut voice = sound(300);
    voice.edit = Edit { delay: SECOND / 10, start: 1024, length: Some(5 * SECOND) };
    let tracks = [pictures, voice];
    let file = written(&tracks);
    let again = found(&file).unwrap();
    assert_eq!(again.len(), 2);
    for (again, track) in again.iter().zip(&tracks) {
        for (index, sample) in again.samples.iter().enumerate() {
            let bytes = &file[sample.offset as usize..][..sample.size as usize];
            assert!(bytes.iter().all(|byte| *byte == index as u8), "sample {index} has other bytes");
        }
        assert_eq!(without_places(again.clone()), without_places(track.clone()));
    }
    assert_eq!(again[0].picture_size(), Some((640, 480)));
    assert_eq!((&again[0].kind(), &again[1].kind()), (b"avc1", b"mp4a"));
}

#[test]
fn pictures_and_sounds_of_the_same_time_are_close_to_each_other() {
    let file = written(&[movie(b"avc1", (64, 64), &[3_000; 90]), sound(140)]);
    let tracks = found(&file).unwrap();
    let place = |track: usize, sample: usize| tracks[track].samples[sample].offset;
    // The first second of both comes before the next one of any.
    assert!(place(0, 29) < place(1, 0) && place(1, 46) < place(0, 30) && place(0, 59) < place(1, 47));
    // And everything comes behind the index.
    let index = file.windows(4).position(|kind| kind == b"moov").unwrap();
    assert!(index < 64 && (index as u64) < place(0, 0));
}

#[test]
fn pictures_that_are_not_in_their_order_stay_that_way() {
    let mut pictures = movie(b"hvc1", (64, 64), &[3_000; 4]);
    for (sample, shift) in pictures.samples.iter_mut().zip([0, 3_000, -3_000, 0]) {
        sample.shift = shift;
    }
    assert!(!pictures.is_in_order());
    let again = found(&written(std::slice::from_ref(&pictures))).unwrap();
    assert_eq!(without_places(again[0].clone()), without_places(pictures));
}

#[test]
fn nobody_is_forced_to_wait() {
    let track = movie(b"avc1", (64, 64), &[90_000; 9]);
    let mut source = source(&track);
    let mut strands = [Strand { track: &track, source: &mut source }];
    let mut count = 0;
    let stopped = write(&mut Vec::<u8>::new(), &mut strands, &mut |share| {
        count += 1;
        assert!((0.0..1.0).contains(&share));
        if count == 4 { Err(Trouble::Unwanted) } else { Ok(()) }
    });
    assert_eq!((stopped, count), (Err(Trouble::Unwanted), 4));
}

#[test]
fn a_cut_leaves_nothing_behind() {
    let mut pictures = movie(b"avc1", (64, 64), &[3_000; 90]);
    assert!(pictures.is_in_order());
    pictures.cut(SECOND + SECOND / 60);
    // Half of the last picture is left.
    assert_eq!((pictures.samples.len(), pictures.samples[30].duration), (31, 1_500));
    assert_eq!((pictures.length(), pictures.edit.length), (SECOND + 166_667, None));
    let mut voice = sound(140);
    voice.edit.start = 1024;
    voice.cut(SECOND);
    assert_eq!((voice.length(), voice.samples.len()), (SECOND, 48));
    voice.cut(0);
    assert_eq!(voice.length(), 0);
}

// A file that was not made by this code

fn boxed(kind: &[u8; 4], contents: &[&[u8]]) -> Vec<u8> {
    let contents = contents.concat();
    [&(contents.len() as u32 + 8).to_be_bytes(), &kind[..], &contents].concat()
}

fn numbers(numbers: &[u32]) -> Vec<u8> {
    numbers.iter().flat_map(|number| number.to_be_bytes()).collect()
}

/// Five pieces of a sound at two places, the way the recorder leaves its files: the index is at the end, and before it
/// is a box with a long length and with everything in it that was needed while the file was written.
fn foreign(first: u32, run: &[u32], extra: &[u8]) -> Vec<u8> {
    let start = boxed(b"ftyp", &[b"isom\0\0\x02\0isom"]);
    let inner = [&boxed(b"moov", &[&boxed(b"mvex", &[])])[..], &boxed(b"moof", &[]), &[7; 50]].concat();
    let media = [&numbers(&[1])[..], b"mdat", &(inner.len() as u64 + 16).to_be_bytes(), &inner].concat();
    let place = (start.len() + media.len() - 50) as u32;
    let tables = [
        boxed(b"stsd", &[&numbers(&[0, 1]), &boxed(b"mp4a", &[&[0; 28]])]),
        boxed(b"stts", &[&numbers(&[0, 2, 4, 1024, 1, 100])]),
        boxed(b"stsc", &[&numbers(&[0, run.len() as u32 / 3]), &numbers(run)]),
        boxed(b"stsz", &[&numbers(&[0, 10, 5])]),
        boxed(b"stco", &[&numbers(&[0, 2, place, place + 30])]),
    ];
    let about = [
        boxed(b"dinf", &[&boxed(b"dref", &[&numbers(&[0, 1]), &boxed(b"url ", &[&numbers(&[1])])])]),
        boxed(b"stbl", &[&tables.concat()]),
    ];
    let media_track = [
        boxed(b"mdhd", &[&numbers(&[0, 0, 0, 48_000, 4_196]), &[0x55, 0xC4, 0, 0]]),
        boxed(b"hdlr", &[&numbers(&[0, 0]), b"soun", &[0; 13]]),
        boxed(b"minf", &[&about.concat()]),
    ];
    let track = [
        boxed(b"tkhd", &[&numbers(&[7, 0, 0, 1, 0, 87]), &[0; 16], &[3; 44]]),
        boxed(b"edts", &[&boxed(b"elst", &[&numbers(&[0, first, 87, 100, 0x1_0000])])]),
        boxed(b"mdia", &[&media_track.concat()]),
    ];
    let index = [
        boxed(b"mvhd", &[&numbers(&[0, 0, 0, 1_000, 87]), &[0; 80]]),
        boxed(b"trak", &[&track.concat()]),
        extra.to_vec(),
    ];
    [start, media, boxed(b"moov", &[&index.concat()])].concat()
}

/// Three pieces at the first place, and two at the second one.
const RUNS: [u32; 6] = [1, 3, 1, 2, 2, 1];

#[test]
fn files_of_others_are_understood() {
    let file = foreign(1, &RUNS, &[]);
    let tracks = found(&file).unwrap();
    let [track] = &tracks[..] else { panic!("{} tracks", tracks.len()) };
    assert_eq!((track.content, track.scale, track.language, track.shape), (Content::Sound, 48_000, 0x55C4, [3; 44]));
    assert_eq!(track.edit, Edit { delay: 0, start: 100, length: Some(870_000) });
    let durations: Vec<u32> = track.samples.iter().map(|sample| sample.duration).collect();
    assert_eq!(durations, [1024, 1024, 1024, 1024, 100]);
    let first = track.samples[0].offset;
    let places: Vec<u64> = track.samples.iter().map(|sample| sample.offset - first).collect();
    assert_eq!(places, [0, 10, 20, 30, 40]);
    assert!(track.samples.iter().all(|sample| sample.is_key && sample.size == 10));
    assert_eq!(file[first as usize..][..50], [7; 50]);
    // A few zeros behind the last box do no harm.
    assert!(found(&foreign(1, &RUNS, &[0; 4])).is_some());
}

#[test]
fn whatever_does_not_fit_together_is_left_to_others() {
    let pieces = boxed(b"mvex", &[]);
    let strange: [(u32, &[u32], &[u8]); 7] = [
        // Two parts of the track after each other, but only one of them is there.
        (2, &RUNS, &[]),
        // Too few pieces, too many, some with another description, and some that nobody knows the place of.
        (1, &[1, 2, 1], &[]),
        (1, &[1, 9, 1], &[]),
        (1, &[1, 3, 1, 2, 2, 2], &[]),
        (1, &[2, 5, 1], &[]),
        (1, &RUNS, &pieces),
        (1, &RUNS, &[0, 0, 0, 99, 1, 2, 3, 4, 5]),
    ];
    for (edits, runs, extra) in strange {
        assert_eq!(found(&foreign(edits, runs, extra)), None, "{edits} {runs:?} {extra:?}");
    }
    let file = foreign(1, &RUNS, &[]);
    // Cut off anywhere.
    for length in [0, 7, 20, 60, file.len() - 200, file.len() - 1] {
        assert_eq!(found(&file[..length]), None, "{length}");
    }
    assert_eq!(found(b"this is no movie at all, only a text"), None);
}

/// Somebody may have changed any byte of it. That must not do more than fail.
#[test]
fn no_file_does_any_harm() {
    let file = foreign(1, &RUNS, &[]);
    for index in 0..file.len() {
        for change in [0x01, 0x80, 0xFF] {
            let mut strange = file.clone();
            strange[index] ^= change;
            for track in found(&strange).into_iter().flatten() {
                let end = track.samples.iter().map(|sample| sample.offset + u64::from(sample.size)).max();
                assert!(end.is_none_or(|end| end <= file.len() as u64));
                let _ = (track.length(), track.picture_size(), track.kind());
            }
        }
    }
}
