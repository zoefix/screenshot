//! Records a scene that is made up, without any window, and prints every minute how many pictures there are, how many
//! were lost, and how much memory and disk it takes.
//!
//! `endurance <seconds> <width>x<height> <pictures per second> <h264 or hevc> <file>`
//!
//! Ten minutes of `5120x2880` with 60 pictures in HEVC have to go by without a lost picture, and in two hours the memory
//! may grow by 4 MB an hour at most.

#[cfg(windows)]
mod scene {
    use screenshot_media::clock::SECOND;
    use screenshot_media::{Graphics, Moment, Outcome, RATE};
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, ID3D11Texture2D,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

    /// How far the scene moves in each direction, in pixels.
    const REACH: u32 = 128;
    /// So many rows go to the graphics card at a time.
    const ROWS: u32 = 64;
    /// What moves in its own way: the side of each of these squares, and how many there are.
    const SIDE: u32 = 240;
    const SQUARES: u32 = 4;

    /// Something like a page with text and pictures that is always scrolling, with a few smaller ones in front of it.
    pub struct Scene {
        graphics: Graphics,
        wall: ID3D11Texture2D,
        pub picture: ID3D11Texture2D,
        size: (u32, u32),
    }

    impl Scene {
        pub fn new(graphics: &Graphics, size: (u32, u32)) -> Outcome<Self> {
            let whole = (size.0 + 2 * REACH, size.1 + 2 * REACH);
            let wall = graphics.texture(whole, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_SHADER_RESOURCE)?;
            for top in (0..whole.1).step_by(ROWS as usize) {
                let bottom = (top + ROWS).min(whole.1);
                let rows = (top..bottom).flat_map(|y| (0..whole.0).flat_map(move |x| pixel(x, y)));
                let pixels: Vec<u8> = rows.collect();
                let part = D3D11_BOX { left: 0, top, front: 0, right: whole.0, bottom, back: 1 };
                let data = pixels.as_ptr().cast();
                // SAFETY: There are as many pixels as the part is large.
                unsafe { graphics.context.UpdateSubresource(&wall, 0, Some(&part), data, whole.0 * 4, 0) };
            }
            let uses = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
            let picture = graphics.texture(size, DXGI_FORMAT_B8G8R8A8_UNORM, uses)?;
            Ok(Self { graphics: graphics.clone(), wall, picture, size })
        }

        /// Draws the picture of this time.
        pub fn show(&self, time: i64) {
            let seconds = time as f64 / SECOND as f64;
            let reach = f64::from(REACH);
            let circle = |angle: f64| (reach + reach * angle.cos(), reach + reach * angle.sin());
            let (left, top) = circle(seconds * 0.9);
            self.copy((left as u32, top as u32), self.size, (0, 0));
            let side = SIDE.min(self.size.0).min(self.size.1);
            for index in 0..SQUARES {
                let share = (circle(seconds * 1.7 + f64::from(index)).0 / (2.0 * reach)).clamp(0.0, 1.0);
                let across = (self.size.0 - side) / SQUARES * index;
                let down = f64::from(self.size.1 - side) * share;
                self.copy((index * 90, 0), (side, side), (across, down as u32));
            }
        }

        fn copy(&self, (left, top): (u32, u32), (width, height): (u32, u32), (across, down): (u32, u32)) {
            let part = D3D11_BOX { left, top, front: 0, right: left + width, bottom: top + height, back: 1 };
            let _lock = self.graphics.lock();
            // SAFETY: Both textures belong to this device, and the part lies within them.
            unsafe {
                let context = &self.graphics.context;
                context.CopySubresourceRegion(&self.picture, 0, across, down, 0, &self.wall, 0, Some(&part));
            }
        }
    }

    /// Lines of something like letters on a colorful ground.
    fn pixel(x: u32, y: u32) -> [u8; 4] {
        let dice = (x / 3).wrapping_mul(0x9E37_79B1) ^ (y / 3).wrapping_mul(0x85EB_CA77);
        let is_ink = y % 24 < 15 && x % 400 < 330 && dice.wrapping_mul(0xC2B2_AE3D) >> 30 == 0;
        let ground = [(x / 20) as u8, (y / 12) as u8, ((x / 64) ^ (y / 64)) as u8, 255];
        if is_ink { [30, 30, 30, 255] } else { ground }
    }

