//! Which captures go by themselves, and when.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use super::{ENTRY, History, files, name, parsed, time};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const GIGABYTE: u64 = 1_000_000_000;

/// How long captures stay, and how many bytes they may take up together.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Limits {
    pub age: Option<Duration>,
    pub size: Option<u64>,
}

impl Limits {
    /// 0 stands for no limit.
    fn new(days: u32, gigabytes: u32) -> Self {
        Self { age: (days > 0).then(|| DAY * days), size: (gigabytes > 0).then(|| GIGABYTE * u64::from(gigabytes)) }
    }
}

/// What counts when cleaning. An app that is always there does this, so nothing else gets into its memory.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Outline {
    #[serde(with = "time")]
    date: SystemTime,
    #[serde(default)]
    is_temporary: bool,
}

pub(super) struct Outdated {
    pub folder: PathBuf,
    pub is_temporary: bool,
}

impl History {
    /// The captures that `clean` would delete now, except for temporary ones, which nobody gets to see.
    pub fn outdated(&self, days: u32, gigabytes: u32) -> Vec<String> {
        let outdated = self.outdated_at(Limits::new(days, gigabytes), SystemTime::now());
        let lasting = outdated.iter().filter(|capture| !capture.is_temporary);
        lasting.filter_map(|capture| name(&capture.folder).map(str::to_owned)).collect()
    }

    /// Deletes captures that are older than so many days, and then the oldest ones for as long as all of them together
    /// take up more than so many gigabytes. 0 means that there is no limit. The newest one never goes for its size.
    /// Temporary ones go after a day, like everything that was never finished. Returns how many captures went.
    pub fn clean(&self, days: u32, gigabytes: u32) -> usize {
        self.clean_at(Limits::new(days, gigabytes), SystemTime::now())
    }

    pub(super) fn clean_at(&self, limits: Limits, now: SystemTime) -> usize {
        if let Some(since) = now.checked_sub(DAY) {
            files::remove_leftovers(&self.root, since);
        }
        let outdated = self.outdated_at(limits, now);
        outdated.iter().filter(|capture| files::remove_folder(&capture.folder).is_ok()).count()
    }

    pub(super) fn outdated_at(&self, limits: Limits, now: SystemTime) -> Vec<Outdated> {
        let is_past = |date: SystemTime, age| now.duration_since(date).is_ok_and(|passed| passed > age);
        let folders = self.folders();
        let outlines = files::each(&folders, parsed::<Outline>);
        let (mut outdated, mut kept) = (Vec::new(), Vec::new());
        for (folder, outline) in folders.into_iter().zip(outlines) {
            let Some(Outline { date, is_temporary }) = outline else { continue };
            let is_old = if is_temporary {
                // While somebody works with it, its files change.
                let changed = files::modified(&folder.join(ENTRY)).map_or(date, |changed| changed.max(date));
                is_past(changed, DAY)
            } else {
                limits.age.is_some_and(|age| is_past(date, age))
            };
            if is_old {
                outdated.push(Outdated { folder, is_temporary });
            } else if !is_temporary {
                kept.push((date, folder));
            }
        }
        if let Some(room) = limits.size {
            kept.sort_unstable();
            kept.reverse();
            let kept: Vec<_> = kept.into_iter().map(|(_, folder)| folder).collect();
            let sums = files::each(&kept, files::size).into_iter().scan(0, |sum, size| {
                *sum += size;
                Some(*sum)
            });
            // The newest one stays, whatever its size.
            let excess = kept.iter().zip(sums).skip(1).filter(|(_, sum)| *sum > room);
            outdated.extend(excess.map(|(folder, _)| Outdated { folder: folder.clone(), is_temporary: false }));
        }
        outdated
    }
}
