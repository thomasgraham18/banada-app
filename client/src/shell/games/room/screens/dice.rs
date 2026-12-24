//! Cold Bluff: the cups round the table, the bid in the middle, and the
//! buddies who cannot keep a straight face.

use std::sync::atomic::{AtomicBool, Ordering};

use banada_core::{
    buddy::Temper,
    games_dice::{legal, odds, odds_word, Bid, Move, Reveal, View},
};
use banada_ui::{self as kit, buddy as art, space, text, text_strong};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2,
};
use serde_json::Value;

use super::{
    chatter::{bubble, pick},
    grow, Screen, SeatFace, Seated,
};
use crate::shell::buddy;

const RULES: &str = "1. Everyone rolls in secret.  2. Say how many of one face there are on the WHOLE table. The next player must say more, or call \"Bluff!\".  3. Cups up. Whoever was wrong loses a die. Last player with dice wins.";
/// Mr. Walrus's walkthrough: what he says, the small print, the click.
const WALRUS: [(&str, &str, &str); 3] = [
    (
        "Say there are two 4s under your cup. Others hide more, so bid \"three 4s\".",
        "A bid means: at least that many on the whole table, yours included. About one hidden die in six shows any face, and a 1 is just a 1.",
        "Bid three 4s",
    ),
    (
        "Brave says six 4s. You doubt it. Call Bluff!",
        "Or say more: a higher count of any face, or the same count of a higher face. The buddies can see under their player's cup, and a yawn, a peek, a flat chest, sudden silence or a grin may mean a stretch. Some are faking.",
        "Bluff!",
    ),
    ("Cups up. There were only three, so Brave loses a die.", "Had there been six, you would have lost one. Last player with dice wins. That is the whole game.", "Deal me in"),
];
/// Said once a run, unasked.
static WELCOMED: AtomicBool = AtomicBool::new(false);
/// The table's height: less in a small window, so the picker stays on screen.
const AREA: (f32, f32) = (330.0, 700.0);
/// What the page needs above and below the table.
const CHROME: f32 = 430.0;
/// Seconds a tell shows.
const TELL: f64 = 2.0;
/// Seconds between one cup lifting and the next.
const LIFT: f64 = 0.3;

#[derive(Default)]
pub struct ColdBluff {
    /// The round and how many of its bids have been seen.
    seen: Option<(u32, usize)>,
    /// Tells on show: seat, temper, until when.
    tells: Vec<(usize, Temper, f64)>,
    /// When the cups were first seen up, by round.
    lifted: Option<(u32, f64)>,
    /// The bid being picked.
    count: u8,
    face: u8,
    /// The walkthrough's step, while it is open.
    step: Option<usize>,
    odds_for_all: bool,
}

fn name(seats: &[SeatFace], s: usize) -> &str {
    seats.get(s).map_or("", |f| f.name.as_str())
}

fn number(n: u8) -> String {
    let words = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    words
        .get(usize::from(n))
        .map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

fn some(n: u8, face: u8) -> String {
    format!("{} {face}{}", number(n), if n == 1 { "" } else { "s" })
}

/// A die: a rounded square with snowflake-dot pips.
fn die(painter: &egui::Painter, rect: Rect, face: u8, color: Color32, lit: bool) {
    let side = rect.width();
    if lit {
        painter.rect_filled(rect, side * 0.2, color.gamma_multiply(0.3));
    }
    painter.rect_stroke(
        rect,
        side * 0.2,
        Stroke::new(if lit { 2.5 } else { 1.5 }, color),
        StrokeKind::Inside,
    );
    let pips: &[(f32, f32)] = match face {
        2 => &[(-1.0, -1.0), (1.0, 1.0)],
        3 => &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)],
        4 => &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)],
        5 => &[
            (-1.0, -1.0),
            (1.0, -1.0),
            (0.0, 0.0),
            (-1.0, 1.0),
            (1.0, 1.0),
        ],
        6 => &[
            (-1.0, -1.0),
            (1.0, -1.0),
            (-1.0, 0.0),
            (1.0, 0.0),
            (-1.0, 1.0),
            (1.0, 1.0),
        ],
        _ => &[],
    };
    for &(x, y) in pips {
        painter.circle_filled(rect.center() + vec2(x, y) * side * 0.25, side * 0.08, color);
    }
    if face == 1 {
        for k in 0..3 {
            let way = Vec2::angled(k as f32 * std::f32::consts::PI / 3.0) * side * 0.3;
            painter.line_segment(
                [rect.center() - way, rect.center() + way],
                Stroke::new(1.5, color),
            );
        }
    }
}

