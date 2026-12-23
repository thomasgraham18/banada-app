//! Game Night on screen: calling it, the RSVP and vote, and the table the
//! buddies sit round. What happens is the site's (`NightState`); this draws it
//! and says what the player pressed.

use std::collections::BTreeSet;

use banada_core::{
    buddy::Friend,
    gamenight::{NightAsk, NightState, NightView, Phase, Rsvp, AHEAD_DAYS, NOTICE_SECS, ROUNDS},
    gamenight_result::NightGame,
    rooms::KINDS,
};
use banada_ui::{self as kit, buddy as art, buddy::Dressed, space, text, text_strong};
use eframe::egui::{self, pos2, vec2, Align2, Color32, RichText, Sense, Stroke};

use super::{super::Desk, look_of};
use crate::shell::buddy::{self, lineup};

const DAY: u64 = 86_400;

/// What the night's card asks of the room.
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
}

impl Default for Picking {
    fn default() -> Self {
        // Tonight at eight.
        Picking { day: 0, slot: 40 }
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
    tables.into_iter().chain(KINDS.iter().map(|k| k.game).filter(|g| !tables.contains(g) && look_of(*g).is_some())).collect()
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
            let week = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][((midnight(at) + DAY / 2) / DAY % 7) as usize];
            let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(month.clamp(1, 12) - 1) as usize];
            format!("{week} {day} {month}")
        }
    };
    format!("{date} {hour:02}:{minute:02}")
}

fn until(secs: u64) -> String {
    match () {
        _ if secs >= DAY => format!("{} days", secs / DAY),
        _ if secs >= 3600 => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
        _ => format!("{} min", secs.div_ceil(60)),
    }
}

fn stepper(ui: &mut egui::Ui, value: &mut u64, range: std::ops::RangeInclusive<u64>, label: String) {
    if kit::secondary_button(ui, "-", *value > *range.start()) {
        *value -= 1;
    }
    ui.add_sized(vec2(130.0, 24.0), egui::Label::new(RichText::new(label).font(text_strong(15.0))));
    if kit::secondary_button(ui, "+", *value < *range.end()) {
        *value += 1;
    }
}

/// The card at the top of the game room.
pub fn show(ui: &mut egui::Ui, state: &NightState, picking: &mut Picking, hidden: &BTreeSet<NightGame>, desk: &Desk, friends: &[Friend]) -> Option<Press> {
    let mut press = None;
    kit::card(ui, |ui| {
        ui.set_width(ui.available_width());
        match &state.night {
            None => call(ui, state, picking, &mut press),
            Some(night) => table(ui, state, night, hidden, desk, friends, &mut press),
        }
    });
    press
}

fn call(ui: &mut egui::Ui, state: &NightState, picking: &mut Picking, press: &mut Option<Press>) {
    ui.label(RichText::new("Game night").font(text_strong(18.0)).color(kit::pal::amber()));
    let line = match state.won {
        0 => "Pick an evening. Everyone's buddies pull up a chair, you vote on the game, and the winner's wears the Night Crown.".to_owned(),
        n => format!("Pick an evening. You've won {n}."),
    };
    ui.label(RichText::new(line).font(text(13.0)).color(kit::pal::muted()));
    ui.add_space(space::S);
    // The first half hour far enough ahead.
    let start = midnight(state.now);
    let first = (state.now + NOTICE_SECS - start).div_ceil(1800);
    if picking.day == 0 {
        picking.slot = picking.slot.max(first);
    }
    if picking.slot > 47 {
        (picking.day, picking.slot) = (1, 40);
    }
    let at = start + picking.day * DAY + picking.slot * 1800;
    // One under the other: side by side they are wider than the column beside
    // the games, and pushed it off the window.
    let day = when(at, state.now);
    let (day, time) = day.rsplit_once(' ').unwrap_or((&day, ""));
    ui.horizontal(|ui| stepper(ui, &mut picking.day, 0..=AHEAD_DAYS - 1, day.to_owned()));
    ui.horizontal(|ui| stepper(ui, &mut picking.slot, 0..=47, time.to_owned()));
    ui.add_space(space::S);
    if kit::primary_button(ui, "Call a night", at >= state.now + NOTICE_SECS) {
        *press = Some(Press::Ask(NightAsk::Call { at }));
    }
}

