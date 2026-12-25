//! What Discord says while the player is in Banada: where they are on the
//! first line, Mr. Walrus's gossip on the second (`services::discord` shows
//! it). Everything here is true and about hands that are over: it is read from
//! the play counters, which are counted once a round ends, and it is held back
//! a few seconds so that the cards are lying there first. Never a shell
//! amount, a friend's name, a game that is held back, or anything of the hands
//! of the day (they are the same ten for every friend).

use std::time::{Duration, Instant};

use banada_core::stats::Stats;
use banada_ui::format::thousands;

/// A streak is only told from this long.
const STREAK: u32 = 3;
/// A new second line waits this long, so nothing is told before it is seen.
const AFTER_A_HAND: Duration = Duration::from_secs(6);
/// Going to another page is told after this long, so flicking through isn't.
const AFTER_MOVING: Duration = Duration::from_secs(3);

/// Where the player is in Banada.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    /// Anywhere without a line of its own.
    App,
    Igloo,
    /// `friends`: the other people at it; `taken`: seats with a person in them.
    IglooFriends { friends: usize, taken: usize, seats: usize },
    /// The hands of the day.
    Daily,
    /// Igloo 21 for the pot.
    Pot { round: u32, rounds: u32 },
    Holdem,
    HoldemFriends { friends: usize, taken: usize, seats: usize },
    Bricks { winter: u32, laid: u64 },
}

/// Which picture goes with the lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Art {
    #[default]
    App,
    Igloo,
    Holdem,
    Bricks,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Lines {
    pub details: String,
    pub state: String,
    pub art: Art,
}

/// The last thing that happened at a card table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Event {
    Blackjack,
    Bust,
    WalrusBust,
    DoubleWon,
    DoubleLost,
    AllIn,
    Showdown,
    Quiet,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct Counts {
    hands: u64,
    blackjacks: u64,
    busts: u64,
    walrus_busts: u64,
    doubles_won: u64,
    doubles_lost: u64,
    poker_hands: u64,
    all_ins: u64,
    showdowns_won: u64,
    quiet_won: u64,
}

impl Counts {
    fn of(stats: &Stats) -> Counts {
        let (a, b) = (&stats.twentyone.solo, &stats.twentyone.friends);
        let (p, q) = (&stats.holdem.solo, &stats.holdem.friends);
        Counts {
            hands: a.hands + b.hands,
            blackjacks: a.blackjacks + b.blackjacks,
            busts: a.busts + b.busts,
            walrus_busts: a.walrus_busts + b.walrus_busts,
            doubles_won: a.doubles_won + b.doubles_won,
            doubles_lost: a.doubles_lost + b.doubles_lost,
            poker_hands: p.hands + q.hands,
            all_ins: p.all_ins + q.all_ins,
            showdowns_won: p.showdowns_won + q.showdowns_won,
            quiet_won: p.quiet_won + q.quiet_won,
        }
    }
}

/// Keeps what was last said, so that it changes calmly.
#[derive(Default)]
pub struct Gossip {
    seen: Option<Counts>,
    igloo: Option<Event>,
    holdem: Option<Event>,
    /// Goes up with every move to another place: which idle line.
    visits: usize,
    place: Option<std::mem::Discriminant<Scene>>,
    said: Option<Lines>,
    /// Since when something else has wanted to be said.
    waiting: Option<Instant>,
}

impl Gossip {
    /// What to show now, and when to ask again (if something is waiting).
    pub fn tell(&mut self, scene: Scene, stats: &Stats, now: Instant) -> (Lines, Option<Duration>) {
        self.hear(Counts::of(stats));
        let place = std::mem::discriminant(&scene);
        if self.place.replace(place) != Some(place) {
            self.visits += 1;
        }
        let wanted = self.lines(scene, stats);
        let Some(said) = self.said.clone() else {
            self.said = Some(wanted.clone());
            return (wanted, None);
        };
        if said == wanted {
            self.waiting = None;
            return (said, None);
        }
        let hold = if said.details != wanted.details { AFTER_MOVING } else { AFTER_A_HAND };
        let since = *self.waiting.get_or_insert(now);
        match hold.checked_sub(now.saturating_duration_since(since)).filter(|left| !left.is_zero()) {
            Some(left) => (said, Some(left)),
            None => {
                self.waiting = None;
                self.said = Some(wanted.clone());
                (wanted, None)
            }
        }
    }

