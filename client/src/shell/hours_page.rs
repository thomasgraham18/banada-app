//! "Game hours": how long each game was played on this PC, by year, from the
//! year's file (`services::year`). Nothing here leaves the PC.

use std::time::{Duration, Instant};

use banada_ui::{
    self as kit, fit, mono_bold,
    pieces::{self, Plan, Size},
    plural,
    sticker::{self, Sticker},
    text, text_strong,
};
use eframe::egui::{self, pos2, vec2, Align2, RichText};

use super::{page_frame, pc_tools, Nav, Page};
use crate::services::{
    self,
    settings::SettingsStore,
    year::{self, Year},
};

/// The file is read again this often while the page is open.
const READ_AGAIN: Duration = Duration::from_secs(5);
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Default)]
pub struct HoursPage {
    /// The year picked; `None`: this one.
    picked: Option<u16>,
    read: Option<(Instant, String, u16)>,
    years: Vec<u16>,
    year: Option<Year>,
    /// The month clicked: "By game" shows its games.
    month: Option<usize>,
}

impl HoursPage {
    fn read(&mut self, who: &str) {
        let today = services::local_date();
        let now = year::year_of(&today).unwrap_or(0);
        let want = self.picked.unwrap_or(now);
        if self
            .read
            .as_ref()
            .is_some_and(|(at, w, y)| at.elapsed() < READ_AGAIN && w == who && *y == want)
        {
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

/// The big number: from a hundred hours on, the minutes are left out.
fn total(minutes: u32) -> String {
    match minutes / 60 {
        h @ 100.. => format!("{h} h"),
        _ => time(minutes),
    }
}

/// A month's number over its bar: whole hours, or minutes under one.
fn short(minutes: u32) -> String {
    match minutes {
        0 => String::new(),
        m @ 1..60 => format!("{m}m"),
        m => (m / 60).to_string(),
    }
}

/// The games of `month` (or of the whole year) with the most time first, and
/// each month's total.
fn tally(year: &Year, month: Option<usize>) -> (Vec<(&str, u32)>, [u32; 12]) {
    let mut games: Vec<(&str, u32)> = year
        .games
        .iter()
        .map(|(name, m)| {
            (
                name.as_str(),
                month.map_or_else(|| year::total(m), |i| m[i]),
            )
        })
        .filter(|g| g.1 > 0)
        .collect();
    games.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let months = std::array::from_fn(|i| {
        year.games
            .values()
            .fold(0u32, |sum, m| sum.saturating_add(m[i]))
    });
    (games, months)
}

/// What the switch says under its title, and on hover.
const WORDS: &str = "Steam, Epic, Minecraft and full-screen games. The hours stay on this PC.";
const TIP: &str = "Steam and Epic games, Minecraft, and games Windows knows about while they fill the screen. Counted \
                   while Banada is running, also by the clock.";

/// `bar`: the PC tools' bar at the top (the simple Banada has its own), and
/// WinUtil's page there where there is one.
pub fn show(
    ui: &mut egui::Ui,
    page: &mut HoursPage,
    settings: &mut SettingsStore,
    bar: bool,
    winutil: Option<Page>,
) -> Option<Nav> {
    page.read(&year::who(settings.get()));
    let shown = page.read.as_ref().map_or(0, |r| r.2);
    // New minutes show without a touch.
    ui.ctx().request_repaint_after(READ_AGAIN);
    egui::CentralPanel::default()
        .frame(page_frame())
        .show(ui, |ui| {
            pieces::page(ui, "hours", |ui, size| {
                let mut nav = None;
                if bar {
                    pieces::top(
                        ui,
                        size,
                        |ui| nav = pc_tools::bar(ui, size, Page::Hours, winutil),
                        |_| {},
                    );
                }
                body(ui, size, page, settings, shown);
                nav
            })
        })
        .inner
}

/// Under the bar: the year's two columns, or what says there is nothing yet.
fn body(
    ui: &mut egui::Ui,
    size: Size,
    page: &mut HoursPage,
    settings: &mut SettingsStore,
    shown: u16,
) {
    let on = !settings.get().skip_game_hours;
    let month = page.month;
    let year = page.year.take();
    let (games, months) = year.as_ref().map(|y| tally(y, month)).unwrap_or_default();
    let mut picked = None;
    // The other years, the newest first; only when there is another.
    let mut years = page.years.clone();
    if !years.contains(&shown) {
        years.push(shown);
    }
    years.sort_unstable_by(|a, b| b.cmp(a));
    let years = (page.years.len() > 1).then_some(years);
    if months.iter().all(|&m| m == 0) {
        pieces::middle(ui, size, "nothing", 620.0, |ui| {
            let (what, title, words) = if on {
                (Sticker::TrophyCupGold, "Nothing yet", "Play something and it shows up here. Steam, Epic, Minecraft and full-screen games all count.")
            } else {
                (
                    Sticker::IglooAsleep,
                    "Counting is off",
                    "Turn it on and Banada counts from now on.",
                )
            };
            pieces::nothing(ui, size, what, title, words);
            ui.vertical_centered(|ui| {
                ui.add_space(size.px(8.0));
                if let Some(years) = &years {
                    picked = year_choice(ui, size, years, shown);
                }
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width().min(size.px(420.0)), 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        switch(ui, size, settings);
                    },
                );
            });
        });
    } else {
        let plan = Plan {
            usual: &[1.35, 1.0],
            vast: &[1.5, 1.0],
            narrow: &[&[(0, 1.0), (1, 1.0)]],
        };
        pieces::columns(ui, size, "hours", &plan, |ui, column| {
            if column == 0 {
                let minutes = month.map_or_else(
                    || months.iter().fold(0u32, |sum, m| sum.saturating_add(*m)),
                    |i| months[i],
                );
                let when = month.map_or_else(
                    || format!("in {shown}"),
                    |i| format!("in {} {shown}", MONTHS[i]),
                );
                let words = format!("{when}, {}", plural(games.len(), "game"));
                picked = summary(ui, size, minutes, &words, years.as_deref(), shown);
                pieces::gap(ui, size);
                by_month(ui, size, &months, &mut page.month);
                pieces::gap(ui, size);
                ui.scope(|ui| {
                    ui.set_max_width(ui.available_width().min(size.px(420.0)));
                    switch(ui, size, settings);
                });
            } else {
                by_game(ui, size, &games);
            }
        });
    }
    page.year = year;
    if let Some(year) = picked {
        (page.picked, page.month) = (Some(year), None);
        ui.ctx().request_repaint();
    }
    if page.month != month {
        ui.ctx().request_repaint();
    }
}

fn switch(ui: &mut egui::Ui, size: Size, settings: &mut SettingsStore) {
    let on = !settings.get().skip_game_hours;
    if pieces::switch(ui, size, on, "Count my game hours", WORDS, true, TIP, false) {
        settings.update(|s| s.skip_game_hours = on);
    }
}

fn year_choice(ui: &mut egui::Ui, size: Size, years: &[u16], shown: u16) -> Option<u16> {
    let names: Vec<String> = years.iter().map(u16::to_string).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let chosen = years.iter().position(|&y| y == shown).unwrap_or(usize::MAX);
    pieces::choice(ui, size, &names, chosen).map(|i| years[i])
}

/// The hours in big, what they are of, and at the right the years.
fn summary(
    ui: &mut egui::Ui,
    size: Size,
    minutes: u32,
    words: &str,
    years: Option<&[u16]>,
    shown: u16,
) -> Option<u16> {
    let width = ui.available_width();
    let units = if size.narrow() { 56.0 } else { 76.0 };
    let big = fit::line(
        ui.painter(),
        width,
        fit::LEAST_TEXT,
        size.font(text_strong, units),
        0.0,
        kit::accent(),
        &total(minutes),
    );
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        let left = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = size.px(8.0);
                let (rect, response) = ui
                    .allocate_exact_size(vec2(big.size().x, size.px(units)), egui::Sense::hover());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, total(minutes))
                });
                let at = pos2(rect.left(), rect.center().y - big.size().y / 2.0);
                kit::paint::text_halo(
                    ui.painter(),
                    at,
                    &big,
                    kit::accent().gamma_multiply(0.6),
                    1.0,
                );
                ui.painter().galley(at, big.clone(), kit::accent());
                ui.add(
                    egui::Label::new(
                        RichText::new(words)
                            .font(size.font(text, 20.0))
                            .color(kit::pal::muted()),
                    )
                    .extend(),
                );
            })
            .response
            .rect;
        if let Some(years) = years {
            // At the far end, level with the foot of the words.
            let id = ui.scope_id().with("years");
            let last: egui::Vec2 = ui.data(|d| d.get_temp(id)).unwrap_or_default();
            let beside = left.width() + size.px(14.0) + last.x <= width;
            let at = if beside {
                pos2(left.left() + width - last.x, left.bottom() - last.y)
            } else {
                pos2(left.left(), left.bottom() + size.px(8.0))
            };
            let room = egui::Rect::from_min_size(at, vec2(width, size.px(42.0)));
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(room)
                    .layout(egui::Layout::left_to_right(egui::Align::Min)),
            );
            picked = year_choice(&mut child, size, years, shown);
            let taken = child.min_rect();
            if !beside {
                ui.allocate_rect(taken, egui::Sense::hover());
            }
            if (taken.size() - last).length() > 0.5 {
                ui.data_mut(|d| d.insert_temp(id, taken.size()));
                ui.ctx().request_discard("the years changed size");
                ui.ctx().request_repaint();
            }
        }
    });
    picked
}

