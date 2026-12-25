//! What Downloads and Send files share: the switch between them (the Files
//! place), the buddy walking along the work (Activity's too), and dates.

use banada_ui::{
    self as kit,
    pieces::{self, Size},
    sprite::{Play, Pose},
    sticker::Sticker,
};
use eframe::egui::{self, Id, Painter, Rect};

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
}
