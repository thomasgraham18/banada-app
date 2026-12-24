//! The board's logic, and the screen frame by frame with real presses.

use banada_core::chess::table::{Pace, Play, Strength, View};
use banada_ui as kit;
use eframe::egui::{self, pos2, vec2, Event, PointerButton, Pos2, Rect};
use serde_json::{json, Value};

use super::*;

fn game(moves: &str) -> Game {
    Game::from_moves(
        &moves
            .split_whitespace()
            .map(|m| m.parse().unwrap())
            .collect::<Vec<Move>>(),
    )
    .unwrap()
}

fn sq(s: &str) -> Square {
    s.parse().unwrap()
}

#[test]
fn either_way_up_every_square_is_found_again() {
    let rect = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(448.0));
    for flip in [false, true] {
        let geo = Geometry {
            rect,
            square: 56.0,
            flip,
        };
        for s in Square::all() {
            assert_eq!(
                geo.square_at(geo.rect_of(s).center()),
                Some(s),
                "{s} flipped {flip}"
            );
        }
        assert_eq!(geo.square_at(pos2(9.0, 30.0)), None);
    }
    let white = Geometry {
        rect,
        square: 56.0,
        flip: false,
    };
    let black = Geometry {
        flip: true,
        ..white
    };
    assert_eq!(
        white.square_at(rect.left_bottom() + vec2(1.0, -1.0)),
        Some(sq("a1"))
    );
    assert_eq!(
        black.square_at(rect.right_top() + vec2(-1.0, 1.0)),
        Some(sq("a1"))
    );
    assert_eq!(
        black.square_at(rect.left_bottom() + vec2(1.0, -1.0)),
        Some(sq("h8"))
    );
}

#[test]
fn two_presses_make_a_move_and_the_second_on_the_same_piece_puts_it_down() {
    let g = Game::new();
    assert_eq!(board::tap(&g, None, sq("e2")), Tap::Select(sq("e2")));
    assert_eq!(
        board::tap(&g, Some(sq("e2")), sq("e4")),
        Tap::Move("e2e4".parse().unwrap())
    );
    assert_eq!(board::tap(&g, Some(sq("e2")), sq("e2")), Tap::Clear);
    assert_eq!(
        board::tap(&g, Some(sq("e2")), sq("g1")),
        Tap::Select(sq("g1"))
    );
    assert_eq!(board::tap(&g, None, sq("e7")), Tap::Nothing, "not yours");
    assert_eq!(
        board::tap(&g, Some(sq("e2")), sq("e5")),
        Tap::Refuse(Refused::CantGoThere)
    );
    let pinned = game("d2d4 e7e5 d4e5 f8b4");
    assert_eq!(
        board::tap(&pinned, Some(sq("a2")), sq("a3")),
        Tap::Refuse(Refused::InCheck)
    );
}

#[test]
fn a_pawn_on_the_last_rank_asks_what_to_be() {
    let g = game("h2h4 g7g5 h4g5 a7a6 g5g6 a6a5 g6h7 a5a4");
    assert_eq!(
        board::tap(&g, Some(sq("h7")), sq("g8")),
        Tap::Promote(sq("h7"), sq("g8"))
    );
}

#[test]
fn the_squares_grow_with_the_window() {
    assert_eq!(square_for(vec2(676.0, 548.0)), 56.0);
    assert_eq!(square_for(vec2(996.0, 688.0)), 84.0);
    assert_eq!(square_for(vec2(3000.0, 2000.0)), 140.0);
    assert_eq!(square_for(vec2(200.0, 100.0)), 32.0);
}

