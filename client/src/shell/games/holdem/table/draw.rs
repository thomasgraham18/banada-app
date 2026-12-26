//! Poker's table drawn, for a game against buddies and one among friends: the
//! drawing's `draw`, `drawKeys`, `drawLobby` and `finish`. It draws from
//! `Show` (never from the newest view) and says what was pressed; it knows no
//! save and no site.
//!
//! Every frame, in this order: `advance` (with a view that is saved), then
//! `draw`. Faces come from `Show::open` and `Show::mine` alone, so nothing
//! hidden can be painted.

mod flow;
mod keys;
mod lobby;
mod middle;
mod panels;
mod seats;

use std::{fmt::Debug, hash::Hash, ops::Range};

use banada_core::holdem::{Card, Emote, Gesture, Legal, Mine, Move, TableView, SEATS};
use banada_ui::{buddy::Dressed, decks::Look as CardLook};
use eframe::egui::{self, Id, Key, Pos2, Rect, Sense, Shape};

use super::{
    raise::Raise,
    says,
    show::{Event, Show, Stage, What},
};
use crate::shell::games::full_table::{self as ft, ice, places::{HandAt, Place, Places}, poker, rack, shoe, Cover, Spot, Width};

/// Your own two cards, for the light on a big win.
const MY_CARDS: Spot = Spot::Hand(HandAt { place: Place::Middle, h: 0, k: 0, places: 1, count: 1, i: 0 });

/// Somebody in a chair.
#[derive(Clone, Default)]
pub struct Who {
    /// In full: the table cuts it short where it must.
    pub name: String,
    /// The friend whose card a click on the buddy opens: their lineup key and
    /// their name.
    pub card: Option<(String, String)>,
    pub look: Option<Dressed>,
    /// Their level, said with the whole name on hover.
    pub standing: Option<String>,
    /// How their cards look; `None`: as the player's own.
    pub cards: Option<CardLook>,
    pub away: bool,
    /// A small word over the buddy: it plays for its owner.
    pub note: Option<&'static str>,
    /// Its tell, its emote and its words, and since when.
    pub gesture: Option<(Gesture, f64)>,
    pub reaction: Option<(Emote, f64)>,
    pub said: Option<(String, f64)>,
    /// Out of the game, in this place (0: the place isn't known yet).
    pub placed: Option<u32>,
    /// Under the name instead of the chips.
    pub under: Option<String>,
    pub tusk: bool,
}

/// One of the game's six chairs.
#[derive(Clone, Default)]
pub enum Chair {
    /// Not there and not to be had: a game with fewer buddies.
    #[default]
    Empty,
    /// Nobody has taken it yet (at a friends' table).
    Open,
    Taken(Box<Who>),
}

impl Chair {
    pub fn who(&self) -> Option<&Who> {
        match self {
            Chair::Taken(who) => Some(who),
            _ => None,
        }
    }
}

/// The coral button before a game. `under`: what pressing it spends. `space`:
/// Space presses it too.
#[derive(Clone, Copy)]
pub struct Go<'a> {
    pub words: &'a str,
    pub under: &'a str,
    pub space: bool,
    pub enabled: bool,
}

/// Before a game: what is chosen, and the button that starts it.
#[derive(Clone, Copy, Default)]
pub struct Lobby<'a> {
    pub title: &'a str,
    /// Under the title: one line that counts, and what there is to know.
    pub about: (&'a str, &'a str),
    /// What can be picked: its words, and whether it can be had.
    pub choices: &'a [(&'a str, bool)],
    pub chosen: usize,
    /// A quiet key in the choices' place: "Leave seat".
    pub other: Option<&'a str>,
    pub go: Option<Go<'a>>,
    /// Everybody has this many chips.
    pub stacks: u32,
    /// This month's winners.
    pub wins: &'a [Winner],
}

/// One of this month's winners.
pub struct Winner {
    pub name: String,
    /// What they won.
    pub score: String,
    /// Do they hold the Lucky Tusk?
    pub tusk: bool,
    /// Whose card a click on the row opens (empty: your own).
    pub card: Option<String>,
}

