//! The first-time explanation: five steps at the table itself, with a made-up
//! hand drawn by the table's own code. What a step is about is bright and the
//! rest is dimmed, and the player's buddy says what it is. Nothing here
//! touches a game or the save: the page hears only that it has been read.

use banada_ui::decks::Look;
use std::{ops::Range, time::Duration};

use banada_core::{
    buddy::{Buddy, Glow, Species, Temper},
    holdem::{Card, Legal, Mine, Move, Spot, Street, TableView, SEATS},
};
use eframe::egui::{text::{LayoutJob, TextFormat}, layers::ShapeIdx, Shape};

use super::{
    super::{
        full_table::{ink, places::Places, poker::Teach, rack},
        tabletop as tt, *,
    },
    table::draw::{Chair, Input, Phase, Pressed, Table, Who},
};
use crate::games::holdem::ME;

/// A card by rank (1, the ace, to 13) and suit (snowflake, fish, moon, star).
pub(super) const fn card(rank: u8, suit: u8) -> Card {
    Card(suit * 13 + rank - 1)
}

/// The made-up hand.
const MINE: [Card; 2] = [card(13, 0), card(9, 3)];
const BOARD: [Card; 5] = [card(9, 1), card(4, 0), card(13, 2), card(2, 1), card(8, 3)];
/// The best five of those seven.
const BEST: [Card; 5] = [MINE[0], MINE[1], BOARD[0], BOARD[2], BOARD[4]];
const CHIPS: u32 = 980;
/// The others, from seat 1: name, animal, colours and chips. Everybody began
/// with a thousand and has put in twenty.
const OTHERS: [(&str, Species, Glow, Glow, u32); 4] = [
    ("Comet", Species::Owl, Glow::Violet, Glow::Cyan, 980),
    ("Moose", Species::Bear, Glow::Cyan, Glow::Mint, 980),
    ("Pixel", Species::Griffin, Glow::Amber, Glow::Violet, 980),
    ("Bolt", Species::Hare, Glow::Violet, Glow::Amber, 980),
];
/// The seat that has bet, when it is the player's turn.
const BETTOR: usize = 2;
/// A seat nobody sits in has the button, so that nobody is called the dealer.
const BUTTON: usize = SEATS - 1;

const STEPS: usize = 5;
const MIDDLE: usize = 1;
const FIVE: usize = 2;
const TURN: usize = 3;
const WIN: usize = 4;

/// What the buddy says: a sentence with its bold words in the middle of it,
/// and a smaller one under it.
struct Words {
    before: &'static str,
    bold: &'static str,
    after: &'static str,
    small: &'static str,
}

const fn said(before: &'static str, bold: &'static str, after: &'static str, small: &'static str) -> Words {
    Words { before, bold, after, small }
}

const SAID: [Words; STEPS] = [
    said("These two cards are ", "yours", ".", "Nobody else sees them."),
    said("Five more go in the middle, for ", "all of you", ".", "Three first, then one, then one. You can bet each time."),
    said("Your ", "best five", " of those seven count.", "Here: two kings and two nines. That is two pair."),
    said("Moose bet 60. Now it’s ", "your turn", ".", "Press one and see what it does."),
    said("Win ", "everybody’s chips", " and you win the game.", "They are only for this game, never your shells. Two seats must put in a bet each hand: the blinds. They grow."),
];

/// What the buddy says of Fold, Call and Raise once one is pressed.
const TRIED: [Words; 3] = [
    said("You ", "fold", ": you leave this hand.", "You put in nothing more. The next hand is a new start."),
    said("You ", "call", ": you match the 60 and stay in.", "If nobody has bet, it is called Check, and it’s free."),
    said("You ", "raise", ": now they have to pay more.", "If everybody else folds, the pot is yours, whatever you had."),
];

/// How dark what a step isn't about lies.
const DARK: f32 = 0.66;
/// Seconds for the light to move, and for new words to come.
const FADE: f32 = 0.35;
/// How long the buddy is pleased about a raise.
const PLEASED: f64 = 1.6;

/// The parts of the table a step can be about.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Seat(usize),
    Pot,
    Board,
    Cards,
    /// What they make, under them.
    Made,
    Hands,
    /// Your chips: their number and the ring over it, and the stack itself.
    Chips,
    Stack,
    /// Fold, Call and Raise.
    Key(usize),
}