#[test]
fn every_end_has_its_words() {
    let seats = faces();
    let g = game("e2e4 e7e5");
    let say = |end, your| {
        status(
            &View {
                end: Some(end),
                ..view("e2e4 e7e5")
            },
            &g,
            your,
            &seats,
        )
    };
    let white = |how| End::Won {
        by: Side::White,
        how,
    };
    assert_eq!(say(white(How::Checkmate), Some(0)), "Checkmate. You won.");
    assert_eq!(
        say(
            End::Won {
                by: Side::Black,
                how: How::Checkmate
            },
            Some(0)
        ),
        "Checkmate. Bjorn won."
    );
    assert_eq!(
        say(white(How::Resigned), Some(0)),
        "Bjorn resigned. You won."
    );
    assert_eq!(
        say(
            End::Won {
                by: Side::Black,
                how: How::Time
            },
            Some(0)
        ),
        "You ran out of time. Bjorn won."
    );
    assert_eq!(say(End::Drawn(Draw::Agreed), Some(0)), "Draw agreed.");
}

fn faces() -> Vec<SeatFace> {
    let face = |name: &str, buddy| SeatFace {
        name: name.to_owned(),
        dressed: None,
        buddy,
        away: false,
        standing: None,
    };
    vec![face("You", false), face("Bjorn", true)]
}

fn view(moves: &str) -> View {
    View {
        white: 0,
        moves: game(moves).moves().to_vec(),
        end: game(moves).end(),
        pace: Pace::Standard,
        offer: None,
        left_ms: [600_000; 2],
        deadline: u64::MAX,
        counts: false,
        strength: Strength::Own,
        untimed: true,
        later: None,
        pot: false,
        backs_left: 3,
        hints_left: 3,
        hint: None,
    }
}

struct Rig {
    ctx: egui::Context,
    screen: ChessScreen,
    view: View,
    your: usize,
    time: f64,
    /// Where the board's top left ended up.
    corner: Pos2,
}

const SQUARE: f32 = 56.0;

impl Rig {
    fn new(moves: &str, your: usize) -> Rig {
        let ctx = egui::Context::default();
        kit::setup(&ctx);
        let mut rig = Rig {
            ctx,
            screen: ChessScreen::default(),
            view: view(moves),
            your,
            time: 1.0,
            corner: Pos2::ZERO,
        };
        rig.frame(Vec::new());
        rig.frame(Vec::new());
        rig
    }

