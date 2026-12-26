//! A friends' game on the drawn table (`holdem::table`): what the site's
//! answer puts in each chair, and the keys that only this kind of game has.
//! It draws from the answer alone, so nothing hidden can be shown.

use std::time::Duration;

use banada_core::{
    holdem::{Answer, Ask, Kind, Mine, Phase, Shown, TableView, SEATS},
    table::REACT_EVERY_MS,
};
use banada_ui::decks::Look;

use super::{
    super::{
        super::{cards::REST, *},
        table as drawn,
    },
    face, mine_of, regular, said_of, Face, FriendsSide, EMOTES,
};
use crate::{
    games::economy::{holdem as money, pot},
    services::holdem::Problem,
    shell::{
        buddy::{lineup, tale},
        games::full_table::{labels, places::Places},
    },
};

/// A turn, and the winner's choice to show, as the clock counts them.
const TURN_MS: f32 = 20_000.0;
const CHOOSE_MS: f32 = 5_000.0;
/// The most a win's count takes: six seconds after a showdown the site deals on,
/// and by then the cards have been turned and the chips have gone in.
const WIN_SECS: f64 = 1.6;
const NAMES: [&str; 6] = [EMOTES[0].0, EMOTES[1].0, EMOTES[2].0, EMOTES[3].0, EMOTES[4].0, EMOTES[5].0];

/// What one of this game's keys does.
#[derive(Clone, Copy)]
enum Act {
    React,
    Mend,
    Back,
    Show(u8),
    Sit,
    Queue,
}

