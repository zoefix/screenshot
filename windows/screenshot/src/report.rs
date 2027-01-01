//! Tells the program that checks this one when what has happened, as lines of numbers.

use std::io::{Write, stdout};
use std::sync::LazyLock;

use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

#[derive(Debug, Clone, Copy)]
pub struct Report {
    is_wanted: bool,
}

impl Report {
    pub fn new(is_wanted: bool) -> Self {
        Self { is_wanted }
    }

    pub fn say(self, word: &str, numbers: &[i64]) {
        let numbers: Vec<String> = numbers.iter().map(i64::to_string).collect();
        self.note(word, &numbers.join(" "));
    }

    pub fn note(self, word: &str, rest: &str) {
        if self.is_wanted {
            let line = format!("{word} {rest}");
            let mut out = stdout().lock();
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        }
    }
}

/// The clock that all programs share.
pub fn now() -> i64 {
    let mut ticks = 0;
    // SAFETY: Never fails since Windows XP.
    let _ = unsafe { QueryPerformanceCounter(&mut ticks) };
    ticks
}

pub fn milliseconds(from: i64, to: i64) -> f64 {
    static FREQUENCY: LazyLock<f64> = LazyLock::new(|| {
        let mut frequency = 1;
        // SAFETY: As above.
        let _ = unsafe { QueryPerformanceFrequency(&mut frequency) };
        frequency as f64
    });
    (to - from) as f64 * 1000.0 / *FREQUENCY
}
