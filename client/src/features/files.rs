//! What Downloads and Send files share: the switch between them (the Files
//! place), the buddy walking along the work (Activity's too), and dates.

use std::sync::Arc;

use banada_ui::{
    self as kit, fit,
    pieces::{self, Size},
    sprite::{Play, Pose},
    sticker::Sticker,
    text_strong,
};
use eframe::egui::{self, pos2, text::LayoutJob, vec2, Align, Color32, Id, Painter, Rect};

use crate::{
    services::{self, settings::Settings},
    shell::buddy,
};

const PAGES: [(&str, Sticker); 2] = [("Downloads", Sticker::IconDownloads), ("Send files", Sticker::IconSend)];
const IDS: [&str; 2] = ["downloads", "send"];

fn wanted() -> Id {
    Id::unique("files-switch")
}

/// The switch, with `here` (a feature's id) lit, for the left of
/// `pieces::top`. The shell goes there (`take_switch`). The simple Banada has
/// tabs of its own: none here then.
pub fn switch(ui: &mut egui::Ui, size: Size, settings: &Settings, here: &str) {
    if crate::shell::is_simple(settings) {
        // Its height all the same, so what is at the right keeps its own row.
        ui.allocate_space(eframe::egui::vec2(0.0, size.px(62.0)));
        return;
    }
    let chosen = IDS.iter().position(|id| *id == here).unwrap_or(usize::MAX);
    if let Some(i) = pieces::places(ui, size, &PAGES, chosen) {
        ui.data_mut(|d| d.insert_temp(wanted(), IDS[i]));
        ui.ctx().request_repaint();
    }
}

/// The page the switch was pressed for, once.
pub fn take_switch(ctx: &egui::Context) -> Option<&'static str> {
    ctx.data_mut(|d| d.remove_temp::<&'static str>(wanted()))
}

/// The player's own buddy walking, for `pieces::walk`. Nothing for who has
/// none.
pub fn walker(ui: &egui::Ui, settings: &Settings) -> impl FnOnce(&Painter, Rect) {
    let dressed = buddy::has_buddy(settings).then(|| buddy::of(settings));
    let time = dressed.as_ref().and_then(|d| buddy::alive(ui, d, services::animations_on()));
    move |painter, rect| {
        if let Some(d) = dressed {
            let pose = Pose { play: time.map(|t| (Play::Walk, t)), ..Pose::default() };
            kit::buddy::paint_buddy(painter, &d, rect.center_bottom(), rect.height(), pose);
        }
    }
}

/// The block that stands for a file of this name, or for a folder.
pub fn block_of(name: &str, is_folder: bool) -> Sticker {
    if is_folder {
        return Sticker::FileFolder;
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "txt" | "md" | "log" | "json" | "ini" | "cfg" | "toml" | "yml" | "yaml" | "csv" | "nfo" | "pdf" | "doc" | "docx" => Sticker::FileText,
        "torrent" => Sticker::FileTorrent,
        "mp4" | "mkv" | "mov" | "avi" | "webm" => Sticker::FileVideo,
        "zip" | "7z" | "rar" | "tar" | "gz" | "iso" => Sticker::FileZip,
        "exe" | "msi" | "bat" | "cmd" | "ps1" | "jar" => Sticker::FileApp,
        "mp3" | "wav" | "ogg" | "flac" | "m4a" => Sticker::FileSound,
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => Sticker::FilePicture,
        _ => Sticker::FilePlain,
    }
}

/// A file's name under its block, centred, in two lines at most.
pub fn name_galley(ui: &egui::Ui, size: Size, name: &str, room: f32) -> Arc<egui::Galley> {
    let mut job = LayoutJob::single_section(name.to_owned(), egui::TextFormat::simple(size.font(text_strong, 16.0), Color32::PLACEHOLDER));
    job.wrap.max_width = room.max(1.0);
    job.wrap.max_rows = 2;
    job.halign = Align::Center;
    ui.painter().layout_job(job)
}

