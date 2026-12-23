//! The Hold'em table, for both kinds of game: the Walrus deals on the flat
//! side, six seats sit around the curve and the player is at the bottom. It
//! draws from a `TableView`, the player's `Mine` and what is known of each
//! seat, nothing else.

use std::time::Duration;

use banada_core::holdem::{Card, Emote, Gesture, Mine, Move, TableView, SEATS};
use banada_ui::igloo_art::Walrus;

use super::super::{friends_table::paint_card, *};

/// Seconds between two cards of the deal, and between two of the board.
const DEAL_BEAT: f64 = 0.14;
const BOARD_BEAT: f64 = 0.4;
const SLIDE: f32 = 0.2;
/// How long a tell takes, and a bubble stays.
pub const GESTURE: f64 = 1.4;
pub const SAID: f64 = 2.6;
/// The height of a table drawn at full size.
const FULL: f32 = 350.0;

/// What is known of a taken seat beyond the cards.
#[derive(Clone, Default)]
pub struct Seat {
    pub name: String,
    pub look: Option<Dressed>,
    /// Its tell, and since when.
    pub gesture: Option<(Gesture, f64)>,
    pub reaction: Option<(Emote, f64)>,
    /// A few words, and since when.
    pub said: Option<(String, f64)>,
    /// How much of its time to act is left, 0 to 1.
    pub clock: Option<f32>,
    /// A small word over the seat: a buddy playing for its owner, or away.
    pub note: Option<&'static str>,
    /// It holds the Lucky Tusk.
    pub tusk: bool,
    /// A friend's level.
    pub standing: Option<banada_core::buddy::Standing>,
    /// `name` is the buddy's own, so its rank may stand before it.
    pub named: bool,
}

pub struct Scene<'a> {
    pub view: &'a TableView,
    pub mine: Option<&'a Mine>,
    pub seats: &'a [Option<Seat>; SEATS],
    /// What the Walrus says.
    pub walrus: &'a str,
    /// The aurora card backs.
    pub aurora: bool,
    pub moves: bool,
    pub time: f64,
}

/// What lies on the table so far.
#[derive(Default)]
pub struct Felt {
    hand: u32,
    /// Hole cards dealt, in the order they go around.
    holes: usize,
    board: usize,
    at: f64,
    looked: bool,
}

/// The seats in the hand, the order the cards go around in.
fn order(view: &TableView) -> Vec<usize> {
    (1..=SEATS).map(|k| (view.button + k) % SEATS).filter(|&i| view.seats.get(i).is_some_and(|s| !s.out)).collect()
}

impl Felt {
    /// A table nothing lies on yet, so that the first deal is seen too. (The
    /// default shows what is there at once: a game taken up again.)
    pub fn unlaid() -> Felt {
        Felt { looked: true, ..Felt::default() }
    }

    /// Lay the next card when its time has come. True while some are still to
    /// come. `view` must be one that is saved.
    pub fn lay(&mut self, ui: &egui::Ui, view: &TableView, moves: bool, time: f64) -> bool {
        let holes = 2 * order(view).len();
        let first = !std::mem::replace(&mut self.looked, true);
        if first || !moves {
            (self.hand, self.holes, self.board) = (view.hand, holes, view.board.len());
            return false;
        }
        if self.hand != view.hand {
            (self.hand, self.holes, self.board, self.at) = (view.hand, 0, 0, time - DEAL_BEAT);
        }
        (self.holes, self.board) = (self.holes.min(holes), self.board.min(view.board.len()));
        let beat = if self.holes < holes { DEAL_BEAT } else { BOARD_BEAT };
        if (self.holes < holes || self.board < view.board.len()) && time - self.at >= beat {
            if self.holes < holes {
                self.holes += 1;
            } else {
                self.board += 1;
            }
            self.at = time;
        }
        let busy = self.holes < holes || self.board < view.board.len();
        if busy || time - self.at < f64::from(SLIDE) {
            ui.ctx().request_repaint();
        }
        busy
    }

    /// How many of its two cards `seat` has so far.
    fn has(&self, view: &TableView, seat: usize) -> usize {
        let order = order(view);
        let Some(at) = order.iter().position(|&i| i == seat) else { return 0 };
        usize::from(self.holes > at) + usize::from(self.holes > order.len() + at)
    }

