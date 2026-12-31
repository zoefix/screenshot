//! The user's own pictures behind images, a file for each. This app has written all of them itself, so everybody may
//! read them.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use screenshot_settings::{ImageFormat, Settings, key};
use serde_json::Value;

use crate::encoder::{Answer, Encoder, Fit, Job, Problem, System};
use crate::{Failure, Surroundings, files};

/// What follows the identifier in the name of a file. All of them are opaque, so every Windows can write and read them.
pub const EXTENSION: &str = "jpg";
const FORMAT: ImageFormat = ImageFormat::Jpeg;
const QUALITY: f64 = 0.9;

/// Pixels. No image needs more to be covered, and what is behind something else need not be sharp.
const LONGEST_SIDE: u32 = 5120;

/// Younger files stay in any case: the settings may not know yet about one that has just arrived, and an image may
/// still be on its way with the one before.
const YOUNG: Duration = Duration::from_secs(60);

/// It becomes part of a path, so nothing but an identifier may pass.
fn name(id: &str) -> Option<String> {
    let is_right = |(index, byte): (usize, u8)| match index {
        8 | 13 | 18 | 23 => byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    };
    let is_identifier = id.len() == 36 && id.bytes().enumerate().all(is_right);
    is_identifier.then(|| format!("{}.{EXTENSION}", id.to_ascii_uppercase()))
}

/// Where the picture with this identifier is, if it is still there.
pub fn file(folder: &Path, id: &str) -> Option<PathBuf> {
    Some(folder.join(name(id)?))
}

/// A UUID of random numbers, like those that the app for macOS uses.
fn identifier() -> String {
    let bits = u128::from(files::random()) << 64 | u128::from(files::random());
    let bits = (bits & !(0xF000 << 64 | 0xC000 << 48)) | 0x4000 << 64 | 0x8000 << 48;
    let part = |shift: u32| (bits >> shift) as u16;
    let (first, last) = ((bits >> 96) as u32, bits as u64 & 0xFFFF_FFFF_FFFF);
    format!("{first:08X}-{:04X}-{:04X}-{:04X}-{last:012X}", part(80), part(64), part(48))
}

pub fn add(encoder: &dyn Encoder, file: &Path, surroundings: &Surroundings) -> Result<String, Failure> {
    let failed = |detail: String| Failure { text: "backdrop.failed", detail };
    let picture = files::read(file).map_err(|error| failed(error.to_string()))?;
    let job = Job::Backdrop { picture: picture.len() as u64 };
    let (answer, mut parts) = encoder.ask(&job, &[&picture]).map_err(|error| failed(error.to_string()))?;
    let written = match answer {
        Answer::Backdrop { .. } => parts.pop().filter(|written| !written.is_empty()),
        Answer::Failed { problem } => return Err(failed(problem.to_string())),
        _ => None,
    };
    let written = written.ok_or_else(|| failed("the encoder has answered another question".into()))?;
    let id = identifier();
    let path = self::file(&surroundings.backdrops, &id).ok_or_else(|| failed("no name".into()))?;
    fs::create_dir_all(&surroundings.backdrops)
        .and_then(|()| files::write(&path, &written))
        .map_err(|error| failed(error.to_string()))?;
    Ok(id)
}

/// What the encoder makes of a file from anywhere.
pub fn convert(file: &[u8], system: &dyn System) -> Result<Vec<u8>, Problem> {
    let picture = system.read(file, Fit::Within(LONGEST_SIDE))?;
    system.write(&picture, FORMAT, QUALITY, 1.0)
}

/// Deletes the backdrops that neither the settings nor a kept look use any more.
pub fn tidy(settings: &Settings, surroundings: &Surroundings) {
    // Nobody knows what is needed if the kept looks make no sense, and then nothing is deleted.
    if let Some(needed) = needed(settings) {
        clean(&surroundings.backdrops, &needed, YOUNG);
    }
}

/// The names of the files that somebody may still want to see.
fn needed(settings: &Settings) -> Option<HashSet<String>> {
    let kept: Vec<Value> = serde_json::from_str(&settings.get(&key::PRESETS)).ok()?;
    let own = settings.get(&key::BACKDROP_PICTURE);
    let of_kept = kept.iter().filter_map(|preset| preset["settings"]["picture"].as_str());
    Some(of_kept.chain([own.as_str()]).filter_map(name).collect())
}