/// An upside-down bucket with a rope handle and a frost line.
fn cup(painter: &egui::Painter, center: Pos2, color: Color32, k: f32) {
    let at = |x: f32, y: f32| center + vec2(x, y) * k;
    painter.add(Shape::closed_line(
        vec![
            at(-14.0, -18.0),
            at(14.0, -18.0),
            at(20.0, 18.0),
            at(-20.0, 18.0),
        ],
        Stroke::new(2.0, color),
    ));
    painter.add(Shape::line(
        vec![
            at(-9.0, -18.0),
            at(-5.0, -26.0),
            at(5.0, -26.0),
            at(9.0, -18.0),
        ],
        Stroke::new(1.5, color),
    ));
    painter.line_segment(
        [at(-17.0, 6.0), at(17.0, 6.0)],
        Stroke::new(1.0, color.gamma_multiply(0.6)),
    );
}

/// The buddy's tell, in a little bubble.
fn tell(painter: &egui::Painter, center: Pos2, temper: Temper) {
    let clip = painter.clip_rect().shrink(2.0);
    let size = vec2(96.0, 50.0);
    let center = center.clamp(
        clip.min + size / 2.0,
        (clip.max - size / 2.0).max(clip.min + size / 2.0),
    );
    let color = kit::pal::amber();
    let line = Stroke::new(2.0, color);
    let card = Rect::from_center_size(center, size);
    painter.rect_filled(card, 10.0, kit::look().ground);
    painter.rect_stroke(card, 10.0, Stroke::new(2.0, color), StrokeKind::Inside);
    let at = |x: f32, y: f32| center + vec2(x, y - 8.0);
    let word = match temper {
        Temper::Sleepy => {
            painter.circle_stroke(at(-6.0, 1.0), 7.0, line);
            painter.text(
                at(10.0, -4.0),
                Align2::CENTER_CENTER,
                "z",
                text_strong(14.0),
                color,
            );
            "Tell: yawns"
        }
        Temper::Nosy => {
            painter.add(egui::epaint::EllipseShape::stroke(
                at(0.0, 0.0),
                vec2(13.0, 7.0),
                line,
            ));
            painter.circle_filled(at(6.0, 1.0), 3.5, color);
            "Tell: peeks"
        }
        Temper::Brave => {
            for x in [-8.0, 8.0] {
                painter.add(Shape::line(
                    vec![at(x - 5.0, -1.0), at(x, 8.0), at(x + 5.0, -1.0)],
                    line,
                ));
                painter.line_segment([at(x, -9.0), at(x, 8.0)], line);
            }
            "Tell: deflates"
        }
        Temper::Chatty => {
            painter.text(
                at(0.0, 0.0),
                Align2::CENTER_CENTER,
                ". . .",
                text_strong(16.0),
                color,
            );
            "Tell: goes quiet"
        }
        Temper::Gremlin => {
            let teeth = (0..9)
                .map(|i| at(i as f32 * 4.0 - 16.0, if i % 2 == 0 { -3.0 } else { 5.0 }))
                .collect::<Vec<_>>();
            painter.add(Shape::line(teeth, line));
            "Tell: grins"
        }
    };
    painter.text(
        center + vec2(0.0, 14.0),
        Align2::CENTER_CENTER,
        word,
        text_strong(12.0),
        color,
    );
}

/// Mr. Walrus's one line on a call.
fn verdict(seats: &[SeatFace], your: Option<usize>, r: &Reveal) -> String {
    let loses = if your == Some(r.loser) {
        "You lose a die.".to_owned()
    } else {
        format!("{} loses a die.", name(seats, r.loser))
    };
    let were = if r.found == 1 { "was" } else { "were" };
    format!(
        "There {were} {}. The bid was {}. {loses}",
        some(r.found, r.bid.face),
        number(r.bid.count)
    )
}