/// Twelve outlined bars on a lit line; a click picks a month.
fn by_month(ui: &mut egui::Ui, size: Size, months: &[u32; 12], picked: &mut Option<usize>) {
    let year = pieces::head(ui, size, "By month", |ui| {
        if picked.is_some() {
            pieces::link("Show the whole year").show(ui, size)
        } else {
            pieces::muted(ui, size, "Click a month to see its games");
            false
        }
    });
    if year {
        *picked = None;
    }
    ui.add_space(size.px(14.0));
    let width = ui.available_width();
    let gap = size
        .px(if size.narrow() { 6.0 } else { 10.0 })
        .min(width / 60.0);
    let each = (width - 11.0 * gap) / 12.0;
    let high = size.px(if size.narrow() { 170.0 } else { 250.0 });
    let (rect, whole) = ui.allocate_exact_size(vec2(width, high), egui::Sense::hover());
    let most = months.iter().copied().max().unwrap_or(0).max(1);
    let number = size.font(mono_bold, if size.narrow() { 14.0 } else { 15.5 });
    for (i, &minutes) in months.iter().enumerate() {
        let column = egui::Rect::from_min_size(
            pos2(rect.left() + i as f32 * (each + gap), rect.top()),
            vec2(each, high),
        );
        let response = ui.interact(column, whole.id.with(i), egui::Sense::click());
        let chosen = *picked == Some(i);
        let name = format!("{}, {}", MONTHS[i], time(minutes));
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, &name));
        let painter = ui.painter();
        let hot = chosen || response.hovered();
        let tall = minutes as f32 / most as f32 * 0.82 * high;
        let top = column.bottom() - tall;
        if minutes > 0 {
            let bar = egui::Rect::from_min_max(pos2(column.left(), top), column.right_bottom());
            let color = if hot {
                kit::pal::coral()
            } else {
                kit::accent()
            };
            let glow = kit::look().glow;
            if glow > 0.0 {
                let radius = size.px(9.0);
                if hot {
                    fit::soft(
                        painter,
                        bar,
                        radius,
                        color.gamma_multiply(0.55 * glow),
                        size.px(16.0),
                        false,
                    );
                }
                let strength = if hot { 0.4 } else { 0.35 };
                fit::soft(
                    painter,
                    bar,
                    radius,
                    color.gamma_multiply(strength * glow),
                    size.px(if hot { 18.0 } else { 14.0 }),
                    true,
                );
            }
            outline(
                painter,
                bar,
                size.px(9.0),
                egui::Stroke::new(size.px(2.0).max(1.0), color),
            );
        }
        if minutes > 0 {
            let color = if hot {
                kit::pal::text()
            } else {
                kit::pal::muted()
            };
            let words = fit::line(
                painter,
                each + gap,
                fit::LEAST_TEXT,
                number.clone(),
                0.0,
                color,
                &short(minutes),
            );
            painter.galley(
                pos2(
                    column.center().x - words.size().x / 2.0,
                    top - size.px(6.0) - words.size().y,
                ),
                words,
                color,
            );
        }
        if response.has_focus() {
            painter.rect_stroke(
                column,
                size.px(9.0),
                egui::Stroke::new(size.px(3.0).max(1.5), kit::pal::text()),
                egui::StrokeKind::Outside,
            );
        }
        let response = response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(name);
        if response.clicked() {
            *picked = if chosen { None } else { Some(i) };
        }
    }
    ui.add_space(-ui.spacing().item_spacing.y);
    pieces::shelf(ui, size);
    ui.add_space(size.px(10.0) - ui.spacing().item_spacing.y);
    let (names, _) = ui.allocate_exact_size(vec2(width, size.px(24.0)), egui::Sense::hover());
    for (i, name) in MONTHS.iter().enumerate() {
        let x = names.left() + i as f32 * (each + gap) + each / 2.0;
        let color = if *picked == Some(i) {
            kit::pal::text()
        } else {
            kit::pal::muted()
        };
        pieces::line(
            ui.painter(),
            size,
            pos2(x, names.center().y),
            Align2::CENTER_CENTER,
            text,
            17.0,
            color,
            each + gap - 1.0,
            name,
        );
    }
}

