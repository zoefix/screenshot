//! Dates as the user has set up Windows.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::Globalization::{DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
use windows::core::PCWSTR;

use super::names::Moment;

/// From 1601, where Windows begins to count, to 1970.
const BEFORE_1970: Duration = Duration::from_secs(11_644_473_600);

/// What a clock on the wall has shown.
fn local(date: SystemTime) -> Option<SYSTEMTIME> {
    let since = date.duration_since(UNIX_EPOCH).ok()? + BEFORE_1970;
    // In steps of 100 nanoseconds.
    let steps = u64::try_from(since.as_nanos() / 100).ok()?;
    let time = FILETIME { dwLowDateTime: steps as u32, dwHighDateTime: (steps >> 32) as u32 };
    let (mut universal, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: All places are valid during the calls.
    unsafe {
        FileTimeToSystemTime(&time, &mut universal).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &universal, &mut local).ok()?;
    }
    Some(local)
}

pub fn moment(date: SystemTime) -> Option<Moment> {
    let time = local(date)?;
    Some(Moment { date: [time.wYear, time.wMonth, time.wDay], time: [time.wHour, time.wMinute, time.wSecond] })
}

/// The time, and before it the date unless that is today.
pub fn short(date: SystemTime) -> String {
    let Some(time) = local(date) else { return String::new() };
    let now = moment(SystemTime::now()).map(|now| now.date);
    let mut units = [0; 128];
    // SAFETY: The system writes no more than fits. Without a name it takes the format that the user has chosen.
    let length =
        unsafe { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&time), PCWSTR::null(), Some(&mut units)) };
    let hour = text(&units, length);
    if now == Some([time.wYear, time.wMonth, time.wDay]) {
        return hour;
    }
    // SAFETY: As above.
    let length = unsafe {
        GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&time), PCWSTR::null(), Some(&mut units), PCWSTR::null())
    };
    format!("{} {hour}", text(&units, length))
}

/// The length counts the zero at the end.
fn text(units: &[u16], length: i32) -> String {
    let length = usize::try_from(length).unwrap_or(0).saturating_sub(1);
    String::from_utf16_lossy(units.get(..length).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_needs_no_date() {
        let now = SystemTime::now();
        let long_ago = short(now - Duration::from_secs(40 * 24 * 60 * 60));
        assert!(!short(now).is_empty() && long_ago.len() > short(now).len(), "{long_ago}");
        assert_eq!(short(UNIX_EPOCH - Duration::from_secs(1)), "");
    }

    #[test]
    fn knows_the_year() {
        // Noon on December 31, which is the same year everywhere.
        let date = moment(UNIX_EPOCH + Duration::from_secs(1_798_718_400)).unwrap().date;
        assert!(date[0] == 2026 && date[1] == 12, "{date:?}");
    }
}