/// What the table is there for just now.
pub enum Phase<'a> {
    Lobby(Lobby<'a>),
    Hand,
    /// The game is over: what came of it, on the last hand.
    Over { head: says::Head, go: &'static str },
}

/// The time a seat has left for its move.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Turn {
    pub chair: usize,
    /// Of the whole turn, 1 to 0.
    pub left: f32,
    pub secs: u64,
}

/// A key of one kind of game: react, take a seat, "I'm back".
#[derive(Clone, Copy)]
pub struct ModeKey<'a> {
    /// Its face, and its accessible name.
    pub words: &'a str,
    pub enabled: bool,
    /// Where "Ask Mr. Walrus" stands, rather than in the big keys' row.
    pub corner: bool,
}

/// Everything a frame is drawn from.
pub struct Input<'a> {
    pub phase: Phase<'a>,
    /// The saved view and your own side of it (`None`: watching, or no game).
    pub view: Option<&'a TableView>,
    pub mine: Option<&'a Mine>,
    pub chairs: &'a [Chair; SEATS],
    /// Your chair; `None`: watching.
    pub me: Option<usize>,
    pub clock: Option<Turn>,
    pub keys: &'a [ModeKey<'a>],
    /// Something wrong with the server, short and in full: said where the
    /// blinds rise.
    pub trouble: Option<(&'a str, &'a str)>,
    /// Words of the caller's in place of the table's own.
    pub walrus: Option<&'a str>,
    /// "Leave game" asks first: nothing else can be pressed.
    pub leaving: bool,
    /// What leaving costs, said under its key.
    pub leave_costs: &'a str,
    /// A line where your chips to bet with lie, while there are none.
    pub note: Option<&'a str>,
    /// The reactions are out: their names, and whether one may be sent.
    pub picker: Option<(&'a [&'a str], bool)>,
    /// "Ask Mr. Walrus" is offered on your turn.
    pub ask: bool,
    /// "Skip ahead" is offered once you have folded.
    pub skip: bool,
    /// "Show my cards" is offered.
    pub show_cards: bool,
    /// What is played for, in the print.
    pub prizes: Option<&'a str>,
    /// What your last hands came to, the latest last.
    pub log: &'a [i64],
    /// What a tip would give; `None`: no tip.
    pub tip: Option<&'a str>,
    /// Something lies over the table: no key presses it.
    pub covered: bool,
    pub card_look: CardLook,
    /// The first-time lesson's made-up hand: no chips to bet with, no print,
    /// and what your cards make only where it is explained.
    pub lesson: bool,
}

/// What was pressed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pressed {
    /// Fold, Check, Call or Raise: the only things that bet.
    Move(Move),
    /// Deal, or "Play again".
    Go,
    Choice(usize),
    /// `Lobby::other`.
    Other,
    /// Space or a click on the bare table, once a hand is over.
    Next,
    ShowCards,
    Skip,
    Ask,
    Tip,
    Leave,
    Stay,
    /// `Input::keys`.
    Mode(usize),
    /// `Input::picker`.
    Pick(usize),
    ShutPicker,
}

pub struct Table {
    scene: ft::Scene,
    show: Show,
    raise: Raise,
    /// Events of `Show` not yet drawn.
    pending: Vec<Event>,
    /// Until then a win's number is on its way out: no keys or chips under it.
    clears: f64,
    /// Your bet and what was laid beside it in the last frame.
    had: (u32, u32),
    /// Cards thrown in: from where (units), since when, and how they turn.
    ghosts: Vec<(Rect, f64, f32)>,
    /// The list of hands is open.
    list: bool,
    /// Which game it is, so that its cards are new ones.
    game: u64,
    /// The next frame shows what is there at once.
    settle: bool,
    /// The hand whose end was celebrated.
    cheered: u32,
    /// Where in this frame's painting the wall, Mr. Walrus, the empty table and
    /// the card box end.
    ground: egui::layers::ShapeIdx,
    /// The painting of each of your cards and the shared ones, and where it
    /// comes to lie, for one that is still on its way there.
    dealt: Vec<(Range<egui::layers::ShapeIdx>, Pos2)>,
    /// Who says what in this frame, and until when (`None`: you).
    chats: Vec<(Option<usize>, String, f64)>,
    /// Where each of them was put, and on what table: it stays there.
    chat_boxes: Vec<(Option<usize>, f64, Places, Rect)>,
    /// Every face painted this frame, and whose chair it is.
    #[cfg(test)]
    pub faces: Vec<(usize, banada_core::holdem::Card)>,
}

