//! Writes short movies with the encoders of this computer, and looks at them the way every player on Windows does.

#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};

use screenshot_media::clock::{MILLISECOND, SECOND};
use screenshot_media::{
    Area, At, Failure, Graphics, Keeper, Moment, MovieWriter, Outcome, Plan, Poster, RATE, SoundWriter, System,
    can_write, repair,
};
use screenshot_recording::Codec;
use windows::Win32::Graphics::Direct3D11::{D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::{
    IMFSample, IMFSourceReader, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MFAudioFormat_Float, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Audio, MFMediaType_Video, MFVideoFormat_NV12,
};
use windows::core::{GUID, HSTRING};

const SIZE: (u32, u32) = (640, 360);
const PICTURES: i64 = 45;

/// Vanishes with the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("screenshot-media-{}-{name}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Gray pictures, darker in the first half than in the second one.
struct Gray {
    graphics: Graphics,
    texture: ID3D11Texture2D,
}

impl Gray {
    fn new(graphics: &Graphics) -> Outcome<Self> {
        let uses = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
        Ok(Self { graphics: graphics.clone(), texture: graphics.texture(SIZE, DXGI_FORMAT_B8G8R8A8_UNORM, uses)? })
    }

    fn paint(&self, light: u8) -> &ID3D11Texture2D {
        let pixels = [light, light, light, 255].repeat((SIZE.0 * SIZE.1) as usize);
        // SAFETY: There are as many pixels as the texture is large.
        unsafe {
            self.graphics.context.UpdateSubresource(&self.texture, 0, None, pixels.as_ptr().cast(), SIZE.0 * 4, 0);
        }
        &self.texture
    }
}

fn plan(codec: Codec, sounds: usize) -> Plan {
    Plan { codec, source: SIZE, size: SIZE, rate: 30, bit_rate: None, sounds }
}

/// A click: a thousandth of a second that is loud.
fn click(moments: usize, at: usize) -> Vec<Moment> {
    let value = |index| if (at..at + 48).contains(&index) { 0.9 } else { 0.0 };
    (0..moments).map(|index| [value(index); 2]).collect()
}

/// One track of a movie, decoded.
struct Stream {
    reader: IMFSourceReader,
    number: u32,
}

impl Stream {
    /// `place` is the one among those of its kind in the file. Windows 11 lists them from its end, and then the pictures
    /// are the last ones.
    fn open(path: &Path, place: usize, kind: &GUID, subtype: &GUID) -> Outcome<Self> {
        let step = "open the movie";
        // SAFETY: All other streams are left out, so that they do not pile up.
        unsafe {
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path), None).at(step)?;
            let about = |number| reader.GetNativeMediaType(number, 0)?.GetGUID(&MF_MT_MAJOR_TYPE);
            let mut kinds: Vec<_> = (0..).map_while(|number| Some((number, about(number).ok()?))).collect();
            if kinds.last().is_some_and(|(_, kind)| *kind == MFMediaType_Video) {
                kinds.reverse();
            }
            let number = kinds.iter().filter(|(_, found)| found == kind).nth(place).at(step)?.0;
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).at(step)?;
            reader.SetStreamSelection(number, true).at(step)?;
            let wanted = MFCreateMediaType().at(step)?;
            wanted.SetGUID(&MF_MT_MAJOR_TYPE, kind).at(step)?;
            wanted.SetGUID(&MF_MT_SUBTYPE, subtype).at(step)?;
            reader.SetCurrentMediaType(number, None, &wanted).at(step)?;
            Ok(Self { reader, number })
        }
    }

    /// Everything that is in it, with its times.
    fn each(&self, mut look: impl FnMut(&[u8], i64)) -> Outcome<()> {
        let step = "read the movie";
        loop {
            let (mut flags, mut time, mut sample): (_, _, Option<IMFSample>) = (0, 0, None);
            // SAFETY: Everything is written before it is used, and the memory does not change while it is locked.
            unsafe {
                self.reader
                    .ReadSample(self.number, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample))
                    .at(step)?;
                if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                    return Err(Failure::new(step, "the reader has given up"));
                }
                if let Some(sample) = sample {
                    let buffer = sample.ConvertToContiguousBuffer().at(step)?;
                    let (mut bytes, mut length) = (std::ptr::null_mut(), 0);
                    buffer.Lock(&mut bytes, None, Some(&mut length)).at(step)?;
                    look(std::slice::from_raw_parts(bytes, length as usize), time);
                    buffer.Unlock().at(step)?;
                }
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(());
            }
        }
    }
}

