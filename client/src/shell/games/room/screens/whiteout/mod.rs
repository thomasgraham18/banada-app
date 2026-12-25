//! Whiteout on its own page, as the approved drawing has it: cards that are
//! doorways on the big curved table, the storm growing in the doorway behind
//! it. The room does the seats, saving and sending; this draws the rules'
//! `View` and hands back a `Move`.
//!
//! `layout` says where everything stands, `storm` draws the doorway, `table`
//! the pile and the words on the felt, `seats` the others and their buddies,
//! `hand` your cards and the buttons, `panels` the two cards over the page.
//! The room, the table and the top row are the card table's (`full_table`,
//! `tabletop`); the cards are `banada_ui::whiteout_art`.

mod hand;
mod layout;
mod panels;
mod seats;
#[cfg(feature = "ui-testing")]
mod states;
mod storm;
mod table;
#[cfg(test)]
mod tests;
mod words;

use banada_core::games_cards::{Card, Face, Move, View};
use banada_ui::{self as kit, sprite::Pose, whiteout_art};
use eframe::egui::{self, emath::Rot2, pos2, vec2, Pos2, Rect, Sense};
use serde_json::Value;

use self::layout::Layout;
use super::{Asked, Host, Screen, Seated};
use crate::{
    games::save::IglooSave,
    shell::games::{
        full_table as ft,
        tabletop::{self, Stage, Top, TopRow},
    },
};

#[cfg(feature = "ui-testing")]
pub(in crate::shell) use states::{open as test_open, STATES as TEST_STATES};

/// Seconds a played card and a drawn one take to arrive.
const PLAYED: f64 = 0.46;
const DRAWN: f64 = 0.42;
/// A shake: that card can't be played.
const NUDGE: f64 = 0.26;

/// What a picked card still needs before it goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Asking {
    Colour,
    /// Sled Swap, its colour chosen: whose hand.
    Partner(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    Cards,
    More,
}

/// What is on its way, and since when.
#[derive(Default)]
struct Moving {
    /// What the last frame showed; `None` on the first: what is there then
    /// lies there already.
    seen: Option<(Option<banada_core::games_cards::Event>, usize, Vec<Card>)>,
    played: Option<f64>,
    drawn: Vec<(Card, f64)>,
    nudged: Option<(Card, f64)>,
}

#[derive(Default)]
pub struct Whiteout {
    /// The card lifted out of the hand.
    lifted: Option<Card>,
    asking: Option<Asking>,
    panel: Option<Panel>,
    /// Leaving costs shells and has been asked for once.
    asking_leave: bool,
    scene: ft::Scene,
    moving: Moving,
}

/// One frame's page.
struct Page<'a> {
    at: Layout,
    table: &'a Seated<'a>,
    view: &'a View,
    host: &'a Host<'a>,
    /// Things may move.
    moves: bool,
    /// You may move now.
    mine: bool,
    /// The seat at the foot of the page: yours, or looking on the first.
    bottom: usize,
    now: f64,
}

impl Page<'_> {
    /// Where seat `seat` sits (`None`: the one at the foot).
    fn seat_of(&self, seat: usize) -> Option<layout::Seat> {
        let n = self.table.seats.len().max(1);
        let after = (seat + n - self.bottom) % n;
        let order = layout::order(n - 1);
        after.checked_sub(1).and_then(|i| order.get(i)).map(|&slot| self.at.seat(slot))
    }
}

/// A card `w` units wide shown with its middle at `centre`, grown `scale` and
/// turned `angle` there: the rectangle it is made at (so that moving it makes
/// no new picture) and how it is placed.
fn posed(at: &Layout, centre: Pos2, w: f32, scale: f32, angle: f32) -> (Rect, Pose) {
    let places = &at.places;
    let foot = centre - Rot2::from_angle(angle) * vec2(0.0, -0.75 * w * scale);
    let size = vec2(places.len(w), places.len(w * 1.5));
    let rect = Rect::from_min_size(places.at(foot) - vec2(size.x / 2.0, size.y), size);
    (rect, Pose { scale: vec2(scale, scale), angle, ..Pose::default() })
}

/// A card face up with its shadow, in `rect` (units).
fn lay(painter: &egui::Painter, at: &Layout, rect: Rect, card: Card, dim: bool, lit: bool) {
    let (rect, pose) = posed(at, rect.center(), rect.width(), 1.0, 0.0);
    whiteout_art::paint_halo(painter, rect, lit, pose);
    whiteout_art::paint_card(painter, rect, card, dim, pose);
}

impl Whiteout {
    /// Note what arrived since the last frame.
    fn arrivals(&mut self, view: &View, now: f64, moves: bool) {
        let moving = &mut self.moving;
        if let Some((last, pile, hand)) = &moving.seen {
            if *last != view.last && view.last.is_some_and(|l| l.card.is_some()) {
                moving.played = Some(now);
            }
            if view.pile < *pile || view.hand.len() > hand.len() {
                let mut had = hand.clone();
                for &card in &view.hand {
                    match had.iter().position(|&c| c == card) {
                        Some(i) => {
                            had.swap_remove(i);
                        }
                        None => moving.drawn.push((card, now)),
                    }
                }
            }
        }
        moving.seen = Some((view.last, view.pile, view.hand.clone()));
        moving.drawn.retain(|d| moves && now - d.1 < DRAWN);
        moving.played = moving.played.filter(|t| moves && now - t < PLAYED);
        moving.nudged = moving.nudged.filter(|n| moves && now - n.1 < NUDGE);
    }

