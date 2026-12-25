//! Banada's tooltips: a card with a glowing edge in the colour of what it
//! explains, a thicker lip under it like the game keys, and a small tail that
//! points at its owner. Use these, not egui's `on_hover_text`.
//!
//! `response.tip("Say hi")`, `.tip_in(colour, words)`, `.tip_titled(colour,
//! title, words)`, `.tip_amount(..)`, `.tip_side_bet(kind, chips)`.

use banada_core::blackjack::SideKind;
use eframe::egui::{
    self,
    epaint::{CubicBezierShape, PathShape, Shadow, TextShape},
    pos2,
    text::LayoutJob,
    vec2, Align, Color32, CornerRadius, Frame, Galley, Margin, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

use crate::{mono, pal, text, text_strong};

/// As wide as the words get before they wrap.
const WIDE: f32 = 320.0;
const RADIUS: u8 = 14;
/// Between a tip and its owner: room for the tail.
const GAP: f32 = 10.0;

pub trait Tip: Sized {
    /// A short hint, centred.
    fn tip(self, words: impl ToString) -> Self;
    /// `tip` edged in the colour of its owner.
    fn tip_in(self, color: Color32, words: impl ToString) -> Self;
    /// For an owner that is switched off.
    fn tip_off(self, words: impl ToString) -> Self;
    /// Next to the pointer: for one big thing with many parts.
    fn tip_at_pointer(self, words: impl ToString) -> Self;
    /// To the right of its owner, where under it would cover the next one.
    fn tip_beside(self, words: impl ToString) -> Self;
    /// A name over what it does.
    fn tip_titled(self, color: Color32, title: &str, words: impl ToString) -> Self;
    /// A big amount, what it counts, and what a click does.
    fn tip_amount(self, color: Color32, amount: &str, of: &str, hint: &str) -> Self;
    /// A named note that opens on a click, in the same card: `title` over
    /// words lettered in `font` and `ink`.
    fn note_on_click(self, color: Color32, title: &str, words: &str, font: egui::FontId, ink: Color32) -> Self;
    /// Anything, inside the same card.
    fn tip_ui(self, add: impl FnOnce(&mut Ui)) -> Self;
    /// An Igloo 21 side bet: what wins, shown as hands. `chips`: 0 is not on.
    fn tip_side_bet(self, kind: SideKind, chips: u32) -> Self;
}

impl Tip for Response {
    fn tip(self, words: impl ToString) -> Self {
        let color = crate::accent();
        self.tip_in(color, words)
    }

    fn tip_in(self, color: Color32, words: impl ToString) -> Self {
        let words = words.to_string();
        describe(&self, &words);
        show(under(&self), &self, color, |ui| say(ui, &words));
        self
    }

    fn tip_off(self, words: impl ToString) -> Self {
        let words = words.to_string();
        let mut tip = egui::Tooltip::for_disabled(&self);
        tip.popup = tip.popup.align(egui::RectAlign::BOTTOM);
        show(tip, &self, pal::muted(), |ui| say(ui, &words));
        self
    }

    fn tip_at_pointer(self, words: impl ToString) -> Self {
        let words = words.to_string();
        describe(&self, &words);
        let tip = egui::Tooltip::for_enabled(&self).at_pointer();
        show(tip, &self, crate::accent(), |ui| say(ui, &words));
        self
    }

    fn tip_beside(self, words: impl ToString) -> Self {
        let words = words.to_string();
        let mut tip = egui::Tooltip::for_enabled(&self);
        tip.popup = tip.popup.align(egui::RectAlign::RIGHT);
        show(tip, &self, crate::accent(), |ui| say(ui, &words));
        self
    }

    fn tip_titled(self, color: Color32, title: &str, words: impl ToString) -> Self {
        let words = words.to_string();
        describe(&self, &words);
        show(under(&self), &self, color, |ui| {
            let head = line(ui, title.to_uppercase(), mono(14.0), color, 1.5);
            let body = balanced(ui, &words, text(14.0), pal::text(), WIDE);
            let width = head.size().x.max(body.size().x);
            centred(ui, width, head);
            ui.add_space(2.0);
            centred(ui, width, body);
        });
        self
    }

    fn tip_amount(self, color: Color32, amount: &str, of: &str, hint: &str) -> Self {
        describe(&self, &format!("{amount}\n{hint}"));
        show(under(&self), &self, color, |ui| {
            let big = balanced(ui, amount, mono(20.0), color, WIDE);
            let of = balanced(ui, of, text(14.0), pal::text(), WIDE);
            let hint = balanced(ui, hint, text(12.0), pal::muted(), WIDE);
            let width = big.size().x.max(of.size().x).max(hint.size().x);
            centred(ui, width, big);
            if of.size().x > 0.0 {
                centred(ui, width, of);
            }
            ui.add_space(3.0);
            centred(ui, width, hint);
        });
        self
    }

    fn note_on_click(self, color: Color32, title: &str, words: &str, font: egui::FontId, ink: Color32) -> Self {
        let anchor = self.ctx.layer_transform_to_global(self.layer_id).map_or(self.rect, |t| t * self.rect);
        egui::Popup::menu(&self).align(egui::RectAlign::TOP).frame(Frame::NONE).gap(GAP).width(WIDE + 80.0).show(|ui| {
            card(ui, color, anchor, |ui| {
                let head = line(ui, title.to_uppercase(), mono(14.0), color, 1.5);
                let body = balanced(ui, words, font, ink, 260.0);
                let width = head.size().x.max(body.size().x);
                centred(ui, width, head);
                ui.add_space(3.0);
                centred(ui, width, body);
            });
        });
        self
    }

    fn tip_ui(self, add: impl FnOnce(&mut Ui)) -> Self {
        let color = crate::accent();
        show(under(&self), &self, color, |ui| {
            ui.set_max_width(WIDE);
            add(ui);
        });
        self
    }

    fn tip_side_bet(self, kind: SideKind, chips: u32) -> Self {
        let (color, title, about) = side_bet_words(kind);
        show(under(&self), &self, color, |ui| side_bet(ui, kind, chips, color, title, about));
        self
    }
}

/// The words for a screen reader, on widgets that already have a name there.
fn describe(response: &Response, words: &str) {
    if response.ctx.has_accesskit_node(response.id) {
        response.ctx.accesskit_node_builder(response.id, |node| {
            if node.description().is_none() {
                node.set_description(words);
            }
        });
    }
}

/// Under the middle of its owner (egui flips it where there is no room).
fn under(owner: &Response) -> egui::Tooltip<'static> {
    let mut tip = egui::Tooltip::for_enabled(owner);
    tip.popup = tip.popup.align(egui::RectAlign::BOTTOM);
    tip
}

