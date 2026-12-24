//! Under the Ice: the two lakes, the creatures, and the holes drilled in them.

use banada_core::buddy::Temper;
use banada_core::games_fleet::{fits, shuffle, Ship, View, LENS, NAMES, SIDE};
use banada_ui::{self as kit, buddy as art, sprite::Pose, text, text_strong};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2,
};
use serde_json::{json, Value};

use super::chatter::{bubble, pick};
use super::{Screen, SeatFace, Seated};
use crate::shell::buddy;

/// Room above a lake for the name and the buddy, and beside it for numbers.
const TOP: f32 = 82.0;
const EDGE: f32 = 18.0;
const GAP: f32 = 24.0;
/// Room below the lake for the letters and the four creatures.
const BOTTOM: f32 = 70.0;
/// Seconds a bubble stays, and a nosy buddy's eyes rest.
const TALK: f64 = 3.5;
const GLANCE: f64 = 2.0;

#[derive(Default)]
pub struct Lake {
    /// Your creatures while you arrange them.
    hiding: Vec<Ship>,
    /// The creature being dragged, and which of its cells is held.
    held: Option<(usize, u8)>,
    /// The cell picked to drill.
    picked: Option<u8>,
    /// The time left last told, what had happened by then, and when it was.
    clock: Option<((u64, usize), f64)>,
    /// The creatures were sent because the time ran short.
    hurried: bool,
    /// How many holes there were when the buddies last had a say.
    heard: Option<(usize, bool)>,
    /// Each seat's bubble, and when it goes.
    said: [Option<(String, f64)>; 2],
    /// When the game's first drill was waited on.
    began: Option<f64>,
}

/// What `seat`'s buddy says, or shows, about the lakes as they now are.
fn remark(
    view: &View,
    over: bool,
    winners: &[usize],
    seat: usize,
    temper: Temper,
) -> Option<String> {
    let drilled = view.holes[0].len() + view.holes[1].len();
    let seed = (drilled as u64) << 4 | seat as u64;
    let say = |s: &str| Some(s.to_owned());
    if over {
        return match winners.first() {
            Some(&w) if w == seat => say(pick(
                &[
                    "Whole lake, wide awake.",
                    "All four up. Somebody get them a blanket.",
                    "The Walrus owes me shells.",
                ],
                seed,
            )),
            _ => say("Fine. I'll move the lake."),
        };
    }
    let Some(lake) = view.last else {
        return say(pick(
            &[
                "Shh. They're sleeping down there.",
                "Drill's warm. Where first?",
                "My Kraken is hidden SO well. I mean. What Kraken.",
            ],
            seed,
        ));
    };
    let hole = *view.holes.get(lake)?.last()?;
    let up = view.surfaced[lake].iter().find(|s| s.covers(hole.cell));
    let odd = |n: u64| pick(&["y", "n", "n", "n"][..n as usize], seed ^ 0x55) == "y";
    if lake == seat {
        // Drilled by the other: the face gives things away first.
        if let Some(tell) = view.tell.as_ref() {
            let splashes = view.holes[seat].iter().filter(|h| !h.bite).count();
            match temper {
                Temper::Sleepy if tell.near && odd(2) => return say("!! I'm up. I'm up."),
                // One flinch in three is put on: near misses come about a
                // third of the time, so a far splash fools seldom.
                Temper::Gremlin if tell.near => return say("Eep!"),
                Temper::Gremlin
                    if !hole.bite && pick(&["y", "n", "n", "n", "n", "n"], seed) == "y" =>
                {
                    return say("Eep!")
                }
                Temper::Chatty if !hole.bite && splashes == 3 => {
                    return Some(format!("Row {} is empty. Totally empty.", tell.row + 1))
                }
                _ => {}
            }
        }
        return match up {
            Some(s) if s.len == 2 => say("They found the Seal. Poor Seal."),
            Some(_) => say("That was a lucky hole."),
            None => None,
        };
    }
    match up {
        Some(s) if s.len == 5 => say("The big one! Tell me it's the big one."),
        Some(_) => say("Up it comes!"),
        None => (hole.bite && odd(3)).then(|| "Bite! Something's down there.".to_owned()),
    }
}

