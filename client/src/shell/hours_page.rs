//! "Game hours": how long each game was played on this PC, by year, from the
//! year's file (`services::year`). Nothing here leaves the PC.

use std::time::{Duration, Instant};

use banada_ui::{self as kit, plural, space, text_strong};
use eframe::egui::{self, RichText};

use super::page_frame;
use crate::services::{
    self,
    settings::SettingsStore,
    year::{self, Year},
};

/// The file is read again this often while the page is open.
const READ_AGAIN: Duration = Duration::from_secs(5);
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

#[derive(Default)]
pub struct HoursPage {
    /// The year picked; `None`: this one.
    picked: Option<u16>,
    read: Option<(Instant, String, u16)>,
    years: Vec<u16>,
    year: Option<Year>,
}

impl HoursPage {
    fn read(&mut self, who: &str) {
        let today = services::local_date();
        let now = year::year_of(&today).unwrap_or(0);
        let want = self.picked.unwrap_or(now);
        if self.read.as_ref().is_some_and(|(at, w, y)| at.elapsed() < READ_AGAIN && w == who && *y == want) {
            return;
        }
        self.years = year::years(who, &today);
        self.year = Year::load(who, want);
        self.read = Some((Instant::now(), who.to_owned(), want));
    }
}

/// "12 h 5 min", "48 min".
fn time(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// The games with the most time first, and each month's total.
fn tally(year: &Year) -> (Vec<(&str, u32)>, [u32; 12]) {
    let mut games: Vec<(&str, u32)> = year.games.iter().map(|(name, m)| (name.as_str(), year::total(m))).collect();
    games.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let months = std::array::from_fn(|i| year.games.values().fold(0u32, |sum, m| sum.saturating_add(m[i])));
    (games, months)
}

/// How much bigger than usual the page is drawn: it grows with the room it
/// has, by whichever of the two sides is shorter of it, and never shrinks.
fn scale(width: f32, height: f32) -> f32 {
    (width / 1100.0).min(height / 700.0).clamp(1.0, 1.7)
}

/// The page's widest, at its usual size: further apart than this, a name and
/// its time are hard to read across.
const WIDEST: f32 = 1300.0;
/// Narrower than this, months go under the games instead of beside them.
const TWO_COLUMNS: f32 = 540.0;

/// Text, boxes and gaps, all by the same amount.
fn grow(ui: &mut egui::Ui, by: f32) {
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= by;
    }
    style.spacing.item_spacing *= by;
    style.spacing.icon_width *= by;
    style.spacing.icon_width_inner *= by;
    style.spacing.interact_size *= by;
}

/// A name, its time, and a line as long as its share of the longest.
fn row(ui: &mut egui::Ui, name: &str, minutes: u32, most: u32) {
    ui.horizontal(|ui| {
        // The time first, so a long name is cut short and never the time.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(time(minutes)).color(kit::pal::muted()));
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(name).color(kit::pal::text())).truncate());
            });
        });
    });
    kit::progress_bar(ui, minutes as f32 / most.max(1) as f32, ui.available_width());
}

