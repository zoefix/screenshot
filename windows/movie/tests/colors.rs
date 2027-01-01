//! Writes a movie with a few known colors, and looks whether they are the same when somebody opens it again. The system
//! believes that small movies have the colors of old television, so this one is small.

#![cfg(windows)]

use std::io::{BufRead, BufReader, Read, pipe};
use std::path::PathBuf;
use std::thread;

use screenshot_media::clock::SECOND;
use screenshot_media::{At, Graphics, MovieWriter, Outcome, Plan, System};
use screenshot_movie::serve;
use screenshot_recording::{Codec, FromExport, ToExport};
use screenshot_settings::write_message;
use windows::Win32::Graphics::Direct3D11::{D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

const SIZE: (u32, u32) = (640, 360);
/// Blue, green and red of each quarter.
const COLORS: [[u8; 3]; 4] = [[32, 32, 224], [64, 192, 32], [224, 64, 32], [240, 240, 240]];
const STRIP: (u32, u32, u32) = (1, 64, 36);

/// Vanishes with the test.
struct Movie(PathBuf);

impl Drop for Movie {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn write(movie: &Movie) -> Outcome<()> {
    let _system = System::start()?;
    let graphics = Graphics::new(None)?;
    let plan = Plan { codec: Codec::H264, source: SIZE, size: SIZE, rate: 30, bit_rate: None, sounds: 0 };
    let uses = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
    let texture = graphics.texture(SIZE, DXGI_FORMAT_B8G8R8A8_UNORM, uses)?;
    let row = COLORS.map(|[blue, green, red]| [blue, green, red, 255].repeat(SIZE.0 as usize / 4)).concat();
    let pixels = row.repeat(SIZE.1 as usize);
    // SAFETY: There are as many pixels as the texture is large.
    unsafe { graphics.context.UpdateSubresource(&texture, 0, None, pixels.as_ptr().cast(), SIZE.0 * 4, 0) };
    let mut writer = MovieWriter::create(&movie.0, &plan, &graphics)?;
    for index in 0..15 {
        assert!(writer.add_picture(&texture, index * SECOND / 30, true)?);
    }
    writer.finish(SECOND / 2).map(|_| ())
}

#[test]
fn colors_stay_the_same() -> Outcome<()> {
    let movie = Movie(std::env::temp_dir().join(format!("screenshot-colors-{}.mp4", std::process::id())));
    write(&movie)?;
    let (input, mut questions) = pipe().at("talk")?;
    let (answers, mut output) = pipe().at("talk")?;
    let worker = thread::spawn(move || {
        let _system = System::start();
        serve(&mut BufReader::new(input), &mut output)
    });
    write_message(&mut questions, &ToExport::Open { source: movie.0.clone(), strip: STRIP }).at("ask")?;
    let (mut answers, mut line) = (BufReader::new(answers), String::new());
    answers.read_line(&mut line).at("hear")?;
    let answer: FromExport = serde_json::from_str(&line).at("understand")?;
    let FromExport::About { movie: about, strip } = answer else { panic!("{line}") };
    assert_eq!((about.width, about.height, strip.0), (SIZE.0, SIZE.1, 1));
    let mut pixels = vec![0; (strip.1 * strip.2 * 4) as usize];
    answers.read_exact(&mut pixels).at("look")?;
    drop(questions);
    worker.join().unwrap().at("end")?;
    for (index, color) in (0..).zip(COLORS) {
        let place = (strip.2 / 2 * strip.1 + strip.1 * (2 * index + 1) / 8) as usize * 4;
        let found = &pixels[place..place + 3];
        assert!(found.iter().zip(color).all(|(now, before)| now.abs_diff(before) <= 5), "{found:?} {color:?}");
    }
    Ok(())
}
