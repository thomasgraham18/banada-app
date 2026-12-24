//! Igloo Hold'em as this PC keeps it (`IglooSave::poker`): the solo game
//! against buddies, and the feats. The rules are `banada_core::holdem`'s.
//!
//! No card is saved. A hand's deck comes from the game's seed and the hand's
//! number, and its moves are played again, so quitting takes nothing back.
//! Every change goes into the save before the page may draw it.

use banada_core::{
    blackjack::in_shells,
    buddy::{Buddy, Feat, Stage, Worn},
    holdem::{best, mine, Category, Deck, Game, Hand, Move, Rng, Who, SEATS, START},
    shells::Shells,
};
use banada_ui::buddy::{Dressed, Hat};
use serde::{Deserialize, Deserializer, Serialize};

use super::{
    economy::holdem::solo_prize,
    save::{known, IglooSave},
    stats,
};

/// Up when a saved hand would no longer play out the same: it is then dealt
/// again from the stacks it started with.
pub const RULES: u32 = 1;
/// The player's seat in a solo game.
pub const ME: usize = 0;
/// How many friends' buddies are kept to play against offline.
pub const PALS: usize = 8;

/// A buddy to play against, as it was when it sat down.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Pal {
    pub key: String,
    pub name: String,
    pub buddy: Buddy,
    pub stage: Stage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hat: Option<Hat>,
    /// 0 to 3.
    pub skill: u8,
    /// What it wears for show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worn: Option<Worn>,
}

impl Pal {
    pub fn who(&self, real: bool) -> Who {
        Who {
            key: self.key.clone(),
            real,
            temper: self.buddy.temper,
            skill: self.skill,
        }
    }

    pub fn dressed(&self) -> Dressed {
        Dressed {
            stage: self.stage,
            hat: self.hat,
            ..Dressed::plain(self.buddy)
        }
        .worn(self.worn)
    }
}

/// How good a buddy plays: by its stage.
pub fn skill(stage: Stage) -> u8 {
    (stage as u8).min(3)
}

/// The shells put down for a seat among friends: at Hold'em's table, or
/// (`room`) in a game room's pot game.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Hold {
    pub ticket: u64,
    pub game: u64,
    /// The buy-in as the site counts it. 0: a chips game.
    #[serde(rename = "shells")]
    pub chips: u32,
    /// Shells of this player's own a chip (`economy::pot_unit`), fixed when the
    /// seat was bought. 0, as in a save from before, reads as 1.
    #[serde(skip_serializing_if = "none")]
    pub unit: Shells,
    /// Bought after today's limit on winnings: nothing was put down and nothing
    /// is won. It is played for the trophy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    pub since: u64,
    #[serde(deserialize_with = "other", skip_serializing_if = "std::ops::Not::not")]
    pub room: bool,
}

fn none(n: &Shells) -> bool {
    n.is_zero()
}

/// The shells a seat of `chips` chips at `unit` puts down.
pub fn put(chips: u32, unit: Shells, free: bool) -> Shells {
    if free {
        Shells::ZERO
    } else {
        in_shells(chips.into(), unit)
    }
}

impl Hold {
    pub fn put(&self) -> Shells {
        put(self.chips, self.unit, self.free)
    }
}

/// Not Hold'em's: anything there but `false`, so that something a newer
/// Banada wrote is never taken for a seat at Hold'em.
fn other<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(serde_json::Value::deserialize(d)? != serde_json::Value::Bool(false))
}

/// A seat's shells given back: kept by its ticket, in case the site counted
/// that game after all. `at` is when; 0 if not known yet. Written as a list:
/// ticket, chips, when, then only if needed `room` (1 a game room's), `unit`
/// (digits in a string when large) and `free` (1).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Vec<serde_json::Value>", into = "Vec<serde_json::Value>")]
pub struct Returned {
    pub ticket: u64,
    pub chips: u32,
    pub unit: Shells,
    pub free: bool,
    pub at: u64,
    pub room: bool,
}

impl Returned {
    pub fn put(&self) -> Shells {
        put(self.chips, self.unit, self.free)
    }
}

impl From<Vec<serde_json::Value>> for Returned {
    fn from(n: Vec<serde_json::Value>) -> Returned {
        let at = |i: usize| n.get(i).and_then(serde_json::Value::as_u64).unwrap_or(0);
        let flag = |i: usize| n.get(i).is_some_and(|v| v.as_u64() != Some(0u32.into()));
        let unit = n
            .get(4)
            .and_then(|v| Shells::deserialize(v).ok())
            .unwrap_or_default();
        Returned {
            ticket: at(0),
            chips: u32::try_from(at(1)).unwrap_or(u32::MAX),
            at: at(2),
            room: flag(3),
            unit,
            free: flag(5),
        }
    }
}