/// Who among the buddies has something to say now, seat by seat. An empty
/// pick keeps them quiet, so that they talk only now and then.
fn chatter(table: &Seated, view: &View, cups_up: bool) -> Vec<(usize, &'static str)> {
    let buddy = |s: usize| table.seats.get(s).is_some_and(|f| f.buddy);
    let seed = |s: usize| {
        u64::from(view.round) * 31 + s as u64 * 7 + u64::from(view.left.iter().sum::<u8>())
    };
    let mut said = Vec::new();
    let mut say = |s: usize, lines: &[&'static str]| said.push((s, pick(lines, seed(s))));
    if table.over {
        if let Some(&s) = table.winners.first() {
            say(
                s,
                &[
                    "Last cup standing.",
                    "Best liars in the village.",
                    "I kept a straight face! Did you see my face?",
                ],
            );
        }
    } else if let Some(r) = view.reveal.as_ref().filter(|_| cups_up) {
        let right = if r.loser == r.caller {
            r.bid.seat
        } else {
            r.caller
        };
        if buddy(r.loser) {
            say(
                r.loser,
                &[
                    "That was my favourite die.",
                    "I blinked. Sorry. I blinked.",
                    "They got lucky, we got honest.",
                    "",
                ],
            );
        }
        if buddy(right) {
            // The caller called it, or the bid held up.
            let lines: &[&str] = if right == r.caller {
                &["Called it. Cold as ice.", ""]
            } else {
                &["They believed us!", "That was the truth. For once.", "", ""]
            };
            say(right, lines);
        }
    } else if view.reveal.is_none() && view.round == 0 && view.bids.len() < 2 {
        let buddies: Vec<usize> = (0..table.seats.len()).filter(|&s| buddy(s)).collect();
        if let Some(&s) =
            buddies.get(usize::from(view.mine.iter().sum::<u8>()) % buddies.len().max(1))
        {
            say(
                s,
                &[
                    "Cups down. Faces straight.",
                    "I can see your dice. I'm saying nothing.",
                    "Nobody look at me this round.",
                ],
            );
        }
    }
    said
}

fn line(table: &Seated, view: &View) -> String {
    let yours = |s: usize| table.your == Some(s);
    if table.over {
        return match table.winners.first() {
            Some(&s) if yours(s) => "Last cup standing. You win!".to_owned(),
            Some(&s) => format!("{} wins: last cup standing.", name(table.seats, s)),
            None => "Game over.".to_owned(),
        };
    }
    if view.reveal.is_some() {
        return "Cups up! Next roll in a moment.".to_owned();
    }
    if yours(view.turn) {
        match view.bids.last() {
            None => "You start. Say how many of one face are on the whole table.".to_owned(),
            Some(_) => "Your turn: say more, or call Bluff!".to_owned(),
        }
    } else {
        format!("{} is thinking.", name(table.seats, view.turn))
    }
}

impl ColdBluff {
    /// Note new bids and lifted cups, and reset the picker.
    fn follow(&mut self, view: &View, now: f64) {
        let is = (
            view.round - u32::from(view.reveal.is_some()).min(view.round),
            view.bids.len(),
        );
        if self.seen != Some(is) {
            // Only bids made while watching get their tell shown.
            let from = match self.seen {
                Some((round, n)) if round == is.0 => n,
                Some(_) => 0,
                None => is.1.saturating_sub(1),
            };
            for bid in view.bids.iter().skip(from) {
                self.tells.retain(|t| t.0 != bid.seat);
                if let Some(t) = bid.tell {
                    self.tells.push((bid.seat, t, now + TELL));
                }
            }
            self.seen = Some(is);
            (self.count, self.face) = match view.bids.last() {
                None => (1, 2),
                Some(b) if b.face < 6 => (b.count, b.face + 1),
                Some(b) => (b.count.saturating_add(1), 1),
            };
        }
        self.tells.retain(|t| t.2 > now);
        match view.reveal {
            None => self.lifted = None,
            Some(_) if self.lifted.map(|l| l.0) != Some(view.round) => {
                self.lifted = Some((view.round, now))
            }
            Some(_) => {}
        }
    }

    /// Mr. Walrus's three steps, over the table until clicked through.
    fn walkthrough(&mut self, ctx: &egui::Context) {
        let Some(step) = self.step else { return };
        let Some(&(says, more, click)) = WALRUS.get(step) else {
            return;
        };
        let mut next = self.step;
        let modal = egui::Modal::new(egui::Id::unique("cold bluff walkthrough")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(
                RichText::new(format!("Mr. Walrus, {} of {}", step + 1, WALRUS.len()))
                    .font(text(13.0))
                    .color(kit::pal::muted()),
            );
            ui.label(
                RichText::new(says)
                    .font(text_strong(18.0))
                    .color(kit::pal::warm_white()),
            );
            ui.label(
                RichText::new(more)
                    .font(text(13.0))
                    .color(kit::pal::muted()),
            );
            ui.add_space(space::M);
            ui.horizontal(|ui| {
                if kit::primary_button(ui, click, true) {
                    next = Some(step + 1).filter(|&n| n < WALRUS.len());
                }
                if kit::secondary_button(ui, "Skip", true) {
                    next = None;
                }
            });
        });
        self.step = next.filter(|_| !modal.should_close());
    }

    /// Count, face, Bid and Bluff. Only what may be said can be clicked.
    fn picker(&mut self, ui: &mut egui::Ui, view: &View, temper: Option<Temper>) -> Option<Move> {
        let last: Option<&Bid> = view.bids.last();
        let total: u8 = view.left.iter().sum();
        let least = last.map_or(1, |b| {
            if b.face < 6 {
                b.count
            } else {
                b.count.saturating_add(1)
            }
        });
        let mut say = None;
        if least <= total {
            self.count = self.count.clamp(least, total);
            if !legal(last, self.count, self.face, total) {
                self.face = (1..=6)
                    .find(|&f| legal(last, self.count, f, total))
                    .unwrap_or(self.face);
            }
        }
        let may = legal(last, self.count, self.face, total);
        ui.horizontal(|ui| {
            if kit::secondary_button(ui, "-", self.count > least) {
                self.count -= 1;
            }
            ui.add_sized(
                vec2(36.0, 24.0),
                egui::Label::new(RichText::new(self.count.to_string()).font(text_strong(20.0))),
            );
            if kit::secondary_button(ui, "+", self.count < total) {
                self.count += 1;
            }
            ui.add_space(space::M);
            for face in 1..=6u8 {
                let open = legal(last, self.count, face, total);
                let (rect, response) = ui.allocate_exact_size(
                    vec2(34.0, 34.0),
                    if open { Sense::click() } else { Sense::hover() },
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, open, format!("Face {face}"))
                });
                let color = match () {
                    _ if !open => kit::pal::muted().gamma_multiply(0.35),
                    _ if self.face == face || response.hovered() => kit::pal::cyan(),
                    _ => kit::pal::muted(),
                };
                die(ui.painter(), rect, face, color, open && self.face == face);
                if response.clicked() {
                    self.face = face;
                }
            }
            ui.add_space(space::M);
            if kit::primary_button(ui, "Bid", may) {
                say = Some(Move::Bid {
                    count: self.count,
                    face: self.face,
                    temper,
                });
            }
            if kit::secondary_button(ui, "Bluff!", last.is_some()) {
                say = Some(Move::Bluff);
            }
        });
        say
    }
}

