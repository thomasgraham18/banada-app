//! The friends' table between games, drawn on the table itself: who is seated
//! and what for, the month's wins and who holds the Lucky Tusk; how the last
//! game ended; and what is wrong where there is no table to be had.

use banada_core::{
    holdem::{Answer, Ask, GameEnd, Kind, Placed, SEATS, START},
    shells::Shells,
};

use super::{
    super::*,
    friends::{face, mine_of, name_of, prizes, trouble_short, trouble_words, Face, FriendsSide},
    table as drawn,
};
use crate::{
    games::economy::{
        holdem as money,
        pot::{self, Sum},
        stake_time,
    },
    services::holdem::Problem,
    shell::{buddy, games::full_table::places::Places},
};

pub(super) fn ordinal(n: usize) -> &'static str {
    ["1st", "2nd", "3rd", "4th", "5th", "6th"].get(n.wrapping_sub(1)).copied().unwrap_or("last")
}

/// The player's own terms for a seat of `chips`: those of the seat this PC
/// holds, else what one bought now would have.
fn terms(save: &IglooSave, chips: u32) -> (Shells, bool) {
    money::held(save).filter(|h| h.chips == chips).map_or_else(|| pot::terms(save, chips), |h| (h.unit, h.free))
}

fn kind_line(save: &IglooSave, kind: Kind) -> String {
    match kind {
        Kind::Chips => "Chips game: free, the Walrus pays".to_owned(),
        Kind::Shells(n) => {
            let (unit, free) = terms(save, n);
            format!("Shell game: you bet {}", if free { "nothing, it's for the trophy".to_owned() } else { pot::bet_words(n, unit, free) })
        }
    }
}

/// Why a seat at this game can't be bought right now.
fn why_not(save: &IglooSave, kind: Kind) -> Option<String> {
    let stake = money::stake(kind);
    if money::can_buy(save, kind) || money::held(save).is_some() {
        return None;
    }
    Some(if save.poker.hold.is_some() {
        "A buy-in of yours is in a game in the game room. One at a time.".to_owned()
    } else if save.shells < pot::price(save, stake) {
        format!("A seat is {} shells.", pot::price(save, stake).words())
    } else {
        format!("The Walrus's help can't buy a seat: you'd need {}.", (pot::price(save, stake) + save.helped).words())
    })
}

/// What one of the lobby's own keys does.
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Kind(Kind),
    Leave,
    Settings,
    Again,
}

/// What can be played for: its words, whether a seat can be had, and which.
fn kinds(save: &IglooSave) -> Vec<(String, bool, Act)> {
    let chips = ("Chips".to_owned(), true, Act::Kind(Kind::Chips));
    let bets = money::BUY_INS.into_iter().map(|n| {
        let kind = Kind::Shells(n);
        let words = if pot::terms(save, n).1 { stake_time(n).1.trim_start_matches("a ").trim_start_matches("an ").replace("day's work", "workday") } else { format!("Bet {}", pot::price(save, n).short()) };
        (words, money::can_buy(save, kind), Act::Kind(kind))
    });
    std::iter::once(chips).chain(bets).collect()
}

/// The title where there is no table.
fn no_seat(problem: Problem) -> &'static str {
    match problem {
        Problem::SignedOut | Problem::NotLetIn | Problem::NoCard => "No seat yet",
        _ => "No table just now",
    }
}

/// What to press where something is wrong.
fn mend(problem: Problem) -> (&'static str, Act) {
    match problem {
        Problem::SignedOut | Problem::NoCard => ("Open Settings", Act::Settings),
        _ => ("Try again", Act::Again),
    }
}

/// This month's winners, and whoever holds the tusk if they aren't among them.
fn wins(desk: &Desk, friends: &[Friend], answer: &Answer) -> Vec<drawn::Winner> {
    let holds = |key: &str| answer.tusk.as_deref() == Some(key);
    let name = |key: &str| name_of(key, desk, friends).name;
    let me = buddy::key(desk.settings.get());
    let card = |key: &str| if key == me { Some(String::new()) } else { friends.iter().any(|f| f.key == key).then(|| key.to_owned()) };
    let row = |(key, wins): &(String, u32)| drawn::Winner { name: name(key), score: format!("{wins} {}", if *wins == 1 { "win" } else { "wins" }), tusk: holds(key), card: card(key) };
    let mut all: Vec<_> = answer.board.iter().map(row).collect();
    if let Some(key) = answer.tusk.as_ref().filter(|_| all.iter().all(|r| !r.tusk)) {
        all.insert(0, drawn::Winner { name: name(key), score: "Lucky Tusk".to_owned(), tusk: true, card: card(key) });
    }
    all
}