fn show(mut tip: egui::Tooltip<'_>, owner: &Response, color: Color32, add: impl FnOnce(&mut Ui)) {
    tip.popup = tip.popup.frame(Frame::NONE).gap(GAP).width(WIDE + 80.0);
    let anchor = owner.rect;
    // The owner is drawn in its own layer, which may be moved or zoomed.
    let anchor = owner.ctx.layer_transform_to_global(owner.layer_id).map_or(anchor, |t| t * anchor);
    tip.show(|ui| card(ui, color, anchor, add));
}

/// The card round whatever `add` draws.
fn card(ui: &mut Ui, color: Color32, anchor: Rect, add: impl FnOnce(&mut Ui)) {
    let layer = ui.layer_id();
    // Its glow spreads past the pop-up's own clip, so it is painted on the
    // layer, under the words.
    let painter = ui.ctx().layer_painter(layer);
    let under = painter.add(Shape::Noop);
    let inner = Frame::NONE.inner_margin(Margin { left: 16, right: 16, top: 11, bottom: 14 }).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 3.0);
        ui.spacing_mut().interact_size.y = 0.0;
        add(ui);
    });
    if ui.is_sizing_pass() || !ui.is_visible() {
        return;
    }
    let fade = ui.opacity();
    painter.set(under, Shape::Vec(shell(inner.response.rect, anchor, color, fade)));
}

