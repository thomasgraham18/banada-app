//! The first-time explanation: five steps at the table itself, with a made-up
//! hand drawn by the table's own code. What a step is about is lit and the
//! rest is dimmed, and the player's buddy says what it is. Nothing here
//! touches a game or the save: the page hears only that it has been read.

use banada_ui::decks::Look;
use std::time::Duration;

use banada_core::{
    buddy::{Buddy, Glow, Species, Temper},
    holdem::{Card, Legal, Mine, Move, Spot, Street, TableView, SEATS},
};
use eframe::egui::text::{LayoutJob, TextFormat};

use super::{
    super::{
        tabletop::{self as tt, Action},
        *,
    },
    controls::Controls,
    felt::{Felt, Light, Scene, Seat},
    guide, words,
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
const WORDS: &str = "Two pair, kings and nines";
const CHIPS: u32 = 980;
/// The others, from seat 1: name, animal, colours and chips.
const OTHERS: [(&str, Species, Glow, Glow, u32); 4] = [
    ("Comet", Species::Owl, Glow::Violet, Glow::Cyan, 980),
    ("Moose", Species::Bear, Glow::Cyan, Glow::Mint, 920),
    ("Pixel", Species::Griffin, Glow::Amber, Glow::Violet, 1000),
    ("Bolt", Species::Hare, Glow::Violet, Glow::Amber, 990),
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

/// How brightly what a step isn't about is drawn.
const QUIET: f32 = 0.34;
/// The moves are thin outlines: a little more, or they are gone.
const QUIET_MOVE: f32 = 0.5;
/// Seconds for a part to light up or go quiet, and for new words to come.
const FADE: f32 = 0.35;
/// How long the buddy is pleased about a raise.
const PLEASED: f64 = 1.6;

/// What `step` lights. `tried`: the move pressed on the player's turn.
fn light(step: usize, tried: Option<usize>) -> Light {
    let on = |yes: bool| if yes { 1.0 } else { QUIET };
    Light {
        seats: std::array::from_fn(|seat| on(step == WIN || step == TURN && seat == BETTOR)),
        pot: on(step == TURN || step == WIN),
        board: std::array::from_fn(|i| on(match step {
            MIDDLE | TURN => true,
            FIVE => BEST.contains(&BOARD[i]),
            _ => false,
        })),
        cards: on(step == 0 || step == FIVE || step == TURN),
        chips: on(step == TURN || step == WIN),
        best: on(step == FIVE),
        buttons: std::array::from_fn(|i| if step == TURN && tried.is_none_or(|t| t == i) { 1.0 } else { QUIET_MOVE }),
        count: if step == FIVE { &BEST } else { &[] },
    }
}

/// The table as the made-up hand has it at `step`.
fn view(step: usize) -> TableView {
    let spot = |stack| Spot { stack, ..Spot::default() };
    let mut seats = vec![spot(CHIPS)];
    seats.extend(OTHERS.iter().map(|o| spot(o.4)));
    seats.resize(SEATS, Spot { out: true, ..Spot::default() });
    if step == TURN {
        seats[BETTOR] = Spot { bet: 60, last: Some(Move::Raise { to: 60 }), ..seats[BETTOR].clone() };
    }
    let (street, board) = if step == 0 { (Street::Preflop, Vec::new()) } else { (Street::River, BOARD.to_vec()) };
    TableView { hand: 1, step: 0, street, button: BUTTON, blinds: (10, 20), level: 0, board, pots: vec![360], bet: 0, turn: None, seats, end: None }
}

/// The player's side of it. Only the best five are named.
fn own(step: usize) -> Mine {
    let legal = Legal { check: false, call: Some(60), raise: Some((120, CHIPS)) };
    Mine { seat: ME, cards: MINE.to_vec(), legal: Some(legal), words: if step == FIVE { WORDS.to_owned() } else { String::new() } }
}

/// The others, and the player with no buddy at the table: it is by the talk.
fn seats(me: &str) -> [Option<Seat>; SEATS] {
    std::array::from_fn(|i| {
        if i == ME {
            return Some(Seat { name: me.to_owned(), ..Seat::default() });
        }
        let &(name, species, glow, accent, _) = OTHERS.get(i - 1)?;
        let buddy = Buddy { species, glow, accent, temper: Temper::Chatty, aura: None };
        Some(Seat { name: name.to_owned(), look: Some(Dressed::plain(buddy)), ..Seat::default() })
    })
}

/// Where the lesson's own things are, under the table.
struct Places {
    /// The buddy's feet, and how large it is in units.
    foot: Pos2,
    size: f32,
    talk: Rect,
    go: Rect,
    dots: [Rect; STEPS],
}

/// The table's stage, made lower where need be so that the talk fits under the
/// moves.
fn stage_in(ctx: &egui::Context, page: Rect) -> tt::Stage {
    let real = tt::Stage::new(ctx, page);
    let high = real.pick(956.0, 662.0);
    let u = real.u.min(page.height() / high);
    let w = if real.small { real.w } else { page.width() / u };
    let size = vec2(w, high) * u;
    let spare = (page.height() - size.y).max(0.0);
    let min = pos2(page.center().x - size.x / 2.0, page.top() + spare * 0.35);
    tt::Stage { frame: Rect::from_min_size(min, size), small: real.small, u, w, h: high }
}

/// `last`: the last step's button is wider.
fn places(stage: &tt::Stage, last: bool) -> Places {
    let cx = stage.cx();
    let (top, high) = stage.pick((834.0, 112.0), (562.0, 92.0));
    let left = cx + stage.pick(-304.0, -244.0);
    let go_wide = stage.pick(if last { 190.0 } else { 150.0 }, 134.0);
    let gap = stage.pick(16.0, 10.0);
    let wide = stage.pick(720.0, 434.0f32).min(stage.w - 12.0 - go_wide - gap - left);
    let x = left + wide + gap;
    let dots = std::array::from_fn(|i| {
        let middle = x + go_wide / 2.0 + (i as f32 - 2.0) * 21.0;
        stage.area(middle - 10.5, top + stage.pick(82.0, 68.0), 21.0, 21.0)
    });
    Places {
        foot: stage.at(left - stage.pick(66.0, 46.0), top + high - 2.0),
        // No taller than lets its ears stay under the moves.
        size: stage.pick(122.0, 92.0),
        talk: stage.area(left, top, wide, high),
        go: stage.area(x, top, go_wide, stage.pick(68.0, 58.0)),
        dots,
    }
}

pub struct Lesson {
    step: usize,
    /// The move pressed on the player's turn, and when.
    tried: Option<(usize, f64)>,
    felt: Felt,
    controls: Controls,
    /// The list of hands is open.
    list: bool,
}

impl Default for Lesson {
    fn default() -> Self {
        Lesson { step: 0, tried: None, felt: Felt::unlaid(), controls: Controls::default(), list: false }
    }
}

impl Lesson {
    /// To `step` (0 to 4). The middle is laid again each time it is explained.
    pub fn go(&mut self, step: usize, time: f64) {
        self.step = step.min(STEPS - 1);
        (self.tried, self.list) = (None, false);
        if self.step == MIDDLE {
            self.felt.take_up_board(time);
        }
    }

    /// `ui` is the whole page, under which the top row is drawn already. True
    /// once the player has been through it.
    pub fn show(&mut self, ui: &mut egui::Ui, buddy: &Dressed, name: &str, look: Look, moves: bool, time: f64) -> bool {
        let stage = stage_in(ui.ctx(), ui.max_rect());
        let view = view(self.step);
        // Only the first two steps deal; the others come with the cards down.
        let busy = self.felt.lay(ui, &view, moves && self.step <= MIDDLE, time);
        let secs = if moves { FADE } else { 0.0 };
        let ctx = ui.ctx().clone();
        let ease = |key: (usize, usize), to: f32| ctx.animate_value_with_time(egui::Id::unique(("holdem-lesson", key)), to, secs);
        let want = light(self.step, self.tried.map(|t| t.0));
        let mut lit = Light {
            seats: std::array::from_fn(|i| ease((0, i), want.seats[i])),
            board: std::array::from_fn(|i| ease((1, i), want.board[i])),
            buttons: std::array::from_fn(|i| ease((2, i), want.buttons[i])),
            pot: ease((3, 0), want.pot),
            cards: ease((3, 1), want.cards),
            chips: ease((3, 2), want.chips),
            best: ease((3, 3), want.best),
            count: want.count,
        };
        // Not offered while the middle is on its way.
        if busy && self.step == MIDDLE {
            lit.best = 0.0;
        }
        let mine = own(self.step);
        let seats = seats(name);
        let scene = Scene { view: &view, mine: Some(&mine), seats: &seats, walrus: "", look, moves, time, clock: None, trouble: None, light: Some(&lit) };
        self.felt.draw(ui, &stage, &scene, &mut self.list);
        if let Some(pressed) = self.controls.buttons(ui, &stage, &view, &mine, self.step == TURN, Some(lit.buttons), moves) {
            let which = match pressed {
                Move::Fold => 0,
                Move::Check | Move::Call => 1,
                Move::Raise { .. } => 2,
            };
            self.tried = Some((which, time));
            ui.ctx().request_repaint();
        }
        let done = self.teacher(ui, &stage, buddy, name, moves, time);
        if self.list && guide::hands(ui.ctx(), &stage, words::category(WORDS)) {
            self.list = false;
            ui.ctx().request_repaint();
        }
        done
    }

    /// The buddy, what it says, the button and the dots.
    fn teacher(&mut self, ui: &mut egui::Ui, stage: &tt::Stage, buddy: &Dressed, name: &str, moves: bool, time: f64) -> bool {
        let at = places(stage, self.step == WIN);
        let mut pose = kit::sprite::Pose::default();
        if let Some((2, since)) = self.tried.filter(|t| moves && time - t.1 < PLEASED) {
            pose.play = Some((kit::sprite::Play::Happy, time - since));
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        let size = stage.len(at.size);
        let foot = crate::shell::buddy::standing(buddy, at.foot, size);
        art::paint_buddy(ui.painter(), buddy, foot, size, pose);
        tt::named(ui, Rect::from_min_max(at.foot - vec2(size / 2.0, size * 0.9), at.foot + vec2(size / 2.0, 0.0)), name);
        let key = (self.step, self.tried.map(|t| t.0));
        let words = key.1.map_or(&SAID[self.step], |i| &TRIED[i]);
        talk(ui, stage, at.talk, words, name, egui::Id::unique(("holdem-talk", key)), moves);

        let mut done = false;
        let label = if self.step == WIN { "Deal me in" } else { "Next" };
        let (big, small) = if self.step == WIN { (23.0, 17.0) } else { (25.0, 20.0) };
        let mut action = Action::new(label, "", kit::pal::coral()).lit();
        (action.big, action.small) = ((big, 14.0), (small, 13.0));
        if tt::action_button(ui, stage, at.go, &action, moves) {
            if self.step == WIN {
                done = true;
            } else {
                self.go(self.step + 1, time);
            }
            ui.ctx().request_repaint();
        }
        for (i, rect) in at.dots.into_iter().enumerate() {
            let response = ui.interact(rect, ui.scope_id().with(("lesson-dot", i)), Sense::click());
            let on = i == self.step;
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("Step {}", i + 1)));
            let radius = stage.len(6.0).max(4.0);
            let painter = ui.painter();
            let was = kit::pal::cyan().gamma_multiply(0.5);
            if i <= self.step {
                painter.circle_filled(rect.center(), radius, if on { kit::pal::cyan() } else { was });
            } else {
                painter.circle_stroke(rect.center(), radius - 0.75, Stroke::new(1.5, kit::look().line));
            }
            if response.has_focus() {
                painter.circle_stroke(rect.center(), radius + 3.0, Stroke::new(1.5, kit::look().accent_hover));
            }
            if response.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                self.go(i, time);
                ui.ctx().request_repaint();
            }
        }
        done
    }
}

