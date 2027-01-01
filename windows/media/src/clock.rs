//! One clock for everything: the performance counter in units of 100 nanoseconds. Media Foundation, WASAPI and
//! Windows.Graphics.Capture count the same way.

pub const SECOND: i64 = 10_000_000;
pub const MILLISECOND: i64 = 10_000;

#[cfg(windows)]
pub fn now() -> i64 {
    use windows::Win32::System::Performance::QueryPerformanceCounter;

    let mut ticks = 0;
    // SAFETY: Never fails since Windows XP.
    let _ = unsafe { QueryPerformanceCounter(&mut ticks) };
    from_ticks(ticks)
}

/// From what the performance counter itself says.
#[cfg(windows)]
pub fn from_ticks(ticks: i64) -> i64 {
    use std::sync::LazyLock;

    use windows::Win32::System::Performance::QueryPerformanceFrequency;

    static FREQUENCY: LazyLock<i64> = LazyLock::new(|| {
        let mut frequency = 0;
        // SAFETY: As above.
        let _ = unsafe { QueryPerformanceFrequency(&mut frequency) };
        frequency.max(1)
    });
    (i128::from(ticks) * i128::from(SECOND) / i128::from(*FREQUENCY)) as i64
}

/// Since somebody has asked for the first time.
#[cfg(not(windows))]
pub fn now() -> i64 {
    use std::sync::LazyLock;
    use std::time::Instant;

    static BEGINNING: LazyLock<Instant> = LazyLock::new(Instant::now);
    (BEGINNING.elapsed().as_nanos() / 100) as i64
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_moment_later_it_is_later() {
        let before = now();
        std::thread::sleep(Duration::from_millis(20));
        let passed = now() - before;
        assert!((15 * MILLISECOND..5 * SECOND).contains(&passed), "{passed}");
    }
}