impl FriendsSide {
    /// The table, over all of the page. `covered`: the rules lie over it.
    pub(super) fn table(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], answer: &Answer, covered: bool, time: f64) -> Option<Nav> {
        let view = answer.table.as_ref()?;
        if self.on_table != Some(answer.game) {
            // From the lobby a new game is dealt card by card; one met on the
            // way in lies there as it is.
            if std::mem::take(&mut self.in_lobby) && view.hand == 1 && view.board.is_empty() && view.end.is_none() {
                self.table.deal_anew();
            } else {
                self.table = drawn::Table::default();
            }
            self.on_table = Some(answer.game);
            (self.reacting, self.leaving) = (false, false);
        }
        let mine = answer.mine.as_ref();
        self.table.count_within(WIN_SECS);
        self.table.has_heard(desk.igloo.get().poker.heard);
        let busy = self.table.advance(Some(view), mine, desk.moves, time);
        let heard = self.table.heard();
        if heard != desk.igloo.get().poker.heard {
            desk.igloo.update(|s| s.poker.heard = heard);
        }

        let me = mine_of(answer);
        let seat = me.map(|m| m.0);
        let faces: Vec<Option<Face>> = answer.chairs.iter().map(|c| (!c.key.is_empty() && !c.reserved).then(|| face(c, desk, friends))).collect();
        let chairs: [drawn::Chair; SEATS] = std::array::from_fn(|i| match faces.get(i).and_then(Option::as_ref) {
            Some(face) => drawn::Chair::Taken(Box::new(self.who(desk, friends, answer, Some(view), i, face))),
            None => drawn::Chair::Open,
        });

        let spot = seat.and_then(|i| view.seats.get(i));
        let away = me.is_some_and(|m| m.1.away) && !self.left;
        let my_turn = seat.is_some() && view.turn == seat && answer.phase == Phase::Acting;
        // Everyone folded to you: whether they see your cards is yours to say.
        let won_alone = spot.is_some_and(|s| !s.folded && !s.out)
            && view.seats.iter().filter(|s| !s.out && !s.folded).count() == 1
            && view.end.as_ref().is_some_and(|e| seat.and_then(|i| e.won.get(i)).is_some_and(|&n| n > 0));
        let choosing = answer.phase == Phase::Choosing && won_alone && !busy && !away && mine.is_some();
        if !my_turn {
            self.since = time;
        }
        // A click too many does nothing: not just as the turn comes, and not
        // while the last one is on its way.
        let ready = my_turn && !away && self.free() && time - self.since >= REST / 2.0;
        if my_turn && !ready {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let held = mine.map(|m| Mine { legal: m.legal.filter(|_| ready), ..m.clone() });

        let wait = self.reacted + REACT_EVERY_MS as f64 / 1000.0 - time;
        if wait > 0.0 {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(wait));
        }
        let problem = self.service.problem();
        let settings = matches!(problem, Some(Problem::SignedOut | Problem::NoCard));

        let mut keys = Vec::new();
        let mut key = |words: &'static str, enabled: bool, corner: bool, act: Act| keys.push((drawn::ModeKey { words, enabled, corner }, act));
        if me.is_some() {
            key("React", true, true, Act::React);
        }
        if problem.is_some() {
            key(if settings { "Open Settings" } else { "Try again" }, true, true, Act::Mend);
        }
        let free = self.free();
        if away {
            key("I\u{2019}m back", free, false, Act::Back);
        } else if choosing {
            key("Show left", free, false, Act::Show(Shown::FIRST));
            key("Show right", free, false, Act::Show(Shown::SECOND));
            key("Show both", free, false, Act::Show(Shown::FIRST | Shown::SECOND));
            key("Keep them", free, false, Act::Show(0));
        }
        let kind = answer.kind.unwrap_or(Kind::Chips);
        let can = answer.late && money::can_buy(desk.igloo.get(), kind) && free;
        if me.is_none() {
            if answer.late {
                key("Take a seat", can, false, Act::Sit);
            }
            key(if answer.queued { "Don\u{2019}t keep me a seat" } else { "Next game" }, free, false, Act::Queue);
        }
        let (keys, acts): (Vec<_>, Vec<_>) = keys.into_iter().unzip();

        let out = spot.is_some_and(|s| s.stack == 0 && !s.all_in);
        let note = match me {
            None => Some(watching_note(desk, answer, kind, can)),
            _ if answer.settling => Some("Game over. Saving the result.".to_owned()),
            _ if out => Some("You\u{2019}re out. Watch on: the places come at the end.".to_owned()),
            _ if mine.is_none() => Some("You\u{2019}re in from the next hand.".to_owned()),
            _ if answer.phase == Phase::Choosing => Some("Waiting to see whether the winner shows.".to_owned()),
            _ => None,
        };

        let mut walrus = walrus_says(answer, away, self.leaving);
        // Once a visit, while somebody else thinks, something about a friend's buddy.
        let places = Places::poker(ui.max_rect());
        let quiet = walrus.is_none() && !busy && answer.phase == Phase::Acting && view.turn.is_some() && view.turn != seat && labels::room_for_a_story(ui.painter(), &places);
        let aside = self.aside.line(quiet, time, || {
            let seated: Vec<_> = answer
                .chairs
                .iter()
                .filter(|c| !c.you)
                .filter_map(|c| friends.iter().find(|f| f.key == c.key))
                .map(|f| (f.card.buddy.species, drawn::says::clip(&f.card.name)))
                .collect();
            let mut memories = desk.settings.get().buddy.memories.clone();
            let line = tale::about_friends(&mut memories, &seated, desk.igloo.get().rank.is_master() && desk.igloo.get().envelope.is_some())?;
            desk.settings.update(|s| s.buddy.memories = memories);
            Some(line)
        });
        if let Some((line, left)) = aside {
            ui.ctx().request_repaint_after(left);
            walrus = Some(line.to_owned());
        }

        // The clock of a turn, or of the winner's choice.
        let winner = view.end.as_ref().and_then(|_| view.seats.iter().position(|s| !s.out && !s.folded));
        let timed = match answer.phase {
            _ if busy || answer.settling => None,
            Phase::Choosing => winner.map(|w| (w, CHOOSE_MS)),
            Phase::Acting => view.turn.map(|t| (t, TURN_MS)),
            _ => None,
        };
        let left = self.service.left_ms();
        let clock = timed.map(|(chair, whole)| drawn::Turn { chair, left: (left as f32 / whole).min(1.0), secs: left.div_ceil(1000) });

        let prizes = prizes(desk, answer, kind);
        let input = drawn::Input {
            phase: drawn::Phase::Hand,
            view: Some(view),
            mine: held.as_ref(),
            chairs: &chairs,
            me: seat,
            clock,
            keys: &keys,
            trouble: problem.map(|p| (trouble_short(p), super::trouble_words(p))),
            walrus: walrus.as_deref(),
            leaving: self.leaving,
            leave_costs: "your seat plays on by itself",
            note: note.as_deref(),
            picker: (self.reacting && me.is_some()).then_some((&NAMES[..], wait <= 0.0)),
            ask: false,
            skip: true,
            show_cards: false,
            prizes: Some(&prizes),
            log: &[],
            tip: None,
            covered,
            card_look: desk.card_look(),
            lesson: false,
        };
        let pressed = self.table.draw(ui, &places, &input);
        let mut nav = None;
        let mut ask = None;
        match pressed {
            Some(drawn::Pressed::Move(play)) => ask = Some(Ask::Move { game: answer.game, hand: view.hand, step: view.step, play }),
            Some(drawn::Pressed::Mode(i)) => match acts.get(i) {
                Some(Act::React) => self.reacting = !self.reacting,
                Some(Act::Mend) if settings => nav = Some(Nav::Go(Page::Settings)),
                Some(Act::Mend) => self.service.retry(),
                Some(Act::Back) => ask = Some(Ask::Back),
                Some(&Act::Show(cards)) => ask = Some(Ask::Show { game: answer.game, hand: view.hand, cards }),
                Some(Act::Sit) => self.sit(desk, answer.game, kind),
                Some(Act::Queue) => ask = Some(Ask::Queue { on: !answer.queued }),
                None => {}
            },
            Some(drawn::Pressed::Pick(i)) => {
                if let Some(&(_, what)) = EMOTES.get(i) {
                    ask = Some(Ask::React { what });
                    (self.reacted, self.reacting) = (time, false);
                }
            }
            Some(drawn::Pressed::ShutPicker) => self.reacting = false,
            Some(drawn::Pressed::Stay) => self.leaving = false,
            // Leaving the page is what tells the site.
            Some(drawn::Pressed::Leave) => (self.leaving, nav) = (false, Some(Nav::Go(Page::GameNight))),
            _ => {}
        }
        if let Some(ask) = ask {
            self.send(ui, ask);
        }
        if pressed.is_some() {
            ui.ctx().request_repaint();
        }
        nav
    }

    /// Who is in chair `i`, as the drawn table takes it.
    pub(in super::super) fn who(&self, desk: &Desk, friends: &[Friend], answer: &Answer, view: Option<&TableView>, i: usize, face: &Face) -> drawn::Who {
        let chair = &answer.chairs[i];
        let since = self.seats[i];
        let friend = friends.iter().find(|f| f.key == chair.key && !chair.you);
        let mut look = face.look;
        if let Some(look) = look.as_mut().filter(|_| face.stands_in) {
            look.hat = None;
        }
        let out = view.and_then(|v| v.seats.get(i)).is_some_and(|s| s.out && s.stack == 0 && !s.all_in);
        drawn::Who {
            name: face.name.clone(),
            card: friend.map(|f| (f.key.clone(), lineup::owner(f).to_owned())),
            look,
            standing: friend.and_then(|f| f.card.shown(f.standing)).map(|s| crate::shell::games::levels::words(&s)),
            // A friend's own deck; the buddies who are nobody's play with the
            // plain cards.
            cards: (!chair.you).then(|| friend.map_or_else(|| Look { deck: None, court: None, camo: None, ..desk.card_look() }, |f| their_look(&f.card, desk.card_look()))),
            away: chair.away,
            note: (face.stands_in && !chair.away && regular(&chair.key).is_none()).then_some("Plays for its owner"),
            gesture: since.tell,
            reaction: since.said,
            said: since.said.map(|(what, at)| (said_of(what).to_owned(), at)),
            placed: out.then_some(0),
            under: None,
            tusk: answer.tusk.as_deref() == Some(chair.key.as_str()),
        }
    }
}

