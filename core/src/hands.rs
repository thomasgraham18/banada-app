//! Igloo 21's hands of the day, shared by the site and the app (`POST /hands`).
//!
//! Every friend gets the same ten hands each day against the Old Walrus, with
//! play chips. The **site** deals: the app says what the player wants and draws
//! whatever comes back. It never gets a seed, a card not yet drawn, or the
//! Walrus's hidden card before the round is over, and nobody's scores before
//! its own run is finished.

use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};

use crate::blackjack::{self as rules, Bank, Card, Round, Stake, Table, MAX_HANDS};

/// Hands in a day's run.
pub const HANDS: usize = 10;
pub const START_CHIPS: u32 = 1000;
pub const MIN_BET: u32 = 10;
pub const MAX_BET: u32 = 500;
/// Bets come in these.
pub const BET_STEP: u32 = 10;
/// Shells for finishing, the same for everyone, once a day.
pub const REWARD_SHELLS: u32 = 15;
/// The longest `/hands` body taken.
pub const MAX_ASK_BYTES: usize = 256;

/// What the player does. `{"deal": 50}`, `"hit"`, ...
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Play {
    Deal(u32),
    Hit,
    Stand,
    Double,
    Split,
    Insure,
    Decline,
    EvenMoney,
    Surrender,
}

/// The `POST /hands` body. To just look, send neither `play` nor `got`.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// `Answer::day` and `Answer::step` as last heard (0 at first). A play is
    /// only made if both still hold, so asking twice does no harm.
    pub day: u32,
    pub step: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play: Option<Play>,
    /// The shells for `day`'s run are in the igloo.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub got: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Word {
    #[default]
    Ok,
    /// No buddy card to show (usage is off): nothing else is in the answer.
    NoCard,
    /// From a newer site.
    Unknown,
}

impl<'de> Deserialize<'de> for Word {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match serde_json::Value::deserialize(d)?.as_str() {
            Some("ok") => Word::Ok,
            Some("no_card") => Word::NoCard,
            _ => Word::Unknown,
        })
    }
}

/// One thing done in a hand, after the deal.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Move {
    pub play: Play,
    /// Which of the round's hands it was done to (more than one after a split).
    #[serde(default)]
    pub hand: usize,
    /// The cards it drew: one for a hit or a double, two for a split (the
    /// second card of each new hand).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<Card>,
    /// That hand's total afterwards.
    #[serde(default)]
    pub total: u32,
}

/// One finished hand of the ten.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Played {
    /// The bet (`stake`), the cards and how each hand ended.
    pub round: Round,
    #[serde(default, deserialize_with = "known")]
    pub moves: Vec<Move>,
    /// Chips won or lost.
    #[serde(default)]
    pub gain: i64,
}

/// One finished run on a day's board.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    /// `Friend::key`.
    pub key: String,
    /// The score.
    pub chips: u32,
    /// The hands in order: fewer than ten if the chips ran out.
    #[serde(deserialize_with = "known")]
    pub hands: Vec<Played>,
}

/// The site's answer: how things stand for this player.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub word: Word,
    /// The day this is about (days since 1970, on the site's clock). Just after
    /// midnight it can be yesterday, for a run not yet finished.
    pub day: u32,
    /// Seconds until the next midnight there.
    pub left: u32,
    /// Plays made in this run.
    pub step: u32,
    pub chips: u32,
    /// The number of `round`, from 1; 0 before the first deal.
    pub hand: u32,
    /// The hand on the table, or the last one finished. Until it is over the
    /// Walrus's cards are only the open one.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "sound_round")]
    pub round: Option<Round>,
    /// The finished hands of this run, in order (`round` too, once over).
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub past: Vec<Played>,
    /// Ten hands played, or out of chips.
    pub finished: bool,
    /// Finished, and the shells not yet confirmed with `Ask::got`.
    pub reward: bool,
    /// Keys of the friends who finished this day's run.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub played: Vec<String>,
    /// Best first. Only once `finished`.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub board: Vec<Row>,
    /// The board of the day before `day`, for someone who finished that run, or
    /// once it is closed.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub yesterday: Vec<Row>,
    /// Keys of those wearing the crown.
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "known")]
    pub crowned: Vec<String>,
}

impl Answer {
    /// Would the site make this play now? (For the buttons.)
    pub fn can(&self, play: Play) -> bool {
        let mut table = Table::default();
        table.round = self.round.clone();
        let seat = Seat { table, chips: self.chips, walrus: Table::default() };
        self.word == Word::Ok && !self.finished && allowed(&seat, play)
    }
}

/// The player's place at the site's table: play chips, and the Walrus's cards
/// from a shoe of their own.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Seat {
    pub table: Table,
    pub chips: u32,
    pub walrus: Table,
}

impl Bank for Seat {
    fn table(&self) -> &Table {
        &self.table
    }

    fn table_mut(&mut self) -> &mut Table {
        &mut self.table
    }

    fn affords(&self, stake: Stake) -> bool {
        matches!(stake, Stake::Shells(n) if self.chips >= n)
    }

    fn take(&mut self, stake: Stake) {
        if let Stake::Shells(n) = stake {
            self.chips = self.chips.saturating_sub(n);
        }
    }

    fn give(&mut self, stake: Stake, times: u32) {
        if let Stake::Shells(n) = stake {
            self.chips = self.chips.saturating_add(n.saturating_mul(times));
        }
    }

    fn limits(&self) -> (u32, u32) {
        (MIN_BET, MAX_BET)
    }

    fn dealer_card(&mut self) -> Card {
        self.walrus.draw()
    }
}