impl From<Returned> for Vec<serde_json::Value> {
    fn from(r: Returned) -> Vec<serde_json::Value> {
        use serde_json::{json, Value};
        let mut n: Vec<Value> = vec![r.ticket.into(), r.chips.into(), r.at.into()];
        let own = r.free || r.unit > 1u32;
        if r.room || own {
            n.push(u8::from(r.room).into());
        }
        if own {
            n.push(json!(r.unit));
        }
        if r.free {
            n.push(1.into());
        }
        n
    }
}

/// A solo game: the hand in play (or the last one) as it started, and what
/// was done in it since.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Solo {
    pub rules: u32,
    pub seed: u64,
    pub hand_no: u32,
    /// By seat; the player's is `ME`.
    pub seats: Vec<Option<Pal>>,
    pub stacks: Vec<u32>,
    pub button: usize,
    pub out: Vec<usize>,
    pub moves: Vec<(u8, Move)>,
    /// "What would you do?" was asked.
    #[serde(default)]
    pub asked: bool,
    /// The cards the player chose to show in this hand (`Shown::FIRST`, ...).
    #[serde(default)]
    pub show: u8,
    /// Once the game is over: the seats, the winner first.
    #[serde(default)]
    pub places: Vec<usize>,
    /// What it paid; `None` for a game after the day's first.
    #[serde(default)]
    pub paid: Option<Shells>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PokerSave {
    pub hold: Option<Hold>,
    pub done: Vec<u64>,
    pub returned: Vec<Returned>,
    /// Shells of a seat that came back, were spent, and turned out to be lost:
    /// the next shells earned pay for it (`economy::earn`). A new name in the
    /// file: an older Banada reads `owes` as a small number and would set the
    /// whole file aside over a large one.
    #[serde(rename = "owes_shells", alias = "owes")]
    pub owes: Shells,
    /// One that can't be read is dropped, and nothing else with it.
    #[serde(deserialize_with = "readable", skip_serializing_if = "Option::is_none")]
    pub solo: Option<Solo>,
    #[serde(deserialize_with = "known")]
    pub pals: Vec<Pal>,
    /// The buddy has explained the game.
    pub explained: bool,
    /// A game was played to its end.
    pub finished: bool,
    /// Won a friends' game with three or more real friends.
    pub shark: bool,
    pub stone_face: bool,
    pub northern: bool,
}

fn readable<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Solo>, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(d)?).ok())
}

impl PokerSave {
    /// What stays through the owner's buddy wipe.
    pub fn after_wipe(&self, everything: bool) -> PokerSave {
        let done = self.done.clone();
        if everything {
            PokerSave {
                done,
                ..Default::default()
            }
        } else {
            PokerSave {
                done,
                hold: self.hold,
                returned: self.returned.clone(),
                owes: self.owes,
                ..Default::default()
            }
        }
    }
}

/// The achievements Igloo Hold'em brings.
pub fn feats(save: &IglooSave) -> Vec<Feat> {
    let p = &save.poker;
    [
        (Feat::DealtIn, p.finished),
        (Feat::CardShark, p.shark),
        (Feat::StoneFace, p.stone_face),
        (Feat::NorthernLights, p.northern),
    ]
    .into_iter()
    .filter_map(|(feat, earned)| earned.then_some(feat))
    .collect()
}

fn deck(seed: u64, hand_no: u32) -> Option<Deck> {
    let mut dice = Rng::new(seed ^ u64::from(hand_no).wrapping_mul(0xd134_2543_de82_ef95));
    Deck::shuffled(&mut |n| Some(dice.below(n)))
}

/// A hand that has ended is settled; a player out of chips ends the game,
/// the others placed by what they have.
fn close(game: &mut Game) {
    if !game.hand().is_some_and(Hand::is_over) {
        return;
    }
    game.settle();
    if game.out().contains(&ME) && !game.over() {
        game.end_by_stack();
    }
}