fn dice(n: u32) -> u32 {
    let mut bytes = [0; 8];
    let _ = getrandom::fill(&mut bytes);
    (u64::from_le_bytes(bytes) % u64::from(n.max(1))) as u32
}

fn color(len: u8) -> Color32 {
    match len {
        5 => kit::pal::violet(),
        4 => kit::pal::cyan(),
        3 => kit::pal::mint(),
        _ => kit::pal::amber(),
    }
}

fn cell_name(cell: u8) -> String {
    let (col, row) = (usize::from(cell) % SIDE, usize::from(cell) / SIDE);
    format!("{}{}", char::from(b'A' + col as u8), row + 1)
}

/// Where a lake is drawn.
#[derive(Clone, Copy)]
struct Grid {
    at: Pos2,
    cell: f32,
}

impl Grid {
    fn rect(self) -> Rect {
        Rect::from_min_size(self.at, Vec2::splat(self.cell * SIDE as f32))
    }

    fn square(self, cell: u8) -> Rect {
        let (col, row) = (usize::from(cell) % SIDE, usize::from(cell) / SIDE);
        Rect::from_min_size(
            self.at + vec2(col as f32, row as f32) * self.cell,
            Vec2::splat(self.cell),
        )
    }

    fn under(self, p: Pos2) -> Option<u8> {
        let v = (p - self.at) / self.cell;
        let inside = (0.0..SIDE as f32).contains(&v.x) && (0.0..SIDE as f32).contains(&v.y);
        inside.then(|| (v.y as usize * SIDE + v.x as usize) as u8)
    }

    fn span(self, ship: Ship) -> Rect {
        let along = self.cell * f32::from(ship.len);
        let size = if ship.down {
            vec2(self.cell, along)
        } else {
            vec2(along, self.cell)
        };
        Rect::from_min_size(self.square(ship.cell).min, size)
    }

    fn water(self, painter: &egui::Painter) {
        let ice = kit::pal::muted().gamma_multiply(0.5);
        painter.rect_stroke(
            self.rect().expand(3.0),
            8.0,
            Stroke::new(2.0, ice),
            StrokeKind::Outside,
        );
        for i in 0..(SIDE * SIDE) as u8 {
            painter.rect_stroke(
                self.square(i).shrink(1.5),
                3.0,
                Stroke::new(1.0, ice.gamma_multiply(0.6)),
                StrokeKind::Inside,
            );
        }
        for i in 0..SIDE {
            let off = (i as f32 + 0.5) * self.cell;
            let letter = char::from(b'A' + i as u8);
            painter.text(
                pos2(self.at.x + off, self.rect().bottom() + 11.0),
                Align2::CENTER_CENTER,
                letter,
                text(11.0),
                kit::pal::muted(),
            );
            painter.text(
                pos2(self.at.x - 11.0, self.at.y + off),
                Align2::CENTER_CENTER,
                i + 1,
                text(11.0),
                kit::pal::muted(),
            );
        }
    }
}