pub fn show(ui: &mut egui::Ui, page: &mut HoursPage, settings: &mut SettingsStore) {
    page.read(&year::who(settings.get()));
    let shown = page.read.as_ref().map_or(0, |r| r.2);
    // New minutes show without a touch.
    ui.ctx().request_repaint_after(READ_AGAIN);
    egui::CentralPanel::default().frame(page_frame()).show(ui, |ui| {
        let by = scale(ui.available_width(), ui.available_height());
        kit::page_scroll(ui, |ui| {
            ui.set_max_width(ui.available_width().min(WIDEST * by));
            grow(ui, by);
            let subtitle = "How long you've played each game. It stays on this PC.";
            kit::page_header(ui, "Game hours", Some(subtitle), |ui| {
                // Right to left: the newest first here reads oldest first.
                if page.years.len() > 1 {
                    for &y in page.years.iter().rev() {
                        if ui.selectable_label(y == shown, y.to_string()).clicked() {
                            page.picked = Some(y);
                        }
                    }
                }
            });
            let mut on = !settings.get().skip_game_hours;
            let count = ui.checkbox(&mut on, "Count my game hours").on_hover_text(
                "Steam and Epic games, Minecraft, and games Windows knows about while they fill the screen. Counted while \
                 Banada is running, also by the clock.",
            );
            if count.changed() {
                settings.update(|s| s.skip_game_hours = !on);
            }
            ui.add_space(space::M);
            let (games, months) = page.year.as_ref().map(tally).unwrap_or_default();
            if games.is_empty() {
                let words = if on { "Nothing yet. Play something and it shows up here." } else { "Counting is off." };
                ui.label(RichText::new(words).color(kit::pal::muted()));
                return;
            }
            let all = months.iter().fold(0u32, |sum, m| sum.saturating_add(*m));
            kit::card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{} in {shown}", time(all))).font(text_strong(28.0 * by)).color(kit::accent()));
                    ui.label(RichText::new(plural(games.len(), "game")).color(kit::pal::muted()));
                });
            });
            ui.add_space(space::M);
            kit::split_wide(ui, TWO_COLUMNS, 0.6, |ui, side| {
                if side == kit::Side::Left {
                    kit::section_label(ui, "BY GAME");
                    ui.add_space(space::S);
                    kit::card(ui, |ui| {
                        let most = games.first().map_or(0, |g| g.1);
                        for &(name, minutes) in &games {
                            row(ui, name, minutes, most);
                        }
                    });
                } else {
                    kit::section_label(ui, "BY MONTH");
                    ui.add_space(space::S);
                    kit::card(ui, |ui| {
                        let most = months.into_iter().max().unwrap_or(0);
                        for (name, minutes) in MONTHS.iter().zip(months).filter(|(_, m)| *m > 0) {
                            row(ui, name, minutes, most);
                        }
                    });
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::year::Event;

    #[test]
    fn grows_with_the_window_and_never_shrinks() {
        assert_eq!(scale(600.0, 600.0), 1.0);
        // A wide, low window grows by its height.
        assert_eq!(scale(3000.0, 700.0), 1.0);
        assert_eq!(scale(3000.0, 1400.0), 1.7);
    }

    #[test]
    fn fits_every_window() {
        let mut settings = SettingsStore::open(None).0;
        let mut year = Year::default();
        for (i, name) in ["Minecraft", "The Elder Scrolls V: Skyrim Special Edition - Anniversary Upgrade", "Balatro"].into_iter().cycle().take(24).enumerate() {
            let day = format!("2027-{:02}-02", i % 12 + 1);
            assert!(year.apply(&day, &Event::Game { name: format!("{name} {}", i / 3) }));
        }
        // Read "in an hour": the made-up year is not read over.
        let now = year::year_of(&services::local_date()).unwrap_or(0);
        let read = Some((Instant::now() + Duration::from_secs(3600), year::who(settings.get()), now));
        let mut page = HoursPage { read, years: vec![now, now - 1, now - 2], year: Some(year), ..HoursPage::default() };
        crate::shell::sizes::fits("Game hours", |ui| show(ui, &mut page, &mut settings));
    }

    #[test]
    fn adds_up_games_and_months() {
        let mut year = Year::default();
        for (day, name) in [("2027-01-02", "A"), ("2027-03-02", "B"), ("2027-03-03", "B")] {
            assert!(year.apply(day, &Event::Game { name: name.into() }));
        }
        let (games, months) = tally(&year);
        assert_eq!(games, [("B", 2), ("A", 1)]);
        assert_eq!(months[..3], [1, 0, 2]);
        assert_eq!([time(48), time(120), time(725)], ["48 min", "2 h", "12 h 5 min"]);
    }
}
