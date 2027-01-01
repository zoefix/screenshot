//! Looks at what comes from another process before anything is done with it.

use screenshot_recording::{RecordJob, Source};

/// Whether an encoder could do what the job asks for.
pub fn is_sensible(job: &RecordJob) -> bool {
    let is_side = |side: u32| (2..=16_384).contains(&side) && side.is_multiple_of(2);
    let has_area = match &job.source {
        Source::Display { name, area } => {
            let is_part = |[left, top, width, height]: [u32; 4]| {
                let fits = |start: u32, length: u32| length > 0 && start.checked_add(length).is_some();
                fits(left, width) && fits(top, height)
            };
            !name.is_empty() && area.is_none_or(is_part)
        }
        Source::Window { handle } => *handle != 0,
    };
    has_area && is_side(job.width) && is_side(job.height) && (1..=240).contains(&job.rate)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use screenshot_recording::Codec;

    use super::*;

    fn job(source: Source) -> RecordJob {
        RecordJob {
            source,
            width: 640,
            height: 360,
            rate: 60,
            codec: Codec::H264,
            records_system_sound: false,
            microphone: None,
            shows_pointer: true,
            silent_process: 0,
            folder: PathBuf::new(),
        }
    }

    #[test]
    fn nonsense_is_not_recorded() {
        let display = |area| Source::Display { name: r"\\.\DISPLAY1".to_owned(), area };
        assert!(is_sensible(&job(display(None))));
        assert!(is_sensible(&job(display(Some([10, 20, 641, 361])))));
        assert!(!is_sensible(&job(display(Some([10, 20, 0, 361])))));
        assert!(!is_sensible(&job(display(Some([u32::MAX, 20, 1, 361])))));
        assert!(!is_sensible(&job(Source::Display { name: String::new(), area: None })));
        assert!(!is_sensible(&job(Source::Window { handle: 0 })));
        assert!(!is_sensible(&RecordJob { width: 641, ..job(display(None)) }));
        assert!(!is_sensible(&RecordJob { height: 20_000, ..job(display(None)) }));
        assert!(!is_sensible(&RecordJob { rate: 0, ..job(display(None)) }));
    }
}