const PARTS: [Part; 14] = [
    Part::Seat(0), Part::Seat(1), Part::Seat(2), Part::Seat(3),
    Part::Pot, Part::Board, Part::Cards, Part::Made, Part::Hands, Part::Chips, Part::Stack,
    Part::Key(0), Part::Key(1), Part::Key(2),
];

/// Is `part` what `step` is about? `tried`: the move pressed on the player's
/// turn. Which of the shared cards count, the table shows itself.
fn lit(part: Part, step: usize, tried: Option<usize>) -> bool {
    match part {
        Part::Seat(at) => step == WIN || step == TURN && at + 1 == BETTOR,
        Part::Pot | Part::Chips => step == TURN || step == WIN,
        Part::Board => matches!(step, MIDDLE | FIVE | TURN),
        Part::Cards => matches!(step, 0 | FIVE | TURN),
        Part::Made | Part::Hands => step == FIVE,
        Part::Stack => step == WIN,
        Part::Key(i) => step == TURN && tried.is_none_or(|t| t == i),
    }
}

/// Where `part` lies, in the table's units.
fn area(places: &Places, part: Part) -> Rect {
    let p = |big: f32, small: f32| places.pick(big, small);
    match part {
        Part::Seat(at) => {
            let [a, b] = places.seat_cards(at, false);
            places.seat_picture(at).union(places.seat_name(at).shrink2(vec2(p(14.0, 12.0), 0.0))).union(a.union(b)).union(places.seat_ring_box(at))
        }
        Part::Pot => {
            let (chips, words) = places.pot_row(p(54.0, 36.0), true);
            Rect::from_center_size(chips, Vec2::splat(p(64.0, 44.0))).union(Rect::from_center_size(pos2(words + p(27.0, 18.0), chips.y), vec2(p(54.0, 36.0), p(56.0, 40.0))))
        }
        Part::Board => places.board_card(0).union(places.board_card(4)),
        Part::Cards => places.my_card(0).union(places.my_card(1)),
        Part::Made => Rect::from_center_size(places.makes(), vec2(p(190.0, 150.0), p(28.0, 22.0))),
        Part::Hands => places.hands_key(),
        Part::Chips => places.your_ring_box().union(Rect::from_center_size(places.my_chips() + vec2(0.0, p(11.0, 8.0)), vec2(p(116.0, 84.0), p(26.0, 18.0)))),
        Part::Stack => {
            // Past the middle of "Restack", as far as it is yours all the way down.
            let mut all = places.poker.map_or(Rect::NOTHING, |own| own.felt.into_iter().skip(1).flatten().fold(own.felt[0].unwrap_or(Rect::NOTHING), |all, r| if own.tall { all.union(r) } else { r }));
            all.min.y += p(25.0, 19.5);
            all
        }
        Part::Key(i) => places.move_keys()[i],
    }
}

/// Darken `painted`, all but the things that lie where `lights` are (on the screen, each this bright). The felt round
/// them stays as dark as the rest, so a light has no edge to see. `soft`: how
/// far past its light a thing may reach. A card on its way (`Table::dealt_to`)
/// is as bright as where it goes.
fn dark(painter: &Painter, table: &Table, painted: Range<ShapeIdx>, lights: &[(Rect, f32)], soft: f32) {
    let keep = |shape: &Shape, to: Option<Pos2>| {
        let own = shape.visual_bounding_rect();
        // Two lights over one thing: the brighter counts.
        let light = lights.iter().filter(|(rect, _)| match to {
            Some(to) => rect.contains(to),
            None => rect.expand(soft).contains_rect(own) && rect.contains(own.center()),
        });
        1.0 - DARK * (1.0 - light.fold(0.0, |most: f32, l| most.max(l.1)))
    };
    let layer = painter.layer_id();
    painter.ctx().graphics_mut(|g| {
        for i in painted.start.0..painted.end.0 {
            let to = table.dealt_to(i);
            g.entry(layer).mutate_shape(ShapeIdx(i), |s| dim(&mut s.shape, &|shape| keep(shape, to)));
        }
    });
}

/// Each thing in `shape` as bright as `keep` says.
fn dim(shape: &mut Shape, keep: &impl Fn(&Shape) -> f32) {
    if let Shape::Vec(all) = shape {
        all.iter_mut().for_each(|s| dim(s, keep));
        return;
    }
    let bright = keep(shape);
    if bright < 1.0 {
        let part = move |c: u8| (f32::from(c) * bright).round() as u8;
        egui::epaint::shape_transform::adjust_colors(shape, move |c| {
            if *c != Color32::PLACEHOLDER {
                *c = Color32::from_rgba_premultiplied(part(c.r()), part(c.g()), part(c.b()), c.a());
            }
        });
    }
}

