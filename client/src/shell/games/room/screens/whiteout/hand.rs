//! Your cards at the foot of the table, the one button under them, and the
//! choice of a colour or of who to swap with.

use banada_core::games_cards::{Card, Move, COLOURS};
use banada_ui::{self as kit, whiteout_art};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::{
    hand_middle, lay,
    layout::Layout,
    posed, seats,
    table::{ground, line, strong},
    words, Asking, Page, Panel, Whiteout, DRAWN, NUDGE,
};
use crate::shell::games::{
    full_table::labels,
    room::screens::Asked,
    tabletop::{self as top, Action, Stage},
};

/// The stage the tables' buttons are drawn on, in this page's units.
fn stage(at: &Layout) -> Stage {
    let p = &at.places;
    Stage { frame: p.rect, small: p.small, u: p.s, w: p.vw, h: p.vh }
}

/// A button in `rect` (units).
pub(super) fn button(ui: &mut egui::Ui, page: &Page, rect: Rect, action: &Action) -> bool {
    top::action_button(ui, &stage(&page.at), page.at.places.area(rect), action, page.moves)
}

fn quiet<'a>(at: &Layout, name: &'a str) -> Action<'a> {
    let size = at.p(16.0, 13.0);
    Action::new(name, "", kit::pal::text()).sizes(size, size)
}

/// The one button that is lit.
fn go<'a>(at: &Layout, name: &'a str, does: &'a str) -> Action<'a> {
    Action::new(name, does, kit::pal::coral()).lit().sizes(at.p(27.0, 20.0), at.p(14.5, 12.5))
}

/// Your cards sorted by colour, then number, so that a match is easy to find.
pub(super) fn sorted(hand: &[Card]) -> Vec<Card> {
    let mut hand = hand.to_vec();
    hand.sort_by_key(|c| (c.colour.unwrap_or(COLOURS), words::rank(c.face)));
    hand
}