    /// Note what the counters say happened since the last look.
    fn hear(&mut self, new: Counts) {
        let Some(old) = self.seen.replace(new) else { return };
        // One round's worth; more is another save being loaded.
        if new.hands > old.hands && new.hands - old.hands <= 12 {
            self.igloo = [
                (new.blackjacks > old.blackjacks, Event::Blackjack),
                (new.doubles_lost > old.doubles_lost, Event::DoubleLost),
                (new.doubles_won > old.doubles_won, Event::DoubleWon),
                (new.walrus_busts > old.walrus_busts, Event::WalrusBust),
                (new.busts > old.busts, Event::Bust),
            ]
            .into_iter()
            .find_map(|(happened, event)| happened.then_some(event));
        }
        if new.poker_hands == old.poker_hands + 1 {
            self.holdem = [
                (new.all_ins > old.all_ins, Event::AllIn),
                (new.showdowns_won > old.showdowns_won, Event::Showdown),
                (new.quiet_won > old.quiet_won, Event::Quiet),
            ]
            .into_iter()
            .find_map(|(happened, event)| happened.then_some(event));
        }
    }

    fn lines(&self, scene: Scene, stats: &Stats) -> Lines {
        let pick = |of: &[&str], n: u64| of[(n % of.len() as u64) as usize].to_owned();
        let visit = self.visits as u64;
        let (details, state, art) = match scene {
            Scene::App => ("In the app".to_owned(), pick(&APP, visit), Art::App),
            Scene::Igloo => {
                let state = self.table_talk(stats).unwrap_or_else(|| pick(&IGLOO_IDLE, visit));
                ("Playing Igloo 21".to_owned(), state, Art::Igloo)
            }
            Scene::IglooFriends { friends: 0, .. } => {
                let state = self.table_talk(stats).unwrap_or_else(|| "Saving seats. Nobody yet.".to_owned());
                ("At the friends' table".to_owned(), state, Art::Igloo)
            }
            Scene::IglooFriends { friends, taken, seats } => {
                let state = self.table_talk(stats).unwrap_or_else(|| format!("{taken} of {seats} seats taken"));
                (format!("At the table with {}", company(friends)), state, Art::Igloo)
            }
            Scene::Daily => ("Playing the hands of the day".to_owned(), "Same ten hands as everyone.".to_owned(), Art::Igloo),
            Scene::Pot { round, rounds } => {
                ("Playing Igloo 21 for the pot".to_owned(), format!("Round {round} of {rounds}. Nobody blink."), Art::Igloo)
            }
            Scene::Holdem => {
                let state = self.poker_talk(stats).unwrap_or_else(|| pick(&HOLDEM_IDLE, visit));
                ("Playing Hold'em".to_owned(), state, Art::Holdem)
            }
            Scene::HoldemFriends { friends, taken, seats } => {
                let state = self.poker_talk(stats).unwrap_or_else(|| match friends {
                    0 => "Saving seats. Nobody yet.".to_owned(),
                    _ => format!("{taken} of {seats} seats taken"),
                });
                let details = if friends == 0 { "Playing Hold'em".to_owned() } else { format!("Hold'em with {}", company(friends)) };
                (details, state, Art::Holdem)
            }
            Scene::Bricks { winter, laid } => {
                let laid = roughly(laid);
                let state = if laid == 0 || visit.is_multiple_of(3) {
                    format!("Winter {winter}. Hunter is supervising.")
                } else {
                    format!("Winter {winter}. {} bricks in.", thousands(laid.try_into().unwrap_or(u32::MAX)))
                };
                ("Playing Brick by Brick".to_owned(), state, Art::Bricks)
            }
        };
        Lines { details, state, art }
    }

