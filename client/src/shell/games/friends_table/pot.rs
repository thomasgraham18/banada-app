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
    full_table::{labels, Places},
    room::screens::{Screen, Seated},
    tabletop::{self as top, Type},
};

/// How long the buttons rest after a pick the site hasn't answered yet.
const SENT_SECS: f64 = 3.0;

#[derive(Default)]
pub struct PotTable {
    cloth: Cloth,
    /// Nobody reacts here; the felt asks all the same.
    reactions: [(u32, f64); SEATS],
    anim: show::Show,
    /// The clock as last told, and when: it runs on between answers.
    left: (u64, f64),
    /// The round and beat a pick was sent for, and when.
    sent: Option<(u32, u32, f64)>,
    /// The last round Mr. Walrus made a face at.
    cheered: u32,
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
            // The total so far stands under the name.
            key: format!("TOTAL {}", points(seat.score)),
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

/// What stands under a friend's name: their total, what their cards come to,
/// then what the round brought, or what was added to the bet.
fn added(chair: &Chair, gain: Option<i64>, has: Option<String>) -> Vec<Part> {
    let mut parts = vec![(chair.key.clone(), kit::pal::text_body())];
    parts.extend(has.map(|has| (has, kit::pal::muted())));
    if let Some(gain) = gain {
        parts.push((points(gain as i32), felt::gain_color(gain)));
        return parts;
    }
    if chair.hands.iter().any(|h| h.doubled) {
        parts.push(("Doubled".into(), kit::pal::amber()));
    }
    if chair.insured > 0 {
        parts.push(("Insured".into(), kit::pal::amber()));
    }
    parts
}

/// The seats, best first, each with its place; tied ones share it.
fn order(view: &View) -> Vec<(usize, usize)> {
    let mut seats: Vec<usize> = (0..view.seats.len()).collect();
    seats.sort_by_key(|&s| -view.seats[s].score);
    seats
        .into_iter()
        .map(|s| {
            (
                1 + view
                    .seats
                    .iter()
                    .filter(|o| o.score > view.seats[s].score)
                    .count(),
                s,
            )
        })
        .collect()
}

/// The end in a headline, from whom the room says won.
fn takes_it(table: &Seated) -> (String, Color32) {
    let names: Vec<String> = table
        .winners
        .iter()
        .filter_map(|&s| Some(table.seats.get(s)?.name.clone()))
        .collect();
    let mine = table.your.is_some_and(|s| table.winners.contains(&s));
    match (mine, names.len()) {
        (true, 1) => ("You came first".into(), kit::pal::mint()),
        (true, _) => ("You share first".into(), kit::pal::mint()),
        (false, 0) => ("That's ten rounds".into(), kit::pal::warm_white()),
        (false, 1) => (format!("{} takes it", names[0]), kit::pal::amber()),
        (false, _) => (
            format!("{} share it", words::listed(&names)),
            kit::pal::amber(),
        ),
    }
}

impl PotTable {
    /// The clock while picks are open.
    fn clock(&self, ui: &egui::Ui, felt: &Felt, view: &View, time: f64) {
        let left = self
            .left
            .0
            .saturating_sub(((time - self.left.1) * 1000.0) as u64);
        if left == 0 || !matches!(view.phase, At::Asking | At::Picking) {
            return;
        }
        let secs = left.div_ceil(1000);
        let said = format!(
            "Round {} / {ROUNDS} · {secs} {}",
            view.round,
            if secs == 1 { "second" } else { "seconds" }
        );
        let part = (left as f32 / (PICK_SECS * 1000) as f32).min(1.0);
        yours::move_clock(ui, &felt.places, part, &said);
    }

