//! The play counters' side in the igloo: each finished round, hand or game is
//! put into `IglooSave::stats` once, with a marker in `IglooSave::counted`, in
//! the same save as what it came from. The counting is `banada_core::stats`;
//! nothing here leaves the PC.

use std::time::{SystemTime, UNIX_EPOCH};

use banada_core::{
    blackjack::in_shells,
    blackjack::{Round, Stake, Table},
    gamenight_result::NightGame,
    games_dice, hands,
    holdem::{table, Game, Mine, Shown, TableView, SEATS},
    rooms::{igloo21, RoomView},
    shells::Shells,
    stats::Stats,
    stats::Twentyone,
    table::{Answer, Phase, Settled},
    talk::game_id,
};
use serde::{Deserialize, Serialize};

use super::{
    holdem::ME,
    save::{Held, IglooSave, Kept, PROOFS},
};

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// How many rooms each list remembers.
const KEPT: usize = 400;

/// What was counted already.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Counted {
    /// The day of the hands of the day, and how many of its hands.
    pub daily: (u32, usize),
    /// The friends' table: the round that was coming when its cards lay there
    /// (round numbers are random, and this one stays with them).
    pub table: u64,
    /// Game rooms whose result is in, newest last.
    pub rooms: Vec<u64>,
    /// Rooms of Igloo 21 for the pot, and the last round counted.
    pub pot: Vec<(u64, u32)>,
    /// Rooms of Cold Bluff, and the last roll counted (rounds finished then).
    pub dice: Vec<(u64, u32)>,
    /// Solo Hold'em: the game's seed and the hand.
    pub poker_solo: (u64, u32),
    /// The friends' Hold'em: the game and the hand.
    pub poker_friends: (u64, u32),
    /// The friends' table: the last round whose proof was checked.
    pub proof: u64,
}

/// The counters, about to be added to: `since` is set by the first.
fn counting(save: &mut IglooSave) -> &mut Stats {
    if save.stats.since == 0 {
        save.stats.since = now_secs();
    }
    &mut save.stats
}

/// Is `round` new for `room`?
fn later(list: &[(u64, u32)], room: u64, round: u32) -> bool {
    list.iter()
        .find(|e| e.0 == room)
        .is_none_or(|e| round > e.1)
}

fn mark(list: &mut Vec<(u64, u32)>, room: u64, round: u32) {
    list.retain(|e| e.0 != room);
    list.push((room, round));
    list.drain(..list.len().saturating_sub(KEPT));
}

/// Something was done at the solo Igloo 21 table, `before` as it was: a table
/// that ended just now is counted, each place's round by itself. A place
/// finished early waits for the others.
pub fn solo21(save: &mut IglooSave, before: &Table) {
    if save.table == *before || !save.table.over() {
        return;
    }
    let ended = !before.rounds().eq(save.table.rounds());
    let unit = save.table_unit;
    for round in save.table.rounds().cloned().collect::<Vec<_>>() {
        if round.asks {
            continue;
        }
        if ended && matches!(round.stake, Stake::Shells(_)) {
            tonight(save, round.gain().shells, unit);
        }
        let stats = &mut counting(save).twentyone.solo;
        stats.count(&round, false);
        if ended {
            pay(stats, &round, unit);
        }
    }
}

/// What a round for shells put down and brought back, in shells.
fn pay(stats: &mut Twentyone, round: &Round, unit: Shells) {
    if let Stake::Shells(n) = round.stake {
        let stakes: u64 = round.hands.iter().map(|h| 1 + u64::from(h.doubled)).sum();
        let put = u64::from(n) * stakes + u64::from(round.insured) + u64::from(round.side_chips());
        let back = (put as i64 + round.gain().shells).max(0) as u64;
        stats.pay(in_shells(put, unit), in_shells(back, unit));
    }
}

/// Add a round of Igloo 21 (`net` chips of `unit` shells) to the evening's total.
pub fn tonight(save: &mut IglooSave, net: i64, unit: Shells) {
    let amount = in_shells(net.unsigned_abs(), unit);
    let today = &mut save.today;
    // An evening begun before the update.
    let old = today.table_net.take();
    if let Some(old) = old {
        let side = if old < 0 {
            &mut today.table_lost
        } else {
            &mut today.table_won
        };
        *side += Shells::from(old.unsigned_abs());
    }
    if net < 0 {
        today.table_lost += amount;
    } else {
        today.table_won += amount;
    }
    today.table_played = true;
}

/// Are there finished hands of the day not yet counted?
pub fn daily_due(save: &IglooSave, answer: &hands::Answer) -> bool {
    let (day, n) = save.counted.daily;
    !answer.past.is_empty() && (answer.day > day || answer.day == day && answer.past.len() > n)
}

