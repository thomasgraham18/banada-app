//! Before a game: who is there stands round the table, and in its middle what
//! can be picked, what it costs, this month's winners and the button.

use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Key, Rect, Stroke};

use super::{super::says, keys::key, Input, Lobby, Phase, Pressed, Table, Winner};
use crate::shell::{
    buddy::lineup,
    games::{
        full_table::{ink, labels, places::Places, rack},
        tabletop as tt,
    },
};

/// Solo's choices answer to the number they say.
const COUNTS: [Key; 3] = [Key::Num3, Key::Num4, Key::Num5];

impl Input<'_> {
    /// Before a game with words where your cards would lie: nothing of yours
    /// but your chips is there, and those only once you sit.
    pub(super) fn bare(&self) -> bool {
        match &self.phase {
            Phase::Lobby(l) => !l.about.0.is_empty(),
            // The site's games end without a last look at the chips.
            Phase::Over { .. } => self.view.is_none(),
            Phase::Hand => false,
        }
    }
}

impl Table {
    pub(super) fn lobby(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, lobby: &Lobby) -> Option<Pressed> {
        labels::title(ui, places, lobby.title);
        let under = about(ui, places, lobby.about);
        wins(ui, places, under, lobby.wins);
        let mut pressed = None;
        let counts = input.ask;
        let all = lobby.choices.len();
        for (k, &(words, open)) in lobby.choices.iter().enumerate() {
            let typed = open && counts && COUNTS.get(k).is_some_and(|&c| rack::typed(ui, c));
            if key(ui, places, places.choice_key(k, all), None, words, rack::GREY, (false, k == lobby.chosen, open), "") || typed {
                pressed = Some(Pressed::Choice(k));
            }
        }
        if let Some(words) = lobby.other {
            if key(ui, places, places.lone_key(), None, words, rack::GREY, (false, false, true), "") {
                pressed = Some(Pressed::Other);
            }
        }
        if let Some(go) = &lobby.go {
            let open = go.enabled && !input.covered;
            let hit = if go.space { rack::go(ui, places, go.words, go.under, false, open) } else { rack::coral_at(ui, places, places.coral(), go.words, go.under, open) };
            pressed = hit.then_some(Pressed::Go).or(pressed);
        }
        pressed
    }
}

/// The words under the title. Returns where they end, in units.
fn about(ui: &egui::Ui, places: &Places, (first, more): (&str, &str)) -> f32 {
    let mut y = places.title + places.pick(36.0, 25.0);
    if first.is_empty() {
        return y;
    }
    let wide = places.lobby_wide();
    let mut style = labels::sans(places, places.pick(18.0, 14.0));
    style.font = kit::text_strong(style.font.size);
    let foot = |r: egui::Rect| (r.bottom() - places.rect.top()) / places.s + places.pick(4.0, 3.0);
    let r = tt::paragraph(ui.painter(), places.at(pos2(places.cx, y)), Align2::CENTER_TOP, places.len(wide), 3, first, &style, ink::WARM);
    tt::named(ui, r, first);
    y = foot(r);
    if !more.is_empty() {
        let style = labels::sans(places, places.pick(15.0, 12.5));
        let r = tt::paragraph(ui.painter(), places.at(pos2(places.cx, y)), Align2::CENTER_TOP, places.len(wide), 3, more, &style, ink::TEXT);
        tt::named(ui, r, more);
        y = foot(r);
    }
    y
}

/// This month's winners, best first, as many as there is room for between `top`
/// and the choices.
fn wins(ui: &mut egui::Ui, places: &Places, top: f32, wins: &[Winner]) {
    let (row, head, wide) = (places.pick(24.0, 17.0), places.pick(25.0, 17.0), places.pick(226.0, 144.0));
    // In a tall window the print stands over the keys.
    let tall = places.poker.is_some_and(|p| p.tall);
    let below = if tall { places.print_box().top() } else { places.choice_key(0, 1).top() };
    let (top, foot) = (top + places.pick(12.0, 8.0), below - places.pick(12.0, 8.0));
    let room = ((foot - top - head) / row).floor().max(0.0) as usize;
    if wins.is_empty() || room == 0 {
        return;
    }
    let shown = wins.len().min(room);
    // In the middle of what is left.
    let y = top + (foot - top - head - shown as f32 * row) / 2.0;
    let style = labels::mono(places, places.pick(13.0, 11.5), places.pick(0.1, 0.02), true);
    let r = tt::words(ui.painter(), places.at(pos2(places.cx, y + head * 0.4)), Align2::CENTER_CENTER, places.len(wide), "This month\u{2019}s wins", &style, ink::CYAN);
    tt::named(ui, r, "This month\u{2019}s wins");
    let mut name_style = labels::sans(places, places.pick(15.0, 12.5));
    name_style.font = kit::text_strong(name_style.font.size);
    let score_style = labels::mono(places, places.pick(14.0, 12.0), 0.0, false);
    let (left, right) = (places.cx - wide / 2.0, places.cx + wide / 2.0);
    for (i, Winner { name, score, tusk, card }) in wins.iter().take(shown).enumerate() {
        let mid = y + head + row * (i as f32 + 0.5);
        let a = tt::words(ui.painter(), places.at(pos2(left, mid)), Align2::LEFT_CENTER, places.len(wide * 0.5), &says::clip(name), &name_style, ink::WARM);
        let b = tt::words(ui.painter(), places.at(pos2(right, mid)), Align2::RIGHT_CENTER, places.len(wide * 0.42), score, &score_style, ink::AMBER);
        if *tusk {
            let high = row * 0.8;
            banada_ui::igloo_art::paint_tusk(ui.painter(), pos2(a.right() + places.len(high * 0.8), places.at(pos2(0.0, mid + high * 0.5)).y), places.len(high));
        }
        if i + 1 < shown {
            let line = places.at(pos2(left, mid + row / 2.0)).y;
            ui.painter().hline(places.at(pos2(left, 0.0)).x..=places.at(pos2(right, 0.0)).x, line, Stroke::new(places.len(1.0).max(1.0), Color32::from_rgb(0x2b, 0x3d, 0x74)));
        }
        let holds = if *tusk { ", holds the Lucky Tusk" } else { "" };
        let whole = a.union(b);
        tt::named(ui, whole, &format!("{name}: {score}{holds}"));
        if let Some(key) = card {
            // As high as the row, so it is easy to hit. They may sit here too.
            let hit = Rect::from_center_size(whole.center(), vec2(whole.width(), places.len(row)));
            ui.push_id("wins", |ui| lineup::opens_card(ui, hit, key, name));
        }
    }
}
