//! What `screenshot-encoder.exe` does with a job.

use std::io::{self, BufRead, ErrorKind, Write};
use std::path::Path;

use screenshot_settings::{ImageFormat, read_message};

use super::message::{Answer, Job, receive_file, receive_part, send};
use super::{Problem, System, long};
use crate::picture::Picture;
use crate::{Shot, backdrops, finishing, limits, opening};

/// Does the one job that comes in, and answers. There is no answer to something that is no job. The files of a long
/// image go into `folder`.
pub fn serve(input: &mut impl BufRead, output: &mut impl Write, system: &dyn System, folder: &Path) -> io::Result<()> {
    let failed = |problem: Problem| Answer::Failed { problem };
    let job: Job = read_message(input)?.ok_or(ErrorKind::UnexpectedEof)?;
    // A long image has files to write. Everything else only goes out the way that the job has come in.
    if !matches!(job, Job::Long { .. })
        && let Err(problem) = system.confine()
        && matches!(job, Job::Open { .. } | Job::Backdrop { .. })
    {
        return send(output, &failed(problem), &[]);
    }
    match job {
        Job::Finish { width, height, scale, is_shaped, look, wants, picture } => {
            let length = limits::length(width, height).ok_or(ErrorKind::InvalidData)?;
            let shot = Shot { pixels: receive_part(input, length as u64)?, width, height, scale, is_shaped };
            let picture = receive_file(input, picture)?;
            let picture = Some(picture.as_slice()).filter(|picture| !picture.is_empty());
            let made = match finishing::make(&shot, &look, &wants, picture, system) {
                Ok(made) => made,
                Err(problem) => return send(output, &failed(problem), &[]),
            };
            let small = made.thumbnail.unwrap_or_default();
            let answer = Answer::Finished {
                width: made.size.0,
                height: made.size.1,
                png: made.png.len() as u64,
                bitmap: made.bitmap.len() as u64,
                thumbnail: wants.thumbnail.map(|_| (small.width, small.height)),
                file: made.file.len() as u64,
            };
            send(output, &answer, &[&made.png, &made.bitmap, &small.pixels, &made.file])
        }
        Job::Backdrop { picture } => match backdrops::convert(&receive_file(input, picture)?, system) {
            Ok(file) => send(output, &Answer::Backdrop { file: file.len() as u64 }, &[&file]),
            Err(problem) => send(output, &failed(problem), &[]),
        },
        Job::Open { picture } => match system.open(&receive_file(input, picture)?) {
            Ok((picture, resolution)) => {
                let (width, height, scale) = (picture.width(), picture.height(), opening::scale(resolution));
                send(output, &Answer::Opened { width, height, scale }, &[picture.pixels()])
            }
            Err(problem) => send(output, &failed(problem), &[]),
        },
        Job::Convert { image, format, quality } => {
            match finishing::rewritten(&receive_file(input, image)?, format, quality, system) {
                Ok(file) => send(output, &Answer::Converted { file: file.len() as u64 }, &[&file]),
                Err(problem) => send(output, &failed(problem), &[]),
            }
        }
        Job::Long { frames } => long::serve(frames, folder, input, output, system),
        Job::Formats => send(output, &Answer::Formats { formats: formats(system) }, &[]),
    }
}

/// Encoders say that they can do something and then do not, so each has to show it.
fn formats(system: &dyn System) -> Vec<ImageFormat> {
    // Some of those for video refuse anything smaller. Half of this lets something shine through.
    const SIDE: u32 = 256;
    let pixels = (0..SIDE * SIDE).flat_map(|index| if index % SIDE < SIDE / 2 { [40, 90, 200, 255] } else { [0; 4] });
    let Some(sample) = Picture::new(SIDE, SIDE, pixels.collect()) else { return Vec::new() };
    let works = |format: &ImageFormat| match format {
        ImageFormat::Png | ImageFormat::Webp | ImageFormat::Pdf => true,
        _ => system.write(&sample, *format, 0.9, 1.0).is_ok(),
    };
    ImageFormat::ALL.iter().copied().filter(works).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::encoder::{NoSystem, Wants};
    use crate::look::OutputLook;

    fn job(width: u32, picture: u64) -> String {
        let (look, wants) = (OutputLook::default(), Wants::default());
        let job = json!({
            "type": "finish", "width": width, "height": 1, "scale": 1.0, "isShaped": false,
            "look": look, "wants": wants, "picture": picture,
        });
        job.to_string() + "\n"
    }

    #[test]
    fn there_is_no_answer_to_something_that_is_no_job() {
        let strange = [
            String::new(),
            "hello\n".to_owned(),
            job(200_000, 0),
            // Too few pixels, and a file that is larger than any.
            job(2, 0) + "1234567",
            job(1, u64::MAX) + "1234",
        ];
        for strange in strange {
            let mut output = Vec::new();
            assert!(serve(&mut strange.as_bytes(), &mut output, &NoSystem, Path::new("")).is_err(), "{strange}");
            assert!(output.is_empty());
        }
    }

    #[test]
    fn whoever_wants_nothing_learns_the_size() {
        let mut output = Vec::new();
        serve(&mut (job(1, 0) + "1234").as_bytes(), &mut output, &NoSystem, Path::new("")).unwrap();
        let answer: Answer = read_message(&mut output.as_slice()).unwrap().unwrap();
        let expected = Answer::Finished { width: 1, height: 1, png: 0, bitmap: 0, thumbnail: None, file: 0 };
        assert_eq!(answer, expected);
        assert_eq!(output.iter().filter(|&&byte| byte == b'\n').count(), 1, "and nothing is behind it");
    }
}