/// The table as the made-up hand has it at `step`.
fn view(step: usize) -> TableView {
    let spot = |stack| Spot { stack, ..Spot::default() };
    let mut seats = vec![spot(CHIPS)];
    seats.extend(OTHERS.iter().map(|o| spot(o.4)));
    seats.resize(SEATS, Spot { out: true, ..Spot::default() });
    if step == TURN {
        seats[BETTOR] = Spot { bet: 60, stack: CHIPS - 60, last: Some(Move::Raise { to: 60 }), ..Spot::default() };
    }
    let (street, board) = if step == 0 { (Street::Preflop, Vec::new()) } else { (Street::River, BOARD.to_vec()) };
    TableView { hand: 1, step: 0, street, button: BUTTON, blinds: (10, 20), level: 0, board, pots: vec![if step == TURN { 160 } else { 100 }], bet: if step == TURN { 60 } else { 0 }, turn: (step == TURN).then_some(ME), seats, end: None }
}

/// The player's side of it.
fn own(step: usize) -> Mine {
    let legal = Legal { check: false, call: Some(60), raise: Some((120, CHIPS)) };
    Mine { seat: ME, cards: MINE.to_vec(), legal: (step == TURN).then_some(legal), words: String::new() }
}

/// The others, and the player with no buddy at the table: it is by the talk.
fn chairs(me: &str) -> [Chair; SEATS] {
    std::array::from_fn(|i| {
        let who = if i == ME {
            Who { name: me.to_owned(), ..Who::default() }
        } else {
            let Some(&(name, species, glow, accent, _)) = OTHERS.get(i - 1) else { return Chair::Empty };
            let buddy = Buddy { species, glow, accent, temper: Temper::Chatty, aura: None };
            Who { name: name.to_owned(), look: Some(Dressed::plain(buddy)), ..Who::default() }
        };
        Chair::Taken(Box::new(who))
    })
}

#[derive(Default)]
pub struct Lesson {
    step: usize,
    /// The table has `step`'s hand on it.
    laid: bool,
    /// The move pressed on the player's turn, and when.
    tried: Option<(usize, f64)>,
    table: Table,
}

impl Lesson {
    /// To `step` (0 to 4). The middle is laid again each time it is explained.
    pub fn go(&mut self, step: usize) {
        self.step = step.min(STEPS - 1);
        (self.tried, self.laid) = (None, false);
    }