/// When each picture is there, and how bright it is in the middle.
fn pictures(path: &Path) -> Outcome<Vec<(i64, u8)>> {
    let mut found = Vec::new();
    let stream = Stream::open(path, 0, &MFMediaType_Video, &MFVideoFormat_NV12)?;
    stream.each(|bytes, time| found.push((time, bytes[(SIZE.0 * SIZE.1 / 2 + SIZE.0 / 2) as usize])))?;
    Ok(found)
}

/// Where the loudest moment of a sound is, in milliseconds, and how long all of it is.
fn loudest(path: &Path, place: usize) -> Outcome<(f64, f64)> {
    let (mut peak, mut moment, mut end) = (0.0, 0, 0);
    let stream = Stream::open(path, place, &MFMediaType_Audio, &MFAudioFormat_Float)?;
    stream.each(|bytes, time| {
        let begin = time * i64::from(RATE) / SECOND;
        for (index, sides) in (begin..).zip(bytes.as_chunks::<8>().0) {
            let value = f32::from_le_bytes([sides[0], sides[1], sides[2], sides[3]]).abs();
            if value > peak {
                (peak, moment) = (value, index);
            }
            end = index + 1;
        }
    })?;
    let milliseconds = |moments: i64| moments as f64 * 1000.0 / f64::from(RATE);
    Ok((milliseconds(moment), milliseconds(end)))
}

fn write(path: &Path, graphics: &Graphics, codec: Codec) -> Outcome<MovieWriter> {
    let gray = Gray::new(graphics)?;
    let mut writer = MovieWriter::create(path, &plan(codec, 2), graphics)?;
    for index in 0..PICTURES {
        let light = if index < PICTURES / 2 { 60 } else { 200 };
        assert!(writer.add_picture(gray.paint(light), index * SECOND / 30, true)?);
    }
    // The first sound in small parts, and the second one begins late.
    let sound = click(72_000, 24_000);
    for (index, part) in (0..).zip(sound.chunks(480)) {
        writer.add_sound(0, part, index * 10 * MILLISECOND)?;
    }
    writer.add_sound(1, &click(4800, 0), SECOND)?;
    Ok(writer)
}

fn check(path: &Path, codec: Codec) -> Outcome<()> {
    // Without an extension from the store the system does not show HEVC.
    if codec == Codec::H264 {
        let pictures = pictures(path)?;
        assert_eq!(pictures.len() as i64, PICTURES);
        for (index, (time, light)) in (0..).zip(pictures) {
            assert!((time - index * SECOND / 30).abs() < MILLISECOND, "picture {index} at {time}");
            // 16 is black, and 235 white.
            let expected: f64 = 16.0 + 219.0 / 255.0 * if index < PICTURES / 2 { 60.0 } else { 200.0 };
            assert!((f64::from(light) - expected).abs() < 6.0, "picture {index} has {light}");
        }
    }
    for (number, expected) in [(0, 500.5), (1, 1000.5)] {
        let (place, end) = loudest(path, number)?;
        assert!((place - expected).abs() < 2.0, "sound {number} at {place} ms instead of {expected}");
        assert!((1490.0..1560.0).contains(&end), "sound {number} ends at {end} ms");
    }
    Ok(())
}

