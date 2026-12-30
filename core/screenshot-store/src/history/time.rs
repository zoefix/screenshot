//! Dates as text: ISO 8601 in UTC and to the millisecond, such as `2026-12-29T14:20:36.250Z`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::{Deserialize, Deserializer, Error};
use serde::ser::Serializer;

/// In milliseconds.
const DAY: i64 = 24 * 60 * 60 * 1000;

/// The years 0 to 9999, for which four digits are enough. In milliseconds since 1970.
const FIRST: i64 = -62_167_219_200_000;
const LAST: i64 = 253_402_300_799_999;

pub(super) fn serialize<S: Serializer>(time: &SystemTime, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&to_text(*time))
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SystemTime, D::Error> {
    let text = String::deserialize(deserializer)?;
    from_text(&text).ok_or_else(|| D::Error::custom("this is no date"))
}

fn to_text(time: SystemTime) -> String {
    let since = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => nearest(after),
        Err(before) => -nearest(before.duration()),
    };
    let since = since.clamp(FIRST, LAST);
    let ([year, month, day], rest) = (date(since.div_euclid(DAY)), since.rem_euclid(DAY));
    let (seconds, milliseconds) = (rest / 1000, rest % 1000);
    let (hour, minute, second) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milliseconds:03}Z")
}

/// Some platforms keep dates as fractions of a second. Cutting them off would set a date back a little each time.
fn nearest(duration: Duration) -> i64 {
    i64::try_from((duration.as_micros() + 500) / 1000).unwrap_or(i64::MAX)
}

fn from_text(text: &str) -> Option<SystemTime> {
    let (day, time) = text.strip_suffix('Z')?.split_once('T')?;
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let day = numbers(day, '-', [4, 2, 2])?;
    let [hour, minute, second] = numbers(time, ':', [2, 2, 2])?;
    let count = days(day);
    // There is no February 30, and counting to it and back leads to another day.
    if date(count) != day || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let since = count * DAY + ((hour * 60 + minute) * 60 + second) * 1000 + milliseconds(fraction)?;
    let distance = Duration::from_millis(since.unsigned_abs());
    if since < 0 { UNIX_EPOCH.checked_sub(distance) } else { UNIX_EPOCH.checked_add(distance) }
}

/// Three numbers with exactly so many digits.
fn numbers(text: &str, separator: char, digits: [usize; 3]) -> Option<[i64; 3]> {
    let mut parts = text.split(separator);
    let mut next = |digits: usize| parts.next().filter(|part| part.len() == digits && is_number(part))?.parse().ok();
    let numbers = [next(digits[0])?, next(digits[1])?, next(digits[2])?];
    parts.next().is_none().then_some(numbers)
}

/// The first three digits after the point.
fn milliseconds(fraction: &str) -> Option<i64> {
    let digits = fraction.bytes().chain([b'0'; 2]).take(3).map(|digit| i64::from(digit) - i64::from(b'0'));
    is_number(fraction).then(|| digits.fold(0, |sum, digit| sum * 10 + digit))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Year, month and day of a day that is counted from 1970. For the arithmetic a year begins in March, which puts leap
/// days at its end.
fn date(count: i64) -> [i64; 3] {
    let count = count + 719_468;
    let (era, day) = (count.div_euclid(146_097), count.rem_euclid(146_097));
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    [era * 400 + year + i64::from(month <= 2), month, day]
}

/// The way back.
fn days([year, month, day]: [i64; 3]) -> i64 {
    let year = year - i64::from(month <= 2);
    let (era, year) = (year.div_euclid(400), year.rem_euclid(400));
    let day = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + year * 365 + year / 4 - year / 100 + day - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(milliseconds: i64) -> SystemTime {
        let distance = Duration::from_millis(milliseconds.unsigned_abs());
        if milliseconds < 0 { UNIX_EPOCH - distance } else { UNIX_EPOCH + distance }
    }

    #[test]
    fn writes_and_reads_dates() {
        for (milliseconds, text) in [
            (0, "1970-01-01T00:00:00.000Z"),
            (1_798_554_036_250, "2026-12-29T14:20:36.250Z"),
            (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (4_107_542_399_999, "2100-02-28T23:59:59.999Z"),
            (-1, "1969-12-31T23:59:59.999Z"),
        ] {
            assert_eq!(to_text(at(milliseconds)), text);
            assert_eq!(from_text(text), Some(at(milliseconds)), "{text}");
        }
    }

    #[test]
    fn counts_every_day_of_eight_hundred_years() {
        let mut before = date(-1);
        for count in 0..292_194 {
            let today = date(count);
            assert_eq!(days(today), count);
            assert!(today > before, "{today:?} after {before:?}");
            before = today;
        }
        assert_eq!(before, [2769, 12, 31]);
    }

    #[test]
    fn never_drifts() {
        // What a fraction of a second becomes that has no exact form.
        let time = UNIX_EPOCH + Duration::from_nanos(1_798_554_036_122_999_906);
        assert_eq!(to_text(time), "2026-12-29T14:20:36.123Z");
    }

    #[test]
    fn reads_other_fractions() {
        let second = at(1_798_554_036_000);
        assert_eq!(from_text("2026-12-29T14:20:36Z"), Some(second));
        assert_eq!(from_text("2026-12-29T14:20:36.5Z"), Some(second + Duration::from_millis(500)));
        assert_eq!(from_text("2026-12-29T14:20:36.123456789Z"), Some(second + Duration::from_millis(123)));
    }

    #[test]
    fn stays_within_four_digits() {
        // The year 10680, which every platform can still express.
        assert_eq!(to_text(UNIX_EPOCH + Duration::from_secs(1 << 38)), "9999-12-31T23:59:59.999Z");
        assert_eq!(date(FIRST / DAY), [0, 1, 1]);
        assert_eq!(date(LAST / DAY), [9999, 12, 31]);
    }

    #[test]
    fn refuses_everything_else() {
        for text in [
            "",
            "Z",
            "2026-12-29",
            "2026-12-29T14:20:36",
            "2026-12-29T14:20:36+08:00",
            "2026-12-29 14:20:36Z",
            "2026-02-29T14:20:36Z",
            "2026-13-01T14:20:36Z",
            "2026-00-10T14:20:36Z",
            "2026-12-29T24:00:00Z",
            "2026-12-29T14:60:00Z",
            "2026-12-29T14:20:60Z",
            "26-12-29T14:20:36Z",
            "+026-12-29T14:20:36Z",
            "2026-12-29-01T14:20:36Z",
            "2026-12-29T14:20:36.Z",
            "2026-12-29T14:20:36.1.2Z",
            "2026-12-29T14:20:36.１Z",
        ] {
            assert_eq!(from_text(text), None, "{text:?}");
        }
    }
}