pub fn daily(save: &mut IglooSave, answer: &hands::Answer) {
    if !daily_due(save, answer) {
        return;
    }
    let from = if answer.day == save.counted.daily.0 {
        save.counted.daily.1
    } else {
        0
    };
    for played in answer.past.iter().skip(from) {
        counting(save).twentyone.daily.count(&played.round, false);
    }
    save.counted.daily = (answer.day, answer.past.len());
}

/// The friends' table shows a finished round: my own chair's cards, once.
/// `held`: the bet this PC had down before the answer was settled; without one
/// for that round, it was not played here.
pub fn friends21(save: &mut IglooSave, answer: &Answer, held: Option<Held>) {
    if !answer.over || answer.round == save.counted.table {
        return;
    }
    let Some(held) = held.filter(|h| h.round != answer.round) else {
        return;
    };
    let Some(chair) = answer
        .mine()
        .or_else(|| answer.seats.iter().find(|c| c.you))
        .filter(|c| !c.show && !c.hands.is_empty())
    else {
        return;
    };
    let betting = answer.phase == Phase::Betting;
    let bet = if betting { chair.past_bet } else { chair.bet };
    let settled: Option<&Settled> = answer.owed.iter().find(|s| s.round == held.round);
    let round = Round {
        stake: Stake::Shells(bet),
        dealer: answer.walrus.clone(),
        hands: chair.hands.clone(),
        asks: false,
        insured: chair.insured,
        sides: chair.sides.clone(),
    };
    if round.dealer.is_empty() || !round.hands.iter().all(|h| h.outcome.is_some()) {
        return;
    }
    save.counted.table = answer.round;
    let stats = &mut counting(save).twentyone.friends;
    match settled {
        Some(s) => {
            stats.count(&round, false);
            stats.pay(
                in_shells(s.staked.into(), held.unit),
                in_shells(s.back.into(), held.unit),
            );
        }
        // A bet for the coming round says nothing of this one's `fun`.
        None => {
            stats.count(&round, false);
            if bet > 0 && !chair.fun && (!betting || chair.bet == 0) {
                pay(stats, &round, held.unit);
            }
        }
    }
}

/// A round of the friends' table was played and couldn't be checked.
pub fn unchecked(save: &mut IglooSave, round: u64) {
    if std::mem::replace(&mut save.counted.proof, round) != round {
        let count = &mut counting(save).proven;
        count.unchecked = count.unchecked.saturating_add(1);
    }
}

/// A round of the friends' table was checked against its seal: counted once,
/// and kept among the last few. One that didn't hold is pushed out last.
pub fn proven(save: &mut IglooSave, kept: Kept) {
    if save.counted.proof == kept.proof.round {
        return;
    }
    save.counted.proof = kept.proof.round;
    let broken = u32::from(kept.broken.is_some());
    let count = &mut counting(save).proven;
    count.rounds = count.rounds.saturating_add(1);
    count.broken = count.broken.saturating_add(broken);
    save.proofs.push(kept);
    while save.proofs.len() > PROOFS {
        let oldest = save
            .proofs
            .iter()
            .position(|k| k.broken.is_none())
            .unwrap_or(0);
        save.proofs.remove(oldest);
    }
}

/// A round of Igloo 21 for the pot, as my seat saw it end.
pub fn pot21(save: &mut IglooSave, room: &RoomView) {
    let Some((view, seat)) = pot_round(save, room) else {
        return;
    };
    let Some(mine) = view.seats.get(seat) else {
        return;
    };
    let round = Round {
        stake: Stake::Shells(igloo21::BET),
        dealer: view.walrus.clone(),
        hands: mine.hands.clone(),
        asks: mine.asks,
        insured: mine.insured,
        sides: Vec::new(),
    };
    mark(&mut save.counted.pot, room.id, view.round);
    counting(save).twentyone.pot.count(&round, false);
}

/// The view and my seat, if this room shows a finished round not yet counted.
fn pot_round(save: &IglooSave, room: &RoomView) -> Option<(igloo21::View, usize)> {
    let seat = room.your.filter(|_| room.game == NightGame::Igloo21)?;
    let view: igloo21::View = serde_json::from_value(room.view.clone()?).ok()?;
    let ended = matches!(view.phase, igloo21::Phase::Looking | igloo21::Phase::Over);
    let fine = ended
        && view
            .seats
            .get(seat)
            .is_some_and(|s| !s.hands.is_empty() && s.hands.iter().all(|h| h.outcome.is_some()));
    (fine && later(&save.counted.pot, room.id, view.round)).then_some((view, seat))
}