    pub fn draw(&self, ui: &egui::Ui, rect: Rect, scene: &Scene) {
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let view = scene.view;
        let (w, h) = (rect.width(), rect.height());
        let u = (h / FULL).min(w / 720.0).clamp(0.74, 2.4);
        let at = |x: f32, y: f32| rect.min + vec2(w * x, h * y);
        kit::paint::neon_rect(ui.painter(), rect, 1.0, kit::accent().gamma_multiply(0.4), 0.3);
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        let ended = view.end.as_ref().filter(|_| !busy);

        // The table: flat where the Walrus deals, round where the seats are.
        let edge = rect.top() + h * 0.245;
        let (cx, rx, ry) = (rect.center().x, w * 0.40, h * 0.62);
        let mut shape = vec![pos2(cx - rx, edge), pos2(cx + rx, edge)];
        shape.extend((1..48).map(|i| {
            let a = std::f32::consts::PI * i as f32 / 48.0;
            pos2(cx + rx * a.cos(), edge + ry * a.sin())
        }));
        shape.push(pos2(cx - rx, edge));
        kit::paint::neon_line(&painter, shape, 2.0, kit::pal::violet().gamma_multiply(0.8));

        // The Walrus, and what it says.
        let me = scene.mine.map(|m| m.seat);
        let won = |i: usize| ended.is_some_and(|e| e.won.get(i).is_some_and(|&n| n > 0));
        let face = match () {
            _ if me.is_some_and(won) => Walrus::Pleased,
            _ if busy => Walrus::Dealing,
            _ if ended.is_some() => Walrus::Winking,
            _ => Walrus::Calm,
        };
        let walrus = h * 0.235 * 1.15;
        igloo_art::paint_walrus(&painter, pos2(cx, edge), walrus, face, crate::shell::games::at_the_table(ui, scene.moves));
        let left = cx + walrus / 2.0 + 20.0;
        let galley = painter.layout(scene.walrus.to_owned(), text((13.0 * u).max(11.0)), kit::pal::text(), (rect.right() - left - 34.0).min(250.0 * u.max(1.0)));
        let middle = rect.top() + (edge - rect.top()) / 2.0;
        let bubble = Rect::from_min_size(pos2(left, middle - galley.size().y / 2.0 - 6.0), galley.size() + vec2(18.0, 12.0));
        painter.rect_stroke(bubble, 0, Stroke::new(1.0, kit::pal::violet().gamma_multiply(0.7)), egui::StrokeKind::Inside);
        painter.galley(bubble.min + vec2(9.0, 6.0), galley, kit::pal::text());

        let label = |p: Pos2, align: Align2, words: String, color: Color32| {
            painter.text(p, align, words.to_uppercase(), mono((11.0 * u).max(9.5)), color);
        };
        label(rect.min + vec2(12.0, 10.0), Align2::LEFT_TOP, format!("Hand {}", view.hand), kit::pal::text_body());
        label(rect.min + vec2(12.0, 14.0 + 12.0 * u), Align2::LEFT_TOP, format!("Blinds {}/{}", view.blinds.0, view.blinds.1), kit::pal::muted());

        // The five in the middle.
        let card = vec2(40.0, 56.0) * u;
        let gap = 5.0 * u;
        // In a small table they move up, so that the line under them stays
        // clear of the player's large cards.
        let mut row = rect.top() + h * 0.42;
        if scene.mine.is_some() {
            let line = painter.layout_no_wrap("You".to_owned(), kit::mono_bold((12.0 * u).max(10.0)), kit::pal::text()).size().y;
            let cards_top = rect.top() + (h * 0.995).min(h - 7.0) - block_tall(u) - (18.0 + 64.0) * u;
            row = row.min(cards_top - 5.0 - line - 13.0 * u - card.y / 2.0).max(edge + card.y / 2.0 + 3.0);
        }
        let x0 = cx - (5.0 * card.x + 4.0 * gap) / 2.0;
        let slid = if scene.moves { 1.0 - (1.0 - (((scene.time - self.at) as f32) / SLIDE).clamp(0.0, 1.0)).powi(3) } else { 1.0 };
        let shoe = pos2(cx - card.x / 2.0, edge - card.y / 2.0);
        for i in 0..5 {
            let place = pos2(x0 + i as f32 * (card.x + gap), row - card.y / 2.0);
            if i >= self.board {
                let r = Rect::from_min_size(place, card);
                let points = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                painter.extend(egui::Shape::dashed_line(&points, Stroke::new(1.0, kit::pal::muted().gamma_multiply(0.35)), 4.0, 4.0));
                continue;
            }
            let from = if i + 1 == self.board && self.holes >= 2 * order(view).len() { shoe.lerp(place, slid) } else { place };
            if let Some(c) = view.board.get(i) {
                paint_card(&painter, Rect::from_min_size(from, card), Some(*c), scene.aurora, false);
            }
        }

        // What is in the middle, or how the hand ended.
        let under = row + card.y / 2.0 + 13.0 * u;
        let name = |i: usize| match scene.seats.get(i).and_then(Option::as_ref) {
            _ if me == Some(i) => "You".to_owned(),
            Some(s) => s.name.clone(),
            None => "A buddy".to_owned(),
        };
        // The player's cards stay under this.
        let mut ceiling = rect.top();
        if let Some(end) = ended {
            let lines: Vec<String> = end
                .pots
                .iter()
                .take(2)
                .map(|pot| {
                    let who: Vec<String> = pot.winners.iter().map(|&i| name(i)).collect();
                    let verb = match who.as_slice() {
                        [one] if one == "You" => "win",
                        [_] => "wins",
                        _ => "split",
                    };
                    let hand = pot.winners.first().and_then(|&i| end.words.get(i)).filter(|s| !s.is_empty());
                    let hand = hand.map(|s| format!(" · {s}")).unwrap_or_default();
                    format!("{} {verb} {}{hand}", who.join(" and "), thousands(pot.amount))
                })
                .collect();
            let color = if me.is_some_and(won) { kit::pal::mint() } else { kit::pal::warm_white() };
            let galley = painter.layout(lines.join("\n"), kit::mono_bold((12.0 * u).max(10.0)), color, w * 0.5);
            let frame = Rect::from_center_size(pos2(cx, under + galley.size().y / 2.0 - 4.0), galley.size() + vec2(16.0, 6.0));
            painter.rect_filled(frame, 0, kit::look().ground);
            painter.rect_stroke(frame, 0, Stroke::new(1.0, color), egui::StrokeKind::Inside);
            painter.galley(frame.min + vec2(8.0, 3.0), galley, color);
            ceiling = frame.bottom() + 4.0;
        } else {
            let words = match view.pots.as_slice() {
                [] => String::new(),
                [main] => format!("Pot {}", thousands(*main)),
                [main, sides @ ..] => format!("Pot {} · side {}", thousands(*main), thousands(sides.iter().sum())),
            };
            label(pos2(cx, under), Align2::CENTER_CENTER, words, kit::pal::warm_white());
        }

        // The seats, turned so that the player's is at the bottom.
        let turn = me.unwrap_or(0);
        // (middle, bottom) of each block, and where its bet lies.
        const PLACES: [((f32, f32), (f32, f32)); SEATS] = [
            ((0.355, 0.995), (0.475, 0.665)),
            ((0.135, 0.93), (0.245, 0.655)),
            ((0.105, 0.60), (0.225, 0.43)),
            ((0.895, 0.60), (0.775, 0.43)),
            ((0.865, 0.93), (0.755, 0.655)),
            ((0.645, 0.995), (0.60, 0.665)),
        ];
        for seat in 0..SEATS {
            let Some(info) = scene.seats[seat].as_ref() else { continue };
            let slot = (seat + SEATS - turn) % SEATS;
            let ((x, y), (bx, by)) = PLACES[slot];
            let mine = scene.mine.filter(|m| m.seat == seat);
            // Clear of the panel's bottom line, with the clock bar under it.
            let foot = pos2(at(x, y).x, at(x, y).y.min(rect.bottom() - 7.0));
            self.seat(ui, &painter, rect, scene, seat, info, mine, foot, u, shoe, slid, ceiling);
            let bet = view.seats.get(seat).map_or(0, |s| s.bet);
            if bet > 0 && ended.is_none() {
                let words = painter.layout_no_wrap(thousands(bet), mono((12.0 * u).max(10.0)), kit::pal::amber());
                let p = at(bx, by);
                let left = p.x - (words.size().x + 14.0 * u) / 2.0;
                painter.circle_stroke(pos2(left + 4.0 * u, p.y), 4.0 * u, Stroke::new(1.6, kit::pal::amber()));
                painter.galley(pos2(left + 12.0 * u, p.y - words.size().y / 2.0), words, kit::pal::amber());
            }
        }
        // Bubbles go over everything.
        for seat in 0..SEATS {
            let said = scene.seats[seat].as_ref().and_then(|s| s.said.as_ref()).filter(|(_, since)| scene.time - since < SAID);
            let Some((words, since)) = said else { continue };
            ui.ctx().request_repaint_after(Duration::from_secs_f64((SAID - (scene.time - since)).max(0.01)));
            let slot = (seat + SEATS - turn) % SEATS;
            let ((x, y), _) = PLACES[slot];
            let galley = painter.layout_no_wrap(words.clone(), text((12.0 * u).max(10.5)), kit::pal::warm_white());
            let size = galley.size() + vec2(12.0, 5.0);
            let foot = at(x, y);
            let (left, top) = if me == Some(seat) {
                // Beside the player's cards, level with their top: over them
                // it would hide their ranks.
                let foot = foot.y.min(rect.bottom() - 7.0);
                (at(x, y).x - 48.0 * u - 8.0 - size.x, foot - block_tall(u) - (18.0 + 64.0) * u)
            } else {
                (foot.x - size.x / 2.0, foot.y - 100.0 * u - size.y)
            };
            let min = pos2(left.clamp(rect.left() + 4.0, rect.right() - size.x - 4.0), top.max(rect.top() + 4.0));
            let bubble = Rect::from_min_size(min, size);
            painter.rect_filled(bubble, 0, kit::look().ground);
            painter.rect_stroke(bubble, 0, Stroke::new(1.0, kit::accent()), egui::StrokeKind::Inside);
            painter.galley(bubble.min + vec2(6.0, 2.5), galley, kit::pal::warm_white());
        }
    }

