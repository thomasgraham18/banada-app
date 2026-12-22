//! Playing for shells at the shared table (`banada_core::pot`): buying a
//! seat, hearing what the pot came to, and the words for it. The shells
//! themselves are `games::economy::pot`'s: a seat's are held, and saved,
//! before the site hears of it.

use std::{collections::BTreeMap, time::Duration};

use banada_core::{
    pot::{self, Buy, Due, Pot, Shells, BUY_INS, MOST_SEATS},
    rooms::{Answer, Ask, GameKind, RoomView},
};
use banada_ui::{self as kit, format::thousands, space, text};
use eframe::egui::{self, RichText};
use serde_json::Value;

use super::{kind_of, now_ms, GameRoom};
use crate::{
    games::{
        blackjack::fresh_seed,
        economy::pot::{self as money, Whose},
        save::{Igloo, IglooSave},
    },
    services::notify::{Level, Notifications},
};

/// A site that sleeps on it: what is held comes back only after this many
/// tries in vain (and a day of silence).
pub(super) const TRIES: usize = 3;

#[derive(Default)]
pub(super) struct Pots {
    /// An open or a sit that waits for the save before the site hears of it.
    pub(super) pending: Option<Ask>,
    /// Tickets to say `got` for, once the shells are on disk.
    pub(super) tell: Vec<u64>,
    /// The buy-in picked for each game's next table; 0 for fun.
    picked: BTreeMap<u64, Shells>,
    /// The started pot table whose leaving was asked about.
    pub(super) leaving: Option<u64>,
    /// The pot game last known to be on.
    pub(super) started: Option<u64>,
    /// What the pot games counted here came to, by room.
    ends: BTreeMap<u64, Due>,
}

/// Shells, for people.
pub(super) fn amount(n: Shells) -> String {
    format!("{} shells", thousands(n))
}

fn now_secs() -> u64 {
    now_ms() / 1000
}

fn buy_of(ask: &Ask) -> Option<Buy> {
    match ask {
        Ask::Open { pot, .. } | Ask::Sit { pot, .. } => *pot,
        _ => None,
    }
}

/// What a finished pot game did to the player's purse.
pub(super) fn came_to(due: &Due) -> String {
    match () {
        _ if due.pay > due.stake => format!("You won {}.", amount(due.pay - due.stake)),
        _ if due.pay < due.stake => format!("You lost {}.", amount(due.stake - due.pay)),
        _ => format!("Your {} are back.", amount(due.stake)),
    }
}

/// What everyone paid and what is in the pot.
pub(super) fn pot_line(room: &RoomView, stake: Shells) -> String {
    let pot = stake.saturating_mul(room.seats.len() as Shells);
    format!("{} each, {} in the pot", amount(stake), thousands(pot))
}

/// How the pot is shared, in one line: in shells once nobody else can come.
fn shares_line(room: &RoomView, stake: Shells, kind: &GameKind) -> String {
    let paid = room.seats.len().min(MOST_SEATS);
    let all_in = room.started || paid >= kind.max.min(MOST_SEATS);
    let shares = pot::shares(stake, paid.max(2));
    match (paid >= 4, all_in) {
        (false, false) => "Winner takes all.".to_owned(),
        (false, true) => format!("Winner takes all: {}.", amount(shares[0])),
        (true, false) => "First gets 65%, second 35%.".to_owned(),
        (true, true) => format!("First gets {}, second {}.", amount(shares[0]), amount(shares[1])),
    }
}

/// Why `stake` can't be put down from this purse now.
fn why_not(save: &IglooSave, stake: Shells) -> Option<String> {
    if stake == 0 || money::can_pay(save, stake) {
        return None;
    }
    Some(if save.poker.hold.is_some() {
        "A buy-in of yours is already in a game. One at a time.".to_owned()
    } else if save.shells < stake {
        format!("You need {}.", amount(stake))
    } else {
        format!("The Walrus's help can't buy a seat: you'd need {}.", amount(stake.saturating_add(save.helped)))
    })
}

pub(super) fn note(ui: &mut egui::Ui, words: &str) {
    ui.label(RichText::new(words).font(text(13.0)).color(kit::pal::muted()));
}