impl FriendsSide {
    /// No table to be had: `problem`, or it is still being looked for.
    pub(super) fn no_table(&mut self, ui: &mut egui::Ui, desk: &mut Desk, problem: Option<Problem>, covered: bool, time: f64) -> Option<Nav> {
        let fix = problem.map(mend);
        let lobby = match problem {
            Some(p) => drawn::Lobby { title: no_seat(p), about: (trouble_words(p), "Solo works as always."), other: fix.map(|f| f.0), ..Default::default() },
            None => drawn::Lobby { title: "Looking for the table", about: ("One moment.", ""), ..Default::default() },
        };
        let chairs = std::array::from_fn(|_| drawn::Chair::Open);
        let pressed = self.empty_table(ui, desk, drawn::Phase::Lobby(lobby), &chairs, Some(0), &[], None, None, None, covered, time);
        match pressed {
            Some(drawn::Pressed::Other) => self.act(ui, fix?.1),
            _ => None,
        }
    }

    /// Before a game: who is there, and what it is for.
    pub(super) fn lobby(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], answer: &Answer, covered: bool, time: f64) -> Option<Nav> {
        let me = mine_of(answer).map(|m| m.0);
        let kept = answer.chairs.iter().position(|c| c.you && c.reserved);
        let seated = answer.chairs.iter().filter(|c| !c.key.is_empty() && !c.reserved).count();
        let save = desk.igloo.get();
        if !money::can_buy(save, self.choice) && save.poker.hold.is_none() {
            self.choice = Kind::Chips;
        }
        // The first to sit picks.
        let picks = answer.kind.is_none() && me.is_none();
        let kind = answer.kind.unwrap_or(self.choice);
        let kinds = if picks { kinds(save) } else { Vec::new() };
        let choices: Vec<(&str, bool)> = kinds.iter().map(|k| (k.0.as_str(), k.1)).collect();
        let secs = self.service.left_ms().div_ceil(1000);
        let title = match () {
            _ if answer.settling => "Saving the last game".to_owned(),
            _ if secs > 0 && seated >= 2 => format!("Deals in {secs} {}", if secs == 1 { "second" } else { "seconds" }),
            _ if me.is_some() => "Waiting for one more friend".to_owned(),
            _ if kept.is_some() => "A seat is kept for you".to_owned(),
            _ if picks => "What are we playing for?".to_owned(),
            _ if seated == SEATS => "All six seats are taken".to_owned(),
            _ => "There\u{2019}s a seat for you".to_owned(),
        };
        let line = kind_line(save, kind);
        let no = why_not(save, kind).filter(|_| me.is_none());
        let more = match (no, kind) {
            (Some(no), _) => no,
            (None, Kind::Chips) => String::new(),
            (None, Kind::Shells(n)) => {
                let (unit, free) = terms(save, n);
                // Counting the player's own seat.
                let paid = (seated + usize::from(me.is_none())).min(SEATS);
                if free { "Too little of today's winnings limit is left.".to_owned() } else { pot::limit_words(save, n, unit, paid, paid == SEATS).unwrap_or_default() }
            }
        };
        let price = match kind {
            Kind::Shells(n) if me.is_none() && !terms(save, n).1 => format!("{} shells", pot::price(save, n).short()),
            _ => String::new(),
        };
        let can_sit = self.free() && money::can_buy(save, kind) && seated < SEATS && !answer.settling;
        let go = match me {
            None => drawn::Go { words: "Take a seat", under: &price, space: price.is_empty() && seated < SEATS, enabled: can_sit },
            Some(_) => drawn::Go { words: "Deal", under: "", space: true, enabled: seated >= 2 && self.free() && !answer.settling },
        };
        let wins = wins(desk, friends, answer);
        let lobby = drawn::Lobby {
            title: &title,
            about: (&line, &more),
            choices: &choices,
            chosen: kinds.iter().position(|k| k.2 == Act::Kind(kind)).unwrap_or(0),
            other: me.map(|_| "Leave seat"),
            go: Some(go),
            stacks: START,
            wins: &wins,
        };
        let chairs: [drawn::Chair; SEATS] = std::array::from_fn(|i| match answer.chairs.get(i).filter(|c| !c.key.is_empty()) {
            Some(chair) => {
                let mut who = self.who(desk, friends, answer, None, i, &face(chair, desk, friends));
                if chair.reserved {
                    (who.away, who.under) = (true, Some("Kept".to_owned()));
                }
                drawn::Chair::Taken(Box::new(who))
            }
            None => drawn::Chair::Open,
        });
        // The seat that would be yours is the one before you.
        let open = || answer.chairs.iter().position(|c| c.key.is_empty());
        let mine = me.or(kept).or_else(open);
        let walrus = match () {
            _ if answer.settling => "That\u{2019}s the game. Well played, all.",
            _ if me.is_some() && seated >= 2 => "Say when, and I\u{2019}ll deal.",
            _ if me.is_some() => "One more, and I\u{2019}ll deal.",
            _ if seated == SEATS => "Every chair is taken. Do stay and watch.",
            _ if picks => "The first to sit picks what you play for.",
            _ => drawn::says::WELCOME,
        };
        // The line says it already for a chips game.
        let prizes = (kind != Kind::Chips).then(|| prizes(desk, answer, kind));
        let problem = self.service.problem();
        let fix = problem.map(mend);
        let keys: Vec<_> = fix.iter().map(|f| drawn::ModeKey { words: f.0, enabled: true, corner: true }).collect();
        let pressed = self.empty_table(ui, desk, drawn::Phase::Lobby(lobby), &chairs, mine, &keys, problem, Some(walrus), prizes.as_deref(), covered, time);
        match pressed? {
            drawn::Pressed::Choice(k) => return self.act(ui, kinds.get(k)?.2),
            drawn::Pressed::Other => return self.act(ui, Act::Leave),
            drawn::Pressed::Mode(_) => return self.act(ui, fix?.1),
            drawn::Pressed::Go if me.is_some() => self.send(ui, Ask::Deal { game: answer.game }),
            drawn::Pressed::Go => self.sit(desk, answer.game, kind),
            _ => {}
        }
        ui.ctx().request_repaint();
        None
    }

    /// How the last game ended, with everybody still in their chairs.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn result(&mut self, ui: &mut egui::Ui, desk: &mut Desk, friends: &[Friend], answer: &Answer, end: &GameEnd, covered: bool, time: f64) -> Option<Nav> {
        let key = buddy::key(desk.settings.get());
        let (title, sub) = outcome(end, &key, self.paid.filter(|p| p.0 == end.game).map(|p| p.1));
        let won = end.places.iter().any(|p| p.key == key && p.place == 1);
        let head = drawn::says::Head { title, sub, tone: if won { drawn::says::Tone::Win } else { drawn::says::Tone::Calm } };
        let mut chairs: [drawn::Chair; SEATS] = std::array::from_fn(|_| drawn::Chair::Open);
        let mut late = Vec::new();
        let mut me = None;
        for place in &end.places {
            match self.sat.iter().position(|k| *k == place.key).filter(|&i| chairs[i].who().is_none()) {
                Some(i) => {
                    chairs[i] = self.placed(desk, friends, answer, end, place);
                    me = me.or((place.key == key).then_some(i));
                }
                None => late.push(place),
            }
        }
        for place in late {
            if let Some(i) = chairs.iter().position(|c| c.who().is_none()) {
                chairs[i] = self.placed(desk, friends, answer, end, place);
                me = me.or((place.key == key).then_some(i));
            }
        }
        for chair in chairs.iter_mut().filter(|c| c.who().is_none()) {
            *chair = drawn::Chair::Empty;
        }
        let tusk = tusk_line(desk, friends, answer, end);
        let keys = [drawn::ModeKey { words: "Copy result", enabled: true, corner: true }];
        let pressed = self.empty_table(ui, desk, drawn::Phase::Over { head, go: "Next game" }, &chairs, me, &keys, None, tusk.as_deref(), None, covered, time);
        match pressed? {
            drawn::Pressed::Go => self.seen = end.game,
            drawn::Pressed::Mode(_) => {
                let mine = desk.settings.get().account.as_ref().map_or("A friend", |a| a.name.as_str());
                let places: Vec<String> = end
                    .places
                    .iter()
                    .map(|p| {
                        let name = if p.key == key { mine.to_owned() } else { name_of(&p.key, desk, friends).name };
                        format!("{} {name}", ordinal(usize::from(p.place)))
                    })
                    .collect();
                ui.ctx().copy_text(format!("Igloo Hold'em in Banada: {}.", places.join(", ")));
            }
            _ => {}
        }
        ui.ctx().request_repaint();
        None
    }

    /// Somebody in the chair they finished in.
    fn placed(&self, desk: &Desk, friends: &[Friend], answer: &Answer, end: &GameEnd, place: &Placed) -> drawn::Chair {
        let Face { name, look, .. } = name_of(&place.key, desk, friends);
        let look = look.unwrap_or_else(|| Dressed::plain(banada_core::buddy::Buddy::of(&place.key)));
        // Only a chips game's pay is in shells.
        let pay = if place.pay > 0 && end.kind == Some(Kind::Chips) { format!(", +{}", Shells::from(place.pay).short()) } else { String::new() };
        drawn::Chair::Taken(Box::new(drawn::Who {
            name,
            look: Some(look),
            under: Some(format!("{}{pay}", ordinal(usize::from(place.place)))),
            // The winner stands in the light.
            placed: (place.place > 1).then_some(u32::from(place.place)),
            tusk: answer.tusk.as_deref() == Some(place.key.as_str()),
            ..Default::default()
        }))
    }

    fn act(&mut self, ui: &egui::Ui, act: Act) -> Option<Nav> {
        ui.ctx().request_repaint();
        match act {
            Act::Kind(kind) => self.choice = kind,
            Act::Leave => self.send(ui, Ask::Leave),
            Act::Settings => return Some(Nav::Go(Page::Settings)),
            Act::Again => self.service.retry(),
        }
        None
    }

    /// The table with no game on it.
    #[allow(clippy::too_many_arguments)]
    fn empty_table(&mut self, ui: &mut egui::Ui, desk: &Desk, phase: drawn::Phase, chairs: &[drawn::Chair; SEATS], me: Option<usize>, keys: &[drawn::ModeKey], problem: Option<Problem>, walrus: Option<&str>, prizes: Option<&str>, covered: bool, time: f64) -> Option<drawn::Pressed> {
        self.table.advance(None, None, desk.moves, time);
        let places = Places::poker(ui.max_rect());
        let input = drawn::Input {
            phase,
            view: None,
            mine: None,
            chairs,
            me,
            clock: None,
            keys,
            trouble: problem.map(|p| (trouble_short(p), trouble_words(p))),
            walrus,
            leaving: false,
            leave_costs: "",
            note: None,
            picker: None,
            ask: false,
            skip: false,
            show_cards: false,
            prizes,
            log: &[],
            tip: None,
            covered,
            card_look: desk.card_look(),
            lesson: false,
        };
        self.table.draw(ui, &places, &input)
    }
}

