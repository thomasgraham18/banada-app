//! Solo: the player against buddies. What happens is in `games::holdem`; this
//! paces it and draws it. The order is always: change, save, and only once
//! that is on disk (`Igloo::settled`), draw.

use std::time::Duration;

use banada_core::{
    blackjack::in_shells,
    buddy::Temper,
    holdem::{
        advice, decide, mine, table, Game, Gesture, Mine, Move, Rng, Shown, Style, TableView, Thought, Emote, SEATS, START,
    },
};

use super::{
    super::{
        cards::REST,
        full_table::places::Places,
        *,
    },
    lesson::Lesson,
    lines::{self, Event},
    table::{says, Chair, Go, Input, Lobby, Phase, Pressed, Table, Who},
};
use crate::games::{
    blackjack::fresh_seed,
    economy,
    holdem::{self as rules, Pal, Solo, ME},
};

mod cast;
#[cfg(any(test, debug_assertions, feature = "ui-testing"))]
mod preview;

use cast::{cast, game_head, myself, pals, pals_of, seated, won_alone};
#[cfg(any(debug_assertions, feature = "ui-testing"))]
pub use preview::set_up;
#[cfg(test)]
pub use preview::test_seats;

/// The seats the buddies take, by how many there are (3 to 5).
const CHAIRS: [&[usize]; 3] = [&[2, 3, 5], &[1, 2, 3, 4], &[1, 2, 3, 4, 5]];
/// How long a hand's end stands before the next comes by itself: all folded,
/// and after a showdown.
const HOLD: (f64, f64) = (2.5, 4.5);
const CHOICES: [(&str, bool); 3] = [("3 buddies", true), ("4 buddies", true), ("5 buddies", true)];
/// A tip, in the table's bet units: as Igloo 21's smallest chip.
const TIP: u32 = 5;

/// The game in memory, and what of the save it was made from.
struct Live {
    game: Game,
    seed: u64,
    hand: u32,
    moves: usize,
}

impl Live {
    fn is_of(&self, solo: &Solo) -> bool {
        (self.seed, self.hand, self.moves) == (solo.seed, solo.hand_no, solo.moves.len())
    }
}

/// A buddy's tell, emote and words, and since when.
#[derive(Clone, Default)]
struct Manner {
    gesture: Option<(Gesture, f64)>,
    reaction: Option<(Emote, f64)>,
    said: Option<(String, f64)>,
}