    /// Your total and which round it is, at the top right.
    fn score(&self, ui: &egui::Ui, felt: &Felt, view: &View, seat: Option<usize>) {
        let total = seat
            .and_then(|s| view.seats.get(s))
            .map(|m| points(m.score));
        let round = format!("Round {} / {ROUNDS}", view.round);
        let p = &felt.places;
        let right = p.vw - p.pick(24.0, 14.0);
        let write = |y: f32, words: &str, style: &Type, color: Color32| {
            top::words(
                ui.painter(),
                p.at(pos2(right, y)),
                Align2::RIGHT_CENTER,
                p.len(200.0),
                words,
                style,
                color,
            )
        };
        let label = felt::mono(p, p.pick(13.0, 11.5));
        if let Some(total) = &total {
            write(p.pick(24.0, 14.0), "Your total", &label, kit::pal::muted());
            let r = write(
                p.pick(52.0, 36.0),
                total,
                &felt::mono(p, p.pick(30.0, 22.0)),
                kit::pal::warm_white(),
            );
            top::named(ui, r, &format!("Your total {total}"));
        }
        let r = write(p.pick(82.0, 60.0), &round, &label, kit::pal::muted());
        top::named(ui, r, &round);
    }

    fn result(
        &self,
        ui: &egui::Ui,
        felt: &Felt,
        show: &mut show::Show,
        view: &View,
        table: &Seated,
    ) {
        let mine = table.your.and_then(|seat| view.seats.get(seat));
        let tone = |mine: bool| {
            if mine {
                labels::Tone::Win
            } else {
                labels::Tone::Lose
            }
        };
        let won = table.your.is_some_and(|s| table.winners.contains(&s));
        let (title, tone, line) = if table.over && view.phase != At::Over {
            (
                takes_it(table).0,
                tone(won),
                "Nobody else is left at the table.".to_owned(),
            )
        } else if view.phase == At::Over {
            let last = mine
                .and_then(|m| m.last)
                .map(|n| format!("The last round brought you {}.", points(n)))
                .unwrap_or_default();
            (takes_it(table).0, tone(won), last)
        } else {
            let Some((seat, last)) = mine.and_then(|m| Some((m, m.last?))) else {
                return;
            };
            let natural = seat.hands.len() == 1 && rules::natural(&seat.hands[0].cards);
            let (how, tone) = match last {
                1.. if natural => ("Blackjack!", labels::Tone::Win),
                1.. => ("You win", labels::Tone::Win),
                0 => ("Even", labels::Tone::Even),
                _ => ("Walrus wins", labels::Tone::Lose),
            };
            (
                format!("{how} · {} points", points(last)),
                tone,
                String::new(),
            )
        };
        labels::headline(
            ui,
            &felt.places,
            &mut show.scene,
            u64::from(view.round),
            &title,
            &line,
            tone,
        );
    }