impl GameRoom {
    /// Nothing is on its way, so shells may be put down.
    pub(super) fn free(&self) -> bool {
        self.pots.pending.is_none() && self.service.as_ref().is_some_and(|s| !s.posting())
    }

    /// Why a seat for `stake` can't be bought now.
    pub(super) fn off(&self, save: &IglooSave, stake: Shells) -> Option<String> {
        let takes = self.service.as_ref().and_then(|s| s.answer()).is_some_and(|a| a.pot.is_some());
        if stake > 0 && !takes {
            return Some("The server can't take buy-ins just now.".to_owned());
        }
        why_not(save, stake)
    }

    /// Hold a seat's shells and save; `poll` sends the ask.
    fn buy_in(&mut self, igloo: &mut Igloo, game: u64, stake: Shells, ask: impl FnOnce(Buy) -> Ask) -> bool {
        let ticket = fresh_seed().max(1);
        if !self.free() || !BUY_INS.contains(&stake) || self.off(igloo.get(), stake).is_some() || !igloo.update(|i| money::buy(i, Whose::Room, ticket, game, stake, now_secs())) {
            return false;
        }
        self.pots.pending = Some(ask(Buy { stake, ticket }));
        true
    }

    /// Open a table of `kind`, for `stake` (0: for fun).
    pub(super) fn open_table(&mut self, igloo: &mut Igloo, kind: &GameKind, stake: Shells, options: Value) {
        let game = kind.game;
        // Over days there is no turn limit: never for shells (`list` says so).
        if stake > 0 && kind.by_post(&options) {
            return;
        }
        let open = |pot| Ask::Open { game, invite: Vec::new(), options, pot };
        let asked = match stake {
            0 if kind.pot != Pot::Only => {
                self.send(open(None));
                true
            }
            _ if kind.pot == Pot::Never => false,
            stake => self.buy_in(igloo, 0, stake, |buy| open(Some(buy))),
        };
        if asked {
            self.wanted = Some(game);
        }
    }

    /// Sit down at `room`, paying its buy-in if it has one.
    pub(super) fn sit(&mut self, igloo: &mut Igloo, room: &RoomView) {
        let id = room.id;
        match room.stake {
            None => self.send(Ask::Sit { room: id, pot: None }),
            Some(stake) => {
                self.buy_in(igloo, id, stake, |buy| Ask::Sit { room: id, pot: Some(buy) });
            }
        }
    }

    /// Settle what the site's answer says about the pots.
    pub(super) fn settle_pots(&mut self, answer: &Answer, sure: bool, igloo: &mut Igloo, notes: &mut Notifications) {
        let Some(state) = &answer.pot else { return };
        let heard = igloo.update(|i| money::settle(i, Whose::Room, 0, &state.owed, &state.tickets, sure, now_secs()));
        for due in state.owed.iter().filter(|d| heard.counted.contains(&d.ticket)) {
            self.pots.ends.insert(due.room, due.clone());
            // Said over the game's own screen if that is what is looked at.
            let watched = self.on_screen && self.at.as_ref().is_some_and(|a| a.0 == due.room) && answer.rooms.iter().any(|r| r.id == due.room && r.over);
            if !watched {
                let body = kind_of(due.game).map_or_else(|| "From a game in the game room.".to_owned(), |k| format!("From your game of {}.", k.name));
                notes.push(Level::Info, came_to(due), body);
            }
        }
        if heard.back > 0 {
            notes.push(Level::Info, format!("Your {} are back", amount(heard.back)), "You have no seat at that table, so the buy-in came back.");
        }
        self.pots.tell.extend(heard.got);
    }

    /// A day without a word from the site, or without a way to ask it: what
    /// is held for a room comes back.
    pub(super) fn give_up_pot(&mut self, signed_in: bool, igloo: &mut Igloo, notes: &mut Notifications) {
        if self.pots.pending.is_some() || money::held(igloo.get(), Whose::Room).is_none() {
            return;
        }
        // Signed out there is nothing to try.
        let unheard = !signed_in
            || self.service.as_ref().is_some_and(|s| !s.posting() && (s.failures() >= TRIES || s.answer().is_some_and(|a| a.pot.is_none())));
        if !unheard {
            return;
        }
        let back = igloo.update(|i| money::give_up(i, Whose::Room, now_secs()));
        if back > 0 {
            notes.push(Level::Info, "Your buy-in in the game room is back", format!("The server didn't answer for a day, so your {} came back.", amount(back)));
        }
    }

