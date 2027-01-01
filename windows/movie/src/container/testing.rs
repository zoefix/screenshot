//! Made-up tracks.

use super::track::{Edit, Sample};
use super::{Content, Track};

/// Upright, and 16 by 16 pixels.
fn shape() -> [u8; 44] {
    let numbers: [u32; 11] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000, 16 << 16, 16 << 16];
    numbers.map(u32::to_be_bytes).concat().try_into().unwrap()
}

fn description(kind: &[u8; 4], (width, height): (u16, u16)) -> Vec<u8> {
    let mut description = vec![0; 86];
    description[3] = 86;
    description[4..8].copy_from_slice(kind);
    description[32..34].copy_from_slice(&width.to_be_bytes());
    description[34..36].copy_from_slice(&height.to_be_bytes());
    description
}

/// Pictures with 100 bytes each, every 30th of which stands for itself. 90 000 units make a second.
pub fn movie(kind: &[u8; 4], size: (u16, u16), durations: &[u32]) -> Track {
    let sample = |(index, duration): (usize, &u32)| Sample {
        offset: index as u64 * 100,
        size: 100,
        duration: *duration,
        shift: 0,
        is_key: index % 30 == 0,
    };
    Track {
        content: Content::Pictures,
        scale: 90_000,
        language: 0x55C4,
        shape: shape(),
        description: description(kind, size),
        edit: Edit::default(),
        samples: durations.iter().enumerate().map(sample).collect(),
    }
}

/// So many pieces of a sound with 1024 moments and 10 bytes each.
pub fn sound(count: usize) -> Track {
    let sample = |index: usize| Sample { offset: index as u64 * 10, size: 10, duration: 1024, shift: 0, is_key: true };
    Track {
        content: Content::Sound,
        scale: 48_000,
        samples: (0..count).map(sample).collect(),
        ..movie(b"mp4a", (0, 0), &[])
    }
}