    /// One seat: the cards, under the player's own the hand held, and the
    /// buddy beside its name and chips. `foot`: the block's bottom middle.
    #[allow(clippy::too_many_arguments)]
    fn seat(&self, ui: &egui::Ui, painter: &Painter, rect: Rect, scene: &Scene, seat: usize, info: &Seat, mine: Option<&Mine>, foot: Pos2, u: f32, shoe: Pos2, slid: f32, ceiling: f32) {
        let view = scene.view;
        let Some(spot) = view.seats.get(seat) else { return };
        let busy = self.holes < 2 * order(view).len() || self.board < view.board.len();
        let ended = view.end.as_ref().filter(|_| !busy);
        let winner = ended.is_some_and(|e| e.won.get(seat).is_some_and(|&n| n > 0));
        let gone = spot.out && spot.stack == 0;
        let dim = gone || spot.folded;
        let fade = |c: Color32| if dim { c.gamma_multiply(0.5) } else { c };
        let turn = view.turn == Some(seat) && !busy;
        let (buddy, text_wide) = (44.0 * u, 82.0 * u);
        let block = Rect::from_min_max(pos2(foot.x - (buddy + 6.0 + text_wide) / 2.0, foot.y - block_tall(u)), pos2(foot.x + (buddy + 6.0 + text_wide) / 2.0, foot.y - 2.0));
        if turn || winner {
            painter.rect_filled(block, 0, kit::look().ground);
            kit::paint::neon_rect(painter, block, 1.5, if winner { kit::pal::mint() } else { kit::accent() }, 0.6);
        } else {
            painter.rect_filled(block, 0, kit::look().ground.gamma_multiply(0.9));
        }
        if let Some(part) = info.clock {
            // Just under the block, clear of its last line.
            let y = block.bottom() + 1.5;
            painter.hline(block.left()..=block.right(), y, Stroke::new(3.0, kit::look().track));
            kit::paint::neon_line(painter, vec![pos2(block.left(), y), pos2(block.left() + block.width() * part.clamp(0.0, 1.0), y)], 3.0, kit::accent());
        }

        // The cards, above; the player's are larger, with the words between.
        let words = mine.map(|m| m.words.as_str()).filter(|s| !s.is_empty() && !busy);
        let cards_bottom = block.top() - if mine.is_some() { 18.0 * u } else { 3.0 };
        let mut size = if mine.is_some() { vec2(46.0, 64.0) } else { vec2(30.0, 42.0) } * u;
        if mine.is_some() {
            // A two-line result leaves less room.
            size *= ((cards_bottom - ceiling) / size.y).min(1.0);
        }
        if let Some(words) = words {
            let galley = painter.layout_no_wrap(words.to_owned(), text_strong((12.5 * u).max(11.0)), fade(kit::pal::warm_white()));
            let p = pos2(foot.x - galley.size().x / 2.0, block.top() - 9.0 * u - galley.size().y / 2.0);
            painter.rect_filled(Rect::from_min_size(p, galley.size()).expand2(vec2(4.0, 0.0)), 0, kit::look().ground);
            painter.galley(p, galley, fade(kit::pal::warm_white()));
        }
        let has = self.has(view, seat);
        // Their own; or what lies open; or backs.
        let faces: [Option<Card>; 2] = match mine {
            Some(m) => [m.cards.first().copied(), m.cards.get(1).copied()],
            None => [spot.cards.first().copied(), spot.cards.get(1).copied()],
        };
        let show = !spot.out && (mine.is_some() || !spot.folded);
        let x0 = foot.x - size.x - 2.0 * u;
        for (i, face) in faces.iter().enumerate().take(if show { has } else { 0 }) {
            let to = pos2(x0 + i as f32 * (size.x + 4.0 * u), cards_bottom - size.y);
            let newest = self.holes < 2 * order(view).len() && i + 1 == has && order(view).iter().position(|&s| s == seat).is_some_and(|at| (self.holes - 1) % order(view).len() == at);
            let p = if newest { shoe.lerp(to, slid) } else { to };
            paint_card(painter, Rect::from_min_size(p, size), *face, scene.aurora, dim);
            // At a showdown the five that count stand out.
            let counts = ended.and_then(|e| e.five.get(seat)).zip(*face).is_some_and(|(five, c)| winner && five.contains(&c));
            if counts {
                painter.rect_stroke(Rect::from_min_size(p, size).expand(1.5), 0, Stroke::new(1.5, kit::pal::mint()), egui::StrokeKind::Outside);
            }
        }
        // The dealer's disc, beside the cards.
        if view.button == seat {
            let c = pos2(x0 + 2.0 * size.x + 16.0 * u, cards_bottom - 9.0 * u);
            let c = pos2(c.x.min(rect.right() - 10.0), c.y);
            painter.circle(c, 8.0 * u, kit::look().ground, Stroke::new(1.4, kit::pal::warm_white()));
            painter.text(c, Align2::CENTER_CENTER, "D", mono((10.0 * u).max(9.0)), kit::pal::warm_white());
        }

        // Over the cards, out of the way of everything else.
        if let Some(note) = info.note {
            let galley = painter.layout_no_wrap(note.to_uppercase(), mono((9.0 * u).max(8.5)), kit::pal::muted());
            let p = pos2((foot.x - galley.size().x / 2.0).clamp(rect.left() + 3.0, rect.right() - galley.size().x - 3.0), cards_bottom - size.y - galley.size().y - 1.0);
            painter.rect_filled(Rect::from_min_size(p, galley.size()).expand2(vec2(3.0, 0.0)), 0, kit::look().ground);
            painter.galley(p, galley, kit::pal::muted());
        }

        // The buddy, and its tell.
        if let Some(d) = &info.look {
            let grown = buddy * (0.65 + 0.35 * d.relative_size().min(1.0));
            let mut stands = crate::shell::buddy::standing(d, pos2(block.left() + 3.0 + buddy / 2.0, block.bottom() - 4.0), grown);
            let mut pose = kit::sprite::Pose { alpha: if dim { 0.45 } else { 1.0 }, ..Default::default() };
            if scene.moves {
                if let Some((gesture, since)) = info.gesture {
                    let t = (scene.time - since) as f32;
                    if (0.0..GESTURE as f32).contains(&t) {
                        let wave = (t * 14.0).sin() * (1.0 - t / GESTURE as f32);
                        match gesture {
                            Gesture::Tap => stands.y -= (wave * 4.0 * u).abs(),
                            Gesture::Scratch => stands.x += wave * 3.0 * u,
                            Gesture::Yawn => pose.scale = vec2(1.0 - 0.06 * (t * 2.2).sin(), 1.0 + 0.16 * (t * 2.2).sin()),
                            Gesture::Wiggle => pose.scale = vec2(1.0 + 0.1 * wave, 1.0 - 0.1 * wave),
                            Gesture::Peek => stands += vec2(6.0, -3.0) * u * (t * 2.2).sin().max(0.0),
                            Gesture::Sigh => pose.scale = vec2(1.0 + 0.08 * (t * 2.2).sin(), 1.0 - 0.14 * (t * 2.2).sin()),
                        }
                        ui.ctx().request_repaint_after(Duration::from_millis(33));
                    }
                }
                if let Some((what, since)) = info.reaction {
                    let t = (scene.time - since) as f32;
                    if (0.0..SAID as f32).contains(&t) {
                        match what {
                            Emote::Cheer | Emote::SlowClap => stands.y -= grown * 0.14 * (t * 7.0).sin().abs(),
                            Emote::Gasp => pose.scale = vec2(0.94, 1.1),
                            Emote::Facepalm => pose.scale = vec2(1.05, 0.9),
                            Emote::Laugh | Emote::Sweat => stands.x += (t * 30.0).sin() * 2.0,
                        }
                        ui.ctx().request_repaint_after(Duration::from_millis(33));
                    }
                }
            }
            art::paint_buddy(painter, d, stands, grown, pose);
        }
        let x = block.left() + buddy + 7.0;
        let small = (11.0 * u).max(10.0);
        let name_color = if mine.is_some() { kit::accent() } else { kit::pal::warm_white() };
        let tusk = if info.tusk { 12.0 * u } else { 0.0 };
        let emblem = (17.0 * u).max(14.0);
        let tag = info.standing.as_ref().map_or(0.0, |s| levels::rank_tag_width(painter, emblem, s) + 3.0);
        let room = (block.right() - x - 2.0 - tusk - tag).max(0.0);
        if let Some(standing) = &info.standing {
            levels::rank_tag(painter, pos2(x, block.top() + 10.0 * u), emblem, standing);
        }
        // The rank only where the whole name still fits after it.
        let font = text_strong((12.5 * u).max(11.0));
        let mark = info.standing.as_ref().zip(info.look.as_ref().filter(|_| info.named)).map(|(s, d)| levels::rank_mark(painter, d.buddy.species, s, font.clone(), fade(name_color)));
        let mark = mark.filter(|m| m.width() + painter.layout_no_wrap(info.name.clone(), font.clone(), name_color).size().x <= room);
        let before = mark.as_ref().map_or(0.0, levels::RankMark::width);
        let room = room - before;
        let bar = mark.and_then(|m| m.paint(painter, pos2(x + tag, block.top() + 10.0 * u)));
        levels::classified_hover(ui, bar);
        // The name goes after them; the lines under it stay where they are.
        let after = x + tag + before;
        kit::paint::text_elided(painter, pos2(after, block.top() + 10.0 * u), &info.name, text_strong((12.5 * u).max(11.0)), fade(name_color), room);
        if info.tusk {
            let wide = painter.layout_no_wrap(info.name.clone(), text_strong((12.5 * u).max(11.0)), name_color).size().x.min(room);
            igloo_art::paint_tusk(painter, pos2(after + wide + 7.0 * u, block.top() + 17.0 * u), 15.0 * u);
        }
        let chips = if gone { "Out".to_owned() } else { thousands(spot.stack) };
        // In the smallest table the letters stop shrinking, so the lines do too.
        painter.text(pos2(x, block.top() + (19.0 * u).max(14.5)), Align2::LEFT_TOP, chips, mono(small), fade(kit::pal::text()));
        let doing = match spot.last {
            _ if gone => String::new(),
            _ if spot.all_in => "All in".to_owned(),
            Some(Move::Fold) => "Fold".to_owned(),
            _ if spot.folded => "Fold".to_owned(),
            Some(Move::Check) => "Check".to_owned(),
            Some(Move::Call) => "Call".to_owned(),
            Some(Move::Raise { to }) => format!("Raise {to}"),
            None if turn && mine.is_some() => "Your turn".to_owned(),
            None if turn => "Thinking".to_owned(),
            None => String::new(),
        };
        let color = if spot.all_in { kit::pal::amber() } else { kit::pal::muted() };
        painter.text(pos2(x, block.top() + (31.0 * u).max(27.0)), Align2::LEFT_TOP, doing.to_uppercase(), mono((9.5 * u).max(9.0)), color);
    }
}

/// How tall a seat's name and chips are.
fn block_tall(u: f32) -> f32 {
    (51.0 * u).max(41.0)
}

/// A place for the table: as wide as the page, and as tall as leaves what
/// stands `under` it in sight.
pub fn place(ui: &mut egui::Ui, under: f32) -> Rect {
    let used = ui.next_widget_position().y - ui.min_rect().top() + kit::PAGE_MARGIN_TOP;
    let room = ui.clip_rect().height() - used - under;
    let page = ui.available_width();
    let height = room.clamp(248.0, (page * 0.52).clamp(248.0, 1100.0));
    let width = page.min((height * 1.95).max(1100.0));
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    Rect::from_min_size(pos2(row.center().x - width / 2.0, row.top()), vec2(width, height))
}