impl Screen for ColdBluff {
    fn options(&mut self, ui: &mut egui::Ui) -> Value {
        switch(ui, &mut self.odds_for_all, "Show everyone the odds")
            .on_hover_text("Always on against buddies.");
        serde_json::json!({ "odds": self.odds_for_all })
    }

    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let view: View = serde_json::from_value(table.view.clone()).unwrap_or_default();
        let now = ui.input(|i| i.time);
        self.follow(&view, now);

        if !WELCOMED.swap(true, Ordering::Relaxed) {
            self.step = Some(0);
        }
        self.walkthrough(ui.ctx());

        let width = ui.available_width();
        let k = grow(ui.ctx());
        let height = (ui.ctx().content_rect().height() - CHROME).clamp(AREA.0, AREA.1);
        let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let painter = ui.painter_at(area);
        let centre = area.center() - vec2(0.0, 4.0);
        let radius = vec2(
            (width / 2.0 - 80.0 * k).clamp(120.0, 620.0),
            height / 2.0 - 64.0 * k,
        );
        painter.add(egui::epaint::EllipseShape::stroke(
            centre,
            radius * 0.78,
            Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.5)),
        ));

        // Your seat at the bottom, the others clockwise from it.
        let n = view.left.len().max(1);
        let you = table.your.unwrap_or(0);
        let since = self.lifted.map_or(0.0, |l| now - l.1);
        let said = chatter(table, &view, !table.moves || since >= n as f64 * LIFT);
        // Drawn after everyone, so that no seat covers a bubble.
        let mut bubbles = Vec::new();
        for (seat, face) in table.seats.iter().enumerate() {
            let step = (seat + n - you) % n;
            let angle = std::f32::consts::TAU * step as f32 / n as f32;
            let at = centre + vec2(-angle.sin() * radius.x, angle.cos() * radius.y);
            let mine = table.your == Some(seat);
            let out = view.left.get(seat).is_none_or(|&d| d == 0);
            let turn = !table.over && view.reveal.is_none() && view.turn == seat;
            let color = if turn {
                kit::pal::cyan()
            } else {
                kit::pal::muted()
            };
            let alpha = if out && view.reveal.is_none() {
                0.35
            } else {
                1.0
            };
            if let Some(d) = &face.dressed {
                let size = 52.0 * k;
                let foot = buddy::standing(d, at + vec2(-38.0, 10.0) * k, size);
                art::paint_buddy(
                    &painter,
                    d,
                    foot,
                    size,
                    kit::sprite::Pose {
                        alpha,
                        ..Default::default()
                    },
                );
            }
            if turn {
                painter.circle_stroke(
                    at + vec2(-12.0, -6.0) * k,
                    48.0 * k,
                    Stroke::new(1.5, color),
                );
            }
            let up = view
                .reveal
                .as_ref()
                .filter(|_| !table.moves || since >= step as f64 * LIFT);
            match up.and_then(|r| r.dice.get(seat).map(|d| (r, d))) {
                Some((r, dice)) => {
                    let side = 20.0 * k;
                    let left = at.x - side * dice.len() as f32 / 2.0;
                    for (i, &d) in dice.iter().enumerate() {
                        let rect = Rect::from_min_size(
                            pos2(left + i as f32 * side, at.y + 14.0 * k),
                            vec2(side - 2.0, side - 2.0),
                        );
                        let hit = d == r.bid.face;
                        die(
                            &painter,
                            rect,
                            d,
                            if hit {
                                kit::pal::cyan()
                            } else {
                                kit::pal::muted()
                            },
                            hit,
                        );
                    }
                    cup(
                        &painter,
                        at + vec2(10.0, -30.0) * k,
                        color.gamma_multiply(0.6),
                        k,
                    );
                }
                None => {
                    cup(
                        &painter,
                        at + vec2(8.0, -6.0) * k,
                        color.gamma_multiply(alpha),
                        k,
                    );
                    // Your own dice, face up to you alone.
                    let count = view.left.get(seat).copied().unwrap_or(0);
                    if mine && view.reveal.is_none() {
                        let side = 28.0 * k;
                        let left = at.x - side * view.mine.len() as f32 / 2.0;
                        for (i, &d) in view.mine.iter().enumerate() {
                            let rect = Rect::from_min_size(
                                pos2(left + i as f32 * side, at.y + 14.0 * k),
                                vec2(side - 3.0, side - 3.0),
                            );
                            die(&painter, rect, d, kit::pal::warm_white(), false);
                        }
                    } else {
                        for i in 0..count {
                            painter.circle_filled(
                                pos2(
                                    at.x + (f32::from(i) - f32::from(count - 1) / 2.0) * 10.0 * k,
                                    at.y + 22.0 * k,
                                ),
                                3.0 * k,
                                color,
                            );
                        }
                    }
                }
            }
            let label = match () {
                _ if out && view.reveal.is_none() => format!("{} (out)", face.name),
                _ if face.away => format!("{} (away)", face.name),
                _ => face.name.clone(),
            };
            painter.text(
                at + vec2(0.0, 52.0) * k,
                Align2::CENTER_CENTER,
                label,
                text_strong(13.0 * k),
                color.gamma_multiply(alpha.max(0.6)),
            );
            let beside = at + vec2(56.0, -30.0) * k;
            let mouth = at + vec2(-38.0, -40.0) * k;
            let chatty = face
                .dressed
                .is_some_and(|d| d.buddy.temper == Temper::Chatty);
            if let Some(&(_, temper, _)) = self.tells.iter().find(|t| t.0 == seat) {
                bubbles.push((beside, Some(temper), ""));
            } else if let Some(&(_, words)) = said.iter().find(|s| s.0 == seat && !s.1.is_empty()) {
                bubbles.push((mouth, None, words));
            } else if view.reveal.is_none()
                && !table.over
                && view.bids.last().is_some_and(|b| b.seat == seat)
                && chatty
            {
                // A chatty one never stops, until it does.
                bubbles.push((mouth, None, "blah blah"));
            }
        }
        for (at, temper, words) in bubbles {
            match temper {
                Some(temper) => tell(&painter, at, temper),
                None => bubble(&painter, at, words, kit::pal::muted()),
            }
        }

        // The bid, in the middle.
        match view.bids.last() {
            None => {
                painter.text(
                    centre,
                    Align2::CENTER_CENTER,
                    "Cups down",
                    text(16.0 * k),
                    kit::pal::muted(),
                );
            }
            Some(bid) => {
                let words = format!("{} x", number(bid.count));
                painter.text(
                    centre + vec2(-6.0, -12.0) * k,
                    Align2::RIGHT_CENTER,
                    words,
                    text_strong(30.0 * k),
                    kit::pal::warm_white(),
                );
                die(
                    &painter,
                    Rect::from_min_size(centre + vec2(6.0, -30.0) * k, vec2(36.0, 36.0) * k),
                    bid.face,
                    kit::pal::warm_white(),
                    false,
                );
                let said = format!(
                    "{} said {}",
                    name(table.seats, bid.seat),
                    some(bid.count, bid.face)
                );
                painter.text(
                    centre + vec2(0.0, 18.0) * k,
                    Align2::CENTER_CENTER,
                    said,
                    text(13.0 * k),
                    kit::pal::muted(),
                );
                let solo = table.seats.iter().filter(|s| !s.buddy).count() < 2;
                if let Some(r) = &view.reveal {
                    let found = format!("Found: {}", some(r.found, r.bid.face));
                    painter.text(
                        centre + vec2(0.0, 40.0) * k,
                        Align2::CENTER_CENTER,
                        found,
                        text_strong(15.0 * k),
                        kit::pal::cyan(),
                    );
                } else if (view.odds || solo) && table.your.is_some() && !view.mine.is_empty() {
                    let hint = format!("Odds: {}", odds_word(odds(&view, bid.count, bid.face)));
                    painter.text(
                        centre + vec2(0.0, 40.0) * k,
                        Align2::CENTER_CENTER,
                        hint,
                        text_strong(14.0 * k),
                        kit::pal::amber(),
                    );
                }
            }
        }

        let mut say = line(table, &view);
        let mine = table
            .your
            .filter(|&s| !table.over && view.reveal.is_none() && view.turn == s);
        if let Some(left) = table.left_ms.filter(|_| mine.is_some()) {
            say = format!("{say}  {}s", left.div_ceil(1000));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(500));
        }
        let mut chosen = None;
        ui.vertical_centered(|ui| {
            if let Some(r) = &view.reveal {
                ui.label(
                    RichText::new(format!(
                        "Mr. Walrus: {}",
                        verdict(table.seats, table.your, r)
                    ))
                    .font(text_strong(16.0))
                    .color(kit::pal::amber()),
                );
            }
            ui.label(
                RichText::new(say)
                    .font(text(15.0))
                    .color(kit::pal::warm_white()),
            );
        });
        if let Some(seat) = mine {
            ui.add_space(space::S);
            let temper = table
                .seats
                .get(seat)
                .and_then(|s| s.dressed)
                .map(|d| d.buddy.temper);
            chosen = self.picker(ui, &view, temper);
        }
        ui.add_space(space::M);
        ui.label(
            RichText::new(RULES)
                .font(text(12.0))
                .color(kit::pal::muted()),
        );
        if kit::secondary_button(ui, "How to play", true) {
            self.step = Some(0);
        }

        // Tells fade and cups lift with nobody touching anything.
        if !self.tells.is_empty() || (view.reveal.is_some() && since < n as f64 * LIFT) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        chosen.and_then(|m| serde_json::to_value(m).ok())
    }
}

/// A small on/off switch with its words beside it.
fn switch(ui: &mut egui::Ui, on: &mut bool, words: &str) -> egui::Response {
    let by = kit::fit::flowing(ui);
    let galley =
        ui.painter()
            .layout_no_wrap(words.to_owned(), kit::text(14.0 * by), kit::pal::muted());
    let (rect, mut response) = ui.allocate_exact_size(
        egui::vec2(54.0 * by + galley.size().x, 24.0 * by),
        egui::Sense::click(),
    );
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, words));
    let pill = egui::Rect::from_min_size(rect.min, egui::vec2(44.0, 24.0) * by);
    let color = if *on {
        kit::accent()
    } else {
        kit::pal::muted()
    };
    let painter = ui.painter();
    painter.rect_stroke(
        pill,
        12.0 * by,
        egui::Stroke::new(1.5, if *on { color } else { kit::look().line }),
        egui::StrokeKind::Inside,
    );
    let knob = if *on {
        pill.right() - 12.0 * by
    } else {
        pill.left() + 12.0 * by
    };
    painter.circle_filled(egui::pos2(knob, pill.center().y), 7.5 * by, color);
    painter.galley(
        egui::pos2(
            pill.right() + 10.0 * by,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        kit::pal::muted(),
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
