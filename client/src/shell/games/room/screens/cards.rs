//! Whiteout: the pile in the middle, the others round the top, your hand below.

use banada_core::{
    buddy::Temper,
    games_cards::{Card, Face, Move, View, COLOURS, STORM_END},
};
use banada_ui::{self as kit, buddy as art, sprite::Pose, text, text_strong};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind,
};
use serde_json::Value;

use super::{
    chatter::{bubble, pick},
    grow, Screen, SeatFace, Seated,
};
use crate::shell::buddy;

const CARD: egui::Vec2 = egui::vec2(62.0, 92.0);
/// How far a card that may be played stands above the rest.
const RAISE: f32 = 14.0;
/// Room over the others' heads for what they say.
const HEAD: f32 = 34.0;

#[derive(Default)]
pub struct Whiteout {
    /// The card lifted out of the hand.
    lifted: Option<Card>,
    /// Lifted and on its way out: the colour chosen, waiting for who to swap with.
    colour: Option<u8>,
}

const NAMES: [&str; COLOURS as usize] = ["Glacier", "Aurora", "Lantern", "Dusk"];

fn hue(colour: u8) -> Color32 {
    match colour {
        0 => kit::pal::cyan(),
        1 => kit::pal::mint(),
        2 => kit::pal::amber(),
        _ => kit::pal::violet(),
    }
}

/// Each colour's own mark, so it reads without colour: a snowflake, a wave, a
/// flame, a crescent.
fn mark(painter: &Painter, at: Pos2, r: f32, colour: u8) {
    let line = Stroke::new(1.5, hue(colour));
    let p = |x: f32, y: f32| at + vec2(x * r, y * r);
    match colour {
        0 => {
            for (x, y) in [(0.0, 1.0), (0.87, 0.5), (0.87, -0.5)] {
                painter.line_segment([p(-x, -y), p(x, y)], line);
            }
        }
        1 => {
            for off in [-0.35, 0.35] {
                painter.add(Shape::line(
                    (0..=8)
                        .map(|i| p(i as f32 / 4.0 - 1.0, off + (i as f32 * 0.9).sin() * 0.35))
                        .collect(),
                    line,
                ));
            }
        }
        2 => {
            painter.add(Shape::closed_line(
                vec![
                    p(0.0, -1.0),
                    p(0.45, -0.2),
                    p(0.65, 0.4),
                    p(0.35, 0.9),
                    p(-0.35, 0.9),
                    p(-0.65, 0.4),
                    p(-0.3, 0.0),
                    p(-0.2, -0.3),
                ],
                line,
            ));
        }
        _ => {
            let outer = (0..=10).map(|i| {
                let a = std::f32::consts::PI * (0.35 + 1.3 * i as f32 / 10.0);
                p(a.cos(), a.sin())
            });
            let inner = (1..10).rev().map(|i| {
                let a = std::f32::consts::PI * (0.35 + 1.3 * i as f32 / 10.0);
                p(a.cos() * 0.45 + 0.25, a.sin() * 0.9)
            });
            painter.add(Shape::closed_line(outer.chain(inner).collect(), line));
        }
    }
}

/// The big word and the small one on a card.
fn words(face: Face) -> (String, &'static str) {
    match face {
        Face::Number(n) => (n.to_string(), ""),
        Face::Slip => ("Slip".into(), "misses a turn"),
        Face::Windshift => ("Wind".into(), "turns round"),
        Face::Snowball => ("+2".into(), "Snowball"),
        Face::Sky => ("Sky".into(), "any colour"),
        Face::Blizzard => ("+4".into(), "Blizzard"),
        Face::SledSwap => ("Swap".into(), "Sled Swap"),
        Face::WalrusSays => ("+1 all".into(), "Walrus Says"),
    }
}

/// Where a card sorts within its colour.
fn rank(face: Face) -> u8 {
    match face {
        Face::Number(n) => n,
        Face::Slip => 10,
        Face::Windshift => 11,
        Face::Snowball => 12,
        Face::Sky => 13,
        Face::Blizzard => 14,
        Face::SledSwap => 15,
        Face::WalrusSays => 16,
    }
}