pub struct SoloTable {
    live: Option<Live>,
    /// What is on screen: the table as it was when last saved.
    drawn: Option<(TableView, Mine)>,
    table: Table,
    /// The table is still showing what happened.
    busy: bool,
    /// When a buddy moves, or the next street comes.
    due: Option<f64>,
    /// When the game was last started, or a key pressed.
    since: f64,
    manners: [Manner; SEATS],
    /// The hand whose end stands on the table, and since when.
    ended: Option<(u32, f64)>,
    /// For pauses and chatter. Never for cards.
    dice: Rng,
    /// For the next new game.
    seed: u64,
    opponents: usize,
    /// The game is over and its last hand stays on the table a while.
    ending: bool,
    /// What your last hands came to.
    log: Vec<i64>,
    /// What Mr. Walrus would do, at which decision (hand, step).
    advice: Option<((u32, u32), &'static str)>,
    /// His thanks for a tip, until when.
    thanks: Option<(&'static str, f64)>,
    /// The list of hands beside the lesson.
    hands: bool,
    /// The first-time explanation.
    lesson: Lesson,
    leaving: bool,
    /// Choosing who to play, though a game is over.
    choosing: bool,
}

impl Default for SoloTable {
    fn default() -> Self {
        let seed = fresh_seed();
        SoloTable {
            live: None,
            drawn: None,
            table: Table::default(),
            busy: false,
            due: None,
            since: -REST,
            manners: Default::default(),
            ended: None,
            dice: Rng::new(seed.rotate_left(17)),
            seed,
            opponents: 4,
            ending: false,
            log: Vec::new(),
            advice: None,
            thanks: None,
            hands: false,
            lesson: Lesson::default(),
            leaving: false,
            choosing: false,
        }
    }
}

/// What the buddy at `seat` does: always the same in the same spot.
fn thinks(game: &Game, seed: u64, seat: usize) -> Option<Thought> {
    let (hand, who) = (game.hand()?, game.who(seat)?);
    let view = table(hand, game.hand_no(), &Shown::default());
    let mut dice = Rng::new(seed ^ u64::from(view.hand) << 32 ^ u64::from(view.step) << 8 ^ seat as u64);
    Some(decide(&view, &mine(hand, seat), &Style::of(who), &mut dice))
}

impl SoloTable {
    /// Bring the game in step with the save, let the buddies and the dealer
    /// take their turn, and take what is saved to the screen.
    pub fn advance(&mut self, ctx: &egui::Context, desk: &mut Desk, friends: &[Friend]) {
        // Kept for when the site is away.
        let pals = pals_of(friends);
        if !pals.is_empty() && pals != desk.igloo.get().poker.pals {
            desk.igloo.update(|s| s.poker.pals = pals);
        }
        // Nothing moves and nothing new is drawn until the save is on disk.
        if !desk.igloo.settled() {
            ctx.request_repaint_after(Duration::from_millis(10));
            return;
        }
        let Some(solo) = desk.igloo.get().poker.solo.clone() else {
            (self.live, self.drawn) = (None, None);
            return;
        };
        if !self.live.as_ref().is_some_and(|l| l.is_of(&solo)) {
            let mut again = solo.clone();
            let Some(mut game) = again.resume() else {
                desk.igloo.update(|s| s.poker.solo = None);
                (self.live, self.drawn) = (None, None);
                return;
            };
            // Nobody moves in a game that is over: its last shared cards are
            // dealt here, so the end shows the whole hand.
            while again.over() && rules::street(&mut game) {}
            self.live = Some(Live { game, seed: again.seed, hand: again.hand_no, moves: again.moves.len() });
            // A new game is dealt card by card.
            if again.hand_no == 1 && again.moves.is_empty() {
                self.table.deal_anew();
            } else {
                self.table = Table::default();
            }
            (self.due, self.ended, self.manners) = (None, None, Default::default());
            // What a restart or a quit left out.
            let game = &self.live.as_ref().expect("just made").game;
            desk.igloo.update(|s| {
                s.poker.solo = Some(again);
                rules::record(s, game);
            });
            ctx.request_repaint();
            return;
        }
        self.drawn = self.snapshot(&solo);
    }

    fn snapshot(&self, solo: &Solo) -> Option<(TableView, Mine)> {
        let game = &self.live.as_ref()?.game;
        let hand = game.hand()?;
        let mut chose = [0; SEATS];
        chose[ME] = solo.show;
        Some((table(hand, game.hand_no(), &Shown::of(hand, chose)), mine(hand, ME)))
    }

    /// Whoever is next: a buddy, or the dealer. Only when what is on screen is
    /// what is saved, and all of it has been shown.
    fn pace(&mut self, ctx: &egui::Context, desk: &mut Desk, time: f64) {
        if self.busy || self.drawn.is_none() || !desk.igloo.settled() || self.snapshot_is_old(desk) {
            return;
        }
        let Some(mut solo) = desk.igloo.get().poker.solo.clone() else { return };
        let Some(live) = self.live.as_mut() else { return };
        let Some(hand) = live.game.hand() else { return };
        let (street, turn) = (hand.waiting_for_street(), hand.turn().filter(|&s| s != ME));
        if solo.over() || !(street || turn.is_some()) {
            self.due = None;
            return;
        }
        let hurried = self.table.hurried();
        let due = *self.due.get_or_insert_with(|| {
            // How long a buddy takes is pure chance: it says nothing about its
            // cards. The dealer's beats are the table's own.
            let wait = if street { 0.0 } else { 0.48 + f64::from(self.dice.below(620)) / 1000.0 };
            time + if hurried { wait * 0.16 } else { wait }
        });
        if time < due {
            ctx.request_repaint_after(Duration::from_secs_f64(due - time));
            return;
        }
        self.due = None;
        let was_over = solo.over();
        if street {
            rules::street(&mut live.game);
        } else if let Some(seat) = turn {
            let Some(temper) = live.game.who(seat).map(|w| w.temper) else { return };
            let Some(thought) = thinks(&live.game, solo.seed, seat) else { return };
            if !solo.play(&mut live.game, seat, thought.play) {
                return;
            }
            live.moves = solo.moves.len();
            self.manners[seat].gesture = thought.tell.map(|g: Gesture| (g, time));
            let all_in = live.game.hand().and_then(|h| h.seat(seat)).is_some_and(|s| s.all_in && !s.folded);
            let event = match thought.play {
                _ if all_in => Event::AllIn,
                Move::Fold => Event::Fold,
                Move::Check => Event::Check,
                Move::Call => Event::Call,
                Move::Raise { .. } => Event::Raise,
            };
            // Not every time: a table that never stops talking is tiring.
            if all_in || self.dice.below(5) == 0 {
                quip(&mut self.manners, &mut self.dice, seat, (temper, event), time);
            }
        }
        let game = &live.game;
        desk.igloo.update(|s| {
            s.poker.solo = Some(solo);
            rules::record(s, game);
        });
        if !was_over && desk.igloo.get().poker.solo.as_ref().is_some_and(Solo::over) {
            self.ending = true;
        }
        ctx.request_repaint();
    }

    /// The save has moved on since the screen's copy was taken.
    fn snapshot_is_old(&self, desk: &Desk) -> bool {
        let solo = desk.igloo.get().poker.solo.as_ref();
        let now = solo.and_then(|s| self.snapshot(s));
        now != self.drawn || !self.live.as_ref().zip(solo).is_some_and(|(l, s)| l.is_of(s))
    }

    /// A game is on the table: it can be left.
    pub fn playing(&self, desk: &Desk) -> bool {
        let save = desk.igloo.get();
        save.poker.explained && save.poker.solo.as_ref().is_some_and(|s| !s.over())
    }

    /// The lesson is on: it has not been read yet.
    pub fn learning(desk: &Desk) -> bool {
        !desk.igloo.get().poker.explained
    }

    /// The lesson has been read, or skipped.
    pub fn learned(ui: &egui::Ui, desk: &mut Desk) {
        desk.igloo.update(|s| s.poker.explained = true);
        ui.ctx().request_repaint();
    }

    /// UI testing and debug builds: the lesson at `step` (0 to 4).
    #[cfg(any(debug_assertions, feature = "ui-testing"))]
    pub fn lesson_at(&mut self, step: usize) {
        self.lesson.go(step);
    }

    /// The page is opened anew: a finished game gives way to the choice.
    pub fn choose_again(&mut self) {
        self.choosing = true;
    }

    /// "Leave game" was pressed: are you sure?
    pub fn leaving(&self) -> bool {
        self.leaving
    }

    pub fn ask_to_leave(&mut self) {
        self.leaving = true;
    }

    /// The first-time lesson. `ui` is the whole page; the top row is drawn
    /// over it.
    pub fn lesson(&mut self, ui: &mut egui::Ui, desk: &mut Desk, time: f64) {
        let look = desk.card_look();
        if self.lesson.show(ui, &desk.dressed(), &desk.name(), look, desk.moves, time) {
            Self::learned(ui, desk);
        }
    }

    /// The purse as it is to be seen: a prize only once the game's end is up.
    pub fn purse(&self, save: &IglooSave) -> IglooSave {
        let mut shown = save.clone();
        if let Some(paid) = save.poker.solo.as_ref().filter(|_| self.ending).and_then(|s| s.paid) {
            shown.shells = shown.shells.saturating_sub(paid);
        }
        shown
    }

    fn start(&mut self, desk: &mut Desk, others: Vec<Pal>, time: f64) {
        let solo = Solo::start(self.seed, seated(myself(desk.settings.get()), others));
        desk.igloo.update(|s| s.poker.solo = Some(solo));
        self.seed = fresh_seed();
        (self.live, self.drawn, self.ending, self.choosing, self.leaving, self.hands) = (None, None, false, false, false, false);
        (self.advice, self.thanks) = (None, None);
        self.log.clear();
        self.since = time;
    }

    /// What a big win's number reads, until it is gone.
    #[cfg(test)]
    pub fn number(&self) -> Option<u64> {
        self.table.number()
    }

    /// Before the day it opens: the table with nobody at it.
    pub fn locked(&mut self, ui: &mut egui::Ui, desk: &Desk, covered: bool, time: f64) {
        self.table.advance(None, None, desk.moves, time);
        let learns = format!("{} is still learning the rules.", desk.name());
        let phase = Phase::Lobby(Lobby { title: "Solo opens in a few days", about: (&learns, ""), ..Default::default() });
        let chairs = std::array::from_fn(|_| Chair::Empty);
        let input = Input {
            phase,
            view: None,
            mine: None,
            chairs: &chairs,
            me: Some(ME),
            clock: None,
            keys: &[],
            trouble: None,
            walrus: None,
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
            covered,
            card_look: desk.card_look(),
            lesson: false,
        };
        self.table.draw(ui, &Places::poker(ui.max_rect()), &input);
    }

    /// The table, over all of the page. `covered`: the rules lie over it.
    pub fn page(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], covered: bool, time: f64) {
        let solo = desk.igloo.get().poker.solo.clone();
        let playing = solo.as_ref().is_some_and(|s| !s.over() || self.ending);
        let lobby = solo.is_none() || !playing && self.choosing;
        let moves = desk.moves;
        // The table follows what is saved; nobody moves while the player is
        // asking themselves something.
        let drawn = self.drawn.clone().filter(|_| !lobby);
        let (view, own) = (drawn.as_ref().map(|d| &d.0), drawn.as_ref().map(|d| &d.1));
        self.busy = self.table.advance(view, own, moves, time);
        if drawn.is_some() {
            if let Some(solo) = &solo {
                self.table.began_with(&solo.stacks);
            }
        }
        if !self.leaving && !covered {
            self.pace(ui.ctx(), desk, time);
        }
        if !lobby && drawn.is_none() {
            ui.ctx().request_repaint_after(Duration::from_millis(10));
        }
        let still = self.leaving || covered || self.table.list_open();
        if let (Some(view), Some(solo)) = (view.filter(|_| playing), &solo) {
            self.after_hand(ui.ctx(), desk, view, solo, still, time);
        }

        let save = desk.igloo.get();
        let places = Places::poker(ui.max_rect());
        let others = cast(&pals(friends, save), &desk.name(), self.seed, self.opponents);
        let chairs = match &solo {
            Some(solo) if !lobby => self.chairs(desk, &solo.seats, Some(solo)),
            _ => self.chairs(desk, &seated(myself(desk.settings.get()), others.clone()), None),
        };
        let over = solo.as_ref().filter(|s| s.over() && !lobby && !self.ending);
        let phase = match over {
            _ if lobby => Phase::Lobby(Lobby {
                title: "Who\u{2019}s playing?",
                choices: &CHOICES,
                chosen: self.opponents - 3,
                go: Some(Go { words: "Deal", under: "", space: true, enabled: true }),
                stacks: START,
                ..Default::default()
            }),
            Some(solo) => Phase::Over { head: game_head(solo), go: "Play again" },
            None => Phase::Hand,
        };
        let prizes = if save.today.poker_solo {
            "Just for fun today".to_owned()
        } else {
            let [first, second] = [1, 2].map(|place| economy::holdem::solo_worth(save, place).short());
            format!("1st {first}, 2nd {second}")
        };
        let at = view.map(|v| (v.hand, v.step));
        let alone = view.is_some_and(won_alone);
        let shown = solo.as_ref().map_or(0, |s| s.show);
        let walrus = match () {
            _ if self.leaving => Some("Leave this game? You finish last."),
            _ if self.thanks.is_some_and(|t| time < t.1) => self.thanks.map(|t| t.0),
            _ if lobby => Some(says::WELCOME),
            _ if over.is_some() => over.map(|s| if s.place() == Some(1) { says::WON_GAME } else { says::LOST_GAME }),
            _ if alone && shown != 0 && self.table.said() => Some("There, now they\u{2019}ve seen."),
            _ => self.advice.filter(|a| Some(a.0) == at).map(|a| a.1),
        };
        let tip = in_shells(TIP.into(), economy::bet_unit(save)).short();
        let input = Input {
            phase,
            view,
            mine: own,
            chairs: &chairs,
            me: Some(ME),
            clock: None,
            keys: &[],
            trouble: None,
            walrus,
            leaving: self.leaving,
            leave_costs: "counts as finishing last",
            note: None,
            picker: None,
            ask: true,
            skip: true,
            show_cards: alone && shown == 0 && self.table.said() && solo.as_ref().is_some_and(|s| !s.over()),
            prizes: Some(&prizes),
            log: &self.log,
            tip: Some(&tip),
            covered,
            card_look: desk.card_look(),
            lesson: false,
        };
        let pressed = self.table.draw(ui, &places, &input);
        if let Some(pressed) = pressed {
            self.pressed(ui.ctx(), desk, &places, pressed, friends, time);
            ui.ctx().request_repaint();
        }
    }

    /// The six chairs as `seats` fills them. `solo`: the game being played.
    fn chairs(&self, desk: &Desk, seats: &[Option<Pal>], solo: Option<&Solo>) -> [Chair; SEATS] {
        let players = seats.iter().flatten().count() as u32;
        std::array::from_fn(|i| {
            let Some(pal) = seats.get(i).and_then(Option::as_ref) else { return Chair::Empty };
            let manner = self.manners[i].clone();
            let left = |seat: usize| self.drawn.as_ref().map_or(0, |(v, _)| v.seats[seat].stack);
            let placed = match solo.filter(|s| s.over()) {
                // Who went out in the last hand is only in the finishing places.
                Some(s) if left(i) == 0 => s.places.iter().position(|&o| o == i).map(|k| k as u32 + 1),
                _ => None,
            };
            let placed = placed.or_else(|| solo.and_then(|s| s.out.iter().position(|&o| o == i)).map(|k| players.saturating_sub(k as u32)));
            let (name, look) = if i == ME { (desk.name(), desk.dressed()) } else { (pal.name.clone(), pal.dressed()) };
            Chair::Taken(Box::new(Who { name, look: Some(look), gesture: manner.gesture, reaction: manner.reaction, said: manner.said, placed, ..Who::default() }))
        })
    }

    /// The end of a hand stands a while, and then the next one comes, or the
    /// game's end. `still`: something is being read, and it waits.
    fn after_hand(&mut self, ctx: &egui::Context, desk: &mut Desk, view: &TableView, solo: &Solo, still: bool, time: f64) {
        if view.end.is_none() || !self.table.said() {
            return;
        }
        if self.ended.is_none_or(|e| e.0 != view.hand) {
            self.ended = Some((view.hand, time));
            self.remark(view, time);
        }
        let Some((_, since)) = self.ended else { return };
        if still {
            self.ended = Some((view.hand, time));
            return;
        }
        let showdown = view.seats.iter().filter(|s| !s.out && !s.folded).count() > 1;
        let hold = if showdown { HOLD.1 } else { HOLD.0 };
        if solo.over() && !self.ending {
            return;
        }
        if time - since >= hold {
            self.next(desk);
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(hold - (time - since)));
        }
    }