/// Mr. Walrus's own words where the table's would not do.
fn walrus_says(answer: &Answer, away: bool, leaving: bool) -> Option<String> {
    let words = match answer.phase {
        _ if leaving => "Leave? Your seat plays by itself.",
        _ if answer.settling => "That\u{2019}s the game. Well played, all.",
        _ if away => "You\u{2019}re away, so your seat plays by itself.",
        Phase::Choosing => "All folded. To show, or not to show.",
        Phase::Dealing => "No more bets. Cards up.",
        _ => return None,
    };
    Some(words.to_owned())
}

/// What a game pays, in the print.
pub(in super::super) fn prizes(desk: &Desk, answer: &Answer, kind: Kind) -> String {
    let Kind::Shells(chips) = kind else { return "The Walrus pays".to_owned() };
    let players = answer.chairs.iter().filter(|c| !c.key.is_empty() && c.real).count();
    match () {
        _ if pot::terms(desk.igloo.get(), chips).1 => "For the trophy".to_owned(),
        _ if players >= 4 => "1st 65%, 2nd 35%".to_owned(),
        _ => "Winner takes all".to_owned(),
    }
}

/// Where your chips would lie while you watch: what a seat takes.
fn watching_note(desk: &Desk, answer: &Answer, kind: Kind, can: bool) -> String {
    let price = || pot::price(desk.igloo.get(), money::stake(kind));
    match () {
        _ if answer.queued => "You\u{2019}re watching. A seat is kept for you in the next game.".to_owned(),
        _ if answer.late && !can && desk.igloo.get().shells < price() => format!("It\u{2019}s early enough to join, but a seat is {} shells.", price().words()),
        _ if answer.late => match money::stake(kind) {
            0 => "It\u{2019}s early enough to join: a free seat with 1,000 chips.".to_owned(),
            n => {
                let (unit, free) = pot::terms(desk.igloo.get(), n);
                if free {
                    format!("It\u{2019}s early enough to join. {}", pot::TROPHY)
                } else {
                    let players = answer.chairs.iter().filter(|c| !c.key.is_empty() && c.real).count() + 1;
                    format!("It\u{2019}s early enough to join: {} for 1,000 chips. {}", pot::bet_words(n, unit, free), pot::win_words(desk.igloo.get(), n, unit, free, players, false))
                }
            }
        },
        _ if answer.chairs.iter().all(|c| !c.key.is_empty() && c.real) => "All six seats are taken. You can watch.".to_owned(),
        _ => "A game is on. You can watch.".to_owned(),
    }
}

pub(in super::super) fn trouble_short(problem: Problem) -> &'static str {
    match problem {
        Problem::SignedOut => "Signed out",
        Problem::NotLetIn => "Not let in yet",
        Problem::NoCard => "No seat for your buddy",
        Problem::SiteOff => "The server is off",
        Problem::TooOld => "The server is too old",
        Problem::TooMany => "Too many tries",
        Problem::Trouble => "Server trouble",
    }
}