/// My own dice, if this room of Cold Bluff shows a roll not yet counted.
fn roll(save: &IglooSave, room: &RoomView) -> Option<games_dice::View> {
    room.your
        .filter(|_| room.game == NightGame::Dice && !room.over)?;
    let view: games_dice::View = serde_json::from_value(room.view.clone()?).ok()?;
    // While the cups are up, `mine` is last round's less a die.
    let fresh = view.reveal.is_none()
        && !view.mine.is_empty()
        && later(&save.counted.dice, room.id, view.round);
    fresh.then_some(view)
}

/// Is there anything in what a game room shows that is not counted yet?
pub fn room_due(save: &IglooSave, room: &RoomView) -> bool {
    result_due(save, room) || pot_round(save, room).is_some() || roll(save, room).is_some()
}

fn result_due(save: &IglooSave, room: &RoomView) -> bool {
    room.over && room.your.is_some() && !save.counted.rooms.contains(&room.id)
}

/// Everything a game room shows that counts, each once: a finished game's
/// result, a round of Igloo 21 for the pot, a new roll of dice.
pub fn room(save: &mut IglooSave, room: &RoomView, solo: bool) {
    pot21(save, room);
    if let Some(view) = roll(save, room) {
        mark(&mut save.counted.dice, room.id, view.round);
        counting(save).roll(&view.mine);
    }
    let Some(seat) = room.your.filter(|_| result_due(save, room)) else {
        return;
    };
    save.counted.rooms.push(room.id);
    let over = save.counted.rooms.len().saturating_sub(KEPT);
    save.counted.rooms.drain(..over);
    let won = (!room.winners.is_empty()).then(|| room.winners.contains(&seat));
    counting(save).result(&game_id(room.game), solo, won);
}

/// A finished game of Hold'em, won only by first place. The caller sees to it
/// that each is told once.
pub fn holdem_result(save: &mut IglooSave, solo: bool, won: bool) {
    counting(save).result(&game_id(NightGame::Holdem), solo, Some(won));
}

/// The solo game's hand, once it has ended.
pub fn holdem_solo(save: &mut IglooSave, game: &Game) {
    let Some(seed) = save.poker.solo.as_ref().map(|s| s.seed) else {
        return;
    };
    let number = (seed, game.hand_no());
    let Some(hand) = game
        .hand()
        .filter(|h| h.outcome().is_some() && save.counted.poker_solo != number)
    else {
        return;
    };
    let view = table(hand, game.hand_no(), &Shown::of(hand, [0; SEATS]));
    let mine = banada_core::holdem::mine(hand, ME);
    save.counted.poker_solo = number;
    counting(save)
        .holdem
        .solo
        .count(&view, &mine, hand.closed_at());
}

/// Watches the friends' hands go by for where the betting stopped: the site
/// only shows it by turning the hands up.
#[derive(Default)]
pub struct Runout {
    hand: Option<(u64, u32)>,
    /// This hand was seen with its hands still closed.
    closed: bool,
    stopped: Option<usize>,
}

impl Runout {
    /// The newest view of game `game`. Returns the board's size when betting
    /// stopped, if that was seen to happen (or before the flop). A hand first
    /// seen with its hands already up on a later street isn't known.
    pub fn see(&mut self, game: u64, view: &TableView) -> Option<usize> {
        if self.hand != Some((game, view.hand)) {
            *self = Runout {
                hand: Some((game, view.hand)),
                ..Runout::default()
            };
        }
        if view.end.is_none() {
            let live: Vec<_> = view.seats.iter().filter(|s| !s.out && !s.folded).collect();
            let up =
                view.turn.is_none() && live.len() >= 2 && live.iter().all(|s| s.cards.len() == 2);
            if !up {
                self.closed = true;
            } else if self.stopped.is_none() && (self.closed || view.board.is_empty()) {
                self.stopped = Some(view.board.len());
            }
        }
        self.stopped
    }
}

/// Has this hand of the friends' table ended, and not been counted?
pub fn holdem_friends_due(save: &IglooSave, game: u64, view: &TableView) -> bool {
    view.end.is_some() && save.counted.poker_friends != (game, view.hand)
}

pub fn holdem_friends(
    save: &mut IglooSave,
    game: u64,
    view: &TableView,
    mine: &Mine,
    closed: Option<usize>,
) {
    if holdem_friends_due(save, game, view) {
        save.counted.poker_friends = (game, view.hand);
        counting(save).holdem.friends.count(view, mine, closed);
    }
}

#[cfg(test)]
mod tests;