/// The glow, the body with its lip, and the tail towards `anchor`.
fn shell(rect: Rect, anchor: Rect, color: Color32, fade: f32) -> Vec<Shape> {
    let look = crate::look();
    let fill = look.surface.to_opaque().gamma_multiply(fade);
    let edge = color.gamma_multiply(fade);
    let round = CornerRadius::same(RADIUS);
    let mut out = vec![Shadow { offset: [0, 10], blur: 26, spread: 0, color: Color32::from_black_alpha((150.0 * fade) as u8) }.as_shape(rect, round).into()];
    if look.glow > 0.0 {
        out.push(Shadow { offset: [0, 0], blur: 18, spread: 1, color: color.gamma_multiply(0.38 * look.glow * fade) }.as_shape(rect, round).into());
    }
    out.push(Shape::rect_filled(rect, round, edge));
    let body = Rect::from_min_max(rect.min + vec2(2.0, 2.0), rect.max - vec2(2.0, 5.0));
    out.push(Shape::rect_filled(body, CornerRadius::same(RADIUS - 2), fill));

    let x = anchor.center().x.clamp(rect.left() + 18.0, (rect.right() - 18.0).max(rect.left() + 18.0));
    let y = anchor.center().y.clamp(rect.top() + 14.0, (rect.bottom() - 14.0).max(rect.top() + 14.0));
    let (h, d) = (7.0, 7.0);
    // Base on the card's edge (a little inside, to cover the line), tip out.
    let tail = if rect.bottom() <= anchor.top() + 1.0 {
        Some(([pos2(x - h, body.bottom()), pos2(x, rect.bottom() + d), pos2(x + h, body.bottom())], 3.0))
    } else if rect.top() >= anchor.bottom() - 1.0 {
        Some(([pos2(x - h, body.top()), pos2(x, rect.top() - d), pos2(x + h, body.top())], 2.0))
    } else if rect.left() >= anchor.right() - 1.0 {
        Some(([pos2(body.left(), y - h), pos2(rect.left() - d, y), pos2(body.left(), y + h)], 2.0))
    } else if rect.right() <= anchor.left() + 1.0 {
        Some(([pos2(body.right(), y - h), pos2(rect.right() + d, y), pos2(body.right(), y + h)], 2.0))
    } else {
        None
    };
    if let Some((points, width)) = tail {
        out.push(Shape::convex_polygon(points.to_vec(), fill, Stroke::NONE));
        out.push(Shape::line(points.to_vec(), Stroke::new(width, edge)));
    }
    out
}

/// One line of letter-spaced words.
fn line(ui: &Ui, words: String, font: egui::FontId, color: Color32, spacing: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.append(&words, 0.0, egui::TextFormat { font_id: font, color, extra_letter_spacing: spacing, ..Default::default() });
    ui.painter().layout_job(job)
}

/// Wrapped under `widest`, then narrowed while it takes no more lines, so no
/// word is left alone on the last one. Centred.
fn balanced(ui: &Ui, words: &str, font: egui::FontId, color: Color32, widest: f32) -> Arc<Galley> {
    balanced_lines(ui, words, font, color, widest, None)
}

/// `balanced` with lines `line` high.
pub fn balanced_lines(ui: &Ui, words: &str, font: egui::FontId, color: Color32, widest: f32, line: Option<f32>) -> Arc<Galley> {
    let at = |wide: f32| {
        let mut job = LayoutJob::simple(words.to_owned(), font.clone(), color, wide);
        job.halign = Align::Center;
        job.sections.iter_mut().for_each(|s| s.format.line_height = line);
        ui.painter().layout_job(job)
    };
    let first = at(widest);
    let rows = first.rows.len();
    // From the room there is: the words' own width can be just too narrow for them.
    let (mut low, mut high) = (first.size().x / 2.0, widest);
    while high - low > 2.0 {
        let middle = (low + high) / 2.0;
        if at(middle).rows.len() > rows {
            low = middle;
        } else {
            high = middle;
        }
    }
    at(high)
}

/// A galley in the middle of a card `width` wide.
fn centred(ui: &mut Ui, width: f32, galley: Arc<Galley>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    // A centred galley's own origin is its middle; a single word line's is not.
    let x = rect.center().x - galley.rect.center().x;
    ui.painter().galley(pos2(x, rect.top()), galley, pal::text());
}

fn say(ui: &mut Ui, words: &str) {
    let galley = balanced(ui, words, text(14.0), pal::text(), WIDE);
    let width = galley.size().x;
    centred(ui, width, galley);
}

// ------------------------------------------------------------- Side bets ---

