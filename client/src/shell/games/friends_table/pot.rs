//! Igloo 21 for the pot at the room's shared table (`rooms::igloo21`): the
//! friends' table's felt and card laying, with everyone's running total in
//! place of bets. No shells pass through here; the room sees to the pot.

use banada_core::{
    hands::Word,
    rooms::igloo21::{Phase as At, View, BET, PICK_SECS, ROUNDS},
};
use serde_json::Value;

use super::*;
use crate::shell::games::room::screens::{Screen, Seated};

/// How long the buttons rest after a pick the site hasn't answered yet.
const SENT_SECS: f64 = 3.0;

#[derive(Default)]
pub struct PotTable {
    cloth: Cloth,
    /// Nobody reacts here; the felt asks all the same.
    reactions: [(u32, f64); SEATS],
    /// The clock as last told, and when: it runs on between answers.
    left: (u64, f64),
    /// The round and beat a pick was sent for, and when.
    sent: Option<(u32, u32, f64)>,
}

/// Half bets as points: "+3", "-1.5", "0".
fn points(halves: i32) -> String {
    let sign = match halves {
        1.. => "+",
        0 => "",
        _ => "-",
    };
    let n = halves.unsigned_abs();
    let half = if n % 2 == 1 { ".5" } else { "" };
    format!("{sign}{}{half}", n / 2)
}

/// The room's view as the friends' table draws one.
fn answer_of(view: &View, table: &Seated) -> Answer {
    // The room can end it early, when only one friend is still in.
    let dealt = !table.over && matches!(view.phase, At::Asking | At::Picking);
    let seats = view
        .seats
        .iter()
        .take(SEATS)
        .enumerate()
        .map(|(i, seat)| Chair {
            key: "seat".into(),
            you: table.your == Some(i),
            hands: seat.hands.clone(),
            asks: seat.asks,
            insured: seat.insured,
            ready: seat.picked,
            away: table.seats.get(i).is_some_and(|s| s.away && !s.buddy),
            // Play chips, so that every move can be paid for. None between
            // rounds, or every seat would be marked ready.
            bet: if dealt { BET } else { 0 },
            fun: true,
            gain: seat.last.map(i64::from),
            ..Chair::default()
        })
        .collect();
    let phase = match view.phase {
        _ if !dealt => Phase::Betting,
        At::Asking => Phase::Asking,
        _ => Phase::Picking,
    };
    Answer {
        word: Word::Ok,
        phase,
        round: u64::from(view.round),
        beat: view.beat,
        me: table.your,
        seats,
        walrus: view.walrus.clone(),
        over: matches!(view.phase, At::Looking | At::Over),
        ..Answer::default()
    }
}

fn says(view: &View, busy: bool) -> String {
    match view.phase {
        _ if busy => "Mind the cold ones.".into(),
        At::Asking => "An ace. Insurance, anyone?".into(),
        At::Picking if view.round == 1 => "Ten rounds, the same bet for all.".into(),
        At::Picking if view.round == ROUNDS => "Last round. Make it count.".into(),
        At::Picking => "All together now. Take your time.".into(),
        At::Looking => match rules::total(&view.walrus).0 {
            n if n > 21 => format!("{n}. My flippers slipped."),
            n => format!("{n} for me."),
        },
        At::Over => "That's ten. Well played.".into(),
    }
}

/// What stands under a seat's cards: what the round brought, or what was added
/// to the bet.
fn added(chair: &Chair, gain: Option<i64>) -> Vec<Part> {
    if let Some(gain) = gain {
        return vec![(points(gain as i32), gain_color(gain), false)];
    }
    let mut parts = Vec::new();
    if chair.hands.iter().any(|h| h.doubled) {
        parts.push(("Doubled".into(), kit::pal::amber(), false));
    }
    if chair.insured > 0 {
        parts.push(("Insured".into(), kit::pal::amber(), false));
    }
    parts
}

/// The seats, best first, each with its place; tied ones share it.
fn order(view: &View) -> Vec<(usize, usize)> {
    let mut seats: Vec<usize> = (0..view.seats.len()).collect();
    seats.sort_by_key(|&s| -view.seats[s].score);
    seats.into_iter().map(|s| (1 + view.seats.iter().filter(|o| o.score > view.seats[s].score).count(), s)).collect()
}