/// A creature as a line drawing filling `rect`, head first.
fn creature(painter: &egui::Painter, rect: Rect, len: u8, down: bool, color: Color32) {
    let wide = if down { rect.width() } else { rect.height() };
    let long = if down { rect.height() } else { rect.width() };
    // `u` runs along it from 0 to 1, `v` across it from -0.5 to 0.5.
    let at = |u: f32, v: f32| {
        if down {
            pos2(rect.center().x + v * wide, rect.top() + u * long)
        } else {
            pos2(rect.left() + u * long, rect.center().y + v * wide)
        }
    };
    let pen = Stroke::new(1.8, color);
    let path = |points: &[(f32, f32)]| {
        painter.add(Shape::line(
            points.iter().map(|&(u, v)| at(u, v)).collect(),
            pen,
        ));
    };
    let oval = |from: f32, to: f32, half: f32| {
        let points = (0..=24).map(|i| {
            let a = i as f32 / 24.0 * std::f32::consts::TAU;
            at(
                (from + to) / 2.0 + (to - from) / 2.0 * a.cos(),
                half * a.sin(),
            )
        });
        painter.add(Shape::line(points.collect(), pen));
    };
    let eye = |u: f32, v: f32| {
        painter.circle_filled(at(u, v), (wide * 0.06).max(1.5), color);
    };
    match len {
        5 => {
            oval(0.03, 0.36, 0.38);
            eye(0.12, -0.13);
            eye(0.12, 0.13);
            for (k, v) in [-0.24f32, 0.0, 0.24].into_iter().enumerate() {
                let wave: Vec<(f32, f32)> = (0..=16)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        (0.34 + 0.62 * t, v + (t * 9.0 + k as f32 * 2.0).sin() * 0.11)
                    })
                    .collect();
                path(&wave);
            }
        }
        4 => {
            path(&[
                (0.03, 0.05),
                (0.3, -0.22),
                (0.45, -0.2),
                (0.56, -0.44),
                (0.6, -0.17),
                (0.82, -0.05),
                (0.96, -0.34),
                (0.9, 0.02),
                (0.96, 0.32),
                (0.8, 0.12),
                (0.45, 0.3),
                (0.03, 0.05),
            ]);
            path(&[
                (0.04, 0.07),
                (0.09, 0.17),
                (0.12, 0.07),
                (0.17, 0.2),
                (0.2, 0.08),
            ]);
            eye(0.17, -0.08);
        }
        3 => {
            oval(0.34, 0.86, 0.3);
            path(&[
                (0.86, 0.0),
                (0.97, -0.24),
                (0.93, 0.0),
                (0.97, 0.24),
                (0.86, 0.0),
            ]);
            path(&[(0.34, 0.0), (0.03, -0.12)]);
            for u in [0.11, 0.18, 0.25] {
                path(&[(u, -0.14), (u + 0.03, -0.02)]);
            }
            eye(0.45, -0.08);
        }
        _ => {
            oval(0.08, 0.92, 0.28);
            eye(0.22, -0.09);
            for v in [0.04, 0.14] {
                path(&[(0.14, v), (0.01, v * 2.2)]);
            }
            path(&[(0.6, 0.27), (0.7, 0.44), (0.76, 0.25)]);
        }
    }
}

/// A creature come up through the ice: cracks round it and a cross eyebrow.
fn surfaced(painter: &egui::Painter, grid: Grid, ship: Ship) {
    let rect = grid.span(ship);
    let ink = color(ship.len);
    painter.rect_filled(rect.shrink(1.0), 6.0, ink.gamma_multiply(0.14));
    creature(painter, rect.shrink(2.0), ship.len, ship.down, ink);
    let c = grid.cell;
    for (corner, way) in [
        (rect.left_top(), vec2(-1.0, -1.0)),
        (rect.right_top(), vec2(1.0, -1.0)),
        (rect.left_bottom(), vec2(-1.0, 1.0)),
        (rect.right_bottom(), vec2(1.0, 1.0)),
    ] {
        painter.add(Shape::line(
            vec![
                corner,
                corner + way * vec2(c * 0.14, c * 0.05),
                corner + way * c * 0.2,
            ],
            Stroke::new(1.0, kit::pal::warm_white()),
        ));
    }
    let head = grid.square(ship.cell);
    painter.line_segment(
        [
            head.left_top() + vec2(c * 0.2, c * 0.1),
            head.left_top() + vec2(c * 0.55, c * 0.24),
        ],
        Stroke::new(2.0, ink),
    );
}

/// A drilled cell: a jagged hole for a bite, a ring and drops for a splash.
fn hole(painter: &egui::Painter, rect: Rect, bite: bool, fresh: bool) {
    let (mid, c) = (rect.center(), rect.width());
    let width = if fresh { 2.5 } else { 1.5 };
    if bite {
        let points = (0..14).map(|i| {
            let a = i as f32 / 14.0 * std::f32::consts::TAU;
            mid + vec2(a.cos(), a.sin()) * c * if i % 2 == 0 { 0.38 } else { 0.24 }
        });
        painter.add(Shape::closed_line(
            points.collect(),
            Stroke::new(width, kit::pal::amber()),
        ));
    } else {
        let water = kit::pal::cyan().gamma_multiply(if fresh { 1.0 } else { 0.6 });
        painter.circle_stroke(mid, c * 0.18, Stroke::new(width, water));
        for v in [vec2(-0.3, -0.18), vec2(0.0, -0.34), vec2(0.3, -0.18)] {
            painter.circle_filled(mid + v * c, c * 0.05, water);
        }
    }
}

