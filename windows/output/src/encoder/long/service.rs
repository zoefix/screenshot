//! What the encoder does with the pictures.

use std::fs::{self, File};
use std::io::{self, BufRead, ErrorKind, Write};
use std::path::Path;

use screenshot_image::{Image, StitchResult, StitchStep, Stitcher};
use screenshot_settings::read_message;

use super::{Frames, Growth, Progress, ROLL, Reply, Turn};
use crate::encoder::message::{receive_file, send};
use crate::encoder::{Problem, System};
use crate::finishing::Subject;
use crate::finishing::long::{self, Files, Rooms};
use crate::shrink::glimpse;
use crate::{limits, picture};

/// All files go into `folder`, which belongs to this image alone.
pub fn serve(
    frames: Frames,
    folder: &Path,
    input: &mut impl BufRead,
    output: &mut impl Write,
    system: &dyn System,
) -> io::Result<()> {
    let begun = begin(frames, folder).and_then(|stitcher| {
        let pixels = limits::length(frames.width, frames.height).and_then(picture::zeros);
        Ok((stitcher, pixels.ok_or(ErrorKind::OutOfMemory)?))
    });
    let (mut stitcher, mut pixels) = match begun {
        Ok(begun) => begun,
        Err(error) => return send(output, &failed(Problem::Image(error.to_string())), &[]),
    };
    send(output, &Reply::Ready, &[])?;
    while let Some(turn) = read_message::<Turn>(input)? {
        match turn {
            Turn::Add { preview } => {
                input.read_exact(&mut pixels)?;
                match add(&mut stitcher, frames, &pixels) {
                    Ok(progress) => answer(output, &stitcher, progress, preview)?,
                    Err(problem) => send(output, &failed(problem), &[])?,
                }
            }
            Turn::Settle { preview } => {
                let (width, height) = (frames.width as usize, frames.height as usize);
                let settled = Image::new(&pixels, width, height, width * 4).and_then(|last| stitcher.settle(&last));
                let image = settled.ok().filter(|is_new| *is_new).and_then(|_| stitcher.image().ok());
                let small = image.and_then(|image| glimpse(&image, preview));
                let size = small.as_ref().map(|small| (small.width, small.height));
                let pixels = small.as_ref().map_or(&[][..], |small| small.pixels.as_slice());
                send(output, &Reply::Settled { preview: size }, &[pixels])?;
            }
            Turn::Finish { look, is_reduced, picture, card, preview } => {
                let picture = receive_file(input, picture)?;
                let picture = Some(picture.as_slice()).filter(|picture| !picture.is_empty());
                let finished = stitcher.image().map_err(Problem::from).and_then(|content| {
                    let size = (content.width() as u32, content.height() as u32);
                    let scale = frames.scale;
                    let subject = Subject { content, scale, is_shaped: false, look: &look, picture, system };
                    Ok((size, long::finish(&subject, is_reduced, Rooms { card, preview }, folder)?))
                });
                return match finished {
                    Ok((original, Files { size, has_bitmap, card, preview })) => {
                        let (pixels, card) = (card.pixels, (card.width, card.height));
                        let length = preview.len() as u64;
                        let reply = Reply::Finished { size, original, has_bitmap, card, preview: length };
                        send(output, &reply, &[&pixels, &preview])
                    }
                    Err(problem) => send(output, &failed(problem), &[]),
                };
            }
        }
    }
    // Nobody wants it any more.
    Ok(())
}

fn failed(problem: Problem) -> Reply {
    Reply::Failed { problem }
}

/// The stitcher wants an empty file, and makes it as large as the longest image right away.
fn begin(frames: Frames, folder: &Path) -> io::Result<Stitcher> {
    let Frames { width, height, is_sideways, scale } = frames;
    let roll = folder.join(ROLL);
    drop(File::create_new(&roll)?);
    let stitcher = Stitcher::new(&roll, width as usize, height as usize, is_sideways, scale);
    let Ok(mut stitcher) = stitcher else {
        let _ = fs::remove_file(&roll);
        return stitcher;
    };
    // Windows puts the screen together whenever it is time for that, also while a program is still painting.
    stitcher.expect_halves();
    Ok(stitcher)
}

fn add(stitcher: &mut Stitcher, frames: Frames, pixels: &[u8]) -> Result<Progress, Problem> {
    let (width, height) = (frames.width as usize, frames.height as usize);
    let StitchStep { result, length, position } = stitcher.add(&Image::new(pixels, width, height, width * 4)?)?;
    let growth = match result {
        StitchResult::Appended => Growth::Appended,
        StitchResult::Unchanged => Growth::Unchanged,
        StitchResult::Lost => Growth::Lost,
        StitchResult::Full => Growth::Full,
    };
    Ok(Progress { growth, length: length as u32, position: position as u32 })
}

fn answer(output: &mut impl Write, stitcher: &Stitcher, progress: Progress, room: (u32, u32)) -> io::Result<()> {
    let image = stitcher.image().ok().filter(|_| progress.growth == Growth::Appended);
    let small = image.and_then(|image| glimpse(&image, room));
    let reply = Reply::Added { progress, preview: small.as_ref().map(|small| (small.width, small.height)) };
    let pixels = small.as_ref().map(|small| small.pixels.as_slice()).unwrap_or_default();
    send(output, &reply, &[pixels])
}
