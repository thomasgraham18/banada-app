//! Icefall: the chutes, the blocks, and the winner dancing on the pile.

use banada_core::buddy::Temper;
use banada_core::games_four::{chances, intent, landing, open_threes, View, COLS, ROWS};
use banada_ui::{self as kit, buddy as art, sprite::Pose, text, text_strong};
use eframe::egui::{
    self, pos2, vec2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind,
};
use serde_json::Value;

use super::chatter::{bubble, pick};
use super::{Screen, SeatFace, Seated};
use crate::shell::buddy;

/// Room above the chutes for the dancer and the block about to fall.
const TOP: f32 = 96.0;
const SIDE: f32 = 120.0;
/// Seconds a block takes to fall the whole way.
const FALL: f64 = 0.35;
/// Seconds a bubble stays.
const TALK: f64 = 3.5;

#[derive(Default)]
pub struct Icefall {
    /// The last block seen, and when it was first drawn.
    seen: Option<(u8, f64)>,
    /// How many blocks were down when the buddies last had a say.
    heard: Option<usize>,
    /// Each seat's bubble, and when it goes.
    said: [Option<(&'static str, f64)>; 2],
}

fn temper(face: &SeatFace) -> Option<Temper> {
    face.dressed.map(|d| d.buddy.temper)
}

/// What `seat`'s buddy says about the board as it now is; mostly nothing.
fn remark(
    view: &View,
    over: bool,
    winners: &[usize],
    seat: u8,
    temper: Temper,
) -> Option<&'static str> {
    let blocks = view.cells.iter().flatten().count();
    let seed =
        (blocks as u64) << 8 | u64::from(seat) << 4 | u64::from(view.last.unwrap_or(0)) << 16;
    if over {
        let won = winners.first()?;
        return Some(if *won == usize::from(seat) {
            pick(
                &[
                    "FOUR! Clear the roof, I'm dancing.",
                    "Stacked and sorted.",
                    "Tell the Walrus. Tell everyone.",
                ],
                seed,
            )
        } else if temper == Temper::Gremlin {
            "I was being polite."
        } else {
            pick(&["That one slipped.", "The ice is rigged."], seed)
        });
    }
    if blocks == 0 {
        return Some(match temper {
            Temper::Sleepy => "Is it my go? Wake me.",
            _ => pick(&["Blocks ready. Don't blink.", "I call the middle."], seed),
        });
    }
    // Only about the block that just fell.
    let last = usize::from(view.last?);
    let who = view.cells.get(last).copied().flatten()?;
    let mut before = view.cells.clone();
    before[last] = None;
    let made = open_threes(&view.cells, who) > open_threes(&before, who);
    // Chatty hears itself before anything else.
    if temper == Temper::Chatty && who != seat && !chances(&view.cells, seat).is_empty() {
        return Some("Ooh.");
    }
    if who == seat {
        if temper == Temper::Gremlin {
            // A grin for a double threat, and one in five is put on.
            let double = chances(&view.cells, seat).len() >= 2;
            let fake = !double && made && seed.is_multiple_of(5);
            if double || fake {
                return Some("*grins*");
            }
        }
        if temper == Temper::Brave && made {
            return Some("*puffs up*");
        }
        let three = temper == Temper::Chatty && made;
        if three {
            return Some("Three! Nobody look at my three!");
        }
        (made && pick(&["y", "n"], seed) == "y")
            .then(|| pick(&["Cold. Very cold.", "Saw that coming. Mostly."], seed >> 1))
    } else {
        (made && pick(&["y", "n"], seed) == "y").then(|| {
            if temper == Temper::Gremlin {
                "I was being polite."
            } else {
                pick(&["That one slipped.", "The ice is rigged."], seed >> 1)
            }
        })
    }
}

fn color(seat: u8) -> Color32 {
    if seat == 0 {
        kit::pal::cyan()
    } else {
        kit::pal::amber()
    }
}

/// An ice block: a rounded square with a shine and a small crack.
fn block(painter: &egui::Painter, rect: Rect, color: Color32, lit: bool, alpha: f32) {
    let color = color.gamma_multiply(alpha);
    let body = rect.shrink(rect.width() * 0.12);
    let round = body.width() * 0.22;
    painter.rect_filled(
        body,
        round,
        color.gamma_multiply(if lit { 0.45 } else { 0.18 }),
    );
    painter.rect_stroke(
        body,
        round,
        Stroke::new(if lit { 3.0 } else { 2.0 }, color),
        StrokeKind::Inside,
    );
    let at = |x: f32, y: f32| body.min + vec2(body.width() * x, body.height() * y);
    painter.line_segment([at(0.18, 0.48), at(0.48, 0.18)], Stroke::new(2.0, color));
    painter.add(Shape::line(
        vec![at(0.62, 0.82), at(0.70, 0.66), at(0.82, 0.62)],
        Stroke::new(1.0, color),
    ));
}

/// The line under the board.
fn line(table: &Seated, view: &View) -> String {
    let name = |s: usize| table.seats.get(s).map_or("", |f| f.name.as_str());
    let yours = |s: usize| table.your == Some(s);
    if table.over {
        return match table.winners.first() {
            Some(&s) if yours(s) => "Four in a line. You win!".to_owned(),
            Some(&s) => format!("Four in a line. {} wins.", name(s)),
            None => "The chutes are full. A draw.".to_owned(),
        };
    }
    if yours(view.turn) {
        "Your drop. Click a column, or press 1 to 7.".to_owned()
    } else {
        format!("{} is choosing.", name(view.turn))
    }
}

/// A player beside the board.
fn player(painter: &egui::Painter, face: &SeatFace, seat: u8, center: Pos2, turn: bool, k: f32) {
    if let Some(d) = &face.dressed {
        let size = 60.0 * k;
        let foot = buddy::standing(d, center + vec2(0.0, 30.0) * k, size);
        art::paint_buddy(
            painter,
            d,
            foot,
            size,
            Pose {
                flip: seat == 1,
                ..Default::default()
            },
        );
    }
    let name = if face.away {
        format!("{} (away)", face.name)
    } else {
        face.name.clone()
    };
    painter.text(
        center + vec2(0.0, 48.0) * k,
        egui::Align2::CENTER_CENTER,
        name,
        text_strong(14.0 * k),
        color(seat),
    );
    block(
        painter,
        Rect::from_center_size(center + vec2(0.0, 82.0) * k, vec2(34.0, 34.0) * k),
        color(seat),
        turn,
        1.0,
    );
    if turn {
        painter.text(
            center + vec2(0.0, 112.0) * k,
            egui::Align2::CENTER_CENTER,
            "to drop",
            text(12.0 * k),
            kit::pal::muted(),
        );
    }
}

impl Screen for Icefall {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let view: View = serde_json::from_value(table.view.clone()).unwrap_or_default();
        let width = ui.available_width();
        let room = ui.available_height() - TOP - 44.0;
        let cell = ((width - 2.0 * SIDE) / COLS as f32)
            .min(room / ROWS as f32)
            .clamp(28.0, 130.0);
        let (area, _) =
            ui.allocate_exact_size(vec2(width, TOP + cell * ROWS as f32 + 8.0), Sense::hover());
        let board = Rect::from_min_size(
            pos2(area.center().x - cell * COLS as f32 / 2.0, area.top() + TOP),
            vec2(cell * COLS as f32, cell * ROWS as f32),
        );
        let painter = ui.painter_at(area);
        // The two players grow with the blocks.
        let k = (cell / 66.0).clamp(1.0, 1.6);
        let now = ui.input(|i| i.time);
        let at = |i: usize| {
            Rect::from_min_size(
                pos2(
                    board.left() + (i % COLS) as f32 * cell,
                    board.bottom() - (i / COLS + 1) as f32 * cell,
                ),
                vec2(cell, cell),
            )
        };

