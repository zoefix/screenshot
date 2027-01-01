//! How long a movie is and how large its file, the way people read it.

/// `03:45`, or `1:23:45` from an hour on.
pub fn time(seconds: f64) -> String {
    let all = seconds.max(0.0) as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

/// In the units of the File Explorer, where a kilobyte has 1024 bytes.
pub fn size(bytes: u64) -> String {
    const UNIT: f64 = 1024.0;
    // Three digits and a point are as much as anybody wants to read.
    const MOST: f64 = 999.5;
    let kilobytes = bytes as f64 / UNIT;
    let megabytes = kilobytes / UNIT;
    if kilobytes < MOST {
        format!("{kilobytes:.0} KB")
    } else if megabytes < MOST {
        format!("{megabytes:.1} MB")
    } else {
        format!("{:.2} GB", megabytes / UNIT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_gets_hours_only_when_it_has_some() {
        for (seconds, text) in [(0.0, "00:00"), (225.9, "03:45"), (3599.0, "59:59"), (5025.0, "1:23:45")] {
            assert_eq!(time(seconds), text);
        }
        assert_eq!((time(-3.0), time(f64::NAN)), ("00:00".to_owned(), "00:00".to_owned()));
    }

    #[test]
    fn a_size_has_no_more_digits_than_it_needs() {
        const MEGABYTE: u64 = 1 << 20;
        for (bytes, text) in [
            (0, "0 KB"),
            (700 * 1024, "700 KB"),
            (MEGABYTE, "1.0 MB"),
            (MEGABYTE * 184 / 10, "18.4 MB"),
            (MEGABYTE * 1024, "1.00 GB"),
            (MEGABYTE * 1024 * 5 / 2, "2.50 GB"),
        ] {
            assert_eq!(size(bytes), text);
        }
    }
}
