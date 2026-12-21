//! Dates for file names and messages, in UTC (no time-zone library needed),
//! and `local` for what a person reads.

use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since 1970 (0 if the clock is before it).
pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian
/// (Howard Hinnant's algorithm).
pub fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

/// "2026-12-20_05-56-12", for file names (UTC).
pub fn file_stamp(secs: u64) -> String {
    let (y, m, d) = civil(secs / 86_400);
    let rem = secs % 86_400;
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// [`file_stamp`] for now.
pub fn file_stamp_now() -> String {
    file_stamp(now_secs())
}

/// "2026-12-20 05:56 UTC".
pub fn format_utc(secs: u64) -> String {
    let (y, m, d) = civil(secs / 86_400);
    let rem = secs % 86_400;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} UTC", rem / 3600, rem % 3600 / 60)
}

/// A moment as this PC's clock shows it: (year, month, day, hour, minute),
/// with summer time as it was then. UTC where Windows can't say.
pub fn local(secs: u64) -> (u64, u64, u64, u64, u64) {
    let (y, m, d) = civil(secs / 86_400);
    let utc = (y, m, d, secs % 86_400 / 3600, secs % 3600 / 60);
    #[cfg(windows)]
    {
        use windows_sys::Win32::{Foundation::SYSTEMTIME, System::Time::SystemTimeToTzSpecificLocalTime};
        let from = SYSTEMTIME {
            wYear: y as u16,
            wMonth: m as u16,
            wDayOfWeek: 0,
            wDay: d as u16,
            wHour: utc.3 as u16,
            wMinute: utc.4 as u16,
            wSecond: 0,
            wMilliseconds: 0,
        };
        let mut to = from;
        // SAFETY: both structs are ours; a null zone means this PC's.
        if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &from, &mut to) } != 0 {
            return (to.wYear.into(), to.wMonth.into(), to.wDay.into(), to.wHour.into(), to.wMinute.into());
        }
    }
    utc
}

/// "21 December 2026, 17:05", on this PC's clock.
pub fn local_words(secs: u64) -> String {
    const MONTHS: [&str; 12] =
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (y, m, d, hour, minute) = local(secs);
    let month = MONTHS.get((m as usize).wrapping_sub(1)).copied().unwrap_or_default();
    format!("{d} {month} {y}, {hour:02}:{minute:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_and_dates() {
        // 2026-12-20 05:56:12 UTC
        let secs = 1_797_746_172;
        assert_eq!(file_stamp(secs), "2026-12-20_05-56-12");
        assert_eq!(format_utc(secs), "2026-12-20 05:56 UTC");
        assert_eq!(civil(0), (1970, 1, 1));
        // The zone differs by PC: only the shape can be checked.
        let words = local_words(secs);
        assert!(words.contains("December 2026, "), "{words}");
    }
}