        let mine = table.your.filter(|&s| !table.over && view.turn == s);
        let mut chosen = None;
        for col in 0..COLS {
            let chute = Rect::from_min_size(
                pos2(board.left() + col as f32 * cell, board.top() - cell),
                vec2(cell, board.height() + cell),
            );
            let response = ui.interact(chute, ui.scope_id().with(("chute", col)), Sense::click());
            let Some((seat, open)) = mine.zip(landing(&view.cells, col)) else {
                continue;
            };
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Column {}", col + 1))
            });
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                block(
                    &painter,
                    Rect::from_center_size(
                        pos2(chute.center().x, board.top() - cell / 2.0),
                        vec2(cell, cell),
                    ),
                    color(seat as u8),
                    true,
                    0.9,
                );
                painter.circle_stroke(
                    at(open).center(),
                    cell * 0.34,
                    Stroke::new(2.0, color(seat as u8)),
                );
            }
            let key = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
            ][col];
            if response.clicked() || ui.input(|i| i.key_pressed(key)) {
                chosen = Some(col);
            }
        }

        // A block seen for the first time falls into place.
        if self.seen.map(|s| s.0) != view.last {
            self.seen = view.last.map(|c| (c, now));
        }
        let ice = kit::pal::muted().gamma_multiply(0.6);
        painter.rect_stroke(
            board.expand(5.0),
            10.0,
            Stroke::new(2.0, ice),
            StrokeKind::Outside,
        );
        for i in 0..COLS * ROWS {
            painter.circle_stroke(
                at(i).center(),
                cell * 0.38,
                Stroke::new(1.0, ice.gamma_multiply(0.6)),
            );
            let Some(seat) = view.cells.get(i).copied().flatten() else {
                continue;
            };
            let mut rect = at(i);
            if let Some((c, since)) = self.seen.filter(|s| usize::from(s.0) == i && table.moves) {
                let t = ((now - since) / FALL).min(1.0) as f32;
                if t < 1.0 {
                    let from = board.top() - cell / 2.0;
                    rect = Rect::from_center_size(
                        pos2(
                            rect.center().x,
                            from + (at(usize::from(c)).center().y - from) * t * t,
                        ),
                        rect.size(),
                    );
                    ui.ctx().request_repaint();
                }
            }
            block(
                &painter,
                rect,
                color(seat),
                view.line.contains(&(i as u8)),
                1.0,
            );
        }
        // Icicles under the top edge.
        for k in 0..COLS * 2 {
            let x = board.left() + (k as f32 + 0.5) * cell / 2.0;
            let long = if k % 3 == 0 { 12.0 } else { 6.0 };
            painter.add(Shape::line(
                vec![
                    pos2(x - 3.0, board.top() - 5.0),
                    pos2(x, board.top() - 5.0 + long),
                    pos2(x + 3.0, board.top() - 5.0),
                ],
                Stroke::new(1.0, ice),
            ));
        }

        for (seat, x) in [
            (0u8, board.left() - SIDE / 2.0),
            (1, board.right() + SIDE / 2.0),
        ] {
            if let Some(face) = table.seats.get(usize::from(seat)) {
                player(
                    &painter,
                    face,
                    seat,
                    pos2(x, board.center().y - 40.0 * k),
                    !table.over && view.turn == usize::from(seat),
                    k,
                );
            }
        }

        // The buddies talk, now and then, and give themselves away.
        let blocks = view.cells.iter().flatten().count();
        let key = blocks * 2 + usize::from(table.over);
        if self.heard != Some(key) {
            self.heard = Some(key);
            for (seat, face) in table.seats.iter().take(2).enumerate() {
                let line = temper(face)
                    .filter(|_| face.buddy)
                    .and_then(|t| remark(&view, table.over, table.winners, seat as u8, t));
                if let Some(line) = line {
                    self.said[seat] = Some((line, if table.over { f64::MAX } else { now + TALK }));
                } else if table.over || blocks == 0 {
                    self.said[seat] = None;
                }
            }
        }
        for (seat, x) in [
            (0usize, board.left() - SIDE / 2.0),
            (1, board.right() + SIDE / 2.0),
        ] {
            let Some(face) = table.seats.get(seat).filter(|f| f.buddy) else {
                continue;
            };
            let mouth = pos2(x, board.center().y - 76.0 * k);
            let turn = !table.over && view.turn == seat;
            let held = self.said[seat].filter(|s| now < s.1).map(|s| s.0);
            let yawn = (turn && temper(face) == Some(Temper::Sleepy) && blocks % 4 >= 2)
                .then_some("*yaaawn*");
            if let Some(line) = held.or(yawn) {
                bubble(&painter, mouth, line, color(seat as u8));
                if held.is_some() && !table.over {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(500));
                }
            }
            // A nosy one's eyes go where its block will.
            if let (true, Some(d), Some(salt)) = (
                turn && temper(face) == Some(Temper::Nosy),
                face.dressed,
                view.salt,
            ) {
                let col = intent(&view.cells, seat as u8, view.last, d.stage as u8, salt);
                let spot = pos2(
                    board.left() + (f32::from(col) + 0.5) * cell,
                    board.top() - cell / 2.0,
                );
                for way in [-6.0, 6.0] {
                    painter.circle_stroke(
                        spot + vec2(way, 0.0),
                        5.0,
                        Stroke::new(1.5, kit::pal::warm_white()),
                    );
                    painter.circle_filled(spot + vec2(way, 2.0), 2.0, color(seat as u8));
                }
            }
        }

        // The winner climbs on top of the pile and dances.
        if let Some((seat, d)) = table
            .winners
            .first()
            .filter(|_| table.over)
            .and_then(|&s| table.seats.get(s)?.dressed.map(|d| (s, d)))
        {
            let top = view
                .line
                .iter()
                .map(|&c| usize::from(c))
                .max_by_key(|c| c / COLS)
                .unwrap_or(COLS * (ROWS - 1) + 3);
            let size = 74.0;
            let beat = if table.moves { (now * 7.0) as f32 } else { 0.0 };
            let hop = beat.sin().abs() * 9.0;
            let ground = pos2(at(top).center().x, board.top() - 6.0 - hop);
            let pose = Pose {
                flip: seat == 1,
                angle: (beat * 0.5).sin() * 0.14,
                scale: vec2(1.0 - 0.06 * beat.cos(), 1.0 + 0.06 * beat.cos()),
                ..Default::default()
            };
            art::paint_buddy(&painter, &d, buddy::standing(&d, ground, size), size, pose);
            for way in [-1.0f32, 1.0] {
                for k in 0..3 {
                    let from =
                        ground + vec2(way * (44.0 + 3.0 * k as f32), -20.0 - 16.0 * k as f32);
                    painter.line_segment(
                        [from, from + vec2(way * 12.0, -4.0)],
                        Stroke::new(2.0, color(seat as u8)),
                    );
                }
            }
            if table.moves {
                ui.ctx().request_repaint();
            }
        }

        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            let mut say = line(table, &view);
            if let Some(left) = table.left_ms.filter(|_| mine.is_some()) {
                say = format!("{say}  {}s", left.div_ceil(1000));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(500));
            }
            ui.label(
                RichText::new(say)
                    .font(text(15.0))
                    .color(kit::pal::warm_white()),
            );
        });
        chosen.map(Value::from)
    }
}