impl Default for Table {
    /// Shows what is there at once: a visit, a game taken up again.
    fn default() -> Table {
        Table { scene: Default::default(), show: Show::default(), raise: Raise::default(), pending: Vec::new(), clears: f64::NEG_INFINITY, had: (0, 0), ghosts: Vec::new(), list: false, game: 0, settle: true, cheered: 0, ground: egui::layers::ShapeIdx(0), dealt: Vec::new(), chats: Vec::new(), chat_boxes: Vec::new(), #[cfg(test)] faces: Vec::new() }
    }
}

/// Where chair `chair` sits on the screen: 0 to 4 round you from your left, or
/// (only when watching) 5 where you would sit. `None`: your own.
pub fn place_of(me: Option<usize>, chair: usize) -> Option<usize> {
    match me {
        Some(me) if me == chair => None,
        Some(me) => Some((chair + SEATS - me) % SEATS - 1),
        None => Some(chair),
    }
}

/// Your turn is there and everything lies on the table.
fn your_turn(input: &Input, show: &Show) -> Option<Legal> {
    let (view, mine) = (input.view?, input.mine?);
    let ready = matches!(input.phase, Phase::Hand) && !input.leaving && !show.busy() && view.end.is_none() && view.turn == Some(mine.seat);
    mine.legal.filter(|_| ready)
}

impl Table {
    /// A new game: it is dealt from an empty table.
    pub fn deal_anew(&mut self) {
        let mut scene = ft::Scene::default();
        scene.look = self.scene.look;
        let mut show = Show::unlaid();
        show.heard = self.show.heard;
        *self = Table { scene, show, game: self.game + 1, settle: false, ..Table::default() };
    }

    /// Another table is on screen: a count still going is over.
    pub fn put_aside(&mut self) {
        self.scene.put_aside();
    }

    /// Follow `view`, which must be saved. True while it is still being shown.
    pub fn advance(&mut self, view: Option<&TableView>, mine: Option<&Mine>, moves: bool, time: f64) -> bool {
        if std::mem::take(&mut self.settle) {
            self.scene.settle();
        }
        self.scene.begin(time, moves, &poker::values(view.map_or(20, |v| v.blinds.1)));
        let Some(view) = view else { return false };
        let own = mine.and_then(|m| view.seats.get(m.seat)).map_or(0, |s| s.bet);
        self.raise.sync(view, own);
        let now = self.scene.now();
        let busy = self.show.advance(view, mine, moves, now);
        self.pending.extend_from_slice(self.show.events());
        busy
    }

    /// The lesson's hand as it is at one of its steps (`Show::teach`).
    pub fn teach(&mut self, view: &TableView, mine: &Mine, lit: &[banada_core::holdem::Card], fresh: (bool, bool), time: f64) {
        if fresh.0 {
            self.deal_anew();
        } else {
            self.settle = true;
            // New cards for the middle; the others lie there already.
            self.game += u64::from(fresh.1);
        }
        self.show.teach(view, mine, lit, fresh, time);
    }

    /// The hand's end stands on the table.
    pub fn said(&self) -> bool {
        self.show.stage() == Stage::Said && !self.show.busy()
    }

    /// "Skip ahead" was pressed in this hand.
    pub fn hurried(&self) -> bool {
        self.show.hurried()
    }

    /// The most a win's count may take: the site deals on by its own clock.
    pub fn count_within(&mut self, secs: f64) {
        self.show.within = Some(secs);
    }

    /// What each chair began the hand with (`Show::began_with`).
    pub fn began_with(&mut self, stacks: &[u32]) {
        self.show.began_with(stacks);
    }