    /// A card of your hand pressed. Returns the move, if that was all it took.
    fn press(&mut self, view: &View, card: Card, now: f64) -> Option<Move> {
        if !view.may_play(card) {
            self.moving.nudged = Some((card, now));
            return None;
        }
        if self.lifted == Some(card) && self.asking.is_none() {
            return self.go(card);
        }
        (self.lifted, self.asking) = (Some(card), None);
        None
    }

    /// Play the lifted card: a card with no colour asks for one first.
    fn go(&mut self, card: Card) -> Option<Move> {
        if card.colour.is_none() {
            self.asking = Some(Asking::Colour);
            return None;
        }
        Some(Move::Play { card, colour: None, with: None })
    }

    fn colour(&mut self, view: &View, colour: u8) -> Option<Move> {
        let card = self.lifted?;
        // The last card goes out: nobody to swap with.
        if card.face == Face::SledSwap && view.hand.len() > 1 {
            self.asking = Some(Asking::Partner(colour));
            return None;
        }
        Some(Move::Play { card, colour: Some(colour), with: None })
    }

    /// Forget what no longer holds, and lift a card just drawn.
    fn tidy(&mut self, view: &View, mine: bool) {
        if !mine || self.lifted.is_some_and(|c| !view.may_play(c) || !view.hand.contains(&c)) {
            (self.lifted, self.asking) = (None, None);
        }
        if mine && self.lifted.is_none() {
            self.lifted = view.drawn.filter(|&c| view.may_play(c));
        }
    }

    /// The whole page, top row and all.
    fn page(&mut self, ui: &mut egui::Ui, table: &Seated, view: &View, host: &Host) -> (Option<Move>, Option<Asked>) {
        let rect = ui.available_rect_before_wrap();
        ui.allocate_rect(rect, Sense::hover());
        let ctx = ui.ctx().clone();
        let at = Layout::new(rect);
        let moves = table.moves && kit::smooth::watched(&ctx);
        let now = ctx.input(|i| i.time);
        let mine = !table.over && table.your == Some(view.turn);
        let page = Page { at, table, view, host, moves, mine, bottom: table.your.unwrap_or(0), now };
        self.tidy(view, mine);
        self.arrivals(view, now, moves);
        self.scene.begin(now, moves, &[1; 3]);

        let storm_at = if moves { now } else { 0.0 };
        ft::ice::wall(ui.painter(), &at.places);
        storm::snow(ui.painter(), &at, view.storm, storm_at);
        storm::stones(ui, &at, view.storm);
        ft::ice::table_edged(ui.painter(), &at.places, whiteout_art::INKS[usize::from(view.colour) % 4].gamma_multiply(0.69));
        // The snow never stands still.
        if moves {
            kit::smooth::next(&ctx);
        }

        let escape = ui.input_mut(|i| (self.panel.is_some() || self.asking.is_some()) && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if escape {
            if self.panel.take().is_none() {
                self.asking = None;
            }
            self.asking_leave = false;
        }

        table::way(ui, &page, self.asking == Some(Asking::Colour));
        table::said(ui, &page, self.lifted, self.asking);
        let mut chosen = table::cards(ui, &page, &self.moving);
        seats::fans(ui, &page);
        seats::buddies(ui, &page);
        let (pressed, asked) = self.hand(ui, &page);
        chosen = pressed.or(chosen);
        seats::says(ui, &page, &mut self.scene);
        chosen = self.choose(ui, &page).or(chosen);
        seats::pot(ui, &page);

        let row = TopRow { title: "Whiteout", modes: &[], chosen: 0, right: Some("Cards"), also: &[], extra: None, save: host.save, note: None, short: false, book: None };
        if tabletop::top_row_bare(ui, &Stage::new(&ctx, rect), &row, moves) == Some(Top::Right) {
            self.panel = if self.panel == Some(Panel::Cards) { None } else { Some(Panel::Cards) };
        }
        let asked = self.panels(ui, &page).or(asked);
        self.scene.finish(ui, &at.places, &|n| n.to_string());
        // The clock counts down.
        if table.left_ms.is_some() && !table.over {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
        if chosen.is_some() {
            (self.lifted, self.asking) = (None, None);
        }
        (chosen, asked)
    }
}

impl Screen for Whiteout {
    fn show(&mut self, ui: &mut egui::Ui, table: &Seated) -> Option<Value> {
        // Without a room round it (tests): nothing to leave, and no shells.
        let save = IglooSave::default();
        let host = Host { save: &save, leave: None, again: false, copy: false, pot: Vec::new() };
        self.show_whole(ui, table, &host).0
    }

    fn whole_window(&self) -> bool {
        true
    }

    fn show_whole(&mut self, ui: &mut egui::Ui, table: &Seated, host: &Host) -> (Option<Value>, Option<Asked>) {
        let Ok(view) = serde_json::from_value::<View>(table.view.clone()) else {
            ui.label("This game is from a newer Banada. Update to play it.");
            return (None, None);
        };
        let (chosen, asked) = self.page(ui, table, &view, host);
        (chosen.and_then(|m| serde_json::to_value(m).ok()), asked)
    }
}

/// The middle of the page's foot, where your cards lie: a played card of yours
/// comes from there.
fn hand_middle(at: &Layout) -> Pos2 {
    let card = at.hand(1, 0);
    pos2(at.places.cx, card.center().y)
}
