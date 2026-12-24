//! Game Night in the game room: calling it (seven day chips and a time), and
//! once one is called the table the buddies sit round, the vote and the seats.
//! What happens is the site's (`NightState`); this draws it and says what the
//! player pressed.

use std::collections::BTreeSet;

use banada_core::{
    buddy::Friend,
    gamenight::{NightAsk, NightState, NightView, Phase, Rsvp, AHEAD_DAYS, NOTICE_SECS, ROUNDS},
    gamenight_result::NightGame,
    rooms::KINDS,
};
use banada_ui::{
    self as kit,
    fit::{Button, Fit, Part},
    mono_bold, text,
};
use eframe::egui::{self, Align, Color32, CursorIcon, Sense, Stroke, StrokeKind};

use super::{super::look_of, seats};
use crate::shell::games::Desk;

const DAY: u64 = 86_400;

/// What the night's part asks of the room.
pub enum Press {
    Ask(NightAsk),
    /// Off to the voted game's table.
    Play(NightGame),
}

/// The hour being picked for a night not yet called.
pub struct Picking {
    day: u64,
    /// Half hours since midnight.
    slot: u64,
    /// The week of day chips on screen: 0 or 1.
    week: u64,
}

impl Default for Picking {
    fn default() -> Self {
        // Tonight at eight.
        Picking {
            day: 0,
            slot: 40,
            week: 0,
        }
    }
}

pub fn name_of(game: NightGame) -> &'static str {
    match game {
        NightGame::Holdem => "Igloo Hold'em",
        NightGame::Igloo21 => "Igloo 21",
        other => banada_core::rooms::kind(other).map_or("Another game", |k| k.name),
    }
}

/// The games that can be ticked: the two card tables and the room's. A night's
/// Igloo 21 is the ordinary table, not the room's game for the pot.
fn votable() -> Vec<NightGame> {
    let tables = [NightGame::Holdem, NightGame::Igloo21];
    tables
        .into_iter()
        .chain(
            KINDS
                .iter()
                .map(|k| k.game)
                .filter(|g| !tables.contains(g) && look_of(*g).is_some()),
        )
        .collect()
}

/// Local midnight today, for `now`.
fn midnight(now: u64) -> u64 {
    let (.., hour, minute) = mccp_core::time::local(now);
    // A test clock starts near 0, where this time zone's hour is more than has passed.
    now.saturating_sub(hour * 3600 + minute * 60 + now % 60)
}

/// "Today 20:00", "Fri 3 Jan 20:00".
pub fn when(at: u64, now: u64) -> String {
    let (_, month, day, hour, minute) = mccp_core::time::local(at);
    let days = midnight(at).saturating_sub(midnight(now)) / DAY;
    let date = match days {
        0 => "Today".to_owned(),
        1 => "Tomorrow".to_owned(),
        _ => {
            let week = &weekday(at)[..3];
            let month = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ][(month.clamp(1, 12) - 1) as usize];
            format!("{week} {day} {month}")
        }
    };
    format!("{date} {hour:02}:{minute:02}")
}

/// "Saturday", for the local day `at` falls on.
fn weekday(at: u64) -> &'static str {
    [
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
    ][((midnight(at) + DAY / 2) / DAY % 7) as usize]
}

fn until(secs: u64) -> String {
    match () {
        _ if secs >= DAY => format!("{} days", secs / DAY),
        _ if secs >= 3600 => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
        _ => format!("{} min", secs.div_ceil(60)),
    }
}

/// Where the night's part is drawn: the column at `fit`'s (0, y), `width`
/// units wide.
pub struct Column {
    pub fit: Fit,
    pub y: f32,
    pub width: f32,
}

/// The night's part. Returns what was pressed and where it ends (units).
pub fn show(
    ui: &mut egui::Ui,
    at: &Column,
    state: &NightState,
    picking: &mut Picking,
    hidden: &BTreeSet<NightGame>,
    desk: &Desk,
    friends: &[Friend],
) -> (Option<Press>, f32) {
    let (fit, y) = (at.fit, at.y);
    let size = 56.0;
    let title = fit.title(
        ui.painter(),
        4.0,
        y + size / 2.0,
        Align::Min,
        size,
        at.width,
        "Game night",
    );
    let about = "Pick an evening. Everyone's buddies pull up a chair, you vote on the game, and the winner's wears the Night Crown.";
    ui.interact(title, ui.scope_id().with("night-title"), Sense::hover())
        .on_hover_text(about);
    let mut press = None;
    // The script's last letter leans out past its box.
    let title_end = (title.right() - fit.origin.x) / fit.k + 14.0;
    let end = match &state.night {
        None => call(ui, at, state, title_end, picking, &mut press),
        Some(night) => table(ui, at, state, night, hidden, desk, friends, &mut press),
    };
    (press, end)
}