/// The neon ledge a thing stands on, along the foot of its place `rect`.
pub fn ledge(painter: &Painter, size: Size, rect: Rect, on: bool) {
    let at = Rect::from_min_size(pos2(rect.left(), rect.bottom() - size.px(8.0)), vec2(rect.width(), size.px(5.0)))
        .shrink2(vec2(size.px(6.0), 0.0));
    let color = if on { kit::pal::cyan() } else { kit::accent().lerp_to_gamma(kit::pal::violet(), 0.5) };
    fit::soft(painter, at, 0.0, color.gamma_multiply(if on { 0.8 } else { 0.4 } * kit::look().glow), size.px(16.0), false);
    painter.rect_filled(at, 0.0, color);
}

const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Days since 1970-01-01 of a calendar date (Howard Hinnant's days_from_civil).
fn days_of(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The year, month and day of a day since 1970-01-01.
fn date_of(days: i64) -> (i64, usize, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month as usize, day)
}

/// "Today", "Yesterday", "Tuesday", "December 12" for when something was put
/// up (seconds since 1970). `now` is the same clock, `local` this computer's
/// "YYYY-MM-DD HH:MM:SS" at that moment.
pub fn day_words(then: u64, now: u64, local: &str) -> String {
    let read = |from: usize, to: usize| local.get(from..to).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    let today = days_of(read(0, 4), read(5, 7), read(8, 10));
    let here = today * 86_400 + read(11, 13) * 3600 + read(14, 16) * 60 + read(17, 19);
    // The time zone, to the quarter hour.
    let zone = (here - now as i64 + 450).div_euclid(900) * 900;
    let day = (then as i64 + zone).div_euclid(86_400);
    let (year, month, of_month) = date_of(day);
    match today - day {
        i64::MIN..=0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..=6 => WEEKDAYS[(day + 4).rem_euclid(7) as usize].to_owned(),
        _ if year == read(0, 4) => format!("{} {of_month}", MONTHS[month - 1]),
        _ => format!("{} {of_month} {year}", MONTHS[month - 1]),
    }
}

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "today", "December 22" for a date "2026-12-22" (with the year when it
/// isn't `today`'s).
pub fn date_words(date: &str, today: &str) -> String {
    if today.starts_with(date) {
        return "today".to_owned();
    }
    let words = when_words(&format!("{date} 00:00"), today);
    words.strip_suffix(", 00:00").unwrap_or(date).to_owned()
}

/// "December 20, 19:32" for "2026-12-20 19:32:05" (with the year when it
/// isn't `today`'s); anything else as it is.
pub fn when_words(when: &str, today: &str) -> String {
    let read = || {
        let (date, clock) = when.split_once(' ')?;
        let mut parts = date.split('-');
        let (year, month, day) = (parts.next()?, parts.next()?.parse::<usize>().ok()?, parts.next()?.parse::<u32>().ok()?);
        let month = MONTHS.get(month.checked_sub(1)?)?;
        let year = if today.starts_with(year) { String::new() } else { format!(" {year}") };
        Some(format!("{month} {day}{year}, {}", clock.get(..5)?))
    };
    read().unwrap_or_else(|| when.to_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates_in_words() {
        assert_eq!(super::when_words("2026-12-20 19:32:05", "2026-12-24"), "December 20, 19:32");
        assert_eq!(super::when_words("2025-01-02 07:00:00", "2026-12-24"), "January 2 2025, 07:00");
        assert_eq!(super::when_words("now", "2026-12-24"), "now");
        assert_eq!(super::date_words("2026-12-22", "2026-12-24"), "December 22");
        assert_eq!(super::date_words("2026-12-24", "2026-12-24"), "today");
    }

    #[test]
    fn days_things_were_put_up() {
        // Friday 2026-12-25 12:00:00 UTC.
        let now = 1_798_200_000;
        let words = |back: u64| super::day_words(now - back * 86_400, now, "2026-12-25 12:00:00");
        assert_eq!(words(0), "Today");
        assert_eq!(words(1), "Yesterday");
        assert_eq!(words(3), "Tuesday");
        assert_eq!(words(13), "December 12");
        assert_eq!(words(400), "November 20 2025");
        // Five hours behind: just after midnight UTC is still yesterday here.
        assert_eq!(super::day_words(now - 39_000, now, "2026-12-25 07:00:00"), "Yesterday");
    }
}