impl Solo {
    /// A new game, its first hand about to be dealt (`resume` deals it).
    pub fn start(seed: u64, seats: Vec<Option<Pal>>) -> Solo {
        let mut seats = seats;
        seats.resize(SEATS, None);
        let taken: Vec<usize> = (0..SEATS).filter(|&i| seats[i].is_some()).collect();
        let button = taken
            .get((seed % taken.len().max(1) as u64) as usize)
            .copied()
            .unwrap_or(ME);
        let stacks = seats
            .iter()
            .map(|s| if s.is_some() { START } else { 0 })
            .collect();
        Solo {
            rules: RULES,
            seed,
            hand_no: 1,
            seats,
            stacks,
            button,
            ..Solo::default()
        }
    }

    pub fn over(&self) -> bool {
        !self.places.is_empty()
    }

    /// The player's place, once it is over.
    pub fn place(&self) -> Option<usize> {
        self.places.iter().position(|&s| s == ME).map(|i| i + 1)
    }

    pub fn pal(&self, seat: usize) -> Option<&Pal> {
        self.seats.get(seat)?.as_ref()
    }

    pub fn opponents(&self) -> usize {
        self.seats
            .iter()
            .enumerate()
            .filter(|(i, s)| *i != ME && s.is_some())
            .count()
    }

    fn dealt(&self) -> Option<Game> {
        let seats = std::array::from_fn(|i| self.pal(i).map(|p| p.who(i == ME)));
        let stacks = <[u32; SEATS]>::try_from(self.stacks.as_slice()).ok()?;
        self.pal(ME)?;
        let mut game = Game::restore(seats, stacks, self.button, self.hand_no, &self.out)?;
        game.next_hand(deck(self.seed, self.hand_no)?)
            .then_some(game)
    }

    /// The hand as it stands: dealt again, and its moves played. If they no
    /// longer fit (other rules), the hand starts over. `None`: the numbers
    /// make no game at all.
    pub fn resume(&mut self) -> Option<Game> {
        let mut game = self.dealt()?;
        let fits = self.rules == RULES
            && self.moves.iter().all(|&(seat, mv)| {
                street(&mut game);
                let done = game.play(usize::from(seat), mv).is_ok();
                close(&mut game);
                done
            });
        if !fits {
            (self.rules, self.show) = (RULES, 0);
            self.moves.clear();
            game = self.dealt()?;
        }
        close(&mut game);
        Some(game)
    }

    /// A move by the seat whose turn it is.
    pub fn play(&mut self, game: &mut Game, seat: usize, mv: Move) -> bool {
        if self.over() || game.play(seat, mv).is_err() {
            return false;
        }
        self.moves.push((seat as u8, mv));
        close(game);
        true
    }

    /// Deal the next hand. Until then the save keeps the last one's numbers.
    pub fn next_hand(&mut self, game: &mut Game) -> bool {
        let no = game.hand_no() + 1;
        if self.over() || !deck(self.seed, no).is_some_and(|d| game.next_hand(d)) {
            return false;
        }
        (self.hand_no, self.button, self.show) = (game.hand_no(), game.button(), 0);
        self.stacks = game.stacks().to_vec();
        self.out = game.out().to_vec();
        self.moves.clear();
        close(game);
        true
    }
}

/// Deal the street that is due, if one is. It is decided by what is saved
/// already (the seed and the moves), so there is nothing to write.
pub fn street(game: &mut Game) -> bool {
    let dealt = game.hand_mut().is_some_and(Hand::next_street);
    close(game);
    dealt
}

/// What came of the hand and the game, into the save: the feats, the places,
/// the prize and the counters. Safe to call after every change.
pub fn record(save: &mut IglooSave, game: &Game) {
    stats::holdem_solo(save, game);
    if let Some((hand, outcome)) = game.hand().and_then(|h| h.outcome().map(|o| (h, o))) {
        if !hand.seat(ME).is_some_and(|s| s.folded || !s.in_hand) {
            let cards = [mine(hand, ME).cards, hand.board().to_vec()].concat();
            if cards.len() >= 5 {
                let category = best(&cards).rank.category();
                save.poker.northern |= category == Category::StraightFlush;
                let alone = !outcome.showdown && outcome.won[ME] > 0;
                save.poker.stone_face |=
                    alone && hand.board().len() == 5 && category < Category::Pair;
            }
        }
    }
    let Some(result) = game.result() else { return };
    if save.poker.solo.as_ref().is_none_or(Solo::over) {
        return;
    }
    let places: Vec<usize> = result.iter().map(|f| f.seat).collect();
    let place = places
        .iter()
        .position(|&s| s == ME)
        .map_or(places.len(), |i| i + 1);
    let paid = solo_prize(save, place);
    stats::holdem_result(save, true, place == 1);
    save.poker.finished = true;
    if let Some(solo) = &mut save.poker.solo {
        (solo.places, solo.paid) = (places, paid);
    }
}