fn name(card: Card) -> String {
    let what = match card.face {
        Face::Number(n) => n.to_string(),
        Face::Slip => "Slip".into(),
        Face::Windshift => "Windshift".into(),
        Face::Snowball => "Snowball".into(),
        Face::Sky => "Aurora Sky".into(),
        Face::Blizzard => "Blizzard".into(),
        Face::SledSwap => "Sled Swap".into(),
        Face::WalrusSays => "Walrus Says".into(),
    };
    match card.colour {
        Some(c) => format!("{} {what}", NAMES[usize::from(c % COLOURS)]),
        None => what,
    }
}

fn paint_card(painter: &Painter, rect: Rect, card: Card, alpha: f32, lit: bool) {
    let color = card.colour.map_or_else(kit::pal::warm_white, hue);
    painter.rect_filled(rect, 8.0, kit::look().ground);
    painter.rect_filled(rect, 8.0, color.gamma_multiply(0.14 * alpha));
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(if lit { 3.0 } else { 1.5 }, color.gamma_multiply(alpha)),
        StrokeKind::Inside,
    );
    let k = rect.width() / CARD.x;
    let (big, small) = words(card.face);
    let size = if big.chars().count() <= 2 { 30.0 } else { 17.0 };
    let size = size * k;
    painter.text(
        rect.center() - vec2(0.0, 4.0) * k,
        Align2::CENTER_CENTER,
        big,
        text_strong(size),
        color.gamma_multiply(alpha),
    );
    painter.text(
        rect.center_bottom() - vec2(0.0, 18.0) * k,
        Align2::CENTER_CENTER,
        small,
        text(9.0 * k),
        color.gamma_multiply(alpha),
    );
    match card.colour {
        Some(c) => {
            mark(painter, rect.left_top() + vec2(12.0, 12.0) * k, 6.0 * k, c);
            mark(
                painter,
                rect.right_bottom() - vec2(12.0, 10.0) * k,
                6.0 * k,
                c,
            );
        }
        // No colour: all four.
        None => {
            for c in 0..COLOURS {
                mark(
                    painter,
                    pos2(
                        rect.left() + (12.0 + 12.7 * f32::from(c)) * k,
                        rect.top() + 12.0 * k,
                    ),
                    4.5 * k,
                    c,
                );
            }
        }
    }
}

/// The back of a card: a little igloo.
fn paint_back(painter: &Painter, rect: Rect) {
    let line = Stroke::new(1.0, kit::pal::muted());
    painter.rect_filled(rect, 4.0, kit::look().ground);
    painter.rect_stroke(rect, 4.0, line, StrokeKind::Inside);
    let base = rect.center() + vec2(0.0, rect.height() * 0.14);
    let r = rect.width() * 0.3;
    let dome = (0..=12).map(|i| {
        let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
        base + vec2(a.cos() * r, a.sin() * r)
    });
    painter.add(Shape::closed_line(dome.collect(), line));
}

fn seat_name(face: &SeatFace) -> String {
    if face.away {
        format!("{} (away)", face.name)
    } else {
        face.name.clone()
    }
}

/// Something that changes when the moment does, and not between frames.
fn moment(view: &View, seat: usize) -> u64 {
    let last = view
        .last
        .map_or(0, |l| l.seat + 1 + 7 * usize::from(l.card.is_some()));
    let held = view.counts.iter().fold(0, |a, &n| a * 31 + n);
    let top = view.top.map_or(0, |c| usize::from(rank(c.face)));
    [view.pile, last, held, top, seat]
        .iter()
        .fold(0u64, |a, &n| a.wrapping_mul(131).wrapping_add(n as u64))
}