    /// `ui` is the whole page; the top row is drawn over it. True once the
    /// player has been through it.
    pub fn show(&mut self, ui: &mut egui::Ui, buddy: &Dressed, name: &str, look: Look, moves: bool, time: f64) -> bool {
        let (places, teach) = Places::lesson(ui.max_rect());
        let (view, mine) = (view(self.step), own(self.step));
        if !std::mem::replace(&mut self.laid, true) {
            let count: &[Card] = if self.step == FIVE { &BEST } else { &[] };
            self.table.teach(&view, &mine, count, (self.step == 0, self.step == MIDDLE), time);
        }
        self.table.advance(Some(&view), Some(&mine), moves, time);
        let chairs = chairs(name);
        let input = Input {
            phase: Phase::Hand,
            view: Some(&view),
            mine: Some(&mine),
            chairs: &chairs,
            me: Some(ME),
            clock: None,
            keys: &[],
            trouble: None,
            // The buddy explains, not he.
            walrus: Some(""),
            leaving: false,
            leave_costs: "",
            note: None,
            picker: None,
            ask: false,
            skip: false,
            show_cards: false,
            prizes: None,
            log: &[],
            tip: None,
            covered: false,
            card_look: look,
            lesson: true,
        };
        // What lies behind the table is dark too.
        ui.painter().rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(2, 3, 15).gamma_multiply(DARK));
        let from = ui.painter().add(Shape::Noop);
        if let Some(Pressed::Move(pressed)) = self.table.draw(ui, &places, &input) {
            let which = match pressed {
                Move::Fold => 0,
                Move::Check | Move::Call => 1,
                Move::Raise { .. } => 2,
            };
            self.tried = Some((which, time));
            ui.ctx().request_repaint();
        }
        let secs = if moves { FADE } else { 0.0 };
        let tried = self.tried.map(|t| t.0);
        let lights: Vec<_> = PARTS.iter().enumerate().filter_map(|(i, &part)| {
            let bright = ui.ctx().animate_bool_with_time(egui::Id::unique(("holdem-lesson", i)), lit(part, self.step, tried), secs);
            (bright > 0.0).then(|| (places.area(area(&places, part)).expand(places.len(places.pick(4.0, 2.5))), bright))
        }).collect();
        let end = ui.painter().add(Shape::Noop);
        // The wall, Mr. Walrus and his card box are never what a step is about,
        // though a buddy may stand close to them.
        dark(ui.painter(), &self.table, from..self.table.ground(), &[], 0.0);
        dark(ui.painter(), &self.table, self.table.ground()..end, &lights, places.len(places.pick(24.0, 16.0)));
        self.teacher(ui, &places, &teach, buddy, name, moves, time)
    }

    /// The buddy, what it says, the button and the dots.
    #[allow(clippy::too_many_arguments)]
    fn teacher(&mut self, ui: &mut egui::Ui, places: &Places, teach: &Teach, buddy: &Dressed, name: &str, moves: bool, time: f64) -> bool {
        let mut pose = kit::sprite::Pose::default();
        if let Some((2, since)) = self.tried.filter(|t| moves && time - t.1 < PLEASED) {
            pose.play = Some((kit::sprite::Play::Happy, time - since));
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let picture = places.my_picture();
        let (foot, size) = places.poker_painted(picture);
        let grown = places.len(size) * (0.65 + 0.35 * buddy.relative_size().min(1.0));
        art::paint_buddy(ui.painter(), buddy, crate::shell::buddy::standing(buddy, places.at(foot), grown), grown, pose);
        tt::named(ui, places.area(picture), name);
        let key = (self.step, self.tried.map(|t| t.0));
        let words = key.1.map_or(&SAID[self.step], |i| &TRIED[i]);
        talk(ui, places, places.area(teach.talk), words, name, egui::Id::unique(("holdem-talk", key)), moves);

        let mut done = false;
        if rack::next(ui, places, teach.go, if self.step == WIN { "Deal me in" } else { "Next" }) {
            if self.step == WIN {
                done = true;
            } else {
                self.go(self.step + 1);
            }
            ui.ctx().request_repaint();
        }
        let wide = teach.dots.width() / STEPS as f32;
        for i in 0..STEPS {
            let rect = places.area(Rect::from_min_size(teach.dots.min + vec2(i as f32 * wide, 0.0), vec2(wide, teach.dots.height())));
            let response = ui.interact(rect, ui.scope_id().with(("lesson-dot", i)), Sense::click());
            let on = i == self.step;
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Step {}", i + 1)));
            let radius = places.len(places.pick(6.0, 4.5)).max(4.0);
            let painter = ui.painter();
            if i <= self.step {
                painter.circle_filled(rect.center(), radius, if on { ink::CYAN } else { ink::CYAN.gamma_multiply(0.5) });
            } else {
                painter.circle_stroke(rect.center(), radius - 0.75, Stroke::new(1.5, ink::MUTED));
            }
            if response.has_focus() {
                painter.circle_stroke(rect.center(), radius + 3.0, Stroke::new(1.5, kit::look().accent_hover));
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                self.go(i);
                ui.ctx().request_repaint();
            }
        }
        done
    }
}