/// A button of the night's: outlined, never the page's lit one.
fn button(
    ui: &mut egui::Ui,
    fit: Fit,
    rect: egui::Rect,
    name: &str,
    words: &str,
    color: Color32,
    enabled: bool,
) -> bool {
    let parts = [Part::Words(words)];
    let look = Button {
        size: 18.0,
        enabled,
        ..Button::outline(name, &parts, color)
    };
    fit.button(ui, rect, &look).clicked()
}

fn call(
    ui: &mut egui::Ui,
    at: &Column,
    state: &NightState,
    title_end: f32,
    picking: &mut Picking,
    press: &mut Option<Press>,
) -> f32 {
    let (fit, y, width) = (at.fit, at.y, at.width);
    let painter = ui.painter().clone();
    // The first half hour far enough ahead.
    let start = midnight(state.now);
    let first = (state.now + NOTICE_SECS - start).div_ceil(1800);
    if picking.day == 0 {
        picking.slot = picking.slot.max(first);
    }
    if picking.slot > 47 {
        (picking.day, picking.slot) = (1, 40);
    }
    // Arrows to the other week, and left of them what happens next.
    let weeks = AHEAD_DAYS.div_ceil(7);
    for (i, (words, name, step)) in [("<", "Earlier days", -1i64), (">", "Later days", 1)]
        .into_iter()
        .enumerate()
    {
        let to = picking.week.checked_add_signed(step).filter(|w| *w < weeks);
        let rect = fit.rect(width - 96.0 + i as f32 * 52.0, y + 16.0, 44.0, 44.0);
        if button(ui, fit, rect, name, words, kit::pal::muted(), to.is_some()) {
            picking.week = to.unwrap_or(picking.week);
        }
    }
    beside_title(
        &painter,
        fit,
        title_end + 20.0,
        width - 112.0,
        y + 40.0,
        state.won,
    );

    let gap = (width / 70.0).clamp(5.0, 10.0);
    let wide = (width - 6.0 * gap) / 7.0;
    for i in 0..7 {
        let day = picking.week * 7 + i;
        if day >= AHEAD_DAYS {
            break;
        }
        let on_day = start + day * DAY + DAY / 2;
        let (week, number) = (weekday(on_day), mccp_core::time::local(on_day).2);
        let rect = fit.rect(i as f32 * (wide + gap), y + 90.0, wide, 78.0);
        // Today can't be called any more late at night.
        let can = day > 0 || first <= 47;
        let on = picking.day == day;
        let response = ui.interact(
            rect,
            ui.scope_id().with(("night-day", day)),
            if can { Sense::click() } else { Sense::hover() },
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, can, on, format!("{week} {number}"))
        });
        let painter = ui.painter();
        let (fill, ink, small) = match on {
            true => (kit::accent(), kit::pal::on_fill(), kit::pal::on_fill()),
            false => (kit::look().ground, kit::pal::text(), kit::pal::muted()),
        };
        if on {
            fit.card(painter, rect, 14.0, 1.5, kit::accent(), 1.0);
        }
        painter.rect_filled(rect, fit.len(14.0), fill);
        if !on {
            let line = if can && response.hovered() {
                kit::accent()
            } else {
                kit::look().line
            };
            painter.rect_stroke(
                rect,
                fit.len(14.0),
                Stroke::new(fit.len(1.5).max(1.0), line),
                StrokeKind::Inside,
            );
        }
        let middle = i as f32 * (wide + gap) + wide / 2.0;
        let fade = if can { 1.0 } else { 0.35 };
        fit.words(
            painter,
            middle,
            y + 116.0,
            Align::Center,
            mono_bold,
            14.0,
            0.08,
            small.gamma_multiply(fade),
            wide - 6.0,
            &week[..3].to_uppercase(),
        );
        fit.words(
            painter,
            middle,
            y + 144.0,
            Align::Center,
            mono_bold,
            24.0,
            0.0,
            ink.gamma_multiply(fade),
            wide - 6.0,
            &number.to_string(),
        );
        if can && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            picking.day = day;
        }
    }

    // The time, in half hours.
    let time = (width * 0.44).clamp(180.0, 270.0);
    let row = y + 184.0;
    painter.rect_stroke(
        fit.rect(0.0, row, time, 66.0),
        fit.len(14.0),
        Stroke::new(fit.len(1.5).max(1.0), kit::look().line),
        StrokeKind::Inside,
    );
    for (x, words, name, to) in [
        (8.0, "\u{2013}", "Earlier time", picking.slot.checked_sub(1)),
        (
            time - 56.0,
            "+",
            "Later time",
            Some(picking.slot + 1).filter(|s| *s <= 47),
        ),
    ] {
        let rect = fit.rect(x, row + 9.0, 48.0, 48.0);
        let response = ui.interact(
            rect,
            ui.scope_id().with(("night-time", name)),
            Sense::click(),
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, to.is_some(), name));
        let color = match () {
            _ if to.is_none() => kit::pal::muted().gamma_multiply(0.35),
            _ if response.hovered() => kit::accent(),
            _ => kit::pal::muted(),
        };
        fit.text(
            ui.painter(),
            x + 24.0,
            row + 33.0,
            Align::Center,
            mono_bold,
            27.0,
            color,
            words,
        );
        if let Some(to) = to {
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                picking.slot = to;
            }
        }
    }
    let when_at = start + picking.day * DAY + picking.slot * 1800;
    let (.., hour, minute) = mccp_core::time::local(when_at);
    fit.text(
        &painter,
        time / 2.0,
        row + 33.0,
        Align::Center,
        mono_bold,
        27.0,
        kit::pal::text(),
        &format!("{hour:02}:{minute:02}"),
    );
    let rect = fit.rect(time + 14.0, row, width - time - 14.0, 66.0);
    if button(
        ui,
        fit,
        rect,
        "Call a night",
        "Call a night",
        kit::accent(),
        when_at >= state.now + NOTICE_SECS,
    ) {
        *press = Some(Press::Ask(NightAsk::Call { at: when_at }));
    }
    row + 66.0
}