/// The four creatures under a lake, lit once surfaced.
fn roll_call(painter: &egui::Painter, grid: Grid, up: &[Ship]) {
    let each = grid.rect().width() / LENS.len() as f32;
    for (i, (len, name)) in LENS.into_iter().zip(NAMES).enumerate() {
        let mid = pos2(
            grid.at.x + (i as f32 + 0.5) * each,
            grid.rect().bottom() + 36.0,
        );
        let lit = up.iter().any(|s| s.len == len);
        let ink = if lit {
            color(len)
        } else {
            kit::pal::muted().gamma_multiply(0.6)
        };
        creature(
            painter,
            Rect::from_center_size(mid, vec2(each * 0.14 * f32::from(len), 16.0)),
            len,
            false,
            ink,
        );
        painter.text(
            mid + vec2(0.0, 17.0),
            Align2::CENTER_CENTER,
            name,
            text(10.0),
            ink,
        );
    }
}

/// The name and the buddy on the ice at the top of their own lake.
fn owner(painter: &egui::Painter, grid: Grid, face: &SeatFace, title: &str, turn: bool, hop: f32) {
    let top = grid.at.y - 6.0;
    let mut left = grid.at.x;
    if let Some(d) = &face.dressed {
        let size = 56.0;
        art::paint_buddy(
            painter,
            d,
            buddy::standing(d, pos2(left + 30.0, top - hop), size),
            size,
            Pose::default(),
        );
        left += 66.0;
    }
    let ink = if turn {
        kit::pal::warm_white()
    } else {
        kit::pal::muted()
    };
    painter.text(
        pos2(left, top - 30.0),
        Align2::LEFT_CENTER,
        title,
        text_strong(14.0),
        ink,
    );
    if face.away {
        painter.text(
            pos2(left, top - 12.0),
            Align2::LEFT_CENTER,
            "away",
            text(11.0),
            kit::pal::muted(),
        );
    } else if turn {
        painter.text(
            pos2(left, top - 12.0),
            Align2::LEFT_CENTER,
            "drilling",
            text(11.0),
            kit::pal::amber(),
        );
    }
}

impl Lake {
    /// Seconds left, counted down from what was last told.
    fn left(&mut self, ui: &egui::Ui, view: &View) -> Option<u64> {
        let told = view.left_ms?;
        let now = ui.input(|i| i.time);
        let key = (
            told,
            view.holes[0].len()
                + view.holes[1].len()
                + usize::from(view.ready[0])
                + usize::from(view.ready[1]),
        );
        if self.clock.map(|c| c.0) != Some(key) {
            self.clock = Some((key, now));
        }
        let since = self.clock.map_or(0.0, |c| now - c.1);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
        Some(told.saturating_sub((since * 1000.0) as u64))
    }

    /// Turn creature `i` round, sliding it back into the lake if need be.
    fn turn_round(&mut self, i: usize) {
        let Some(&ship) = self.hiding.get(i) else {
            return;
        };
        let mut others = self.hiding.clone();
        others.remove(i);
        let (col, row) = (usize::from(ship.cell) % SIDE, usize::from(ship.cell) / SIDE);
        let room = SIDE - usize::from(ship.len);
        let down = !ship.down;
        let (col, row) = if down {
            (col, row.min(room))
        } else {
            (col.min(room), row)
        };
        // The nearest free place to where it was.
        let near = (0..SIDE * SIDE)
            .map(|c| Ship {
                cell: c as u8,
                len: ship.len,
                down,
            })
            .filter(|&s| fits(s, &others))
            .min_by_key(|s| {
                (usize::from(s.cell) % SIDE).abs_diff(col)
                    + (usize::from(s.cell) / SIDE).abs_diff(row)
            });
        if let Some(s) = near {
            self.hiding[i] = s;
        }
    }

