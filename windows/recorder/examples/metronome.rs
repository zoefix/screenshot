//! Once in each second a small window gets bright, and at the same moment a tone begins that is too quiet for people. A
//! recording of both shows how far apart sounds and pictures are in the movie.
//!
//! `metronome <seconds> [<left> <top>]`
//!
//! At the end it prints how late the window was each time, which no recording can make up for.

/// How long the window is bright and the tone can be heard, in milliseconds.
#[cfg(windows)]
const EVENT: i64 = 100;

#[cfg(windows)]
mod light {
    use screenshot_media::clock::{MILLISECOND, SECOND, now};
    use screenshot_media::{At, Outcome};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::DwmFlush;
    use windows::Win32::Graphics::Gdi::{CreateSolidBrush, DeleteObject, FillRect, GetDC, ReleaseDC};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW,
        SW_SHOWNOACTIVATE, ShowWindow, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };
    use windows::core::w;

    use super::EVENT;

    const WIDTH: i32 = 640;
    const HEIGHT: i32 = 360;
    /// Something moves below the part that gets bright, so that every picture is a new one.
    const FLOOR: i32 = 320;
    const STEP: i32 = 8;

    unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
        // SAFETY: Hands on what the system has given.
        unsafe { DefWindowProcW(window, message, first, second) }
    }

    /// Returns how late it was each time, in units of 100 nanoseconds.
    pub fn shine(start: i64, seconds: i64, (left, top): (i32, i32)) -> Outcome<Vec<i64>> {
        let step = "open a window";
        let mut delays = Vec::new();
        // SAFETY: The window and everything that is drawn with belong to this thread, and are given back.
        unsafe {
            let name = w!("ScreenshotMetronome");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), lpszClassName: name, ..Default::default() });
            let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let window = CreateWindowExW(style, name, name, WS_POPUP, left, top, WIDTH, HEIGHT, None, None, None, None)
                .at(step)?;
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            let context = GetDC(Some(window));
            let (mut was_bright, mut across) = (false, 0);
            let fill = |area: RECT, color: u32| {
                let brush = CreateSolidBrush(COLORREF(color));
                FillRect(context, &area, brush);
                let _ = DeleteObject(brush.into());
            };
            while now() < start + seconds * SECOND {
                let mut message = MSG::default();
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
                let passed = now() - start;
                let is_bright = passed >= 0 && passed % SECOND < EVENT * MILLISECOND;
                fill(RECT { left: 0, top: 0, right: WIDTH, bottom: FLOOR }, if is_bright { 0xFF_FFFF } else { 0 });
                across = (across + STEP) % WIDTH;
                fill(RECT { left: 0, top: FLOOR, right: WIDTH, bottom: HEIGHT }, 0x30_3030);
                fill(RECT { left: across, top: FLOOR, right: across + STEP * 4, bottom: HEIGHT }, 0xC0_8040);
                // Until it can be seen.
                DwmFlush().at("wait for the next picture")?;
                if is_bright && !was_bright {
                    delays.push((now() - start) % SECOND);
                }
                was_bright = is_bright;
            }
            ReleaseDC(Some(window), context);
        }
        Ok(delays)
    }
}

#[cfg(windows)]
mod tone {
    use std::f64::consts::TAU;