/// One line right of the title, ending at `right`: the longest wording that
/// fits there, else none.
fn beside_title(painter: &egui::Painter, fit: Fit, left: f32, right: f32, y: f32, won: u32) {
    let won = (won > 0).then(|| format!("You've won {won}."));
    let lead = won.as_ref().map_or_else(String::new, |w| format!("{w} "));
    let wordings = [
        format!("{lead}Pick an evening, then everyone votes"),
        format!("{lead}Pick an evening"),
    ]
    .into_iter()
    .chain(won);
    let room = fit.len(right - left);
    let wide = |words: &String| {
        painter
            .layout_no_wrap(words.clone(), fit.font(text, 18.0), kit::pal::muted())
            .size()
            .x
    };
    if let Some(words) = wordings.into_iter().find(|w| wide(w) <= room) {
        fit.text(
            painter,
            right,
            y,
            Align::Max,
            text,
            18.0,
            kit::pal::muted(),
            &words,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn table(
    ui: &mut egui::Ui,
    at: &Column,
    state: &NightState,
    night: &NightView,
    hidden: &BTreeSet<NightGame>,
    desk: &Desk,
    friends: &[Friend],
    press: &mut Option<Press>,
) -> f32 {
    let (fit, width) = (at.fit, at.width);
    let painter = ui.painter().clone();
    let me = night.guest(&state.you);
    let line = match night.phase {
        Phase::Planned => format!(
            "{}. In {}.",
            when(night.at, state.now),
            until(night.at.saturating_sub(state.now))
        ),
        Phase::Doors => "Take your seats.".to_owned(),
        Phase::Playing => match night.chosen() {
            Some(NightGame::Igloo21) => format!("Igloo 21, round {} / {ROUNDS}.", night.round),
            Some(game) => format!("Now playing: {}.", name_of(game)),
            None => "Now playing.".to_owned(),
        },
    };
    let mut y = at.y + 84.0;
    fit.words(
        &painter,
        4.0,
        y,
        Align::Min,
        mono_bold,
        19.0,
        0.04,
        kit::pal::amber(),
        width,
        &line,
    );
    y += 18.0;
    seats::show(ui, fit, y, width, state, night, desk, friends);
    y += seats::TALL;

    // The vote, until it closes.
    if night.phase != Phase::Playing {
        let mine = me.map(|g| g.votes.clone()).unwrap_or_default();
        fit.text(
            &painter,
            0.0,
            y + 12.0,
            Align::Min,
            text,
            17.0,
            kit::pal::muted(),
            "What would you play? Tick all of them.",
        );
        y += 28.0;
        let mut x = 0.0;
        for game in votable().into_iter().filter(|g| !hidden.contains(g)) {
            let count = night
                .guests
                .iter()
                .filter(|g| g.votes.contains(&game))
                .count();
            let on = mine.contains(&game);
            let label = if count == 0 {
                name_of(game).to_owned()
            } else {
                format!("{}  {count}", name_of(game))
            };
            let galley =
                painter.layout_no_wrap(label.clone(), fit.font(text, 17.0), kit::pal::text());
            let wide = galley.size().x / fit.k + 28.0;
            if x > 0.0 && x + wide > width {
                (x, y) = (0.0, y + 42.0);
            }
            let rect = fit.rect(x, y, wide, 36.0);
            let response = ui.interact(
                rect,
                ui.scope_id().with(("night-vote", label.as_str())),
                Sense::click(),
            );
            response
                .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
            let color = if on { kit::accent() } else { kit::look().line };
            let painter = ui.painter();
            if on || response.hovered() {
                painter.rect_filled(rect, fit.len(20.0), kit::accent().gamma_multiply(0.14));
            }
            painter.rect_stroke(
                rect,
                fit.len(20.0),
                Stroke::new(fit.len(1.5).max(1.0), color),
                StrokeKind::Inside,
            );
            painter.galley(
                rect.center() - galley.size() / 2.0,
                galley,
                kit::pal::text(),
            );
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                let mut games = mine.clone();
                games.retain(|&g| g != game);
                if !on {
                    games.push(game);
                }
                *press = Some(Press::Ask(NightAsk::Vote { games }));
            }
            x += wide + 8.0;
        }
        y += 46.0;
    }

    match night.phase {
        Phase::Planned => {
            let answers = [Rsvp::In, Rsvp::Maybe, Rsvp::Cant];
            let chosen = me
                .and_then(|g| g.rsvp)
                .and_then(|r| answers.iter().position(|a| *a == r))
                .unwrap_or(usize::MAX);
            let off = night.caller == state.you;
            // In a narrow column the answers need most of the line.
            let (word, wide) = if width < 480.0 {
                ("Call off", 128.0)
            } else {
                ("Call it off", 200.0)
            };
            let tabs = if off { width - wide - 14.0 } else { width };
            if let Some(i) = fit.segmented(
                ui,
                fit.rect(0.0, y, tabs, 56.0),
                &["I'm in", "Maybe", "Can't"],
                chosen,
            ) {
                *press = Some(Press::Ask(NightAsk::Rsvp { answer: answers[i] }));
            }
            if off
                && button(
                    ui,
                    fit,
                    fit.rect(width - wide, y, wide, 56.0),
                    "Call it off",
                    word,
                    kit::pal::muted(),
                    true,
                )
            {
                *press = Some(Press::Ask(NightAsk::CallOff));
            }
        }
        Phase::Doors => {
            if me.is_some_and(|g| g.seated) {
                fit.words(
                    &painter,
                    0.0,
                    y + 28.0,
                    Align::Min,
                    text,
                    19.0,
                    0.0,
                    kit::pal::text(),
                    width,
                    "You're at the table. Waiting for the others.",
                );
            } else if button(
                ui,
                fit,
                fit.rect(0.0, y, width, 66.0),
                "Take your seat",
                "Take your seat",
                kit::pal::mint(),
                true,
            ) {
                *press = Some(Press::Ask(NightAsk::Seat));
            }
        }
        Phase::Playing => {
            if let Some(game) = night.chosen() {
                let sit = !me.is_some_and(|g| g.seated);
                let half = (width - 14.0) / 2.0;
                if sit
                    && button(
                        ui,
                        fit,
                        fit.rect(0.0, y, half, 66.0),
                        "Take your seat",
                        "Take your seat",
                        kit::accent(),
                        true,
                    )
                {
                    *press = Some(Press::Ask(NightAsk::Seat));
                }
                let (x, wide) = if sit {
                    (half + 14.0, half)
                } else {
                    (0.0, width)
                };
                if button(
                    ui,
                    fit,
                    fit.rect(x, y, wide, 66.0),
                    "Go to the table",
                    "Go to the table",
                    kit::pal::mint(),
                    true,
                ) {
                    *press = Some(Press::Play(game));
                }
            }
        }
    }
    y + 66.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vote_lists_each_game_once() {
        let games = votable();
        assert!(
            games
                .iter()
                .all(|g| games.iter().filter(|o| *o == g).count() == 1),
            "{games:?}"
        );
    }
}