    /// Arrange the creatures, then Ready.
    fn hide(&mut self, ui: &mut egui::Ui, view: &View) -> Option<Value> {
        if self.hiding.is_empty() {
            self.hiding = shuffle(&mut dice);
        }
        let left = self.left(ui, view);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Hide your creatures under the ice.")
                    .font(text_strong(16.0))
                    .color(kit::pal::warm_white()),
            );
            ui.label(
                RichText::new("Drag to move. Right-click or press R to turn.")
                    .font(text(13.0))
                    .color(kit::pal::muted()),
            );
        });
        let cell = ((ui.available_height() - 110.0) / SIDE as f32)
            .min((ui.available_width() - 2.0 * EDGE) / SIDE as f32)
            .clamp(28.0, 96.0);
        let size = cell * SIDE as f32;
        let (area, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), size + 30.0), Sense::hover());
        let grid = Grid {
            at: pos2(area.center().x - size / 2.0, area.top() + 8.0),
            cell,
        };
        let response = ui.interact(
            grid.rect(),
            ui.scope_id().with("hiding"),
            Sense::click_and_drag(),
        );
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let under = |ships: &[Ship], p: Option<Pos2>| {
            let c = grid.under(p?)?;
            ships.iter().position(|s| s.covers(c)).map(|i| (i, c))
        };
        if response.drag_started() {
            self.held =
                under(&self.hiding, ui.input(|i| i.pointer.press_origin())).map(|(i, c)| {
                    let s = self.hiding[i];
                    (i, (c - s.cell) / if s.down { SIDE as u8 } else { 1 })
                });
        }
        // Where the dragged creature would land.
        let drop = self.held.and_then(|(i, grip)| {
            let c = grid.under(pointer?)?;
            let s = self.hiding[i];
            let (col, row) = (usize::from(c) % SIDE, usize::from(c) / SIDE);
            let (col, row) = if s.down {
                (col, row.checked_sub(usize::from(grip))?)
            } else {
                (col.checked_sub(usize::from(grip))?, row)
            };
            let ship = Ship {
                cell: (row * SIDE + col) as u8,
                ..s
            };
            let mut others = self.hiding.clone();
            others.remove(i);
            Some((i, ship, fits(ship, &others)))
        });
        if response.drag_stopped() {
            if let Some((i, ship, true)) = drop {
                self.hiding[i] = ship;
            }
            self.held = None;
        }
        let over = under(&self.hiding, pointer).map(|u| u.0);
        if response.secondary_clicked() || ui.input(|i| i.key_pressed(egui::Key::R)) {
            if let Some(i) = self.held.map(|h| h.0).or(over) {
                self.turn_round(i);
            }
        }
        if over.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        let painter = ui.painter_at(area);
        grid.water(&painter);
        for (i, &s) in self.hiding.iter().enumerate() {
            let faded = if self.held.is_some_and(|h| h.0 == i) {
                0.4
            } else {
                1.0
            };
            painter.rect_stroke(
                grid.span(s).shrink(2.0),
                6.0,
                Stroke::new(1.0, color(s.len).gamma_multiply(0.5 * faded)),
                StrokeKind::Inside,
            );
            creature(
                &painter,
                grid.span(s).shrink(3.0),
                s.len,
                s.down,
                color(s.len).gamma_multiply(faded),
            );
        }
        if let Some((_, ship, ok)) = drop {
            let ink = if ok {
                color(ship.len)
            } else {
                kit::pal::error()
            };
            for c in ship.cells() {
                painter.rect_filled(grid.square(c).shrink(3.0), 4.0, ink.gamma_multiply(0.3));
            }
        }

        let mut ready = false;
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() / 2.0 - 90.0).max(0.0));
            if kit::secondary_button(ui, "Shuffle", true) {
                self.hiding = shuffle(&mut dice);
                self.held = None;
            }
            ready = kit::primary_button(ui, "Ready", true);
        });
        if let Some(left) = left {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(format!("{}s", left.div_ceil(1000)))
                        .font(text(13.0))
                        .color(kit::pal::muted()),
                )
            });
        }
        // Out of time: hide them as they lie.
        let hurry = !self.hurried && left.is_some_and(|l| l < 2000);
        self.hurried |= hurry;
        (ready || hurry).then(|| json!({ "Place": self.hiding }))
    }
}