/// What the buddy in `seat` has to say just now; often nothing.
fn chat(table: &Seated, view: &View, seat: usize, temper: Temper) -> &'static str {
    let seed = moment(view, seat);
    // Its own dice for "whether", apart from the one for "which line".
    let often =
        |one_in: u64| (seed.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40).is_multiple_of(one_in);
    let held = view.counts.get(seat).copied().unwrap_or(0);
    if table.over {
        return if table.winners.contains(&seat) {
            pick(
                &[
                    "Empty paws! Out of the storm.",
                    "Not a card on me. Search me.",
                    "Hot cocoa is on the Walrus.",
                ],
                seed,
            )
        } else {
            ""
        };
    }
    if held == 1 {
        return pick(&["BRRR!", "Brrr. Quietly. Brrr."], seat as u64);
    }
    match view.last {
        None => {
            // One of them opens.
            let first =
                (0..table.seats.len()).find(|&s| table.seats[s].buddy && Some(s) != table.your);
            if first == Some(seat) {
                return pick(
                    &[
                        "Seven cards. Storm's coming.",
                        "I shuffled. Don't check.",
                        "Whoever throws the first Snowball is not my friend.",
                    ],
                    seed,
                );
            }
        }
        Some(last) => {
            let n = table.seats.len().max(1);
            // Who the last card landed on: they were passed over.
            let back = if view.backwards { 1 } else { n - 1 };
            let hit = (view.turn + back) % n == seat && last.seat != seat;
            let face = last.card.map(|c| c.face);
            if hit && face == Some(Face::Blizzard) {
                return "Four more? In THIS weather?";
            }
            if last.seat == seat && !often(3) {
                match face {
                    Some(Face::Snowball) => return "Snowball! Right in the hat.",
                    Some(Face::Windshift) => return "Windshift. Back you go.",
                    Some(Face::SledSwap) => return "Sled Swap. Thanks for the good cards.",
                    _ => {}
                }
            }
        }
    }
    if held >= 10 && often(3) {
        return if held == 11 {
            "Why do we have eleven cards."
        } else {
            "I can't see over this hand."
        };
    }
    // The tells that are spoken (solo games only).
    let Some(tell) = view.tells.get(seat) else {
        return "";
    };
    match temper {
        Temper::Chatty if often(3) => match tell.wants {
            Some(0) => "Come on, Glacier.",
            Some(1) => "Come on, Aurora.",
            Some(2) => "Come on, Lantern.",
            Some(3) => "Come on, Dusk.",
            _ => "",
        },
        Temper::Gremlin if tell.grin => "Heh heh.",
        _ => "",
    }
}

/// How a buddy's body gives it away (solo games only).
fn pose(view: &View, seat: usize, temper: Temper, seats: usize) -> Pose {
    let mut pose = Pose::default();
    let Some(tell) = view.tells.get(seat) else {
        return pose;
    };
    let n = seats.max(1);
    let way = if view.backwards { -1.0 } else { 1.0 };
    let after = (view.turn + if view.backwards { n - 1 } else { 1 }) % n;
    match temper {
        Temper::Sleepy if tell.bare => pose.angle = 0.3,
        // Already leaning while the player before it is still choosing.
        Temper::Nosy if tell.aim && (seat == view.turn || seat == after) => {
            pose.angle = 0.25 * way;
        }
        Temper::Brave if tell.ready => pose.scale = vec2(1.18, 1.12),
        _ => {}
    }
    pose
}

/// What the line in the middle says.
fn told(table: &Seated, view: &View) -> String {
    let name_of = |s: usize| table.seats.get(s).map_or("Someone", |f| f.name.as_str());
    let Some(last) = view.last else {
        return "Match the colour or the number.".into();
    };
    let who = name_of(last.seat);
    match last.card {
        None => format!("{who} drew a card."),
        Some(card) => match (card.face, last.with) {
            (Face::SledSwap, Some(w)) => format!("{who} swapped hands with {}.", name_of(w)),
            _ => format!("{who} played {}.", name(card)),
        },
    }
}

/// The line over your hand.
fn hint(table: &Seated, view: &View) -> String {
    let name_of = |s: usize| table.seats.get(s).map_or("Someone", |f| f.name.as_str());
    if table.over {
        let why = if view.counts.contains(&0) {
            ""
        } else {
            "The storm arrived. Fewest points wins. "
        };
        return match table.winners {
            [] => format!("{why}A draw."),
            w if table.your.is_some_and(|y| w.contains(&y)) => format!("{why}You win!"),
            w => format!(
                "{why}{} wins.",
                w.iter()
                    .map(|&s| name_of(s))
                    .collect::<Vec<_>>()
                    .join(" and ")
            ),
        };
    }
    if table.your != Some(view.turn) {
        return format!("{} is choosing.", name_of(view.turn));
    }
    if view.drawn.is_some() {
        "You drew a card you can play. Play it or keep it.".into()
    } else if view.hand.iter().any(|&c| view.may_play(c)) {
        "Your turn. Pick a raised card.".into()
    } else {
        "Your turn. Nothing fits, so draw a card.".into()
    }
}