/// The talk box: the words in the middle of its height, written smaller until
/// they fit.
fn talk(ui: &egui::Ui, places: &Places, rect: Rect, words: &Words, name: &str, id: egui::Id, moves: bool) {
    let shown = ui.ctx().animate_bool_with_time(id, true, if moves { FADE } else { 0.0 });
    let mut painter = ui.painter().clone();
    let p = |big: f32, small: f32| places.len(places.pick(big, small));
    painter.rect(rect, p(16.0, 12.0), ink::GROUND, Stroke::new(p(1.5, 1.2).max(1.0), ink::CYAN), egui::StrokeKind::Inside);
    painter.multiply_opacity(shown);
    let pad = vec2(p(24.0, 16.0), p(8.0, 6.0));
    let room = rect.size() - 2.0 * pad;
    let mut scale = 1.0;
    let galley = loop {
        let big = places.font(places.pick(22.0, 17.0) * scale);
        let small = places.font(places.pick(16.0, 13.5) * scale);
        let mut job = LayoutJob::default();
        job.wrap.max_width = room.x;
        job.append(words.before, 0.0, TextFormat::simple(text(big), ink::WARM));
        job.append(words.bold, 0.0, TextFormat::simple(text_strong(big), ink::CYAN));
        job.append(words.after, 0.0, TextFormat::simple(text(big), ink::WARM));
        // A thin empty line between the two.
        job.append("\n", 0.0, TextFormat::simple(text(big), ink::WARM));
        job.append("\n", 0.0, TextFormat::simple(text(big * 0.45), ink::WARM));
        job.append(words.small, 0.0, TextFormat::simple(text(small), ink::TEXT));
        let galley = painter.layout_job(job);
        if galley.size().y <= room.y || scale <= 0.6 {
            break galley;
        }
        scale -= 0.04;
    };
    let at = pos2(rect.left() + pad.x, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, ink::TEXT);
    tt::named(ui, rect, &format!("{name} says: {}{}{} {}", words.before, words.bold, words.after, words.small));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_lights_what_it_is_about() {
        let on = |step, tried| PARTS.into_iter().filter(|&p| lit(p, step, tried)).collect::<Vec<_>>();
        assert_eq!(on(0, None), [Part::Cards]);
        assert_eq!(on(MIDDLE, None), [Part::Board]);
        assert_eq!(on(FIVE, None), [Part::Board, Part::Cards, Part::Made, Part::Hands]);
        let turn = [Part::Seat(BETTOR - 1), Part::Pot, Part::Board, Part::Cards, Part::Chips];
        assert_eq!(on(TURN, None), [&turn[..], &[Part::Key(0), Part::Key(1), Part::Key(2)]].concat());
        assert_eq!(on(TURN, Some(2)), [&turn[..], &[Part::Key(2)]].concat());
        assert_eq!(on(WIN, None), [Part::Seat(0), Part::Seat(1), Part::Seat(2), Part::Seat(3), Part::Pot, Part::Chips, Part::Stack]);
    }

    /// The named five are the best of the seven, and Moose's bet and the
    /// raise are what the keys say.
    #[test]
    fn the_made_up_hand_is_what_the_buddy_says() {
        let seven = [MINE.as_slice(), BOARD.as_slice()].concat();
        let best = banada_core::holdem::best(&seven);
        assert_eq!(best.words(), "Two pair, kings and nines");
        assert!(best.five.iter().all(|c| BEST.contains(c)), "{:?}", best.five);
        assert_eq!(OTHERS[BETTOR - 1].0, "Moose");
        assert!(SAID[TURN].before.starts_with("Moose bet 60."));
        // Everybody began with as many chips.
        for step in 0..STEPS {
            let v = view(step);
            let all: u32 = v.seats.iter().map(|s| s.stack).sum::<u32>() + v.pots.iter().sum::<u32>();
            assert_eq!(all, banada_core::holdem::START * 5, "step {step}");
        }
    }

    /// The lesson's own things touch nothing it explains, nor each other, in
    /// any window.
    #[test]
    fn the_talk_has_room_of_its_own() {
        for size in [vec2(860.0, 620.0), vec2(960.0, 624.0), vec2(1280.0, 764.0), vec2(1366.0, 732.0), vec2(1024.0, 732.0), vec2(1720.0, 1264.0), vec2(1920.0, 1044.0), vec2(3440.0, 1404.0), vec2(700.0, 1064.0), vec2(1000.0, 1364.0), vec2(600.0, 860.0), vec2(2900.0, 660.0)] {
            let (places, teach) = Places::lesson(Rect::from_min_size(pos2(10.0, 20.0), size));
            let own = [("talk", teach.talk), ("go", teach.go), ("dots", teach.dots), ("buddy", places.my_picture())];
            let felt = Rect::from_min_max(pos2(places.cx - places.rx, places.yb), pos2(places.cx + places.rx, places.vh - places.pick(36.0, 23.0)));
            for (i, (name, rect)) in own.iter().enumerate() {
                assert!(felt.contains_rect(*rect), "{size}: {name} {rect:?} off the felt {felt:?}");
                for (other, there) in &own[i + 1..] {
                    let within = *name == "talk" && *other == "dots" && rect.contains_rect(*there);
                    assert!(within || !rect.expand(1.0).intersects(*there), "{size}: {name} {rect:?} and {other} {there:?}");
                }
                for part in PARTS {
                    assert!(!rect.expand(3.0).intersects(area(&places, part)), "{size}: {name} {rect:?} and {part:?} {:?}", area(&places, part));
                }
            }
        }
    }
}