/// The line under the lakes.
fn line(table: &Seated, view: &View) -> String {
    let name = |s: usize| table.seats.get(s).map_or("", |f| f.name.as_str());
    if table.over {
        return match table.winners.first() {
            Some(&s) if table.your == Some(s) && view.surfaced[1 - s].len() == LENS.len() => {
                "All four up. You win!".to_owned()
            }
            Some(&s) if table.your == Some(s) => "You win!".to_owned(),
            Some(&s) => format!("{} wins.", name(s)),
            None => String::new(),
        };
    }
    if !view.ready[0] || !view.ready[1] {
        let waiting = if view.ready[0] { 1 } else { 0 };
        return format!("Waiting for {} to hide their creatures.", name(waiting));
    }
    // What the last drill found.
    let found = view.last.and_then(|lake| {
        let h = view.holes[lake].last()?;
        let what = match view.surfaced[lake].iter().find(|s| s.covers(h.cell)) {
            Some(s) => format!(
                "The {} surfaces!",
                NAMES[LENS.iter().position(|&l| l == s.len).unwrap_or(0)]
            ),
            None if h.bite => "Bite!".to_owned(),
            None => "Splash.".to_owned(),
        };
        Some(format!("{}: {what} ", cell_name(h.cell)))
    });
    let next = if table.your == Some(view.turn) {
        "Your turn. Pick a hole on the big lake.".to_owned()
    } else {
        format!("{} is drilling.", name(view.turn))
    };
    found.unwrap_or_default() + &next
}