    fn frame(&mut self, events: Vec<Event>) -> Option<Play> {
        self.time += 0.05;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(700.0, 560.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let value = serde_json::to_value(&self.view).unwrap();
        let seats = faces();
        let (screen, your) = (&mut self.screen, self.your);
        let (mut sent, mut corner): (Option<Value>, Pos2) = (None, Pos2::ZERO);
        let mut out = self.ctx.run_ui(input, |ui| {
            corner = ui.cursor().min;
            let table = Seated {
                view: &value,
                your: Some(your),
                turn: &[],
                over: false,
                winners: &[],
                seats: &seats,
                left_ms: None,
                moves: true,
            };
            sent = sent.take().or(screen.show(ui, &table));
        });
        out.textures_delta.clear();
        self.corner = corner;
        sent.map(|v| serde_json::from_value(v).unwrap())
    }

    fn at(&self, square: &str) -> Pos2 {
        let geo = Geometry {
            rect: Rect::from_min_size(self.corner, Vec2::splat(SQUARE * 8.0)),
            square: SQUARE,
            flip: self.view.white != self.your,
        };
        geo.rect_of(sq(square)).center()
    }

    fn button(at: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    fn click_at(&mut self, at: Pos2) -> Option<Play> {
        let down = self.frame(vec![Event::PointerMoved(at), Self::button(at, true)]);
        let up = self.frame(vec![Self::button(at, false)]);
        let after = self.frame(Vec::new());
        down.or(up).or(after)
    }

    fn click(&mut self, square: &str) -> Option<Play> {
        self.click_at(self.at(square))
    }

    fn drag(&mut self, from: &str, to: &str) -> Option<Play> {
        let (from, to) = (self.at(from), self.at(to));
        let mut sent = self.frame(vec![Event::PointerMoved(from), Self::button(from, true)]);
        for k in [0.3, 0.6, 1.0] {
            sent = sent.or(self.frame(vec![Event::PointerMoved(from + (to - from) * k)]));
        }
        sent = sent.or(self.frame(vec![Self::button(to, false)]));
        sent.or(self.frame(Vec::new()))
    }
}

fn play(m: &str) -> Option<Play> {
    Some(serde_json::from_value(json!({ "move": m })).unwrap())
}

#[test]
fn clicking_and_dragging_send_the_move() {
    let mut rig = Rig::new("", 0);
    assert_eq!(rig.click("e2"), None);
    assert_eq!(rig.screen.selected, Some(sq("e2")));
    assert_eq!(rig.click("e4"), play("e2e4"));
    assert_eq!(Rig::new("", 0).drag("g1", "f3"), play("g1f3"));
    let mut rig = Rig::new("", 0);
    assert_eq!(rig.drag("g1", "g5"), None);
    assert_eq!(rig.screen.refused, Some("That piece can't go there."));
}

#[test]
fn black_plays_from_the_bottom() {
    let mut rig = Rig::new("e2e4", 1);
    rig.click("e7");
    assert_eq!(rig.click("e5"), play("e7e5"));
    assert!(
        rig.at("e7").y > rig.at("e2").y,
        "Black's pawns are at the bottom"
    );
}

#[test]
fn nothing_is_sent_out_of_turn() {
    let mut rig = Rig::new("", 1);
    rig.click("e2");
    assert_eq!(rig.click("e4"), None);
    assert_eq!(rig.screen.selected, None);
}

#[test]
fn promotion_is_picked_on_the_board_queen_first() {
    let mut rig = Rig::new("h2h4 g7g5 h4g5 a7a6 g5g6 a6a5 g6h7 a5a4", 0);
    rig.click("h7");
    assert_eq!(rig.click("g8"), None);
    assert!(rig.screen.promoting.is_some());
    // The queen is on the pawn's target, the knight three squares down.
    assert_eq!(rig.click("g8"), play("h7g8q"));
    let mut rig = Rig::new("h2h4 g7g5 h4g5 a7a6 g5g6 a6a5 g6h7 a5a4", 0);
    rig.click("h7");
    rig.click("g8");
    assert_eq!(rig.click("g5"), play("h7g8n"));
}

#[test]
fn a_press_skips_a_capture_and_still_counts() {
    let mut rig = Rig::new("e2e4 d7d5", 0);
    // The capture arrives, as from the table.
    rig.view = view("e2e4 d7d5 e4d5 d8d5");
    rig.frame(Vec::new());
    assert!(rig.screen.shown < 4, "it is being shown");
    rig.click("b1");
    assert_eq!(rig.screen.shown, 4);
    assert_eq!(rig.screen.selected, Some(sq("b1")));
}

#[test]
fn a_checkmate_is_shown_and_no_longer_takes_moves() {
    let mut rig = Rig::new("e2e4 e7e5 f1c4 b8c6 d1h5 g8f6", 0);
    rig.view = view("e2e4 e7e5 f1c4 b8c6 d1h5 g8f6 h5f7");
    for _ in 0..200 {
        rig.frame(Vec::new());
    }
    assert_eq!((rig.screen.shown, rig.screen.end), (7, 1.0));
    rig.click("e1");
    assert_eq!(rig.screen.selected, None);
}

#[test]
fn look_out_for_me_asks_first_for_go_easy_only() {
    let mut rig = Rig::new("e2e4 e7e5", 0);
    rig.click("f1");
    assert_eq!(rig.click("a6"), play("f1a6"), "off unless going easy");
    let mut rig = Rig::new("e2e4 e7e5", 0);
    rig.view.strength = Strength::Easy;
    rig.click("f1");
    assert_eq!(rig.click("a6"), None);
    let (m, warning) = rig.screen.pending.expect("it asks");
    assert_eq!(
        worry(&rig.screen.game, m, warning),
        "Your bishop on a6 can be taken there. Play it anyway?"
    );
    // Another piece instead drops the question.
    rig.click("g1");
    assert_eq!(rig.screen.pending, None);
    assert_eq!(rig.click("f3"), play("g1f3"));
}
