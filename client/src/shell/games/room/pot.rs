//! Playing for shells at the shared table (`banada_core::pot`): buying a
//! seat, hearing what the pot came to, and the words for it. The shells
//! themselves are `games::economy::pot`'s: a seat's are held, and saved,
//! before the site hears of it.

use std::{collections::BTreeMap, time::Duration};

use banada_core::{
    pot::{Buy, Pot, BUY_INS, MOST_SEATS},
    rooms::{Answer, Ask, GameKind, RoomView},
};
use banada_ui::{self as kit, space, text};
use eframe::egui::{self, RichText};
use serde_json::Value;

use super::{kind_of, now_ms, GameRoom};
use crate::{
    games::{
        blackjack::fresh_seed,
        economy::{
            pot::{self as money, Sum, Whose},
            stake_time,
        },
        holdem::Hold,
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
    picked: BTreeMap<u64, u32>,
    /// The started pot table whose leaving was asked about.
    pub(super) leaving: Option<u64>,
    /// The pot game last known to be on.
    pub(super) started: Option<u64>,
    /// What the pot games counted here came to, by room.
    ends: BTreeMap<u64, Sum>,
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

/// The player's own seat at a room for `stake`, if this PC paid it.
fn own(save: &IglooSave, stake: u32) -> Option<Hold> {
    money::held(save, Whose::Room).filter(|h| h.chips == stake)
}

/// What a seat bought now would put down, for people.
pub(super) fn quote(save: &IglooSave, stake: u32) -> String {
    let (unit, free) = money::terms(save, stake);
    money::bet_words(stake, unit, free)
}

/// The button that sits down. What it costs is written beside it: a village's
/// shells are too long a word for a button.
pub(super) const SIT: &str = "Sit down";

/// The player's own bet, and how many are in. `None`: seated, but the bet is
/// no longer (or never was) this PC's to show.
pub(super) fn pot_line(save: &IglooSave, room: &RoomView, stake: u32) -> Option<String> {
    let in_it = format!("{} in", room.seats.len());
    let (head, unit, free) = match own(save, stake) {
        Some(h) if room.your.is_some() => ("You bet", h.unit, h.free),
        _ if room.your.is_some() || room.started => return None,
        _ => {
            let (unit, free) = money::terms(save, stake);
            ("Your seat would be", unit, free)
        }
    };
    Some(if free {
        format!("{} {in_it}.", money::TROPHY)
    } else {
        format!("{head} {}. {in_it}.", money::bet_words(stake, unit, free))
    })
}

/// What a seat at a friend's table would take, on its ticket.
pub(super) fn seat_line(save: &IglooSave, stake: u32) -> String {
    if money::terms(save, stake).1 {
        money::TROPHY.to_owned()
    } else {
        format!("Your seat: {} shells", money::price(save, stake).words())
    }
}

/// What can be won, in one line.
fn shares_line(save: &IglooSave, room: &RoomView, stake: u32, kind: &GameKind) -> Option<String> {
    let paid = room.seats.len().min(MOST_SEATS);
    let all_in = room.started || paid >= kind.max.min(MOST_SEATS);
    let (unit, free) = match own(save, stake) {
        Some(h) if room.your.is_some() => (h.unit, h.free),
        _ if room.your.is_some() || room.started => return None,
        // Counting the player's own seat.
        _ => money::terms(save, stake),
    };
    let paid = if room.your.is_some() {
        paid
    } else {
        (paid + 1).min(MOST_SEATS)
    };
    (!free).then(|| money::win_words(save, stake, unit, free, paid, all_in))
}

/// Why `stake` can't be put down from this purse now.
fn why_not(save: &IglooSave, stake: u32) -> Option<String> {
    if stake == 0 || money::can_pay(save, stake) {
        return None;
    }
    let price = money::price(save, stake);
    Some(if save.poker.hold.is_some() {
        "A buy-in of yours is already in a game. One at a time.".to_owned()
    } else if save.shells < price {
        format!("You need {} shells.", price.words())
    } else {
        format!(
            "The Walrus's help can't buy a seat: you'd need {} shells.",
            (price + save.helped).words()
        )
    })
}

/// One way to play a new table: for fun, or a buy-in.
pub(super) struct Chip {
    pub(super) stake: u32,
    /// What is written on it.
    pub(super) short: String,
    /// Its accessible name, and what it says under the pointer.
    pub(super) name: String,
    /// Why it can't be paid.
    pub(super) why: Option<String>,
}

pub(super) fn note(ui: &mut egui::Ui, words: &str) {
    ui.label(
        RichText::new(words)
            .font(text(13.0))
            .color(kit::pal::muted()),
    );
}

impl GameRoom {
    /// Nothing is on its way, so shells may be put down.
    pub(super) fn free(&self) -> bool {
        self.pots.pending.is_none() && self.service.as_ref().is_some_and(|s| !s.posting())
    }

    /// Why a seat for `stake` can't be bought now.
    pub(super) fn off(&self, save: &IglooSave, stake: u32) -> Option<String> {
        let takes = self
            .service
            .as_ref()
            .and_then(|s| s.answer())
            .is_some_and(|a| a.pot.is_some());
        if stake > 0 && !takes {
            return Some("The server can't take buy-ins just now.".to_owned());
        }
        why_not(save, stake)
    }

    /// Hold a seat's shells and save; `poll` sends the ask.
    fn buy_in(
        &mut self,
        igloo: &mut Igloo,
        game: u64,
        stake: u32,
        ask: impl FnOnce(Buy) -> Ask,
    ) -> bool {
        let ticket = fresh_seed().max(1);
        if !self.free()
            || !BUY_INS.contains(&stake)
            || self.off(igloo.get(), stake).is_some()
            || !igloo.update(|i| money::buy(i, Whose::Room, ticket, game, stake, now_secs()))
        {
            return false;
        }
        self.pots.pending = Some(ask(Buy { stake, ticket }));
        true
    }

    /// Open a table of `kind`, for `stake` (0: for fun).
    pub(super) fn open_table(
        &mut self,
        igloo: &mut Igloo,
        kind: &GameKind,
        stake: u32,
        options: Value,
    ) {
        let game = kind.game;
        // Over days there is no turn limit: never for shells (`list` says so).
        if stake > 0 && kind.by_post(&options) {
            return;
        }
        let open = |pot| Ask::Open {
            game,
            invite: Vec::new(),
            options,
            pot,
        };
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
            None => self.send(Ask::Sit {
                room: id,
                pot: None,
            }),
            Some(stake) => {
                self.buy_in(igloo, id, stake, |buy| Ask::Sit {
                    room: id,
                    pot: Some(buy),
                });
            }
        }
    }

    /// Settle what the site's answer says about the pots.
    pub(super) fn settle_pots(
        &mut self,
        answer: &Answer,
        sure: bool,
        igloo: &mut Igloo,
        notes: &mut Notifications,
    ) {
        let Some(state) = &answer.pot else { return };
        let heard = igloo.update(|i| {
            money::settle(
                i,
                Whose::Room,
                0,
                &state.owed,
                &state.tickets,
                sure,
                now_secs(),
            )
        });
        for due in state
            .owed
            .iter()
            .filter(|d| heard.counted.contains(&d.ticket))
        {
            let Some(sum) = heard.sums.iter().find(|s| s.ticket == due.ticket) else {
                continue;
            };
            self.pots.ends.insert(due.room, *sum);
            // Said over the game's own screen if that is what is looked at.
            let watched = self.on_screen
                && self.at.as_ref().is_some_and(|a| a.0 == due.room)
                && answer.rooms.iter().any(|r| r.id == due.room && r.over);
            if !watched {
                let body = kind_of(due.game).map_or_else(
                    || "From a game in the game room.".to_owned(),
                    |k| format!("From your game of {}.", k.name),
                );
                notes.push(Level::Info, money::came_to(sum), body);
            }
        }
        if !heard.back.is_zero() {
            notes.push(
                Level::Info,
                format!("Your {} shells are back", heard.back.words()),
                "You have no seat at that table, so the buy-in came back.",
            );
        }
        self.pots.tell.extend(heard.got);
    }

    /// A day without a word from the site, or without a way to ask it: what
    /// is held for a room comes back.
    pub(super) fn give_up_pot(
        &mut self,
        signed_in: bool,
        igloo: &mut Igloo,
        notes: &mut Notifications,
    ) {
        if self.pots.pending.is_some() || money::held(igloo.get(), Whose::Room).is_none() {
            return;
        }
        // Signed out there is nothing to try.
        let unheard = !signed_in
            || self.service.as_ref().is_some_and(|s| {
                !s.posting()
                    && (s.failures() >= TRIES || s.answer().is_some_and(|a| a.pot.is_none()))
            });
        if !unheard {
            return;
        }
        let back = igloo.update(|i| money::give_up(i, Whose::Room, now_secs()));
        if !back.is_zero() {
            notes.push(
                Level::Info,
                "Your buy-in in the game room is back",
                format!(
                    "The server didn't answer for a day, so your {} shells came back.",
                    back.words()
                ),
            );
        }
    }

    /// Send what waits for the save: a buy-in, and `got`.
    pub(super) fn send_pots(
        &mut self,
        ctx: &egui::Context,
        igloo: &mut Igloo,
        notes: &mut Notifications,
    ) {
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
                        notes.push(
                            Level::Error,
                            "Couldn't take the seat",
                            "Banada couldn't save first, so nothing was paid. Is the disk full?",
                        );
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

    /// What a new table of `kind` can be played for: its chips, and the
    /// stake picked (0: for fun). Empty for a game never played for a pot.
    pub(super) fn buy_ins(&self, save: &IglooSave, kind: &GameKind) -> (Vec<Chip>, u32) {
        if kind.pot == Pot::Never {
            return (Vec::new(), 0);
        }
        let chips: Vec<Chip> = (kind.pot == Pot::May)
            .then_some(0)
            .into_iter()
            .chain(BUY_INS)
            .map(|stake| {
                let (short, name) = match money::terms(save, stake) {
                    _ if stake == 0 => ("FOR\nFUN".to_owned(), "For fun".to_owned()),
                    (_, true) => ("\u{2013}".to_owned(), stake_time(stake).1.to_owned()),
                    (unit, false) => {
                        let price = money::price(save, stake).max(unit).short();
                        (price.clone(), format!("{price}, {}", stake_time(stake).1))
                    }
                };
                Chip {
                    stake,
                    short,
                    name,
                    why: self.off(save, stake),
                }
            })
            .collect();
        let first = chips[0].stake;
        (
            chips,
            self.pots
                .picked
                .get(&(kind.game as u64))
                .copied()
                .unwrap_or(first),
        )
    }

    pub(super) fn pick_stake(&mut self, kind: &GameKind, stake: u32) {
        self.pots.picked.insert(kind.game as u64, stake);
    }

    /// The top row of a pot table: leaving a game that began costs the
    /// buy-in, so it is asked twice. True: leave now.
    pub(super) fn leave_pot(
        &mut self,
        ui: &mut egui::Ui,
        save: &IglooSave,
        id: u64,
        stake: u32,
    ) -> bool {
        if self.pots.leaving != Some(id) {
            if kit::secondary_button(ui, "Give up my seat", true) {
                self.pots.leaving = Some(id);
                ui.ctx().request_repaint();
            }
            return false;
        }
        let lose = match own(save, stake) {
            Some(h) if !h.free => format!("Leave and lose your {} shells?", h.put().words()),
            Some(_) => "Leave the game?".to_owned(),
            None => "Leave and lose your seat?".to_owned(),
        };
        let leave = kit::secondary_button(ui, &lose, true);
        if kit::secondary_button(ui, "Stay", true) || leave {
            self.pots.leaving = None;
            ui.ctx().request_repaint();
        }
        leave
    }

    /// What a pot table says above its seats or its board.
    pub(super) fn pot_header(
        &self,
        ui: &mut egui::Ui,
        save: &IglooSave,
        room: &RoomView,
        kind: &GameKind,
        stake: u32,
    ) {
        if !room.over {
            if let Some(line) = pot_line(save, room, stake) {
                ui.label(
                    RichText::new(line)
                        .font(kit::text_strong(16.0))
                        .color(kit::pal::warm_white()),
                );
            }
        }
        match self.pots.ends.get(&room.id) {
            Some(sum) if room.over => {
                ui.label(
                    RichText::new(money::came_to(sum))
                        .font(text(15.0))
                        .color(kit::pal::mint()),
                );
            }
            _ if !room.over => {
                if let Some(line) = shares_line(save, room, stake, kind) {
                    note(ui, &line);
                }
            }
            _ => {}
        }
        ui.add_space(space::S);
    }
}