    /// Send what waits for the save: a buy-in, and `got`.
    pub(super) fn send_pots(&mut self, ctx: &egui::Context, igloo: &mut Igloo, notes: &mut Notifications) {
        if self.pots.pending.is_some() {
            if !igloo.settled() {
                ctx.request_repaint_after(Duration::from_millis(10));
            } else if let Some(ask) = self.pots.pending.take() {
                let ticket = buy_of(&ask).map_or(0, |b| b.ticket);
                // A wipe may have taken the hold meanwhile: then nothing goes.
                if igloo.get().poker.hold.is_some_and(|h| h.ticket == ticket) {
                    if igloo.on_disk() {
                        self.send(ask);
                    } else {
                        // Not on disk, so not at the table either.
                        igloo.update(|i| money::undo(i, ticket));
                        self.wanted = None;
                        notes.push(Level::Error, "Couldn't take the seat", "Banada couldn't save first, so nothing was paid. Is the disk full?");
                    }
                }
            }
        }
        if !self.pots.tell.is_empty() && igloo.kept() {
            for ticket in std::mem::take(&mut self.pots.tell) {
                self.send(Ask::PotGot { ticket });
            }
        }
    }

    /// "For fun / 25 / 50 / 100" for a game that may be played for a pot.
    /// Returns the one picked, 0 for fun.
    pub(super) fn buy_ins(&mut self, ui: &mut egui::Ui, save: &IglooSave, kind: &GameKind) -> Shells {
        if kind.pot == Pot::Never {
            return 0;
        }
        let choices: Vec<Shells> = (kind.pot == Pot::May).then_some(0).into_iter().chain(BUY_INS).collect();
        let picked = self.pots.picked.get(&(kind.game as u64)).copied().unwrap_or(choices[0]);
        let labels: Vec<String> = choices.iter().map(|&n| if n == 0 { "For fun".to_owned() } else { thousands(n) }).collect();
        let why: Vec<Option<String>> = choices.iter().map(|&n| self.off(save, n)).collect();
        let items: Vec<kit::MenuItem> = labels
            .iter()
            .zip(&why)
            .map(|(label, why)| kit::MenuItem { label, color: kit::accent(), enabled: why.is_none(), hint: why.clone() })
            .collect();
        let chosen = choices.iter().position(|&n| n == picked).unwrap_or(0);
        let clicked = ui.push_id(("buy-ins", kind.game as u64), |ui| kit::menu(ui, &items, chosen, 0)).inner;
        if let Some(i) = clicked {
            self.pots.picked.insert(kind.game as u64, choices[i]);
            ui.ctx().request_repaint();
        }
        if let Some(why) = why.iter().flatten().next() {
            note(ui, why);
        }
        clicked.map_or(picked, |i| choices[i])
    }

    /// The top row of a pot table: leaving a game that began costs the
    /// buy-in, so it is asked twice. True: leave now.
    pub(super) fn leave_pot(&mut self, ui: &mut egui::Ui, id: u64, stake: Shells) -> bool {
        if self.pots.leaving != Some(id) {
            if kit::secondary_button(ui, "Give up my seat", true) {
                self.pots.leaving = Some(id);
                ui.ctx().request_repaint();
            }
            return false;
        }
        let leave = kit::secondary_button(ui, &format!("Leave and lose your {}?", amount(stake)), true);
        if kit::secondary_button(ui, "Stay", true) || leave {
            self.pots.leaving = None;
            ui.ctx().request_repaint();
        }
        leave
    }

    /// What a pot table says above its seats or its board.
    pub(super) fn pot_header(&self, ui: &mut egui::Ui, room: &RoomView, kind: &GameKind, stake: Shells) {
        ui.label(RichText::new(pot_line(room, stake)).font(kit::text_strong(16.0)).color(kit::pal::warm_white()));
        match self.pots.ends.get(&room.id) {
            Some(due) if room.over => {
                ui.label(RichText::new(came_to(due)).font(text(15.0)).color(kit::pal::mint()));
            }
            _ if !room.over => note(ui, &shares_line(room, stake, kind)),
            _ => {}
        }
        ui.add_space(space::S);
    }
}