/// The sides and round top of a month's bar.
fn outline(painter: &egui::Painter, bar: egui::Rect, radius: f32, stroke: egui::Stroke) {
    let r = radius.min(bar.width() / 2.0).min(bar.height());
    let bar = bar.shrink2(vec2(stroke.width / 2.0, 0.0));
    let corner = |x: f32, from: f32| {
        (0..=8).map(move |i| {
            let a = (from + i as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            pos2(x, bar.top() + r) + egui::Vec2::angled(a) * r
        })
    };
    let mut points = vec![bar.left_bottom()];
    points.extend(corner(bar.left() + r, 2.0));
    points.extend(corner(bar.right() - r, 3.0));
    points.push(bar.right_bottom());
    painter.add(egui::Shape::line(points, stroke));
}

/// Each game's name, time and a line as long as its share of the longest.
fn by_game(ui: &mut egui::Ui, size: Size, games: &[(&str, u32)]) {
    pieces::label(ui, size, "By game");
    let most = games.first().map_or(1, |g| g.1).max(1);
    for (i, &(name, minutes)) in games.iter().enumerate() {
        ui.add_space(size.px(if i == 0 { 11.0 } else { 21.0 }));
        ui.horizontal(|ui| {
            // The time first, so a long name is cut short and never the time.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(time(minutes)).color(kit::pal::muted()));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if i == 0 {
                        ui.spacing_mut().item_spacing.x = size.px(6.0);
                        let (rect, _) = ui.allocate_exact_size(
                            size.fit(egui::Pos2::ZERO).vec(26.0, 24.0),
                            egui::Sense::hover(),
                        );
                        sticker::paint_in(
                            ui.painter(),
                            sticker::fitted(rect, Sticker::TrophyCupGold, 0.5),
                            Sticker::TrophyCupGold,
                            Default::default(),
                        );
                    }
                    ui.add(
                        egui::Label::new(
                            RichText::new(name)
                                .font(size.font(text_strong, 18.0))
                                .color(kit::pal::text()),
                        )
                        .truncate(),
                    );
                });
            });
        });
        ui.add_space(size.px(8.0) - ui.spacing().item_spacing.y);
        let color = if i == 0 {
            kit::pal::coral()
        } else {
            kit::accent()
        };
        pieces::bar(ui, size, minutes as f32 / most as f32, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::year::Event;

    #[test]
    fn fits_every_window() {
        let mut settings = SettingsStore::open(None).0;
        let mut year = Year::default();
        for (i, name) in [
            "Minecraft",
            "The Elder Scrolls V: Skyrim Special Edition - Anniversary Upgrade",
            "Balatro",
        ]
        .into_iter()
        .cycle()
        .take(24)
        .enumerate()
        {
            let day = format!("2027-{:02}-02", i % 12 + 1);
            assert!(year.apply(
                &day,
                &Event::Game {
                    name: format!("{name} {}", i / 3)
                }
            ));
        }
        // Read "in an hour": the made-up year is not read over.
        let now = year::year_of(&services::local_date()).unwrap_or(0);
        let read = Some((
            Instant::now() + Duration::from_secs(3600),
            year::who(settings.get()),
            now,
        ));
        let mut page = HoursPage {
            read,
            years: vec![now, now - 1, now - 2],
            year: Some(year),
            ..HoursPage::default()
        };
        let winutil = Some(Page::Feature(0));
        for month in [None, Some(2)] {
            page.month = month;
            crate::shell::sizes::fits("Game hours", |ui| {
                show(ui, &mut page, &mut settings, true, winutil);
            });
        }
        page.year = None;
        for off in [false, true] {
            settings.update(|s| s.skip_game_hours = off);
            crate::shell::sizes::fits("Game hours, nothing yet", |ui| {
                show(ui, &mut page, &mut settings, true, winutil);
            });
        }
    }

    #[test]
    fn adds_up_games_and_months() {
        let mut year = Year::default();
        for (day, name) in [
            ("2027-01-02", "A"),
            ("2027-03-02", "B"),
            ("2027-03-03", "B"),
        ] {
            assert!(year.apply(day, &Event::Game { name: name.into() }));
        }
        let (games, months) = tally(&year, None);
        assert_eq!(games, [("B", 2), ("A", 1)]);
        assert_eq!(tally(&year, Some(0)).0, [("A", 1)]);
        assert_eq!(months[..3], [1, 0, 2]);
        assert_eq!(
            [time(48), time(120), time(725)],
            ["48 min", "2 h", "12 h 5 min"]
        );
        assert_eq!([total(725), total(9912)], ["12 h 5 min", "165 h"]);
        assert_eq!([short(0), short(48), short(725)], ["", "48m", "12"]);
    }
}