    /// Mr. Walrus is given a tip: a chip of yours goes to him from the button.
    pub fn tipped(&mut self, places: &Places) {
        let c = places.tip().center();
        let from = Spot::Held(c.x.round() as i32, c.y.round() as i32);
        let to = Spot::Held(places.cx.round() as i32, (places.yb - places.pick(40.0, 26.0)).round() as i32);
        let width = |k: f32| Width::new(places.rack_d * k, places.rack_d * k);
        let chip = ft::Flight::new(5, from, to, self.scene.now()).widths(width(0.7), width(0.55)).ms(520.0).plain();
        self.scene.flights.fly(chip);
        self.scene.play(ft::Clip::Pleased);
    }

    pub fn no_tip(&mut self) {
        self.scene.refuse(Spot::Walrus, says::NO_TIP.to_owned());
    }

    /// What you have more (or less) than before the hand, once it is paid.
    pub fn net(&self) -> Option<i64> {
        self.show.net()
    }

    /// The list of hands is open: it takes Escape, and every key.
    pub fn list_open(&self) -> bool {
        self.list
    }

    pub fn ground(&self) -> egui::layers::ShapeIdx {
        self.ground
    }

    /// Where the card that painted shape `i` comes to lie.
    pub fn dealt_to(&self, i: usize) -> Option<Pos2> {
        self.dealt.iter().find(|(own, _)| (own.start.0..own.end.0).contains(&i)).map(|d| d.1)
    }

    /// The big number goes to your chips; its place is free once it is gone.
    fn number_home(&mut self, places: &Places) {
        self.clears = self.scene.now() + self.scene.number_leaves();
        let home = self.scene.poker_home(places);
        self.scene.home_count(home);
    }

    /// Is a win's number, or what is left of its fire, where the keys are?
    fn numbered(&self) -> bool {
        self.scene.number_up() || self.scene.now() < self.clears
    }

    /// `Scene::card`, and a note of what it painted.
    fn deal(&mut self, painter: &egui::Painter, places: &Places, id: impl Hash + Debug + Copy, rest: Rect, card: Card, dim: bool) {
        let from = painter.add(Shape::Noop);
        self.scene.card(painter, places, id, rest, Some(card), dim);
        self.dealt.push((from..painter.add(Shape::Noop), places.area(rest).center()));
    }

    /// `deal` for your own card `k`, which fans open and lights up on a big win.
    #[allow(clippy::too_many_arguments)]
    fn deal_mine(&mut self, painter: &egui::Painter, places: &Places, k: usize, id: impl Hash + Debug + Copy, rest: Rect, card: Card, dim: bool) {
        let from = painter.add(Shape::Noop);
        self.scene.hand_card(painter, places, MY_CARDS, k, id, rest, Some(card), dim, Cover::No);
        self.dealt.push((from..painter.add(Shape::Noop), places.area(rest).center()));
    }

