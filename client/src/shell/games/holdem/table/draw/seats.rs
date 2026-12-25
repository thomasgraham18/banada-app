//! Round the table: the buddies, their names and chips, their rings, bets,
//! cards and tags, the dealer button and what they say.

use std::time::Duration;

use banada_core::holdem::{Card, Emote, Gesture, SEATS};
use banada_ui::{self as kit, buddy as art, buddy::Dressed, tip::Tip};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke};

use super::{
    super::{says, Stage},
    place_of, Chair, Input, Lobby, Phase, Table, Who,
};
use crate::shell::buddy::lineup;
use crate::shell::games::{
    full_table::{ink, labels, places::Places, spot, Pile, Spot, Width},
    tabletop as tt, thousands,
};

/// How long a buddy's words stay, and its tell and its emote.
const CHAT: f64 = 2.6;
const GESTURE: f64 = 1.4;
const SAID: f64 = 2.6;

/// How a buddy at a Hold'em table stands while it shows its tell or emotes:
/// its feet and its pose. `grown`: its size in points, `u` a unit.
#[allow(clippy::too_many_arguments)]
fn acting(ctx: &egui::Context, moves: bool, time: f64, gesture: Option<(Gesture, f64)>, reaction: Option<(Emote, f64)>, mut stands: Pos2, grown: f32, u: f32) -> (Pos2, kit::sprite::Pose) {
    let mut pose = kit::sprite::Pose::default();
    if !moves {
        return (stands, pose);
    }
    if let Some((gesture, since)) = gesture {
        let t = (time - since) as f32;
        if (0.0..GESTURE as f32).contains(&t) {
            let wave = (t * 14.0).sin() * (1.0 - t / GESTURE as f32);
            match gesture {
                Gesture::Tap => stands.y -= (wave * 6.0 * u).abs(),
                Gesture::Scratch => stands.x += wave * 5.0 * u,
                Gesture::Yawn => pose.scale = vec2(1.0 - 0.06 * (t * 2.2).sin(), 1.0 + 0.16 * (t * 2.2).sin()),
                Gesture::Wiggle => pose.scale = vec2(1.0 + 0.1 * wave, 1.0 - 0.1 * wave),
                Gesture::Peek => stands += vec2(9.0, -5.0) * u * (t * 2.2).sin().max(0.0),
                Gesture::Sigh => pose.scale = vec2(1.0 + 0.08 * (t * 2.2).sin(), 1.0 - 0.14 * (t * 2.2).sin()),
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
    if let Some((what, since)) = reaction {
        let t = (time - since) as f32;
        if (0.0..SAID as f32).contains(&t) {
            match what {
                Emote::Cheer | Emote::SlowClap => stands.y -= grown * 0.14 * (t * 7.0).sin().abs(),
                Emote::Gasp => pose.scale = vec2(0.94, 1.1),
                Emote::Facepalm => pose.scale = vec2(1.05, 0.9),
                Emote::Laugh | Emote::Sweat => stands.x += (t * 30.0).sin() * 3.0 * u,
            }
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
    (stands, pose)
}

/// A tag's colour.
pub(super) fn colour(tone: says::Tone) -> Color32 {
    match tone {
        says::Tone::Win => ink::MINT,
        says::Tone::Lose => ink::MUTED,
        says::Tone::Even => ink::CYAN,
        says::Tone::Up => ink::AMBER,
        says::Tone::AllIn => ink::CORAL,
        says::Tone::Calm => ink::TEXT,
    }
}

/// Words with their top middle at `mid`, shrunk to `wide`; full `name` for
/// screen readers.
#[allow(clippy::too_many_arguments)]
pub(super) fn centred(ui: &egui::Ui, places: &Places, mid: egui::Pos2, wide: f32, words: &str, name: &str, style: &tt::Type, color: Color32) -> Rect {
    let r = tt::words(ui.painter(), places.at(mid), Align2::CENTER_TOP, places.len(wide), words, style, color);
    tt::named(ui, r, name);
    r
}

impl Table {
    pub(super) fn seats(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) {
        let lobby = matches!(input.phase, Phase::Lobby(_));
        // Before and after a game no cards lie on the table.
        let over = matches!(input.phase, Phase::Over { .. });
        let cardless = lobby || over;
        let me = self.seat_of_mine(input);
        let open_hands = !cardless && (0..SEATS).any(|c| !self.show.open(c).is_empty());
        let mut chats = Vec::new();
        for (chair, seat) in input.chairs.iter().enumerate() {
            let Some(at) = place_of(me, chair) else { continue };
            match seat {
                Chair::Empty => {}
                Chair::Open => free(ui, places, at),
                Chair::Taken(who) => {
                    let gone = !lobby && who.placed.is_some() && (over || self.show.dealt(chair) == 0);
                    self.buddy(ui, places, input, chair, at, who, gone);
                    if gone {
                        continue;
                    }
                    let turn = self.on_turn(input, chair);
                    let clock = input.clock.filter(|c| c.chair == chair).map(|c| spot::Clock { left: c.left, low: c.secs <= 5 });
                    // Nobody bets before a game, and its words stand there.
                    if !open_hands && !cardless {
                        spot::seat_ring(ui.painter(), places, at, turn, clock);
                    }
                    if !cardless {
                        self.hand(ui, places, chair, at, who);
                    }
                    if let Some((words, since)) = &who.said {
                        if (0.0..CHAT).contains(&(self.scene.now() - since)) {
                            chats.push((Some(at), words.clone(), since + CHAT));
                        }
                    }
                }
            }
        }
        if !cardless {
            self.button(ui, places, input);
        }
        self.own_buddy(ui, places, input, &mut chats);
        self.chats = chats;
    }

    /// What everybody says, over the fire on your chips.
    pub(super) fn chatter(&mut self, ui: &egui::Ui, places: &Places) {
        let mut chats = std::mem::take(&mut self.chats);
        // Yours has one place only, so the others keep clear of it.
        chats.sort_by_key(|c| c.0.is_some());
        self.chat_boxes.retain(|b| b.2 == *places && chats.iter().any(|c| (c.0, c.2) == (b.0, b.1)));
        for (at, words, until) in chats {
            let put = self.chat_boxes.iter().find(|b| (b.0, b.1) == (at, until)).map(|b| b.3).unwrap_or_else(|| {
                let others: Vec<Rect> = self.chat_boxes.iter().map(|b| b.3).collect();
                let put = places.chat_box(at, &labels::chat_sizes(ui, places, &words), &others);
                self.chat_boxes.push((at, until, *places, put));
                put
            });
            labels::chat_bubble(ui, places, &mut self.scene, put, &words);
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((until - self.scene.now()).max(0.0)));
        }
    }

    /// Your own buddy by your cards, facing as the drawing has it. Not while you
    /// watch.
    fn own_buddy(&mut self, ui: &egui::Ui, places: &Places, input: &Input, chats: &mut Vec<(Option<usize>, String, f64)>) {
        let Some(who) = input.me.and_then(|c| input.chairs.get(c)).and_then(Chair::who) else { return };
        if let Some(d) = &who.look {
            let alpha = if who.away { 0.42 } else { 1.0 };
            let held = lineup::your_buddy(ui, places.area(places.my_picture()), self.scene.moves());
            // In your hand it is over everything: the keys are painted later.
            let mut over = ui.painter().clone();
            if held != Default::default() {
                over.set_layer_id(egui::LayerId::new(egui::Order::Middle, Id::unique("poker-my-buddy")));
            }
            self.paint(&over, places, places.my_picture(), who, d, false, alpha, held);
            if who.tusk {
                self.tusk(&over, places, places.my_picture().translate(held.0 / places.s));
            }
        }
        if let Some((words, since)) = &who.said {
            if (0.0..CHAT).contains(&(self.scene.now() - since)) {
                chats.push((None, words.clone(), since + CHAT));
            }
        }
    }

    /// `who`'s buddy standing in `picture`, or as far from it as the mouse has
    /// taken it (`lineup::your_buddy`).
    #[allow(clippy::too_many_arguments)]
    fn paint(&self, painter: &egui::Painter, places: &Places, picture: Rect, who: &Who, d: &Dressed, flip: bool, alpha: f32, (by, lifted): (egui::Vec2, bool)) {
        let (foot, size) = places.poker_painted(picture);
        let grown = places.len(size) * (0.65 + 0.35 * d.relative_size().min(1.0));
        let stands = crate::shell::buddy::standing(d, places.at(foot), grown);
        let (stands, mut pose) = acting(painter.ctx(), self.scene.moves(), self.scene.now(), who.gesture, who.reaction, stands, grown, places.s);
        pose.flip = flip;
        pose.alpha *= alpha;
        (pose.lifted, pose.up) = (lifted, (-by.y).max(0.0));
        art::paint_buddy(painter, d, stands + by, grown, pose);
    }

    /// The Lucky Tusk beside the buddy who holds it.
    fn tusk(&self, painter: &egui::Painter, places: &Places, picture: Rect) {
        let at = picture.right_bottom() - vec2(places.pick(16.0, 10.0), places.pick(30.0, 20.0));
        banada_ui::igloo_art::paint_tusk(painter, places.at(at), places.len(places.pick(22.0, 15.0)));
    }

    /// Is `chair` to play, with everything before it on the table?
    fn on_turn(&self, input: &Input, chair: usize) -> bool {
        matches!(input.phase, Phase::Hand) && !self.show.busy() && self.show.stage() == Stage::Play && input.view.is_some_and(|v| v.turn == Some(chair))
    }

    /// The bet lying before a buddy.
    pub(super) fn bets(&mut self, ui: &egui::Ui, places: &Places, input: &Input) {
        if !matches!(input.phase, Phase::Hand) {
            return;
        }
        let me = self.seat_of_mine(input);
        for chair in 0..SEATS {
            let Some(at) = place_of(me, chair) else { continue };
            let pile = Pile::Seat(at as u8);
            let total = u64::from(self.show.bet(chair)) + self.scene.flights.in_air(pile, self.scene.now());
            let say = |n: u64| thousands(u32::try_from(n).unwrap_or(u32::MAX));
            self.scene.pile(ui.painter(), places, pile, total, Spot::Seat(at as u8), Width::SEAT_BET, &say, false);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn buddy(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input, chair: usize, at: usize, who: &Who, gone: bool) {
        let dim = gone || who.away || matches!(input.phase, Phase::Hand) && self.show.folded(chair);
        let picture = places.seat_picture(at);
        if let Some(d) = &who.look {
            self.paint(ui.painter(), places, picture, who, d, picture.center().x < places.cx, if dim { 0.42 } else { 1.0 }, Default::default());
            if who.tusk {
                self.tusk(ui.painter(), places, picture);
            }
        }
        // Buddy and name open the friend's card, as at the other tables.
        if let Some((key, whose)) = &who.card {
            let name = places.seat_name(at);
            let whole = Rect::from_min_max(picture.min, pos2(picture.right(), picture.bottom().max(name.top() + places.pick(20.0, 16.0))));
            lineup::opens_card(ui, places.area(whole), key, whose);
        }
        if let Some(note) = who.note.filter(|_| !gone) {
            let style = labels::sans(places, places.pick(12.0, 11.0));
            let wide = places.seat_note_wide(at);
            let fits = |words: &str| ui.painter().layout_no_wrap(words.to_owned(), style.font.clone(), ink::CYAN).size().x <= places.len(wide);
            let mid = pos2(picture.center().x, picture.top());
            // Over two lines where one has no room; a very small window has a
            // shorter word for it.
            let half = note.match_indices(' ').map(|(i, _)| i).min_by_key(|&i| i.abs_diff(note.len() / 2)).map(|i| (&note[..i], &note[i + 1..]));
            match half {
                Some((a, b)) if !fits(note) && fits(a) && fits(b) => {
                    centred(ui, places, mid - vec2(0.0, places.pick(15.0, 12.5)), wide, a, note, &style, ink::CYAN);
                    tt::words(ui.painter(), places.at(mid), Align2::CENTER_TOP, places.len(wide), b, &style, ink::CYAN);
                }
                _ => {
                    centred(ui, places, mid, wide, if fits(note) { note } else { "Stand-in" }, note, &style, ink::CYAN);
                }
            }
        }
        let turn = self.on_turn(input, chair);
        let area = places.seat_name(at);
        let mid = pos2(area.center().x, area.top());
        let mut name = labels::mono(places, places.pick(15.0, 12.5), 0.0, false);
        name.font = kit::text_strong(name.font.size);
        let color = match () {
            _ if gone => ink::TEXT.gamma_multiply(0.6),
            _ if turn => ink::MINT,
            _ => ink::TEXT,
        };
        // Whose turn it is is said, not only coloured.
        let spoken = if turn { format!("{}, to play", who.name) } else { who.name.clone() };
        let r = centred(ui, places, mid, area.width(), &says::clip(&who.name), &spoken, &name, color);
        if says::clip(&who.name) != who.name || who.standing.is_some() {
            let whole = who.standing.as_ref().map_or_else(|| who.name.clone(), |s| format!("{} \u{b7} {s}", who.name));
            ui.interact(r, Id::unique(("poker-name", chair)), Sense::hover()).tip(whole.as_str());
        }
        let chips = match input.phase {
            Phase::Lobby(Lobby { stacks, .. }) => stacks,
            _ => self.show.stack(chair),
        };
        let under = who.under.clone().unwrap_or_else(|| says::under(chips, who.away, who.placed.filter(|_| gone)));
        let (style, color) = if gone {
            (labels::sans(places, places.pick(13.0, 12.5)), ink::MUTED.gamma_multiply(0.6))
        } else {
            (labels::mono(places, places.pick(15.0, 12.5), 0.0, false), ink::WARM)
        };
        let below = mid + vec2(0.0, places.pick(20.0, 16.0));
        centred(ui, places, below, area.width(), &under, &format!("{}: {under}", who.name), &style, color);
    }

    /// A buddy's two cards and the word on it.
    fn hand(&mut self, ui: &egui::Ui, places: &Places, chair: usize, at: usize, who: &Who) {
        let folded = self.show.folded(chair);
        let faces = self.show.open(chair).to_vec();
        let open = !faces.is_empty();
        if !folded {
            let mine = self.scene.look;
            self.scene.look = who.cards.unwrap_or(mine);
            let lit = self.show.lit().to_vec();
            for (k, rest) in places.seat_cards(at, open).into_iter().enumerate().take(self.show.dealt(chair)) {
                let face = faces.get(k).copied();
                let dim = !lit.is_empty() && face.is_some_and(|c| !lit.contains(&c));
                let id = (self.game, self.show.hand(), chair, k);
                self.scene.card(ui.painter(), places, id, rest, face, dim);
                if let Some(card) = face {
                    tt::named(ui, places.area(rest), &format!("{}: {}", who.name, card_name(card)));
                    #[cfg(test)]
                    self.faces.push((chair, card));
                }
            }
            self.scene.look = mine;
        }
        if let Some(tag) = self.show.tag(chair) {
            let (words, tone) = says::tag(tag);
            labels::tag_in(ui, places, places.seat_tag(at, folded, open), &words, colour(tone));
        }
    }

    /// Who deals last.
    fn button(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) {
        let Some(view) = input.view else { return };
        let Some(who) = input.chairs.get(view.button).and_then(Chair::who) else { return };
        let at = place_of(self.seat_of_mine(input), view.button);
        let area = places.puck(at);
        let c = places.at(area.center());
        let r = places.len(area.width() / 2.0);
        let painter = ui.painter();
        painter.circle(c + vec2(0.0, places.len(3.0)), r, Color32::from_black_alpha(160), Stroke::NONE);
        painter.circle(c, r + places.len(1.5), ink::WARM, Stroke::NONE);
        painter.circle(c, r - places.len(0.5), ink::WARM, Stroke::new(places.len(2.0), ink::GROUND));
        painter.text(c, Align2::CENTER_CENTER, "D", kit::text_strong(places.label(places.pick(13.0, 10.0))), ink::GROUND);
        let name = format!("The dealer button: {}", if at.is_none() { "you" } else { &who.name });
        let response = ui.interact(places.area(area), Id::unique("poker-puck"), Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
        response.tip(says::TIP_PUCK);
    }
}

/// An empty chair: a figure in dashes.
fn free(ui: &egui::Ui, places: &Places, at: usize) {
    let area = places.area(places.open_seat(at));
    let k = area.width() / 100.0;
    let p = |x: f32, y: f32| area.min + vec2(x * k, y * k);
    let stroke = Stroke::new(3.4 * k, Color32::from_rgb(0x5d, 0x67, 0x92));
    let head: Vec<_> = (0..=32).map(|i| {
        let a = i as f32 / 32.0 * std::f32::consts::TAU;
        p(50.0 + 17.0 * a.sin(), 35.0 - 17.0 * a.cos())
    }).collect();
    // The shoulders: the drawing's curve, as a half oval.
    let body: Vec<_> = (0..=24).map(|i| {
        let a = (i as f32 / 24.0 - 0.5) * std::f32::consts::PI;
        p(50.0 + 32.0 * a.sin(), 88.0 - 32.0 * a.cos())
    }).collect();
    for line in [head, body] {
        ui.painter().extend(Shape::dashed_line(&line, stroke, 7.0 * k, 6.0 * k));
    }
    let name = places.seat_name(at);
    let style = labels::sans(places, places.pick(13.0, 12.0));
    centred(ui, places, pos2(name.center().x, name.top()), name.width(), "Open seat", "Open seat", &style, ink::MUTED.gamma_multiply(0.6));
}

/// "king of fish".
pub(super) fn card_name(card: Card) -> String {
    let rank = match card.rank() {
        1 => "ace".to_owned(),
        11 => "jack".to_owned(),
        12 => "queen".to_owned(),
        13 => "king".to_owned(),
        n => n.to_string(),
    };
    format!("{rank} of {}", ["snowflakes", "fish", "moons", "stars"][usize::from(card.suit() % 4)])
}