/// The end in a headline, from whom the room says won.
fn takes_it(table: &Seated) -> (String, Color32) {
    let names: Vec<String> = table.winners.iter().filter_map(|&s| Some(table.seats.get(s)?.name.clone())).collect();
    let mine = table.your.is_some_and(|s| table.winners.contains(&s));
    match (mine, names.len()) {
        (true, 1) => ("You came first".into(), kit::pal::mint()),
        (true, _) => ("You share first".into(), kit::pal::mint()),
        (false, 0) => ("That's ten rounds".into(), kit::pal::warm_white()),
        (false, 1) => (format!("{} takes it", names[0]), kit::pal::amber()),
        (false, _) => (format!("{} share it", listed(&names)), kit::pal::amber()),
    }
}

impl PotTable {
    fn clock(&self, painter: &Painter, at: Pos2, width: f32, view: &View, time: f64) {
        let label = |at: Pos2, words: &str, size: f32, color: Color32| {
            let galley = painter.layout_job(kit::spaced_job(words, mono(size), color, 0.12));
            painter.galley(at, galley, color);
        };
        label(at - vec2(0.0, 6.0), &format!("ROUND {} / {ROUNDS}", view.round), 12.0, kit::accent());
        let left = self.left.0.saturating_sub(((time - self.left.1) * 1000.0) as u64);
        if left == 0 || !matches!(view.phase, At::Asking | At::Picking) {
            return;
        }
        let y = at.y + 17.0;
        painter.hline(at.x..=at.x + width, y, Stroke::new(3.0, kit::look().track));
        let part = (left as f32 / (PICK_SECS * 1000) as f32).min(1.0);
        kit::paint::neon_line(painter, vec![pos2(at.x, y), pos2(at.x + width * part, y)], 3.0, kit::accent());
        let secs = left.div_ceil(1000);
        label(pos2(at.x, y + 8.0), &format!("{secs} {} LEFT", if secs == 1 { "SECOND" } else { "SECONDS" }), 10.0, kit::pal::muted());
    }

    fn result(&self, painter: &Painter, room: Rect, view: &View, table: &Seated) {
        let walrus = format!("Walrus had {}.", rules::total(&view.walrus).0);
        let mine = table.your.and_then(|s| view.seats.get(s));
        if table.over && view.phase != At::Over {
            let (title, color) = takes_it(table);
            return result_box(painter, room, &title, color, "Nobody else is left at the table.".to_owned());
        }
        if view.phase == At::Over {
            let (title, color) = takes_it(table);
            let last = mine.and_then(|s| s.last).map(|n| format!(" The last round brought you {}.", points(n))).unwrap_or_default();
            return result_box(painter, room, &title, color, format!("{walrus}{last}"));
        }
        let Some((seat, last)) = mine.and_then(|s| Some((s, s.last?))) else { return };
        let natural = seat.hands.len() == 1 && rules::natural(&seat.hands[0].cards);
        let (how, color) = match last {
            1.. if natural => ("Blackjack!", kit::pal::mint()),
            1.. => ("You win", kit::pal::mint()),
            0 => ("Even", kit::pal::warm_white()),
            _ => ("Walrus wins", kit::pal::amber()),
        };
        result_box(painter, room, &format!("{how} · {}", points(last)), color, walrus);
    }

