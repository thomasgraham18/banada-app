//! Times and names in plain words.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mccp_core::time;

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// The day on this PC's clock, as a count, for "Today" and "Yesterday".
fn day_of(t: SystemTime) -> (i64, u64, u64) {
    let (y, m, d, _, _) = time::local(secs(t));
    let (y, m) = (y as i64, m as i64);
    // Days from a civil date (Howard Hinnant's algorithm, turned round).
    let y0 = if m <= 2 { y - 1 } else { y };
    let era = y0.div_euclid(400);
    let yoe = y0 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468, m as u64, d)
}

/// "Today", "Yesterday" or "December 22".
pub(super) fn day(t: SystemTime) -> String {
    let (at, month, date) = day_of(t);
    match day_of(SystemTime::now()).0 - at {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => format!("{} {date}", MONTHS.get((month as usize).saturating_sub(1)).copied().unwrap_or_default()),
    }
}

/// "19:02".
pub(super) fn clock(t: SystemTime) -> String {
    let (_, _, _, h, m) = time::local(secs(t));
    format!("{h:02}:{m:02}")
}

/// "Today, 20:00".
pub(super) fn when(t: SystemTime) -> String {
    format!("{}, {}", day(t), clock(t))
}

/// "12 minutes ago".
pub(super) fn ago(since: Duration) -> String {
    let n = |n: u64, word: &str| format!("{} ago", banada_ui::plural(n as usize, word));
    match since.as_secs() {
        0..60 => "just now".into(),
        s @ 60..3600 => n(s / 60, "minute"),
        s @ 3600..172_800 => n(s / 3600, "hour"),
        s => n(s / 86_400, "day"),
    }
}

/// "6 h 12 min".
pub(super) fn long(d: Duration) -> String {
    let m = d.as_secs() / 60;
    match m {
        0 => format!("{} s", d.as_secs()),
        1..60 => format!("{m} min"),
        _ => format!("{} h {} min", m / 60, m % 60),
    }
}

/// Time still to go, rounded up: a restart asked for in 5 minutes says 5 at
/// first, not 4.
pub(super) fn left(d: Duration) -> String {
    match d.as_secs() {
        s @ 0..60 => format!("{s} s"),
        s => long(Duration::from_secs(s.div_ceil(60) * 60)),
    }
}

/// "Jo", "Jo and Kim", "Jo, Kim and 3 more".
pub(super) fn names(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

/// A console line as (time, words): without the server's thread and level.
pub(super) fn line(text: &str) -> (&str, &str) {
    let Some(rest) = text.strip_prefix('[') else { return ("", text) };
    let Some((time, rest)) = rest.split_once(']') else { return ("", text) };
    // Forge writes a date before the time.
    let time = time.rsplit(' ').next().unwrap_or(time).split('.').next().unwrap_or(time);
    if time.len() != 8 || !time.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return ("", text);
    }
    match rest.split_once("]: ") {
        Some((_, words)) => (time, words.strip_prefix("System chat: ").unwrap_or(words)),
        None => (time, rest.trim_start_matches([':', ' '])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_console_line_loses_its_thread() {
        assert_eq!(line("[19:02:00] [Server thread/INFO]: Done"), ("19:02:00", "Done"));
        assert_eq!(line("[24Dec2026 19:02:00.123] [Server thread/INFO] [x/]: System chat: Jo joined"), ("19:02:00", "Jo joined"));
        assert_eq!(line("> list"), ("", "> list"));
        assert_eq!(line("[x] odd"), ("", "[x] odd"));
    }

    #[test]
    fn days_and_names_read_plainly() {
        assert_eq!(day(SystemTime::now()), "Today");
        assert_eq!(ago(Duration::from_secs(720)), "12 minutes ago");
        assert_eq!(long(Duration::from_secs(22_320)), "6 h 12 min");
        let all: Vec<String> = ["Jo", "Kim", "Max"].map(String::from).to_vec();
        assert_eq!(names(&all[..2]), "Jo and Kim");
        assert_eq!(names(&all), "Jo, Kim and 1 more");
    }
}