    /// Igloo 21's gossip, if there is any.
    fn table_talk(&self, stats: &Stats) -> Option<String> {
        let hands = stats.twentyone.solo.hands + stats.twentyone.friends.hands;
        let pick = |of: &[&str]| of[(hands % of.len() as u64) as usize].to_owned();
        let streak = |of: &[&str], n: u32| pick(of).replace("{n}", &n.to_string());
        Some(match self.igloo {
            Some(Event::Blackjack) => pick(&BLACKJACK),
            _ if stats.losing >= STREAK => streak(&LOSING, stats.losing),
            _ if stats.winning >= STREAK => streak(&WINNING, stats.winning),
            Some(Event::DoubleLost) => pick(&DOUBLE_LOST),
            Some(Event::DoubleWon) => pick(&DOUBLE_WON),
            Some(Event::WalrusBust) => pick(&WALRUS_BUST),
            Some(Event::Bust) => pick(&BUST),
            _ => return None,
        })
    }

    fn poker_talk(&self, stats: &Stats) -> Option<String> {
        let hands = stats.holdem.solo.hands + stats.holdem.friends.hands;
        let pick = |of: &[&str]| of[(hands % of.len() as u64) as usize].to_owned();
        Some(match self.holdem? {
            Event::AllIn => pick(&ALL_IN),
            Event::Showdown => pick(&SHOWDOWN),
            Event::Quiet => pick(&QUIET),
            _ => return None,
        })
    }
}

fn company(friends: usize) -> String {
    if friends == 1 { "a friend".to_owned() } else { format!("{friends} friends") }
}

/// Two figures, rounded down, so the line doesn't change with every click:
/// 41,872 is 41,000. Under a hundred isn't worth telling.
fn roughly(n: u64) -> u64 {
    if n < 100 {
        return 0;
    }
    let step = 10u64.pow(n.ilog10() - 1).max(100);
    n / step * step
}

const APP: [&str; 4] = ["Just browsing. Allegedly.", "Visiting the village.", "Chatting with a walrus.", "Looking very busy."];
const IGLOO_IDLE: [&str; 4] = ["Just one more hand.", "Studying the cards. Closely.", "Mr. Walrus is shuffling.", "Feeling lucky. Unwisely."];
const BLACKJACK: [&str; 3] = ["Just hit blackjack. Insufferable.", "Blackjack. Nobody asked.", "Blackjack. Will not shut up."];
const LOSING: [&str; 3] = ["Lost {n} in a row. Won't stop.", "{n} losses running. Still sure.", "Down {n} straight. Blames the chair."];
const WINNING: [&str; 3] = ["On a {n} hand heater.", "Won {n} in a row. Unbearable.", "{n} straight. Don't make eye contact."];
const DOUBLE_LOST: [&str; 2] = ["Doubled and lost. Bold.", "Doubled down. Went down."];
const DOUBLE_WON: [&str; 2] = ["Doubled and won. Show-off.", "The double paid. Smug now."];
const WALRUS_BUST: [&str; 2] = ["Mr. Walrus busted. Enjoy it.", "The Walrus went over. Rare joy."];
const BUST: [&str; 3] = ["Busted. Said hit with confidence.", "Busted. It was a feeling.", "One card too many."];
const HOLDEM_IDLE: [&str; 3] = ["Folding, mostly.", "Poker face under construction.", "Reading everyone. Badly."];
const ALL_IN: [&str; 2] = ["Went all in. Walrus didn't blink.", "All in last hand. Calm now."];
const SHOWDOWN: [&str; 2] = ["Won the showdown. Will mention it.", "Had the cards. Showed them."];
const QUIET: [&str; 2] = ["Took the pot. Showed nothing.", "Everyone folded. Suspicious."];

#[cfg(test)]
mod tests {
    use super::*;