/// May this play be made at this seat? (How many hands are left is the site's
/// to count.)
pub fn allowed(seat: &Seat, play: Play) -> bool {
    let round = seat.table.round.as_ref();
    let asked = round.is_some_and(|r| r.asks);
    let moving = seat.table.playing() && !asked;
    match play {
        Play::Deal(bet) => !seat.table.playing() && (MIN_BET..=MAX_BET).contains(&bet) && bet % BET_STEP == 0 && bet <= seat.chips,
        Play::Hit | Play::Stand => moving,
        Play::Double => rules::can_double(seat),
        Play::Split => rules::can_split(seat),
        Play::Insure => rules::can_insure(seat),
        Play::Decline => asked,
        Play::EvenMoney => round.is_some_and(Round::even_money),
        Play::Surrender => rules::can_surrender(seat),
    }
}

/// A list without the entries this version can't read.
fn known<'de, T: DeserializeOwned + Checked, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    let all = Vec::<serde_json::Value>::deserialize(d)?;
    Ok(all.into_iter().filter_map(|v| serde_json::from_value::<T>(v).ok()).filter(Checked::fine).collect())
}

fn sound_round<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Round>, D::Error> {
    Ok(serde_json::from_value::<Round>(serde_json::Value::deserialize(d)?).ok().filter(Checked::fine))
}

/// Can it be drawn without tripping over it?
trait Checked {
    fn fine(&self) -> bool {
        true
    }
}

fn real(cards: &[Card]) -> bool {
    cards.iter().all(|c| c.0 < 52)
}

impl Checked for Round {
    fn fine(&self) -> bool {
        !self.dealer.is_empty()
            && real(&self.dealer)
            && (1..=MAX_HANDS).contains(&self.hands.len())
            && self.hands.iter().all(|h| !h.cards.is_empty() && real(&h.cards))
    }
}

impl Checked for Played {
    fn fine(&self) -> bool {
        self.round.fine()
    }
}

impl Checked for Move {
    fn fine(&self) -> bool {
        self.hand < MAX_HANDS && real(&self.cards)
    }
}

impl Checked for Row {}
impl Checked for String {}

/// The site's answer to `POST /hands`.
pub fn parse_answer(bytes: &[u8]) -> Option<Answer> {
    serde_json::from_slice(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shapes_that_travel() {
        let ask = |play| serde_json::to_string(&Ask { day: 3, step: 1, play, got: false }).unwrap();
        assert_eq!(ask(Some(Play::Deal(50))), r#"{"day":3,"step":1,"play":{"deal":50}}"#);
        assert_eq!(ask(Some(Play::EvenMoney)), r#"{"day":3,"step":1,"play":"even_money"}"#);
        assert_eq!(serde_json::from_str::<Ask>("{}").unwrap(), Ask::default());
        assert!(serde_json::from_str::<Ask>(r#"{"play":"peek"}"#).is_err());
        assert!(serde_json::to_string(&Ask { day: u32::MAX, step: u32::MAX, play: Some(Play::Surrender), got: true }).unwrap().len() <= MAX_ASK_BYTES);
    }

    #[test]
    fn one_unknown_entry_does_not_lose_the_rest() {
        let hand = r#"{"cards":[9,29],"doubled":false,"done":true,"outcome":"win"}"#;
        let round = format!(r#"{{"stake":{{"shells":50}},"dealer":[8,24],"hands":[{hand}]}}"#);
        let moves = r#"[{"play":"stand","hand":0,"total":20},{"play":"peek"},{"play":"hit","cards":[60]}]"#;
        let played = format!(r#"{{"round":{round},"moves":{moves},"gain":50,"new":1}}"#);
        let other = played.replace("\"win\"", "\"tie_break\"");
        let answer = format!(
            r#"{{"word":"ok","day":5,"past":[{other},7,{played}],"board":[{{"key":"a","chips":9,"hands":[{played},{{}}]}},3],"round":{{"stake":{{"shells":5}},"dealer":[99],"hands":[]}},"played":["a",4],"new":true}}"#
        );
        let answer = parse_answer(answer.as_bytes()).unwrap();
        assert_eq!((answer.word, answer.day, answer.past.len(), answer.round), (Word::Ok, 5, 1, None));
        assert_eq!(answer.past[0].moves.iter().map(|m| m.play).collect::<Vec<_>>(), [Play::Stand]);
        assert_eq!((answer.board.len(), answer.board[0].hands.len(), answer.played), (1, 1, vec!["a".to_owned()]));
        assert_eq!(parse_answer(br#"{"word":"closed"}"#).map(|a| a.word), Some(Word::Unknown));
        assert_eq!(parse_answer(b"not found"), None);
    }

    #[test]
    fn the_buttons_follow_the_rules() {
        let mut answer = Answer { chips: 30, ..Answer::default() };
        assert!(answer.can(Play::Deal(30)));
        for bad in [Play::Deal(0), Play::Deal(40), Play::Deal(15), Play::Hit, Play::Double, Play::Decline] {
            assert!(!answer.can(bad), "{bad:?}");
        }
        // A pair of eights against a ten, the hidden card not known.
        let round = r#"{"stake":{"shells":30},"dealer":[9],"hands":[{"cards":[7,20],"doubled":false,"done":false,"outcome":null}]}"#;
        answer.round = serde_json::from_str(round).ok();
        for fine in [Play::Hit, Play::Stand, Play::Double, Play::Split, Play::Surrender] {
            assert!(answer.can(fine), "{fine:?}");
        }
        assert!(!answer.can(Play::Deal(10)) && !answer.can(Play::Insure) && !answer.can(Play::EvenMoney));
        answer.chips = 20;
        assert!(!answer.can(Play::Double) && !answer.can(Play::Split) && answer.can(Play::Surrender));
        answer.finished = true;
        assert!(!answer.can(Play::Hit));
    }
}
