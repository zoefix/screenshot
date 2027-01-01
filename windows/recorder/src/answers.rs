//! What can be answered without any recording or replay.

use std::io::{self, BufReader};
use std::path::Path;

use screenshot_media::{At, Outcome, Rescued, rescue};
use screenshot_recording::Recorded;
use screenshot_settings::write_message;

use crate::names::sound;

/// Prints the microphones and cameras of this computer.
#[cfg(windows)]
pub fn devices() -> Outcome<()> {
    use screenshot_media::System;
    use screenshot_recording::Devices;
    use windows::core::init_mta;

    init_mta().at("start COM")?;
    let microphones = crate::hearing::microphones().unwrap_or_default();
    let cameras = match System::start() {
        Ok(_system) => crate::camera::cameras(),
        // Without Media Foundation there is nothing that could show what they see.
        Err(_) => Vec::new(),
    };
    write_message(&mut io::stdout(), &Devices { microphones, cameras }).at("answer")
}

/// Makes a movie whole that was left behind, and prints it.
pub fn repair(file: &Path) -> Outcome<()> {
    write_message(&mut io::stdout(), &about(file, rescue(file)?)).at("answer")
}

/// Makes other files of movies for as long as somebody asks for them.
pub fn export() -> Outcome<()> {
    screenshot_movie::serve(&mut BufReader::new(io::stdin()), &mut io::stdout()).at("answer")
}

fn about(file: &Path, Rescued { written, size: (width, height), sounds }: Rescued) -> Recorded {
    Recorded {
        file: file.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        seconds: written.seconds,
        bytes: written.bytes,
        width,
        height,
        sounds: sounds.iter().map(|name| sound(name)).collect(),
        // Nobody has written down how many there were.
        lost: 0,
    }
}

#[cfg(test)]
mod tests {
    use screenshot_media::Written;
    use screenshot_recording::Sound;

    use super::*;

    #[test]
    fn a_rescued_movie_is_told_like_a_finished_one() {
        let written = Written { bytes: 5000, pictures: 60, seconds: 2.0 };
        let sounds = vec!["System".to_owned(), "Microphone".to_owned()];
        let movie = about(Path::new("somewhere/recording.mp4"), Rescued { written, size: (640, 360), sounds });
        assert_eq!((movie.file.as_str(), movie.seconds, movie.bytes), ("recording.mp4", 2.0, 5000));
        assert_eq!((movie.width, movie.height, movie.sounds), (640, 360, vec![Sound::System, Sound::Microphone]));
    }
}