impl Whiteout {
    /// The others, along the top.
    fn others(&self, ui: &mut egui::Ui, table: &Seated, view: &View) -> Option<usize> {
        let yours = table.your.unwrap_or(0);
        let n = table.seats.len();
        let order: Vec<usize> = (0..n)
            .map(|i| (yours + i) % n)
            .filter(|&s| Some(s) != table.your)
            .collect();
        let k = grow(ui.ctx());
        let width = ui.available_width();
        let each = (width / order.len().max(1) as f32).min(170.0 * k);
        let (whole, _) = ui.allocate_exact_size(vec2(width, (130.0 + HEAD) * k), Sense::hover());
        let painter = ui.painter_at(whole);
        let area = Rect::from_min_max(whole.min + vec2(0.0, HEAD * k), whole.max);
        // Drawn last, over everything.
        let mut said = Vec::new();
        let choosing = self.colour.is_some();
        let mut picked = None;
        let left = area.center().x - each * order.len() as f32 / 2.0;
        for (i, &seat) in order.iter().enumerate() {
            let column = Rect::from_min_size(
                pos2(left + each * i as f32, area.top()),
                vec2(each, area.height()),
            )
            .shrink(3.0);
            let face = &table.seats[seat];
            let turn = !table.over && view.turn == seat;
            if turn {
                painter.rect_stroke(
                    column,
                    10.0,
                    Stroke::new(1.5, kit::pal::warm_white()),
                    StrokeKind::Inside,
                );
            }
            if choosing {
                let response =
                    ui.interact(column, ui.scope_id().with(("swap", seat)), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        format!("Swap with {}", face.name),
                    )
                });
                let line = Stroke::new(
                    if response.hovered() { 3.0 } else { 1.5 },
                    kit::pal::amber(),
                );
                painter.rect_stroke(column, 10.0, line, StrokeKind::Inside);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    picked = Some(seat);
                }
            }
            if let Some(d) = &face.dressed {
                let size = 46.0 * k;
                let foot =
                    buddy::standing(d, pos2(column.center().x, column.top() + 54.0 * k), size);
                let pose = pose(view, seat, d.buddy.temper, n);
                art::paint_buddy(&painter, d, foot, size, pose);
                if face.buddy {
                    let say = chat(table, view, seat, d.buddy.temper);
                    let mouth = pos2(column.center().x + 14.0 * k, column.top() + 8.0 * k);
                    said.push((mouth, say));
                }
            }
            painter.text(
                pos2(column.center().x, column.top() + 66.0 * k),
                Align2::CENTER_CENTER,
                seat_name(face),
                text_strong(13.0 * k),
                kit::pal::warm_white(),
            );
            let held = view.counts.get(seat).copied().unwrap_or(0);
            let shown = held.min(9);
            let start = column.center().x - ((shown as f32 - 1.0) * 4.0 + 8.0) * k;
            for nth in 0..shown {
                paint_back(
                    &painter,
                    Rect::from_min_size(
                        pos2(start + 8.0 * k * nth as f32, column.top() + 76.0 * k),
                        vec2(16.0, 23.0) * k,
                    ),
                );
            }
            let mut count = if held == 1 {
                "1 card".to_owned()
            } else {
                format!("{held} cards")
            };
            if let Some(points) = view.points.get(seat) {
                count = format!("{count}, {points} points");
            }
            painter.text(
                pos2(column.center().x, column.top() + 112.0 * k),
                Align2::CENTER_CENTER,
                count,
                text(12.0 * k),
                kit::pal::muted(),
            );
            // A buddy shouts it in its own bubble.
            if held == 1 && !(face.buddy && face.dressed.is_some()) {
                let at = pos2(column.center().x + 36.0 * k, column.top() + 16.0 * k);
                painter.text(
                    at,
                    Align2::CENTER_CENTER,
                    "Brrr!",
                    text_strong(16.0 * k),
                    kit::pal::cyan(),
                );
            }
        }
        for (mouth, say) in said {
            bubble(&painter, mouth, say, kit::pal::cyan());
        }
        picked
    }

    /// The draw pile, the top card and the storm. `true`: the pile was clicked.
    fn middle(&self, ui: &mut egui::Ui, table: &Seated, view: &View, may_draw: bool) -> bool {
        let width = ui.available_width();
        let k = grow(ui.ctx());
        let (area, _) = ui.allocate_exact_size(vec2(width, 164.0 * k), Sense::hover());
        let painter = ui.painter_at(area);
        let mid = area.center().x;
        let colour = hue(view.colour);

        let pile = Rect::from_center_size(pos2(mid - 50.0 * k, area.top() + 58.0 * k), CARD * k);
        paint_back(&painter, pile);
        let mut drew = false;
        if may_draw {
            let response = ui.interact(pile, ui.scope_id().with("pile"), Sense::click());
            drew = response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked();
        }
        let top = Rect::from_center_size(pos2(mid + 50.0 * k, area.top() + 58.0 * k), CARD * k);
        if let Some(card) = view.top {
            paint_card(&painter, top, card, 1.0, false);
        }
        let ring = pile.union(top).expand(9.0 * k);
        painter.rect_stroke(ring, 14.0, Stroke::new(2.0, colour), StrokeKind::Outside);
        // Under the ring, clear of its line.
        painter.text(
            pos2(pile.center().x, ring.bottom() + 11.0 * k),
            Align2::CENTER_CENTER,
            format!("{} left", view.pile),
            text(11.0 * k),
            kit::pal::muted(),
        );
        mark(
            &painter,
            pos2(ring.right() + 26.0 * k, ring.center().y - 12.0 * k),
            11.0 * k,
            view.colour,
        );
        painter.text(
            pos2(ring.right() + 26.0 * k, ring.center().y + 12.0 * k),
            Align2::CENTER_CENTER,
            NAMES[usize::from(view.colour % COLOURS)],
            text(12.0 * k),
            colour,
        );
        let n = table.seats.len().max(1);
        let after = (view.turn + if view.backwards { n - 1 } else { 1 }) % n;
        let after = if table.your == Some(after) {
            "you"
        } else {
            table.seats.get(after).map_or("", |f| f.name.as_str())
        };
        if !table.over {
            painter.text(
                pos2(ring.left() - 12.0 * k, ring.center().y),
                Align2::RIGHT_CENTER,
                format!("Next: {after}"),
                text(12.0 * k),
                kit::pal::muted(),
            );
        }

        // The storm track: a dot for each step.
        let y = area.bottom() - 14.0 * k;
        let start = mid - f32::from(STORM_END - 1) * 8.0 * k;
        for i in 0..STORM_END {
            let at = pos2(start + 16.0 * k * f32::from(i), y);
            if i < view.storm {
                painter.circle_filled(at, 5.0 * k, kit::pal::warm_white());
            } else {
                painter.circle_stroke(at, 5.0 * k, Stroke::new(1.0, kit::pal::muted()));
            }
        }
        painter.text(
            pos2(start - 12.0 * k, y),
            Align2::RIGHT_CENTER,
            "Storm",
            text(12.0 * k),
            kit::pal::muted(),
        );
        let end = start + (16.0 * f32::from(STORM_END) - 4.0) * k;
        painter.text(
            pos2(end, y),
            Align2::LEFT_CENTER,
            format!("{} of {STORM_END}", view.storm),
            text(12.0 * k),
            kit::pal::muted(),
        );
        drew
    }

    /// Your cards, in rows. Returns the card double-clicked.
    fn hand(&mut self, ui: &mut egui::Ui, view: &View, mine: bool) -> Option<Card> {
        let mut hand = view.hand.clone();
        // By colour, then number, so that a match is easy to find.
        hand.sort_by_key(|c| (c.colour.unwrap_or(COLOURS), rank(c.face)));
        let width = ui.available_width();
        let k = grow(ui.ctx());
        let (card_size, rise) = (CARD * k, RAISE * k);
        let step = card_size.x + 6.0;
        let per = ((width / step) as usize).max(1);
        let mut quick = None;
        // Of two cards alike, only one is lifted.
        let mut up_already = false;
        for (r, row) in hand.chunks(per).enumerate() {
            let (area, _) =
                ui.allocate_exact_size(vec2(width, card_size.y + rise + 4.0), Sense::hover());
            let painter = ui.painter_at(area);
            let left = area.center().x - (row.len() as f32 * step - 6.0) / 2.0;
            for (i, &card) in row.iter().enumerate() {
                let playable = mine && view.may_play(card);
                let lifted = playable
                    && self.lifted == Some(card)
                    && !std::mem::replace(&mut up_already, true);
                let up = if lifted {
                    0.0
                } else if playable {
                    rise - 6.0
                } else {
                    rise
                };
                let rect =
                    Rect::from_min_size(pos2(left + step * i as f32, area.top() + up), card_size);
                let response =
                    ui.interact(rect, ui.scope_id().with(("card", r, i)), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, playable, name(card))
                });
                if playable {
                    if response.clicked() {
                        if self.lifted != Some(card) {
                            self.colour = None;
                        }
                        self.lifted = Some(card);
                    }
                    if response.double_clicked() {
                        quick = Some(card);
                    }
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
                paint_card(
                    &painter,
                    rect,
                    card,
                    if playable || !mine { 1.0 } else { 0.35 },
                    lifted,
                );
            }
        }
        quick
    }
}