#[test]
fn movies_can_be_played() -> Outcome<()> {
    let _system = System::start()?;
    let folder = Folder::new("play");
    let graphics = Graphics::new(None)?;
    for codec in [Codec::H264, Codec::Hevc] {
        if codec == Codec::Hevc && !can_write(codec, SIZE, 30, &graphics) {
            continue;
        }
        let path = folder.0.join(format!("{codec:?}.mp4"));
        let writer = write(&path, &graphics, codec)?;
        assert_eq!(writer.size(), SIZE);
        let written = writer.finish(3 * SECOND / 2)?;
        assert_eq!((written.pictures, written.seconds), (45, 1.5));
        assert_eq!(written.bytes, fs::metadata(&path).unwrap().len());
        assert_eq!(repair(&path)?, written);
        check(&path, codec)?;
    }
    Ok(())
}

#[test]
fn a_movie_that_nobody_finishes_can_be_rescued() -> Outcome<()> {
    let _system = System::start()?;
    let folder = Folder::new("rescue");
    let path = folder.0.join("movie.mp4");
    let writer = write(&path, &Graphics::new(None)?, Codec::H264)?;
    // At least the first second gets to the disk.
    for _ in 0..200 {
        if fs::metadata(&path).unwrap().len() > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    drop(writer);
    let written = repair(&path)?;
    assert_eq!((written.pictures, written.seconds), (30, 1.0));
    assert_eq!(pictures(&path)?.len(), 30);
    Ok(())
}

#[test]
fn sounds_can_be_alone() -> Outcome<()> {
    let _system = System::start()?;
    let folder = Folder::new("sound");
    let path = folder.0.join("sound.m4a");
    let mut writer = SoundWriter::create(&path, 160_000)?;
    let sound = click(50_000, 12_000);
    sound.chunks(7_000).try_for_each(|part| writer.add(part))?;
    let written = writer.finish()?;
    assert!((written.seconds - 50_000.0 / 48_000.0).abs() < 0.001);
    let (place, _) = loudest(&path, 0)?;
    assert!((place - 250.5).abs() < 2.0, "at {place} ms");
    Ok(())
}

#[test]
fn the_last_seconds_become_a_movie() -> Outcome<()> {
    let _system = System::start()?;
    let folder = Folder::new("replay");
    let graphics = Graphics::new(None)?;
    let gray = Gray::new(&graphics)?;
    let mut keeper = Keeper::create(&folder.0, &plan(Codec::H264, 1), 2, &graphics, &["a sound"])?;
    let whole = Area { left: 0, top: 0, width: SIZE.0, height: SIZE.1 };
    for index in 0..120 {
        // As fast as it happens, or there is no room for all pictures.
        std::thread::sleep(std::time::Duration::from_millis(30));
        keeper.add_part(gray.paint((index * 2) as u8), whole, index * SECOND / 30, false)?;
        keeper.add_sound(0, &click(1600, 0), index * SECOND / 30)?;
    }
    let clip = keeper.cut(gray.paint(0), whole, 4 * SECOND)?;
    let path = folder.0.join("recording.mp4");
    let written = clip.save(&path)?;
    assert!((2.0..3.1).contains(&written.seconds), "{} s", written.seconds);
    assert_eq!(pictures(&path)?.len() as u64, written.pictures);
    keeper.close();
    let left: Vec<_> = fs::read_dir(&folder.0).unwrap().flatten().map(|file| file.file_name()).collect();
    assert_eq!(left, ["recording.mp4"]);
    Ok(())
}

#[test]
fn posters_are_small() -> Outcome<()> {
    let _system = System::start()?;
    let graphics = Graphics::new(None)?;
    let gray = Gray::new(&graphics)?;
    let whole = Area { left: 0, top: 0, width: SIZE.0, height: SIZE.1 };
    let poster = Poster::new(&graphics, gray.paint(100), whole, 320)?;
    assert_eq!(poster.size(), (320, 180));
    let pixels = poster.pixels()?;
    assert_eq!(pixels.len(), 320 * 180 * 4);
    assert!(pixels.chunks(4).all(|pixel| pixel[0].abs_diff(100) < 4 && pixel[3] == 255));
    Ok(())
}