    /// On from the end of a hand.
    fn next(&mut self, desk: &mut Desk) {
        let Some(mut solo) = desk.igloo.get().poker.solo.clone() else { return };
        if solo.over() {
            self.ending = false;
            return;
        }
        let Some(live) = self.live.as_mut().filter(|l| l.is_of(&solo)) else { return };
        if !live.game.hand().is_some_and(|h| h.outcome().is_some()) || !solo.next_hand(&mut live.game) {
            return;
        }
        (live.hand, live.moves) = (solo.hand_no, 0);
        let game = &live.game;
        desk.igloo.update(|s| {
            s.poker.solo = Some(solo);
            rules::record(s, game);
        });
        (self.due, self.ended, self.manners) = (None, None, Default::default());
    }

    fn pressed(&mut self, ctx: &egui::Context, desk: &mut Desk, places: &Places, pressed: Pressed, friends: &[Friend], time: f64) {
        match pressed {
            Pressed::Move(mv) => self.play(desk, mv, time),
            Pressed::Go if time - self.since >= REST => {
                let over = desk.igloo.get().poker.solo.as_ref().filter(|s| s.over() && !self.choosing);
                if let Some(n) = over.map(Solo::opponents) {
                    self.opponents = n.clamp(3, 5);
                }
                let others = cast(&pals(friends, desk.igloo.get()), &desk.name(), self.seed, self.opponents);
                self.start(desk, others, time);
            }
            Pressed::Go => ctx.request_repaint_after(Duration::from_millis(50)),
            Pressed::Choice(k) => self.opponents = k.min(2) + 3,
            Pressed::Next => self.next(desk),
            Pressed::ShowCards => {
                desk.igloo.update(|s| {
                    if let Some(solo) = &mut s.poker.solo {
                        solo.show |= Shown::FIRST | Shown::SECOND;
                    }
                });
                // They are seen for as long again.
                if let Some(ended) = &mut self.ended {
                    ended.1 = time;
                }
            }
            Pressed::Skip => self.due = None,
            Pressed::Ask => self.ask(desk),
            Pressed::Tip => {
                let save = desk.igloo.get();
                let shells = in_shells(TIP.into(), economy::bet_unit(save));
                if shells > self.purse(save).shells || !desk.igloo.update(|s| economy::tip(s, shells)) {
                    self.table.no_tip();
                } else {
                    self.table.tipped(places);
                    self.thanks = Some((says::THANKS, time + 1.9));
                }
            }
            Pressed::Leave => {
                desk.igloo.update(rules::give_up);
                (self.leaving, self.ending) = (false, false);
            }
            Pressed::Stay => self.leaving = false,
            Pressed::Mode(_) | Pressed::Other | Pressed::Pick(_) | Pressed::ShutPicker => {}
        }
    }