    /// What is heard between two times.
    pub fn tone(from: i64, to: i64) -> Vec<Moment> {
        let value = |place: i64| (place as f64 * 440.0 / f64::from(RATE) * std::f64::consts::TAU).sin() as f32 * 0.2;
        (from..to).map(|place| [value(place); 2]).collect()
    }
}

#[cfg(windows)]
mod measure {
    use screenshot_media::{At, Outcome};
    use windows::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::GetCurrentProcess;

    /// What nobody else can use as long as this process is there, in bytes.
    pub fn private_memory() -> Outcome<usize> {
        let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let mut counters = PROCESS_MEMORY_COUNTERS_EX { cb: size, ..Default::default() };
        let place = (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>();
        // SAFETY: The longer structure begins like the shorter one, and the system gets to know its size.
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), place, size) }.ok().at("ask for the memory")?;
        Ok(counters.PrivateUsage)
    }
}

#[cfg(windows)]
fn main() -> screenshot_media::Outcome<()> {
    use std::path::Path;
    use std::thread;
    use std::time::Duration;

    use screenshot_media::clock::{MILLISECOND, SECOND, now};
    use screenshot_media::{At, Failure, Graphics, MovieWriter, Plan, RATE, System, Urgent, come_first};
    use screenshot_recording::Codec;

    const MEGABYTE: f64 = 1024.0 * 1024.0;

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let [seconds, size, rate, codec, file] = words[..] else {
        return Err(Failure::new("begin", "<seconds> <width>x<height> <rate> <h264 or hevc> <file> are needed"));
    };
    let (width, height) = size.split_once('x').at("read the size")?;
    let size = (width.parse::<u32>().at("read the width")?, height.parse::<u32>().at("read the height")?);
    let (seconds, rate) = (seconds.parse::<i64>().at("read the time")?, rate.parse::<u32>().at("read the rate")?);
    let codec = if codec == "hevc" { Codec::Hevc } else { Codec::H264 };

    let _system = System::start()?;
    let _urgent = Urgent::begin();
    let graphics = Graphics::new(None)?;
    let scene = scene::Scene::new(&graphics, size)?;
    let plan = Plan { codec, source: size, size, rate, bit_rate: None, sounds: 1 };
    let mut writer = MovieWriter::create(Path::new(file), &plan, &graphics)?;
    println!("a movie with {:?} pixels, slow: {}", writer.size(), writer.is_slow());
    come_first(writer.is_slow());

    let time = |index: i64| index * SECOND / i64::from(rate);
    let place = |time: i64| time * i64::from(RATE) / SECOND;
    let (start, mut lost) = (now(), 0);
    for index in 0..seconds * i64::from(rate) {
        let early = start + time(index) - now();
        if early > MILLISECOND / 2 {
            thread::sleep(Duration::from_micros((early / 10) as u64));
        }
        scene.show(time(index));
        if !writer.add_picture(&scene.picture, time(index), false)? {
            lost += 1;
        }
        let (from, to) = (place(time(index)), place(time(index + 1)));
        writer.add_sound(0, &scene::tone(from, to), from * SECOND / i64::from(RATE))?;
        if (index + 1) % (60 * i64::from(rate)) == 0 {
            let (memory, bytes) = (measure::private_memory()? as f64, writer.bytes() as f64);
            println!(
                "minute {}: {} pictures, {lost} lost, {:.1} MB of memory, {:.0} MB on the disk",
                (index + 1) / (60 * i64::from(rate)),
                index + 1,
                memory / MEGABYTE,
                bytes / MEGABYTE,
            );
        }
    }
    let end = now();
    let written = writer.finish(seconds * SECOND)?;
    println!("finished within {} ms: {written:?}", (now() - end) / MILLISECOND);
    Ok(())
}

/// There is nothing to measure on other systems.
#[cfg(not(windows))]
fn main() {}
