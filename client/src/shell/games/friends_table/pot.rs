//! Igloo 21 for the pot at the room's shared table (`rooms::igloo21`): the
//! friends' table's felt (`felt`) and card laying, with everyone's running total in
//! place of bets. No shells pass through here; the room sees to the pot.

use banada_core::{
    hands::Word,
    rooms::igloo21::{Phase as At, View, BET, PICK_SECS, ROUNDS},
};
use serde_json::Value;

use super::*;
use crate::shell::games::{
    room::screens::{Screen, Seated},
    tabletop::{self as top, Number},
};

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
    /// The line with the round, and the clock while picks are open.
    fn bar(&self, ui: &egui::Ui, felt: &Felt, view: &View, time: f64) {
        let left = self.left.0.saturating_sub(((time - self.left.1) * 1000.0) as u64);
        let round = format!("Round {} / {ROUNDS}", view.round);
        let (words, part) = if left > 0 && matches!(view.phase, At::Asking | At::Picking) {
            let secs = left.div_ceil(1000);
            let words = format!("{round} · {secs} {}", if secs == 1 { "second" } else { "seconds" });
            (words, (left as f32 / (PICK_SECS * 1000) as f32).min(1.0))
        } else {
            (round, 1.0)
        };
        top::turn_bar(ui, &felt.stage, felt.bar_y(), &words, part, kit::accent());
    }

    fn result(&self, ui: &egui::Ui, felt: &Felt, view: &View, table: &Seated) {
        let s = &felt.stage;
        let mine = table.your.and_then(|seat| view.seats.get(seat));
        let (title, color, line) = if table.over && view.phase != At::Over {
            let (title, color) = takes_it(table);
            (title, color, "Nobody else is left at the table.".to_owned())
        } else if view.phase == At::Over {
            let (title, color) = takes_it(table);
            let last = mine.and_then(|m| m.last).map(|n| format!("The last round brought you {}.", points(n))).unwrap_or_default();
            (title, color, last)
        } else {
            let Some((seat, last)) = mine.and_then(|m| Some((m, m.last?))) else { return };
            let natural = seat.hands.len() == 1 && rules::natural(&seat.hands[0].cards);
            let (how, color) = match last {
                1.. if natural => ("Blackjack!", kit::pal::mint()),
                1.. => ("You win", kit::pal::mint()),
                0 => ("Even", kit::pal::warm_white()),
                _ => ("Walrus wins", kit::pal::coral()),
            };
            (format!("{how} · {} points", points(last)), color, String::new())
        };
        top::result_plate(ui, s, s.centred(0.0, s.pick(424.0, 242.0), s.pick(660.0, 380.0), s.pick(64.0, 40.0)), &title, color, 1.0);
        if !line.is_empty() {
            felt.line(ui, s.cx(), s.pick(398.0, 284.0), s.pick(600.0, 270.0), 1, &line, s.pick(18.0, 13.0), kit::pal::text());
        }
    }

    /// The buttons, or what is being waited for, or how it all came out.
    fn controls(&mut self, ui: &mut egui::Ui, felt: &Felt, view: &View, answer: &Answer, table: &Seated, time: f64) -> Option<Play> {
        if (table.over || view.phase == At::Over) && !felt.cloth.busy(answer) {
            let all: Vec<String> = order(view)
                .into_iter()
                .map(|(place, s)| {
                    let name = table.seats.get(s).map_or("A friend", |f| f.name.as_str());
                    format!("{place}. {name}  {}", points(view.seats[s].score))
                })
                .collect();
            felt.waiting(ui, &all.join("     "));
            return None;
        }
        let (seat, chair) = answer.me.zip(answer.mine())?;
        let slow: Vec<String> = answer
            .seats
            .iter()
            .enumerate()
            .filter(|(i, c)| *i != seat && !c.ready && table.turn.contains(i))
            .filter_map(|(i, _)| Some(table.seats.get(i)?.name.clone()))
            .collect();
        let slow = if slow.is_empty() { String::new() } else { format!(" Waiting for {}.", listed(&slow)) };
        match answer.phase {
            _ if felt.cloth.busy(answer) && !felt.cloth.lies(answer, seat) => {}
            Phase::Betting if view.phase == At::Looking => felt.waiting(ui, "Next round in a moment."),
            Phase::Asking | Phase::Picking if chair.ready => felt.waiting(ui, &format!("Ready.{slow}")),
            Phase::Asking if !chair.asks => felt.waiting(ui, &format!("Waiting for the others.{slow}")),
            Phase::Picking if chair.active().is_none() => felt.waiting(ui, &format!("Your hand is done.{slow}")),
            Phase::Asking | Phase::Picking => {
                let rest = REST - (time - felt.cloth.mine_at);
                if rest > 0.0 {
                    ui.ctx().request_repaint_after(Duration::from_secs_f64(rest));
                }
                let waiting = self.sent.is_some_and(|(r, b, at)| (r, b) == (view.round, view.beat) && time - at < SENT_SECS);
                let ready = rest <= 0.0 && !waiting && felt.cloth.lies(answer, seat);
                let round = round_of(chair, answer);
                let words = MoveWords {
                    stand: format!("stay on {}", cards::total_words(&round.hands[round.active().unwrap_or(0)].cards)),
                    double: "win or lose twice, one card".to_owned(),
                    split: "two hands, each counts".to_owned(),
                    surrender: "give up, lose half a point".to_owned(),
                    insure_name: "Insurance".to_owned(),
                    insure: "Costs half a point, and pays a whole one if the Walrus has a blackjack.".to_owned(),
                    even: "Take your point now, even if the Walrus has blackjack.".to_owned(),
                };
                return felt.move_row(ui, &round, answer.phase == Phase::Asking, &words, ready, |p| answer.can(p, 0));
            }
            _ => {}
        }
        None
    }
}