/// The talk box: the words in the middle of its height, written smaller until
/// they fit.
fn talk(ui: &egui::Ui, stage: &tt::Stage, rect: Rect, words: &Words, name: &str, id: egui::Id, moves: bool) {
    let shown = ui.ctx().animate_bool_with_time(id, true, if moves { FADE } else { 0.0 });
    let mut painter = ui.painter().clone();
    let round = stage.len(20.0);
    painter.rect_filled(rect, round, kit::look().ground);
    painter.rect_stroke(rect, round, Stroke::new(1.5, kit::pal::cyan()), egui::StrokeKind::Inside);
    painter.multiply_opacity(shown);
    let pad = vec2(stage.len(stage.pick(24.0, 18.0)), stage.len(8.0));
    let room = rect.size() - 2.0 * pad;
    let mut scale = 1.0;
    let galley = loop {
        let big = stage.font(stage.pick(21.0, 17.0) * scale);
        let small = stage.font(stage.pick(16.0, 13.5) * scale);
        let mut job = LayoutJob::default();
        job.wrap.max_width = room.x;
        job.append(words.before, 0.0, TextFormat::simple(text(big), kit::pal::warm_white()));
        job.append(words.bold, 0.0, TextFormat::simple(text_strong(big), kit::pal::cyan()));
        job.append(words.after, 0.0, TextFormat::simple(text(big), kit::pal::warm_white()));
        // A thin empty line between the two.
        job.append("\n", 0.0, TextFormat::simple(text(big), kit::pal::warm_white()));
        job.append("\n", 0.0, TextFormat::simple(text(big * 0.45), kit::pal::warm_white()));
        job.append(words.small, 0.0, TextFormat::simple(text(small), kit::pal::text_body()));
        let galley = painter.layout_job(job);
        if galley.size().y <= room.y || scale <= 0.6 {
            break galley;
        }
        scale -= 0.04;
    };
    let at = pos2(rect.left() + pad.x, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, kit::pal::text());
    tt::named(ui, rect, &format!("{name} says: {}{}{} {}", words.before, words.bold, words.after, words.small));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_lights_what_it_is_about() {
        let lit = |l: f32| l == 1.0;
        let parts = |step| {
            let l = light(step, None);
            [lit(l.cards), l.board.iter().all(|&b| lit(b)), lit(l.pot), lit(l.chips), lit(l.best), l.buttons.iter().all(|&b| lit(b))]
        };
        assert_eq!(parts(0), [true, false, false, false, false, false]);
        assert_eq!(parts(MIDDLE), [false, true, false, false, false, false]);
        assert_eq!(parts(FIVE), [true, false, false, false, true, false]);
        assert_eq!(parts(TURN), [true, true, true, true, false, true]);
        assert_eq!(parts(WIN), [false, false, true, true, false, false]);
        assert_eq!(light(FIVE, None).board.map(lit), [true, false, true, false, true]);
        assert_eq!(light(TURN, Some(2)).buttons.map(lit), [false, false, true]);
        assert_eq!(light(TURN, None).seats.map(lit), [false, false, true, false, false, false]);
    }

    /// The named five are the best of the seven, and said as the table says it.
    #[test]
    fn the_made_up_hand_is_what_the_buddy_says() {
        let seven = [MINE.as_slice(), BOARD.as_slice()].concat();
        let best = banada_core::holdem::best(&seven);
        assert_eq!(best.words(), WORDS);
        assert_eq!(words::category(WORDS), Some(6));
    }

    #[test]
    fn the_talk_stays_inside_the_window_and_under_the_moves() {
        let ctx = egui::Context::default();
        for size in [vec2(700.0, 624.0), vec2(1010.0, 750.0), vec2(1000.0, 1300.0), vec2(1660.0, 1044.0), vec2(3180.0, 1404.0), vec2(2900.0, 660.0)] {
            let page = Rect::from_min_size(pos2(10.0, 20.0), size);
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let stage = stage_in(ui.ctx(), page);
                for last in [false, true] {
                    let p = places(&stage, last);
                    let moves = stage.at(0.0, stage.pick(818.0, 552.0)).y;
                    for r in [p.talk, p.go].into_iter().chain(p.dots) {
                        assert!(page.expand(0.5).contains_rect(r) && r.top() >= moves, "{size} {r:?}");
                    }
                    assert!(p.foot.x - stage.len(p.size) / 2.0 >= page.left() && !p.talk.intersects(p.go.shrink(0.5)), "{size}");
                }
            });
            out.textures_delta.clear();
        }
    }
}