    /// Paint the table into `places` (`Places::poker`) and say what was
    /// pressed.
    pub fn draw(&mut self, ui: &mut egui::Ui, places: &Places, input: &Input) -> Option<Pressed> {
        #[cfg(test)]
        self.faces.clear();
        self.dealt.clear();
        self.scene.look = input.card_look;
        rack::keys_off(ui.ctx(), self.list || input.covered || input.leaving);
        let behind = ui.interact(places.rect, Id::unique("poker-table-behind"), Sense::click());
        let mut pressed = None;
        let lobby = matches!(input.phase, Phase::Lobby(_));
        self.events(ui, places, input);

        ice::wall(ui.painter(), places);
        self.scene.walrus(ui.painter(), places);
        ice::table(ui.painter(), places);
        self.scene.box_look = shoe::Look::default();
        self.scene.shoe(ui.painter(), places);
        self.scene.dusk(ui.painter(), places);
        let rings = ui.painter().add(Shape::Noop);
        self.scene.auras.rings_under(rings);
        self.ground = ui.painter().add(Shape::Noop);
        let legal = your_turn(input, &self.show);
        // In the lesson only the big keys answer.
        let bets = legal.filter(|_| !input.lesson);
        self.show.asks = input.ask;
        self.stack(ui, places, input, bets);
        if !input.lesson {
            self.print(ui, places, input);
        }
        self.seats(ui, places, input);
        self.bets(ui, places, input);
        self.board(ui, places, input);
        self.pot(ui, places, input);
        self.ring(ui, places, input, bets);
        self.cards(ui, places, input);
        self.chatter(ui, places);
        self.in_for(ui, places, input, bets);
        if !input.lesson || !self.show.lit().is_empty() {
            self.holding(ui, places, input);
        }
        pressed = pressed.or(self.keys(ui, places, input, legal));
        self.words(ui, places, input);
        pressed = pressed.or(self.corner(ui, places, input, legal));
        // Chips on their way pass under its words, not over them.
        if self.list {
            self.headline(ui, places, input);
        }
        self.my_chips(ui, places, input);
        self.panels(ui, places, input);
        pressed = pressed.or(self.picker(ui, places, input));
        self.muck(ui, places);
        self.scene.finish(ui, places, &|n| crate::shell::games::thousands(u32::try_from(n).unwrap_or(u32::MAX)));
        if !self.list {
            self.headline(ui, places, input);
        }

        // Over with the hand, over with its number.
        if !matches!(input.phase, Phase::Hand) && self.scene.number_up() {
            self.number_home(places);
        }
        // Space, or a click on the bare table, ends a count at once, and then
        // brings the next hand.
        let over = !lobby && matches!(input.phase, Phase::Hand) && self.said() && !input.leaving && !self.list && !input.covered;
        let counts = self.scene.counting() && !input.leaving && !self.list && !input.covered;
        if pressed.is_none() && counts && (rack::typed(ui, Key::Space) || behind.clicked()) {
            self.count_now();
            ui.ctx().request_repaint();
        }
        if pressed.is_none() && !counts && over && (rack::typed(ui, Key::Space) || behind.clicked()) {
            pressed = Some(Pressed::Next);
        }
        if let Some(Pressed::Move(play)) = pressed {
            // What lies in your ring goes where the move says: what it takes
            // stays, the rest is yours again at once. A friends' table may
            // take a while to answer.
            let (laid, takes) = (self.raise.laid(), legal.map_or(0, |l| self.raise.takes(play, &l)));
            self.show.sending(laid.min(takes));
            if let Some(me) = self.seat_of_mine(input).filter(|_| laid > takes) {
                self.pending.push(Event { at: self.scene.now(), secs: 0.38, what: What::Fly { seat: me, amount: laid - takes, to_ring: false } });
            }
            self.raise = Raise::default();
            ui.ctx().request_repaint();
        }
        if pressed == Some(Pressed::Skip) {
            self.show.skip(self.scene.now());
            ui.ctx().request_repaint();
        }
        if self.scene.now() < self.clears {
            ui.ctx().request_repaint();
        }
        // The table's next step comes by itself.
        if let Some(at) = self.show.next_at() {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((at - self.scene.now()).max(0.0)));
        }
        pressed
    }

    /// What a big win's number reads, until it is gone.
    #[cfg(test)]
    pub fn number(&self) -> Option<u64> {
        self.scene.count_reads().filter(|r| r.1 > 0).map(|r| r.0)
    }

    /// How far your left card leans, how strongly it is lit, and the newest
    /// ring's age.
    #[cfg(test)]
    pub fn moment(&self) -> (f32, f32, Option<f32>) {
        let (lean, ring) = self.scene.moment(MY_CARDS, Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 140.0)));
        let lean = lean.unwrap_or_default();
        (lean.angle, lean.strength * lean.light, ring)
    }

    /// The shared cards as they lie, and all the chips in the pot and before
    /// the seats.
    #[cfg(test)]
    pub fn lies(&self) -> (&[banada_core::holdem::Card], u32) {
        (self.show.board(), self.show.pot() + (0..SEATS).map(|i| self.show.bet(i)).sum::<u32>())
    }

    /// Your chips in the ring that are not bet, on your turn.
    fn laid(&self, legal: Option<Legal>) -> u32 {
        legal.map_or(0, |_| self.raise.laid())
    }

    /// What Mr. Walrus has explained, and what he need not say again.
    pub fn heard(&self) -> u16 {
        self.show.heard
    }

    pub fn has_heard(&mut self, heard: u16) {
        self.show.heard |= heard;
    }
}