/// Where the Lucky Tusk is after `end`: it goes to whoever won a game with
/// three or more friends.
fn tusk_line(desk: &Desk, friends: &[Friend], answer: &Answer, end: &GameEnd) -> Option<String> {
    let holder = answer.tusk.as_ref()?;
    let real = end.places.iter().filter(|p| p.real).count();
    let won = end.places.first().is_some_and(|p| &p.key == holder) && real >= 3;
    let name = name_of(holder, desk, friends).name;
    Some(match (won, name == "You") {
        (true, true) => "The Lucky Tusk comes to you.".to_owned(),
        (true, false) => format!("The Lucky Tusk goes to {name}."),
        (false, true) => "You still hold the Lucky Tusk.".to_owned(),
        (false, false) => format!("{name} still holds the Lucky Tusk."),
    })
}

/// What the end of a game came to for the player.
fn outcome(end: &GameEnd, me: &str, sum: Option<Sum>) -> (String, String) {
    let mine = end.places.iter().find(|p| p.key == me);
    let title = match mine {
        Some(p) if p.place == 1 => "You win!".to_owned(),
        Some(p) => format!("You came {}", ordinal(usize::from(p.place))),
        None => "Game over".to_owned(),
    };
    let line = match (end.kind, mine) {
        // In the player's own shells: the site's sums are in chips.
        (Some(Kind::Shells(_)), _) => sum.map_or_else(|| "Well played, all.".to_owned(), |s| pot::came_to(&s)),
        (_, Some(p)) if p.pay > 0 => format!("The Walrus slides you {} shells.", Shells::from(p.pay).words()),
        (_, Some(_)) => "No shells from the Walrus this time.".to_owned(),
        _ => "Well played, all.".to_owned(),
    };
    (title, line)
}