/// Snowflake, fish, moon, star, as inked on a cream card.
const INK: [Color32; 4] = [Color32::from_rgb(0x0a, 0x7f, 0x99), Color32::from_rgb(0x0c, 0x8a, 0x68), Color32::from_rgb(0x6a, 0x45, 0xd8), Color32::from_rgb(0xc4, 0x6a, 0x12)];
const CARD: Vec2 = Vec2::new(26.0, 36.0);
/// Between the left edges of two cards in a hand.
const STEP: f32 = 23.0;

type Hand = &'static [(&'static str, u8)];

/// What a side bet's tip says: its colour, name and rule.
fn side_bet_words(kind: SideKind) -> (Color32, &'static str, &'static str) {
    match kind {
        SideKind::Pairs => (Color32::from_rgb(0xff, 0x7e, 0xb6), "Pairs", "Your first two cards match."),
        SideKind::Poker => (Color32::from_rgb(0xb4, 0x9c, 0xff), "21+3", "Your two cards and the Walrus\u{2019}s open card make a poker hand."),
        SideKind::Bounty => (Color32::from_rgb(0xff, 0xd2, 0x7a), "King\u{2019}s Bounty", "Your first two cards are both worth 10."),
        SideKind::Bust => (Color32::from_rgb(0xff, 0xd2, 0x7a), "Bust", "The Walrus goes over 21. The more cards it takes him, the more it pays. Paid when the round ends."),
        SideKind::Lucky => (Color32::from_rgb(0xff, 0xd2, 0x7a), "Lucky Three", "Your two cards and the Walrus\u{2019}s open card, added up."),
        SideKind::Match => (Color32::from_rgb(0xff, 0xd2, 0x7a), "Match the Walrus", "Your cards of the same rank as his open card. Two matches add up."),
        SideKind::Suited => (Color32::from_rgb(0xff, 0xd2, 0x7a), "Suited", "Your first two cards share a suit."),
    }
}

/// A short name and an example hand for each line of `kind.table()`, in order.
pub fn side_bet_rows(kind: SideKind) -> &'static [(&'static str, Hand)] {
    match kind {
        SideKind::Pairs => &[("Same suit", &[("8", 2), ("8", 2)]), ("Any other pair", &[("8", 1), ("8", 0)])],
        SideKind::Poker => &[
            ("Suited three of a kind", &[("7", 3), ("7", 3), ("7", 3)]),
            ("Straight flush", &[("5", 1), ("6", 1), ("7", 1)]),
            ("Three of a kind", &[("9", 0), ("9", 2), ("9", 3)]),
            ("Straight", &[("4", 2), ("5", 0), ("6", 1)]),
            ("Flush", &[("2", 1), ("9", 1), ("K", 1)]),
        ],
        SideKind::Bounty => &[
            ("Star kings + Walrus blackjack", &[("K", 3), ("K", 3)]),
            ("Two star kings", &[("K", 3), ("K", 3)]),
            ("Two kings of one suit", &[("K", 2), ("K", 2)]),
            ("Suited pair", &[("Q", 1), ("Q", 1)]),
            ("Two of one suit", &[("J", 0), ("Q", 0)]),
            ("Two kings", &[("K", 0), ("K", 2)]),
            ("Any other two", &[("10", 1), ("J", 2)]),
        ],
        SideKind::Bust => &[
            ("8 or more cards", &[("A", 0), ("A", 1), ("A", 2), ("2", 0), ("2", 1), ("2", 2), ("3", 3), ("K", 1)]),
            ("7 cards", &[("A", 0), ("A", 1), ("2", 2), ("2", 3), ("3", 0), ("4", 1), ("K", 2)]),
            ("6 cards", &[("A", 3), ("2", 1), ("3", 2), ("2", 0), ("6", 1), ("K", 3)]),
            ("5 cards", &[("2", 0), ("3", 1), ("4", 2), ("3", 3), ("10", 0)]),
            ("4 cards", &[("5", 0), ("3", 1), ("6", 2), ("K", 3)]),
            ("3 cards", &[("10", 1), ("6", 2), ("K", 0)]),
        ],
        SideKind::Lucky => &[
            ("Three 7s, one suit", &[("7", 3), ("7", 3), ("7", 3)]),
            ("Three 7s", &[("7", 0), ("7", 1), ("7", 2)]),
            ("21, one suit", &[("9", 1), ("4", 1), ("8", 1)]),
            ("21", &[("K", 0), ("5", 2), ("6", 3)]),
            ("20", &[("K", 1), ("6", 0), ("4", 2)]),
            ("19", &[("10", 2), ("5", 1), ("4", 3)]),
        ],
        // The last card of each hand is his.
        SideKind::Match => &[
            ("Both match, both suits", &[("9", 1), ("9", 1), ("9", 1)]),
            ("Both match, one suit", &[("9", 1), ("9", 2), ("9", 1)]),
            ("One match, same suit", &[("9", 1), ("4", 0), ("9", 1)]),
            ("Both match", &[("9", 0), ("9", 2), ("9", 1)]),
            ("One match", &[("9", 2), ("4", 0), ("9", 1)]),
        ],
        SideKind::Suited => &[
            ("King and queen", &[("K", 3), ("Q", 3)]),
            ("Blackjack", &[("A", 2), ("J", 2)]),
            ("Pair", &[("6", 1), ("6", 1)]),
            ("Any other", &[("3", 0), ("9", 0)]),
        ],
    }
}