impl Screen for PotTable {
    /// The whole page: the table does not scroll.
    fn roomy(&self) -> bool {
        true
    }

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
        // What is left of the page under the room's own buttons.
        let mut rect = ui.available_rect_before_wrap();
        rect.max.y = rect.max.y.min(ui.clip_rect().bottom() - 14.0);
        rect.max.y = rect.max.y.max(rect.min.y + 420.0);

        let busy = self.cloth.busy(&answer);
        let last = answer.mine().filter(|_| answer.over && !busy).and_then(|c| c.gain);
        let walrus = match last {
            Some(1..) => Walrus::Pleased,
            Some(..=-1) => Walrus::Winking,
            _ if busy && self.cloth.open => Walrus::Thinking,
            _ if busy => Walrus::Dealing,
            _ => Walrus::Calm,
        };
        let cloth = std::mem::take(&mut self.cloth);
        let stage = felt::stage_in(ui.ctx(), rect);
        let felt = Felt { stage, cloth: &cloth, reactions: &self.reactions.clone(), moves: table.moves, aurora: false, time };
        felt.walrus(ui, walrus, &says(&view, busy), &answer);
        felt.walrus_cards(ui, &answer);
        felt.seats(ui, &answer, &faces, &added);
        if let Some((seat, _)) = answer.me.zip(answer.mine()) {
            felt.my_buddy(ui, &answer, faces[seat].as_ref(), last.is_some_and(|g| g > 0));
            felt.my_hands(ui, &answer, &|_| None);
            if let [cards] = cloth.hands[seat].as_slice() {
                if !cards.is_empty() && !answer.over && !busy {
                    top::ladder(ui, &stage, stage.pick(440.0, 262.0), rules::total(cards).0);
                }
            }
            if let Some(mine) = view.seats.get(seat) {
                let x = stage.pick(stage.cx() + stage.side() - 20.0, stage.cx() + 240.0);
                let total = points(mine.score);
                let number = Number { label: "Your total", amount: &total, label_color: kit::pal::amber(), color: kit::pal::warm_white(), size: stage.pick(56.0, 32.0), glow: true };
                top::number(ui, &stage, stage.at(x, stage.pick(510.0, 318.0)), egui::Align::Center, stage.len(stage.pick(300.0, 170.0)), &number);
            }
        }
        if (answer.over || table.over) && !busy {
            self.result(ui, &felt, &view, table);
        }
        self.bar(ui, &felt, &view, time);
        let play = self.controls(ui, &felt, &view, &answer, table, time);
        // Taken up last: the buttons' own scopes must not add to it.
        ui.allocate_rect(rect, Sense::hover());
        self.cloth = cloth;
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