/// The player leaves the game: last place, whatever the stacks.
pub fn give_up(save: &mut IglooSave) {
    let Some(solo) = save.poker.solo.as_ref().filter(|s| !s.over()) else {
        return;
    };
    let chips = |i: usize| solo.stacks.get(i).copied().unwrap_or(0);
    let mut places: Vec<usize> = (0..SEATS)
        .filter(|&i| i != ME && solo.pal(i).is_some())
        .collect();
    places.sort_by_key(|&i| {
        let gone = solo.out.iter().position(|&o| o == i);
        (gone.map_or(0, |at| SEATS - at), std::cmp::Reverse(chips(i)))
    });
    places.push(ME);
    let paid = solo_prize(save, places.len());
    stats::holdem_result(save, true, false);
    if let Some(solo) = &mut save.poker.solo {
        (solo.places, solo.paid) = (places, paid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::games::save::Igloo;
    use banada_core::{
        buddy::{Buddy, Stage},
        holdem::{decide, table, Shown, Style},
    };

    fn pal(key: &str) -> Pal {
        Pal {
            key: key.into(),
            name: key.into(),
            buddy: Buddy::of(key),
            stage: Stage::Grown,
            hat: None,
            skill: 2,
            worn: None,
        }
    }

    fn seats(n: usize) -> Vec<Option<Pal>> {
        (0..=n).map(|i| Some(pal(&format!("p{i}")))).collect()
    }

    /// One step of a game with a bot in the player's seat too. False when
    /// there is nothing left to do.
    fn step(save: &mut IglooSave, game: &mut Game, dice: &mut Rng) -> bool {
        let mut solo = save.poker.solo.clone().unwrap();
        if solo.over() {
            return false;
        }
        let hand = game.hand().unwrap();
        if hand.waiting_for_street() {
            assert!(street(game));
        } else if let Some(seat) = hand.turn() {
            let view = table(hand, game.hand_no(), &Shown::default());
            let play = decide(
                &view,
                &mine(hand, seat),
                &Style::of(game.who(seat).unwrap()),
                dice,
            )
            .play;
            assert!(solo.play(game, seat, play));
        } else {
            assert!(solo.next_hand(game));
        }
        save.poker.solo = Some(solo);
        record(save, game);
        true
    }

    /// What anyone can see and what the player holds.
    fn seen(game: &Game) -> String {
        let hand = game.hand().unwrap();
        format!(
            "{:?} {:?} {:?} {:?}",
            table(hand, game.hand_no(), &Shown::of(hand, [0; SEATS])),
            mine(hand, ME),
            game.stacks(),
            game.result()
        )
    }

    #[test]
    fn quitting_after_every_move_resumes_the_same_hand() {
        for seed in 1..6 {
            let mut save = IglooSave::default();
            save.poker.solo = Some(Solo::start(seed, seats(3 + seed as usize % 3)));
            let mut game = save.poker.solo.as_mut().unwrap().resume().unwrap();
            let mut dice = Rng::new(seed);
            let mut steps = 0;
            while step(&mut save, &mut game, &mut dice) {
                steps += 1;
                assert!(steps < 4000);
                let kept: IglooSave =
                    serde_json::from_slice(&serde_json::to_vec(&save).unwrap()).unwrap();
                assert_eq!(kept, save, "no card and nothing else is lost");
                let mut again = kept.poker.solo.unwrap();
                if again.over() {
                    break;
                }
                let mut resumed = again.resume().unwrap();
                // A street dealt but not yet moved in comes out again.
                while resumed.hand().unwrap().board().len() < game.hand().unwrap().board().len() {
                    assert!(street(&mut resumed));
                }
                assert_eq!(again.moves, save.poker.solo.as_ref().unwrap().moves);
                assert_eq!(seen(&resumed), seen(&game), "seed {seed}, step {steps}");
            }
            let solo = save.poker.solo.as_ref().unwrap();
            assert!(solo.over() && save.poker.finished);
            assert_eq!(solo.places.len(), solo.opponents() + 1);
        }
    }

    #[test]
    fn a_hand_from_other_rules_starts_over() {
        let mut solo = Solo::start(4, seats(3));
        let mut game = solo.resume().unwrap();
        let turn = game.hand().unwrap().turn().unwrap();
        assert!(solo.play(&mut game, turn, Move::Fold));
        solo.moves.push((9, Move::Check));
        let again = solo.resume().unwrap();
        assert!(solo.moves.is_empty());
        assert_eq!(again.hand().unwrap().step(), 0);
    }

    #[test]
    fn a_broken_solo_game_keeps_the_shells_and_the_rest() {
        let dir = std::env::temp_dir().join(format!("banada-holdem-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for solo in [
            r#""nonsense""#,
            "7",
            r#"{"rules":1,"moves":[[1,"juggle"]]}"#,
        ] {
            let body = format!(
                r#"{{"shells":77,"poker":{{"hold":{{"ticket":5,"shells":50}},"done":[1],"returned":[[2,25]],"solo":{solo},"pals":[7],"explained":true}}}}"#
            );
            std::fs::write(dir.join("igloo.json"), format!("x\n{body}")).unwrap();
            let igloo = Igloo::open(Some(dir.clone()), "me");
            let save = igloo.get();
            assert_eq!(
                (
                    save.shells,
                    save.poker.hold.map(|h| h.chips),
                    &save.poker.done,
                    &save.poker.returned
                ),
                (
                    77u32.into(),
                    Some(50),
                    &vec![1],
                    &vec![Returned {
                        ticket: 2,
                        chips: 25,
                        at: 0,
                        ..Returned::default()
                    }]
                ),
                "{solo}"
            );
            assert!(
                save.poker.solo.is_none() && save.poker.pals.is_empty() && save.poker.explained
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_walrus_pays_the_first_game_of_the_day() {
        let mut save = IglooSave::default();
        assert_eq!(solo_prize(&mut save, 1), Some(15u32.into()));
        assert_eq!(solo_prize(&mut save, 1), None);
        assert_eq!(save.shells, 15);
        // A new day, by Banada's own count.
        crate::games::economy::opened(&mut save, 9);
        let before = save.shells;
        assert_eq!(solo_prize(&mut save, 2), Some(5u32.into()));
        assert_eq!(save.shells, before + 5);
        crate::games::economy::opened(&mut save, 10);
        assert_eq!(solo_prize(&mut save, 3), Some(0u32.into()));
    }

    #[test]
    fn giving_up_counts_as_last_and_as_the_days_game() {
        let mut save = IglooSave::default();
        save.poker.solo = Some(Solo::start(2, seats(4)));
        give_up(&mut save);
        let solo = save.poker.solo.as_ref().unwrap();
        assert_eq!(
            (solo.place(), solo.paid, save.today.poker_solo, save.shells),
            (Some(5), Some(0u32.into()), true, 0u32.into())
        );
        assert!(feats(&save).is_empty());
    }

    #[test]
    fn feats_come_from_how_a_solo_hand_went() {
        use banada_core::holdem::Card;
        // Look for seeds that give each, by playing: the player raises
        // everyone out on the river with nothing.
        let mut stone = false;
        for seed in 1..400 {
            let mut save = IglooSave::default();
            save.poker.solo = Some(Solo::start(seed, seats(1)));
            let mut solo = save.poker.solo.clone().unwrap();
            let mut game = solo.resume().unwrap();
            while !game.hand().unwrap().is_over() {
                if street(&mut game) {
                    continue;
                }
                let hand = game.hand().unwrap();
                let seat = hand.turn().unwrap();
                let legal = hand.legal(seat);
                let bet = legal
                    .raise
                    .filter(|_| seat == ME && hand.board().len() == 5);
                let mv = if let Some((low, _)) = bet {
                    Move::Raise { to: low }
                } else if seat != ME && hand.board().len() == 5 && legal.call.is_some() {
                    Move::Fold
                } else if legal.check {
                    Move::Check
                } else {
                    Move::Call
                };
                assert!(solo.play(&mut game, seat, mv));
            }
            record(&mut save, &game);
            let hand = game.hand().unwrap();
            let cards: Vec<Card> = [mine(hand, ME).cards, hand.board().to_vec()].concat();
            let alone = !hand.outcome().unwrap().showdown && hand.outcome().unwrap().won[ME] > 0;
            let nothing = alone
                && hand.board().len() == 5
                && best(&cards).rank.category() == Category::HighCard;
            assert_eq!(save.poker.stone_face, nothing, "seed {seed}");
            stone |= nothing;
        }
        assert!(stone);
        let mut save = IglooSave::default();
        (
            save.poker.finished,
            save.poker.stone_face,
            save.poker.northern,
        ) = (true, true, true);
        assert_eq!(
            feats(&save),
            [Feat::DealtIn, Feat::StoneFace, Feat::NorthernLights]
        );
    }
}