    fn later(start: Instant, secs: u64) -> Instant {
        start + Duration::from_secs(secs)
    }

    #[test]
    fn a_blackjack_is_told_once_the_cards_have_lain_a_while() {
        let (mut g, mut s, t) = (Gossip::default(), Stats::default(), Instant::now());
        let (first, wait) = g.tell(Scene::Igloo, &s, t);
        assert_eq!((first.details.as_str(), first.art, wait), ("Playing Igloo 21", Art::Igloo, None));
        (s.twentyone.solo.hands, s.twentyone.solo.blackjacks, s.winning) = (1, 1, 1);
        let (held, wait) = g.tell(Scene::Igloo, &s, later(t, 1));
        assert_eq!((held, wait), (first.clone(), Some(AFTER_A_HAND)));
        let (told, wait) = g.tell(Scene::Igloo, &s, later(t, 7));
        assert!(BLACKJACK.contains(&told.state.as_str()) && wait.is_none(), "{told:?}");
    }

    #[test]
    fn streaks_are_told_from_three_and_events_fit_discord() {
        let (mut s, t) = (Stats::default(), Instant::now());
        let say = |s: &Stats| Gossip::default().tell(Scene::Igloo, s, t).0.state;
        s.losing = 2;
        assert!(IGLOO_IDLE.contains(&say(&s).as_str()));
        s.losing = 6;
        assert!(say(&s).contains('6'), "{}", say(&s));
        (s.losing, s.winning) = (0, 5);
        assert!(say(&s).contains('5'), "{}", say(&s));
        let all = [&APP[..], &IGLOO_IDLE, &BLACKJACK, &LOSING, &WINNING, &DOUBLE_LOST, &DOUBLE_WON, &WALRUS_BUST, &BUST, &HOLDEM_IDLE, &ALL_IN, &SHOWDOWN, &QUIET];
        for line in all.concat() {
            assert!(line.chars().count() <= 38, "{line}");
        }
    }

    #[test]
    fn the_hands_of_the_day_tell_nothing() {
        let (mut g, mut s, t) = (Gossip::default(), Stats::default(), Instant::now());
        s.losing = 9;
        let (said, _) = g.tell(Scene::Daily, &s, t);
        s.twentyone.daily.hands = 1;
        s.twentyone.daily.blackjacks = 1;
        assert_eq!(g.tell(Scene::Daily, &s, later(t, 30)).0, said);
        assert_eq!(said.state, "Same ten hands as everyone.");
    }

    #[test]
    fn places_and_company() {
        let t = Instant::now();
        let say = |scene| Gossip::default().tell(scene, &Stats::default(), t).0;
        let table = say(Scene::IglooFriends { friends: 3, taken: 4, seats: 5 });
        assert_eq!((table.details.as_str(), table.state.as_str()), ("At the table with 3 friends", "4 of 5 seats taken"));
        assert_eq!(say(Scene::HoldemFriends { friends: 1, taken: 2, seats: 6 }).details, "Hold'em with a friend");
        assert_eq!(say(Scene::Pot { round: 4, rounds: 10 }).state, "Round 4 of 10. Nobody blink.");
        assert_eq!(say(Scene::Bricks { winter: 3, laid: 41_872 }).state, "Winter 3. 41,000 bricks in.");
        assert_eq!([roughly(99), roughly(150), roughly(1_234), roughly(9_999)], [0, 100, 1_200, 9_900]);
    }

    #[test]
    fn moving_waits_a_little() {
        let (mut g, s, t) = (Gossip::default(), Stats::default(), Instant::now());
        g.tell(Scene::App, &s, t);
        let (held, wait) = g.tell(Scene::Holdem, &s, later(t, 10));
        assert_eq!((held.details.as_str(), wait), ("In the app", Some(AFTER_MOVING)));
        assert_eq!(g.tell(Scene::Holdem, &s, later(t, 13)).0.details, "Playing Hold'em");
    }
}