fn side_bet(ui: &mut Ui, kind: SideKind, chips: u32, color: Color32, title: &str, about: &str) {
    let rows = side_bet_rows(kind);
    let hands = rows.iter().map(|r| r.1.len()).max().unwrap_or(2);
    let hand_wide = CARD.x + STEP * (hands - 1) as f32 + 6.0;
    let names: Vec<_> = rows.iter().enumerate().map(|(i, r)| line(ui, r.0.to_owned(), if i == 0 { text_strong(14.0) } else { text(14.0) }, pal::text(), 0.0)).collect();
    let pays: Vec<_> = kind.table().iter().enumerate().map(|(i, t)| line(ui, format!("{} to 1", t.1), mono(if i == 0 { 17.0 } else { 15.0 }), color, 0.0)).collect();
    let widest = |g: &[Arc<Galley>]| g.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let width = hand_wide + 12.0 + widest(&names) + 18.0 + widest(&pays);

    let head = line(ui, title.to_uppercase(), mono(15.0), color, 1.8);
    let chip_words = if chips == 0 { "NOT ON".to_owned() } else { format!("ON \u{b7} {chips} CHIP{}", if chips == 1 { "" } else { "S" }) };
    let chip_color = if chips == 0 { pal::muted() } else { pal::mint() };
    let chip = line(ui, chip_words, mono(11.0), chip_color, 1.5);
    let width = width.max(head.size().x + chip.size().x + 40.0);
    let (top, _) = ui.allocate_exact_size(vec2(width, head.size().y.max(chip.size().y + 6.0)), Sense::hover());
    let painter = ui.painter();
    painter.galley(pos2(top.left(), top.center().y - head.size().y / 2.0), head, color);
    let pill = Rect::from_min_size(pos2(top.right() - chip.size().x - 18.0, top.center().y - chip.size().y / 2.0 - 3.0), chip.size() + vec2(18.0, 6.0));
    painter.rect_stroke(pill, pill.height() / 2.0, Stroke::new(1.0, chip_color), StrokeKind::Inside);
    painter.galley(pill.min + vec2(9.0, 3.0), chip, chip_color);

    let mut rule = LayoutJob::simple(about.to_owned(), text(14.0), pal::warm_white(), width);
    rule.halign = Align::LEFT;
    let rule = ui.painter().layout_job(rule);
    let (at, _) = ui.allocate_exact_size(vec2(width, rule.size().y + 4.0), Sense::hover());
    ui.painter().galley(at.min, rule, pal::warm_white());

    let tall = CARD.y + 12.0;
    for (i, ((_, hand), (name, pay))) in rows.iter().zip(names.into_iter().zip(pays)).enumerate() {
        let (row, _) = ui.allocate_exact_size(vec2(width, tall), Sense::hover());
        let painter = ui.painter();
        painter.hline(row.x_range(), row.top(), Stroke::new(1.0, crate::look().line));
        paint_hand(painter, pos2(row.left() + 3.0, row.center().y - CARD.y / 2.0 + 2.0), hand);
        let name_color = if i == 0 { pal::warm_white() } else { pal::text() };
        painter.galley_with_override_text_color(pos2(row.left() + hand_wide + 12.0, row.center().y - name.size().y / 2.0), name, name_color);
        painter.galley(pos2(row.right() - pay.size().x, row.center().y - pay.size().y / 2.0), pay, color);
    }
}