impl Screen for Whiteout {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        let view: View = serde_json::from_value(table.view.clone()).unwrap_or_default();
        let mine = !table.over && table.your == Some(view.turn);
        if !mine
            || self
                .lifted
                .is_some_and(|c| !view.may_play(c) || !view.hand.contains(&c))
        {
            (self.lifted, self.colour) = (None, None);
        }
        let mut chosen = None;

        let swap = self.others(ui, table, &view);
        if let Some((card, with)) = self.lifted.zip(swap) {
            chosen = Some(Move::Play {
                card,
                colour: self.colour,
                with: Some(with),
            });
        }
        if self.middle(ui, table, &view, mine && view.drawn.is_none()) {
            chosen = Some(Move::Draw);
        }
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(told(table, &view))
                    .font(text(13.0))
                    .color(kit::pal::muted()),
            );
            let mut say = hint(table, &view);
            if let Some(left) = table.left_ms.filter(|_| mine) {
                say = format!("{say}  {}s", left.div_ceil(1000));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(500));
            }
            ui.label(
                RichText::new(say)
                    .font(text(15.0))
                    .color(kit::pal::warm_white()),
            );
            if view.hand.len() == 1 {
                ui.label(
                    RichText::new("Brrr! One card left.")
                        .font(text_strong(18.0))
                        .color(kit::pal::cyan()),
                );
            }
            if let Some(points) = table.your.and_then(|s| view.points.get(s)) {
                ui.label(
                    RichText::new(format!("Left in your hand: {points} points."))
                        .font(text(13.0))
                        .color(kit::pal::muted()),
                );
            }
        });
        ui.add_space(6.0);

        let quick = self.hand(ui, &view, mine);
        ui.add_space(6.0);

        // The card on its way out: a colour and a partner first, if it needs them.
        let mut send = quick;
        if mine {
            if let Some(card) = self
                .lifted
                .filter(|c| c.colour.is_none() && self.colour.is_none())
            {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{}: pick a colour.", name(card))).font(text(14.0)),
                    );
                    for c in 0..COLOURS {
                        if kit::secondary_button(ui, NAMES[usize::from(c)], true) {
                            self.colour = Some(c);
                        }
                        let (dot, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                        mark(ui.painter(), dot.center(), 7.0, c);
                    }
                });
            }
            // The last card goes out: nobody to swap with.
            let needs_partner = |c: Card| c.face == Face::SledSwap && view.hand.len() > 1;
            if let Some(card) = self.lifted {
                if needs_partner(card) && self.colour.is_some() {
                    ui.label(
                        RichText::new("Now click the player to swap hands with.")
                            .font(text(14.0))
                            .color(kit::pal::amber()),
                    );
                } else if card.colour.is_none() && !needs_partner(card) && self.colour.is_some() {
                    // A colour picked plays it.
                    send = Some(card);
                }
            }
            ui.horizontal(|ui| {
                if let Some(card) = self.lifted.filter(|c| c.colour.is_some()) {
                    if kit::primary_button(ui, "Play", true) {
                        send = Some(card);
                    }
                }
                if view.drawn.is_some() {
                    if kit::secondary_button(ui, "Keep it", true) {
                        chosen = Some(Move::Keep);
                    }
                } else if kit::secondary_button(ui, "Draw a card", true) {
                    chosen = Some(Move::Draw);
                }
            });
        }
        if let Some(card) = send.filter(|c| c.colour.is_some() || self.colour.is_some()) {
            if card.face != Face::SledSwap || view.hand.len() == 1 {
                chosen = Some(Move::Play {
                    card,
                    colour: self.colour,
                    with: None,
                });
            }
        }
        if chosen.is_some() {
            (self.lifted, self.colour) = (None, None);
        }
        chosen.and_then(|m| serde_json::to_value(m).ok())
    }
}