/// Leaves everything alone that this app has not written.
fn clean(folder: &Path, needed: &HashSet<String>, age: Duration) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else { continue };
        let is_backdrop = Path::new(&name).file_stem().and_then(|stem| self::name(stem.to_str()?)).is_some_and(|own| {
            // Whatever the user has done to capital letters, it is the same file.
            own.eq_ignore_ascii_case(&name) && !needed.contains(&own)
        });
        let about = entry.metadata().ok().filter(|about| about.is_file());
        let time = about.and_then(|about| about.modified().ok()).and_then(|time| time.elapsed().ok());
        if (is_backdrop || files::is_leftover(&name)) && time.is_some_and(|time| time >= age) {
            // It is there again the next time if this does not work now.
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::picture::Picture;
    use crate::testing::{Folder, Here, Pretended};

    fn within(folder: &Folder) -> Surroundings {
        Surroundings { backdrops: folder.path.join("Backdrops"), ..Surroundings::default() }
    }

    #[test]
    fn nothing_but_an_identifier_leads_to_a_file() {
        let id = identifier();
        assert_eq!(file(Path::new("a"), &id), Some(Path::new("a").join(format!("{id}.jpg"))));
        assert_eq!(name(&id.to_lowercase()), name(&id));
        assert_ne!(identifier(), id);
        // The version and the variant.
        assert!(&id[14..15] == "4" && "89AB".contains(&id[19..20]), "{id}");
        for wrong in ["", "../secret", "picture", "/etc/hosts", &id[1..], &format!("{id}0"), &id.replace('-', "0")] {
            assert_eq!(name(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_picture_of_the_user_becomes_a_file_of_its_own() {
        let folder = Folder::new();
        let surroundings = within(&folder);
        let original = folder.path.join("Holiday.heic");
        fs::write(&original, b"a picture").unwrap();
        let picture = Picture::new(2, 1, vec![9; 8]).unwrap();
        let encoder = Here(Pretended { picture: Some(picture), ..Pretended::default() });
        let id = add(&encoder, &original, &surroundings).unwrap();
        assert_eq!(fs::read(file(&surroundings.backdrops, &id).unwrap()).unwrap(), Pretended::FILE);
        assert_eq!(fs::read_dir(&surroundings.backdrops).unwrap().count(), 1);
        assert_eq!(encoder.0.written.borrow()[0].0, FORMAT);

        // Not a picture, and no file at all.
        for (file, encoder) in [(&original, Here(Pretended::default())), (&folder.path.join("missing"), encoder)] {
            let failure = add(&encoder, file, &surroundings).unwrap_err();
            assert_eq!(failure.text, "backdrop.failed");
        }
        assert_eq!(fs::read_dir(&surroundings.backdrops).unwrap().count(), 1);
    }

    #[test]
    fn knows_which_pictures_are_needed() {
        let ids: Vec<String> = (0..3).map(|_| identifier()).collect();
        let mut settings = Settings::default();
        settings.set(&key::BACKDROP_PICTURE, ids[0].to_lowercase());
        let presets = json!([
            { "name": "Blog", "style": "backdrop", "settings": { "backdrop": "picture", "picture": ids[1] } },
            { "name": "Chat", "style": "backdrop", "settings": { "backdrop": "dawn" } },
            { "name": "Odd", "settings": { "picture": "../secret" } },
            5,
        ]);
        settings.set(&key::PRESETS, presets.to_string());
        let expected: HashSet<String> = ids[..2].iter().filter_map(|id| name(id)).collect();
        assert_eq!(needed(&settings), Some(expected));
        settings.set(&key::PRESETS, "[{".to_owned());
        assert_eq!(needed(&settings), None);
        assert_eq!(needed(&Settings::default()), Some(HashSet::new()));
    }

    #[test]
    fn forgets_those_that_nobody_needs() {
        let folder = Folder::new();
        let ids: Vec<String> = (0..3).map(|_| identifier()).collect();
        let others = ["Holiday.jpg".to_owned(), format!("{}.png", ids[0]), format!("{} 2.jpg", ids[0])];
        let ours = [name(&ids[0]).unwrap(), name(&ids[1]).unwrap(), name(&ids[2]).unwrap().to_lowercase()];
        let leftover = "Screenshot-0123456789abcdef.tmp".to_owned();
        for file in ours.iter().chain(&others).chain([&leftover]) {
            fs::write(folder.path.join(file), "").unwrap();
        }
        let is_there = |file: &String| folder.path.join(file).exists();
        let needed = HashSet::from([ours[1].clone()]);
        // They have only just arrived.
        clean(&folder.path, &needed, YOUNG);
        assert!(ours.iter().chain(&others).chain([&leftover]).all(is_there));
        clean(&folder.path, &needed, Duration::ZERO);
        assert_eq!(ours.each_ref().map(is_there), [false, true, false]);
        assert!(others.iter().all(is_there) && !is_there(&leftover));
        // There may be no folder yet.
        clean(&folder.path.join("missing"), &needed, Duration::ZERO);
    }
}