    use screenshot_media::clock::{MILLISECOND, SECOND, now};
    use screenshot_media::{At, Moment, Outcome, RATE};
    use windows::Win32::Media::Audio::{
        AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
        AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioClient, IAudioClock, IAudioRenderClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, WAVEFORMATEX, eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    use super::EVENT;

    /// 60 decibels below the loudest sound there is.
    const LOUDNESS: f64 = 0.001;
    const PITCH: f64 = 1000.0;
    /// How far ahead the sound is written.
    const BUFFER: i64 = 40 * MILLISECOND;
    /// WAVE_FORMAT_IEEE_FLOAT.
    const FLOATS: u16 = 3;

    /// Each tone begins with a wave from its bottom to its top.
    fn value(passed: i64) -> f32 {
        let since = passed.rem_euclid(SECOND);
        let is_heard = passed >= 0 && since < EVENT * MILLISECOND;
        if is_heard { (LOUDNESS * (since as f64 / SECOND as f64 * TAU * PITCH).sin()) as f32 } else { 0.0 }
    }

    pub fn play(start: i64, seconds: i64) -> Outcome<()> {
        let step = "play a tone";
        let size = size_of::<Moment>() as u16;
        let format = WAVEFORMATEX {
            wFormatTag: FLOATS,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * u32::from(size),
            nBlockAlign: size,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // SAFETY: The memory of a buffer has as many moments as this function has asked for, until it is released.
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).at(step)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole).at("find something to play with")?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).at(step)?;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &format, None).at(step)?;
            let ready = CreateEventW(None, false, false, None).at(step)?;
            client.SetEventHandle(ready).at(step)?;
            let room = client.GetBufferSize().at(step)?;
            let output: IAudioRenderClient = client.GetService().at(step)?;
            let clock: IAudioClock = client.GetService().at(step)?;
            let frequency = clock.GetFrequency().at(step)? as f64;
            let mut written = 0_u64;
            client.Start().at(step)?;
            while now() < start + seconds * SECOND {
                let count = room - client.GetCurrentPadding().at(step)?;
                if count > 0 {
                    let (mut position, mut time) = (0, 0);
                    clock.GetPosition(&mut position, Some(&mut time)).at(step)?;
                    // The moment that is heard at that time tells when the next one will be heard.
                    let heard = position as f64 / frequency * f64::from(RATE);
                    let ahead = (written as f64 - heard) / f64::from(RATE) * SECOND as f64;
                    let begin = time as i64 + ahead as i64 - start;
                    let data = output.GetBuffer(count).at(step)?.cast::<Moment>();
                    for index in 0..count {
                        let passed = begin + i64::from(index) * SECOND / i64::from(RATE);
                        data.add(index as usize).write([value(passed); 2]);
                    }
                    output.ReleaseBuffer(count, 0).at(step)?;
                    written += u64::from(count);
                }
                WaitForSingleObject(ready, 100);
            }
            client.Stop().at(step)
        }
    }
}

#[cfg(windows)]
fn main() -> screenshot_media::Outcome<()> {
    use std::thread;

    use screenshot_media::clock::{MILLISECOND, SECOND, now};
    use screenshot_media::{At, System, Urgent};
    use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};

    let numbers: Vec<i32> = std::env::args().skip(1).filter_map(|word| word.parse().ok()).collect();
    let seconds = i64::from(*numbers.first().at("read how many seconds it takes")?);
    let place = (numbers.get(1).copied().unwrap_or(40), numbers.get(2).copied().unwrap_or(40));
    // SAFETY: Nothing has been drawn yet.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.at("use real pixels")?;
    let _system = System::start()?;
    let _urgent = Urgent::begin();
    let start = now() + SECOND;
    let player = thread::spawn(move || {
        let _system = System::start()?;
        // A device may go and come back.
        while tone::play(start, seconds).is_err() && now() < start + seconds * SECOND {
            println!("no sound at the moment");
            thread::sleep(std::time::Duration::from_millis(500));
        }
        screenshot_media::Outcome::Ok(())
    });
    let mut delays = light::shine(start, seconds, place)?;
    // Without anything to play with there are still the pictures.
    if let Ok(Err(failure)) = player.join() {
        println!("no sound: {failure}");
    }
    delays.sort_unstable();
    let share = |part: usize| delays.get(delays.len() * part / 100).copied().unwrap_or(0) as f64 / MILLISECOND as f64;
    println!(
        "bright {} times, half of them within {:.1} ms, nearly all within {:.1} ms",
        delays.len(),
        share(50),
        share(95)
    );
    Ok(())
}

/// There is nothing to measure on other systems.
#[cfg(not(windows))]
fn main() {}