impl Screen for Lake {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let view: View = serde_json::from_value(table.view.clone()).unwrap_or_default();
        if !table.over && table.your.is_some_and(|s| s < 2 && !view.ready[s]) {
            // A new game.
            (self.heard, self.said, self.began) = (None, Default::default(), None);
            return self.hide(ui, &view);
        }
        self.hurried = false;
        let left = self.left(ui, &view);
        // Your lake is on the right, the one you drill on the left, larger.
        let me = table.your.unwrap_or(0).min(1);
        let them = 1 - me;
        let fixed = 2.0 * EDGE + GAP;
        let wide = (ui.available_width() - fixed) / (SIDE as f32 * 1.7);
        let tall = (ui.available_height() - TOP - BOTTOM - 80.0) / SIDE as f32;
        let big = wide.min(tall).clamp(22.0, 90.0);
        let small = big * 0.7;
        let (w1, w2) = (big * SIDE as f32, small * SIDE as f32);
        let (area, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), TOP + w1 + BOTTOM),
            Sense::hover(),
        );
        let x = area.center().x - (w1 + w2 + fixed) / 2.0 + EDGE;
        let theirs = Grid {
            at: pos2(x, area.top() + TOP),
            cell: big,
        };
        let yours = Grid {
            at: pos2(x + w1 + GAP + EDGE, area.top() + TOP),
            cell: small,
        };
        let painter = ui.painter_at(area);
        let now = ui.input(|i| i.time);

        let both = view.ready[0] && view.ready[1];
        let mine = table
            .your
            .filter(|&s| !table.over && both && view.turn == s)
            .is_some();
        let open = |c: u8| !view.holes[them].iter().any(|h| h.cell == c);
        self.picked = self.picked.filter(|&c| mine && open(c));
        let mut drill = None;

        for (seat, grid) in [(them, theirs), (me, yours)] {
            grid.water(&painter);
            if seat == me && table.your.is_some() {
                for &s in &view.ships {
                    creature(
                        &painter,
                        grid.span(s).shrink(3.0),
                        s.len,
                        s.down,
                        color(s.len).gamma_multiply(0.75),
                    );
                }
            }
            for &s in &view.surfaced[seat] {
                surfaced(&painter, grid, s);
            }
            let fresh = view.holes[seat].last().filter(|_| view.last == Some(seat));
            for &h in &view.holes[seat] {
                hole(&painter, grid.square(h.cell), h.bite, fresh == Some(&h));
            }
            roll_call(&painter, grid, &view.surfaced[seat]);
            if let Some(face) = table.seats.get(seat) {
                let title = if table.your == Some(seat) {
                    "Your lake".to_owned()
                } else if face.name.ends_with('s') {
                    format!("{}' lake", face.name)
                } else {
                    format!("{}'s lake", face.name)
                };
                let turn = !table.over && both && view.turn == seat;
                let won = table.over && table.winners.first() == Some(&seat) && table.moves;
                let hop = if won {
                    ((now * 7.0) as f32).sin().abs() * 9.0
                } else {
                    0.0
                };
                if won {
                    ui.ctx().request_repaint();
                }
                owner(&painter, grid, face, &title, turn, hop);
            }
        }

        // The buddies talk, now and then, and give themselves away.
        let drilled = view.holes[0].len() + view.holes[1].len();
        if both && self.heard != Some((drilled, table.over)) {
            self.heard = Some((drilled, table.over));
            self.began = (drilled == 0).then_some(now);
            for (seat, face) in table.seats.iter().take(2).enumerate() {
                let temper = face.dressed.map(|d| d.buddy.temper).filter(|_| face.buddy);
                let line = temper.and_then(|t| remark(&view, table.over, table.winners, seat, t));
                if let Some(line) = line {
                    self.said[seat] = Some((line, if table.over { f64::MAX } else { now + TALK }));
                } else if table.over || drilled == 0 {
                    self.said[seat] = None;
                }
            }
        }
        for (seat, grid) in [(them, theirs), (me, yours)] {
            let Some(face) = table.seats.get(seat).filter(|f| f.buddy) else {
                continue;
            };
            let temper = face.dressed.map(|d| d.buddy.temper);
            let mouth = pos2(grid.at.x + 30.0, grid.at.y - 56.0);
            if let Some((line, until)) = self.said[seat].as_ref().filter(|s| now < s.1) {
                bubble(&painter, mouth, line, kit::pal::cyan());
                if *until < f64::MAX {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(500));
                }
            } else if temper == Some(Temper::Sleepy) && !table.over {
                painter.text(
                    mouth + vec2(20.0, 8.0),
                    Align2::LEFT_CENTER,
                    "z z z",
                    text(12.0),
                    kit::pal::muted(),
                );
            }
            // A nosy one looks at its own Kraken before the first hole.
            let fresh = self.began.is_some_and(|t| now - t < GLANCE);
            if let Some(tell) = view
                .tell
                .as_ref()
                .filter(|_| seat == them && fresh && temper == Some(Temper::Nosy))
            {
                let half = SIDE as f32 / 2.0 * grid.cell;
                let spot = grid.at
                    + vec2(
                        f32::from(tell.kraken % 2) + 0.5,
                        f32::from(tell.kraken / 2) + 0.5,
                    ) * half;
                for way in [-9.0, 9.0] {
                    painter.circle_stroke(
                        spot + vec2(way, 0.0),
                        7.0,
                        Stroke::new(1.5, kit::pal::warm_white()),
                    );
                    painter.circle_filled(spot + vec2(way, 2.0), 2.5, kit::pal::warm_white());
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(200));
            }
        }

        if mine {
            for c in (0..(SIDE * SIDE) as u8).filter(|&c| open(c)) {
                let response = ui.interact(
                    theirs.square(c),
                    ui.scope_id().with(("drill", c)),
                    Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("Cell {}", cell_name(c)),
                    )
                });
                if response.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    painter.rect_filled(
                        theirs.square(c).shrink(2.0),
                        4.0,
                        kit::pal::cyan().gamma_multiply(0.2),
                    );
                }
                if response.clicked() {
                    self.picked = Some(c);
                }
                if response.double_clicked() {
                    drill = Some(c);
                }
            }
            if let Some(c) = self.picked {
                painter.rect_stroke(
                    theirs.square(c).shrink(1.0),
                    4.0,
                    Stroke::new(2.5, kit::pal::warm_white()),
                    StrokeKind::Inside,
                );
            }
        }

        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            let mut say = line(table, &view);
            if let Some(left) = left.filter(|_| mine) {
                say = format!("{say}  {}s", left.div_ceil(1000));
            }
            ui.label(
                RichText::new(say)
                    .font(text(15.0))
                    .color(kit::pal::warm_white()),
            );
            if mine {
                let label = self
                    .picked
                    .map_or_else(|| "Drill".to_owned(), |c| format!("Drill {}", cell_name(c)));
                if kit::primary_button(ui, &label, self.picked.is_some()) {
                    drill = self.picked;
                }
            }
        });
        drill.map(|c| {
            self.picked = None;
            json!({ "Drill": c })
        })
    }
}