    /// The buttons, or what is being waited for, or how it all came out.
    #[allow(clippy::too_many_arguments)]
    fn controls(
        &mut self,
        ui: &mut egui::Ui,
        felt: &Felt,
        show: &mut show::Show,
        view: &View,
        answer: &Answer,
        table: &Seated,
        time: f64,
    ) -> Option<Play> {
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
        let slow = if slow.is_empty() {
            String::new()
        } else {
            format!(" Waiting for {}.", words::listed(&slow))
        };
        match answer.phase {
            _ if felt.cloth.busy(answer) && !felt.cloth.lies(answer, seat) => {}
            Phase::Betting if view.phase == At::Looking => {
                felt.waiting(ui, "Next round in a moment.")
            }
            Phase::Asking | Phase::Picking if chair.ready => {
                felt.waiting(ui, &format!("Ready.{slow}"))
            }
            Phase::Asking if !chair.asks => {
                felt.waiting(ui, &format!("Waiting for the others.{slow}"))
            }
            Phase::Picking if chair.active().is_none() => {
                felt.waiting(ui, &format!("Your hand is done.{slow}"))
            }
            Phase::Asking | Phase::Picking => {
                let rest = REST - (time - felt.cloth.mine_at);
                if rest > 0.0 {
                    ui.ctx()
                        .request_repaint_after(Duration::from_secs_f64(rest));
                }
                let waiting = self.sent.is_some_and(|(r, b, at)| {
                    (r, b) == (view.round, view.beat) && time - at < SENT_SECS
                });
                let ready = rest <= 0.0 && !waiting && felt.cloth.lies(answer, seat);
                let round = words::round_of(chair, answer);
                let said = MoveWords {
                    stand: format!(
                        "stay on {}",
                        words::total_words(&round.hands[round.active().unwrap_or(0)].cards)
                    ),
                    double: "win or lose twice, one card".to_owned(),
                    split: "two hands, each counts".to_owned(),
                    surrender: "give up, lose half a point".to_owned(),
                    insure_name: "Insurance".to_owned(),
                    cost: "costs half a point".to_owned(),
                    insure: "It pays a whole point if he has blackjack.".to_owned(),
                    even: "He shows an ace. Take your point now, even if he has blackjack."
                        .to_owned(),
                };
                return felt.move_row(
                    ui,
                    show,
                    &round,
                    answer.phase == Phase::Asking,
                    &said,
                    ready,
                    false,
                    |p| answer.can(p, 0),
                );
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
            let fresh = view.round == 1
                && view.beat == 1
                && view.seats.iter().all(|s| !s.picked)
                && !answer.over;
            self.cloth = self.cloth.cleared(answer.round, fresh);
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
            .map(|(_, face)| {
                Some(Face {
                    buddy: face.dressed,
                    pal: face.name.clone(),
                    owner: face.name.clone(),
                    standing: face.standing,
                    named: face.buddy,
                })
            })
            .collect();
        if faces.len() != answer.seats.len() {
            return None;
        }
        // What is left of the page under the room's own buttons.
        let mut rect = ui.available_rect_before_wrap();
        rect.max.y = rect.max.y.min(ui.clip_rect().bottom() - 14.0);
        rect.max.y = rect.max.y.max(rect.min.y + 420.0);

        let busy = self.cloth.busy(&answer);
        let last = answer
            .mine()
            .filter(|_| answer.over && !busy)
            .and_then(|c| c.gain);
        let cloth = std::mem::take(&mut self.cloth);
        let places = Places::new(rect);
        let felt = Felt {
            places,
            cloth: &cloth,
            reactions: &self.reactions.clone(),
            moves: table.moves,
            chips: false,
            time,
            bare: false,
        };
        let mut anim = std::mem::take(&mut self.anim);
        anim.begin(time, table.moves);
        anim.walrus_deals(&cloth, &answer);
        felt::room(ui, &places, &mut anim, false);
        felt.walrus_cards(ui, &mut anim, &answer);
        felt.seats(ui, &mut anim, &answer, &faces, &added);
        if let Some((seat, _)) = answer.me.zip(answer.mine()) {
            let happy = if last.is_some_and(|g| g > 0) {
                anim.won_since(answer.round)
            } else {
                None
            };
            felt.my_buddy(ui, &answer, faces[seat].as_ref(), happy);
            felt.my_hands(ui, &mut anim, &answer);
        }
        // His face at how you came out, once a round.
        if let Some(gain) = last.filter(|_| self.cheered != view.round) {
            self.cheered = view.round;
            if anim.watched() {
                anim.scene.play(match gain {
                    1.. => Clip::Groan,
                    0 => Clip::Nod,
                    _ => Clip::Pleased,
                });
            }
        }
        self.score(ui, &felt, &view, answer.me);
        if (answer.over || table.over) && !busy {
            self.result(ui, &felt, &mut anim, &view, table);
        }
        self.clock(ui, &felt, &view, time);
        let play = self.controls(ui, &felt, &mut anim, &view, &answer, table, time);
        anim.scene.finish(ui, &places, &|n| n.to_string());
        anim.done(false);
        self.anim = anim;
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