    /// Mr. Walrus says what he would do with your cards.
    fn ask(&mut self, desk: &mut Desk) {
        let Some((view, own)) = &self.drawn else { return };
        let Some(solo) = desk.igloo.get().poker.solo.as_ref() else { return };
        let me = myself(desk.settings.get());
        let style = Style::new(me.buddy.temper, me.skill, &me.key);
        let mut dice = Rng::new(solo.seed ^ u64::from(view.hand) << 16 ^ u64::from(view.step));
        let words = match advice(view, own, &style, &mut dice).play {
            Move::Fold => "I\u{2019}d fold. Too dear for that hand.",
            Move::Check => "I\u{2019}d check. It\u{2019}s free.",
            Move::Call => "I\u{2019}d call. The price is fair.",
            Move::Raise { .. } => "I\u{2019}d raise. You look strong.",
        };
        self.advice = Some(((view.hand, view.step), words));
        desk.igloo.update(|s| {
            if let Some(solo) = &mut s.poker.solo {
                solo.asked = true;
            }
        });
    }

    /// The player's move: into the save before anything of it is drawn.
    fn play(&mut self, desk: &mut Desk, mv: Move, time: f64) {
        let Some(mut solo) = desk.igloo.get().poker.solo.clone() else { return };
        let Some(live) = self.live.as_mut().filter(|l| l.is_of(&solo)) else { return };
        let was_over = solo.over();
        if !solo.play(&mut live.game, ME, mv) {
            return;
        }
        live.moves = solo.moves.len();
        let game = &live.game;
        desk.igloo.update(|s| {
            s.poker.solo = Some(solo);
            rules::record(s, game);
        });
        if !was_over && desk.igloo.get().poker.solo.as_ref().is_some_and(Solo::over) {
            self.ending = true;
        }
        self.since = time - REST / 2.0;
    }