/// Little cards fanned as if held, kings crowned. `at`: the first card's top left.
fn paint_hand(painter: &Painter, at: Pos2, hand: Hand) {
    let middle = (hand.len() as f32 - 1.0) / 2.0;
    for (i, &(rank, suit)) in hand.iter().enumerate() {
        // A long hand fans no wider than five cards do, clear of its name.
        let turn = (i as f32 - middle) * (20.0 / middle.max(1.0)).min(10.0);
        let min = at + vec2(i as f32 * STEP, turn.abs() / 5.0);
        paint_card(painter, min, turn.to_radians(), rank, suit);
    }
}

fn paint_card(painter: &Painter, min: Pos2, angle: f32, rank: &str, suit: u8) {
    let pivot = min + vec2(CARD.x / 2.0, 30.0);
    let turned = |x: f32, y: f32| {
        let v = min + vec2(x, y) - pivot;
        pivot + vec2(v.x * angle.cos() - v.y * angle.sin(), v.x * angle.sin() + v.y * angle.cos())
    };
    let ground = Color32::from_rgb(0x07, 0x0b, 0x1f);
    let cream = Color32::from_rgb(0xff, 0xf3, 0xe0);
    let r = 5.0;
    let mut outline = Vec::new();
    for (cx, cy, from) in [(r, r, 180.0f32), (CARD.x - r, r, 270.0), (CARD.x - r, CARD.y - r, 0.0), (r, CARD.y - r, 90.0)] {
        for step in 0..=4 {
            let a = (from + step as f32 * 22.5).to_radians();
            outline.push(turned(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    painter.add(Shape::convex_polygon(outline, cream, Stroke::new(1.5, ground)));
    let ink = INK[usize::from(suit.min(3))];
    let galley = painter.layout_no_wrap(rank.to_owned(), text_strong(if rank.len() > 1 { 11.0 } else { 13.0 }), ink);
    painter.add(TextShape::new(turned(3.0, 1.0), galley, ink).with_angle(angle));
    paint_pip(painter, &turned, suit, ink, pos2(8.0, 17.0), 15.0);
    if rank == "K" {
        let gold = Color32::from_rgb(0xff, 0xd2, 0x7a);
        let p = |x: f32, y: f32| turned(12.0 + x, -4.0 + y);
        let crown = [p(0.0, 8.0), p(-1.0, 0.0), p(4.0, 4.0), p(7.0, -2.0), p(10.0, 4.0), p(15.0, 0.0), p(14.0, 8.0)];
        for [a, b, c] in [[0, 1, 2], [0, 2, 6], [2, 3, 4], [2, 4, 6], [4, 5, 6]] {
            painter.add(Shape::convex_polygon(vec![crown[a], crown[b], crown[c]], gold, Stroke::NONE));
        }
        painter.add(Shape::closed_line(crown.to_vec(), Stroke::new(1.0, ground)));
    }
}

/// The deck's four suits (`decks::SUITS`), filled, `size` across from `at` on
/// a card whose points `turned` places.
fn paint_pip(painter: &Painter, turned: &impl Fn(f32, f32) -> Pos2, suit: u8, ink: Color32, at: Pos2, size: f32) {
    let k = size / 24.0;
    let p = |x: f32, y: f32| turned(at.x + x * k, at.y + y * k);
    let stroke = Stroke::new(1.6, ink);
    let curve = |a: [f32; 2], c: [f32; 2], b: [f32; 2]| {
        // A quadratic curve as the cubic egui draws.
        let (a, c, b) = (p(a[0], a[1]), p(c[0], c[1]), p(b[0], b[1]));
        CubicBezierShape::from_points_stroke([a, a + (c - a) * (2.0 / 3.0), b + (c - b) * (2.0 / 3.0), b], false, Color32::TRANSPARENT, stroke).flatten(Some(0.1))
    };
    let filled = |mut points: Vec<Pos2>| {
        points.dedup_by(|a, b| a.distance(*b) < 0.01);
        Shape::Path(PathShape { points, closed: true, fill: ink, stroke: stroke.into() })
    };
    match suit {
        0 => {
            let lines: [[f32; 4]; 3] = [[12.0, 2.0, 12.0, 22.0], [3.3, 7.0, 20.7, 17.0], [3.3, 17.0, 20.7, 7.0]];
            for [x1, y1, x2, y2] in lines {
                painter.line_segment([p(x1, y1), p(x2, y2)], stroke);
            }
            for [x1, y1, x2, y2, x3, y3] in [[9.0, 3.5, 12.0, 6.5, 15.0, 3.5], [9.0, 20.5, 12.0, 17.5, 15.0, 20.5]] {
                painter.add(Shape::line(vec![p(x1, y1), p(x2, y2), p(x3, y3)], stroke));
            }
        }
        1 => {
            let mut body = curve([2.0, 12.0], [9.0, 4.0], [16.0, 12.0]);
            body.extend(curve([16.0, 12.0], [9.0, 20.0], [2.0, 12.0]));
            body.pop();
            painter.add(filled(body));
            painter.add(filled(vec![p(16.0, 12.0), p(22.0, 7.0), p(22.0, 17.0)]));
        }
        2 => {
            // The crescent is not convex: a row of thin pieces between its
            // outer and inner edge.
            let cubic = |a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]| CubicBezierShape::from_points_stroke([p(a[0], a[1]), p(b[0], b[1]), p(c[0], c[1]), p(d[0], d[1])], false, Color32::TRANSPARENT, stroke);
            let mut outer_a = cubic([15.0, 3.0], [8.3, 4.3], [5.0, 8.0], [5.0, 13.0]);
            outer_a.fill = Color32::TRANSPARENT;
            let outer: Vec<Pos2> = [outer_a, cubic([5.0, 13.0], [5.7, 18.3], [9.0, 21.2], [14.0, 21.5]), cubic([14.0, 21.5], [17.3, 21.5], [19.5, 20.0], [20.5, 17.0])].iter().flat_map(|c| (0..6).map(|i| c.sample(i as f32 / 6.0))).chain([p(20.5, 17.0)]).collect();
            let inner: Vec<Pos2> = [cubic([15.0, 3.0], [12.7, 5.0], [11.5, 7.8], [11.5, 11.0]), cubic([11.5, 11.0], [12.0, 17.0], [16.0, 18.2], [20.5, 17.0])].iter().flat_map(|c| (0..9).map(|i| c.sample(i as f32 / 9.0))).chain([p(20.5, 17.0)]).collect();
            let along = |line: &[Pos2], t: f32| {
                let x = t * (line.len() - 1) as f32;
                let i = (x as usize).min(line.len() - 2);
                line[i] + (line[i + 1] - line[i]) * (x - i as f32)
            };
            for i in 0..18 {
                let (a, b) = (i as f32 / 18.0, (i + 1) as f32 / 18.0);
                painter.add(Shape::convex_polygon(vec![along(&outer, a), along(&outer, b), along(&inner, b), along(&inner, a)], ink, Stroke::new(0.5, ink)));
            }
            painter.add(Shape::line(outer, stroke));
            painter.add(Shape::line(inner, stroke));
        }
        _ => {
            let pts = [[12.0, 2.5], [14.8, 9.0], [21.8, 9.6], [16.5, 14.2], [18.1, 21.0], [12.0, 17.4], [5.9, 21.0], [7.5, 14.2], [2.2, 9.6], [9.2, 9.0]];
            let q: Vec<Pos2> = pts.iter().map(|[x, y]| p(*x, *y)).collect();
            let c = p(12.0, 12.8);
            for i in 0..q.len() {
                painter.add(Shape::convex_polygon(vec![c, q[i], q[(i + 1) % q.len()]], ink, Stroke::new(0.5, ink)));
            }
            painter.add(Shape::closed_line(q, stroke));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_side_bet_line_has_its_hand() {
        for kind in SideKind::EVERY {
            assert_eq!(side_bet_rows(kind).len(), kind.table().len(), "{kind:?}");
        }
    }
}