impl Whiteout {
    /// Your buddy, your cards and what you can press.
    pub(super) fn hand(&mut self, ui: &mut egui::Ui, page: &Page) -> (Option<Move>, Option<Asked>) {
        let (at, view, table) = (&page.at, page.view, page.table);
        let (foot, size) = at.me();
        seats::buddy(ui, page, page.bottom, foot, size, false);
        if let Some(left) = seats::clock(page, page.bottom).filter(|_| table.your.is_some()) {
            let style = labels::mono(&at.places, at.p(19.0, 14.0), 0.0, false);
            line(ui, at, foot.x + size * 0.5, foot.y - size * 0.3, Align2::LEFT_CENTER, 80.0, &left, &style, kit::pal::mint());
        }
        if table.your.is_none() {
            // Looking on: the first seat's cards, face down.
            let held = view.counts.get(page.bottom).copied().unwrap_or(0);
            let centre = hand_middle(at);
            seats::fan(ui.painter(), at, centre, held);
            seats::who(ui, page, page.bottom, centre.x, centre.y + at.p(46.0, 32.0), Align2::CENTER_CENTER);
            return (None, self.buttons(ui, page).1);
        }

        let mut chosen = None;
        let hand = sorted(&view.hand);
        let n = hand.len();
        let (some, more) = at.raise();
        let painter = ui.painter().clone();
        // Of two cards alike, only one is lifted.
        let mut up_already = false;
        let mut arriving: Vec<(Card, f64)> = self.moving.drawn.clone();
        for (j, &card) in hand.iter().enumerate() {
            let lying = at.hand(n, j);
            let playable = page.mine && view.may_play(card);
            let up = playable && self.lifted == Some(card) && !std::mem::replace(&mut up_already, true);
            let id = ui.scope_id().with(("hand", j));
            let response = ui.interact(at.places.area(lying.translate(vec2(0.0, if up { -more } else { 0.0 }))), id, if page.mine { Sense::click() } else { Sense::hover() });
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, playable, words::name(card)));
            if playable && response.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if page.mine && response.clicked() {
                chosen = self.press(view, card, page.now).or(chosen);
            }
            let raise = if up {
                more
            } else if page.mine && (response.hovered() || response.has_focus()) {
                10.0
            } else if playable {
                some
            } else {
                0.0
            };
            // The same card keeps its place as the others close up.
            let nth = hand[..j].iter().filter(|&&c| c == card).count();
            let key = egui::Id::unique(("whiteout-card", card.colour, words::rank(card.face), nth));
            let long = if page.moves { 0.2 } else { 0.0 };
            let x = ui.ctx().animate_value_with_time(key.with("x"), lying.left(), long);
            let y = ui.ctx().animate_value_with_time(key.with("y"), lying.top() - raise, long);
            let mut rect = Rect::from_min_size(pos2(x, y), lying.size());
            if let Some((_, since)) = self.moving.nudged.filter(|m| m.0 == card) {
                let t = ((page.now - since) / NUDGE).clamp(0.0, 1.0) as f32;
                rect = rect.translate(vec2(5.0 * (t * std::f32::consts::TAU * 2.0).sin() * (1.0 - t), 0.0));
            }
            let dim = page.mine && !playable;
            match arriving.iter().position(|d| d.0 == card) {
                Some(i) => {
                    let since = arriving.swap_remove(i).1;
                    let p = 1.0 - (1.0 - ((page.now - since) / DRAWN).clamp(0.0, 1.0) as f32).powi(3);
                    let from = at.pile_and_top(table.over).0;
                    let (rect, pose) = posed(at, from.lerp(rect.center(), p), rect.width(), 1.0, 0.0);
                    whiteout_art::paint_card(&painter, rect, card, dim, pose);
                }
                None => lay(&painter, at, rect, card, dim, up),
            }
        }
        if n == 1 && !table.over {
            let size = at.p(38.0, 24.0);
            let style = top::Type { font: kit::script(at.places.font(size)), ..strong(at, size) };
            let y = at.hand(1, 0).bottom() + at.p(14.0, 6.0) + size * 0.5;
            let under = ui.painter().add(egui::Shape::Noop);
            let taken = line(ui, at, at.places.cx, y.min(at.act() - size * 0.4), Align2::CENTER_CENTER, 600.0, "Brrr! One card left.", &style, kit::pal::cyan());
            ground(ui, at, under, taken);
        }
        let (pressed, asked) = self.buttons(ui, page);
        (pressed.or(chosen), asked)
    }

    /// The buttons under the table.
    fn buttons(&mut self, ui: &mut egui::Ui, page: &Page) -> (Option<Move>, Option<Asked>) {
        let (at, view, table, host) = (&page.at, page.view, page.table, page.host);
        let places = &at.places;
        let (cx, y) = (places.cx, at.act() + at.p(4.0, 3.0));
        let wide = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x - w / 2.0, y), vec2(w, h));
        let tall = at.p(76.0, 58.0);
        let (mut chosen, mut asked) = (None, None);
        if host.leave.is_some() {
            let w = at.p(110.0, 80.0);
            let rect = Rect::from_min_size(pos2(places.vw - w - at.p(36.0, 14.0), y + at.p(12.0, 8.0)), vec2(w, at.p(52.0, 42.0)));
            if button(ui, page, rect, &quiet(at, "More")) {
                self.panel = Some(Panel::More);
            }
        }
        if table.over {
            let won = table.your.is_some_and(|y| table.winners.contains(&y));
            let w = at.p(320.0, 260.0);
            let mut beside = cx;
            if host.again {
                if button(ui, page, wide(cx, y, w, tall), &go(at, "Play again", if won { "same table" } else { "get them back" })) {
                    asked = Some(Asked::Again);
                }
                beside = cx + w / 2.0 + at.p(110.0, 80.0);
            }
            let copy = wide(beside, y + at.p(12.0, 8.0), at.p(180.0, 136.0), at.p(52.0, 42.0));
            if host.copy && button(ui, page, copy, &quiet(at, "Copy result")) {
                asked = Some(Asked::CopyResult);
            }
        } else if !page.mine {
            let name = table.seats.get(view.turn).map_or("Someone", |f| f.name.as_str());
            let style = labels::sans(places, at.p(17.0, 14.0));
            line(ui, at, cx, y + at.p(36.0, 26.0), Align2::CENTER_CENTER, 400.0, &format!("{name} is choosing..."), &style, kit::pal::text_body());
        } else if self.asking.is_none() {
            if let Some(card) = self.lifted {
                let drawn = view.drawn.is_some();
                let shift = if drawn { at.p(120.0, 96.0) } else { 0.0 };
                if button(ui, page, wide(cx + shift, y, at.p(250.0, 200.0), tall), &go(at, "Play it", &words::name(card))) {
                    chosen = self.go(card);
                }
                let keep = Rect::from_min_size(pos2(cx - at.p(200.0, 160.0), y + at.p(14.0, 10.0)), vec2(at.p(170.0, 134.0), at.p(48.0, 40.0)));
                if drawn && button(ui, page, keep, &quiet(at, "Keep it")) {
                    chosen = Some(Move::Keep);
                }
            } else if view.drawn.is_none() {
                if view.hand.iter().any(|&c| view.may_play(c)) {
                    let rect = wide(cx, y + at.p(12.0, 8.0), at.p(230.0, 184.0), at.p(52.0, 42.0));
                    if button(ui, page, rect, &quiet(at, "Draw a card")) {
                        chosen = Some(Move::Draw);
                    }
                } else if button(ui, page, wide(cx, y, at.p(250.0, 200.0), tall), &go(at, "Draw a card", &format!("{} left", view.pile))) {
                    chosen = Some(Move::Draw);
                }
            }
        }
        (chosen, asked)
    }

    /// The four colours over the pile, or the buddies to swap with.
    pub(super) fn choose(&mut self, ui: &mut egui::Ui, page: &Page) -> Option<Move> {
        let (at, view, table) = (&page.at, page.view, page.table);
        let places = &at.places;
        match self.asking? {
            Asking::Colour => {
                let (q, g) = (at.p(100.0, 66.0), at.p(16.0, 10.0));
                let py = at.pile_and_top(false).0.y;
                let veil = Rect::from_min_size(pos2(places.cx - 2.6 * q - g, py - q * 0.75 - at.p(16.0, 9.0)), vec2(5.2 * q + 2.0 * g, q * 1.5 + at.p(32.0, 20.0)));
                ui.interact(places.area(veil), ui.scope_id().with("colour-veil"), Sense::click());
                ui.painter().rect_filled(places.area(veil), places.len(24.0), Color32::from_rgb(0x0b, 0x1a, 0x40));
                let mut chosen = None;
                for colour in 0..COLOURS {
                    let x = places.cx + (f32::from(colour) - 2.0) * (q + g) + g / 2.0;
                    let rect = Rect::from_min_size(pos2(x, py - q * 0.75), vec2(q, q * 1.5));
                    let name = words::colour_name(colour);
                    let response = ui.interact(places.area(rect), ui.scope_id().with(("colour", colour)), Sense::click());
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                    let hot = response.hovered() || response.has_focus();
                    let lift = if hot { vec2(0.0, -8.0) } else { vec2(0.0, 0.0) };
                    let (area, pose) = posed(at, rect.center() + lift, q, 1.0, 0.0);
                    whiteout_art::paint_halo(ui.painter(), area, hot, pose);
                    whiteout_art::paint_choice(ui.painter(), area, colour, pose);
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        chosen = Some(colour);
                    }
                }
                chosen.and_then(|c| self.colour(view, c))
            }
            Asking::Partner(colour) => {
                let card = self.lifted?;
                let mut chosen = None;
                for (seat, face) in table.seats.iter().enumerate() {
                    let Some(s) = page.seat_of(seat) else { continue };
                    let b = s.size;
                    // Round the buddy and the name under it. In the doorway the
                    // name is off to the side and the prompt is just below.
                    let under = if s.mid { b * 0.08 } else { at.p(52.0, 40.0) };
                    // As wide as the longest name with its rank, and on the page.
                    let w = (b * 1.24).max(at.p(160.0, 124.0));
                    let rect = places.area(Rect::from_min_size(s.foot - vec2(w / 2.0, b), vec2(w, b + under))).intersect(places.rect.shrink(2.0));
                    let response = ui.interact(rect, ui.scope_id().with(("swap", seat)), Sense::click());
                    let name = format!("Swap with {}", face.name);
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                    let fill = if response.hovered() || response.has_focus() { 0.2 } else { 0.08 };
                    let painter = ui.painter();
                    painter.rect_filled(rect, places.len(18.0), kit::tokens::AMBER.gamma_multiply(fill));
                    painter.rect_stroke(rect, places.len(18.0), Stroke::new(2.0, kit::tokens::AMBER), StrokeKind::Inside);
                    let style = labels::mono(places, at.p(14.0, 12.0), 0.0, true);
                    // At the top, where it covers neither the buddy nor its name.
                    top::words(painter, rect.center_top() + vec2(0.0, places.len(6.0)), Align2::CENTER_TOP, rect.width(), "Swap", &style, kit::pal::amber());
                    if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        chosen = Some(seat);
                    }
                }
                chosen.map(|with| Move::Play { card, colour: Some(colour), with: Some(with) })
            }
        }
    }
}