    /// Words when a hand ends: the winners cheer, the player's buddy minds.
    fn remark(&mut self, view: &TableView, time: f64) {
        let Some(end) = view.end.as_ref() else { return };
        if let Some(net) = self.table.net() {
            self.log.push(net);
        }
        let Some(live) = &self.live else { return };
        for seat in 0..SEATS {
            let Some(who) = live.game.who(seat) else { continue };
            let won = end.won.get(seat).is_some_and(|&n| n > 0);
            let out = view.seats.get(seat).is_some_and(|s| !s.out && s.stack == 0);
            if seat == ME {
                let played = view.seats.get(seat).is_some_and(|s| !s.folded && !s.out);
                let words = match () {
                    _ if won => "Hooray!",
                    _ if played => "Next time",
                    _ => continue,
                };
                self.manners[seat].said = Some((words.to_owned(), time));
                self.manners[seat].reaction = Some((if won { Emote::Cheer } else { Emote::Facepalm }, time));
            } else if out || won && self.dice.below(2) == 0 {
                let event = if out { Event::Out } else { Event::Win };
                quip(&mut self.manners, &mut self.dice, seat, (who.temper, event), time);
                self.manners[seat].reaction = Some((if out { Emote::Facepalm } else { Emote::Cheer }, time));
            }
        }
    }
}

/// A buddy says something, unless another of its temper just said the very
/// same.
fn quip(manners: &mut [Manner], dice: &mut Rng, seat: usize, (temper, event): (Temper, Event), time: f64) {
    let words = lines::said(temper, event, dice);
    let echo = manners.iter().filter_map(|m| m.said.as_ref()).any(|(said, at)| said == words && time - at < 8.0);
    if !echo {
        manners[seat].said = Some((words.to_owned(), time));
    }
}