fn table(ui: &mut egui::Ui, state: &NightState, night: &NightView, hidden: &BTreeSet<NightGame>, desk: &Desk, friends: &[Friend], press: &mut Option<Press>) {
    let me = night.guest(&state.you);
    let title = match night.phase {
        Phase::Planned => format!("Game night, {}. In {}.", when(night.at, state.now), until(night.at.saturating_sub(state.now))),
        Phase::Doors => "Game night. Take your seats.".to_owned(),
        Phase::Playing => match night.chosen() {
            Some(NightGame::Igloo21) => format!("Game night: Igloo 21, round {} / {ROUNDS}.", night.round),
            Some(game) => format!("Game night: {}.", name_of(game)),
            None => "Game night.".to_owned(),
        },
    };
    ui.label(RichText::new(title).font(text_strong(18.0)).color(kit::pal::amber()));
    ui.add_space(space::S);
    seats(ui, state, night, desk, friends);
    ui.add_space(space::S);

    // The vote, until it closes.
    if night.phase != Phase::Playing {
        let mine = me.map(|g| g.votes.clone()).unwrap_or_default();
        ui.label(RichText::new("What would you play? Tick all of them.").font(text(13.0)).color(kit::pal::muted()));
        ui.horizontal_wrapped(|ui| {
            for game in votable().into_iter().filter(|g| !hidden.contains(g)) {
                let count = night.guests.iter().filter(|g| g.votes.contains(&game)).count();
                let on = mine.contains(&game);
                let label = if count == 0 { name_of(game).to_owned() } else { format!("{}  {count}", name_of(game)) };
                let chip = egui::Button::new(RichText::new(label).font(text(14.0)))
                    .selected(on)
                    .frame_when_inactive(true)
                    .stroke(Stroke::new(1.0, if on { kit::accent() } else { kit::pal::muted() }));
                if ui.add(chip).clicked() {
                    let mut games = mine.clone();
                    games.retain(|&g| g != game);
                    if !on {
                        games.push(game);
                    }
                    *press = Some(Press::Ask(NightAsk::Vote { games }));
                }
            }
        });
        ui.add_space(space::S);
    }

    ui.horizontal(|ui| {
        match night.phase {
            Phase::Planned => {
                let chosen = match me.and_then(|g| g.rsvp) {
                    Some(Rsvp::In) => 0,
                    Some(Rsvp::Maybe) => 1,
                    Some(Rsvp::Cant) => 2,
                    None => usize::MAX,
                };
                if let Some(i) = kit::segmented(ui, ["I'm in", "Maybe", "Can't"], chosen, [kit::accent(); 3], true) {
                    *press = Some(Press::Ask(NightAsk::Rsvp { answer: [Rsvp::In, Rsvp::Maybe, Rsvp::Cant][i] }));
                }
                if night.caller == state.you && kit::secondary_button(ui, "Call it off", true) {
                    *press = Some(Press::Ask(NightAsk::CallOff));
                }
            }
            Phase::Doors => {
                if me.is_some_and(|g| g.seated) {
                    ui.label(RichText::new("You're at the table. Waiting for the others.").font(text(14.0)));
                } else if kit::primary_button(ui, "Take your seat", true) {
                    *press = Some(Press::Ask(NightAsk::Seat));
                }
            }
            Phase::Playing => {
                if let Some(game) = night.chosen() {
                    if !me.is_some_and(|g| g.seated) && kit::secondary_button(ui, "Take your seat", true) {
                        *press = Some(Press::Ask(NightAsk::Seat));
                    }
                    if kit::primary_button(ui, "Go to the table", true) {
                        *press = Some(Press::Play(game));
                    }
                }
            }
        }
    });
}

/// The round table: seated and IN buddies round it, MAYBEs behind, dimmed.
fn seats(ui: &mut egui::Ui, state: &NightState, night: &NightView, desk: &Desk, friends: &[Friend]) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 246.0), Sense::hover());
    let centre = pos2(rect.center().x, rect.top() + 134.0);
    let radius = vec2((width * 0.36).min(270.0), 62.0);
    let painter = ui.painter();
    painter.add(egui::epaint::EllipseShape::stroke(centre, radius * 0.72, Stroke::new(1.5, kit::accent())));
    if let Some(game) = night.chosen() {
        painter.text(centre, Align2::CENTER_CENTER, name_of(game), text_strong(15.0), kit::pal::warm_white());
    }
    let mut guests: Vec<_> = night.guests.iter().filter(|g| g.seated || matches!(g.rsvp, Some(Rsvp::In | Rsvp::Maybe))).collect();
    // The unsure stand at the back.
    guests.sort_by_key(|g| u8::from(!g.seated && g.rsvp == Some(Rsvp::Maybe)));
    let n = guests.len().max(1) as f32;
    let mut placed: Vec<(egui::Pos2, &str, Option<Dressed>, bool)> = guests
        .iter()
        .enumerate()
        .map(|(i, guest)| {
            let you = guest.key == state.you;
            let friend = friends.iter().find(|f| f.key == guest.key);
            let (name, dressed) = match friend {
                _ if you => ("You", Some(desk.dressed())),
                Some(f) => (lineup::owner(f), Some(Dressed::from_card(&f.card))),
                None => ("A friend", None),
            };
            let crowned = state.crown.contains(&guest.key);
            let dressed = dressed.map(|d| Dressed { crown: d.crown || crowned, star: crowned, ..d });
            // Spread round the table, starting at the front.
            let angle = std::f32::consts::TAU * (i as f32 + 0.5) / n;
            let at = centre + vec2(angle.sin() * radius.x, angle.cos() * radius.y);
            let waiting = !guest.seated && (night.phase != Phase::Planned || guest.rsvp == Some(Rsvp::Maybe));
            (at, name, dressed, waiting)
        })
        .collect();
    placed.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    for (at, name, dressed, dim) in placed {
        let alpha = if dim { 0.4 } else { 1.0 };
        if let Some(d) = dressed {
            let size = 76.0 * (0.65 + 0.35 * d.relative_size().min(1.0));
            let foot = buddy::standing(&d, at + vec2(0.0, 24.0), size);
            art::paint_buddy(painter, &d, foot, size, kit::sprite::Pose { alpha, ..Default::default() });
        }
        let color: Color32 = if name == "You" { kit::accent() } else { kit::pal::warm_white() };
        painter.text(at + vec2(0.0, 38.0), Align2::CENTER_CENTER, name, text_strong(12.0), color.gamma_multiply(alpha));
    }
    if night.guests.is_empty() {
        painter.text(centre, Align2::CENTER_CENTER, "Nobody yet", text(13.0), kit::pal::muted());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vote_lists_each_game_once() {
        let games = votable();
        assert!(games.iter().all(|g| games.iter().filter(|o| *o == g).count() == 1), "{games:?}");
    }
}