    /// The buttons, or what is being waited for, or how it all came out.
    fn controls(&mut self, ui: &mut egui::Ui, view: &View, answer: &Answer, table: &Seated, time: f64) -> Option<Play> {
        let line = |ui: &mut egui::Ui, line: &str| {
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| words(ui, line, kit::pal::text()));
        };
        if (table.over || view.phase == At::Over) && !self.cloth.busy(answer) {
            kit::centred_row(ui, "order", |ui| {
                ui.spacing_mut().item_spacing.x = space::L;
                for (place, s) in order(view) {
                    let name = table.seats.get(s).map_or("A friend", |f| f.name.as_str());
                    let color = if place == 1 { kit::pal::amber() } else { kit::pal::text() };
                    ui.label(RichText::new(format!("{place}. {name}  {}", points(view.seats[s].score))).font(text_strong(16.0)).color(color));
                }
            });
            return None;
        }
        let Some((seat, chair)) = answer.me.zip(answer.mine()) else {
            line(ui, "");
            return None;
        };
        let slow: Vec<String> = answer
            .seats
            .iter()
            .enumerate()
            .filter(|(i, c)| *i != seat && !c.ready && table.turn.contains(i))
            .filter_map(|(i, _)| Some(table.seats.get(i)?.name.clone()))
            .collect();
        let slow = if slow.is_empty() { String::new() } else { format!(" Waiting for {}.", listed(&slow)) };
        match answer.phase {
            _ if self.cloth.busy(answer) && !self.cloth.lies(answer, seat) => line(ui, ""),
            Phase::Betting if view.phase == At::Looking => line(ui, "Next round in a moment."),
            Phase::Asking | Phase::Picking if chair.ready => line(ui, &format!("Ready.{slow}")),
            Phase::Asking if !chair.asks => line(ui, &format!("Waiting for the others.{slow}")),
            Phase::Picking if chair.active().is_none() => line(ui, &format!("Your hand is done.{slow}")),
            Phase::Asking | Phase::Picking => {
                let rest = REST - (time - self.cloth.mine_at);
                if rest > 0.0 {
                    ui.ctx().request_repaint_after(Duration::from_secs_f64(rest));
                }
                let waiting = self.sent.is_some_and(|(r, b, at)| (r, b) == (view.round, view.beat) && time - at < SENT_SECS);
                let ready = rest <= 0.0 && !waiting && self.cloth.lies(answer, seat);
                let insurance = ("Insurance".to_owned(), "Costs half a point, and pays a whole one if the Walrus has a blackjack.".to_owned());
                return move_row(ui, &round_of(chair, answer), answer.phase == Phase::Asking, insurance, |p| ready && answer.can(p, 0));
            }
            _ => line(ui, ""),
        }
        None
    }
}

impl Screen for PotTable {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let view = serde_json::from_value::<View>(table.view.clone()).ok()?;
        let answer = answer_of(&view, table);
        let time = ui.input(|i| i.time);
        // A round can be over as soon as it is dealt, so the cloth is cleared
        // by the round's number. The very first deal is laid card by card.
        if self.cloth.round != answer.round {
            let fresh = view.round == 1 && view.beat == 1 && view.seats.iter().all(|s| !s.picked) && !answer.over;
            self.cloth = Cloth { looked: self.cloth.looked || fresh, round: answer.round, at: self.cloth.at, ..Cloth::default() };
        }
        self.cloth.lay(ui, &answer, table.moves, time);
        let left = table.left_ms.unwrap_or(0);
        if left != self.left.0 {
            self.left = (left, time);
        }

        let faces: Vec<Option<Face>> = view
            .seats
            .iter()
            .zip(table.seats)
            .map(|(seat, face)| Some(Face { buddy: face.dressed, pal: face.name.clone(), owner: format!("TOTAL {}", points(seat.score)), standing: face.standing, named: face.buddy }))
            .collect();
        if faces.len() != answer.seats.len() {
            return None;
        }

        // As wide as the page, and as tall as leaves the buttons in sight.
        let used = ui.next_widget_position().y - ui.min_rect().top();
        let width = ui.available_width().min(1100.0);
        let under = kit::PAGE_MARGIN_TOP + 124.0;
        let height = (ui.clip_rect().height() - used - under).min(500.0).min(width * 0.56).max(270.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());

        let busy = self.cloth.busy(&answer);
        let last = answer.mine().filter(|_| answer.over && !busy).and_then(|c| c.gain);
        let walrus = match last {
            Some(1..) => Walrus::Pleased,
            Some(..=-1) => Walrus::Winking,
            _ if busy && self.cloth.open => Walrus::Thinking,
            _ if busy => Walrus::Dealing,
            _ => Walrus::Calm,
        };
        let baize = Baize { cloth: &self.cloth, reactions: &self.reactions, moves: table.moves, aurora: false, time };
        let clock = |painter: &Painter, at: Pos2, width: f32| self.clock(painter, at, width, &view, time);
        let corner = baize.felt(ui, rect, &answer, &faces, walrus, says(&view, busy), clock, &added);
        if (answer.over || table.over) && !busy {
            self.result(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), corner, &view, table);
        }

        ui.add_space(space::S);
        let play = self.controls(ui, &view, &answer, table, time);
        if left > 0 {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        let play = play?;
        self.sent = Some((view.round, view.beat, time));
        ui.ctx().request_repaint();
        serde_json::to_value(play).ok()
    }
}

#[cfg(test)]
mod tests;
